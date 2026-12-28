//! Where the OS focus goes, and when, for an island that is a child window of another thread
//! (Windows' web views): the app's handover says who has the keyboard; this says which
//! `Island::focus` / `Island::unfocus` call to make for it. No window calls here, so its rules
//! are tested on every system.
//!
//! Moving the OS focus into a child of a window that is not the active one makes that window
//! the active one: a hidden test window came to the front and went back, its pages blurred
//! (UI-S1.7, round 2). So a move is made only while the window is active; until then it is
//! owed, and made once when the window becomes active. A move back to the window while none
//! of the web views has the OS focus is none, and it clears a move owed to a page.

/// A call to make: the OS focus to an island's web view, or back to the GPUI window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Move {
    /// `Island::focus` on the island the handover names so.
    Island(String),
    /// `Island::unfocus`: the GPUI window takes the keyboard back.
    Window,
}

/// The OS focus as far as the app moved it.
#[derive(Debug, Default)]
pub struct OsFocus {
    /// A web view has the OS focus (moved there, or taken by a click in it).
    in_island: bool,
    /// The keyboard moved while the window was not the active one.
    owed: bool,
}

impl OsFocus {
    /// The keyboard went to `island`'s page (none: to a stop of the window) while the window
    /// is `active` or not: the call to make now, if any.
    pub fn keyboard_to(&mut self, island: Option<&str>, active: bool) -> Option<Move> {
        if !active {
            self.owed = island.is_some() || self.in_island;
            return None;
        }
        self.owed = false;
        match island {
            Some(name) => {
                self.in_island = true;
                Some(Move::Island(name.to_string()))
            }
            None => std::mem::take(&mut self.in_island).then_some(Move::Window),
        }
    }

    /// A click in an island: its web view took the OS focus itself, nothing is owed.
    pub fn clicked_in_island(&mut self) {
        self.in_island = true;
        self.owed = false;
    }

    /// The window became the active one, the keyboard with `owner`'s page (none: a stop of
    /// the window): the call owed meanwhile, once.
    pub fn activated(&mut self, owner: Option<&str>) -> Option<Move> {
        if !std::mem::take(&mut self.owed) {
            return None;
        }
        self.keyboard_to(owner, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In an active window the OS focus follows the keyboard at once: into the page, and back
    /// to the window from it; back to the window when no web view has it is no call.
    #[test]
    fn in_an_active_window_the_os_focus_follows_the_keyboard_at_once() {
        let mut f = OsFocus::default();
        assert_eq!(f.keyboard_to(None, true), None);
        assert_eq!(
            f.keyboard_to(Some("chat"), true),
            Some(Move::Island("chat".into()))
        );
        assert_eq!(
            f.keyboard_to(Some("shell"), true),
            Some(Move::Island("shell".into()))
        );
        assert_eq!(f.keyboard_to(None, true), Some(Move::Window));
        assert_eq!(f.keyboard_to(None, true), None);
        assert_eq!(f.activated(Some("chat")), None, "nothing was owed");
    }

    /// In a window that is not the active one nothing is moved; the move is owed and made
    /// once when it becomes active, to where the keyboard is then.
    #[test]
    fn a_window_that_is_not_active_owes_the_move_and_makes_it_once_when_active() {
        let mut f = OsFocus::default();
        assert_eq!(f.keyboard_to(Some("chat"), false), None);
        assert_eq!(f.keyboard_to(Some("term"), false), None);
        assert_eq!(f.activated(Some("term")), Some(Move::Island("term".into())));
        assert_eq!(f.activated(Some("term")), None, "made once");
        // Back to a stop while not active: owed too, and made on activation.
        assert_eq!(f.keyboard_to(None, false), None);
        assert_eq!(f.activated(None), Some(Move::Window));
        assert_eq!(f.activated(None), None);
    }

    /// A move to a page owed, then the keyboard back on a stop before the window became
    /// active: no web view ever had the OS focus, so nothing is owed any more.
    #[test]
    fn the_keyboard_back_on_a_stop_clears_a_move_owed_to_a_page() {
        let mut f = OsFocus::default();
        assert_eq!(f.keyboard_to(Some("shell"), false), None);
        assert_eq!(f.keyboard_to(None, false), None);
        assert_eq!(f.activated(None), None);
        assert_eq!(f.activated(Some("shell")), None);
    }

    /// A click in a page gave its web view the OS focus: nothing is owed, and a stop then
    /// takes it back.
    #[test]
    fn a_click_in_a_page_needs_no_move_but_a_stop_takes_it_back() {
        let mut f = OsFocus::default();
        assert_eq!(f.keyboard_to(Some("chat"), false), None);
        f.clicked_in_island();
        assert_eq!(f.activated(Some("chat")), None);
        assert_eq!(f.keyboard_to(None, true), Some(Move::Window));
    }
}
