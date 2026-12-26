//! Leaving while agents work: closing the window (✕, ⌘W, ⌘Q, the menus) or quitting from the
//! Dock with an agent at work asks first, in the window: "N ajan çalışıyor." with "Arka planda
//! bitsin" (the default: the window goes, the hub lets the turns finish and ends by itself),
//! "Durdur ve çık" (the turns stop, the hub ends now) and "Vazgeç". With no agent at work
//! nothing is asked. The system shutting down, restarting or logging out is never held up: it
//! goes as "Arka planda bitsin".
//!
//! What is shared with the macOS terminate hook (`mac::leave`), which runs outside GPUI: may
//! the app quit without asking ([`allow_quit`]), did a quit wait for the question
//! ([`take_quit_asked`]), and how to ask the hub how many agents are at work ([`set_asker`]).

use crate::hub::Asker;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How long a close waits for the hub to say how many agents are at work; no answer in time
/// counts as none (a close is never held up by a hub that does not answer).
pub const ASK_WAIT: Duration = Duration::from_millis(500);

static QUIT_OK: AtomicBool = AtomicBool::new(false);
static QUIT_ASKED: AtomicBool = AtomicBool::new(false);
static ASKER: Mutex<Option<Asker>> = Mutex::new(None);

/// From now on the app quits without asking: the window is closing (the question was answered,
/// or there was nothing to ask), or the quit is not the user's (a test driver, a timer).
pub fn allow_quit() {
    QUIT_OK.store(true, Ordering::SeqCst);
}

/// Whether [`allow_quit`] was called.
pub fn quit_allowed() -> bool {
    QUIT_OK.load(Ordering::SeqCst)
}

/// A quit was held back for the question (macOS: the Dock's "Çık"); the window asks it.
pub fn quit_asked() {
    QUIT_ASKED.store(true, Ordering::SeqCst);
}

/// Whether a quit was held back since the last call.
pub fn take_quit_asked() -> bool {
    QUIT_ASKED.swap(false, Ordering::SeqCst)
}

/// How the terminate hook asks the hub (the window sets it once its hub thread runs).
pub fn set_asker(asker: Asker) {
    *ASKER.lock().unwrap_or_else(|e| e.into_inner()) = Some(asker);
}

/// How many agents are at work, as the hub says within [`ASK_WAIT`]; none without a hub.
pub fn working() -> Option<usize> {
    let asker = ASKER.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    asker.working(ASK_WAIT)
}

/// What a request to quit does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quit {
    /// Quit now.
    Now,
    /// Hold the quit back; the window asks.
    Ask,
}

/// What a request to quit does: the system's (shutting down, restarting, logging out) and an
/// allowed one go now; otherwise the window asks when an agent is at work.
pub fn on_quit(system: bool, allowed: bool, working: Option<usize>) -> Quit {
    if system || allowed {
        return Quit::Now;
    }
    match working {
        Some(n) if n > 0 => Quit::Ask,
        _ => Quit::Now,
    }
}

/// The four-character codes of an Apple event's quit reason (`keyAEQuitReason`) that are the
/// system's: log out (asked or not), restart and shut down (asked or not).
const SYSTEM_REASONS: [&[u8; 4]; 6] = [b"logo", b"rlgo", b"rrst", b"rsdn", b"rest", b"shut"];

/// Whether a quit with this reason (an `OSType`; none for the Dock's or the app's own) is the
/// system's.
pub fn system_reason(reason: Option<u32>) -> bool {
    reason.is_some_and(|r| SYSTEM_REASONS.iter().any(|c| u32::from_be_bytes(**c) == r))
}

/// The question's first line.
pub fn working_line(n: usize, turkish: bool) -> String {
    match (turkish, n) {
        (true, n) => format!("{n} ajan çalışıyor."),
        (false, 1) => "1 agent is working.".to_string(),
        (false, n) => format!("{n} agents are working."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_users_quit_with_an_agent_at_work_is_asked() {
        assert_eq!(on_quit(false, false, Some(1)), Quit::Ask);
        assert_eq!(on_quit(false, false, Some(3)), Quit::Ask);
        // Nothing at work, or no answer from the hub: as before.
        assert_eq!(on_quit(false, false, Some(0)), Quit::Now);
        assert_eq!(on_quit(false, false, None), Quit::Now);
        // The system's quit, and one already allowed, are never held up.
        assert_eq!(on_quit(true, false, Some(2)), Quit::Now);
        assert_eq!(on_quit(false, true, Some(2)), Quit::Now);
    }

    #[test]
    fn a_shutdown_a_restart_and_a_log_out_are_the_systems_quits() {
        let code = |c: &[u8; 4]| Some(u32::from_be_bytes(*c));
        for c in [b"logo", b"rlgo", b"rrst", b"rsdn", b"rest", b"shut"] {
            assert!(system_reason(code(c)), "{}", String::from_utf8_lossy(c));
        }
        // The Dock's "Çık" and the app's own quit carry none.
        assert!(!system_reason(None));
        assert!(!system_reason(code(b"quit")));
    }

    #[test]
    fn the_question_says_how_many_agents_work_in_both_languages() {
        assert_eq!(working_line(1, true), "1 ajan çalışıyor.");
        assert_eq!(working_line(2, true), "2 ajan çalışıyor.");
        assert_eq!(working_line(1, false), "1 agent is working.");
        assert_eq!(working_line(2, false), "2 agents are working.");
    }
}
