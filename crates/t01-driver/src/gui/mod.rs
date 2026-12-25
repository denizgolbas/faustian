//! The demo app: one GPUI window, a native top bar, a web island below it, and (feature
//! `automation`) the driver.
//!
//! One foreground task owns the island, the bridge session and the driver connection. It
//! sleeps on one channel ([`Msg`]) that the driver's reader thread, the island's engine
//! callbacks and the app's own job all feed, so nothing polls: the task runs when something
//! arrived. Native input from the driver enters through `Window::dispatch_event` /
//! `dispatch_keystroke`, the path OS events take after translation; no real mouse or keyboard,
//! and the window never comes to the front (macOS: `--hidden`, never shown, frames drawn by hand).
//!
//! The driver's state ([`Core`]: element registry, event log, waits) and the connection exist
//! only in a build with the feature `automation`; a plain build compiles them out (the
//! `tagged` registry canvases, the end-of-frame canvas, the event log), so it holds no socket,
//! no driver commands, no page script and no registry (ci/marker.sh).

#[cfg(feature = "automation")]
use std::{cell::RefCell, collections::HashMap};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    AnyWindowHandle, App, AppContext as _, AsyncApp, Bounds, Context, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, WindowBounds, WindowHandle,
    WindowOptions, canvas, div, px, rgb, size,
};
#[cfg(feature = "automation")]
use gpui::{
    Keystroke, Modifiers, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, Task, point,
};
use raw_window_handle::HasWindowHandle;
#[cfg(any(target_os = "macos", windows))]
use raw_window_handle::{HandleError, RawWindowHandle, WindowHandle as RawHandle};
use s1_bridge::{
    origin::Platform,
    session::{Inbound, Session},
};
use serde_json::{Value, json};
use t01_driver::page;
#[cfg(feature = "automation")]
use t01_driver::{
    core::Core,
    proto::{Node, Request},
};

#[cfg(target_os = "linux")]
#[path = "linux_island.rs"]
mod island;
#[cfg(any(target_os = "macos", windows))]
#[path = "wry_island.rs"]
mod island;
#[cfg(target_os = "macos")]
mod mac_pump;

/// Height of the native top bar (logical px). `scenario::TOP_BAR` must match.
pub const TOP_BAR: f32 = 48.0;
/// The delayed job behind `top.start`, on the app's own clock. `scenario::JOB_MS` must match.
const JOB: Duration = Duration::from_millis(300);
const DEFAULT_EXIT_AFTER: Duration = Duration::from_secs(180);

/// Everything the app's task wakes up for.
pub enum Msg {
    /// A call from the runner (reader thread).
    #[cfg(feature = "automation")]
    Driver(Request),
    /// The runner went away.
    #[cfg(feature = "automation")]
    Closed,
    /// A page → host bridge message and the URL the engine gave for it.
    Page { from: String, raw: String },
    /// The island's navigation or new-window rule refused this URL.
    Denied(String),
    /// The island slot moved or changed size.
    Bounds(Slot),
    /// Something changed that needs a frame (hidden macOS draws by hand).
    Wake,
    /// The deadline of a driver call (a wait, an island call, an eval) passed.
    #[cfg(feature = "automation")]
    Expire(u64),
}

pub type Sink = mpsc::UnboundedSender<Msg>;

/// The island's place in the window, logical px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub scale: f32,
}

/// A raw window handle as a `HasWindowHandle` for wry.
#[cfg(any(target_os = "macos", windows))]
pub struct Parent(pub RawWindowHandle);

#[cfg(any(target_os = "macos", windows))]
impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<RawHandle<'_>, HandleError> {
        // SAFETY: the handle comes from GPUI's live window, which outlives the island.
        Ok(unsafe { RawHandle::borrow_raw(self.0) })
    }
}

struct Args {
    #[cfg(feature = "automation")]
    automation: Option<t01_driver::conn::Target>,
    hidden: bool,
    exit_after: Duration,
}

fn parse_args() -> Result<Args, String> {
    #[cfg(feature = "automation")]
    let (mut addr, mut home) = (None::<std::net::SocketAddr>, None::<std::path::PathBuf>);
    let mut args = Args {
        #[cfg(feature = "automation")]
        automation: None,
        hidden: false,
        exit_after: DEFAULT_EXIT_AFTER,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().ok_or(format!("{k} needs a value"));
        match k.as_str() {
            "--hidden" => args.hidden = true,
            "--exit-after-ms" => {
                args.exit_after = Duration::from_millis(v()?.parse().map_err(|_| "a number")?)
            }
            #[cfg(feature = "automation")]
            "--automation" => addr = Some(v()?.parse().map_err(|e| format!("--automation: {e}"))?),
            #[cfg(feature = "automation")]
            "--automation-home" => home = Some(v()?.into()),
            #[cfg(feature = "test-hooks")]
            "--mutate" => {
                let name = v()?;
                let m = t01_driver::mutate::Mutation::parse(&name)
                    .ok_or(format!("no fault named {name:?}"))?;
                t01_driver::mutate::set(m);
                eprintln!("faustian-t01: fault on purpose: {name}");
            }
            _ => return Err(format!("unknown argument {k}")),
        }
    }
    #[cfg(feature = "automation")]
    match (addr, home) {
        (Some(addr), Some(home)) => {
            // After the loop: a fault named later on the line applies here too.
            t01_driver::conn::check_addr(&addr)?;
            args.automation = Some(t01_driver::conn::Target { addr, home });
        }
        (None, None) => {}
        _ => return Err("--automation and --automation-home go together".into()),
    }
    Ok(args)
}

/// State shared by the view (render), the app task and the driver.
struct Shared {
    #[cfg(feature = "automation")]
    core: RefCell<Core>,
    #[cfg(feature = "automation")]
    outbox: RefCell<Option<t01_driver::conn::Outbox>>,
    /// Each open driver call's deadline timer; dropping it cancels it. Removed as soon as the
    /// call is answered, so no stale deadline ever wakes the app.
    #[cfg(feature = "automation")]
    deadlines: RefCell<HashMap<u64, Task<()>>>,
    sink: Sink,
    started: Instant,
}

impl Shared {
    /// Sends the driver's ready replies and cancels their deadlines.
    #[cfg(feature = "automation")]
    fn flush(&self) {
        let out = self.core.borrow_mut().take_out();
        if out.is_empty() {
            return;
        }
        let mut deadlines = self.deadlines.borrow_mut();
        for r in &out {
            deadlines.remove(&r.re);
        }
        drop(deadlines);
        if let Some(o) = self.outbox.borrow().as_ref() {
            for r in &out {
                o.send(r);
            }
        }
    }

    /// Arms the deadline of call `re`: after `after`, the call fails by name unless answered.
    #[cfg(feature = "automation")]
    fn deadline(&self, re: u64, after: Duration, cx: &mut AsyncApp) {
        let sink = self.sink.clone();
        let task = cx.spawn(async move |cx| {
            cx.background_executor().timer(after).await;
            let _ = sink.unbounded_send(Msg::Expire(re));
        });
        if t01_driver::mutate::on(t01_driver::mutate::Mutation::Paced) {
            // The old behaviour: the timer outlives its call and wakes the app later.
            task.detach();
            return;
        }
        self.deadlines.borrow_mut().insert(re, task);
    }

    /// An island call's deadline (none under the `no-island-deadline` fault).
    #[cfg(feature = "automation")]
    fn island_deadline(&self, re: u64, after: Duration, cx: &mut AsyncApp) {
        if !t01_driver::mutate::on(t01_driver::mutate::Mutation::NoIslandDeadline) {
            self.deadline(re, after, cx);
        }
    }

    /// The app says `name` happened (the driver's event log; nothing without automation).
    #[cfg_attr(not(feature = "automation"), allow(unused_variables))]
    fn emit(&self, name: &str, data: Value) {
        #[cfg(feature = "automation")]
        {
            self.core.borrow_mut().emit(name, data, Instant::now());
            self.flush();
        }
    }
}

struct Demo {
    shared: Rc<Shared>,
    input_focus: FocusHandle,
    count: u32,
    status: SharedString,
    input: String,
    island_said: SharedString,
    last_slot: Option<Slot>,
}

impl Demo {
    fn start_job(&mut self, cx: &mut Context<Self>) {
        self.count += 1;
        let n = self.count;
        self.status = format!("running {n}").into();
        cx.notify();
        let shared = self.shared.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(JOB).await;
            let _ = this.update(cx, |this, cx| {
                this.status = format!("done {n}").into();
                cx.notify();
            });
            shared.emit("job.done", json!({ "n": n }));
            let _ = shared.sink.unbounded_send(Msg::Wake);
        })
        .detach();
    }

    fn on_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if k.key == "backspace" {
            self.input.pop();
        } else if let Some(ch) = &k.key_char
            && !k.modifiers.platform
            && !k.modifiers.control
        {
            self.input.push_str(ch);
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }
}

/// Wraps `el` so each drawn frame records it in the driver's registry with its bounds.
#[cfg(feature = "automation")]
fn tagged<E: ParentElement + Styled>(
    shared: &Rc<Shared>,
    el: E,
    test_id: &'static str,
    role: &'static str,
    text: &str,
    focused: bool,
) -> E {
    let shared = shared.clone();
    let text = text.to_string();
    el.relative().child(
        canvas(
            move |b: Bounds<gpui::Pixels>, _, _| {
                shared.core.borrow_mut().record(Node {
                    test_id: test_id.into(),
                    role: role.into(),
                    text,
                    bounds: [
                        b.origin.x.into(),
                        b.origin.y.into(),
                        b.size.width.into(),
                        b.size.height.into(),
                    ],
                    focused,
                    enabled: true,
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
}

/// Without automation there is no registry: the element as is.
#[cfg(not(feature = "automation"))]
fn tagged<E>(_: &Rc<Shared>, el: E, _: &str, _: &str, _: &str, _: bool) -> E {
    el
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = &self.shared;
        let focused = self.input_focus.is_focused(window);
        let count = self.count.to_string();
        let start = tagged(
            s,
            div()
                .id("start")
                .px_3()
                .py_1()
                .rounded_md()
                .bg(rgb(0x3a6ea5))
                .child("Start")
                .on_click(cx.listener(|this, _, _, cx| this.start_job(cx))),
            "top.start",
            "button",
            "Start",
            false,
        );
        let input = tagged(
            s,
            div()
                .id("input")
                .track_focus(&self.input_focus)
                .w(px(180.))
                .h(px(28.))
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(if focused { 0x6aa0e0 } else { 0x555555 }))
                .bg(rgb(0x2a2c31))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        window.focus(&this.input_focus, cx);
                        cx.notify();
                    }),
                )
                .on_key_down(cx.listener(|this, e, _, cx| this.on_key(e, cx)))
                .child(SharedString::from(self.input.clone())),
            "top.input",
            "textbox",
            &self.input,
            focused,
        );
        #[cfg(feature = "automation")]
        let shared = s.clone();
        let sink = s.sink.clone();
        let last_slot = self.last_slot;
        let scale = window.scale_factor();
        // The island's slot: its bounds go to the app task, which moves the web view.
        let slot = div().flex_1().w_full().child(
            canvas(
                move |b: Bounds<gpui::Pixels>, _, _| {
                    let slot = Slot {
                        x: b.origin.x.into(),
                        y: b.origin.y.into(),
                        w: b.size.width.into(),
                        h: b.size.height.into(),
                        scale,
                    };
                    #[cfg(feature = "automation")]
                    {
                        shared.core.borrow_mut().island_origin = (slot.x, slot.y);
                    }
                    if last_slot != Some(slot) {
                        let _ = sink.unbounded_send(Msg::Bounds(slot));
                    }
                },
                |_, _, _, _| {},
            )
            .size_full(),
        );
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1d1f23))
            .text_color(rgb(0xe6e6e6))
            .text_size(px(14.))
            .child(
                div()
                    .h(px(TOP_BAR))
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .bg(rgb(0x2b2e34))
                    .child(start)
                    .child(tagged(
                        s,
                        div().child(count.clone()),
                        "top.count",
                        "label",
                        &count,
                        false,
                    ))
                    .child(tagged(
                        s,
                        div().w(px(80.)).child(self.status.clone()),
                        "top.status",
                        "label",
                        &self.status,
                        false,
                    ))
                    .child(input)
                    .child(tagged(
                        s,
                        div().child(self.island_said.clone()),
                        "top.island",
                        "label",
                        &self.island_said,
                        false,
                    )),
            )
            .child(slot);
        // Painted last: by then every tagged element of this frame has been recorded.
        #[cfg(feature = "automation")]
        let root = {
            let end = s.clone();
            root.child(
                canvas(
                    |_, _, _| {},
                    move |_, _, _, _| {
                        end.core.borrow_mut().end_frame(Instant::now());
                        end.flush();
                    },
                )
                .absolute()
                .size_0(),
            )
        };
        root
    }
}

/// The app task's own state.
struct Host {
    shared: Rc<Shared>,
    window: WindowHandle<Demo>,
    session: Session,
    island: Option<island::Island>,
    #[cfg(feature = "automation")]
    automation: bool,
    #[cfg(target_os = "macos")]
    pump: Option<mac_pump::FramePump>,
}

impl Host {
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    fn any(&self) -> AnyWindowHandle {
        self.window.into()
    }

    /// Draws a frame where the platform will not (hidden macOS).
    fn frame(&self) {
        #[cfg(target_os = "macos")]
        if let Some(p) = &self.pump {
            p.display();
        }
    }

    fn post(&self, script: &str) {
        if let Some(i) = &self.island {
            i.post(script);
        }
    }

    fn on_page(&mut self, from: &str, raw: &str, cx: &mut AsyncApp) {
        let got = self.session.receive(from, raw, Instant::now());
        if let Some(reply) = &got.reply {
            self.post(&reply.to_page_script());
        }
        match got.inbound {
            Inbound::Hello(_) => {
                #[cfg(feature = "automation")]
                if self.automation {
                    self.post(&page::driver_js(driver_fault()));
                }
                self.shared.emit("island.hello", json!({}));
            }
            Inbound::Ready(r) => self
                .shared
                .emit("island.ready", json!({"paintedMs": r.painted_ms})),
            #[cfg(not(feature = "automation"))]
            Inbound::Reply(_) => {}
            #[cfg(feature = "automation")]
            Inbound::Reply(env) => {
                if t01_driver::mutate::on(t01_driver::mutate::Mutation::IslandMute) {
                    return;
                }
                let err = env
                    .err
                    .as_ref()
                    .map(|e| format!("{:?}: {}", e.code, e.msg.clone().unwrap_or_default()));
                self.shared.core.borrow_mut().island_reply(
                    env.re.unwrap_or(0),
                    env.ok == Some(true),
                    env.b,
                    err,
                );
                self.shared.flush();
            }
            Inbound::App(env) => match env.t.as_str() {
                // The `drv` area is only allowed (and only named) in automation builds.
                #[cfg(feature = "automation")]
                "drv.attached" => self
                    .shared
                    .emit("island.attached", env.b.unwrap_or(Value::Null)),
                #[cfg(feature = "automation")]
                "drv.evalResult" => {
                    if t01_driver::mutate::on(t01_driver::mutate::Mutation::IslandMute) {
                        return;
                    }
                    let b = env.b.unwrap_or(Value::Null);
                    self.shared.core.borrow_mut().eval_result(&b);
                    self.shared.flush();
                }
                "demo.greet" => {
                    let b = env.b.unwrap_or(Value::Null);
                    let text: SharedString = b["text"].as_str().unwrap_or("").to_string().into();
                    let _ = self.window.update(cx, |demo, _, cx| {
                        demo.island_said = text;
                        cx.notify();
                    });
                    self.shared.emit("island.greet", b);
                    self.frame();
                }
                other => eprintln!("faustian-t01: page message {other} not handled"),
            },
            Inbound::Pong { .. } => {}
            #[cfg(feature = "automation")]
            Inbound::Dropped(s1_bridge::session::Refusal::Rate) => {
                // Over the bridge's rate limit: the message was not read, so an island call
                // may have lost its answer. Every one in flight fails by name, never silence.
                self.shared.core.borrow_mut().rate_dropped();
                self.shared.flush();
            }
            Inbound::Dropped(why) => eprintln!("faustian-t01: page message dropped: {why:?}"),
        }
    }

    #[cfg(feature = "automation")]
    fn on_driver(&mut self, req: Request, cx: &mut AsyncApp) {
        use t01_driver::{
            core::{IslandCall, eval_script, nonce},
            mutate::{Mutation, on},
            proto::{Cond, Response},
        };
        let (re, p) = (req.id, req.p);
        let s = self.shared.clone();
        let reply = |r: Response| {
            s.core.borrow_mut().reply(r);
            s.flush();
        };
        let str_of = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match req.m.as_str() {
            "query" => {
                let nodes = s.core.borrow().query(&p);
                reply(Response::ok(re, json!(nodes)));
            }
            "tree" => {
                let c = s.core.borrow();
                let r = json!({
                    "frame": c.frame(),
                    "nodes": c.nodes(),
                    "island_origin": [c.island_origin.0, c.island_origin.1],
                });
                drop(c);
                reply(Response::ok(re, r));
            }
            "events" => {
                let after = p["after"].as_u64().unwrap_or(0);
                let ev: Vec<_> = s
                    .core
                    .borrow()
                    .events()
                    .filter(|e| e.seq > after)
                    .cloned()
                    .collect();
                reply(Response::ok(re, json!(ev)));
            }
            "click" => match self.click(&str_of("test_id"), cx) {
                Ok(r) => reply(Response::ok(re, r)),
                Err((code, msg)) => reply(Response::err(re, code, msg)),
            },
            "type" => {
                let id = str_of("test_id");
                if !id.is_empty()
                    && let Err((code, msg)) = self.click(&id, cx)
                {
                    return reply(Response::err(re, code, msg));
                }
                let seq = s.core.borrow().seq();
                for ch in str_of("text").chars() {
                    let key = if ch == ' ' {
                        "space".to_string()
                    } else {
                        ch.to_lowercase().to_string()
                    };
                    let ks = Keystroke {
                        modifiers: Modifiers::default(),
                        key,
                        key_char: Some(ch.to_string()),
                    };
                    let _ = cx.update_window(self.any(), |_, window, cx| {
                        window.dispatch_keystroke(ks, cx);
                    });
                }
                self.frame();
                reply(Response::ok(re, json!({"seq": seq})));
            }
            "key" => {
                let keys = str_of("keys");
                let seq = s.core.borrow().seq();
                let done = cx.update_window(self.any(), |_, window, cx| {
                    let os = cx.platform_info().os;
                    Keystroke::parse_with_os(&keys, os)
                        .map(|ks| window.dispatch_keystroke(ks, cx))
                        .map_err(|e| e.to_string())
                });
                self.frame();
                match done {
                    Ok(Ok(handled)) => {
                        reply(Response::ok(re, json!({"seq": seq, "handled": handled})))
                    }
                    Ok(Err(e)) => reply(Response::err(re, "bad_request", e)),
                    Err(e) => reply(Response::err(re, "window", e.to_string())),
                }
            }
            "wait_for" => {
                let cond = match serde_json::from_value::<Cond>(p["cond"].clone()) {
                    Ok(c) => c,
                    Err(e) => return reply(Response::err(re, "bad_request", e.to_string())),
                };
                let timeout = Duration::from_millis(p["timeout_ms"].as_u64().unwrap_or(10_000));
                let open = s.core.borrow_mut().wait(re, cond, Instant::now());
                s.flush();
                if !open {
                    return;
                }
                // The deadline is the wait's only timer (cancelled when it is answered);
                // frames and events end it otherwise.
                s.deadline(re, timeout, cx);
                if on(Mutation::RedrawPoll) {
                    // A frame poller: redraw every 5 ms while a wait is open.
                    let (s, window, sink) = (s.clone(), self.window, s.sink.clone());
                    cx.spawn(async move |cx| {
                        while s.core.borrow().waits_open() > 0 {
                            cx.background_executor()
                                .timer(Duration::from_millis(5))
                                .await;
                            let _ = window.update(cx, |_, _, cx| cx.notify());
                            let _ = sink.unbounded_send(Msg::Wake);
                        }
                    })
                    .detach();
                }
                if on(Mutation::TickPoll) {
                    // A poller through app events: a `tick` every 5 ms while a wait is open.
                    let s = s.clone();
                    cx.spawn(async move |cx| {
                        while s.core.borrow().waits_open() > 0 {
                            cx.background_executor()
                                .timer(Duration::from_millis(5))
                                .await;
                            s.emit("tick", json!({}));
                        }
                    })
                    .detach();
                }
                if on(Mutation::PollWait) {
                    let s = s.clone();
                    cx.spawn(async move |cx| {
                        while s.core.borrow().waits_open() > 0 {
                            cx.background_executor()
                                .timer(Duration::from_millis(5))
                                .await;
                            s.core.borrow_mut().poll(Instant::now());
                            s.flush();
                        }
                    })
                    .detach();
                }
            }
            "island.query" | "island.click" | "island.type" | "island.wait_for" => {
                if self.island.is_none() {
                    return reply(Response::err(re, "no_island", "the island is not up"));
                }
                let mut limit = island_limit(&p);
                let (t, body, shift) = match req.m.as_str() {
                    "island.query" => ("drv.query", json!({"selector": str_of("selector")}), true),
                    "island.click" => ("drv.click", json!({"selector": str_of("selector")}), false),
                    "island.type" => (
                        "drv.type",
                        json!({"selector": str_of("selector"), "text": str_of("text")}),
                        false,
                    ),
                    _ => {
                        let ms = p["timeout_ms"].as_u64().unwrap_or(10_000);
                        // The page ends the wait at `ms`; the host's deadline is a little later.
                        limit = Duration::from_millis(ms) + ISLAND_CALL_SLACK;
                        (
                            "drv.wait",
                            json!({
                                "selector": str_of("selector"),
                                "text": p.get("text").cloned().unwrap_or(Value::Null),
                                "timeoutMs": ms,
                            }),
                            false,
                        )
                    }
                };
                let env = self.session.request(t, Some(body));
                s.core.borrow_mut().island_sent(
                    env.id.unwrap_or(0),
                    IslandCall {
                        re,
                        shift_rects: shift,
                    },
                );
                s.island_deadline(re, limit, cx);
                self.post(&env.to_page_script());
            }
            "island.eval" => {
                if self.island.is_none() {
                    return reply(Response::err(re, "no_island", "the island is not up"));
                }
                // A fresh random nonce per call: a page cannot answer an eval it was not sent.
                let n = nonce();
                s.core.borrow_mut().eval_sent(re, n);
                s.island_deadline(re, island_limit(&p), cx);
                self.post(&eval_script(n, &str_of("js")));
            }
            "quit" => {
                reply(Response::ok(re, json!({})));
                if let Some(o) = s.outbox.borrow_mut().take() {
                    o.close();
                }
                if on(Mutation::QuitStays) {
                    return;
                }
                // GPUI's quit on macOS always exits 0 and runs late (wqeph2 issue 6).
                std::process::exit(0);
            }
            other => reply(Response::err(re, "unknown_method", other.to_string())),
        }
        let _ = on;
    }

    /// A left click at the element's centre, through the window's input dispatch.
    #[cfg(feature = "automation")]
    fn click(&mut self, test_id: &str, cx: &mut AsyncApp) -> Result<Value, (&'static str, String)> {
        use t01_driver::mutate::{Mutation, on};
        let node = self.shared.core.borrow().find(test_id).cloned().ok_or((
            "not_found",
            format!("no element {test_id} in the last frame"),
        ))?;
        let (mut x, y) = node.center();
        if on(Mutation::ClickOff) {
            x -= 400.0;
        }
        let seq = self.shared.core.borrow().seq();
        let position = point(px(x), px(y));
        cx.update_window(self.any(), |_, window, cx| {
            let m = Modifiers::default();
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position,
                    pressed_button: None,
                    modifiers: m,
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: m,
                    click_count: 1,
                    first_mouse: false,
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: m,
                    click_count: 1,
                }),
                cx,
            );
        })
        .map_err(|e| ("window", e.to_string()))?;
        self.frame();
        Ok(json!({"x": x, "y": y, "seq": seq}))
    }
}

pub fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("faustian-t01: {e}");
            std::process::exit(2);
        }
    };
    let (sink, rx) = mpsc::unbounded::<Msg>();
    let shared = Rc::new(Shared {
        #[cfg(feature = "automation")]
        core: RefCell::new(Core::new()),
        #[cfg(feature = "automation")]
        outbox: RefCell::new(None),
        #[cfg(feature = "automation")]
        deadlines: RefCell::new(HashMap::new()),
        sink: sink.clone(),
        started: Instant::now(),
    });
    // The driver connection is made and both sides proven before any window or GUI library
    // starts: a refused run never draws anything.
    #[cfg(feature = "automation")]
    let is_auto = match &args.automation {
        Some(t) => match start_driver(t, &sink) {
            Ok(o) => {
                *shared.outbox.borrow_mut() = Some(o);
                true
            }
            Err(e) => {
                eprintln!("faustian-t01: {e}");
                std::process::exit(3);
            }
        },
        None => false,
    };
    #[cfg(not(feature = "automation"))]
    let is_auto = false;

    #[cfg(target_os = "linux")]
    let app = gpui_platform::linux(gpui::WindowingModes::X11);
    #[cfg(not(target_os = "linux"))]
    let app = gpui_platform::application();
    #[cfg(target_os = "macos")]
    let app = if args.hidden {
        app.with_windowing(gpui::WindowingRequest::Headless)
    } else {
        app
    };
    let hidden = args.hidden;
    let exit_after = args.exit_after;
    app.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(900.), px(560.)), cx);
        #[cfg_attr(not(feature = "automation"), allow(unused_mut))]
        let mut options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            show: !hidden,
            focus: false,
            ..Default::default()
        };
        // GPUI paces an inactive window (never active here: hidden, never focused) to one
        // frame per 33.3 ms, and does the same in Low Power Mode or under heat. Under the
        // driver every frame counts (waits wake on frames), so none of these apply.
        #[cfg(feature = "automation")]
        if is_auto && !t01_driver::mutate::on(t01_driver::mutate::Mutation::Paced) {
            options.inactive_frame_interval = None;
            options.low_power_frame_interval = None;
            options.thermal_frame_interval = None;
        }
        let view_shared = shared.clone();
        let opened = cx.open_window(options, move |_, cx| {
            cx.new(|cx| Demo {
                shared: view_shared,
                input_focus: cx.focus_handle(),
                count: 0,
                status: "idle".into(),
                input: String::new(),
                island_said: SharedString::default(),
                last_slot: None,
            })
        });
        // Always armed: an unattended run never leaves a window behind.
        cx.spawn(async move |cx| {
            cx.background_executor().timer(exit_after).await;
            eprintln!("faustian-t01: exit after {exit_after:?}");
            cx.update(|cx| cx.quit());
            std::process::exit(4);
        })
        .detach();
        cx.spawn(async move |cx| match opened.await {
            Ok(window) => run(window, shared, rx, is_auto, cx).await,
            Err(e) => {
                eprintln!("faustian-t01: open window: {e}");
                std::process::exit(5);
            }
        })
        .detach();
    });
}

/// Checks the scratch home, takes the runner's one-time token, connects and checks it.
#[cfg(feature = "automation")]
fn start_driver(
    target: &t01_driver::conn::Target,
    sink: &Sink,
) -> Result<t01_driver::conn::Outbox, String> {
    use t01_driver::conn;
    let app_token = conn::check_home(&target.home, &conn::real_homes())?;
    let runner_token = conn::take_runner_token(&target.home)?;
    let (to_app, closed) = (sink.clone(), sink.clone());
    conn::connect(
        target,
        &app_token,
        &runner_token,
        move |req| {
            let _ = to_app.unbounded_send(Msg::Driver(req));
        },
        move || {
            let _ = closed.unbounded_send(Msg::Closed);
        },
    )
    .map_err(|e| format!("driver: {e}"))
}

/// The page-side fault named by `--mutate` (a `test-hooks` build), for the driver script.
#[cfg(feature = "automation")]
fn driver_fault() -> Option<&'static str> {
    use t01_driver::mutate::{Mutation, on};
    [
        Mutation::IslandPoll,
        Mutation::IslandPollCounted,
        Mutation::TypeNoEvents,
    ]
    .into_iter()
    .find(|m| on(*m))
    .map(|m| m.name())
}

/// An island call's deadline in the app (a page that never answers fails the call by name).
#[cfg(feature = "automation")]
const ISLAND_CALL: Duration = Duration::from_secs(10);

/// An island call's deadline: `deadline_ms` if the call gives one, else [`ISLAND_CALL`].
#[cfg(feature = "automation")]
fn island_limit(p: &Value) -> Duration {
    p["deadline_ms"]
        .as_u64()
        .map_or(ISLAND_CALL, Duration::from_millis)
}
#[cfg(feature = "automation")]
const ISLAND_CALL_SLACK: Duration = Duration::from_secs(2);

async fn run(
    window: WindowHandle<Demo>,
    shared: Rc<Shared>,
    mut rx: mpsc::UnboundedReceiver<Msg>,
    is_auto: bool,
    cx: &mut AsyncApp,
) {
    let any: AnyWindowHandle = window.into();
    let raw = cx
        .update_window(any, |_, window, _| {
            HasWindowHandle::window_handle(window).map(|h| h.as_raw())
        })
        .ok()
        .and_then(Result::ok);
    let Some(raw) = raw else {
        eprintln!("faustian-t01: no raw window handle");
        std::process::exit(5);
    };
    let mut host = Host {
        shared: shared.clone(),
        window,
        session: Session::new(page::policy(is_auto), Platform::current()),
        island: None,
        #[cfg(feature = "automation")]
        automation: is_auto,
        #[cfg(target_os = "macos")]
        pump: mac_pump::FramePump::new(raw),
    };
    host.frame();

    while let Some(msg) = rx.next().await {
        match msg {
            Msg::Bounds(slot) => {
                let _ = window.update(cx, |demo, _, _| demo.last_slot = Some(slot));
                match host.island.as_mut() {
                    Some(i) => i.set_bounds(slot),
                    None => {
                        let started = Instant::now();
                        match island::Island::create(raw, slot, shared.sink.clone()) {
                            Ok(i) => {
                                host.island = Some(i);
                                shared.emit(
                                    "island.created",
                                    json!({
                                        "ms": started.elapsed().as_secs_f64() * 1e3,
                                        "since_start_ms": shared.started.elapsed().as_secs_f64() * 1e3,
                                    }),
                                );
                            }
                            Err(e) => {
                                eprintln!("faustian-t01: {e}");
                                shared.emit("island.failed", json!({"msg": e}));
                            }
                        }
                    }
                }
            }
            Msg::Page { from, raw } => host.on_page(&from, &raw, cx),
            Msg::Denied(url) => shared.emit("island.denied", json!({"url": url})),
            Msg::Wake => {}
            #[cfg(feature = "automation")]
            Msg::Expire(re) => {
                shared.deadlines.borrow_mut().remove(&re);
                shared.core.borrow_mut().expire(re, Instant::now());
                shared.flush();
            }
            #[cfg(feature = "automation")]
            Msg::Driver(req) => host.on_driver(req, cx),
            #[cfg(feature = "automation")]
            Msg::Closed => {
                eprintln!("faustian-t01: the runner went away");
                std::process::exit(1);
            }
        }
        host.frame();
    }
}
