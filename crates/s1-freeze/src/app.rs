//! The window and the unattended freeze test (Linux, Windows, macOS).
//!
//! Window: a native top bar (with the marker square), and the island slot below it. In the
//! slot, bottom to top: the empty slot's own grey, the cached snapshot (always, in this
//! spike's order), the web view, and, while frozen, the popup. On Linux and Windows the web
//! view is a native child window, above everything GPUI draws; on macOS it is a GPUI
//! `NativeView` (the app's own island host), which GPUI composites beneath what it paints
//! after it, so the popup covers it in the popup's own frame.
//!
//! Each event is one JSON object per line on stdout; the last one is the verdict
//! (`"event":"freeze_test"`), also written to `<out>/report.json`.

use std::{
    path::Path,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    AnyElement, App, AppContext as _, AsyncApp, Bounds, Context, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, Render,
    RenderImage, Styled as _, TitlebarOptions, Window, WindowBounds, WindowHandle, WindowOptions,
    canvas, div, img, px, rgb, size,
};
use s1_bridge::{
    envelope::Envelope,
    origin::Platform,
    session::{Inbound, Policy, Session},
};
use s1_freeze::{
    BOTTOM_BAR_HEIGHT, MARKER_RIGHT, MARKER_SIZE, POPUP_H, POPUP_W, PhysRect, TOP_BAR_HEIGHT,
    WINDOW_H, WINDOW_W,
    args::{Args, Order},
    cards::{self, PopupCards},
    fault::{self, Fault},
    frames::{self, Capture, Layout, Seen},
    freeze::{Cmd, Focus, FreezeService, Guard, IslandId, Rect},
    limits::Registry,
    page,
    report::{Report, spread},
    to_physical,
};
use serde_json::{Value, json};

use crate::capture::{self, Capturer};

#[cfg(target_os = "linux")]
use crate::host_linux as host;
#[cfg(target_os = "macos")]
use crate::host_mac as host;
#[cfg(windows)]
use crate::host_win as host;

const ISLAND: IslandId = 1;

/// A snapshot as the engine gave it, already turned into BGRA rows.
pub struct Snap {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
    /// Request to the engine's answer (the engine's own work and the hand-over).
    pub engine_ms: f64,
    /// Engine format (cairo surface, PNG stream) to tight BGRA rows, on the CPU.
    pub convert_ms: f64,
}

/// A PNG from the engine (WebView2's `CapturePreview`, WKWebView's snapshot) as a [`Snap`]:
/// asked at `requested`, given at `got`.
#[cfg(any(windows, target_os = "macos"))]
pub fn snap_from_png(png: &[u8], requested: Instant, got: Instant) -> Result<Snap, String> {
    let t0 = Instant::now();
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| format!("png: {e}"))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let mut bgra = img.into_raw();
    for p in bgra.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255;
    }
    Ok(Snap {
        w,
        h,
        bgra,
        engine_ms: (got - requested).as_secs_f64() * 1e3,
        convert_ms: t0.elapsed().as_secs_f64() * 1e3,
    })
}

pub enum Ev {
    Page {
        from: String,
        body: String,
        at: Instant,
    },
    Snap {
        requested: Instant,
        by_service: bool,
        result: Result<Snap, String>,
    },
}

pub type Tx = mpsc::UnboundedSender<Ev>;

/// What the test needs from an island host. Everything runs on the GPUI thread.
pub trait Host {
    fn set_bounds(&self, rect: PhysRect);
    /// Shows or hides the web view and returns once the window system has done it.
    fn set_visible(&self, visible: bool);
    /// Keyboard focus to the web view (window system and engine).
    fn focus_island(&self, window: &mut Window, cx: &mut App);
    /// Keyboard focus to the GPUI window itself.
    fn focus_window(&self, window: &mut Window, cx: &mut App);
    /// A host → page script (an envelope's `to_page_script()`).
    fn post(&self, script: String);
    /// Asks the engine for a snapshot of the visible page; the answer comes as `Ev::Snap`.
    fn snapshot(&self, requested: Instant, by_service: bool);
    /// A reader of the window's pixels for the capture thread.
    fn capturer(&self) -> Result<Box<dyn Capturer>, String>;
    /// Presses and releases the key for `ch` through the window system's input path.
    fn type_key(&self, ch: char) -> Result<(), String>;
    /// Moves the pointer over the island's field, as after a click there (no click).
    fn point_at_island(&self) {}
    /// The web view as an element of the slot, while it is shown (macOS: a GPUI native view
    /// is shown where it is laid out). None where it is a child window of its own.
    fn element(&self) -> Option<AnyElement> {
        None
    }
    /// Whether the snapshot is painted above [`Host::element`] this frame (macOS: while the
    /// web view is hidden, and while it settles after a change). Asked before `element`.
    fn cover(&self) -> bool {
        false
    }
    /// Whether the next frames are needed for the view to settle (a frame is asked for).
    fn settling(&self) -> bool {
        false
    }
}

fn emit(event: &str, mut fields: Value) {
    if let Some(map) = fields.as_object_mut() {
        map.insert("event".into(), event.into());
    }
    println!("{fields}");
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// One freeze cycle, as measured.
#[derive(Default, Debug, Clone, serde::Serialize)]
struct Cycle {
    n: u32,
    samples: usize,
    seen: std::collections::BTreeMap<String, usize>,
    flashes: usize,
    /// open → the GPUI frame that drew the popup.
    frame_ms: Option<f64>,
    /// open → first capture showing the frozen state.
    frozen_ms: Option<f64>,
    /// The popup's frame → first frozen capture.
    frozen_after_frame_ms: Option<f64>,
    /// Captures with the popup frame up but not the frozen state yet (Covered or Live after
    /// the frame time).
    hide_ms: Option<f64>,
    cache_age_ms: Option<f64>,
    /// Snapshot newer than the page's last input before this cycle.
    cache_fresh: bool,
    diff_mean: Option<f64>,
    diff_over: Option<f64>,
    key_to_popup: bool,
    key_to_page: bool,
    focus_back_ms: Option<f64>,
    typed_after_thaw: bool,
    live_after: bool,
    /// Covered captures from open on: the popup's frame is up (markers on) but the web view
    /// is over the popup, while it is open or after close before GPUI removed it.
    covered: usize,
    /// Page focus state in the reply to focus.enter after thaw.
    page_has_focus: Option<bool>,
    /// What the captures showed, as changes: (ms since open, state). The popup's frame and
    /// the hide are marked too.
    transitions: Vec<(f64, String)>,
    capture_errors: u32,
}

struct FreezeView {
    args: Args,
    started: Instant,
    host: Option<Rc<dyn Host>>,
    bridge: Session,
    freeze: FreezeService,
    guard: Option<Guard>,
    /// The island slot, logical and physical, and the window's scale and width.
    slot: Option<(Bounds<Pixels>, PhysRect)>,
    scale: f32,
    viewport_w: f32,
    viewport_h: f32,
    /// The cached snapshot as GPUI draws it, and its pixels for the checks.
    cache: Option<Arc<RenderImage>>,
    cache_pixels: Option<Capture>,
    cache_taken: Option<Instant>,
    popup_open: bool,
    popup_focus: FocusHandle,
    /// The first frame that drew the current popup.
    popup_frame: Option<Instant>,
    /// Plan order or the late-hide fault: hide once the popup's frame is out.
    hide_pending: bool,
    /// Thaw commands waiting for the first frame without the popup (hide-first order).
    thaw_pending: Vec<Cmd>,
    hide_done: Option<Instant>,
    // What the page said.
    ready: bool,
    page_state: Value,
    focus_events: Vec<(Instant, bool, String)>,
    page_keys: Vec<Instant>,
    inputs: Vec<(Instant, String)>,
    popup_keys: Vec<(Instant, String)>,
    painted: u32,
    // Numbers.
    snaps_ok: u32,
    /// Snapshots the test asked for itself (not the refresh policy).
    snaps_direct: u32,
    focus_replies: Vec<(Instant, Value)>,
    snaps_failed: Vec<String>,
    snap_engine_ms: Vec<f64>,
    snap_convert_ms: Vec<f64>,
    snap_wrap_us: Vec<f64>,
    snap_size: (u32, u32),
    service_snaps: u32,
    hide_call_ms: Vec<f64>,
    show_call_ms: Vec<f64>,
    // Popup cards, capped by the limit registry; shown in the top bar.
    limits: Registry,
    cards: PopupCards<u32>,
}

impl FreezeView {
    fn underlay(&self) -> bool {
        !fault::active(Fault::NoUnderlay)
            && (self.popup_open || self.args.order == Order::HideFirst)
    }

    fn post_request(&mut self, t: &str, b: Option<Value>) {
        let env = self.bridge.request(t, b);
        if let Some(host) = &self.host {
            host.post(env.to_page_script());
        }
    }

    /// Prepaint: the slot's bounds for this frame.
    fn place(&mut self, bounds: Bounds<Pixels>, window: &mut Window) {
        let scale = window.scale_factor();
        self.scale = scale;
        self.viewport_w = f32::from(window.viewport_size().width);
        self.viewport_h = f32::from(window.viewport_size().height);
        let rect = to_physical(
            bounds.origin.x.into(),
            bounds.origin.y.into(),
            bounds.size.width.into(),
            bounds.size.height.into(),
            scale,
        );
        if self.slot.map(|(_, r)| r) != Some(rect) {
            if let Some(host) = &self.host {
                host.set_bounds(rect);
            }
            self.freeze.set_rect(ISLAND, logical(bounds));
        }
        self.slot = Some((bounds, rect));
    }

    /// Where the capture thread looks, physical px of the client area.
    fn layout(&self) -> Option<Layout> {
        let (_, r) = self.slot?;
        let s = self.scale;
        let x = ((self.viewport_w - MARKER_RIGHT - MARKER_SIZE / 2.0) * s) as u32;
        let marker = (
            (x, ((TOP_BAR_HEIGHT / 2.0) * s) as u32),
            (x, ((self.viewport_h - BOTTOM_BAR_HEIGHT / 2.0) * s) as u32),
        );
        Some(Layout::new(
            marker,
            (r.x.max(0) as u32, r.y.max(0) as u32, r.w, r.h),
            ((POPUP_W * s) as u32, (POPUP_H * s) as u32),
        ))
    }

    fn popup_rect(&self) -> Rect {
        let (b, _) = self.slot.expect("slot known before a popup");
        let l = logical(b);
        Rect {
            x: l.x + (l.w - POPUP_W) / 2.0,
            y: l.y + (l.h - POPUP_H) / 2.0,
            w: POPUP_W,
            h: POPUP_H,
        }
    }

    fn on_page(&mut self, from: &str, body: &str, at: Instant) {
        let got = self.bridge.receive(from, body, at);
        if let Some(reply) = &got.reply
            && let Some(host) = &self.host
        {
            host.post(reply.to_page_script());
        }
        match got.inbound {
            Inbound::Ready(_) => {
                self.ready = true;
                emit("page_ready", json!({ "t_ms": ms(at - self.started) }));
            }
            Inbound::App(env) => self.on_app(env, at),
            Inbound::Reply(env) if env.t == "focus.enter" => {
                let b = env.b.unwrap_or(Value::Null);
                emit("focus_enter_reply", b.clone());
                self.focus_replies.push((at, b));
            }
            Inbound::Dropped(why) => emit("bridge_refused", json!({ "why": why })),
            _ => {}
        }
    }

    fn on_app(&mut self, env: Envelope, at: Instant) {
        let b = env.b.unwrap_or(Value::Null);
        match env.t.as_str() {
            "freeze.focus" => {
                let inside = b["in"].as_bool().unwrap_or(false);
                let active = b["active"].as_str().unwrap_or("").to_string();
                emit(
                    "page_focus",
                    json!({ "in": inside, "active": active, "hasFocus": b["hasFocus"] }),
                );
                self.focus_events.push((at, inside, active));
                if !self.freeze.is_frozen(ISLAND) {
                    self.freeze.set_focus(if inside {
                        Focus::Island(ISLAND)
                    } else {
                        Focus::Native
                    });
                }
            }
            "freeze.key" => {
                self.page_keys.push(at);
                self.freeze.key(ISLAND, at);
            }
            "freeze.input" => {
                let v = b["value"].as_str().unwrap_or("").to_string();
                self.inputs.push((at, v));
            }
            "freeze.painted" => {
                self.painted += 1;
                self.freeze.painted(ISLAND, at);
            }
            "freeze.state" => {
                emit("page_state", b.clone());
                self.page_state = b;
            }
            _ => {}
        }
    }

    fn on_snap(
        &mut self,
        requested: Instant,
        by_service: bool,
        result: Result<Snap, String>,
        window: &mut Window,
    ) {
        let snap = match result {
            Ok(s) => s,
            Err(e) => {
                emit("snapshot_failed", json!({ "msg": e }));
                self.snaps_failed.push(e);
                if by_service {
                    self.freeze.snapshot_done(ISLAND, false);
                }
                return;
            }
        };
        let mut bgra = snap.bgra;
        if fault::active(Fault::WrongSnapshot) {
            for p in bgra.as_chunks_mut::<4>().0 {
                p[0] = 255 - p[0];
                p[1] = 255 - p[1];
                p[2] = 255 - p[2];
            }
        }
        let t0 = Instant::now();
        let Some(buf) = image::RgbaImage::from_raw(snap.w, snap.h, bgra.clone()) else {
            self.snaps_failed.push(format!(
                "bad size {}x{} for {} bytes",
                snap.w,
                snap.h,
                bgra.len()
            ));
            return;
        };
        let fresh = Arc::new(RenderImage::new(vec![image::Frame::new(buf)]));
        let wrap_us = t0.elapsed().as_secs_f64() * 1e6;
        if let Some(old) = self.cache.replace(fresh) {
            let _ = window.drop_image(old);
        }
        self.cache_pixels = Some(Capture {
            w: snap.w,
            h: snap.h,
            bgra,
        });
        self.cache_taken = Some(requested);
        self.snaps_ok += 1;
        self.snaps_direct += u32::from(!by_service);
        self.snap_engine_ms.push(snap.engine_ms);
        self.snap_convert_ms.push(snap.convert_ms);
        self.snap_wrap_us.push(wrap_us);
        self.snap_size = (snap.w, snap.h);
        if by_service {
            self.service_snaps += 1;
            self.freeze.snapshot_done(ISLAND, true);
        } else {
            self.freeze.snapshot_taken(ISLAND, requested);
        }
        emit(
            "snapshot",
            json!({ "w": snap.w, "h": snap.h, "engine_ms": snap.engine_ms, "convert_ms": snap.convert_ms,
                    "wrap_us": wrap_us, "by_service": by_service }),
        );
    }

    /// The snapshot refresh policy (FreezeService::poll), run on a timer.
    fn poll(&mut self) {
        let Some(host) = self.host.clone() else {
            return;
        };
        for cmd in self.freeze.poll(Instant::now()) {
            if let Cmd::Snapshot(_) = cmd {
                host.snapshot(Instant::now(), true);
            }
        }
    }

    fn hide_now(&mut self) {
        if !std::mem::take(&mut self.hide_pending) {
            return;
        }
        if let Some(host) = &self.host {
            let t = Instant::now();
            host.set_visible(false);
            self.hide_call_ms.push(ms(t.elapsed()));
            self.hide_done = Some(Instant::now());
        }
    }

    /// A popup opens over the island.
    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let host = self.host.clone().expect("host before a popup");
        let (guard, cmds) = self.freeze.freeze(self.popup_rect(), now);
        self.guard = Some(guard);
        self.popup_frame = None;
        self.hide_done = None;
        for cmd in cmds {
            match cmd {
                Cmd::Hide(_) => {
                    if self.args.order == Order::HideFirst && !fault::active(Fault::LateHide) {
                        self.hide_pending = true;
                        self.hide_now();
                    } else {
                        self.hide_pending = true;
                    }
                }
                Cmd::FocusOverlay => {
                    if !fault::active(Fault::NoOverlayFocus) {
                        host.focus_window(window, cx);
                    }
                }
                Cmd::Snapshot(_) => host.snapshot(now, true),
                Cmd::Show(_) | Cmd::FocusIsland(_) => {}
            }
        }
        if !fault::active(Fault::NoOverlayFocus) {
            window.focus(&self.popup_focus, cx);
        }
        self.popup_open = true;
        cx.notify();
    }

    /// The popup closes.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(guard) = self.guard.take() else {
            return;
        };
        self.hide_now();
        let cmds = self.freeze.thaw(guard);
        if fault::active(Fault::EarlyShow) {
            // The web view comes back 120 ms before the popup goes.
            self.thaw(cmds, window, cx);
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let _ = this.update(cx, |v, cx| {
                    v.popup_open = false;
                    cx.notify();
                });
            })
            .detach();
            return;
        }
        self.popup_open = false;
        if self.args.order == Order::HideFirst {
            // Mirror of the freeze: the popup goes in this frame and the web view comes back
            // once that frame is out (see render), so the web view never shows over a popup
            // and a newly mapped island window never keeps the popup's old pixels.
            self.thaw_pending = cmds;
        } else {
            // Plan order: show the web view at once.
            self.thaw(cmds, window, cx);
        }
        cx.notify();
    }

    fn thaw(&mut self, cmds: Vec<Cmd>, window: &mut Window, cx: &mut Context<Self>) {
        let host = self.host.clone().expect("host");
        for cmd in cmds {
            match cmd {
                Cmd::Show(_) => {
                    let t = Instant::now();
                    host.set_visible(true);
                    self.show_call_ms.push(ms(t.elapsed()));
                }
                Cmd::FocusIsland(_) if !fault::active(Fault::NoRefocus) => {
                    host.focus_island(window, cx);
                    self.post_request("focus.enter", Some(json!({ "restore": true })));
                }
                _ => {}
            }
        }
    }
}

/// macOS: the web view is shown or hidden by the next frame that lays it out or leaves it
/// out, so a change of it asks for that frame. The child windows of the other hosts change at
/// once, and their frames stay as they were.
fn redraw_native(cx: &mut Context<FreezeView>) {
    #[cfg(target_os = "macos")]
    cx.notify();
    #[cfg(not(target_os = "macos"))]
    let _ = cx;
}

fn logical(b: Bounds<Pixels>) -> Rect {
    Rect {
        x: b.origin.x.into(),
        y: b.origin.y.into(),
        w: b.size.width.into(),
        h: b.size.height.into(),
    }
}

fn hex([r, g, b]: frames::Rgb) -> u32 {
    (r as u32) << 16 | (g as u32) << 8 | b as u32
}

impl Render for FreezeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.popup_open && self.popup_frame.is_none() {
            self.popup_frame = Some(Instant::now());
            if self.hide_pending {
                // Plan order: hide once this frame is out (next frame). Late-hide fault:
                // 120 ms after it.
                let entity: Entity<Self> = cx.entity();
                let late = fault::active(Fault::LateHide);
                // (macOS: a native view is hidden by the next frame that leaves it out.)
                window.on_next_frame(move |_, cx| {
                    if late {
                        cx.spawn(async move |cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(120))
                                .await;
                            entity.update(cx, |v, cx| {
                                v.hide_now();
                                redraw_native(cx);
                            });
                        })
                        .detach();
                    } else {
                        entity.update(cx, |v, cx| {
                            v.hide_now();
                            redraw_native(cx);
                        });
                    }
                });
            }
        }
        if !self.popup_open && !self.thaw_pending.is_empty() {
            let cmds = std::mem::take(&mut self.thaw_pending);
            let entity: Entity<Self> = cx.entity();
            window.on_next_frame(move |window, cx| {
                entity.update(cx, |v, cx| {
                    v.thaw(cmds, window, cx);
                    redraw_native(cx);
                })
            });
        }
        let entity: Entity<Self> = cx.entity();
        let marker = if self.popup_open {
            frames::MARKER_ON
        } else {
            frames::MARKER_OFF
        };
        let label = format!(
            "Dondurma · kart: {} ekranda, {} bekliyor (ui.popupCards = {})",
            self.cards.shown().len(),
            self.cards.waiting_len(),
            PopupCards::<u32>::cap(&self.limits),
        );
        let mut slot = div()
            .flex_1()
            .w_full()
            .relative()
            .bg(rgb(hex(frames::EMPTY_SLOT)))
            .child(
                canvas(
                    move |bounds, window, cx| entity.update(cx, |v, _| v.place(bounds, window)),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            );
        let cover = self.host.as_ref().is_some_and(|h| h.cover());
        if self.underlay()
            && !cover
            && let Some(image) = &self.cache
        {
            slot = slot.child(img(image.clone()).absolute().top_0().left_0().size_full());
        }
        if let Some(view) = self.host.as_ref().and_then(|h| h.element()) {
            slot = slot.child(div().absolute().top_0().left_0().size_full().child(view));
        }
        // macOS: the snapshot above the web view (a native view under GPUI's frame).
        if cover
            && !fault::active(Fault::NoUnderlay)
            && let Some(image) = &self.cache
        {
            slot = slot.child(img(image.clone()).absolute().top_0().left_0().size_full());
        }
        if self.host.as_ref().is_some_and(|h| h.settling()) {
            window.request_animation_frame();
        }
        if self.popup_open {
            slot = slot.child(
                div()
                    .absolute()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("popup")
                            .track_focus(&self.popup_focus)
                            .w(px(POPUP_W))
                            .h(px(POPUP_H))
                            .bg(rgb(hex(frames::POPUP)))
                            .on_key_down(cx.listener(|v, e: &KeyDownEvent, _, _| {
                                v.popup_keys.push((Instant::now(), e.keystroke.key.clone()));
                            })),
                    ),
            );
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .child(
                div()
                    .flex_none()
                    .h(px(TOP_BAR_HEIGHT))
                    .w_full()
                    .relative()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .bg(rgb(0x3e63dd))
                    .child(div().text_sm().child(label))
                    .child(
                        div()
                            .absolute()
                            .top(px((TOP_BAR_HEIGHT - MARKER_SIZE) / 2.0))
                            .right(px(MARKER_RIGHT))
                            .w(px(MARKER_SIZE))
                            .h(px(MARKER_SIZE))
                            .bg(rgb(hex(marker))),
                    ),
            )
            .child(slot)
            .child(
                div()
                    .flex_none()
                    .h(px(BOTTOM_BAR_HEIGHT))
                    .w_full()
                    .relative()
                    .bg(rgb(0x2a2c33))
                    .child(
                        div()
                            .absolute()
                            .top(px(2.0))
                            .right(px(MARKER_RIGHT))
                            .w(px(MARKER_SIZE))
                            .h(px(BOTTOM_BAR_HEIGHT - 4.0))
                            .bg(rgb(hex(marker))),
                    ),
            )
    }
}

pub fn run(args: Args) -> i32 {
    let started = Instant::now();
    let code = Rc::new(std::cell::Cell::new(3));
    let code_out = code.clone();
    // macOS: shown and in front only on a CI runner, and only when asked (`Args::shown`).
    let shown = !cfg!(target_os = "macos")
        || args.shown(std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true"));
    let app = host::application(shown);
    app.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(WINDOW_W), px(WINDOW_H)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Faustian dondurma denemesi".into()),
                ..Default::default()
            }),
            show: shown,
            focus: shown,
            ..Default::default()
        };
        if shown && cfg!(target_os = "macos") {
            cx.activate(true);
        }
        let (tx, mut rx) = mpsc::unbounded::<Ev>();
        let view_args = args.clone();
        let opened = cx.open_window(options, move |_window: &mut Window, cx: &mut App| {
            cx.new(|cx: &mut Context<FreezeView>| {
                // The cap comes from the registry (ui.popupCards), not a constant.
                let limits = Registry::new();
                let mut cards = PopupCards::new();
                for n in 0..30 {
                    cards.push(n, &limits);
                }
                FreezeView {
                    args: view_args,
                    started,
                    host: None,
                    bridge: Session::new(
                        Policy::new(page::KIND, page::AREAS, false),
                        Platform::current(),
                    ),
                    freeze: FreezeService::default(),
                    guard: None,
                    slot: None,
                    scale: 1.0,
                    viewport_w: WINDOW_W,
                    viewport_h: WINDOW_H,
                    cache: None,
                    cache_pixels: None,
                    cache_taken: None,
                    popup_open: false,
                    popup_focus: cx.focus_handle(),
                    popup_frame: None,
                    hide_pending: false,
                    thaw_pending: Vec::new(),
                    hide_done: None,
                    ready: false,
                    page_state: Value::Null,
                    focus_events: Vec::new(),
                    page_keys: Vec::new(),
                    inputs: Vec::new(),
                    popup_keys: Vec::new(),
                    painted: 0,
                    snaps_ok: 0,
                    snaps_direct: 0,
                    focus_replies: Vec::new(),
                    snaps_failed: Vec::new(),
                    snap_engine_ms: Vec::new(),
                    snap_convert_ms: Vec::new(),
                    snap_wrap_us: Vec::new(),
                    snap_size: (0, 0),
                    service_snaps: 0,
                    hide_call_ms: Vec::new(),
                    show_call_ms: Vec::new(),
                    limits,
                    cards,
                }
            })
        });
        // A hard stop, in case the test itself hangs.
        let hard_stop = args.exit_after + Duration::from_secs(15);
        cx.spawn(async move |cx| {
            cx.background_executor().timer(hard_stop).await;
            emit("timeout_quit", json!({ "ms": ms(started.elapsed()) }));
            std::process::exit(1);
        })
        .detach();
        let code = code.clone();
        cx.spawn(async move |cx| {
            let window = match opened.await {
                Ok(w) => w,
                Err(e) => {
                    emit(
                        "error",
                        json!({ "stage": "open_window", "msg": e.to_string() }),
                    );
                    quit(cx, 1);
                    return;
                }
            };
            // Engine events → the view.
            let events = window;
            cx.spawn(async move |cx| {
                while let Some(ev) = rx.next().await {
                    let _ = events.update(cx, |v, window, cx| {
                        match ev {
                            Ev::Page { from, body, at } => v.on_page(&from, &body, at),
                            Ev::Snap {
                                requested,
                                by_service,
                                result,
                            } => v.on_snap(requested, by_service, result, window),
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
            // The snapshot refresh policy.
            let poller = window;
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                    if poller.update(cx, |v, _, _| v.poll()).is_err() {
                        break;
                    }
                }
            })
            .detach();
            let deadline = started + args.exit_after;
            let report = drive(window, tx, &args, deadline, cx).await;
            if let Some(dir) = &args.out {
                let _ = std::fs::create_dir_all(dir);
                let _ = std::fs::write(
                    dir.join("report.json"),
                    serde_json::to_string_pretty(&report).unwrap_or_default(),
                );
                // Plain lines for the CI scripts (no JSON tools needed there).
                let checks: String = report
                    .checks
                    .iter()
                    .map(|c| {
                        if c.pass {
                            format!("PASS {}\n", c.name)
                        } else {
                            format!("FAIL {}  [{}]\n", c.name, c.detail)
                        }
                    })
                    .collect();
                let _ = std::fs::write(dir.join("report-checks.txt"), checks);
                let numbers: String = report
                    .numbers
                    .iter()
                    .filter(|(k, _)| k.as_str() != "cycles")
                    .map(|(k, v)| format!("{k}: {v}\n"))
                    .collect();
                let _ = std::fs::write(dir.join("numbers.txt"), numbers);
            }
            emit("freeze_test", json!(report));
            code.set(if report.pass { 0 } else { 1 });
            quit(cx, code.get());
        })
        .detach();
    });
    code_out.get()
}

/// Ends the app with `code`. On macOS GPUI's quit is AppKit's terminate, which exits with 0
/// before `run` returns, so the code is given to the process there.
fn quit(cx: &mut AsyncApp, code: i32) {
    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        let _ = cx;
        let _ = std::io::stdout().flush();
        std::process::exit(code);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = code;
        cx.update(|cx| cx.quit());
    }
}

async fn sleep(cx: &mut AsyncApp, d: Duration) {
    cx.background_executor().timer(d).await;
}

/// Waits until `f` holds, at most `timeout`. Returns how long it took.
async fn wait_for(
    cx: &mut AsyncApp,
    window: WindowHandle<FreezeView>,
    timeout: Duration,
    f: impl Fn(&FreezeView) -> bool,
) -> Option<Duration> {
    let t0 = Instant::now();
    loop {
        if window.update(cx, |v, _, _| f(v)).unwrap_or(false) {
            return Some(t0.elapsed());
        }
        if t0.elapsed() >= timeout {
            return None;
        }
        sleep(cx, Duration::from_millis(5)).await;
    }
}

fn read<T>(
    cx: &mut AsyncApp,
    window: WindowHandle<FreezeView>,
    f: impl FnOnce(&FreezeView) -> T,
) -> Option<T> {
    window.update(cx, |v, _, _| f(v)).ok()
}

async fn drive(
    window: WindowHandle<FreezeView>,
    tx: Tx,
    args: &Args,
    deadline: Instant,
    cx: &mut AsyncApp,
) -> Report {
    let mut r = Report::default();
    r.number("platform", Platform::current().as_str());
    #[cfg(target_os = "macos")]
    r.number(
        "window",
        if args.shown(std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true")) {
            "shown, in front"
        } else {
            "never shown: the screen part cannot pass (a functional try, not a measurement)"
        },
    );
    r.number("order", args.order.as_str());
    r.number("fault", args.fault.map(|f| f.name()).unwrap_or("none"));
    let left = |d: Duration| d.min(deadline.saturating_duration_since(Instant::now()));

    // 1. The island, created once the slot's first frame placed it.
    if wait_for(cx, window, left(Duration::from_secs(20)), |v| {
        v.slot.is_some()
    })
    .await
    .is_none()
    {
        r.check("window drew its first frame", false, "no frame in 20 s");
        return r.finish();
    }
    let (rect, scale) = read(cx, window, |v| (v.slot.unwrap().1, v.scale)).unwrap();
    let t = Instant::now();
    #[cfg(not(target_os = "macos"))]
    let created = match window.update(cx, |_, w, _| host::parent(w)) {
        Ok(Ok(p)) => host::create(p, rect, tx.clone()),
        Ok(Err(e)) => Err(e),
        Err(e) => Err(e.to_string()),
    };
    // macOS: the island is a native view of the window, made inside a window update.
    #[cfg(target_os = "macos")]
    let created = match window.update(cx, |_, w, cx| host::create(w, cx, tx.clone())) {
        Ok(made) => made,
        Err(e) => Err(e.to_string()),
    };
    let host: Rc<dyn Host> = match created {
        Ok(h) => h,
        Err(e) => {
            r.check("island created", false, e);
            return r.finish();
        }
    };
    r.number("island_create_ms", ms(t.elapsed()));
    r.number("scale", scale);
    r.number("island_px", json!([rect.w, rect.h]));
    let _ = window.update(cx, |v, _, cx| {
        v.host = Some(host.clone());
        if let Some((b, _)) = v.slot {
            v.freeze.add_island(ISLAND, logical(b));
        }
        cx.notify();
    });

    // 2. Page ready.
    let ready = wait_for(cx, window, left(Duration::from_secs(40)), |v| v.ready).await;
    r.check(
        "page ready (bridge v0 hello/init/ready)",
        ready.is_some(),
        format!("{ready:?}"),
    );
    if ready.is_none() {
        return r.finish();
    }
    // The page sends freeze.state right after sys.ready; wait for it rather than race it.
    wait_for(cx, window, left(Duration::from_secs(5)), |v| {
        !v.page_state.is_null()
    })
    .await;
    let state = read(cx, window, |v| v.page_state.clone()).unwrap_or_default();
    // Give the page a moment to paint its first frame before the first snapshot.
    sleep(cx, Duration::from_millis(500)).await;

    // 3. Snapshots: five on request, timed.
    for _ in 0..5 {
        let before =
            read(cx, window, |v| v.snaps_direct + v.snaps_failed.len() as u32).unwrap_or(0);
        host.snapshot(Instant::now(), false);
        wait_for(cx, window, left(Duration::from_secs(5)), |v| {
            v.snaps_direct + v.snaps_failed.len() as u32 > before
        })
        .await;
        sleep(cx, Duration::from_millis(100)).await;
    }
    let (ok, failed) =
        read(cx, window, |v| (v.snaps_direct, v.snaps_failed.clone())).unwrap_or_default();
    r.check(
        "snapshot API answers (5 of 5)",
        ok == 5 && failed.is_empty(),
        format!("ok {ok}, failed {failed:?}"),
    );
    let layout = read(cx, window, |v| v.layout()).flatten();
    let shows_page = read(cx, window, |v| {
        let (c, l) = (v.cache_pixels.as_ref()?, v.layout()?);
        let (_, slot) = v.slot?;
        Some(
            l.island
                .iter()
                .zip(frames::QUADRANTS)
                .map(|(&(x, y), want)| {
                    let p = c.px(x - slot.x.max(0) as u32, y - slot.y.max(0) as u32);
                    (p.is_some_and(|p| frames::near(p, want)), p)
                })
                .collect::<Vec<_>>(),
        )
    })
    .flatten()
    .unwrap_or_default();
    r.check(
        "snapshot shows the page (four quadrant colours)",
        shows_page.len() == 4 && shows_page.iter().all(|(ok, _)| *ok),
        format!(
            "{:?}",
            shows_page.iter().map(|(_, p)| *p).collect::<Vec<_>>()
        ),
    );
    if let Some(dir) = &args.out
        && let Some(c) = read(cx, window, |v| v.cache_pixels.clone()).flatten()
    {
        save_png(&dir.join("snapshot.png"), &c);
    }

    // 4. Focus into the island's field. The pointer goes over the field first, where a user
    // who clicked into it would have it: under mutter on X11 the X focus stays on the
    // top-level window and keys reach a child window only while the pointer is over it.
    host.point_at_island();
    let _ = window.update(cx, |v, w, cx| {
        host.focus_island(w, cx);
        v.post_request("freeze.focusField", None);
    });
    let focused = wait_for(cx, window, left(Duration::from_secs(3)), |v| {
        v.focus_events.last().is_some_and(|e| e.1)
    })
    .await;
    r.check(
        "island field has focus before the first freeze",
        focused.is_some(),
        format!("{focused:?}"),
    );
    host.type_key('a').ok();
    let typed = wait_for(cx, window, left(Duration::from_secs(2)), |v| {
        v.inputs.last().is_some_and(|i| i.1.ends_with('a'))
    })
    .await;
    r.check(
        "typing reaches the island before the freeze",
        typed.is_some(),
        format!("{typed:?}"),
    );

    // 5. Freeze cycles.
    let Some(layout) = layout else {
        r.check("layout known", false, "");
        return r.finish();
    };
    let mut cycles = Vec::new();
    let mut evidence_saved = false;
    let mut flash_saved = false;
    for n in 1..=args.cycles {
        if Instant::now() + Duration::from_secs(6) > deadline {
            r.check(
                "all cycles ran before the deadline",
                false,
                format!("stopped before cycle {n}"),
            );
            break;
        }
        // Let the refresh policy catch up with the last typing (paint report 250 ms after
        // the input, snapshot at most 2/s): 1.2 s is enough by the policy's own numbers.
        sleep(cx, Duration::from_millis(1200)).await;
        let mut c = Cycle {
            n,
            ..Default::default()
        };
        let (age, fresh) = read(cx, window, |v| {
            let now = Instant::now();
            let fresh = match (v.cache_taken, v.inputs.last()) {
                (Some(t), Some((i, _))) => t > *i,
                (Some(_), None) => true,
                _ => false,
            };
            (v.freeze.cache_age(ISLAND, now).map(ms), fresh)
        })
        .unwrap_or((None, false));
        c.cache_age_ms = age;
        c.cache_fresh = fresh;
        let capturer = match host.capturer() {
            Ok(cap) => cap,
            Err(e) => {
                r.check("window capture works", false, e);
                return r.finish();
            }
        };
        let running = capture::start(capturer, layout.clone());
        sleep(cx, Duration::from_millis(150)).await;

        let open_at = Instant::now();
        let _ = window.update(cx, |v, w, cx| v.open(w, cx));
        sleep(cx, Duration::from_millis(350)).await;
        let (pk, kk) =
            read(cx, window, |v| (v.popup_keys.len(), v.page_keys.len())).unwrap_or_default();
        host.type_key('x').ok();
        sleep(cx, Duration::from_millis(250)).await;
        let (pk2, kk2, frame, hide_done) = read(cx, window, |v| {
            (
                v.popup_keys.len(),
                v.page_keys.len(),
                v.popup_frame,
                v.hide_done,
            )
        })
        .unwrap_or_default();
        c.key_to_popup = pk2 > pk;
        c.key_to_page = kk2 > kk;
        c.frame_ms = frame.map(|f| ms(f - open_at));
        c.hide_ms = hide_done.map(|h| ms(h - open_at));

        let close_at = Instant::now();
        let _ = window.update(cx, |v, w, cx| v.close(w, cx));
        // The page answers focus.enter with where its focus is now; the field must be the
        // active element again. (Hiding the web view does not blur the element, so the page
        // sends no new focus event; whether keys arrive is checked by typing next.)
        let back = wait_for(cx, window, Duration::from_millis(1500), |v| {
            v.focus_replies
                .iter()
                .any(|(t, b)| *t > close_at && b["in"] == true)
        })
        .await;
        c.focus_back_ms = back.map(ms);
        c.page_has_focus = read(cx, window, |v| {
            v.focus_replies
                .iter()
                .rev()
                .find(|(t, _)| *t > close_at)
                .and_then(|(_, b)| b["hasFocus"].as_bool())
        })
        .flatten();
        let n_inputs = read(cx, window, |v| v.inputs.len()).unwrap_or(0);
        host.type_key('y').ok();
        c.typed_after_thaw = wait_for(cx, window, Duration::from_millis(1500), |v| {
            v.inputs.len() > n_inputs && v.inputs.last().is_some_and(|i| i.1.ends_with('y'))
        })
        .await
        .is_some();
        sleep(cx, Duration::from_millis(200)).await;
        let log = running.stop();

        c.samples = log.samples.len();
        c.capture_errors = log.errors;
        if let Some(e) = &log.last_error {
            emit("capture_error", json!({ "msg": e, "count": log.errors }));
        }
        for (_, s) in &log.samples {
            *c.seen.entry(format!("{s:?}").to_lowercase()).or_default() += 1;
        }
        c.covered = log
            .samples
            .iter()
            .filter(|(t, s)| *t >= open_at && *s == Seen::Covered)
            .count();
        c.flashes = log
            .samples
            .iter()
            .filter(|(t, s)| *t >= open_at && s.is_flash())
            .count();
        let first_frozen = log
            .samples
            .iter()
            .find(|(t, s)| *t >= open_at && *s == Seen::Frozen)
            .map(|(t, _)| *t);
        c.frozen_ms = first_frozen.map(|t| ms(t - open_at));
        c.frozen_after_frame_ms = match (first_frozen, frame) {
            (Some(t), Some(f)) => Some(ms(t.saturating_duration_since(f))),
            _ => None,
        };
        c.live_after = log.samples.last().is_some_and(|(_, s)| *s == Seen::Live);
        let mut marks: Vec<(Instant, String)> = Vec::new();
        let mut last = None;
        for (t, s) in &log.samples {
            if last != Some(*s) {
                marks.push((*t, format!("{s:?}").to_lowercase()));
                last = Some(*s);
            }
        }
        if let Some(f) = frame {
            marks.push((f, "popup-frame".into()));
        }
        if let Some(h) = hide_done {
            marks.push((h, "hidden".into()));
        }
        marks.push((close_at, "close".into()));
        marks.sort_by_key(|(t, _)| *t);
        c.transitions = marks
            .into_iter()
            .map(|(t, s)| {
                let d = if t >= open_at {
                    ms(t - open_at)
                } else {
                    -ms(open_at - t)
                };
                ((d * 10.0).round() / 10.0, s)
            })
            .collect();
        let popup_px = (
            layout.popup[0].0 - (POPUP_W * scale / 2.0) as u32,
            layout.popup[0].1 - (POPUP_H * scale / 2.0) as u32,
            (POPUP_W * scale) as u32,
            (POPUP_H * scale) as u32,
        );
        if let (Some(a), Some(b)) = (&log.live_before, &log.first_frozen) {
            let at = (rect.x.max(0) as u32, rect.y.max(0) as u32);
            if let Some(d) = frames::diff(a, at, b, at, (rect.w, rect.h), Some(popup_px)) {
                c.diff_mean = Some(d.mean);
                c.diff_over = Some(d.over);
            }
            if let Some(dir) = &args.out
                && !evidence_saved
            {
                save_png(&dir.join("live-before.png"), a);
                save_png(&dir.join("first-frozen.png"), b);
                evidence_saved = true;
            }
        }
        if let (Some(dir), Some(img)) = (&args.out, &log.first_unknown) {
            save_png(&dir.join(format!("unknown-{n}.png")), img);
        }
        if let (Some(dir), Some((seen, img))) = (&args.out, &log.first_flash)
            && !flash_saved
        {
            save_png(&dir.join(format!("flash-{seen:?}.png").to_lowercase()), img);
            flash_saved = true;
        }
        r.numbers
            .entry("capture_us".to_string())
            .or_insert_with(|| json!(spread(&log.capture_us)));
        emit("cycle", json!(c));
        cycles.push(c);
        // Back to a known start for the next cycle: focus in the field.
        let focused =
            read(cx, window, |v| v.focus_events.last().is_some_and(|e| e.1)).unwrap_or(false);
        if !focused {
            let _ = window.update(cx, |v, w, cx| {
                host.focus_island(w, cx);
                v.post_request("freeze.focusField", None);
            });
            sleep(cx, Duration::from_millis(200)).await;
        }
    }

    // 6. Verdict over the cycles.
    let all = |f: &dyn Fn(&Cycle) -> bool| !cycles.is_empty() && cycles.iter().all(f);
    let list = |f: &dyn Fn(&Cycle) -> String| cycles.iter().map(f).collect::<Vec<_>>().join(", ");
    r.check(
        "every cycle reached the frozen state on screen",
        all(&|c| c.frozen_ms.is_some()),
        list(&|c| format!("{:?}", c.frozen_ms.map(|v| v.round()))),
    );
    r.check(
        "popup in its own frame: no capture with the popup's frame up and the popup covered",
        all(&|c| c.covered == 0),
        list(&|c| c.covered.to_string()),
    );
    r.check(
        "no flash: no capture of an empty island slot, a blank web view or a torn frame",
        all(&|c| {
            ["hole", "blank", "torn"]
                .iter()
                .all(|k| !c.seen.contains_key(*k))
        }),
        list(&|c| {
            let n = |k: &str| c.seen.get(k).copied().unwrap_or(0);
            format!("{}/{}/{}", n("hole"), n("blank"), n("torn"))
        }),
    );
    r.check(
        "screen diff: the frozen island (snapshot) matches the live island outside the popup",
        all(&|c| c.diff_over.is_some_and(|o| o <= 0.01) && c.diff_mean.is_some_and(|m| m <= 3.0)),
        list(&|c| {
            format!(
                "{:.4}/{:.2}",
                c.diff_over.unwrap_or(f64::NAN),
                c.diff_mean.unwrap_or(f64::NAN)
            )
        }),
    );
    r.check(
        "snapshot cache refreshed after typing, before the next freeze",
        all(&|c| c.cache_fresh),
        list(&|c| format!("{:?}", c.cache_age_ms.map(|v| v.round()))),
    );
    r.check(
        "frozen island gets no key: a key during the popup reaches the popup, not the page",
        all(&|c| c.key_to_popup && !c.key_to_page),
        list(&|c| format!("{}/{}", c.key_to_popup, c.key_to_page)),
    );
    r.check(
        "focus returns to the island field after the popup closes",
        all(&|c| c.focus_back_ms.is_some()),
        list(&|c| format!("{:?}", c.focus_back_ms.map(|v| v.round()))),
    );
    r.check(
        "typing after the popup closes reaches the island field",
        all(&|c| c.typed_after_thaw),
        list(&|c| c.typed_after_thaw.to_string()),
    );
    r.check(
        "island live again after the popup closes (last capture)",
        all(&|c| c.live_after),
        list(&|c| c.live_after.to_string()),
    );
    r.check(
        "page is the top document on its own origin",
        state["top"] == true
            && state["origin"]
                .as_str()
                .is_some_and(|o| o.contains("freeze")),
        state.to_string(),
    );
    // Popup cards: the registry's value as the cap, then changed at run time.
    let shown = read(cx, window, |v| v.cards.shown().len()).unwrap_or(0);
    r.check(
        "cards: the window shows ui.popupCards (24) cards of 30",
        shown == 24,
        format!("{shown}"),
    );
    for (name, pass, detail) in cards::scripted_check() {
        r.check(name, pass, detail);
    }

    // 7. Numbers.
    let (eng, conv, wrap, size, svc, hide, show, painted) = read(cx, window, |v| {
        (
            v.snap_engine_ms.clone(),
            v.snap_convert_ms.clone(),
            v.snap_wrap_us.clone(),
            v.snap_size,
            v.service_snaps,
            v.hide_call_ms.clone(),
            v.show_call_ms.clone(),
            v.painted,
        )
    })
    .unwrap_or_default();
    let col = |f: &dyn Fn(&Cycle) -> Option<f64>| {
        spread(&cycles.iter().filter_map(f).collect::<Vec<_>>())
    };
    r.number("snapshot_px", json!([size.0, size.1]));
    r.number("snapshot_bytes", size.0 as u64 * size.1 as u64 * 4);
    r.number("snapshot_engine_ms", json!(spread(&eng)));
    r.number("snapshot_convert_ms", json!(spread(&conv)));
    r.number("snapshot_wrap_us", json!(spread(&wrap)));
    r.number("snapshots_total", eng.len());
    r.number("snapshots_by_policy", svc);
    r.number("page_paint_reports", painted);
    r.number("hide_call_ms", json!(spread(&hide)));
    r.number("show_call_ms", json!(spread(&show)));
    r.number("open_to_popup_frame_ms", json!(col(&|c| c.frame_ms)));
    r.number("open_to_frozen_capture_ms", json!(col(&|c| c.frozen_ms)));
    r.number(
        "popup_frame_to_frozen_capture_ms",
        json!(col(&|c| c.frozen_after_frame_ms)),
    );
    r.number("open_to_hidden_ms", json!(col(&|c| c.hide_ms)));
    r.number("focus_back_ms", json!(col(&|c| c.focus_back_ms)));
    r.number("cache_age_at_freeze_ms", json!(col(&|c| c.cache_age_ms)));
    r.number(
        "captures_per_cycle",
        json!(col(&|c| Some(c.samples as f64))),
    );
    r.number("cycles", json!(cycles));
    r.finish()
}

fn save_png(path: &Path, c: &Capture) {
    let mut rgba = c.bgra.clone();
    for p in rgba.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255;
    }
    if let Some(img) = image::RgbaImage::from_raw(c.w, c.h, rgba) {
        let _ = img.save_with_format(path, image::ImageFormat::Png);
    }
}
