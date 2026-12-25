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
//! # Wall time, CPU time and why a turn was slow
//!
//! A stall is reported in **wall time**, because that is what the user feels. Each span also
//! records the **CPU time** of the UI thread, and where the platform allows it the thread's context
//! switches. When the wall time is over the limit, the stall is classed:
//!
//! - [`Kind::Busy`]: the thread used at least the limit in CPU time (on Windows: within one 15.6 ms
//!   tick of it). It did the work itself.
//! - [`Kind::Blocked`]: it used less CPU than that, and the time it was neither running nor waiting
//!   for a CPU is at least half the limit: it slept or waited on disk, keychain, socket or lock.
//!   This is the B17 violation the rule is about.
//! - [`Kind::Starved`]: anything else over the limit: the scheduler kept a runnable thread off the
//!   CPU (a loaded CI runner). Reported, not a failure on its own.
//!
//! `Busy` and `Blocked` fail a single run ([`Watchdog::assert_no_stalls`]). Which signal each
//! platform has:
//!
//! | platform | CPU time | blocked vs starved |
//! |---|---|---|
//! | Linux | `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` | direct, by time: wall − cpu − run-queue wait from `/proc/thread-self/schedstat`; if the kernel has no schedstat, the eager fallback "a voluntary context switch happened" (`getrusage(RUSAGE_THREAD)`), which flags small waits too |
//! | macOS | `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` | none: a slow turn with little CPU is `Starved` |
//! | Windows | `GetThreadTimes`, in scheduler ticks of 15.6 ms (no cheap precise per-thread clock; `QueryThreadCycleTime` counts cycles, not time), so a turn is `Busy` from CPU ≥ limit − one tick | none: as macOS |
//!
//! Where there is no direct signal (macOS, Windows) a blocking call looks like a starved turn, so
//! one run cannot fail it. The portable rule is [`RepeatGate`]: run the scenario several times; the
//! same turn (label and ordinal) over the limit in **every** repeat fails whatever its class
//! (scheduler noise hits different turns in each run, a blocking call is there every time). The
//! runner that repeats scenarios does not exist yet: `RepeatGate` is the tested building block for
//! it, and nothing calls it yet.
//!
//! # Known limits
//!
//! - A block that happens in only some repeats (a cold disk cache on the first run) passes on
//!   macOS and Windows; it is reported only.
//! - A mixed turn (40 ms of CPU and 30 ms of waiting) is `Blocked` on Linux, where the waiting is
//!   measured, and `Starved` on macOS and Windows.
//! - On Windows a turn with CPU between limit − tick and the limit is classed `Busy` even if part of
//!   its wall time was starvation, and the CPU reading itself can be one tick low.
//! - On a virtual machine the host can steal CPU time that the guest counts as thread CPU time, so
//!   a 2 ms turn can very rarely read as `Busy`, or as `Blocked` (about 1 in 3000 turns on a loaded
//!   Linux VM). A container CPU quota (CFS throttling) does the same: throttled time is neither CPU
//!   time nor run-queue wait, so it counts as waiting (about 4 to 11 `Blocked` in 3000 turns at 4x
//!   load on 2 CPUs). **On a loaded runner one `Blocked` or `Busy` stall is not proof**; the
//!   same turn failing in every repeat of [`RepeatGate`] is. The load test retries up to three
//!   times for this; a real bug fails every attempt.
//! - Reading the thread's clocks costs a few system calls per span: for debug builds only.
//! - Where thread CPU time is missing ([`cpu::thread_cpu_time`] returns `None`) every over-limit
//!   turn is classed `Busy`: the limit is then plain wall time.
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
    /// The UI thread used less CPU than the limit and waited on something (a voluntary context
    /// switch, Linux only): sleep, disk, keychain, socket. Fails a gate.
    Blocked,
    /// The UI thread used less CPU than the limit and did not block, or the platform cannot say
    /// (macOS, Windows). Reported; fails a gate only through [`RepeatGate`].
    Starved,
}

/// One stall: a [`Span`] that ran longer than the limit in wall time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stall {
    /// The label given to [`Watchdog::span`].
    pub label: &'static str,
    /// Which span with this label it was: the n-th since the watchdog was made (0 is the first).
    /// With the label it names the same turn across repeats of a scenario.
    pub ordinal: u64,
    /// Wall time the span ran. While the span is still open this is the time seen so far.
    pub wall: Duration,
    /// CPU time the UI thread used during the span; `None` while open, or where the platform has none.
    pub cpu: Option<Duration>,
    /// Time the thread was neither running nor runnable (wall − cpu − run-queue wait), where
    /// Linux gives the run-queue wait; `None` elsewhere or while open.
    pub waited: Option<Duration>,
    /// `None` until the span ends (a hang that is still going has no class yet).
    pub kind: Option<Kind>,
    /// True once the span has ended and `wall` is its final length.
    pub finished: bool,
}

struct Open {
    id: u64,
    label: &'static str,
    ordinal: u64,
    since: Instant,
    /// Index into `stalls` once the watcher has reported this span.
    reported: Option<usize>,
}

#[derive(Default)]
struct State {
    open: Vec<Open>,
    next_id: u64,
    counts: std::collections::HashMap<&'static str, u64>,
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
        let count = st.counts.entry(label).or_insert(0);
        let ordinal = *count;
        *count += 1;
        st.open.push(Open {
            id,
            label,
            ordinal,
            since: Instant::now(),
            reported: None,
        });
        drop(st);
        // Read the thread's clocks only now: waiting for the lock above is not part of the turn.
        Span {
            shared: Arc::clone(&self.shared),
            id,
            cpu0: cpu::thread_cpu_time(),
            run_delay0: cpu::thread_run_delay(),
            switches0: cpu::thread_switches(),
            _not_send: PhantomData,
        }
    }

    /// Every stall seen so far, oldest first.
    pub fn stalls(&self) -> Vec<Stall> {
        self.shared.lock().stalls.clone()
    }

    /// The stalls that fail a single run: `Busy`, `Blocked`, and hangs that have not ended.
    pub fn failing(&self) -> Vec<Stall> {
        let mut v = self.stalls();
        v.retain(|s| s.kind != Some(Kind::Starved));
        v
    }

    /// The stalls where the thread was kept off the CPU (reported; they fail only through [`RepeatGate`]).
    pub fn starved(&self) -> Vec<Stall> {
        let mut v = self.stalls();
        v.retain(|s| s.kind == Some(Kind::Starved));
        v
    }

    /// Panics, listing the stalls, if any is [`Kind::Busy`], [`Kind::Blocked`] or still open. For
    /// tests that must fail on a UI stall. Starved turns are not a failure here; read them with
    /// [`Watchdog::starved`], and use [`RepeatGate`] where there is no `Blocked` signal.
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
    cpu0: Option<Duration>,
    run_delay0: Option<Duration>,
    switches0: Option<cpu::Switches>,
    _not_send: PhantomData<*const ()>,
}

impl Drop for Span {
    fn drop(&mut self) {
        // Read the clocks first: the lock wait below is not part of the turn.
        let cpu1 = cpu::thread_cpu_time();
        let run_delay1 = cpu::thread_run_delay();
        let switches1 = cpu::thread_switches();
        let now = Instant::now();
        let mut st = self.shared.lock();
        let Some(pos) = st.open.iter().rposition(|o| o.id == self.id) else {
            return;
        };
        let open = st.open.remove(pos);
        let wall = now.duration_since(open.since);
        let cpu = match (self.cpu0, cpu1) {
            (Some(a), Some(b)) => Some(b.saturating_sub(a)),
            _ => None,
        };
        let run_delay = match (self.run_delay0, run_delay1) {
            (Some(a), Some(b)) => Some(b.saturating_sub(a)),
            _ => None,
        };
        let voluntary_rose = match (self.switches0, switches1) {
            (Some(a), Some(b)) => Some(b.voluntary > a.voluntary),
            _ => None,
        };
        let limit = self.shared.limit;
        let m = Measure {
            wall,
            cpu,
            run_delay,
            voluntary_rose,
        };
        let kind = classify(&m, limit, cpu::cpu_resolution());
        let waited = m.waited();
        match open.reported {
            Some(i) => {
                let s = &mut st.stalls[i];
                (s.wall, s.cpu, s.waited, s.kind, s.finished) =
                    (wall, cpu, waited, Some(kind), true);
            }
            None if wall > limit => st.stalls.push(Stall {
                label: open.label,
                ordinal: open.ordinal,
                wall,
                cpu,
                waited,
                kind: Some(kind),
                finished: true,
            }),
            None => {}
        }
    }
}

/// What was measured over one span, for [`classify`].
#[derive(Clone, Copy, Debug)]
pub struct Measure {
    pub wall: Duration,
    /// CPU time of the UI thread; `None` where the platform has none.
    pub cpu: Option<Duration>,
    /// Run-queue wait (Linux schedstat); `None` where unavailable.
    pub run_delay: Option<Duration>,
    /// Whether the thread's voluntary context switch count rose (Linux); the fallback signal when
    /// `run_delay` is missing.
    pub voluntary_rose: Option<bool>,
}

impl Measure {
    /// Wall − CPU − run-queue wait: the time the thread was neither running nor waiting for a CPU.
    pub fn waited(&self) -> Option<Duration> {
        Some(
            self.wall
                .saturating_sub(self.cpu?)
                .saturating_sub(self.run_delay?),
        )
    }
}

/// Classes a span that was over the limit in wall time.
///
/// - `Busy`: CPU time reaches the limit, counting one `resolution` of slack for a coarse CPU clock
///   (Windows ticks of 15.6 ms), or there is no CPU clock at all.
/// - else, with the run-queue wait known: `Blocked` when the time the thread was not runnable is
///   at least half the limit, otherwise `Starved`. (A 2 ms turn that sleeps 50 µs and is then kept
///   off the CPU for 60 ms is `Starved`: the sleep is a small part of the loss.)
/// - else, with only the switch count (Linux without schedstat): `Blocked` if it rose, which is
///   eager, otherwise `Starved`.
/// - else `Starved`: no direct signal (macOS, Windows).
pub fn classify(m: &Measure, limit: Duration, resolution: Duration) -> Kind {
    let Some(cpu) = m.cpu else {
        return Kind::Busy;
    };
    if cpu + resolution >= limit {
        return Kind::Busy;
    }
    match (m.waited(), m.voluntary_rose) {
        (Some(w), _) if w * 2 >= limit => Kind::Blocked,
        (Some(_), _) => Kind::Starved,
        (None, Some(true)) => Kind::Blocked,
        _ => Kind::Starved,
    }
}

/// One turn of a scenario: its label and which span with that label it was (0 is the first).
pub type TurnId = (&'static str, u64);

/// The portable gate: the same scenario run several times (one [`Watchdog`] per run, the same
/// sequence of spans), each run's stalls added with [`RepeatGate::add_run`]. A **turn** (label plus
/// its ordinal, so the 40th `key-down` is a different turn from the 41st) fails when
///
/// - any run classed it `Busy` or `Blocked`, or it never ended (a hang), or
/// - that same turn was over the limit in **every** repeat, whatever its class: a blocking call is
///   there every time, scheduler noise hits different turns in each run.
///
/// A turn over the limit and `Starved` in only some repeats is reported, not failed.
///
/// Limits:
/// - The turns of the repeats must line up (a scenario that is not deterministic in its span order
///   compares the wrong turns).
/// - A block that happens in only some repeats (a cold disk cache on the first run) is reported,
///   not failed.
/// - Noise can still hit the same turn in every repeat. If a fraction `p` of the turns of a run is
///   starved, independently, a scenario of `N` turns false-fails with probability about
///   `N * p^repeats` (1000 turns at 5 % starved: 12 % with 3 repeats, 0.03 % with 5). Measured
///   on a Mac under heavy load, the failing turns were spread over the whole run, not at its start,
///   so this is the arithmetic of the rule and not a warm-up effect; no turns are skipped. Where
///   the machine is loaded, use more repeats, or [`RepeatGate::with_min_wall`]: the every-repeat
///   rule then counts only stalls whose wall time is at least that long, and noise is rarely twice
///   the limit while a blocking call is as long in every repeat.
#[derive(Debug)]
pub struct RepeatGate {
    repeats: usize,
    min_wall: Duration,
    runs: Vec<Vec<Stall>>,
}

/// What [`RepeatGate::verdict`] found, sorted and de-duplicated.
#[derive(Debug, PartialEq, Eq)]
pub struct Verdict {
    pub failing: Vec<TurnId>,
    pub reported: Vec<TurnId>,
}

impl RepeatGate {
    /// A gate for `repeats` runs of one scenario (3 is the plan).
    pub fn new(repeats: usize) -> RepeatGate {
        assert!(repeats >= 1);
        RepeatGate {
            repeats,
            min_wall: Duration::ZERO,
            runs: Vec::new(),
        }
    }

    /// For the every-repeat rule, counts only stalls that lasted at least `min_wall` (for example
    /// `2 * LIMIT`). `Busy`, `Blocked` and hangs fail whatever their length.
    pub fn with_min_wall(mut self, min_wall: Duration) -> RepeatGate {
        self.min_wall = min_wall;
        self
    }

    /// Adds the stalls of one finished run.
    pub fn add_run(&mut self, stalls: Vec<Stall>) {
        self.runs.push(stalls);
    }

    /// The verdict over the runs added so far. The "every repeat" rule applies only once all
    /// `repeats` runs are in; before that only `Busy`, `Blocked` and hangs can fail.
    pub fn verdict(&self) -> Verdict {
        let mut failing = Vec::new();
        let mut reported = Vec::new();
        let turns: std::collections::BTreeSet<TurnId> = self
            .runs
            .iter()
            .flatten()
            .map(|s| (s.label, s.ordinal))
            .collect();
        for turn in turns {
            let is = |s: &&Stall| (s.label, s.ordinal) == turn;
            let hard = self
                .runs
                .iter()
                .flatten()
                .filter(is)
                .any(|s| s.kind != Some(Kind::Starved));
            let every = self.runs.len() >= self.repeats
                && self
                    .runs
                    .iter()
                    .all(|r| r.iter().any(|s| is(&s) && s.wall >= self.min_wall));
            if hard || every {
                failing.push(turn);
            } else {
                reported.push(turn);
            }
        }
        Verdict { failing, reported }
    }

    /// Panics, listing the failing turns, if the verdict has any.
    pub fn assert_passes(&self) {
        let v = self.verdict();
        assert!(v.failing.is_empty(), "UI thread stalled: {v:?}");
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
                    ordinal: o.ordinal,
                    wall,
                    cpu: None,
                    waited: None,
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
                // sleep-ok: the watchdog measures real elapsed time, so time must pass here
                sleep(Duration::from_millis(120)); // no CPU clock: wall time is the limit
            }
        }
        let stalls = dog.stalls();
        assert_eq!(stalls.len(), 1, "{stalls:?}");
        let s = &stalls[0];
        assert_eq!(s.label, "slow-event");
        // Windows charges CPU time in ticks, so the wall time can read a little under the CPU time.
        assert!(s.finished && s.wall > LIMIT, "{s:?}");
        assert_eq!(s.kind, Some(Kind::Busy), "{s:?}");
    }

    const DIRECT: bool = cfg!(target_os = "linux");

    /// One run of a scenario at the real 50 ms limit with `turn` as the planted UI turn, among
    /// ordinary 1 ms turns. Returns that run's stalls.
    fn planted_run(turn: impl Fn()) -> Vec<Stall> {
        let dog = Watchdog::new(LIMIT);
        for _ in 0..5 {
            let _t = dog.span("ordinary");
            // sleep-ok: the watchdog measures real elapsed time, so time must pass here
            sleep(Duration::from_millis(1));
        }
        {
            let _t = dog.span("planted");
            turn();
        }
        dog.stalls()
    }

    fn sleep_120() {
        // sleep-ok: the watchdog measures real elapsed time, so time must pass here
        sleep(Duration::from_millis(120));
    }

    /// A blocking read on the UI thread: a loopback socket whose peer answers after 120 ms stands
    /// in for a slow disk or a keychain call.
    fn blocking_read_120() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let peer = std::thread::spawn(move || {
            let (mut c, _) = listener.accept().unwrap();
            // sleep-ok: the watchdog measures real elapsed time, so time must pass here
            sleep(Duration::from_millis(120));
            c.write_all(b"x").unwrap();
        });
        let mut c = std::net::TcpStream::connect(addr).unwrap();
        let mut b = [0u8; 1];
        c.read_exact(&mut b).unwrap();
        peer.join().unwrap();
    }

    fn three_repeats_fail(turn: fn()) {
        let mut gate = RepeatGate::new(3);
        for _ in 0..3 {
            gate.add_run(planted_run(turn));
        }
        let v = gate.verdict();
        assert_eq!(v.failing, vec![("planted", 0)], "{v:?}");
    }

    #[test]
    fn a_planted_sleep_fails_the_gate() {
        three_repeats_fail(sleep_120);
        if DIRECT {
            // Linux: one run is enough, the voluntary context switch says "blocked".
            let stalls = planted_run(sleep_120);
            assert_eq!(stalls.len(), 1, "{stalls:?}");
            assert_eq!(stalls[0].kind, Some(Kind::Blocked), "{stalls:?}");
        }
    }

    #[test]
    fn a_planted_blocking_read_fails_the_gate() {
        three_repeats_fail(blocking_read_120);
        if DIRECT {
            let stalls = planted_run(blocking_read_120);
            assert_eq!(stalls.len(), 1, "{stalls:?}");
            assert_eq!(stalls[0].kind, Some(Kind::Blocked), "{stalls:?}");
        }
    }

    #[test]
    fn a_blocked_turn_fails_assert_no_stalls_where_the_platform_can_tell() {
        if !DIRECT {
            return;
        }
        let dog = Watchdog::new(LIMIT_T);
        {
            let _turn = dog.span("blocked");
            // sleep-ok: the watchdog measures real elapsed time, so time must pass here
            sleep(Duration::from_millis(150));
        }
        assert_eq!(dog.failing().len(), 1);
        assert!(dog.starved().is_empty());
    }

    fn stall(label: &'static str, ordinal: u64, kind: Option<Kind>) -> Stall {
        Stall {
            label,
            ordinal,
            wall: Duration::from_millis(80),
            cpu: None,
            waited: None,
            kind,
            finished: kind.is_some(),
        }
    }

    fn starved(label: &'static str, ordinal: u64) -> Stall {
        stall(label, ordinal, Some(Kind::Starved))
    }

    #[test]
    fn the_repeat_gate_reports_noise_and_fails_the_same_turn_in_every_repeat() {
        let mut g = RepeatGate::new(3);
        g.add_run(vec![starved("k", 7), starved("k", 40)]);
        g.add_run(vec![starved("k", 40)]);
        g.add_run(vec![starved("k", 40), starved("k", 900)]);
        let v = g.verdict();
        assert_eq!(v.failing, vec![("k", 40)]);
        assert_eq!(v.reported, vec![("k", 7), ("k", 900)]);
    }

    #[test]
    fn the_same_label_on_different_turns_is_not_the_same_turn() {
        // A common label with a starved turn in every run, never the same turn: no failure.
        let mut g = RepeatGate::new(3);
        g.add_run(vec![starved("key-down", 3)]);
        g.add_run(vec![starved("key-down", 4)]);
        g.add_run(vec![starved("key-down", 5)]);
        assert!(g.verdict().failing.is_empty());
    }

    /// Seeded xorshift, for noise that is independent between runs.
    fn rng(seed: u64) -> impl FnMut() -> u64 {
        let mut x = seed;
        move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        }
    }

    /// 3 runs of 1000 turns with the same label; each run has independent random starved turns
    /// (2 % per turn). The chance that some turn is hit in all three is about 1000 * 0.02^3 = 0.8 %,
    /// and this seed has none. (The test can fail only by a rule change or by another seed.)
    #[test]
    fn independent_noise_of_two_percent_does_not_fail_with_this_seed() {
        let mut next = rng(0x2545_f491_4f6c_dd1d);
        let mut g = RepeatGate::new(3);
        for _ in 0..3 {
            let run = (0..1000u64)
                .filter(|_| next() % 100 < 2)
                .map(|t| starved("key-down", t))
                .collect();
            g.add_run(run);
        }
        let v = g.verdict();
        assert!(v.failing.is_empty(), "{v:?}");
        assert!(!v.reported.is_empty());
    }

    /// The arithmetic of the rule, stated as a test: at 5 % noise the gate fails in a good
    /// fraction of scenarios of 1000 turns (expected 12 %), with 5 repeats almost never.
    #[test]
    fn the_false_failure_rate_follows_n_times_p_to_the_repeats() {
        let mut next = rng(0x9e37_79b9_7f4a_7c15);
        let trial = |repeats: usize, next: &mut dyn FnMut() -> u64| {
            let mut g = RepeatGate::new(repeats);
            for _ in 0..repeats {
                let run = (0..1000u64)
                    .filter(|_| next() % 100 < 5)
                    .map(|t| starved("key-down", t))
                    .collect();
                g.add_run(run);
            }
            !g.verdict().failing.is_empty()
        };
        let three = (0..400).filter(|_| trial(3, &mut next)).count();
        let five = (0..400).filter(|_| trial(5, &mut next)).count();
        // 12 % of 400 is about 47; 0.03 % of 400 is about 0.
        assert!((20..=80).contains(&three), "3 repeats: {three} of 400");
        assert!(five <= 2, "5 repeats: {five} of 400");
    }

    /// Noise that does hit the same turn in all three runs fails; that is the rule, stated.
    #[test]
    fn noise_that_hits_the_same_turn_in_every_repeat_fails() {
        let mut g = RepeatGate::new(3);
        for _ in 0..3 {
            g.add_run(vec![starved("key-down", 20)]);
        }
        assert_eq!(g.verdict().failing, vec![("key-down", 20)]);
    }

    #[test]
    fn a_minimum_wall_keeps_short_noise_out_of_the_every_repeat_rule() {
        let long = |label, ordinal, ms| Stall {
            wall: Duration::from_millis(ms),
            ..starved(label, ordinal)
        };
        let mut g = RepeatGate::new(3).with_min_wall(2 * LIMIT);
        // Turn 20: starved 80 ms in every run (noise, under 2 x the limit): not a failure.
        // Turn 500: 130 ms in every run (a block): a failure.
        for _ in 0..3 {
            g.add_run(vec![long("k", 20, 80), long("k", 500, 130)]);
        }
        let v = g.verdict();
        assert_eq!(v.failing, vec![("k", 500)]);
        assert_eq!(v.reported, vec![("k", 20)]);
    }

    #[test]
    fn the_same_planted_turn_slow_in_all_three_repeats_fails() {
        let mut g = RepeatGate::new(3);
        for run in 0..3u64 {
            g.add_run(vec![starved("key-down", 500), starved("key-down", run)]);
        }
        let v = g.verdict();
        assert_eq!(v.failing, vec![("key-down", 500)]);
    }

    #[test]
    fn slow_in_two_of_three_repeats_and_starved_is_only_reported() {
        let mut g = RepeatGate::new(3);
        g.add_run(vec![starved("key-down", 500)]);
        g.add_run(vec![starved("key-down", 500)]);
        g.add_run(vec![]);
        let v = g.verdict();
        assert!(v.failing.is_empty(), "{v:?}");
        assert_eq!(v.reported, vec![("key-down", 500)]);
    }

    #[test]
    fn the_repeat_gate_fails_busy_blocked_and_hung_turns_in_a_single_run() {
        let mut g = RepeatGate::new(3);
        g.add_run(vec![
            stall("cpu", 0, Some(Kind::Busy)),
            stall("wait", 0, Some(Kind::Blocked)),
            stall("hang", 0, None),
        ]);
        g.add_run(vec![]);
        g.add_run(vec![]);
        assert_eq!(
            g.verdict().failing,
            vec![("cpu", 0), ("hang", 0), ("wait", 0)]
        );
    }

    #[test]
    fn the_repeat_gate_needs_all_repeats_before_the_every_run_rule() {
        let mut g = RepeatGate::new(3);
        g.add_run(vec![starved("a", 0)]);
        g.add_run(vec![starved("a", 0)]);
        assert!(g.verdict().failing.is_empty());
        g.add_run(vec![starved("a", 0)]);
        assert_eq!(g.verdict().failing, vec![("a", 0)]);
    }

    #[test]
    #[should_panic(expected = "UI thread stalled")]
    fn assert_passes_panics_on_a_failing_turn() {
        let mut g = RepeatGate::new(1);
        g.add_run(vec![stall("cpu", 0, Some(Kind::Busy))]);
        g.assert_passes();
    }

    #[test]
    fn assert_passes_is_quiet_on_noise() {
        let mut g = RepeatGate::new(3);
        g.add_run(vec![starved("a", 0)]);
        g.assert_passes();
    }

    #[test]
    fn ordinals_count_the_spans_of_each_label() {
        let dog = Watchdog::start(Duration::ZERO, false);
        for _ in 0..3 {
            let _a = dog.span("a");
            // sleep-ok: the watchdog measures real elapsed time, so time must pass here
            sleep(Duration::from_millis(1));
        }
        {
            let _b = dog.span("b");
            // sleep-ok: the watchdog measures real elapsed time, so time must pass here
            sleep(Duration::from_millis(1));
        }
        let ids: Vec<_> = dog.stalls().iter().map(|s| (s.label, s.ordinal)).collect();
        assert_eq!(ids, vec![("a", 0), ("a", 1), ("a", 2), ("b", 0)]);
    }

    #[test]
    fn failing_leaves_out_starved_stalls_and_starved_has_only_them() {
        let dog = Watchdog::start(LIMIT_T, false);
        dog.shared.lock().stalls.extend([
            starved("s", 0),
            stall("b", 0, Some(Kind::Busy)),
            stall("k", 0, Some(Kind::Blocked)),
            stall("h", 0, None),
        ]);
        let f: Vec<_> = dog.failing().iter().map(|s| s.label).collect();
        assert_eq!(f, vec!["b", "k", "h"]);
        let st: Vec<_> = dog.starved().iter().map(|s| s.label).collect();
        assert_eq!(st, vec!["s"]);
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn measure(wall: u64, cpu: Option<u64>, run_delay: Option<u64>, rose: Option<bool>) -> Measure {
        Measure {
            wall: ms(wall),
            cpu: cpu.map(ms),
            run_delay: run_delay.map(ms),
            voluntary_rose: rose,
        }
    }

    #[test]
    fn classify_busy_boundary() {
        let l = LIMIT;
        assert_eq!(
            classify(&measure(60, Some(50), None, None), l, ms(0)),
            Kind::Busy
        );
        assert_eq!(
            classify(&measure(60, Some(49), None, None), l, ms(0)),
            Kind::Starved
        );
        assert_eq!(
            classify(&measure(60, None, None, None), l, ms(0)),
            Kind::Busy
        );
    }

    #[test]
    fn classify_windows_tick_boundary() {
        let tick = Duration::from_micros(15_625);
        let l = LIMIT;
        // CPU 34.375 ms + one tick = 50 ms: busy. One microsecond less: not.
        let at = |cpu_us: u64| Measure {
            wall: ms(80),
            cpu: Some(Duration::from_micros(cpu_us)),
            run_delay: None,
            voluntary_rose: None,
        };
        assert_eq!(classify(&at(34_375), l, tick), Kind::Busy);
        assert_eq!(classify(&at(34_374), l, tick), Kind::Starved);
        // A 55 ms spin that the tick clock reads as 46.8 ms is still busy.
        assert_eq!(classify(&at(46_800), l, tick), Kind::Busy);
    }

    #[test]
    fn classify_by_time_not_by_count() {
        let l = LIMIT;
        // A 2 ms turn, kept off the CPU for 58 ms of run-queue wait, with one voluntary switch.
        assert_eq!(
            classify(&measure(60, Some(2), Some(57), Some(true)), l, ms(0)),
            Kind::Starved
        );
        // The same wall time spent sleeping: 58 ms not runnable.
        assert_eq!(
            classify(&measure(60, Some(2), Some(0), Some(true)), l, ms(0)),
            Kind::Blocked
        );
        // Mixed: 40 ms of CPU and 30 ms of waiting.
        assert_eq!(
            classify(&measure(70, Some(40), Some(0), None), l, ms(0)),
            Kind::Blocked
        );
        // Half the limit is the boundary.
        assert_eq!(
            classify(&measure(60, Some(35), Some(0), None), l, ms(0)),
            Kind::Blocked
        );
        assert_eq!(
            classify(&measure(58, Some(34), Some(0), None), l, ms(0)),
            Kind::Starved
        );
    }

    #[test]
    fn classify_falls_back_to_the_switch_count_without_schedstat() {
        let l = LIMIT;
        assert_eq!(
            classify(&measure(60, Some(2), None, Some(true)), l, ms(0)),
            Kind::Blocked
        );
        assert_eq!(
            classify(&measure(60, Some(2), None, Some(false)), l, ms(0)),
            Kind::Starved
        );
        assert_eq!(
            classify(&measure(60, Some(2), None, None), l, ms(0)),
            Kind::Starved
        );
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
            // sleep-ok: the watchdog measures real elapsed time, so time must pass here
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
            // sleep-ok: the watchdog measures real elapsed time, so time must pass here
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
            // sleep-ok: the watchdog measures real elapsed time, so time must pass here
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
        // sleep-ok: the watchdog measures real elapsed time, so time must pass here
        sleep(Duration::from_millis(30)); // idle time between turns is not a stall
        assert!(dog.stalls().is_empty());
    }

    /// At the real 50 ms limit, on a machine kept busy by other threads (at most 16, so a small
    /// local machine is not driven into the ground): 2 ms turns that also sleep 50 µs (a small
    /// wait, like a contended lock or a channel wake-up) may be descheduled past 50 ms, but none of
    /// them fails the gate: not `Busy`, and not `Blocked` (the wait is a tiny part of the loss).
    /// A virtual machine can very rarely count stolen time as CPU time (see the crate docs), so the
    /// test tries up to three times; a real bug fails every attempt.
    #[test]
    fn two_ms_turns_with_a_small_wait_under_cpu_load_never_fail_the_gate() {
        if cfg!(target_os = "linux") && cpu::thread_run_delay().is_none() {
            eprintln!(
                "no /proc/thread-self/schedstat: only the eager switch-count rule exists here"
            );
            return;
        }
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        let threads = (cores * 4).min(16);
        let mut last = Vec::new();
        for attempt in 1..=3 {
            let stop = Arc::new(AtomicBool::new(false));
            let load: Vec<_> = (0..threads)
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
                // sleep-ok: the watchdog measures real elapsed time, so time must pass here
                sleep(Duration::from_micros(50));
            }
            stop.store(true, Ordering::Relaxed);
            for h in load {
                h.join().unwrap();
            }
            eprintln!(
                "attempt {attempt}: starved under load: {}",
                dog.starved().len()
            );
            last = dog.failing();
            if !ran || last.is_empty() {
                return;
            }
        }
        panic!("failing stalls under load in 3 attempts: {last:?}");
    }

    #[test]
    #[should_panic(expected = "UI thread stalled")]
    fn assert_no_stalls_fails_a_test_on_busy_work() {
        let dog = Watchdog::new(LIMIT_T);
        {
            let _turn = dog.span("slow");
            if burn_cpu(Duration::from_millis(100)).is_none() {
                // sleep-ok: the watchdog measures real elapsed time, so time must pass here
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
            // sleep-ok: the watchdog measures real elapsed time, so time must pass here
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
        // sleep-ok: the watchdog measures real elapsed time, so time must pass here
        sleep(Duration::from_millis(100));
        let slept = cpu::thread_cpu_time().unwrap() - t0;
        assert!(slept < Duration::from_millis(50), "{slept:?}");
        burn_cpu(Duration::from_millis(40)).unwrap();
        assert!(cpu::thread_cpu_time().unwrap() - t0 >= Duration::from_millis(40));
    }
}
