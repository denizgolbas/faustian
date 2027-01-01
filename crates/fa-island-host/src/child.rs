//! Islands that are child windows (Windows, Linux): where the layout puts them, and whether
//! the last draw laid them out at all.
//!
//! A GPUI `NativeView` (macOS) is hidden by GPUI when it is not painted. A child window is
//! not: it stays where it was put. So every draw is followed by a reconcile of the islands
//! of that window: one whose element was laid out in the draw is shown at its slot, one
//! whose element was not is hidden. A window that swaps one island for another in the same
//! place (the shell for a chat) needs nothing more than leaving one element out.

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use gpui::{
    AnyElement, AnyWindowHandle, App, AsyncApp, Hsla, IntoElement, Styled, Window, WindowId,
    canvas, div,
};

#[cfg(target_os = "linux")]
use crate::linux::Web;
#[cfg(windows)]
use crate::win::Web;
use crate::{FileDrops, Inbox, PhysRect, Spec};

type Done = Box<dyn Fn(String) + Send + 'static>;

/// What a window asked of an island whose web view is not there yet.
enum Call {
    Post(String),
    Read(String, Done),
    Load(String),
}

/// The calls made before the web view exists, oldest first, and the last wishes for its
/// visibility and its zoom.
#[derive(Default)]
struct Waiting {
    calls: Vec<Call>,
    hidden: bool,
    zoom: Option<f64>,
}

impl Waiting {
    /// Hands every kept call over, in the order it was made.
    fn hand_over(self, mut each: impl FnMut(Call)) {
        for call in self.calls {
            each(call);
        }
    }
}

/// The file drops an island of this OS really takes: the spec's on Linux, none on Windows,
/// where the drag handler is not bound (see `win`).
fn bound_drops(spec: &Spec) -> Option<FileDrops> {
    if cfg!(windows) {
        None
    } else {
        spec.drops.clone()
    }
}

enum State {
    Starting(Waiting),
    Live(Web),
    /// The engine could not make the web view (said once on stderr).
    Failed,
}

/// The island's place in the layout: clone it into `render`, as a `NativeView` on macOS.
#[derive(Clone)]
pub struct View(Rc<RefCell<State>>);

impl View {
    /// A child window paints its own background; kept so that a window's code is the same
    /// on every OS.
    pub fn set_background(&self, _color: impl Into<Hsla>, _cx: &mut App) {}
}

impl IntoElement for View {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        match &*self.0.borrow() {
            State::Live(web) => web.element(),
            // Nothing to place yet; the window is drawn again when the web view exists.
            State::Starting(_) | State::Failed => div().into_any_element(),
        }
    }
}

/// One island on Windows or Linux: a web view that is a child window of the GPUI window.
pub struct Island {
    state: Rc<RefCell<State>>,
    /// Where files dropped on this island go, if it takes them (`Spec::with_file_drops`;
    /// Linux only, see `win`).
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    drops: Option<FileDrops>,
    /// Put this in the window's layout where the island belongs. The child window follows
    /// it, and is hidden after a draw that leaves it out.
    pub view: View,
}

impl Island {
    /// Starts the island in `window` and loads `spec.start`; call it inside a window update,
    /// as on macOS. The web view itself appears a moment later: WebView2 runs the window's
    /// message loop while it starts, which must not happen inside a GPUI update, so a task
    /// opens it between updates. What is posted, read or loaded before that is kept and
    /// handed over in order. An engine that cannot make a web view says so on stderr, and
    /// the island then stays empty.
    pub fn create(
        spec: Spec,
        inbox: Inbox,
        window: &mut Window,
        cx: &mut App,
    ) -> anyhow::Result<Self> {
        let state = Rc::new(RefCell::new(State::Starting(Waiting::default())));
        let drops = bound_drops(&spec);
        let handle = window.window_handle();
        let weak = Rc::downgrade(&state);
        // The engine reports straight into the window's inbox, from whatever thread it has.
        let reports = (*inbox).clone();
        cx.spawn(async move |cx| {
            let opened = Web::open(spec, reports, handle, cx);
            // The island was dropped while its web view started: the web view goes with it.
            let Some(state) = weak.upgrade() else {
                return;
            };
            match opened {
                Ok(web) => {
                    let waiting = match std::mem::replace(&mut *state.borrow_mut(), State::Failed) {
                        State::Starting(waiting) => waiting,
                        State::Live(_) | State::Failed => Waiting::default(),
                    };
                    if waiting.hidden {
                        web.set_visible(false);
                    }
                    if let Some(zoom) = waiting.zoom {
                        web.set_zoom(zoom);
                    }
                    waiting.hand_over(|call| match call {
                        Call::Post(script) => web.post(&script),
                        Call::Read(js, done) => web.read(&js, done),
                        Call::Load(url) => {
                            web.load(&url);
                        }
                    });
                    *state.borrow_mut() = State::Live(web);
                    // The view has something to place now.
                    let _ = handle.update(cx, |_, window, _| window.refresh());
                }
                Err(e) => {
                    errln!("fa-island-host: the island could not be created: {e}");
                    *state.borrow_mut() = State::Failed;
                }
            }
        })
        .detach();
        Ok(Self {
            view: View(state.clone()),
            state,
            drops,
        })
    }

    /// The same from a task, outside any window update: the web view exists when this
    /// returns, or the error says why not.
    pub fn open(
        spec: Spec,
        inbox: Inbox,
        window: AnyWindowHandle,
        cx: &mut AsyncApp,
    ) -> anyhow::Result<Self> {
        let drops = bound_drops(&spec);
        let web = Web::open(spec, (*inbox).clone(), window, cx)?;
        let state = Rc::new(RefCell::new(State::Live(web)));
        Ok(Self {
            view: View(state.clone()),
            state,
            drops,
        })
    }

    /// TEST ONLY: what the engine's drag handler does when `paths` are dropped at `x`, `y`
    /// of the page, without a mouse. True when the island took the drop (it takes file drops
    /// and `paths` is not empty; never on Windows); the engine's own delivery of a real drag
    /// is not part of it.
    #[cfg(feature = "test-hooks")]
    pub fn drop_for_test(&self, paths: Vec<std::path::PathBuf>, x: i32, y: i32) -> bool {
        let drop = wry::DragDropEvent::Drop {
            paths,
            position: (x, y),
        };
        self.drops.as_ref().is_some_and(|d| crate::dragged(d, drop))
    }

    /// TEST ONLY (WebView2): the page's script heap after a full garbage collection, as the
    /// DevTools protocol says it (JSON with `usedSize`), or why there is none.
    #[cfg(all(feature = "test-hooks", windows))]
    pub fn heap_after_gc_for_test(
        &self,
        done: impl FnOnce(Result<String, String>) + Send + 'static,
    ) {
        match &*self.state.borrow() {
            State::Live(web) => web.heap_after_gc_for_test(done),
            State::Starting(_) | State::Failed => done(Err("the web view is not there".into())),
        }
    }

    /// The island as an element ([`Island::view`], cloned).
    pub fn element(&self) -> AnyElement {
        self.view.clone().into_any_element()
    }

    /// Hides an island that is still in the layout, or lets it be shown again.
    pub fn set_visible(&self, visible: bool) {
        match &mut *self.state.borrow_mut() {
            State::Starting(waiting) => waiting.hidden = !visible,
            State::Live(web) => web.set_visible(visible),
            State::Failed => {}
        }
    }

    /// The warm state of plan/03 §4.8 (WebView2's low memory level). True when the engine
    /// has such a level and took it.
    pub fn set_memory_low(&self, low: bool) -> bool {
        match &*self.state.borrow() {
            State::Live(web) => web.set_memory_low(low),
            State::Starting(_) | State::Failed => false,
        }
    }

    /// Draws the page at `zoom` times its CSS size (1.0 is as written), as the engine's own
    /// zoom: the page lays out in a viewport that much smaller. A wish made while the web
    /// view starts is kept; the last one wins.
    pub fn set_zoom(&self, zoom: f64) {
        match &mut *self.state.borrow_mut() {
            State::Starting(waiting) => waiting.zoom = Some(zoom),
            State::Live(web) => web.set_zoom(zoom),
            State::Failed => {}
        }
    }

    /// Hands the page one script (a bridge envelope's `to_page_script`). False when there
    /// is no web view to take it; a call made while the web view starts is kept.
    pub fn try_post(&self, script: &str) -> bool {
        match &mut *self.state.borrow_mut() {
            State::Starting(waiting) => {
                waiting.calls.push(Call::Post(script.to_string()));
                true
            }
            State::Live(web) => web.try_post(script),
            State::Failed => false,
        }
    }

    /// [`Island::try_post`], with a refusal written to stderr.
    pub fn post(&self, script: &str) {
        if !self.try_post(script) {
            errln!("fa-island-host: island call failed");
        }
    }

    /// Runs `js` in the page and hands its result, as JSON, to `done` (on Linux `done` is
    /// called on the engine's thread).
    pub fn read(&self, js: &str, done: impl Fn(String) + Send + 'static) {
        match &mut *self.state.borrow_mut() {
            State::Starting(waiting) => waiting
                .calls
                .push(Call::Read(js.to_string(), Box::new(done))),
            State::Live(web) => web.read(js, done),
            State::Failed => {}
        }
    }

    /// How often the host loaded the page again because its web content process had ended
    /// (macOS watches for that, see `StartWatch`). Not watched on Windows and Linux: always 0.
    pub fn restarts(&self) -> u32 {
        0
    }

    /// Whether the host gave up a page: on Windows, one that asked for no file in
    /// `win::START_WAIT`, or any page of an island thread that was left for one (the window
    /// makes the island anew, on the next island generation). Not watched on Linux: always
    /// false there.
    pub fn gave_up(&self) -> bool {
        #[cfg(windows)]
        if let State::Live(web) = &*self.state.borrow() {
            return web.gave_up();
        }
        false
    }

    /// Whether a page was given up only because its island thread was left for another
    /// island's page (Windows), not for its own wait: not its own failure, so a window makes
    /// it anew without counting that against its one try. Never on Linux.
    pub fn left_behind(&self) -> bool {
        #[cfg(windows)]
        if let State::Live(web) = &*self.state.borrow() {
            return web.left_behind();
        }
        false
    }

    /// Windows and Linux: gives the web view the keyboard (the OS focus). Nothing while the
    /// web view is not there.
    pub fn focus(&self) {
        if let State::Live(web) = &*self.state.borrow() {
            web.focus();
        }
    }

    /// Windows and Linux: gives the keyboard back to the GPUI window; true if it has it
    /// afterwards. False while the web view is not there.
    pub fn unfocus(&self) -> bool {
        match &*self.state.borrow() {
            State::Live(web) => web.unfocus(),
            _ => false,
        }
    }

    /// A picture of the page as the engine draws it, as PNG bytes, handed to `done` (on
    /// the engine's thread). An island with no web view answers with the reason.
    pub fn snapshot(&self, done: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static) {
        match &*self.state.borrow() {
            State::Live(web) => web.snapshot(done),
            State::Starting(_) => done(Err("the web view is not there yet".into())),
            State::Failed => done(Err("the engine made no web view".into())),
        }
    }

    /// The clipboard's picture as PNG bytes, for the page's `clip.readFiles` after the user's
    /// paste key in this island (`linux::Web::pasted_image`), handed to `done` on the engine's
    /// thread; an island with no web view has had no key pressed in it.
    #[cfg(target_os = "linux")]
    pub fn pasted_image(
        &self,
        done: impl FnOnce(Result<Option<Vec<u8>>, &'static str>) + Send + 'static,
    ) {
        match &*self.state.borrow() {
            State::Live(web) => web.pasted_image(done),
            State::Starting(_) | State::Failed => done(Err(crate::NO_PASTE_KEY)),
        }
    }

    /// The page's `clip.readFiles` refused at once ([`crate::no_clipboard_read`]): WebView2
    /// gives the page the pasted picture itself, so the host reads no clipboard for it.
    #[cfg(windows)]
    pub fn pasted_image(
        &self,
        done: impl FnOnce(Result<Option<Vec<u8>>, &'static str>) + Send + 'static,
    ) {
        crate::no_clipboard_read(done);
    }

    /// Loads another URL of the island's origin (the navigation rule still applies).
    pub fn load(&self, url: &str) -> bool {
        match &mut *self.state.borrow_mut() {
            State::Starting(waiting) => {
                waiting.calls.push(Call::Load(url.to_string()));
                true
            }
            State::Live(web) => web.load(url),
            State::Failed => false,
        }
    }
}

/// What the engine's child window is told.
pub(crate) enum Change {
    Bounds(PhysRect),
    Visible(bool),
}

thread_local! {
    /// The live child islands of this process (the UI thread's).
    static SLOTS: RefCell<Vec<Weak<Slot>>> = const { RefCell::new(Vec::new()) };
    /// The windows whose draw is running and has a reconcile queued. One per draw: a second
    /// reconcile after the same draw would find no island laid out and hide them all.
    static DRAWING: RefCell<Vec<WindowId>> = const { RefCell::new(Vec::new()) };
}

/// One island's place in its window.
pub(crate) struct Slot {
    apply: Box<dyn Fn(Change)>,
    window: Cell<Option<WindowId>>,
    placed: Cell<Option<PhysRect>>,
    /// Laid out in the draw that is running (or has just run and is not yet reconciled).
    seen: Cell<bool>,
    /// Laid out in the last reconciled draw.
    laid_out: Cell<bool>,
    /// What the app asked for with `set_visible`.
    wanted: Cell<bool>,
    /// What the child window was last told.
    shown: Cell<bool>,
}

impl Slot {
    /// `apply` talks to the engine's child window, which starts hidden.
    pub(crate) fn new(apply: impl Fn(Change) + 'static) -> Rc<Self> {
        let slot = Rc::new(Self {
            apply: Box::new(apply),
            window: Cell::new(None),
            placed: Cell::new(None),
            seen: Cell::new(false),
            laid_out: Cell::new(false),
            wanted: Cell::new(true),
            shown: Cell::new(false),
        });
        SLOTS.with(|slots| {
            let mut slots = slots.borrow_mut();
            slots.retain(|s| s.strong_count() > 0);
            slots.push(Rc::downgrade(&slot));
        });
        slot
    }

    fn show(&self, visible: bool) {
        if self.shown.replace(visible) != visible {
            (self.apply)(Change::Visible(visible));
        }
    }

    /// This draw laid the island out at `rect`. True when a reconcile has to be queued: for
    /// the first island of the window that this draw lays out.
    fn laid_out_at(&self, rect: PhysRect, window: WindowId) -> bool {
        self.window.set(Some(window));
        if self.placed.replace(Some(rect)) != Some(rect) {
            (self.apply)(Change::Bounds(rect));
        }
        self.seen.set(true);
        DRAWING.with(|drawing| {
            let mut drawing = drawing.borrow_mut();
            let first = !drawing.contains(&window);
            if first {
                drawing.push(window);
            }
            first
        })
    }

    /// After a draw of the slot's window.
    fn settle(&self) {
        let seen = self.seen.replace(false);
        self.laid_out.set(seen);
        self.show(seen && self.wanted.get());
    }

    /// The app's wish. An island that the last draw did not lay out stays hidden whatever
    /// the wish is.
    pub(crate) fn set_visible(&self, visible: bool) {
        self.wanted.set(visible);
        self.show(visible && self.laid_out.get());
    }

    /// The element: its prepaint runs once per drawn frame with the slot's rectangle.
    pub(crate) fn element(self: &Rc<Self>) -> AnyElement {
        let slot = self.clone();
        canvas(
            move |bounds, window, cx| {
                let rect = PhysRect::of(
                    bounds.origin.x.into(),
                    bounds.origin.y.into(),
                    bounds.size.width.into(),
                    bounds.size.height.into(),
                    window.scale_factor(),
                );
                let id = window.window_handle().window_id();
                if slot.laid_out_at(rect, id) {
                    // Runs when the update that draws is over: every element of this draw
                    // has had its prepaint by then.
                    cx.defer(move |_| reconcile(id));
                }
            },
            |_, _, _, _| {},
        )
        .size_full()
        .into_any_element()
    }
}

/// Shows the islands of `window` that the draw laid out and hides the others.
fn reconcile(window: WindowId) {
    DRAWING.with(|drawing| drawing.borrow_mut().retain(|w| *w != window));
    let slots: Vec<Rc<Slot>> =
        SLOTS.with(|slots| slots.borrow().iter().filter_map(Weak::upgrade).collect());
    for slot in slots {
        if slot.window.get() == Some(window) {
            slot.settle();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Log = Rc<RefCell<Vec<String>>>;

    fn slot(name: &'static str, log: &Log) -> Rc<Slot> {
        let log = log.clone();
        Slot::new(move |change| {
            log.borrow_mut().push(match change {
                Change::Bounds(r) => format!("{name} at {},{} {}x{}", r.x, r.y, r.w, r.h),
                Change::Visible(v) => format!("{name} {}", if v { "shown" } else { "hidden" }),
            });
        })
    }

    fn rect(x: i32) -> PhysRect {
        PhysRect {
            x,
            y: 36,
            w: 800,
            h: 600,
        }
    }

    fn took(log: &Log) -> Vec<String> {
        std::mem::take(&mut *log.borrow_mut())
    }

    #[test]
    fn a_draw_shows_what_it_laid_out_and_hides_the_rest() {
        let log = Log::default();
        let window = WindowId::from(7u64);
        let (shell, chat) = (slot("shell", &log), slot("chat", &log));
        // First draw: only the shell is in the layout.
        assert!(
            shell.laid_out_at(rect(0), window),
            "the first asks for a reconcile"
        );
        assert!(!shell.laid_out_at(rect(0), window), "once per draw");
        reconcile(window);
        assert_eq!(took(&log), ["shell at 0,36 800x600", "shell shown"]);
        // The same draw again changes nothing.
        shell.laid_out_at(rect(0), window);
        reconcile(window);
        assert!(took(&log).is_empty());
        // The chat takes the shell's place: the shell is left out of the layout.
        chat.laid_out_at(rect(0), window);
        reconcile(window);
        assert_eq!(
            took(&log),
            ["chat at 0,36 800x600", "shell hidden", "chat shown"]
        );
        // And back, moved by a resize.
        shell.laid_out_at(rect(10), window);
        reconcile(window);
        assert_eq!(
            took(&log),
            ["shell at 10,36 800x600", "shell shown", "chat hidden"]
        );
    }

    /// The chat is laid out over the shell: two islands in one draw. Each island's prepaint
    /// must not queue its own reconcile, or the second one, finding nothing laid out any
    /// more, would hide both (it did: the app's chat never became visible on Linux).
    #[test]
    fn two_islands_laid_out_in_one_draw_are_both_shown() {
        let log = Log::default();
        let window = WindowId::from(11u64);
        let (shell, chat) = (slot("shell", &log), slot("chat", &log));
        let mut queued = 0;
        for _draw in 0..3 {
            for island in [&shell, &chat] {
                if island.laid_out_at(rect(0), window) {
                    queued += 1;
                }
            }
            // What the draw queued runs when it is over.
            for _ in 0..std::mem::take(&mut queued) {
                reconcile(window);
            }
        }
        assert_eq!(
            took(&log),
            [
                "shell at 0,36 800x600",
                "chat at 0,36 800x600",
                "shell shown",
                "chat shown"
            ]
        );
        // The chat leaves (the new agent dialog takes its room): only it is hidden.
        assert!(shell.laid_out_at(rect(0), window));
        reconcile(window);
        assert_eq!(took(&log), ["chat hidden"]);
    }

    #[test]
    fn the_apps_wish_cannot_show_an_island_that_is_not_laid_out() {
        let log = Log::default();
        let window = WindowId::from(8u64);
        let island = slot("island", &log);
        island.set_visible(true);
        assert!(took(&log).is_empty(), "never laid out: stays hidden");
        island.laid_out_at(rect(0), window);
        reconcile(window);
        assert_eq!(took(&log), ["island at 0,36 800x600", "island shown"]);
        island.set_visible(false);
        assert_eq!(took(&log), ["island hidden"]);
        // A draw does not override the wish.
        island.laid_out_at(rect(0), window);
        reconcile(window);
        assert!(took(&log).is_empty());
        island.set_visible(true);
        assert_eq!(took(&log), ["island shown"]);
    }

    /// A window posts and reads right after `create`, before the web view exists: nothing
    /// may be lost or reordered.
    #[test]
    fn calls_made_before_the_web_view_exists_are_handed_over_in_order() {
        let mut waiting = Waiting::default();
        let results: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
        waiting.calls.push(Call::Post("one()".into()));
        let into = results.clone();
        waiting.calls.push(Call::Read(
            "document.title".into(),
            Box::new(move |v| into.lock().unwrap().push(v)),
        ));
        waiting
            .calls
            .push(Call::Load("faustian-island://probe/b.html".into()));
        waiting.calls.push(Call::Post("two()".into()));
        let mut log = Vec::new();
        waiting.hand_over(|call| match call {
            Call::Post(script) => log.push(format!("post {script}")),
            Call::Read(js, done) => {
                log.push(format!("read {js}"));
                done("\"a title\"".into());
            }
            Call::Load(url) => log.push(format!("load {url}")),
        });
        assert_eq!(
            log,
            [
                "post one()",
                "read document.title",
                "load faustian-island://probe/b.html",
                "post two()"
            ]
        );
        assert_eq!(*results.lock().unwrap(), ["\"a title\""]);
        Waiting::default().hand_over(|_| panic!("nothing waited"));
    }

    #[test]
    fn another_windows_draw_leaves_an_island_alone() {
        let log = Log::default();
        let (here, there) = (WindowId::from(9u64), WindowId::from(10u64));
        let (a, b) = (slot("a", &log), slot("b", &log));
        a.laid_out_at(rect(0), here);
        reconcile(here);
        b.laid_out_at(rect(0), there);
        reconcile(there);
        assert_eq!(
            took(&log),
            [
                "a at 0,36 800x600",
                "a shown",
                "b at 0,36 800x600",
                "b shown"
            ]
        );
    }
}
