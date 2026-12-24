//! The spike's window: a native top bar drawn by GPUI and, below it, the island.
//! Every event is one JSON object per line on stdout; `ci/matrix.sh` reads them.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    TitlebarOptions, Window, WindowBounds, WindowOptions, WindowingModes, canvas, div, px, rgb,
    size,
};
use s1_island_linux::{
    TOP_BAR_HEIGHT, WINDOW_TITLE,
    args::{USAGE, parse_args},
    backend::{Backend, Decision, Session, decide},
    geometry::{PhysRect, page_matches, to_physical},
    host::IslandHost,
};
use serde_json::{Value, json};
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// State both threads touch: the GPUI thread writes what it asked for, the island thread
/// stamps the answer the moment the page's message arrives.
struct Shared {
    started: Instant,
    /// The last bounds sent and not yet confirmed by a `resize` from the page.
    pending_bounds: Mutex<Option<(u64, PhysRect, Instant)>>,
    ping_sent: Mutex<Option<Instant>>,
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

    /// Runs on the island thread for every message from the page.
    fn on_page_message(&self, body: &str) {
        let now = Instant::now();
        let msg: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        self.report("island_msg", json!({ "msg": msg }));
        match msg["t"].as_str() {
            Some("ready" | "resize") => {
                let (w, h, dpr) = (
                    msg["w"].as_f64().unwrap_or(0.0),
                    msg["h"].as_f64().unwrap_or(0.0),
                    msg["dpr"].as_f64().unwrap_or(1.0),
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
            Some("pong") => {
                if let Some(sent) = self.ping_sent.lock().unwrap().take() {
                    self.report("ping_rtt", json!({ "us": (now - sent).as_micros() as u64 }));
                }
            }
            _ => {}
        }
    }
}

struct IslandView {
    decision: Decision,
    shared: Arc<Shared>,
    to_view: mpsc::UnboundedSender<String>,
    host: Option<IslandHost>,
    host_failed: bool,
    /// Test only, `--close-stall-ms` (see `IslandHost::set_close_stall`).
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
        let spawned = IslandHost::spawn(xid, rect, move |body| {
            shared.on_page_message(&body);
            let _ = to_view.unbounded_send(body);
        });
        match spawned {
            Ok(mut host) => {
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
        if let (Some(w), Some(h)) = (msg["w"].as_f64(), msg["h"].as_f64()) {
            self.page_size = format!("{w}×{h}").into();
        }
        if msg["t"] == "ready"
            && let Some(host) = &self.host
        {
            *self.shared.ping_sent.lock().unwrap() = Some(Instant::now());
            host.post(json!({ "t": "ping", "n": 1 }).to_string());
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
    let shared = Arc::new(Shared {
        started,
        pending_bounds: Mutex::new(None),
        ping_sent: Mutex::new(None),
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
            if let Some(after) = exit_after {
                cx.background_executor().timer(after).await;
                shared.report("timeout_quit", json!({}));
                let _ = window.update(cx, |view, _, cx| view.quit(cx));
            }
        })
        .detach();
    });
}
