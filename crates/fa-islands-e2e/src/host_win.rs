//! The Windows host: the app's own island host (`fa-island-host`), whose WebView2 web views
//! are made and live on a thread of their own. This scene had a host of its own before, which
//! made the web views on the UI thread; the watchdog's verdict was about that host, not the
//! one the app uses.
//!
//! What the watchdog is told here:
//!
//! - a **wait** from the island being asked for until its web view is made
//!   ([`Inner::each_frame`] ends it). The work is on the island thread, so this is not
//!   island work on the UI thread; the frames drawn meanwhile are reported apart, and the
//!   scene judges the longest of them (`app.rs`, `CREATION_FRAME_MS`);
//! - `ipc`: a page's message, taken from the island's inbox once a frame and handled here,
//!   which is island work on the UI thread like every host call. As many as fit the frame's
//!   budget are handled in it, the rest in the next frames, in order (`sched::Spread`).
//!   Each one is given to the watchdog with the UI thread's CPU time in it (`cpu.rs`): one
//!   that was mostly off the CPU is set down to the machine, and logged here as it happens
//!   (`machine_call`).
//!
//! The islands' web views follow elements laid out in the scene's root view
//! ([`Hosts::frame_hook`]), as in the app's window.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    num::NonZeroIsize,
    rc::Rc,
    sync::{Arc, Mutex, OnceLock},
    time::Instant,
};

use fa_island_host::{Incoming, Reports, Spec, win::Web};
use fa_islands::{sched::Spread, watchdog::Watchdog};
use gpui::AnyElement;
use s1_bridge::{
    assets::Asset,
    origin::{self, Platform},
    test_run::Action,
};
use s3_chats::{
    PhysRect,
    control::Controller,
    pages::{KINDS, OPEN_PAGES, Pages},
};
use serde_json::json;

/// The pages every island is served from. The island host's `Spec` takes plain functions,
/// so the pages are the process's ([`Hosts::new`] sets them once).
static PAGES: OnceLock<Arc<Pages>> = OnceLock::new();

/// The scheme handler's file for `url`, as `Pages::respond` serves the plan's pages: the
/// file of the kind the URL names, and none of the pages that are only for the origin
/// experiment.
fn serve(url: &str) -> Option<Asset> {
    let pages = PAGES.get()?;
    let (kind, path) = KINDS.iter().find_map(|kind| {
        origin::request_path_on(url, kind, Platform::current()).map(|path| (*kind, path))
    })?;
    if OPEN_PAGES.contains(&path) {
        return None;
    }
    pages.asset(kind, path)
}

fn allow_chat(url: &str) -> bool {
    origin::navigation_allowed(url, "chat", Platform::current())
}

fn allow_shell(url: &str) -> bool {
    origin::navigation_allowed(url, "shell", Platform::current())
}

/// The navigation rule of an island of `kind`: only its own origin.
fn allow_for(kind: &str) -> fn(&str) -> bool {
    if kind == "shell" {
        allow_shell
    } else {
        allow_chat
    }
}

struct Held {
    web: Web,
    inbox: Reports,
    rect: PhysRect,
    visible: bool,
    /// The web view is still being made: the watchdog's wait is open for it.
    making: bool,
}

struct Inner {
    parent: NonZeroIsize,
    ctl: Arc<Mutex<Controller>>,
    wd: Rc<RefCell<Watchdog>>,
    views: RefCell<HashMap<usize, Held>>,
    /// What the pages said that waits for a frame with room ([`Spread`]).
    mail: RefCell<Spread<(usize, Incoming)>>,
    /// The UI thread's CPU clock, set once (`None`: Windows did not say; no call is then set
    /// down to the machine).
    cpu: Option<crate::cpu::ThreadClock>,
    errors: RefCell<Vec<String>>,
}

pub struct Hosts {
    inner: Rc<Inner>,
}

impl Inner {
    /// Once per frame of the window: the creations that ended, then what the pages said.
    fn each_frame(&self) {
        let now = Instant::now();
        let mut ended = Vec::new();
        for (id, held) in self.views.borrow_mut().iter_mut() {
            if held.making
                && let Some(result) = held.web.made()
            {
                held.making = false;
                ended.push((*id, result));
            }
        }
        for (id, result) in ended {
            self.wd.borrow_mut().end_wait(now);
            if let Err(e) = result {
                self.errors
                    .borrow_mut()
                    .push(format!("WebView2 island {id} could not be created: {e}"));
            }
        }
        let mail: Vec<(usize, Incoming)> = self
            .views
            .borrow()
            .iter()
            .flat_map(|(id, held)| held.inbox.take().into_iter().map(move |one| (*id, one)))
            .collect();
        let mut waiting = self.mail.borrow_mut();
        waiting.push(mail);
        // As the scheduler does with the manager's commands: what does not fit in this frame's
        // budget waits for the next one, in the order it came.
        crate::mail::frame(&mut waiting, |(id, one)| {
            match one {
                Incoming::Message { at, from, raw } => {
                    // Not held across the work, as for every host call.
                    let cpu_from = self.cpu.and_then(|c| c.now());
                    self.wd.borrow_mut().begin("ipc", Instant::now());
                    let actions = self.ctl.lock().unwrap().on_message(id, &from, &raw, at);
                    if let Some(held) = self.views.borrow().get(&id) {
                        apply(&held.web, actions);
                    }
                    let end = Instant::now();
                    let cpu = cpu_from
                        .zip(self.cpu.and_then(|c| c.now()))
                        .map(|(from, to)| to.saturating_sub(from));
                    let long = self.wd.borrow_mut().end_cpu(end, cpu);
                    if let Some(long) = long.filter(|l| l.machine) {
                        crate::app::emit("machine_call", json!(long));
                    }
                }
                Incoming::NavigationDenied(url) | Incoming::NewWindowDenied(url) => {
                    self.ctl.lock().unwrap().navigation_denied(id, url);
                }
            }
        });
    }

    /// Where each island's element goes in the root view.
    fn elements(&self) -> Vec<(PhysRect, AnyElement)> {
        self.views
            .borrow()
            .values()
            .map(|held| (held.rect, held.web.element()))
            .collect()
    }

    /// Takes island `id` out, ending the watchdog's wait for it if it was still being made.
    fn take(&self, id: usize) -> Option<Held> {
        let held = self.views.borrow_mut().remove(&id);
        if held.as_ref().is_some_and(|h| h.making) {
            self.wd.borrow_mut().end_wait(Instant::now());
        }
        held
    }
}

fn apply(web: &Web, actions: Vec<Action>) {
    for action in actions {
        match action {
            Action::Post(script) => web.post(&script),
            Action::Load(url) => {
                web.load(&url);
            }
        }
    }
}

impl Hosts {
    /// `parent` is the GPUI window's HWND.
    pub fn new(
        parent: NonZeroIsize,
        ctl: Arc<Mutex<Controller>>,
        pages: Arc<Pages>,
        wd: Rc<RefCell<Watchdog>>,
    ) -> Result<Self, String> {
        // One scene per process: the first pages stay.
        let _ = PAGES.set(pages);
        // On the UI thread, which handles the pages' messages.
        let cpu = crate::cpu::ThreadClock::calibrate();
        crate::app::emit("cpu_clock", json!({ "set": cpu.is_some() }));
        Ok(Self {
            inner: Rc::new(Inner {
                parent,
                ctl,
                wd,
                views: RefCell::default(),
                mail: RefCell::default(),
                cpu,
                errors: RefCell::default(),
            }),
        })
    }

    /// What the scene's root view does at every frame: the host's own work, then the
    /// islands' elements with the rectangles they are laid out in.
    pub fn frame_hook(&self) -> Box<dyn Fn() -> Vec<(PhysRect, AnyElement)>> {
        let inner = self.inner.clone();
        Box::new(move || {
            inner.each_frame();
            inner.elements()
        })
    }

    /// Asks for island `id`'s web view and returns: it is made on the island thread.
    pub fn create(&self, id: usize, url: String, rect: PhysRect) {
        let kind = {
            let ctl = self.inner.ctl.lock().unwrap();
            ctl.islands.get(&id).map_or("chat", |i| i.kind.name())
        };
        let inbox = Reports::default();
        let spec = Spec::new(url, serve, allow_for(kind));
        match Web::create(spec, inbox.clone(), self.inner.parent) {
            Ok(web) => {
                // Under the no-freeze fault an island may be created again while its old
                // view is kept: the old one goes.
                drop(self.inner.take(id));
                // Until the web view is made (see the module comment).
                self.inner.wd.borrow_mut().begin_wait(Instant::now());
                self.inner.views.borrow_mut().insert(
                    id,
                    Held {
                        web,
                        inbox,
                        rect,
                        visible: true,
                        making: true,
                    },
                );
            }
            Err(e) => self
                .inner
                .errors
                .borrow_mut()
                .push(format!("WebView2 island {id} could not be created: {e}")),
        }
    }

    /// Creations that failed so far.
    pub fn errors_now(&self) -> Vec<String> {
        self.inner.errors.borrow().clone()
    }

    pub fn set_visible(&self, id: usize, visible: bool) {
        if let Some(held) = self.inner.views.borrow_mut().get_mut(&id) {
            held.web.set_visible(visible);
            held.visible = visible;
        }
    }

    /// WebView2's `MemoryUsageTargetLevel`. True: the island exists and was asked (the level
    /// is set on the island thread).
    pub fn set_memory_low(&self, id: usize, low: bool) -> bool {
        self.inner
            .views
            .borrow()
            .get(&id)
            .is_some_and(|held| held.web.set_memory_low(low))
    }

    pub fn post(&self, id: usize, script: String) {
        if let Some(held) = self.inner.views.borrow().get(&id) {
            held.web.post(&script);
        }
    }

    pub fn destroy(&self, id: usize) {
        drop(self.inner.take(id));
    }

    /// The web views that exist and the visibility this host last set on each.
    pub fn views(&self) -> Result<BTreeMap<usize, bool>, String> {
        Ok(self
            .inner
            .views
            .borrow()
            .iter()
            .map(|(id, held)| (*id, held.visible))
            .collect())
    }

    pub fn close_all(&self) -> bool {
        let ids: Vec<usize> = self.inner.views.borrow().keys().copied().collect();
        for id in ids {
            drop(self.inner.take(id));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An island may go nowhere but its own origin, whichever kind it is. The URLs are
    /// spelled as the engine reports a navigation's target (`origin::url`), which on Windows
    /// is not how the start URL is given to wry (`origin::start_url`).
    #[test]
    fn an_island_of_a_kind_navigates_only_inside_its_own_origin() {
        let chat = origin::url("chat", "/index.html", Platform::current());
        let shell = origin::url("shell", "/index.html", Platform::current());
        assert!(allow_for("chat")(&chat) && !allow_for("chat")(&shell));
        assert!(allow_for("shell")(&shell) && !allow_for("shell")(&chat));
        for kind in ["chat", "shell"] {
            assert!(!allow_for(kind)("https://example.com/"));
        }
    }

    /// Before the scene has loaded its pages nothing is served.
    #[test]
    fn nothing_is_served_before_the_pages_are_there() {
        if PAGES.get().is_none() {
            assert_eq!(serve(&origin::start_url("chat", "/index.html")), None);
        }
        assert_eq!(serve("https://example.com/index.html"), None);
    }
}
