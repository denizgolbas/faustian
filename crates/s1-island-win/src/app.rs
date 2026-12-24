//! The GPUI side: a native top bar, the island's rectangle below it, and the unattended
//! run that checks the scale, times pings and drives a live resize.

use std::{
    cell::Cell,
    collections::VecDeque,
    num::NonZeroIsize,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, AppContext as _, AsyncApp, Bounds, Context, IntoElement, ParentElement, Pixels, Render,
    SharedString, Styled, Window, WindowBounds, WindowHandle, WindowOptions, canvas, div, px, rgb,
    size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s1_island_win::{
    Args, MAX_LAG_FRAMES, PhysRect, ScaleCheck, Shared, TOP_BAR_HEIGHT, frame_period, percentile,
    resize_plan, to_physical, webview2_version,
};
use serde_json::{Value, json};

use crate::host::Host;

const GPUI_VERSION: &str = "0.3.0";

/// One JSON object per line on stdout, so the CI script can grep the numbers.
fn emit(event: &str, mut fields: Value) {
    if let Some(map) = fields.as_object_mut() {
        map.insert("event".into(), event.into());
    }
    println!("{fields}");
}

struct IslandView {
    shared: Rc<Shared>,
    host: Option<Rc<Host>>,
    status: SharedString,
    /// Window sizes still to step through, one per display frame.
    plan: VecDeque<(f32, f32)>,
    /// The display's frame period and when the next step is due.
    step_every: Duration,
    next_step: Instant,
    /// Draw every display frame, so frames can be counted while nothing else changes.
    animate: bool,
}

impl Render for IslandView {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI may draw far faster than the display refreshes (hundreds of draws a second
        // on a CI runner). A live resize moves once per display frame, so the plan does too.
        let now = Instant::now();
        if now >= self.next_step
            && let Some((w, h)) = self.plan.pop_front()
        {
            self.next_step = (self.next_step + self.step_every).max(now);
            // Asynchronous on Windows (a posted SetWindowPos), so it is safe during render.
            window.resize(size(px(w), px(h)));
        }
        if self.animate || !self.plan.is_empty() {
            window.request_animation_frame();
        }
        let shared = self.shared.clone();
        let host = self.host.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .child(
                div()
                    .h(px(TOP_BAR_HEIGHT))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .bg(rgb(0x2a2c33))
                    .child(div().size_3().rounded_full().bg(rgb(0x30a46c)))
                    .child(div().text_sm().child(self.status.clone())),
            )
            .child(
                // The island's slot. Prepaint runs once per drawn frame with the slot's
                // rectangle in window coordinates; the child window follows it.
                canvas(
                    move |bounds, window, _cx| {
                        shared.frame.set(shared.frame.get() + 1);
                        if let Some(host) = host {
                            let rect = island_rect(bounds, window.scale_factor());
                            if host.set_bounds(rect) {
                                shared.bounds_sent(rect);
                            }
                        }
                    },
                    |_, _, _, _| {},
                )
                .flex_1()
                .w_full(),
            )
    }
}

fn island_rect(bounds: Bounds<Pixels>, scale: f32) -> PhysRect {
    to_physical(
        bounds.origin.x.into(),
        bounds.origin.y.into(),
        bounds.size.width.into(),
        bounds.size.height.into(),
        scale,
    )
}

/// Runs the app and returns the process exit code: 0 pass, 1 a check failed, 3 timed out
/// or could not start.
pub fn run(args: Args) -> i32 {
    let code = Rc::new(Cell::new(3));
    let app = gpui_platform::application();
    let exit = code.clone();
    app.run(move |cx: &mut App| {
        let shared = Rc::new(Shared::new(args.bridge_test));
        let bounds = Bounds::centered(None, size(px(640.), px(400.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            show: true,
            focus: args.focus,
            ..Default::default()
        };
        let view_shared = shared.clone();
        let opened = cx.open_window(options, move |_window: &mut Window, cx: &mut App| {
            cx.new(|_| IslandView {
                shared: view_shared,
                host: None,
                status: "S1.3 · ada açılıyor".into(),
                plan: VecDeque::new(),
                step_every: s1_island_win::DEFAULT_FRAME,
                next_step: Instant::now(),
                animate: false,
            })
        });

        let exit_after = args.exit_after;
        let timeout_shared = shared.clone();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(exit_after).await;
            emit(
                "timeout_quit",
                json!({ "ms": timeout_shared.started.elapsed().as_millis() as u64 }),
            );
            cx.update(|cx| cx.quit());
        })
        .detach();

        cx.spawn(async move |cx| {
            let result = match opened.await {
                Ok(window) if args.bridge_test => bridge_test(window, shared, cx).await,
                Ok(window) => measure(&args, window, shared, cx).await,
                Err(e) => Err(format!("window did not open: {e}")),
            };
            let summary = match result {
                Ok(summary) => summary,
                Err(e) => json!({ "ok": false, "problems": [e] }),
            };
            let ok = summary["ok"].as_bool().unwrap_or(false);
            if let Some(path) = &args.out
                && let Err(e) = std::fs::write(path, format!("{summary:#}\n"))
            {
                eprintln!("faustian-island-win: cannot write {}: {e}", path.display());
            }
            emit("summary", summary);
            exit.set(if ok { 0 } else { 1 });
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    code.get()
}

async fn sleep(cx: &AsyncApp, duration: Duration) {
    cx.background_executor().timer(duration).await;
}

/// Polls `done` until it holds or `limit` passes. Timestamps that matter are taken where
/// the event happens, never here, so the poll interval adds no error to a measurement.
async fn wait_until(cx: &AsyncApp, limit: Duration, done: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if done() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        sleep(cx, Duration::from_millis(4)).await;
    }
}

fn set_status(window: WindowHandle<IslandView>, cx: &mut AsyncApp, status: String) {
    let _ = window.update(cx, |view, _, cx| {
        view.status = status.into();
        cx.notify();
    });
}

/// Creates the island in the window's slot. No GPUI state is borrowed here: wry pumps
/// messages while it waits for WebView2, and GPUI must be free to handle them.
async fn place_island(
    window: WindowHandle<IslandView>,
    shared: &Rc<Shared>,
    cx: &mut AsyncApp,
) -> Result<(Rc<Host>, Instant, u64), String> {
    let (parent, first_rect, scale) = window
        .update(cx, |_, window, _| {
            let hwnd = parent_hwnd(window)?;
            let viewport = window.viewport_size();
            let scale = window.scale_factor();
            let height = f32::from(viewport.height) - TOP_BAR_HEIGHT;
            let rect = to_physical(0.0, TOP_BAR_HEIGHT, viewport.width.into(), height, scale);
            Ok::<_, String>((hwnd, rect, scale))
        })
        .map_err(|e| e.to_string())??;
    let before = Instant::now();
    let host = Rc::new(Host::create(parent, first_rect, shared.clone())?);
    let create_ms = before.elapsed().as_millis() as u64;
    emit("host_created", json!({ "ms": create_ms, "scale": scale }));
    let view_host = host.clone();
    window
        .update(cx, |view, _, cx| {
            view.host = Some(view_host);
            cx.notify();
        })
        .map_err(|e| e.to_string())?;
    Ok((host, before, create_ms))
}

/// `--bridge-test`: the scripted bridge v0 test from s1-bridge, the same one the macOS and
/// Linux hosts run. Its report is the summary.
async fn bridge_test(
    window: WindowHandle<IslandView>,
    shared: Rc<Shared>,
    cx: &mut AsyncApp,
) -> Result<Value, String> {
    let (host, _, _) = place_island(window, &shared, cx).await?;
    let test = shared.test.as_ref().ok_or("not in bridge test mode")?;
    loop {
        sleep(cx, Duration::from_millis(20)).await;
        // The borrow ends before the engine is called.
        let (actions, report) = {
            let mut test = test.borrow_mut();
            let actions = test.tick(Instant::now());
            (actions, test.finished().cloned())
        };
        host.run(actions);
        if let Some(report) = report {
            let mut summary = json!(report);
            summary["ok"] = report.pass.into();
            summary["target"] =
                format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS).into();
            emit("bridge_test", json!(report));
            return Ok(summary);
        }
    }
}

async fn measure(
    args: &Args,
    window: WindowHandle<IslandView>,
    shared: Rc<Shared>,
    cx: &mut AsyncApp,
) -> Result<Value, String> {
    let mut problems: Vec<String> = Vec::new();
    let mut lag_problems: Vec<String> = Vec::new();

    // 1. Create the island.
    let (host, before, create_ms) = place_island(window, &shared, cx).await?;

    // 2. The page loads from the island origin, says sys.hello, gets sys.init, sends
    //    sys.ready and its probe.state.
    if !wait_until(cx, Duration::from_secs(20), || shared.ready().is_some()).await {
        return Err("the page never sent sys.ready and probe.state".into());
    }
    let ready = shared.ready().ok_or("ready vanished")?;
    let runtime = webview2_version(&ready.ua).unwrap_or("unknown").to_string();
    emit(
        "ready",
        json!({
            "ms_since_start": ready.at.as_millis() as u64,
            "ms_since_create": before.elapsed().as_millis() as u64,
            "href": ready.href, "secure": ready.secure, "webview2": runtime, "ua": ready.ua,
        }),
    );
    if !ready.secure {
        problems.push("the island page is not a secure context".into());
    }

    // 3. Scale: the page's device pixels must be the window's, and the child window must
    //    sit exactly on the slot GPUI laid out.
    let settled = |shared: &Shared, host: &Host| match (shared.last_size.get(), host.wanted()) {
        (Some(size), Some(rect)) => {
            (size.w - f64::from(rect.w)).abs() <= 2.0 && (size.h - f64::from(rect.h)).abs() <= 2.0
        }
        _ => false,
    };
    wait_until(cx, Duration::from_secs(3), || settled(&shared, &host)).await;
    let scale = window
        .update(cx, |_, window, _| window.scale_factor())
        .map_err(|e| e.to_string())?;
    let page = shared
        .last_size
        .get()
        .ok_or("the page never reported a size")?;
    let check = ScaleCheck {
        gpui_scale: scale,
        page_dpr: page.dpr,
        wanted: host.wanted().unwrap_or_default(),
        actual: host.actual()?,
        page_w: page.w,
        page_h: page.h,
        page_exact: page.exact,
        page_css_w: page.css_w,
        page_css_h: page.css_h,
        expect_scale: args.expect_scale,
    };
    let scale_problems = check.problems();
    emit(
        "scale",
        json!({ "check": check, "problems": scale_problems }),
    );
    problems.extend(scale_problems.iter().cloned());
    set_status(
        window,
        cx,
        format!("S1.3 · gpui {GPUI_VERSION} · ölçek {scale} · WebView2 {runtime}"),
    );

    // 4. Host → page → host round trip (sys.ping → sys.pong), to know how much of the
    //    resize lag is transport.
    let mut round_trips: Vec<u64> = Vec::new();
    for _ in 0..args.pings {
        let (n, script) = shared.ping();
        host.post(&script)?;
        if !wait_until(cx, Duration::from_secs(2), || shared.rtt(n).is_some()).await {
            problems.push(format!("sys.ping {n} got no sys.pong"));
            break;
        }
        if let Some(rtt) = shared.rtt(n) {
            round_trips.push(rtt.as_micros() as u64);
        }
    }
    round_trips.sort_unstable();
    let ms = |v: Option<u64>| v.map(|us| us as f64 / 1000.0);
    let ping = json!({
        "count": round_trips.len(),
        "ms_p50": ms(percentile(&round_trips, 50)),
        "ms_p95": ms(percentile(&round_trips, 95)),
        "ms_max": ms(round_trips.last().copied()),
    });
    emit("ping", ping.clone());

    // 5. Stand still so an outside tool can take a picture of the window.
    if !args.hold.is_zero() {
        emit("holding", json!({ "ms": args.hold.as_millis() as u64 }));
        sleep(cx, args.hold).await;
    }

    // 6. Live resize: one new window size per frame. The canvas records each set_bounds
    //    with its frame number; the page's size reports close them.
    let mut resize = Value::Null;
    if args.resize_steps > 0 {
        let plan = resize_plan(args.resize_steps);
        let reported = window
            .update(cx, |view, window, cx| {
                view.animate = true;
                cx.notify();
                window.refresh_interval(cx)
            })
            .map_err(|e| e.to_string())?;
        let frame = frame_period(args.frame, reported);
        // Let the frame clock run before the first step.
        sleep(cx, Duration::from_millis(200)).await;
        let frames_before = shared.frame.get();
        let drive_started = Instant::now();
        shared.tracking.set(true);
        window
            .update(cx, |view, _, cx| {
                view.plan = plan.into();
                view.step_every = frame;
                view.next_step = Instant::now();
                cx.notify();
            })
            .map_err(|e| e.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let done = window
                .update(cx, |view, _, _| view.plan.is_empty())
                .unwrap_or(true);
            if done || Instant::now() >= deadline {
                break;
            }
            sleep(cx, Duration::from_millis(4)).await;
        }
        let frames = shared.frame.get() - frames_before;
        let drive_ms = drive_started.elapsed().as_secs_f64() * 1000.0;
        // The last sizes are still on their way.
        wait_until(cx, Duration::from_millis(1500), || {
            shared.tracker.borrow().pending() == 0
        })
        .await;
        shared.tracking.set(false);
        let _ = window.update(cx, |view, _, cx| {
            view.animate = false;
            cx.notify();
        });
        let lag = shared.tracker.borrow().summary(frame);
        if !lag.passes() {
            lag_problems.push(format!(
                "resize lag gate (p95 at most {MAX_LAG_FRAMES} display frames) failed: p95 {:?}, \
                 max {:?} frames, {} samples, {} never acked",
                lag.frames_p95, lag.frames_max, lag.samples, lag.never_acked
            ));
        }
        resize = json!({
            "steps": args.resize_steps,
            "display_frame_ms_reported": reported.map(|d| d.as_secs_f64() * 1000.0),
            "gpui_draws": frames,
            "drive_ms": drive_ms,
            "gpui_draw_ms": if frames > 0 { Some(drive_ms / frames as f64) } else { None },
            "lag": lag,
            "gate_frames": MAX_LAG_FRAMES,
            "gate_p95": lag.passes(),
            "gate_max": lag.passes_max(),
        });
        emit("resize", resize.clone());
    }

    if shared.refused.get() > 0 {
        problems.push(format!(
            "{} page messages were refused or did not parse",
            shared.refused.get()
        ));
    }
    if args.strict_lag {
        problems.append(&mut lag_problems.clone());
    }
    Ok(json!({
        "ok": problems.is_empty(),
        "problems": problems,
        "lag_ok": lag_problems.is_empty(),
        "lag_problems": lag_problems,
        "target": format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
        "gpui": GPUI_VERSION,
        "webview2": runtime,
        "create_ms": create_ms,
        "ready_ms_since_start": ready.at.as_millis() as u64,
        "scale": check,
        "ping": ping,
        "resize": resize,
        "blocked_navigations": shared.blocked_navigations.get(),
        "blocked_windows": shared.blocked_windows.get(),
        "bridge": shared.counts(),
    }))
}

fn parent_hwnd(window: &Window) -> Result<NonZeroIsize, String> {
    let handle = HasWindowHandle::window_handle(window).map_err(|e| e.to_string())?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Ok(win32.hwnd),
        other => Err(format!("not a Win32 window: {other:?}")),
    }
}
