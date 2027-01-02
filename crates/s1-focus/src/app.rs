//! The spike's window, the same on every OS: a native bar with two stops, the island, and a
//! native foot with one stop. All focus decisions are `s1_focus::handover`'s; this file feeds
//! it (native keys, the island's messages, native focus changes) and carries out its effects
//! through the OS-specific [`crate::host`].

use std::{
    cell::Cell,
    io::Write as _,
    rc::Rc,
    time::{Duration, Instant},
};

use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, AppContext as _, AsyncApp, Bounds, Context, FocusHandle, InteractiveElement as _,
    IntoElement, KeyDownEvent, Keystroke, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, TitlebarOptions, Window, WindowBounds, WindowHandle, WindowOptions, div, px, rgb,
    size,
};
use s1_bridge::{
    envelope::Envelope,
    origin::Platform,
    session::{Inbound, Session},
};
use s1_focus::{
    BAR_HEIGHT, WINDOW_TITLE,
    args::Args,
    assets,
    chord::Chord,
    handover::{Effect, Handover},
    keymap::KeyTable,
    msg,
    mutate::{self, Mutation},
    test_run::{self, Drive, FocusTest, Input},
};
use serde_json::{Value, json};

use crate::host;

/// What the engine and the OS report, from whatever thread they report it on.
#[derive(Debug, Clone)]
pub enum HostEvent {
    /// A page → host message with the URL of the page that sent it.
    Message {
        from: String,
        raw: String,
    },
    NavigationDenied(String),
    NewWindowDenied(String),
    /// Whether the window can take keys now.
    Keyboard {
        ok: bool,
        detail: String,
    },
}

pub type Events = mpsc::UnboundedSender<HostEvent>;

/// One JSON object per line on stdout.
pub fn emit(event: &str, mut fields: Value) {
    if let Some(map) = fields.as_object_mut() {
        map.insert("event".into(), event.into());
    }
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{fields}");
    let _ = out.flush();
}

const WINDOW_SIZE: (f32, f32) = (900.0, 600.0);
const KEYBOARD_RETRY: Duration = Duration::from_millis(250);

pub struct FocusView {
    session: Session,
    handover: Handover,
    stops: Vec<(String, FocusHandle)>,
    root: FocusHandle,
    pub island: Option<host::Island>,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    events: Events,
    test: Option<FocusTest>,
    /// `--out`: where the test's report goes as a file.
    out: Option<std::path::PathBuf>,
    /// The handover's first effect went out.
    begun: bool,
    /// The host said the window can take keys; until then it is asked again.
    keyboard_ok: bool,
    keyboard_asked: Instant,
    native_focus: Option<String>,
    last_action: SharedString,
    island_failed: bool,
    /// The island was closed for quitting; a frame drawn after that must not make another.
    closing: bool,
    _focus_subscriptions: Vec<Subscription>,
}

/// What one timer tick leaves for the code outside the window update.
#[derive(Default)]
struct Tick {
    drives: Vec<Drive>,
    /// The test is over: its exit code.
    done: Option<i32>,
}

impl FocusView {
    fn new(
        args: &Args,
        table: KeyTable,
        events: Events,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let platform = Platform::current();
        let handover = Handover::new(test_run::ring(), table.clone(), platform);
        let stops: Vec<(String, FocusHandle)> = handover
            .ring()
            .natives()
            .map(|name| (name.to_string(), cx.focus_handle()))
            .collect();
        let mut subscriptions = Vec::new();
        for (_, handle) in &stops {
            subscriptions.push(cx.on_focus(handle, window, |this, window, cx| {
                this.native_focus_moved(window, cx)
            }));
            subscriptions.push(cx.on_blur(handle, window, |this, window, cx| {
                this.native_focus_moved(window, cx)
            }));
        }
        emit(
            "keys",
            json!({ "table": table.name, "source": table.source, "reserved": handover.reserved() }),
        );
        Self {
            session: Session::new(assets::policy(handover.reserved()), platform),
            test: args
                .focus_test
                .then(|| FocusTest::new(platform, &table, host::caps(args), Instant::now())),
            out: args.out.clone(),
            handover,
            stops,
            root: cx.focus_handle(),
            island: None,
            events,
            begun: false,
            keyboard_ok: false,
            keyboard_asked: Instant::now(),
            native_focus: None,
            last_action: "—".into(),
            island_failed: false,
            closing: false,
            _focus_subscriptions: subscriptions,
        }
    }

    fn observe(&mut self, input: Input) {
        if let Some(test) = &mut self.test {
            test.input(input);
        }
    }

    /// GPUI's focus may have moved: by an effect, or by a click on a stop.
    fn native_focus_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self
            .stops
            .iter()
            .find(|(_, handle)| handle.is_focused(window))
            .map(|(name, _)| name.clone());
        if now == self.native_focus {
            return;
        }
        self.native_focus = now.clone();
        emit("native_focus", json!({ "stop": now }));
        self.observe(Input::NativeFocus(now.clone()));
        if let Some(stop) = now {
            let effects = self.handover.native_focused(&stop);
            self.apply(effects, window, cx);
        }
        cx.notify();
    }

    /// The key table's reserved chords, as the page is told (`sys.init.reserved`).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn reserved(&self) -> Vec<String> {
        self.handover.reserved()
    }

    /// A key GPUI dispatched in the window.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chord) = chord_of(&event.keystroke) else {
            return;
        };
        if self.handover.owner().on_island().is_some() {
            // Only where GPUI sees keys while the web view has the keyboard (macOS): a
            // reserved chord offered before the view, or a key the view left.
            emit("key_while_island", json!({ "chord": chord.to_string() }));
        } else {
            emit("native_key", json!({ "chord": chord.to_string() }));
            self.observe(Input::NativeKey(chord.to_string()));
        }
        let effects = self.handover.native_key(&chord);
        if !effects.is_empty() {
            cx.stop_propagation();
        }
        self.apply(effects, window, cx);
    }

    fn on_host_event(&mut self, event: HostEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (from, raw) = match event {
            HostEvent::Message { from, raw } => (from, raw),
            HostEvent::NavigationDenied(url) => {
                return emit("navigation_denied", json!({ "url": url }));
            }
            HostEvent::NewWindowDenied(url) => {
                return emit("new_window_denied", json!({ "url": url }));
            }
            HostEvent::Keyboard { ok, detail } => {
                emit("keyboard", json!({ "ok": ok, "detail": detail }));
                self.keyboard_ok = ok;
                return self.observe(Input::Keyboard { ok, detail });
            }
        };
        let got = self.session.receive(&from, &raw, Instant::now());
        if let (Some(reply), Some(island)) = (&got.reply, &self.island) {
            island.post(reply.to_page_script());
        }
        match got.inbound {
            Inbound::Hello(hello) => {
                emit("hello", json!({ "page": hello.page, "kind": hello.kind }));
                let effects = self.handover.page_loaded(test_run::ISLAND);
                self.apply(effects, window, cx);
            }
            Inbound::Ready(ready) => {
                emit("ready", json!({ "painted_ms": ready.painted_ms }));
                self.observe(Input::PageReady);
            }
            Inbound::App(env) => {
                emit("page", json!({ "t": env.t, "b": env.b }));
                self.observe(Input::Page(env.clone()));
                let effects = self.handover.page(test_run::ISLAND, &env);
                self.apply(effects, window, cx);
            }
            Inbound::Dropped(why) => emit("bridge_refused", json!({ "why": why })),
            Inbound::Pong { .. } | Inbound::Reply(_) => {}
        }
    }

    fn apply(&mut self, effects: Vec<Effect>, window: &mut Window, cx: &mut Context<Self>) {
        self.carry_out(effects, true, window, cx);
    }

    /// Carries out the handover's effects. `take_keyboard` is false only for the first
    /// effect of a window that is not under test: it focuses its first stop without asking
    /// the OS for the keyboard, as any window that just opened.
    fn carry_out(
        &mut self,
        effects: Vec<Effect>,
        take_keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for effect in effects {
            match effect {
                Effect::FocusNative { stop } => {
                    emit("effect", json!({ "focus_native": stop }));
                    if let Some(island) = &self.island
                        && take_keyboard
                        && !mutate::on(Mutation::NoKeyboardOut)
                    {
                        island.keyboard_out(window, cx);
                    }
                    if let Some((_, handle)) = self.stops.iter().find(|(name, _)| *name == stop) {
                        window.focus(handle, cx);
                    }
                }
                Effect::FocusIsland { entry, .. } => {
                    emit("effect", json!({ "focus_island": entry }));
                    let Some(island) = &self.island else { continue };
                    if mutate::on(Mutation::NoKeyboardIn) {
                        window.blur(cx);
                    } else {
                        island.keyboard_in(window, cx);
                    }
                    // After the web view has the keyboard (plan §4.4).
                    let enter = Envelope::event(msg::ENTER, Some(json!({ "entry": entry })));
                    island.post(enter.to_page_script());
                }
                Effect::BlurNative => {
                    emit("effect", json!({ "blur_native": true }));
                    if let Some(island) = &self.island {
                        island.took_keyboard(window, cx);
                    }
                }
                Effect::Sequel { waiting } => {
                    emit("effect", json!({ "sequel": waiting }));
                    if let Some(island) = &self.island {
                        let chords = json!({ "chords": self.handover.reserved() });
                        island.post(Envelope::event(msg::RESERVED, Some(chords)).to_page_script());
                    }
                }
                Effect::Run {
                    action,
                    args,
                    chord,
                    source,
                } => {
                    emit(
                        "action",
                        json!({ "id": action, "args": args, "chord": chord, "source": source }),
                    );
                    self.last_action = format!("{action} ({chord})").into();
                    self.observe(Input::Ran { action, source });
                }
            }
        }
        self.native_focus_moved(window, cx);
        cx.notify();
    }

    /// Every few milliseconds: start the handover once the island exists, move the test on.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Tick {
        let mut tick = Tick::default();
        if self.island_failed {
            tick.done = Some(3);
            return tick;
        }
        // Only the focus test takes the keyboard for the window (X input focus, the Windows
        // foreground). Without it this is an ordinary window: it gets the keyboard when the
        // person, or the window manager, gives it, and never pulls itself to the front.
        let testing = self.test.is_some();
        if !self.begun
            && let Some(island) = &self.island
        {
            self.begun = true;
            if testing {
                self.keyboard_asked = Instant::now();
                island.check_keyboard(window, cx);
            }
            let start = self.handover.start();
            self.carry_out(start, testing, window, cx);
        }
        // A click on a native stop moves GPUI's focus at once, but its focus listeners only run
        // with the next frame, and a window whose island has the keyboard may not draw one
        // for a while (measured on X11: seconds). So the focused stop is also read here.
        self.native_focus_moved(window, cx);
        // A window that is not mapped yet, or not yet the foreground window, cannot take the
        // keyboard; the test asks again until it can.
        if testing
            && !self.keyboard_ok
            && self.keyboard_asked.elapsed() >= KEYBOARD_RETRY
            && let Some(island) = &self.island
        {
            self.keyboard_asked = Instant::now();
            island.check_keyboard(window, cx);
        }
        let Some(test) = &mut self.test else {
            return tick;
        };
        for drive in test.tick(Instant::now(), &self.handover.counts) {
            emit("drive", json!({ "do": format!("{drive:?}") }));
            match drive {
                Drive::Post(env) => {
                    if let Some(island) = &self.island {
                        island.post(env.to_page_script());
                    }
                }
                other => tick.drives.push(other),
            }
        }
        if let Some(report) = test.finished() {
            emit("focus_test", json!(report));
            if let Some(path) = &self.out
                && let Err(e) = std::fs::write(path, format!("{:#}\n", json!(report)))
            {
                eprintln!("faustian-focus: cannot write {}: {e}", path.display());
            }
            tick.done = Some(if report.pass { 0 } else { 1 });
        }
        tick
    }

    fn stop(&self, name: &str, label: &'static str) -> impl IntoElement + use<> {
        let (_, handle) = self
            .stops
            .iter()
            .find(|(n, _)| n == name)
            .expect("a stop of the ring");
        div()
            .id(SharedString::from(name.to_string()))
            .track_focus(handle)
            .flex_none()
            .w(px(120.))
            .h(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .border_2()
            .border_color(rgb(0x2a2c33))
            .bg(rgb(0x2a2c33))
            .text_sm()
            .focus(|style| style.border_color(rgb(0xffd60a)))
            .child(label)
    }

    fn bar(&self) -> gpui::Div {
        div()
            .flex_none()
            .h(px(BAR_HEIGHT))
            .w_full()
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(rgb(0x3e63dd))
    }
}

/// GPUI's keystroke as a chord; `None` for a key the chord grammar has no name for.
fn chord_of(keystroke: &Keystroke) -> Option<Chord> {
    let m = keystroke.modifiers;
    Chord::new(
        m.control,
        m.alt,
        m.shift,
        m.platform,
        &keystroke.key.to_lowercase(),
    )
}

impl Render for FocusView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = format!("{:?}", self.handover.owner());
        let status = format!(
            "tuş tablosu: {} · klavye: {owner} · son eylem: {}",
            self.handover.table().name,
            self.last_action
        );
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .track_focus(&self.root)
            .on_key_down(cx.listener(Self::on_key))
            .child(
                self.bar()
                    .child(self.stop("n1", "Yerel 1"))
                    .child(self.stop("n2", "Yerel 2"))
                    .child(div().text_sm().child(status)),
            )
            .child(self.island_slot(cx))
            .child(self.bar().child(self.stop("n3", "Yerel 3")))
    }
}

#[cfg(target_os = "macos")]
impl FocusView {
    /// On macOS the island is a GPUI `NativeView` element.
    fn island_slot(&mut self, _cx: &mut Context<Self>) -> gpui::Div {
        let slot = div().flex_1().w_full();
        match &self.island {
            Some(island) => slot.child(island.view.clone()),
            None => slot,
        }
    }
}

#[cfg(not(target_os = "macos"))]
impl FocusView {
    /// Elsewhere the island is a child window that follows this slot's rectangle.
    fn island_slot(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let entity = cx.entity();
        div().flex_1().w_full().child(
            gpui::canvas(
                move |bounds, window, cx| entity.update(cx, |this, _| this.place(bounds, window)),
                |_, _, _, _| {},
            )
            .size_full(),
        )
    }

    fn place(&mut self, bounds: Bounds<gpui::Pixels>, window: &mut Window) {
        let rect = host::rect(bounds, window.scale_factor());
        match &self.island {
            Some(island) => island.place(rect),
            None => self.create_in_frame(rect, window),
        }
    }

    /// Linux: the X child can be made as soon as the slot is known, inside the frame.
    #[cfg(target_os = "linux")]
    fn create_in_frame(&mut self, rect: host::Slot, window: &mut Window) {
        if self.island_failed || self.closing {
            return;
        }
        match host::Island::create_in(window, rect, self.events.clone()) {
            Ok(island) => self.island = Some(island),
            Err(msg) => {
                self.island_failed = true;
                emit("island_error", json!({ "msg": msg }));
            }
        }
    }

    /// Windows: the island is created outside the frame (`host::start`).
    #[cfg(not(target_os = "linux"))]
    fn create_in_frame(&mut self, _rect: host::Slot, _window: &mut Window) {}
}

fn window_options(args: &Args, cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(WINDOW_TITLE.into()),
            ..Default::default()
        }),
        show: !args.hidden,
        focus: !args.hidden,
        ..Default::default()
    }
}

/// Runs the app and returns the exit code: 0 the test passed (or the window was closed), 1 a
/// check failed, 3 the run timed out or could not start.
pub fn run(args: Args, table: KeyTable) -> i32 {
    let code = Rc::new(Cell::new(0));
    let exit = code.clone();
    let app = host::application(&args);
    app.run(move |cx: &mut App| {
        let (events, mut from_host) = mpsc::unbounded::<HostEvent>();
        let view_args = args.clone();
        let view_events = events.clone();
        let opened = cx.open_window(window_options(&args, cx), move |window, cx| {
            emit("window_open", json!({}));
            cx.new(|cx| FocusView::new(&view_args, table, view_events, window, cx))
        });
        cx.spawn(async move |cx| {
            let window = match opened.await {
                Ok(window) => window,
                Err(e) => {
                    emit(
                        "error",
                        json!({ "stage": "open_window", "msg": e.to_string() }),
                    );
                    return finish(None, 3, &exit, cx);
                }
            };
            let pump = cx.spawn(async move |cx| {
                while let Some(event) = from_host.next().await {
                    let alive = window
                        .update(cx, |view, window, cx| view.on_host_event(event, window, cx))
                        .is_ok();
                    if !alive {
                        break;
                    }
                }
            });
            let code = drive(&args, window, events, cx).await;
            drop(pump);
            finish(Some(window), code, &exit, cx);
        })
        .detach();
    });
    code.get()
}

/// The timer loop: creates the island where that must happen outside a window update, ticks
/// the view, and presses the test's keys outside any update (a synthesized key is handled
/// before the call returns on macOS).
async fn drive(
    args: &Args,
    window: WindowHandle<FocusView>,
    events: Events,
    cx: &mut AsyncApp,
) -> i32 {
    let started = Instant::now();
    let driver = match host::start(args, window, events, cx).await {
        Ok(driver) => driver,
        Err(msg) => {
            emit("island_error", json!({ "msg": msg }));
            return 3;
        }
    };
    loop {
        cx.background_executor()
            .timer(Duration::from_millis(10))
            .await;
        driver.pump();
        let Ok(tick) = window.update(cx, |view, window, cx| view.tick(window, cx)) else {
            // The window was closed by hand.
            return 0;
        };
        for drive in tick.drives {
            match drive {
                Drive::Key(chord) => driver.press(&chord),
                Drive::Pointer(over) => driver.pointer(over),
                Drive::Click(over) => driver.click(over),
                Drive::Post(_) => {}
            }
        }
        if let Some(code) = tick.done {
            return code;
        }
        if args
            .exit_after
            .is_some_and(|after| started.elapsed() >= after)
        {
            emit("timeout_quit", json!({}));
            return 3;
        }
    }
}

/// The island goes first, then the window (the Linux host needs that order), then the app.
fn finish(window: Option<WindowHandle<FocusView>>, code: i32, exit: &Cell<i32>, cx: &mut AsyncApp) {
    exit.set(code);
    if let Some(window) = window {
        let _ = window.update(cx, |view, _, _| {
            view.closing = true;
            if let Some(island) = view.island.take() {
                let closed = island.close();
                emit("quit", json!({ "island_closed": closed, "code": code }));
            }
        });
    }
    // GPUI's quit on macOS ends the process with code 0 (NSApplication terminate:).
    #[cfg(target_os = "macos")]
    std::process::exit(code);
    #[cfg(not(target_os = "macos"))]
    cx.update(|cx| cx.quit());
}
