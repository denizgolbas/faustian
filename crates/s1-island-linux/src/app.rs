//! The spike's window: a native top bar drawn by GPUI and, below it, the island.
//! Every event is one JSON object per line on stdout; `ci/matrix.sh` reads them.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicI32, Ordering},
    },
    time::{Duration, Instant},
};

use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    TitlebarOptions, Window, WindowBounds, WindowOptions, WindowingModes, canvas, div, px, rgb,
    size,
};
use s1_bridge::{
    assets::{self, TEST_KIND},
    origin::Platform,
    session::{Inbound, Policy, Session as BridgeSession},
    test_run::{self, Action, BridgeTest, Input},
};
use s1_island_linux::{
    TOP_BAR_HEIGHT, WINDOW_TITLE,
    args::{USAGE, parse_args},
    backend::{Backend, Decision, Session, decide},
    geometry::{PhysRect, page_matches, to_physical},
    host::{HostAction, HostEvent, IslandHost, IslandSpec},
    page,
};
use serde_json::{Value, json};
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// The process exit code; `--bridge-test` sets 1 when a check failed.
static EXIT_CODE: AtomicI32 = AtomicI32::new(0);

/// State both threads touch: the GPUI thread writes what it asked for, the island thread
/// stamps the answer the moment the page's message arrives.
struct Shared {
    started: Instant,
    /// The last bounds sent and not yet confirmed by a `probe.resize` from the page.
    pending_bounds: Mutex<Option<(u64, PhysRect, Instant)>>,
    /// Bridge v0 with the probe page: the same s1-bridge session as on macOS and Windows.
    bridge: Mutex<BridgeSession>,
    /// `--bridge-test`: the scripted bridge test runs instead of the probe page.
    test: Option<Mutex<BridgeTest>>,
}

impl Shared {
    fn report(&self, event: &str, mut fields: Value) {
        let map = fields.as_object_mut().expect("fields is an object");
        map.insert("event".into(), event.into());
        map.insert(
            "t_us".into(),
            (self.started.elapsed().as_micros() as u64).into(),
        );
        println!("{fields}");
    }

    /// Runs on the island thread for every message and refusal the engine reports.
    fn on_event(&self, event: HostEvent) -> Vec<HostAction> {
        let now = Instant::now();
        if let Some(test) = &self.test {
            let input = match event {
                HostEvent::Message { from, body } => Input::Message { from, raw: body },
                HostEvent::NavigationDenied(url) => Input::NavigationDenied(url),
                HostEvent::NewWindowDenied(url) => Input::NewWindowDenied(url),
            };
            return test
                .lock()
                .unwrap()
                .input(input, now)
                .into_iter()
                .map(host_action)
                .collect();
        }
        let (from, body) = match event {
            HostEvent::Message { from, body } => (from, body),
            HostEvent::NavigationDenied(url) => {
                self.report("navigation_denied", json!({ "url": url }));
                return vec![];
            }
            HostEvent::NewWindowDenied(url) => {
                self.report("new_window_denied", json!({ "url": url }));
                return vec![];
            }
        };
        let got = self.bridge.lock().unwrap().receive(&from, &body, now);
        let msg: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        self.report("island_msg", json!({ "msg": msg }));
        match &got.inbound {
            Inbound::Pong { rtt, .. } => {
                self.report("ping_rtt", json!({ "us": rtt.as_micros() as u64 }));
            }
            Inbound::App(env) if env.t == "probe.state" || env.t == "probe.resize" => {
                let b = env.b.clone().unwrap_or(Value::Null);
                let (w, h, dpr) = (
                    b["w"].as_f64().unwrap_or(0.0),
                    b["h"].as_f64().unwrap_or(0.0),
                    b["dpr"].as_f64().unwrap_or(1.0),
                );
                let mut pending = self.pending_bounds.lock().unwrap();
                if let Some((seq, rect, sent)) = *pending
                    && page_matches(rect, w, h, dpr)
                {
                    *pending = None;
                    self.report(
                        "resize_lag",
                        json!({ "seq": seq, "us": (now - sent).as_micros() as u64 }),
                    );
                }
            }
            Inbound::Dropped(why) => self.report("bridge_refused", json!({ "why": why })),
            _ => {}
        }
        got.reply
            .map(|r| HostAction::Script(r.to_page_script()))
            .into_iter()
            .collect()
    }
}

fn host_action(action: Action) -> HostAction {
    match action {
        Action::Post(script) => HostAction::Script(script),
        Action::Load(url) => HostAction::Load(url),
    }
}

struct IslandView {
    decision: Decision,
    shared: Arc<Shared>,
    to_view: mpsc::UnboundedSender<String>,
    host: Option<IslandHost>,
    host_failed: bool,
    /// Test only, `--close-stall-ms` (see `IslandHost::set_close_stall`).
    #[cfg(feature = "test-hooks")]
    close_stall: Option<Duration>,
    last_rect: Option<PhysRect>,
    seq: u64,
    native_clicks: u32,
    page_messages: u32,
    page_size: SharedString,
}

impl IslandView {
    /// Called from prepaint with the island slot's bounds for this frame.
    fn place(&mut self, bounds: Bounds<Pixels>, window: &mut Window) {
        if !self.decision.islands || self.host_failed {
            return;
        }
        let scale = window.scale_factor();
        let rect = to_physical(
            bounds.origin.x.into(),
            bounds.origin.y.into(),
            bounds.size.width.into(),
            bounds.size.height.into(),
            scale,
        );
        if self.last_rect == Some(rect) {
            return;
        }
        self.last_rect = Some(rect);
        self.seq += 1;
        let fields = json!({
            "seq": self.seq, "x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h, "scale": scale,
        });
        *self.shared.pending_bounds.lock().unwrap() = Some((self.seq, rect, Instant::now()));
        if let Some(host) = &self.host {
            host.set_bounds(rect);
            self.shared.report("bounds_sent", fields);
            return;
        }
        let xid = match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Xcb(h)) => h.window.get(),
            other => {
                self.host_failed = true;
                self.shared.report(
                    "island_error",
                    json!({ "msg": format!("not an X11 window: {other:?}") }),
                );
                return;
            }
        };
        let t = Instant::now();
        let (shared, to_view) = (self.shared.clone(), self.to_view.clone());
        let spec = if self.shared.test.is_some() {
            IslandSpec {
                kind: TEST_KIND,
                start: "/index.html",
                serve: assets::serve_bridge_test,
                allow: |url| test_run::navigation_allowed(url, Platform::Linux),
            }
        } else {
            IslandSpec {
                kind: page::KIND,
                start: page::START,
                serve: page::serve,
                allow: page::allow,
            }
        };
        let spawned = IslandHost::spawn(xid, rect, spec, move |event| {
            if let HostEvent::Message { body, .. } = &event {
                let _ = to_view.unbounded_send(body.clone());
            }
            shared.on_event(event)
        });
        match spawned {
            #[cfg_attr(not(feature = "test-hooks"), allow(unused_mut))]
            Ok(mut host) => {
                #[cfg(feature = "test-hooks")]
                host.set_close_stall(self.close_stall);
                self.host = Some(host);
                let mut fields = fields;
                fields["xid"] = xid.into();
                fields["ms"] = (t.elapsed().as_millis() as u64).into();
                self.shared.report("island_create", fields);
            }
            Err(msg) => {
                self.host_failed = true;
                self.shared.report("island_error", json!({ "msg": msg }));
            }
        }
    }

    /// GPUI thread: a page message arrived.
    fn on_page_message(&mut self, body: &str, cx: &mut Context<Self>) {
        let msg: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        self.page_messages += 1;
        if let (Some(w), Some(h)) = (msg["b"]["w"].as_f64(), msg["b"]["h"].as_f64()) {
            self.page_size = format!("{w}×{h}").into();
        }
        if msg["t"] == "sys.ready"
            && self.shared.test.is_none()
            && let Some(host) = &self.host
        {
            let ping = self.shared.bridge.lock().unwrap().ping(Instant::now());
            host.post(ping.to_page_script());
        }
        cx.notify();
    }

    /// The island goes first, then the window (see `IslandHost::close`).
    fn quit(&mut self, cx: &mut App) {
        let island_closed = self.host.take().is_none_or(IslandHost::close);
        self.shared
            .report("quit", json!({ "island_closed": island_closed }));
        cx.quit();
    }
}

fn bar_button(id: &'static str, label: String) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .w(px(120.))
        .h(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .bg(rgb(0x1e1f24))
        .text_sm()
        .cursor_pointer()
        .child(label)
}

impl Render for IslandView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity: Entity<Self> = cx.entity();
        let status = format!(
            "{} · ada mesajı: {} · {}",
            self.decision.label(),
            self.page_messages,
            self.page_size
        );
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .child(
                // The native top bar. Fixed places and flat colours: ci/matrix.sh clicks the
                // buttons and checks pixels.
                div()
                    .flex_none()
                    .h(px(TOP_BAR_HEIGHT))
                    .w_full()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .bg(rgb(0x3e63dd))
                    .child(
                        bar_button("native-btn", format!("Yerel tık: {}", self.native_clicks))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.native_clicks += 1;
                                this.shared
                                    .report("native_click", json!({ "n": this.native_clicks }));
                                cx.notify();
                            })),
                    )
                    .child(
                        bar_button("quit-btn", "Kapat".into())
                            .on_click(cx.listener(|this, _, _, cx| this.quit(cx))),
                    )
                    .child(div().text_sm().child(status)),
            )
            .child(
                canvas(
                    move |bounds, window, cx| {
                        entity.update(cx, |this, _| this.place(bounds, window))
                    },
                    |_, _, _, _| {},
                )
                .flex_1()
                .w_full(),
            )
    }
}

pub fn main() {
    let started = Instant::now();
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("faustian-island-linux: {e}\n{USAGE}");
            std::process::exit(2);
        }
    };
    #[cfg(feature = "test-hooks")]
    if let Some(m) = args.mutate {
        s1_bridge::mutate::set(m);
        eprintln!("faustian-island-linux: fault on purpose: {}", m.name());
    }
    let shared = Arc::new(Shared {
        started,
        pending_bounds: Mutex::new(None),
        bridge: Mutex::new(BridgeSession::new(
            Policy::new(page::KIND, &["probe"], false),
            Platform::Linux,
        )),
        test: args
            .bridge_test
            .then(|| Mutex::new(BridgeTest::new(Platform::Linux, started))),
    });
    let session = Session::from_env(|name| std::env::var(name).ok());
    let decision = match decide(args.backend, session) {
        Ok(d) => d,
        Err(e) => {
            shared.report(
                "backend_error",
                json!({ "setting": args.backend.as_str(), "msg": e.to_string() }),
            );
            eprintln!("faustian-island-linux: {e}");
            std::process::exit(3);
        }
    };
    shared.report(
        "backend",
        json!({
            "setting": args.backend.as_str(),
            "session_wayland": session.wayland,
            "session_x11": session.x11,
            "backend": decision.backend.as_str(),
            "via_xwayland": decision.via_xwayland,
            "islands": decision.islands,
        }),
    );

    // The XWayland mode: allow GPUI exactly one backend, so on a Wayland session with an X
    // server it connects to that X server instead of the compositor.
    let modes = match decision.backend {
        Backend::X11 => WindowingModes::X11,
        Backend::Wayland => WindowingModes::WAYLAND,
    };
    gpui_platform::linux(modes).run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(900.), px(600.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(WINDOW_TITLE.into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let (to_view, mut from_island) = mpsc::unbounded::<String>();
        let view_shared = shared.clone();
        #[cfg(feature = "test-hooks")]
        let close_stall = args.close_stall;
        let opened = cx.open_window(options, move |window: &mut Window, cx: &mut App| {
            view_shared.report("window_open", json!({}));
            let frame_shared = view_shared.clone();
            window.on_next_frame(move |_, _| frame_shared.report("first_frame", json!({})));
            cx.new(|cx: &mut Context<IslandView>| {
                cx.spawn(async move |this, cx| {
                    while let Some(body) = from_island.next().await {
                        if this
                            .update(cx, |this, cx| this.on_page_message(&body, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                IslandView {
                    decision,
                    shared: view_shared,
                    to_view,
                    host: None,
                    host_failed: false,
                    #[cfg(feature = "test-hooks")]
                    close_stall,
                    last_rect: None,
                    seq: 0,
                    native_clicks: 0,
                    page_messages: 0,
                    page_size: "…".into(),
                }
            })
        });
        let exit_after = args.exit_after;
        let shared = shared.clone();
        cx.spawn(async move |cx| {
            let window = match opened.await {
                Ok(w) => w,
                Err(e) => {
                    shared.report(
                        "error",
                        json!({ "stage": "open_window", "msg": e.to_string() }),
                    );
                    cx.update(|cx| cx.quit());
                    return;
                }
            };
            if shared.test.is_some() {
                let deadline = exit_after.map(|after| started + after);
                drive_bridge_test(&shared, window, deadline, cx).await;
                return;
            }
            if let Some(after) = exit_after {
                cx.background_executor().timer(after).await;
                shared.report("timeout_quit", json!({}));
                let _ = window.update(cx, |view, _, cx| view.quit(cx));
            }
        })
        .detach();
    });
    std::process::exit(EXIT_CODE.load(Ordering::SeqCst));
}

/// `--bridge-test`: ticks the test, runs what it asks for, and quits with its verdict.
async fn drive_bridge_test(
    shared: &Shared,
    window: gpui::WindowHandle<IslandView>,
    deadline: Option<Instant>,
    cx: &mut gpui::AsyncApp,
) {
    let test = shared.test.as_ref().expect("bridge test mode");
    loop {
        cx.background_executor()
            .timer(Duration::from_millis(20))
            .await;
        let now = Instant::now();
        let (actions, report) = {
            let mut test = test.lock().unwrap();
            let actions = test.tick(now);
            (actions, test.finished().cloned())
        };
        let timed_out = report.is_none() && deadline.is_some_and(|d| now >= d);
        let _ = window.update(cx, |view, _, cx| {
            if let Some(host) = &view.host {
                for action in actions {
                    match action {
                        Action::Post(script) => host.post(script),
                        Action::Load(url) => host.load_url(url),
                    }
                }
            }
            if let Some(report) = &report {
                shared.report("bridge_test", json!(report));
                EXIT_CODE.store(if report.pass { 0 } else { 1 }, Ordering::SeqCst);
                view.quit(cx);
            } else if timed_out {
                shared.report("bridge_test_timeout", json!({}));
                EXIT_CODE.store(1, Ordering::SeqCst);
                view.quit(cx);
            }
        });
        if report.is_some() || timed_out {
            return;
        }
    }
}
