//! The island host on Linux (WebKitGTK) and Windows (WebView2), with the interface of
//! `crate::mac::host`: `Island::create(spec, inbox, window, cx)`, `island.view` (laid out like
//! any element), `post`, `read`, and the same `Incoming` / `Inbox` / `Spec`.
//!
//! The web views come from `fa-island-host`. Two things differ from macOS and are hidden
//! here:
//!
//! - **The web view is created a moment after `create` returns.** WebView2 runs the window's
//!   message loop while it starts, which must not happen inside a GPUI update, and `create`
//!   is called inside one. So `create` returns at once and a task opens the web view between
//!   updates; what is posted or read before that is kept and handed over in order.
//! - **The engine may report from another thread** (WebKitGTK has its own). A task moves the
//!   reports into the window's `Inbox` on the UI thread.
//!
//! A child window is shown where `island.view` is laid out and hidden after a draw that
//! leaves it out (`fa-island-host` does that), so the window swaps the shell for a chat by
//! laying out one view or the other, as on macOS.

use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    time::Duration,
};

pub use fa_island_host::Incoming;
use gpui::{AnyElement, App, Hsla, IntoElement, Window, div};

/// The page an island shows: its start URL, its files, its navigation rule (the same shape as
/// on macOS; the page is served under the plan's island CSP).
pub struct Spec {
    pub start: String,
    pub serve: fn(&str) -> Option<s1_bridge::assets::Asset>,
    pub allow: fn(&str) -> bool,
}

/// The engine's reports, taken by the window's timer (the same shape as on macOS).
pub type Inbox = Rc<RefCell<Vec<Incoming>>>;

/// How often the reports are moved to the window's inbox.
const MOVE: Duration = Duration::from_millis(8);

type Done = Box<dyn Fn(String) + Send + 'static>;

/// What the window asked of an island that is not there yet.
enum Call {
    Post(String),
    Read(String, Done),
}

/// The calls made before the web view exists, oldest first.
#[derive(Default)]
struct Waiting(Vec<Call>);

impl Waiting {
    fn post(&mut self, script: &str) {
        self.0.push(Call::Post(script.to_string()));
    }

    fn read(&mut self, js: &str, done: Done) {
        self.0.push(Call::Read(js.to_string(), done));
    }

    /// Hands every kept call over, in the order it was made.
    fn hand_over(self, mut post: impl FnMut(&str), mut read: impl FnMut(&str, Done)) {
        for call in self.0 {
            match call {
                Call::Post(script) => post(&script),
                Call::Read(js, done) => read(&js, done),
            }
        }
    }
}

enum State {
    Starting(Waiting),
    Live(fa_island_host::Island),
    /// The engine could not make the web view (said once on stderr).
    Failed,
}

/// The island's place in the layout. Like macOS's `NativeView`: clone it into `render`.
#[derive(Clone)]
pub struct View(Rc<RefCell<State>>);

impl View {
    /// A child window paints its own background; kept so that the window's code is the same
    /// on every OS.
    pub fn set_background(&self, _color: impl Into<Hsla>, _cx: &mut App) {}
}

impl IntoElement for View {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        match &*self.0.borrow() {
            State::Live(island) => island.element(),
            // Nothing to place yet; the window is drawn again when the web view exists.
            State::Starting(_) | State::Failed => div().into_any_element(),
        }
    }
}

pub struct Island {
    state: Rc<RefCell<State>>,
    pub view: View,
}

impl Island {
    /// Starts the island in `window` and loads `spec.start`. The web view itself appears a
    /// moment later (see the module comment); an engine that cannot make one says so on
    /// stderr, and the island then stays empty.
    pub fn create(
        spec: Spec,
        inbox: Inbox,
        window: &mut Window,
        cx: &mut App,
    ) -> anyhow::Result<Self> {
        let state = Rc::new(RefCell::new(State::Starting(Waiting::default())));
        let handle = window.window_handle();
        let weak: Weak<RefCell<State>> = Rc::downgrade(&state);
        cx.spawn(async move |cx| {
            let reports = fa_island_host::Inbox::default();
            // Between updates: the engine may run the window's message loop here.
            let spec = fa_island_host::Spec::new(spec.start, spec.serve, spec.allow);
            let opened = fa_island_host::Island::open(spec, reports.clone(), handle, cx);
            let Some(state) = weak.upgrade() else {
                return;
            };
            match opened {
                Ok(island) => {
                    let waiting = match std::mem::replace(&mut *state.borrow_mut(), State::Failed) {
                        State::Starting(waiting) => waiting,
                        State::Live(_) | State::Failed => Waiting::default(),
                    };
                    waiting.hand_over(
                        |script| island.post(script),
                        |js, done| island.read(js, done),
                    );
                    *state.borrow_mut() = State::Live(island);
                    // The view has something to place now.
                    let _ = handle.update(cx, |_, window, _| window.refresh());
                }
                Err(e) => {
                    eprintln!("faustian-app: the island could not be created: {e}");
                    *state.borrow_mut() = State::Failed;
                    return;
                }
            }
            drop(state);
            // Until the island is dropped: the engine's reports, onto the UI thread's inbox.
            while weak.strong_count() > 0 {
                cx.background_executor().timer(MOVE).await;
                let got = reports.take();
                if !got.is_empty() {
                    inbox.borrow_mut().extend(got);
                }
            }
        })
        .detach();
        Ok(Self {
            view: View(state.clone()),
            state,
        })
    }

    /// Runs `js` in the page and hands its JSON result to `done` (on Linux `done` is called
    /// on the engine's thread).
    pub fn read(&self, js: &str, done: impl Fn(String) + Send + 'static) {
        match &mut *self.state.borrow_mut() {
            State::Starting(waiting) => waiting.read(js, Box::new(done)),
            State::Live(island) => island.read(js, done),
            State::Failed => {}
        }
    }

    /// Hands the page one script (a bridge envelope's `to_page_script`).
    pub fn post(&self, script: &str) {
        match &mut *self.state.borrow_mut() {
            State::Starting(waiting) => waiting.post(script),
            State::Live(island) => island.post(script),
            State::Failed => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// What the window posts before the web view exists (the bridge's `sys.init` answer can
    /// only come after the page's hello, but a read or a post made right after `create`
    /// must not be lost or reordered).
    #[test]
    fn calls_made_before_the_web_view_exists_are_handed_over_in_order() {
        let mut waiting = Waiting::default();
        let results: Arc<Mutex<Vec<String>>> = Arc::default();
        waiting.post("one()");
        let into = results.clone();
        waiting.read(
            "document.title",
            Box::new(move |v| into.lock().unwrap().push(v)),
        );
        waiting.post("two()");
        let log = RefCell::new(Vec::new());
        waiting.hand_over(
            |script| log.borrow_mut().push(format!("post {script}")),
            |js, done| {
                log.borrow_mut().push(format!("read {js}"));
                done("\"a title\"".into());
            },
        );
        assert_eq!(
            *log.borrow(),
            ["post one()", "read document.title", "post two()"]
        );
        assert_eq!(*results.lock().unwrap(), ["\"a title\""]);
        // Nothing waits twice.
        Waiting::default().hand_over(|_| panic!("no post"), |_, _| panic!("no read"));
    }
}
