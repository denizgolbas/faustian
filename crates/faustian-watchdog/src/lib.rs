//! UI-thread watchdog (plan/09 §4, budget B17).
//!
//! Rule: the UI thread never waits on disk, the keychain, the network or a child process. In debug
//! builds this crate checks the rule's symptom: a turn of the UI thread that stays busy for more
//! than [`LIMIT`] (50 ms) is recorded as a [`Stall`], and tests can fail on it with
//! [`Watchdog::assert_no_stalls`].
//!
//! The UI loop wraps every turn (event, timer, task) in a [`Span`]:
//!
//! ```
//! let dog = faustian_watchdog::Watchdog::for_build(); // Some(..) in debug builds, None in release
//! let _turn = dog.as_ref().map(|d| d.span("key-down"));
//! // ... handle the event ...
//! ```
//!
//! Two paths record a stall: the watcher thread notices a span that is still open after the limit
//! (so a UI thread that hangs for good is reported while it hangs), and a span's end checks its own
//! length (so a stall is never missed because the watcher thread was late).
//!
//! Not done here: a stack of the stalled thread. There is no portable, safe way to capture another
//! thread's stack; a stall carries the span's label instead. Not yet wired into an app: there is no
//! product UI crate yet.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// B17: the longest the UI thread may stay busy (plan/09 §3).
pub const LIMIT: Duration = Duration::from_millis(50);

/// One stall: a [`Span`] that ran longer than the limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stall {
    /// The label given to [`Watchdog::span`].
    pub label: &'static str,
    /// How long the span ran. While the span is still open this is the time seen so far.
    pub busy: Duration,
    /// True once the span has ended and `busy` is its final length.
    pub finished: bool,
}

struct Open {
    label: &'static str,
    since: Instant,
    /// Index into `stalls` once the watcher has reported this span.
    reported: Option<usize>,
}

#[derive(Default)]
struct State {
    open: Option<Open>,
    stalls: Vec<Stall>,
    stop: bool,
}

struct Shared {
    limit: Duration,
    state: Mutex<State>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic while holding the lock must not hide later stalls.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Watches the UI thread. Create it once, next to the UI loop; dropping it stops the watcher.
pub struct Watchdog {
    shared: Arc<Shared>,
    watcher: Option<JoinHandle<()>>,
}

impl Watchdog {
    /// A watchdog with the B17 limit, on in debug builds only (`None` in release builds).
    pub fn for_build() -> Option<Watchdog> {
        cfg!(debug_assertions).then(|| Watchdog::new(LIMIT))
    }

    /// A watchdog with a chosen limit (tests use this).
    pub fn new(limit: Duration) -> Watchdog {
        let shared = Arc::new(Shared {
            limit,
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
        });
        let s = Arc::clone(&shared);
        let watcher = std::thread::Builder::new()
            .name("faustian-watchdog".into())
            .spawn(move || watch(&s))
            .expect("spawn watchdog thread");
        Watchdog {
            shared,
            watcher: Some(watcher),
        }
    }

    /// Marks the start of one UI turn; the turn ends when the returned [`Span`] is dropped.
    /// Call it on the UI thread. Spans do not nest: a new span replaces an open one.
    pub fn span(&self, label: &'static str) -> Span {
        self.shared.lock().open = Some(Open {
            label,
            since: Instant::now(),
            reported: None,
        });
        Span {
            shared: Arc::clone(&self.shared),
        }
    }

    /// Every stall seen so far, oldest first.
    pub fn stalls(&self) -> Vec<Stall> {
        self.shared.lock().stalls.clone()
    }

    /// Panics, listing the stalls, if there are any. For tests that must fail on a UI stall.
    pub fn assert_no_stalls(&self) {
        let stalls = self.stalls();
        assert!(
            stalls.is_empty(),
            "UI thread stalled longer than {:?}: {stalls:?}",
            self.shared.limit
        );
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.shared.lock().stop = true;
        self.shared.wake.notify_all();
        if let Some(h) = self.watcher.take() {
            let _ = h.join();
        }
    }
}

/// One UI turn. Ends when dropped.
pub struct Span {
    shared: Arc<Shared>,
}

impl Drop for Span {
    fn drop(&mut self) {
        let mut st = self.shared.lock();
        let Some(open) = st.open.take() else { return };
        let busy = open.since.elapsed();
        match open.reported {
            Some(i) => {
                st.stalls[i].busy = busy;
                st.stalls[i].finished = true;
            }
            None if busy > self.shared.limit => st.stalls.push(Stall {
                label: open.label,
                busy,
                finished: true,
            }),
            None => {}
        }
    }
}

fn watch(s: &Shared) {
    // Poll often enough to see a stall soon after the limit, rarely enough to cost nothing.
    let tick = (s.limit / 4).clamp(Duration::from_millis(1), Duration::from_millis(10));
    let mut st = s.lock();
    while !st.stop {
        let busy = st
            .open
            .as_ref()
            .filter(|o| o.reported.is_none())
            .map(|o| (o.label, o.since.elapsed()));
        if let Some((label, busy)) = busy.filter(|(_, b)| *b > s.limit) {
            let i = st.stalls.len();
            st.stalls.push(Stall {
                label,
                busy,
                finished: false,
            });
            if let Some(o) = st.open.as_mut() {
                o.reported = Some(i);
            }
            eprintln!(
                "faustian-watchdog: UI thread busy {busy:?} (limit {:?}) in `{label}`",
                s.limit
            );
        }
        st = s
            .wake
            .wait_timeout(st, tick)
            .unwrap_or_else(|e| e.into_inner())
            .0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::sleep;

    const LIMIT_T: Duration = Duration::from_millis(50);

    #[test]
    fn a_long_turn_is_a_stall() {
        let dog = Watchdog::new(LIMIT_T);
        {
            let _turn = dog.span("slow-event");
            sleep(Duration::from_millis(150));
        }
        let stalls = dog.stalls();
        assert_eq!(stalls.len(), 1, "{stalls:?}");
        assert_eq!(stalls[0].label, "slow-event");
        assert!(stalls[0].finished);
        assert!(stalls[0].busy >= Duration::from_millis(150));
    }

    #[test]
    fn a_hang_is_seen_while_it_lasts() {
        let dog = Watchdog::new(LIMIT_T);
        let _turn = dog.span("hung");
        // The span is still open: only the watcher thread can have reported it.
        let deadline = Instant::now() + Duration::from_secs(10);
        while dog.stalls().is_empty() {
            assert!(Instant::now() < deadline, "watcher never fired");
            sleep(Duration::from_millis(5));
        }
        let stalls = dog.stalls();
        assert_eq!(stalls[0].label, "hung");
        assert!(!stalls[0].finished);
        assert!(stalls[0].busy > LIMIT_T);
    }

    #[test]
    fn a_live_report_gets_its_final_length_once_and_only_once() {
        let dog = Watchdog::new(LIMIT_T);
        {
            let _turn = dog.span("slow");
            sleep(Duration::from_millis(300));
        }
        let stalls = dog.stalls();
        assert_eq!(stalls.len(), 1, "{stalls:?}");
        assert!(stalls[0].finished && stalls[0].busy >= Duration::from_millis(300));
    }

    #[test]
    fn short_turns_are_quiet() {
        // A limit far above any scheduling delay on a busy CI runner.
        let dog = Watchdog::new(Duration::from_secs(5));
        for _ in 0..100 {
            let _turn = dog.span("tick");
        }
        sleep(Duration::from_millis(30)); // idle time between turns is not a stall
        dog.assert_no_stalls();
    }

    #[test]
    #[should_panic(expected = "UI thread stalled")]
    fn assert_no_stalls_fails_a_test() {
        let dog = Watchdog::new(LIMIT_T);
        {
            let _turn = dog.span("slow");
            sleep(Duration::from_millis(100));
        }
        dog.assert_no_stalls();
    }

    #[test]
    fn the_build_default_is_on_in_debug_and_off_in_release() {
        let dog = Watchdog::for_build();
        assert_eq!(dog.is_some(), cfg!(debug_assertions));
    }

    #[test]
    fn the_limit_is_b17() {
        assert_eq!(LIMIT, Duration::from_millis(50));
    }
}
