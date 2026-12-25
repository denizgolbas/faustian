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

use gpui::{AnyElement, IntoElement, Styled, WindowId, canvas};

use crate::PhysRect;

/// What the engine's child window is told.
pub(crate) enum Change {
    Bounds(PhysRect),
    Visible(bool),
}

thread_local! {
    /// The live child islands of this process (the UI thread's).
    static SLOTS: RefCell<Vec<Weak<Slot>>> = const { RefCell::new(Vec::new()) };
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
    /// A reconcile of this slot's window is queued.
    queued: Cell<bool>,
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
            queued: Cell::new(false),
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

    /// This draw laid the island out at `rect`. True when a reconcile has to be queued.
    fn laid_out_at(&self, rect: PhysRect, window: WindowId) -> bool {
        self.window.set(Some(window));
        if self.placed.replace(Some(rect)) != Some(rect) {
            (self.apply)(Change::Bounds(rect));
        }
        self.seen.set(true);
        !self.queued.replace(true)
    }

    /// After a draw of the slot's window.
    fn settle(&self) {
        self.queued.set(false);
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
