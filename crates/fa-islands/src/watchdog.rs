//! The debug UI-thread watchdog for island work (UI-1.31; plan/03 §2 "It counts native web
//! view calls too"). The host brackets every island call it makes on the UI thread with
//! [`Watchdog::begin`] and [`Watchdog::end`], and marks frames with [`Watchdog::frame_at`] from
//! its frame callback. A frame's island work is the part of those calls that falls between the
//! frame and the one before it.
//!
//! A frame is **over** when it was late (more than 1.5 frame limits after the one before: a
//! missed display refresh), more than [`FRAME_LIMIT`] of that interval was island work, and
//! it would not have been late without that work: the interval less the island work is no
//! more than a late frame's. The last part is what "from island work" means. A machine that
//! stalls by itself stretches the wall-clock time of whatever is running: on a Windows
//! runner one frame took 89.9 ms with a 16.6 ms message handler in it (run 51920105899, the
//! only red check of that scene). It was 73 ms late before the handler is counted, so the
//! machine made it late, not the islands. Such frames are counted (`frames_late_anyway`), so
//! that they do not vanish; a 30 ms call in a frame that is otherwise on time is over as
//! before. The first two parts matter on Windows: wry pumps the message loop while WebView2 creates a view, so GPUI
//! may keep drawing on time in the middle of a long call; such a frame is not delayed by the
//! call although the call covers its whole interval. Late frames with less island work than
//! the limit are counted too (`frames_late`), as context: something else made them late.
//!
//! A machine that draws late frames by itself (a shared CI runner does, several a second with
//! no island work at all) also draws some of them while a pumping call is open, and each of
//! those counts as over. So the report says how late frames were in both groups: the frames a
//! call covered for more than the limit (`covered`: the only ones that can be over) and all
//! the others (`rest`). Island work that delays frames shows as `covered` being late more
//! often, or by more, than `rest`; the same share and the same intervals in both is the
//! machine. The verdict (`frames_over`) is not changed by this.
//!
//! A host that makes its web views on a thread of their own (`fa-island-host` on Windows)
//! does no work on the UI thread while one is made: it waits. Such a wait is told apart
//! from a call ([`Watchdog::begin_wait`]): it is not island work, and no frame is over
//! because of it. The frames drawn while a wait lasts are reported as a group of their own
//! (`waited`, beside `otherwise`), so that a creation that held frames after all, as the
//! blocking creation did (one frame of 521 ms on a Windows runner), still shows: in the
//! longest frame of that group.
//!
//! Calls may nest (WebView2 calls the IPC handler from inside the creation's message pump);
//! the outer call covers the inner one.
//!
//! A host that can read its thread's CPU time hands it in with the call's end
//! ([`Watchdog::end_cpu`]). Wall-clock time alone cannot tell a call that worked long from one
//! that the machine stopped: on an x64 Windows runner one `ipc` call took 96.9 ms of a 97.7 ms
//! frame (run 51962445027) where the same call takes about 7 ms. So a call that never waits
//! ([`NEVER_WAIT`]) and was on the CPU for less than half of a wall-clock time over the limit
//! is **set down to the machine**: in its frame only its CPU time counts as island work. A
//! call that may wait (a creation, which waits on the engine) is never set down, since a wait
//! uses no CPU and the CPU time would hide it. Every call longer than the frame budget is
//! reported with both times side by side (`long_calls`), and the calls set down are counted
//! (`machine_calls`): a run with more than [`MACHINE_CALLS_ALLOWED`] of them is red all the
//! same, so that the measure is no quiet way out.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use serde::Serialize;

/// UI-1.31: no frame over 16 ms from island work.
pub const FRAME_LIMIT: Duration = Duration::from_millis(16);

/// How many over-limit frames are kept with their calls.
const KEEP: usize = 20;

/// How many long calls are kept with their times; the calls set down to the machine are all
/// counted ([`Report::machine_calls`]).
const KEEP_LONG: usize = 100;

/// The calls that never wait on anything: all their time is work on the UI thread, so the part
/// of it spent off the CPU is the machine's. `ipc` handles a page's message.
pub const NEVER_WAIT: &[&str] = &["ipc"];

/// The most calls one run may set down to the machine; more makes the run red anyway.
pub const MACHINE_CALLS_ALLOWED: u64 = 3;

/// A call longer than half the limit (the frame budget), with its wall-clock time and, when
/// the host gave it, the CPU time its thread spent in it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LongCall {
    pub call: String,
    pub wall_ms: f64,
    pub cpu_ms: Option<f64>,
    /// Set down to the machine: only `cpu_ms` counted as island work in its frame.
    pub machine: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CallStats {
    pub count: u64,
    pub total_ms: f64,
    pub max_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OverFrame {
    /// Frame number.
    pub frame: u64,
    /// How long after the frame before it this one came.
    pub interval_ms: f64,
    pub island_ms: f64,
    pub calls: Vec<(String, f64)>,
}

/// How late a group of frames was: the time from each frame to the one before it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Intervals {
    pub frames: u64,
    /// Frames that came more than 1.5 frame limits after the one before.
    pub late: u64,
    /// Whole milliseconds (a frame 17.9 ms after the last counts as 17).
    pub p50_ms: u32,
    pub p99_ms: u32,
    pub max_ms: f64,
}

/// Frame intervals counted per whole millisecond, so that a long run keeps no list of frames.
#[derive(Clone)]
struct Histogram {
    /// `by_ms[n]`: frames `n` ms after the one before; the last bucket takes all longer ones.
    by_ms: Vec<u32>,
    frames: u64,
    late: u64,
    max: Duration,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            by_ms: vec![0; 1001],
            frames: 0,
            late: 0,
            max: Duration::ZERO,
        }
    }
}

impl Histogram {
    fn add(&mut self, interval: Duration, late: bool) {
        let ms = (interval.as_millis() as usize).min(self.by_ms.len() - 1);
        self.by_ms[ms] += 1;
        self.frames += 1;
        self.late += u64::from(late);
        self.max = self.max.max(interval);
    }

    /// The smallest interval that at least `percent` of the frames did not exceed.
    fn percentile(&self, percent: u64) -> u32 {
        let need = (self.frames * percent).div_ceil(100).max(1);
        let mut seen = 0;
        for (ms, n) in self.by_ms.iter().enumerate() {
            seen += u64::from(*n);
            if seen >= need {
                return ms as u32;
            }
        }
        0
    }

    fn stats(&self) -> Intervals {
        Intervals {
            frames: self.frames,
            late: self.late,
            p50_ms: self.percentile(50),
            p99_ms: self.percentile(99),
            max_ms: ms(self.max),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub frames: u64,
    pub limit_ms: f64,
    /// Late frames whose island work was over the limit and that would have been on time
    /// without it.
    pub frames_over: u64,
    /// Late frames whose island work was over the limit, but that would have been late
    /// without it too: the machine's own delay, counted and not judged.
    pub frames_late_anyway: u64,
    /// Late frames, whatever made them late.
    pub frames_late: u64,
    /// The frames island calls covered for more than the limit: only these can be over.
    pub covered: Intervals,
    /// Every other frame: how late this machine draws with little or no island work.
    pub rest: Intervals,
    /// The frames drawn while the host waited for something made on another thread
    /// ([`Watchdog::begin_wait`]) for more than the limit of their interval.
    pub waited: Intervals,
    /// Every frame that is not in `waited`.
    pub otherwise: Intervals,
    pub worst_frame_ms: f64,
    pub worst_call: Option<(String, f64)>,
    pub over: Vec<OverFrame>,
    pub by_call: BTreeMap<String, CallStats>,
    /// The calls longer than half the limit, wall-clock and CPU time side by side (the first
    /// [`KEEP_LONG`]).
    pub long_calls: Vec<LongCall>,
    /// The calls set down to the machine ([`Watchdog::end_cpu`]).
    pub machine_calls: u64,
}

pub struct Watchdog {
    limit: Duration,
    /// A frame interval longer than this is a late frame.
    late: Duration,
    frames: u64,
    last_frame: Option<Instant>,
    /// The call running now, if any.
    open: Option<(&'static str, Instant)>,
    /// Calls begun inside the open one.
    depth: u32,
    /// Calls that ended since the last frame: (name, start, end, the most of it that counts
    /// as island work if not all of it).
    done: Vec<(&'static str, Instant, Instant, Option<Duration>)>,
    frames_over: u64,
    frames_late_anyway: u64,
    frames_late: u64,
    worst: Duration,
    worst_call: Option<(&'static str, Duration)>,
    over: Vec<OverFrame>,
    by_call: BTreeMap<&'static str, CallStats>,
    covered: Histogram,
    rest: Histogram,
    /// The wait that is open, if any: since when, and how many waits it is.
    wait: Option<(Instant, u32)>,
    /// Waits that ended since the last frame: (start, end).
    waits_done: Vec<(Instant, Instant)>,
    waited: Histogram,
    otherwise: Histogram,
    long_calls: Vec<LongCall>,
    machine_calls: u64,
}

impl Default for Watchdog {
    fn default() -> Self {
        Self::new(FRAME_LIMIT)
    }
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 10_000.0).round() / 10.0
}

impl Watchdog {
    pub fn new(limit: Duration) -> Self {
        Self {
            limit,
            late: limit * 3 / 2,
            frames: 0,
            last_frame: None,
            open: None,
            depth: 0,
            done: Vec::new(),
            frames_over: 0,
            frames_late_anyway: 0,
            frames_late: 0,
            worst: Duration::ZERO,
            worst_call: None,
            over: Vec::new(),
            by_call: BTreeMap::new(),
            covered: Histogram::default(),
            rest: Histogram::default(),
            wait: None,
            waits_done: Vec::new(),
            waited: Histogram::default(),
            otherwise: Histogram::default(),
            long_calls: Vec::new(),
            machine_calls: 0,
        }
    }

    /// From `at` on the host waits for something that is made for an island on another
    /// thread (a web view). The UI thread is not in it: this is not island work. Waits may
    /// overlap; together they are one, from the first to begin to the last to end.
    pub fn begin_wait(&mut self, at: Instant) {
        self.wait = Some(match self.wait {
            Some((since, n)) => (since, n + 1),
            None => (at, 1),
        });
    }

    /// One wait is over.
    pub fn end_wait(&mut self, at: Instant) {
        match self.wait {
            Some((since, 1)) => {
                self.wait = None;
                self.waits_done.push((since, at));
            }
            Some((since, n)) => self.wait = Some((since, n - 1)),
            None => {}
        }
    }

    /// An island call begins on the UI thread. Do not hold the watchdog across the call: it may
    /// let the UI thread draw a frame (wry's WebView2 creation pumps messages).
    pub fn begin(&mut self, call: &'static str, at: Instant) {
        if self.open.is_some() {
            self.depth += 1;
        } else {
            self.open = Some((call, at));
        }
    }

    pub fn end(&mut self, at: Instant) {
        self.end_cpu(at, None);
    }

    /// The call ends at `at`, its thread having been on the CPU for `cpu` of it (`None`: not
    /// known). Returns the call if it was long (more than half the limit), with both times and
    /// whether it was set down to the machine (see the module's notes), for the host's log.
    pub fn end_cpu(&mut self, at: Instant, cpu: Option<Duration>) -> Option<LongCall> {
        if self.depth > 0 {
            self.depth -= 1;
            return None;
        }
        let (call, start) = self.open.take()?;
        let took = at.saturating_duration_since(start);
        let machine = NEVER_WAIT.contains(&call)
            && took > self.limit
            && cpu.is_some_and(|cpu| cpu * 2 < took);
        self.done
            .push((call, start, at, if machine { cpu } else { None }));
        self.machine_calls += u64::from(machine);
        let long = (took > self.limit / 2).then(|| LongCall {
            call: call.to_string(),
            wall_ms: ms(took),
            cpu_ms: cpu.map(ms),
            machine,
        });
        if let Some(long) = &long
            && self.long_calls.len() < KEEP_LONG
        {
            self.long_calls.push(long.clone());
        }
        let s = self.by_call.entry(call).or_default();
        s.count += 1;
        s.total_ms += took.as_secs_f64() * 1000.0;
        s.max_ms = s.max_ms.max(took.as_secs_f64() * 1000.0);
        if self.worst_call.is_none_or(|(_, w)| took > w) {
            self.worst_call = Some((call, took));
        }
        long
    }

    /// The calls set down to the machine so far.
    pub fn machine_calls(&self) -> u64 {
        self.machine_calls
    }

    /// A frame at `at`: closes the frame interval that just ended.
    pub fn frame_at(&mut self, at: Instant) {
        let from = self.last_frame.replace(at);
        self.frames += 1;
        let interval = from.map(|f| at.saturating_duration_since(f));
        let late = interval.is_some_and(|i| i > self.late);
        self.frames_late += u64::from(late);
        let clip = |s: Instant, e: Instant| -> Duration {
            let s = from.map_or(s, |f| s.max(f));
            let e = e.min(at);
            e.saturating_duration_since(s)
        };
        let mut calls: Vec<(&'static str, Duration)> = self
            .done
            .drain(..)
            .map(|(c, s, e, most)| (c, most.map_or(clip(s, e), |m| clip(s, e).min(m))))
            .collect();
        if let Some((c, s)) = self.open {
            calls.push((c, clip(s, at)));
        }
        let work: Duration = calls.iter().map(|(_, d)| *d).sum();
        if work > self.worst {
            self.worst = work;
        }
        let waiting: Duration = self
            .waits_done
            .drain(..)
            .map(|(s, e)| clip(s, e))
            .chain(self.wait.map(|(since, _)| clip(since, at)))
            .sum();
        // The first frame has no frame before it: it is in no group.
        if let Some(interval) = interval {
            if work > self.limit {
                self.covered.add(interval, late);
            } else {
                self.rest.add(interval, late);
            }
            if waiting > self.limit {
                self.waited.add(interval, late);
            } else {
                self.otherwise.add(interval, late);
            }
        }
        // Late without the island work too: the machine's delay, not the islands'.
        let anyway = interval.is_some_and(|i| i.saturating_sub(work) > self.late);
        if late && work > self.limit && anyway {
            self.frames_late_anyway += 1;
        } else if late && work > self.limit {
            self.frames_over += 1;
            if self.over.len() < KEEP {
                self.over.push(OverFrame {
                    frame: self.frames,
                    interval_ms: interval.map_or(0.0, ms),
                    island_ms: ms(work),
                    calls: calls.iter().map(|(c, d)| (c.to_string(), ms(*d))).collect(),
                });
            }
        }
    }

    pub fn frames_over(&self) -> u64 {
        self.frames_over
    }

    pub fn report(&self) -> Report {
        Report {
            frames: self.frames,
            limit_ms: ms(self.limit),
            frames_over: self.frames_over,
            frames_late_anyway: self.frames_late_anyway,
            frames_late: self.frames_late,
            covered: self.covered.stats(),
            rest: self.rest.stats(),
            waited: self.waited.stats(),
            otherwise: self.otherwise.stats(),
            worst_frame_ms: ms(self.worst),
            worst_call: self.worst_call.map(|(c, d)| (c.to_string(), ms(d))),
            over: self.over.clone(),
            by_call: self
                .by_call
                .iter()
                .map(|(k, v)| {
                    (
                        k.to_string(),
                        CallStats {
                            count: v.count,
                            total_ms: (v.total_ms * 10.0).round() / 10.0,
                            max_ms: (v.max_ms * 10.0).round() / 10.0,
                        },
                    )
                })
                .collect(),
            long_calls: self.long_calls.clone(),
            machine_calls: self.machine_calls,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    fn call(w: &mut Watchdog, name: &'static str, t0: Instant, from: u64, to: u64) {
        w.begin(name, at(t0, from));
        w.end(at(t0, to));
    }

    #[test]
    fn a_frame_over_the_limit_is_recorded_with_its_calls() {
        let t0 = Instant::now();
        let mut w = Watchdog::default();
        w.frame_at(t0);
        call(&mut w, "post", t0, 1, 3);
        w.frame_at(at(t0, 16));
        call(&mut w, "create", t0, 17, 32);
        call(&mut w, "post", t0, 32, 34);
        w.frame_at(at(t0, 41));
        let r = w.report();
        assert_eq!((r.frames, r.frames_over), (3, 1));
        assert_eq!(r.over[0].frame, 3);
        assert_eq!(r.over[0].island_ms, 17.0);
        assert_eq!(r.worst_call, Some(("create".into(), 15.0)));
        assert_eq!(r.by_call["post"].count, 2);
        assert_eq!(r.frames_late, 1);
    }

    #[test]
    fn on_time_frames_during_a_pumped_call_are_not_over() {
        // Frames every 17 ms while a 100 ms creation pumps messages: on time, not delayed.
        let t0 = Instant::now();
        let mut w = Watchdog::default();
        w.frame_at(t0);
        w.begin("create", at(t0, 1));
        for f in 1..=5 {
            w.frame_at(at(t0, 17 * f));
        }
        // Then it blocks without pumping: the next frame comes 40 ms later.
        w.frame_at(at(t0, 125));
        w.end(at(t0, 126));
        w.frame_at(at(t0, 142));
        let r = w.report();
        assert_eq!((r.frames_over, r.frames_late), (1, 1), "{r:?}");
        assert_eq!(r.over[0].island_ms, 40.0);
    }

    /// A machine that draws a late frame now and then by itself: the frames a pumping call
    /// covers and the others are reported apart, each with how late it was, so the two can
    /// be compared. Here the call's frames are late by more than the machine's own.
    #[test]
    fn covered_frames_and_the_rest_are_reported_apart() {
        let t0 = Instant::now();
        let mut w = Watchdog::default();
        w.frame_at(t0);
        // Ten frames with no island work: nine on time, one a refresh late by itself.
        let mut t = 0;
        for f in 0..10 {
            t += if f == 4 { 33 } else { 17 };
            w.frame_at(at(t0, t));
        }
        // A pumped creation over four frames: two on time, then 33 ms and 60 ms.
        w.begin("create", at(t0, t));
        for step in [17, 17, 33, 60] {
            t += step;
            w.frame_at(at(t0, t));
        }
        w.end(at(t0, t));
        let r = w.report();
        assert_eq!(
            r.rest,
            Intervals {
                frames: 10,
                late: 1,
                p50_ms: 17,
                p99_ms: 33,
                max_ms: 33.0
            }
        );
        assert_eq!(
            r.covered,
            Intervals {
                frames: 4,
                late: 2,
                p50_ms: 17,
                p99_ms: 60,
                max_ms: 60.0
            }
        );
        // The verdict is as before: the two late frames of the call are over.
        assert_eq!((r.frames_over, r.frames_late), (2, 3));
        assert_eq!(
            r.over.iter().map(|o| o.interval_ms).collect::<Vec<_>>(),
            [33.0, 60.0]
        );
    }

    /// A frame the machine made late is not over because island work happened to run in it:
    /// 89.9 ms with a 16.6 ms handler (a Windows runner, run 51920105899) was 73 ms late
    /// before the handler is counted. It is counted apart. A 30 ms call in a frame that is
    /// otherwise on time is over as ever, and so is a call that fills a long frame.
    #[test]
    fn a_frame_late_without_its_island_work_is_the_machines_not_the_islands() {
        let t0 = Instant::now();
        let us = |micros: u64| t0 + Duration::from_micros(micros);
        let mut w = Watchdog::default();
        w.frame_at(t0);
        // The runner's stall: 89.9 ms, with a 16.6 ms `ipc` in it.
        w.begin("ipc", us(60_000));
        w.end(us(76_600));
        w.frame_at(us(89_900));
        // A slow post: 30 ms of a 46 ms frame.
        w.begin("post", us(90_000));
        w.end(us(120_000));
        w.frame_at(us(135_900));
        // A creation that holds the thread: 300 ms of a 310 ms frame.
        w.begin("create", us(136_000));
        w.end(us(436_000));
        w.frame_at(us(445_900));
        let r = w.report();
        assert_eq!(r.frames_late, 3);
        assert_eq!(r.frames_late_anyway, 1, "{r:?}");
        assert_eq!(r.frames_over, 2, "{r:?}");
        let over: Vec<(f64, &str)> = r
            .over
            .iter()
            .map(|o| (o.island_ms, o.calls[0].0.as_str()))
            .collect();
        assert_eq!(over, [(30.0, "post"), (300.0, "create")]);
        // The stalled frame is still among the frames a call covered, and late.
        assert_eq!((r.covered.frames, r.covered.late), (3, 3));
    }

    /// A wait is not island work: late frames drawn while a web view is made on another
    /// thread are not over, but they are reported as a group, with the longest of them.
    /// Work done on the UI thread during the wait counts as ever.
    #[test]
    fn frames_drawn_during_a_wait_are_reported_but_are_not_island_work() {
        let t0 = Instant::now();
        let mut w = Watchdog::default();
        w.frame_at(t0);
        w.frame_at(at(t0, 17));
        // Two web views are made, one after the other; the waits overlap.
        w.begin_wait(at(t0, 18));
        w.begin_wait(at(t0, 20));
        w.frame_at(at(t0, 34));
        w.frame_at(at(t0, 80));
        w.end_wait(at(t0, 85));
        // Still waiting for the second: a 30 ms post on the UI thread delays a frame.
        w.frame_at(at(t0, 97));
        call(&mut w, "post", t0, 98, 128);
        w.frame_at(at(t0, 130));
        w.end_wait(at(t0, 131));
        w.frame_at(at(t0, 147));
        w.frame_at(at(t0, 164));
        let r = w.report();
        // The 46 ms frame during the wait is late, and not over; the post's frame is over.
        assert_eq!((r.frames_late, r.frames_over), (2, 1), "{r:?}");
        assert_eq!(r.over[0].calls, vec![("post".to_string(), 30.0)]);
        assert_eq!(
            r.waited,
            Intervals {
                frames: 3,
                late: 2,
                p50_ms: 33,
                p99_ms: 46,
                max_ms: 46.0
            }
        );
        // Before the wait, the frame it began in (16 of its 17 ms) and after it.
        assert_eq!((r.otherwise.frames, r.otherwise.late), (4, 0));
        assert_eq!(r.otherwise.max_ms, 17.0);
    }

    /// Without a wait nothing is in the waited group, and ending one that never began
    /// does nothing.
    #[test]
    fn a_host_that_never_waits_has_no_waited_frames() {
        let t0 = Instant::now();
        let mut w = Watchdog::default();
        w.end_wait(t0);
        w.frame_at(t0);
        call(&mut w, "create", t0, 1, 40);
        w.frame_at(at(t0, 41));
        let r = w.report();
        assert_eq!(r.waited, Intervals::default());
        assert_eq!((r.otherwise.frames, r.frames_over), (1, 1));
    }

    /// Whole milliseconds, the longest ones in one bucket; nothing drawn reports zeros.
    #[test]
    fn intervals_are_counted_per_millisecond() {
        let mut h = Histogram::default();
        assert_eq!(h.stats(), Intervals::default());
        for ms in [16, 17, 17, 18, 5000] {
            h.add(Duration::from_millis(ms), ms > 24);
        }
        let s = h.stats();
        assert_eq!((s.frames, s.late, s.p50_ms, s.p99_ms), (5, 1, 17, 1000));
        assert_eq!(s.max_ms, 5000.0);
    }

    /// A call that never waits and was mostly off the CPU is the machine's: the 96.9 ms `ipc`
    /// of a 97.7 ms frame (run 51962445027) with 7 ms of CPU time leaves its frame not over.
    /// The same call with its CPU time near its wall-clock time is island work as ever, and a
    /// creation is never set down, whatever its CPU time. Every long call is reported with both
    /// times, and the ones set down are counted.
    #[test]
    fn a_call_that_never_waits_and_was_off_the_cpu_is_set_down_to_the_machine() {
        let t0 = Instant::now();
        let us = |micros: u64| t0 + Duration::from_micros(micros);
        let mut w = Watchdog::default();
        w.frame_at(t0);
        w.begin("ipc", us(500));
        let long = w.end_cpu(us(97_400), Some(Duration::from_millis(7)));
        w.frame_at(us(97_700));
        assert_eq!(
            long,
            Some(LongCall {
                call: "ipc".into(),
                wall_ms: 96.9,
                cpu_ms: Some(7.0),
                machine: true
            })
        );
        assert_eq!((w.frames_over(), w.machine_calls()), (0, 1));
        // Worked for 28 of its 30 ms: over.
        w.begin("ipc", us(98_000));
        w.end_cpu(us(128_000), Some(Duration::from_millis(28)));
        w.frame_at(us(130_000));
        assert_eq!((w.frames_over(), w.machine_calls()), (1, 1));
        // A creation off the CPU waits on the engine: over, not the machine's.
        w.begin("create", us(130_100));
        w.end_cpu(us(170_000), Some(Duration::from_millis(1)));
        w.frame_at(us(171_000));
        // Short calls are not listed; a call over the budget but under the limit is, and it is
        // never set down.
        w.begin("ipc", us(171_100));
        w.end_cpu(us(172_000), Some(Duration::ZERO));
        w.begin("ipc", us(172_000));
        w.end_cpu(us(182_000), Some(Duration::ZERO));
        w.frame_at(us(188_000));
        let r = w.report();
        assert_eq!((r.frames_over, r.machine_calls), (2, 1), "{r:?}");
        assert_eq!(r.over[0].calls, vec![("ipc".to_string(), 30.0)]);
        let listed: Vec<(&str, f64, Option<f64>, bool)> = r
            .long_calls
            .iter()
            .map(|l| (l.call.as_str(), l.wall_ms, l.cpu_ms, l.machine))
            .collect();
        assert_eq!(
            listed,
            [
                ("ipc", 96.9, Some(7.0), true),
                ("ipc", 30.0, Some(28.0), false),
                ("create", 39.9, Some(1.0), false),
                ("ipc", 10.0, Some(0.0), false),
            ]
        );
        // Without a CPU time nothing is set down: the stall is over, as before.
        let mut w = Watchdog::default();
        w.frame_at(t0);
        w.begin("ipc", us(500));
        w.end(us(97_400));
        w.frame_at(us(97_700));
        assert_eq!((w.frames_over(), w.machine_calls()), (1, 0));
    }

    #[test]
    fn nested_calls_count_once() {
        let t0 = Instant::now();
        let mut w = Watchdog::default();
        w.frame_at(t0);
        w.begin("create", at(t0, 1));
        call(&mut w, "ipc", t0, 3, 5);
        w.end(at(t0, 30));
        w.frame_at(at(t0, 31));
        let r = w.report();
        assert_eq!(r.over[0].island_ms, 29.0);
        assert_eq!(r.over[0].calls, vec![("create".to_string(), 29.0)]);
        assert!(!r.by_call.contains_key("ipc"));
    }

    #[test]
    fn a_late_frame_without_island_work_is_late_not_over() {
        let t0 = Instant::now();
        let mut w = Watchdog::default();
        w.frame_at(t0);
        call(&mut w, "post", t0, 1, 2);
        w.frame_at(at(t0, 50));
        let r = w.report();
        assert_eq!((r.frames_over, r.frames_late), (0, 1));
    }

    #[test]
    fn frames_drawn_during_a_long_call_split_it() {
        // wry's WebView2 creation pumps messages: GPUI may draw while it runs.
        let t0 = Instant::now();
        let mut w = Watchdog::default();
        w.frame_at(t0);
        w.begin("create", at(t0, 2));
        w.frame_at(at(t0, 16));
        w.frame_at(at(t0, 32));
        w.end(at(t0, 40));
        w.frame_at(at(t0, 48));
        let r = w.report();
        assert_eq!(r.frames_over, 0, "{r:?}");
        assert_eq!(r.worst_frame_ms, 16.0);
        // Without frames in between, the same call delays one frame by 38 ms.
        let mut w = Watchdog::default();
        w.frame_at(t0);
        call(&mut w, "create", t0, 2, 40);
        w.frame_at(at(t0, 41));
        assert_eq!(w.report().over[0].island_ms, 38.0);
    }
}
