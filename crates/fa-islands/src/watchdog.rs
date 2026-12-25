//! The debug UI-thread watchdog for island work (UI-1.31; plan/03 §2 "It counts native web
//! view calls too"). The host brackets every island call it makes on the UI thread with
//! [`Watchdog::begin`] and [`Watchdog::end`], and marks frames with [`Watchdog::frame_at`] from
//! its frame callback. A frame's island work is the part of those calls that falls between the
//! frame and the one before it.
//!
//! A frame is **over** when it was late (more than 1.5 frame limits after the one before: a
//! missed display refresh) and more than [`FRAME_LIMIT`] of that interval was island work. Both
//! parts matter on Windows: wry pumps the message loop while WebView2 creates a view, so GPUI
//! may keep drawing on time in the middle of a long call; such a frame is not delayed by the
//! call although the call covers its whole interval. Late frames with less island work than
//! the limit are counted too (`frames_late`), as context: something else made them late.
//!
//! Calls may nest (WebView2 calls the IPC handler from inside the creation's message pump);
//! the outer call covers the inner one.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use serde::Serialize;

/// UI-1.31: no frame over 16 ms from island work.
pub const FRAME_LIMIT: Duration = Duration::from_millis(16);

/// How many over-limit frames are kept with their calls.
const KEEP: usize = 20;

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
    pub island_ms: f64,
    pub calls: Vec<(String, f64)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub frames: u64,
    pub limit_ms: f64,
    /// Late frames whose island work was over the limit.
    pub frames_over: u64,
    /// Late frames, whatever made them late.
    pub frames_late: u64,
    pub worst_frame_ms: f64,
    pub worst_call: Option<(String, f64)>,
    pub over: Vec<OverFrame>,
    pub by_call: BTreeMap<String, CallStats>,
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
    /// Calls that ended since the last frame: (name, start, end).
    done: Vec<(&'static str, Instant, Instant)>,
    frames_over: u64,
    frames_late: u64,
    worst: Duration,
    worst_call: Option<(&'static str, Duration)>,
    over: Vec<OverFrame>,
    by_call: BTreeMap<&'static str, CallStats>,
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
            frames_late: 0,
            worst: Duration::ZERO,
            worst_call: None,
            over: Vec::new(),
            by_call: BTreeMap::new(),
        }
    }

    /// Times one island call on the UI thread. Do not use it where the call may let the UI
    /// thread run a frame callback that reaches this watchdog (wry's WebView2 creation): use
    /// [`Self::begin`] and [`Self::end`] around it without holding the watchdog.
    pub fn time<R>(&mut self, call: &'static str, f: impl FnOnce() -> R) -> R {
        self.begin(call, Instant::now());
        let r = f();
        self.end(Instant::now());
        r
    }

    pub fn begin(&mut self, call: &'static str, at: Instant) {
        if self.open.is_some() {
            self.depth += 1;
        } else {
            self.open = Some((call, at));
        }
    }

    pub fn end(&mut self, at: Instant) {
        if self.depth > 0 {
            self.depth -= 1;
            return;
        }
        let Some((call, start)) = self.open.take() else {
            return;
        };
        self.done.push((call, start, at));
        let took = at.saturating_duration_since(start);
        let s = self.by_call.entry(call).or_default();
        s.count += 1;
        s.total_ms += took.as_secs_f64() * 1000.0;
        s.max_ms = s.max_ms.max(took.as_secs_f64() * 1000.0);
        if self.worst_call.is_none_or(|(_, w)| took > w) {
            self.worst_call = Some((call, took));
        }
    }

    /// A frame at `at`: closes the frame interval that just ended.
    pub fn frame_at(&mut self, at: Instant) {
        let from = self.last_frame.replace(at);
        self.frames += 1;
        let late = from.is_some_and(|f| at.saturating_duration_since(f) > self.late);
        self.frames_late += u64::from(late);
        let clip = |s: Instant, e: Instant| -> Duration {
            let s = from.map_or(s, |f| s.max(f));
            let e = e.min(at);
            e.saturating_duration_since(s)
        };
        let mut calls: Vec<(&'static str, Duration)> = self
            .done
            .drain(..)
            .map(|(c, s, e)| (c, clip(s, e)))
            .collect();
        if let Some((c, s)) = self.open {
            calls.push((c, clip(s, at)));
        }
        let work: Duration = calls.iter().map(|(_, d)| *d).sum();
        if work > self.worst {
            self.worst = work;
        }
        if late && work > self.limit {
            self.frames_over += 1;
            if self.over.len() < KEEP {
                self.over.push(OverFrame {
                    frame: self.frames,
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
            frames_late: self.frames_late,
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

    #[test]
    fn time_measures_the_call() {
        let mut w = Watchdog::new(Duration::from_millis(1));
        w.frame_at(Instant::now());
        let v = w.time("sleep", || {
            std::thread::sleep(Duration::from_millis(3));
            7
        });
        w.frame_at(Instant::now());
        assert_eq!(v, 7);
        assert_eq!(w.frames_over(), 1);
    }
}
