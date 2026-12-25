//! UI-thread watchdog (plan/09 §4, budget B17).
//!
//! Rule: the UI thread never waits on disk, the keychain, the network or a child process. In debug
//! builds this crate checks the rule's symptom: a turn of the UI thread that stays busy for more
//! than [`LIMIT`] (50 ms) is recorded as a [`Stall`].
//!
//! The UI loop wraps every turn (event, timer, task) in a [`Span`]:
//!
//! ```
//! let dog = faustian_watchdog::Watchdog::for_build(); // Some(..) in debug builds, None in release
//! let _turn = dog.as_ref().map(|d| d.span("key-down"));
//! // ... handle the event ...
//! ```
//!
//! # Wall time and CPU time
//!
//! A stall is reported in **wall time**, because that is what the user feels. Each span also records
//! the **CPU time** of the UI thread. When the wall time is over the limit, the stall is classed:
//!
//! - [`Kind::Busy`]: the thread used at least the limit in CPU time. It did the work itself. This
//!   is the class that fails a gate ([`Watchdog::assert_no_stalls`]).
//! - [`Kind::Starved`]: the thread used less than the limit in CPU time, so most of the wall time it
//!   was not running. On a loaded CI runner this is the scheduler keeping a 2 ms turn off the CPU.
//!   It is reported ([`Watchdog::starved`]) but does not fail the gate.
//!
//! Limits of this split, stated plainly:
//!
//! - A thread **blocked** in a wait (keychain, disk, socket, `sleep`) also uses no CPU, so by CPU
//!   time alone it looks like a starved one. Such a stall is still recorded, with its wall time
//!   and label, but it is classed `Starved`. Code review and the architecture rule cover blocking;
//!   this crate reliably catches work done on the UI thread.
//! - Where thread CPU time is not available ([`cpu::thread_cpu_time`] returns `None`; no supported
//!   platform does today) every over-limit turn is classed `Busy`: the limit is then wall time.
//! - Windows adds CPU time in scheduler ticks of about 15.6 ms, so a turn shorter than a tick
//!   reads as 0 ms of CPU and a busy turn can read up to one tick low.
//!
//! # How a stall is found
//!
//! Two paths record it: the watcher thread notices a span still open after the limit (so a UI
//! thread that hangs for good is reported while it hangs; that report has no class yet, and
//! [`Watchdog::assert_no_stalls`] fails on it), and a span's end checks its own length (so a stall
//! is never missed because the watcher thread was late). Spans may nest; an outer span is judged
//! on its own length, inner time included.
//!
//! Not done here: a stack of the stalled thread. There is no portable, safe way to capture another
//! thread's stack; a stall carries the span's label instead. Not yet wired into an app: there is no
//! product UI crate yet.

pub mod cpu;

use std::marker::PhantomData;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// B17: the longest the UI thread may stay busy (plan/09 §3).
pub const LIMIT: Duration = Duration::from_millis(50);

/// Why a turn took longer than the limit in wall time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The UI thread used at least the limit in CPU time: it worked too long. Fails a gate.
    Busy,
    /// The UI thread used less CPU time than the limit: it was descheduled or blocked.
    /// Reported, does not fail a gate (see the crate docs for what this cannot tell apart).
    Starved,
}

/// One stall: a [`Span`] that ran longer than the limit in wall time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stall {
    /// The label given to [`Watchdog::span`].
    pub label: &'static str,
    /// Wall time the span ran. While the span is still open this is the time seen so far.
    pub wall: Duration,
    /// CPU time the UI thread used during the span; `None` while open, or where the platform has none.
    pub cpu: Option<Duration>,
    /// `None` until the span ends (a hang that is still going has no class yet).
    pub kind: Option<Kind>,
    /// True once the span has ended and `wall` is its final length.
    pub finished: bool,
}

struct Open {
    id: u64,
    label: &'static str,
    since: Instant,
    cpu0: Option<Duration>,
    /// Index into `stalls` once the watcher has reported this span.
    reported: Option<usize>,
}

#[derive(Default)]
struct State {
    open: Vec<Open>,
    next_id: u64,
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

/// How often the watcher looks: often enough to see a stall soon after the limit, rarely enough
/// to cost nothing.
fn tick(limit: Duration) -> Duration {
    (limit / 4).clamp(Duration::from_millis(1), Duration::from_millis(10))
}

impl Watchdog {
    /// A watchdog with the B17 limit, on in debug builds only (`None` in release builds).
    pub fn for_build() -> Option<Watchdog> {
        cfg!(debug_assertions).then(|| Watchdog::new(LIMIT))
    }

    /// A watchdog with a chosen limit (tests use this).
    pub fn new(limit: Duration) -> Watchdog {
        Self::start(limit, true)
    }

    fn start(limit: Duration, with_watcher: bool) -> Watchdog {
        let shared = Arc::new(Shared {
            limit,
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
        });
        let watcher = with_watcher.then(|| {
            let s = Arc::clone(&shared);
            std::thread::Builder::new()
                .name("faustian-watchdog".into())
                .spawn(move || watch(&s))
                .expect("spawn watchdog thread")
        });
        Watchdog { shared, watcher }
    }

    /// Marks the start of one UI turn; the turn ends when the returned [`Span`] is dropped.
    /// Call it on the UI thread, and drop the span there too. Spans may nest.
    pub fn span(&self, label: &'static str) -> Span {
        let mut st = self.shared.lock();
        let id = st.next_id;
        st.next_id += 1;
        st.open.push(Open {
            id,
            label,
            since: Instant::now(),
            cpu0: cpu::thread_cpu_time(),
            reported: None,
        });
        Span {
            shared: Arc::clone(&self.shared),
            id,
            _not_send: PhantomData,
        }
    }

    /// Every stall seen so far, oldest first.
    pub fn stalls(&self) -> Vec<Stall> {
        self.shared.lock().stalls.clone()
    }

    /// The stalls where the UI thread itself worked too long, plus hangs that have not ended.
    /// These are the ones that fail a gate.
    pub fn failing(&self) -> Vec<Stall> {
        let mut v = self.stalls();
        v.retain(|s| s.kind != Some(Kind::Starved));
        v
    }

    /// The stalls where the thread was kept off the CPU (reported, not a failure).
    pub fn starved(&self) -> Vec<Stall> {
        let mut v = self.stalls();
        v.retain(|s| s.kind == Some(Kind::Starved));
        v
    }

    /// Panics, listing the stalls, if any is [`Kind::Busy`] or still open. For tests that must fail
    /// on a UI stall. Starved turns are not a failure here; read them with [`Watchdog::starved`].
    pub fn assert_no_stalls(&self) {
        let failing = self.failing();
        assert!(
            failing.is_empty(),
            "UI thread stalled longer than {:?}: {failing:?}",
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

/// One UI turn. Ends when dropped; stays on the thread that made it.
pub struct Span {
    shared: Arc<Shared>,
    id: u64,
    _not_send: PhantomData<*const ()>,
}

impl Drop for Span {
    fn drop(&mut self) {
        // Read the clocks first: the lock wait below is not part of the turn.
        let cpu1 = cpu::thread_cpu_time();
        let now = Instant::now();
        let mut st = self.shared.lock();
        let Some(pos) = st.open.iter().rposition(|o| o.id == self.id) else {
            return;
        };
        let open = st.open.remove(pos);
        let wall = now.duration_since(open.since);
        let cpu = match (open.cpu0, cpu1) {
            (Some(a), Some(b)) => Some(b.saturating_sub(a)),
            _ => None,
        };
        let limit = self.shared.limit;
        let kind = match cpu {
            Some(c) if c < limit => Kind::Starved,
            _ => Kind::Busy,
        };
        match open.reported {
            Some(i) => {
                let s = &mut st.stalls[i];
                (s.wall, s.cpu, s.kind, s.finished) = (wall, cpu, Some(kind), true);
            }
            None if wall > limit => st.stalls.push(Stall {
                label: open.label,
                wall,
                cpu,
                kind: Some(kind),
                finished: true,
            }),
            None => {}
        }
    }
}

fn watch(s: &Shared) {
    let tick = tick(s.limit);
    let mut st = s.lock();
    while !st.stop {
        // Collect the messages while holding the lock, print them after releasing it: stderr can
        // block (a full pipe), and the UI thread's next `span()` must never wait on that.
        let mut messages = Vec::new();
        let State { open, stalls, .. } = &mut *st;
        for o in open.iter_mut().filter(|o| o.reported.is_none()) {
            let wall = o.since.elapsed();
            if wall > s.limit {
                o.reported = Some(stalls.len());
                stalls.push(Stall {
                    label: o.label,
                    wall,
                    cpu: None,
                    kind: None,
                    finished: false,
                });
                messages.push(format!(
                    "faustian-watchdog: UI thread busy {wall:?} (limit {:?}) in `{}`",
                    s.limit, o.label
                ));
            }
        }
        if !messages.is_empty() {
            drop(st);
            for m in messages {
                eprintln!("{m}");
            }
            st = s.lock();
            if st.stop {
                break;
            }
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
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::sleep;

    const LIMIT_T: Duration = Duration::from_millis(50);

    /// Works on the CPU for `d` of the thread's own CPU time (not wall time), so the turn stays
    /// busy however loaded the machine is. `None` where there is no thread CPU clock.
    fn burn_cpu(d: Duration) -> Option<()> {
        let t0 = cpu::thread_cpu_time()?;
        let mut x = 0u64;
        while cpu::thread_cpu_time()? - t0 < d {
            x = x.wrapping_mul(31).wrapping_add(7);
            std::hint::black_box(x);
        }
        Some(())
    }

    #[test]
    fn a_long_cpu_turn_is_a_busy_stall() {
        let dog = Watchdog::new(LIMIT);
        {
            let _turn = dog.span("slow-event");
            if burn_cpu(Duration::from_millis(120)).is_none() {
                sleep(Duration::from_millis(120)); // no CPU clock: wall time is the limit
            }
        }
        let stalls = dog.stalls();
        assert_eq!(stalls.len(), 1, "{stalls:?}");
        let s = &stalls[0];
        assert_eq!(s.label, "slow-event");
        assert!(s.finished && s.wall >= Duration::from_millis(120));
        assert_eq!(s.kind, Some(Kind::Busy), "{s:?}");
    }

    #[test]
    fn a_blocked_turn_is_a_starved_stall() {
        if cpu::thread_cpu_time().is_none() {
            return;
        }
        let dog = Watchdog::new(LIMIT_T);
        {
            let _turn = dog.span("blocked");
            sleep(Duration::from_millis(150));
        }
        let stalls = dog.stalls();
        assert_eq!(stalls.len(), 1, "{stalls:?}");
        assert_eq!(stalls[0].kind, Some(Kind::Starved));
        assert_eq!(dog.starved().len(), 1);
        dog.assert_no_stalls(); // reported, but not a gate failure
    }

    #[test]
    fn a_hang_is_seen_while_it_lasts_and_fails_the_gate() {
        // A 2 s limit: the watcher must report at about 2 s, not at 2x the limit.
        let limit = Duration::from_secs(2);
        let dog = Watchdog::new(limit);
        let _turn = dog.span("hung");
        let deadline = Instant::now() + Duration::from_secs(30);
        while dog.stalls().is_empty() {
            assert!(Instant::now() < deadline, "watcher never fired");
            sleep(Duration::from_millis(5));
        }
        let stalls = dog.stalls();
        assert_eq!(stalls[0].label, "hung");
        assert!(!stalls[0].finished && stalls[0].kind.is_none());
        assert!(stalls[0].wall > limit, "{stalls:?}");
        assert!(
            stalls[0].wall < limit + Duration::from_secs(1),
            "reported late: {stalls:?}"
        );
        assert_eq!(dog.failing().len(), 1);
    }

    #[test]
    fn the_span_end_finds_a_stall_the_watcher_missed() {
        // No watcher thread at all: only the span's own end can record this.
        let dog = Watchdog::start(LIMIT_T, false);
        {
            let _turn = dog.span("late-watcher");
            sleep(Duration::from_millis(70)); // over 50 ms, under 100 ms
        }
        let stalls = dog.stalls();
        assert_eq!(stalls.len(), 1, "{stalls:?}");
        assert!(stalls[0].finished && stalls[0].wall >= Duration::from_millis(70));
        {
            let _turn = dog.span("short");
        }
        assert_eq!(dog.stalls().len(), 1);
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
        assert!(stalls[0].finished && stalls[0].wall >= Duration::from_millis(300));
        assert!(stalls[0].kind.is_some());
    }

    #[test]
    fn short_turns_are_quiet() {
        let dog = Watchdog::new(Duration::from_secs(5));
        for _ in 0..100 {
            let _turn = dog.span("tick");
        }
        sleep(Duration::from_millis(30)); // idle time between turns is not a stall
        assert!(dog.stalls().is_empty());
    }

    /// At the real 50 ms limit, on a machine kept busy by other threads (4 per core): 2 ms turns
    /// may be descheduled past 50 ms, but none of them is `Busy`, so the gate stays green.
    #[test]
    fn two_ms_turns_under_cpu_load_never_fail_the_gate() {
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        let stop = Arc::new(AtomicBool::new(false));
        let load: Vec<_> = (0..cores * 4)
            .map(|_| {
                let stop = Arc::clone(&stop);
                std::thread::spawn(move || {
                    let mut x = 0u64;
                    while !stop.load(Ordering::Relaxed) {
                        x = x.wrapping_mul(31).wrapping_add(7);
                        std::hint::black_box(x);
                    }
                })
            })
            .collect();
        let dog = Watchdog::new(LIMIT);
        let mut ran = true;
        for _ in 0..100 {
            let _turn = dog.span("short");
            ran &= burn_cpu(Duration::from_millis(2)).is_some();
        }
        stop.store(true, Ordering::Relaxed);
        for h in load {
            h.join().unwrap();
        }
        eprintln!("starved under load: {}", dog.starved().len());
        if ran {
            let busy: Vec<_> = dog.failing();
            assert!(busy.is_empty(), "busy flags under load: {busy:?}");
        }
    }

    #[test]
    #[should_panic(expected = "UI thread stalled")]
    fn assert_no_stalls_fails_a_test_on_busy_work() {
        let dog = Watchdog::new(LIMIT_T);
        {
            let _turn = dog.span("slow");
            if burn_cpu(Duration::from_millis(100)).is_none() {
                sleep(Duration::from_millis(100));
            }
        }
        dog.assert_no_stalls();
    }

    #[test]
    fn an_outer_stall_is_not_hidden_by_an_inner_span() {
        let dog = Watchdog::new(LIMIT_T);
        {
            let _outer = dog.span("outer");
            {
                let _inner = dog.span("inner");
            }
            sleep(Duration::from_millis(150));
        }
        let stalls = dog.stalls();
        assert_eq!(stalls.len(), 1, "{stalls:?}");
        assert_eq!(stalls[0].label, "outer");
    }

    #[test]
    fn the_build_default_is_on_in_debug_and_off_in_release() {
        let dog = Watchdog::for_build();
        assert_eq!(dog.is_some(), cfg!(debug_assertions));
    }

    #[test]
    fn the_limit_is_b17_and_the_watcher_looks_often() {
        assert_eq!(LIMIT, Duration::from_millis(50));
        assert!(tick(LIMIT) <= Duration::from_millis(10));
        assert!(tick(Duration::from_secs(2)) <= Duration::from_millis(10));
    }

    #[test]
    fn thread_cpu_time_advances_with_work_and_not_with_sleep() {
        let Some(t0) = cpu::thread_cpu_time() else {
            return;
        };
        sleep(Duration::from_millis(100));
        let slept = cpu::thread_cpu_time().unwrap() - t0;
        assert!(slept < Duration::from_millis(50), "{slept:?}");
        burn_cpu(Duration::from_millis(40)).unwrap();
        assert!(cpu::thread_cpu_time().unwrap() - t0 >= Duration::from_millis(40));
    }
}
