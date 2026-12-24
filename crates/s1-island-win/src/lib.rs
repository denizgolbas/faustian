//! S1.3 spike: the parts of the Windows island host that need no window and no WebView2, so
//! they are tested on every OS: arguments, logical → physical geometry, the page's messages
//! and the resize-lag bookkeeping. The host itself is in `host.rs` and `app.rs` (Windows only).

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    path::PathBuf,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

/// The page the island shows. Served from the island's own origin, never from disk.
pub const ISLAND_HTML: &str = include_str!("../assets/island.html");

/// Scheme registered with the engine. wry maps it to `https://island.localhost/` on Windows.
pub const ISLAND_SCHEME: &str = "island";
pub const ISLAND_URL: &str = "island://localhost/index.html";

/// Inline script and style only, nothing from the network. S1.6 (bridge v0) tightens this.
pub const ISLAND_CSP: &str =
    "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'";

/// Height of the native top bar, in logical pixels.
pub const TOP_BAR_HEIGHT: f32 = 40.0;

/// Gate from plan/03 §4.2: the island may be at most this many display frames behind on
/// Windows.
pub const MAX_LAG_FRAMES: f64 = 2.0;

/// Frame period assumed when the display does not report its refresh rate: 60 Hz.
pub const DEFAULT_FRAME: Duration = Duration::from_micros(16_667);

#[derive(Debug, Clone, PartialEq)]
pub struct Args {
    /// How many window sizes the resize driver steps through (one per display frame).
    /// 0 skips it.
    pub resize_steps: u32,
    /// How many host → page → host pings to time.
    pub pings: u32,
    /// Keep the window still for this long before the resize run (for an outside screenshot).
    pub hold: Duration,
    /// Quit after this long whatever happened. Always armed: the run is unattended.
    pub exit_after: Duration,
    /// The display's frame period, when the one Windows reports should not be used.
    pub frame: Option<Duration>,
    /// Exit 1 when the resize lag gate fails. Off by default: on a shared CI machine the
    /// lag is reported, and only a wrong scale or a broken island fails the run.
    pub strict_lag: bool,
    /// Fail unless the window's scale factor is this (1.0, 1.5, 2.0 …).
    pub expect_scale: Option<f32>,
    /// Write the summary JSON here as well as to stdout.
    pub out: Option<PathBuf>,
    /// Give the window keyboard focus when it opens. Off by default so a run never takes
    /// the foreground.
    pub focus: bool,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            resize_steps: 240,
            pings: 20,
            hold: Duration::ZERO,
            exit_after: Duration::from_secs(60),
            frame: None,
            strict_lag: false,
            expect_scale: None,
            out: None,
            focus: false,
        }
    }
}

pub const USAGE: &str = "usage: faustian-island-win [--resize-steps N] [--pings N] [--hold-ms N] \
[--exit-after-ms N] [--frame-ms F] [--strict-lag] [--expect-scale F] [--out summary.json] [--focus]";

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    fn num<T: std::str::FromStr>(flag: &str, value: Option<String>) -> Result<T, String> {
        let value = value.ok_or(format!("{flag} needs a value"))?;
        value.parse().map_err(|_| format!("bad {flag}: {value}"))
    }
    let mut out = Args::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--resize-steps" => out.resize_steps = num(&arg, it.next())?,
            "--pings" => out.pings = num(&arg, it.next())?,
            "--hold-ms" => out.hold = Duration::from_millis(num(&arg, it.next())?),
            "--exit-after-ms" => out.exit_after = Duration::from_millis(num(&arg, it.next())?),
            "--frame-ms" => {
                let ms: f64 = num(&arg, it.next())?;
                if !(ms.is_finite() && ms >= 1.0) {
                    return Err(format!("bad --frame-ms: {ms}"));
                }
                out.frame = Some(Duration::from_secs_f64(ms / 1000.0));
            }
            "--expect-scale" => {
                let scale: f32 = num(&arg, it.next())?;
                if !(scale.is_finite() && scale > 0.0) {
                    return Err(format!("bad --expect-scale: {scale}"));
                }
                out.expect_scale = Some(scale);
            }
            "--out" => out.out = Some(PathBuf::from(it.next().ok_or("--out needs a path")?)),
            "--focus" => out.focus = true,
            "--strict-lag" => out.strict_lag = true,
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(out)
}

/// A rectangle in device pixels, relative to the parent window's client area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct PhysRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Logical (GPUI) rectangle → device pixels. The edges are rounded, not the size, so two
/// rectangles that touch in logical space still touch after rounding at 125% or 150%.
pub fn to_physical(x: f32, y: f32, w: f32, h: f32, scale: f32) -> PhysRect {
    let left = (x * scale).round() as i32;
    let top = (y * scale).round() as i32;
    let right = ((x + w) * scale).round() as i32;
    let bottom = ((y + h) * scale).round() as i32;
    PhysRect {
        x: left,
        y: top,
        w: (right - left).max(0),
        h: (bottom - top).max(0),
    }
}

/// What the page sends to the host. One JSON object per message; the island id is never in
/// it (each island has its own handler).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum PageMessage {
    #[serde(rename_all = "camelCase")]
    Ready {
        ua: String,
        href: String,
        secure: bool,
    },
    /// The viewport's size in device pixels after a layout.
    #[serde(rename_all = "camelCase")]
    Size {
        w: f64,
        h: f64,
        dpr: f64,
        css_w: f64,
        css_h: f64,
        /// True when `w`/`h` come from `devicePixelContentBoxSize` (exact device pixels).
        exact: bool,
    },
    Pong {
        seq: u32,
    },
}

pub fn parse_page_message(raw: &str) -> Result<PageMessage, String> {
    serde_json::from_str(raw).map_err(|e| e.to_string())
}

/// The script the host evaluates to hand the page one message.
pub fn ping_script(seq: u32) -> String {
    format!("window.__island&&window.__island.recv({{\"t\":\"ping\",\"seq\":{seq}}})")
}

/// One island size the host asked for, waiting for the page to say it has laid it out.
#[derive(Debug, Clone, Copy)]
struct Sent {
    w: i32,
    h: i32,
    frame: u64,
    at_us: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LagSample {
    /// GPUI draws between asking for the size and the page's report of it. GPUI may draw
    /// faster than the display refreshes, so this is not a count of display frames.
    pub draws: u64,
    pub micros: u64,
}

/// Matches the sizes the host set against the sizes the page reported.
///
/// The host records every `set_bounds` with the time and the number of the GPUI draw that
/// shows the top bar at that size. The page reports its viewport after each layout. A report matches the
/// newest request of that size; older requests still waiting were skipped by the engine
/// (it coalesced them) and are counted, not timed.
#[derive(Debug, Default)]
pub struct LagTracker {
    pending: VecDeque<Sent>,
    samples: Vec<LagSample>,
    coalesced: u32,
    unmatched: u32,
}

/// The page's fallback size (CSS px × devicePixelRatio) can be a pixel or two off.
const SIZE_TOLERANCE: i32 = 2;

impl LagTracker {
    pub fn sent(&mut self, w: i32, h: i32, frame: u64, at_us: u64) {
        self.pending.push_back(Sent { w, h, frame, at_us });
    }

    pub fn acked(&mut self, w: i32, h: i32, frame: u64, at_us: u64) -> Option<LagSample> {
        let hit = self
            .pending
            .iter()
            .rposition(|s| (s.w - w).abs() <= SIZE_TOLERANCE && (s.h - h).abs() <= SIZE_TOLERANCE);
        let Some(index) = hit else {
            self.unmatched += 1;
            return None;
        };
        let sent = self.pending[index];
        self.coalesced += index as u32;
        self.pending.drain(..=index);
        let sample = LagSample {
            draws: frame.saturating_sub(sent.frame),
            micros: at_us.saturating_sub(sent.at_us),
        };
        self.samples.push(sample);
        Some(sample)
    }

    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// `frame` is the display's frame period; lag in frames is the elapsed time over it.
    pub fn summary(&self, frame: Duration) -> LagSummary {
        let mut draws: Vec<u64> = self.samples.iter().map(|s| s.draws).collect();
        let mut micros: Vec<u64> = self.samples.iter().map(|s| s.micros).collect();
        draws.sort_unstable();
        micros.sort_unstable();
        let frame_us = frame.as_micros().max(1) as f64;
        let frames = |us: Option<u64>| us.map(|us| us as f64 / frame_us);
        LagSummary {
            samples: self.samples.len(),
            coalesced: self.coalesced,
            unmatched: self.unmatched,
            never_acked: self.pending.len(),
            frame_ms: frame_us / 1000.0,
            frames_p50: frames(percentile(&micros, 50)),
            frames_p95: frames(percentile(&micros, 95)),
            frames_max: frames(micros.last().copied()),
            ms_p50: percentile(&micros, 50).map(to_ms),
            ms_p95: percentile(&micros, 95).map(to_ms),
            ms_max: micros.last().copied().map(to_ms),
            draws_p50: percentile(&draws, 50),
            draws_p95: percentile(&draws, 95),
            draws_max: draws.last().copied(),
        }
    }
}

fn to_ms(micros: u64) -> f64 {
    micros as f64 / 1000.0
}

/// Nearest-rank percentile of a sorted slice.
pub fn percentile(sorted: &[u64], p: u32) -> Option<u64> {
    if sorted.is_empty() {
        return None;
    }
    let rank = (sorted.len() * p as usize).div_ceil(100).max(1);
    Some(sorted[rank - 1])
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LagSummary {
    pub samples: usize,
    /// Requests the engine skipped because a newer size arrived first.
    pub coalesced: u32,
    /// Page reports that matched no request.
    pub unmatched: u32,
    /// Requests still unanswered when the run ended.
    pub never_acked: usize,
    /// The display frame period the `frames_*` numbers are measured in.
    pub frame_ms: f64,
    /// Lag in display frames: elapsed time over the frame period.
    pub frames_p50: Option<f64>,
    pub frames_p95: Option<f64>,
    pub frames_max: Option<f64>,
    pub ms_p50: Option<f64>,
    pub ms_p95: Option<f64>,
    pub ms_max: Option<f64>,
    /// GPUI draws in the same interval (informative; GPUI can outrun the display).
    pub draws_p50: Option<u64>,
    pub draws_p95: Option<u64>,
    pub draws_max: Option<u64>,
}

impl LagSummary {
    /// The gate: something was measured, the last size arrived, and 95% of the samples
    /// were at most [`MAX_LAG_FRAMES`] behind (plan/09 states its budgets at p95).
    pub fn passes(&self) -> bool {
        self.samples > 0
            && self.never_acked == 0
            && self.frames_p95.is_some_and(|p95| p95 <= MAX_LAG_FRAMES)
    }

    /// The stricter reading: not one sample over the limit.
    pub fn passes_max(&self) -> bool {
        self.passes() && self.frames_max.is_some_and(|max| max <= MAX_LAG_FRAMES)
    }
}

/// What the scale check compares, all read from the live window.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScaleCheck {
    /// GPUI's scale factor for the window (from the monitor's DPI).
    pub gpui_scale: f32,
    /// The page's `devicePixelRatio`.
    pub page_dpr: f64,
    /// The island rectangle the host asked for, in device pixels.
    pub wanted: PhysRect,
    /// The child window's rectangle as Windows reports it.
    pub actual: PhysRect,
    /// The viewport size the page reported, in device pixels.
    pub page_w: f64,
    pub page_h: f64,
    pub page_exact: bool,
    /// The viewport in CSS pixels, as the page sees it.
    pub page_css_w: f64,
    pub page_css_h: f64,
    pub expect_scale: Option<f32>,
}

impl ScaleCheck {
    /// Every failed comparison as a short sentence; empty means the check passed.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(expect) = self.expect_scale
            && (self.gpui_scale - expect).abs() > 0.01
        {
            out.push(format!(
                "window scale is {} but {expect} was expected",
                self.gpui_scale
            ));
        }
        if (self.page_dpr - f64::from(self.gpui_scale)).abs() > 0.01 {
            out.push(format!(
                "page devicePixelRatio {} differs from the window scale {}",
                self.page_dpr, self.gpui_scale
            ));
        }
        if self.actual != self.wanted {
            out.push(format!(
                "child window is at {:?}, wanted {:?}",
                self.actual, self.wanted
            ));
        }
        let tolerance = if self.page_exact {
            0.5
        } else {
            f64::from(SIZE_TOLERANCE)
        };
        if (self.page_w - f64::from(self.wanted.w)).abs() > tolerance
            || (self.page_h - f64::from(self.wanted.h)).abs() > tolerance
        {
            out.push(format!(
                "page viewport is {}×{} device px, wanted {}×{}",
                self.page_w, self.page_h, self.wanted.w, self.wanted.h
            ));
        }
        out
    }
}

/// The asset behind a path on the island origin: content type and body.
pub fn island_asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    match path {
        "/" | "/index.html" => Some(("text/html; charset=utf-8", ISLAND_HTML.as_bytes())),
        _ => None,
    }
}

/// True for URLs on the island's own origin, in either spelling the engine may report.
pub fn is_island_url(url: &str) -> bool {
    ["island://localhost/", "https://island.localhost/"]
        .iter()
        .any(|origin| url.starts_with(origin))
}

/// The WebView2 runtime's version, from the page's user agent (`… Edg/140.0.3485.54`).
pub fn webview2_version(user_agent: &str) -> Option<&str> {
    let rest = user_agent.split("Edg/").nth(1)?;
    let version = rest.split_whitespace().next()?;
    (!version.is_empty()).then_some(version)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ready {
    pub at: Duration,
    pub ua: String,
    pub href: String,
    pub secure: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SizeReport {
    pub w: f64,
    pub h: f64,
    pub dpr: f64,
    pub css_w: f64,
    pub css_h: f64,
    pub exact: bool,
}

/// State the page's message handler and the GPUI side both touch. Main thread only. No
/// borrow is ever held across a call into the engine.
#[derive(Debug)]
pub struct Shared {
    pub started: Instant,
    /// Number of the GPUI frame being drawn (or last drawn).
    pub frame: Cell<u64>,
    pub ready: RefCell<Option<Ready>>,
    pub last_size: Cell<Option<SizeReport>>,
    /// While true, size reports feed the lag tracker.
    pub tracking: Cell<bool>,
    pub tracker: RefCell<LagTracker>,
    pub pongs: RefCell<Vec<(u32, Instant)>>,
    pub bad_messages: Cell<u32>,
    pub blocked_navigations: Cell<u32>,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            frame: Cell::new(0),
            ready: RefCell::new(None),
            last_size: Cell::new(None),
            tracking: Cell::new(false),
            tracker: RefCell::new(LagTracker::default()),
            pongs: RefCell::new(Vec::new()),
            bad_messages: Cell::new(0),
            blocked_navigations: Cell::new(0),
        }
    }
}

impl Shared {
    pub fn micros(&self) -> u64 {
        self.started.elapsed().as_micros() as u64
    }

    /// The host changed the island to this size in the frame now being drawn.
    pub fn bounds_sent(&self, rect: PhysRect) {
        if self.tracking.get() {
            self.tracker
                .borrow_mut()
                .sent(rect.w, rect.h, self.frame.get(), self.micros());
        }
    }

    /// One message from the page, exactly as it arrived.
    pub fn on_page_message(&self, raw: &str) {
        match parse_page_message(raw) {
            Ok(PageMessage::Ready { ua, href, secure }) => {
                *self.ready.borrow_mut() = Some(Ready {
                    at: self.started.elapsed(),
                    ua,
                    href,
                    secure,
                });
            }
            Ok(PageMessage::Size {
                w,
                h,
                dpr,
                css_w,
                css_h,
                exact,
            }) => {
                self.last_size.set(Some(SizeReport {
                    w,
                    h,
                    dpr,
                    css_w,
                    css_h,
                    exact,
                }));
                if self.tracking.get() {
                    self.tracker.borrow_mut().acked(
                        w.round() as i32,
                        h.round() as i32,
                        self.frame.get(),
                        self.micros(),
                    );
                }
            }
            Ok(PageMessage::Pong { seq }) => self.pongs.borrow_mut().push((seq, Instant::now())),
            Err(_) => self.bad_messages.set(self.bad_messages.get() + 1),
        }
    }

    pub fn pong_at(&self, seq: u32) -> Option<Instant> {
        self.pongs
            .borrow()
            .iter()
            .find_map(|&(s, at)| (s == seq).then_some(at))
    }
}

/// The frame period to measure in: the override, else what the display reports, else 60 Hz.
/// A display that reports nonsense (under 1 ms or over 100 ms) counts as not reporting.
pub fn frame_period(overridden: Option<Duration>, reported: Option<Duration>) -> Duration {
    let sane = |d: &Duration| (1..=100).contains(&d.as_millis());
    overridden
        .or(reported.filter(sane))
        .unwrap_or(DEFAULT_FRAME)
}

/// The window sizes (logical px) the resize driver steps through: a triangle wave, so the
/// window grows and shrinks and every step differs from the one before by `STEP` px.
pub fn resize_plan(steps: u32) -> Vec<(f32, f32)> {
    const BASE: (f32, f32) = (640.0, 400.0);
    // Small enough that the largest window (760×520) fits a 1600×1200 display at 200%;
    // a window Windows has to clamp stops changing size and yields no samples.
    const STEP: (f32, f32) = (4.0, 4.0);
    const HALF_PERIOD: u32 = 30;
    (1..=steps)
        .map(|i| {
            let phase = i % (2 * HALF_PERIOD);
            let k = if phase <= HALF_PERIOD {
                phase
            } else {
                2 * HALF_PERIOD - phase
            } as f32;
            (BASE.0 + STEP.0 * k, BASE.1 + STEP.1 * k)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10 ms per display frame keeps the arithmetic readable.
    const F: Duration = Duration::from_millis(10);

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn parses_flags_and_defaults() {
        assert_eq!(parse_args(Vec::new()).unwrap(), Args::default());
        let a = parse_args(s(&[
            "--resize-steps",
            "60",
            "--pings",
            "5",
            "--hold-ms",
            "1500",
            "--exit-after-ms",
            "9000",
            "--expect-scale",
            "1.5",
            "--out",
            "o.json",
            "--focus",
        ]))
        .unwrap();
        assert_eq!(a.resize_steps, 60);
        assert_eq!(a.pings, 5);
        assert_eq!(a.hold, Duration::from_millis(1500));
        assert_eq!(a.exit_after, Duration::from_millis(9000));
        assert_eq!(a.expect_scale, Some(1.5));
        assert_eq!(a.out, Some(PathBuf::from("o.json")));
        assert!(a.focus);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_args(s(&["--resize-steps"])).is_err());
        assert!(parse_args(s(&["--pings", "many"])).is_err());
        assert!(parse_args(s(&["--expect-scale", "0"])).is_err());
        assert!(parse_args(s(&["--frame-ms", "0"])).is_err());
        assert_eq!(
            parse_args(s(&["--frame-ms", "8.5"])).unwrap().frame,
            Some(Duration::from_micros(8_500))
        );
        assert!(parse_args(s(&["--expect-scale", "NaN"])).is_err());
        assert!(parse_args(s(&["--nope"])).is_err());
    }

    #[test]
    fn a_run_is_never_unattended_without_a_timer_or_in_front() {
        let a = Args::default();
        assert!(a.exit_after > Duration::ZERO);
        assert!(!a.focus);
    }

    #[test]
    fn physical_rect_at_the_three_scales() {
        // The island below a 40 px top bar in a 640×400 window.
        let at = |scale| to_physical(0.0, TOP_BAR_HEIGHT, 640.0, 360.0, scale);
        assert_eq!(
            at(1.0),
            PhysRect {
                x: 0,
                y: 40,
                w: 640,
                h: 360
            }
        );
        assert_eq!(
            at(1.5),
            PhysRect {
                x: 0,
                y: 60,
                w: 960,
                h: 540
            }
        );
        assert_eq!(
            at(2.0),
            PhysRect {
                x: 0,
                y: 80,
                w: 1280,
                h: 720
            }
        );
    }

    #[test]
    fn touching_rects_still_touch_at_fractional_scales() {
        for scale in [1.0_f32, 1.25, 1.5, 1.75, 2.0, 2.25] {
            for split in [33.0_f32, 40.0, 41.0, 100.5, 333.0] {
                let top = to_physical(0.0, 0.0, 641.0, split, scale);
                let below = to_physical(0.0, split, 641.0, 401.0 - split, scale);
                assert_eq!(top.y + top.h, below.y, "gap at {scale} / {split}");
                assert_eq!(
                    below.y + below.h,
                    (401.0 * scale).round() as i32,
                    "bottom edge at {scale} / {split}"
                );
                assert_eq!(top.w, below.w);
            }
        }
    }

    #[test]
    fn negative_size_clamps_to_empty() {
        assert_eq!(to_physical(10.0, 10.0, -5.0, -5.0, 1.5).w, 0);
        assert_eq!(to_physical(10.0, 10.0, -5.0, -5.0, 1.5).h, 0);
    }

    #[test]
    fn page_messages_parse() {
        assert_eq!(
            parse_page_message(
                r#"{"t":"ready","ua":"Edg/140","href":"https://island.localhost/index.html","secure":true}"#
            )
            .unwrap(),
            PageMessage::Ready {
                ua: "Edg/140".into(),
                href: "https://island.localhost/index.html".into(),
                secure: true
            }
        );
        assert_eq!(
            parse_page_message(
                r#"{"t":"size","w":960,"h":540,"dpr":1.5,"cssW":640,"cssH":360,"exact":true}"#
            )
            .unwrap(),
            PageMessage::Size {
                w: 960.0,
                h: 540.0,
                dpr: 1.5,
                css_w: 640.0,
                css_h: 360.0,
                exact: true
            }
        );
        assert_eq!(
            parse_page_message(r#"{"t":"pong","seq":7}"#).unwrap(),
            PageMessage::Pong { seq: 7 }
        );
        assert!(parse_page_message(r#"{"t":"other"}"#).is_err());
        assert!(parse_page_message("not json").is_err());
    }

    #[test]
    fn the_page_speaks_the_messages_the_host_parses() {
        for needle in [
            r#"t: "ready""#,
            r#"t: "size""#,
            r#"t: "pong""#,
            "cssW",
            "cssH",
            "window.__island",
            "window.ipc.postMessage",
        ] {
            assert!(ISLAND_HTML.contains(needle), "island.html lacks {needle}");
        }
        assert!(ping_script(3).contains(r#"{"t":"ping","seq":3}"#));
    }

    #[test]
    fn lag_is_counted_in_frames_and_time() {
        let mut t = LagTracker::default();
        t.sent(700, 500, 10, 1_000);
        assert_eq!(
            t.acked(700, 500, 11, 9_000),
            Some(LagSample {
                draws: 1,
                micros: 8_000
            })
        );
        assert_eq!(t.pending(), 0);
        let sum = t.summary(F);
        assert_eq!((sum.samples, sum.coalesced, sum.unmatched), (1, 0, 0));
        assert_eq!(sum.draws_max, Some(1));
        assert_eq!(sum.ms_max, Some(8.0));
        assert_eq!(sum.frames_max, Some(0.8));
        assert_eq!(sum.frame_ms, 10.0);
        assert!(sum.passes());
    }

    #[test]
    fn a_later_size_supersedes_skipped_ones() {
        let mut t = LagTracker::default();
        t.sent(700, 500, 1, 0);
        t.sent(712, 508, 2, 16_000);
        t.sent(724, 516, 3, 32_000);
        // The engine laid out only the newest size.
        assert_eq!(
            t.acked(724, 516, 4, 50_000),
            Some(LagSample {
                draws: 1,
                micros: 18_000
            })
        );
        let sum = t.summary(F);
        assert_eq!((sum.samples, sum.coalesced, sum.never_acked), (1, 2, 0));
    }

    #[test]
    fn the_same_size_twice_matches_the_newest_request() {
        // The triangle wave visits each size on the way up and on the way down.
        let mut t = LagTracker::default();
        t.sent(700, 500, 1, 0);
        t.sent(712, 508, 2, 0);
        t.sent(700, 500, 3, 0);
        assert_eq!(t.acked(700, 500, 4, 0).unwrap().draws, 1);
        assert_eq!(t.pending(), 0);
    }

    #[test]
    fn off_by_a_pixel_still_matches_but_strangers_do_not() {
        let mut t = LagTracker::default();
        t.sent(963, 541, 5, 0);
        assert!(t.acked(300, 200, 6, 0).is_none());
        assert_eq!(t.acked(962, 542, 6, 0).unwrap().draws, 1);
        assert_eq!(t.summary(F).unmatched, 1);
    }

    #[test]
    fn the_gate_fails_on_slow_missing_or_no_samples() {
        assert!(!LagTracker::default().summary(F).passes());

        // 20.001 ms at 10 ms per frame: just over two frames.
        let mut slow = LagTracker::default();
        slow.sent(700, 500, 1, 0);
        slow.acked(700, 500, 2, 20_001);
        assert!(!slow.summary(F).passes());

        // Exactly two frames passes, however many times GPUI drew meanwhile.
        let mut edge = LagTracker::default();
        edge.sent(700, 500, 1, 0);
        edge.acked(700, 500, 9, 20_000);
        assert!(edge.summary(F).passes());
        assert!(edge.summary(F).passes_max());
        assert_eq!(edge.summary(F).draws_max, Some(8));

        // One slow sample in a hundred: p95 holds, the strict reading does not.
        let mut outlier = LagTracker::default();
        for i in 0..100u64 {
            outlier.sent(700 + 4 * i as i32, 500, i, i * 1_000);
            let lag = if i == 50 { 45_000 } else { 9_000 };
            outlier.acked(700 + 4 * i as i32, 500, i + 1, i * 1_000 + lag);
        }
        assert!(outlier.summary(F).passes());
        assert!(!outlier.summary(F).passes_max());

        let mut missing = LagTracker::default();
        missing.sent(700, 500, 1, 0);
        missing.acked(700, 500, 2, 0);
        missing.sent(712, 508, 3, 0);
        assert!(!missing.summary(F).passes());
    }

    #[test]
    fn frame_period_prefers_override_then_display_then_60hz() {
        let ms = Duration::from_millis;
        assert_eq!(frame_period(Some(ms(8)), Some(ms(16))), ms(8));
        assert_eq!(frame_period(None, Some(ms(7))), ms(7));
        assert_eq!(frame_period(None, None), DEFAULT_FRAME);
        assert_eq!(
            frame_period(None, Some(Duration::from_micros(300))),
            DEFAULT_FRAME
        );
        assert_eq!(frame_period(None, Some(ms(500))), DEFAULT_FRAME);
    }

    #[test]
    fn percentiles_use_nearest_rank() {
        let v: Vec<u64> = (1..=20).collect();
        assert_eq!(percentile(&v, 50), Some(10));
        assert_eq!(percentile(&v, 95), Some(19));
        assert_eq!(percentile(&v, 100), Some(20));
        assert_eq!(percentile(&[7], 95), Some(7));
        assert_eq!(percentile(&[], 50), None);
    }

    fn good_check() -> ScaleCheck {
        let wanted = to_physical(0.0, TOP_BAR_HEIGHT, 640.0, 360.0, 1.5);
        ScaleCheck {
            gpui_scale: 1.5,
            page_dpr: 1.5,
            wanted,
            actual: wanted,
            page_w: 960.0,
            page_h: 540.0,
            page_exact: true,
            page_css_w: 640.0,
            page_css_h: 360.0,
            expect_scale: Some(1.5),
        }
    }

    #[test]
    fn scale_check_passes_when_everything_agrees() {
        assert_eq!(good_check().problems(), Vec::<String>::new());
    }

    #[test]
    fn scale_check_names_each_mismatch() {
        let mut c = good_check();
        c.expect_scale = Some(2.0);
        assert_eq!(c.problems().len(), 1);

        let mut c = good_check();
        c.page_dpr = 1.0;
        assert!(c.problems()[0].contains("devicePixelRatio"));

        let mut c = good_check();
        c.actual.y += 1;
        assert!(c.problems()[0].contains("child window"));

        let mut c = good_check();
        c.page_w = 961.0;
        assert!(c.problems()[0].contains("viewport"));
        c.page_exact = false;
        assert!(c.problems().is_empty());
    }

    #[test]
    fn resize_plan_changes_every_step_and_returns_to_base() {
        let plan = resize_plan(240);
        assert_eq!(plan.len(), 240);
        assert!(plan.windows(2).all(|p| p[0] != p[1]));
        assert_eq!(plan[29], (760.0, 520.0));
        assert!(
            plan.iter()
                .all(|&(w, h)| w * 2.0 <= 1600.0 && h * 2.0 <= 1100.0)
        );
        assert_eq!(plan[59], (640.0, 400.0));
        assert!(plan.iter().all(|&(w, h)| w >= 640.0 && h >= 400.0));
        assert!(resize_plan(0).is_empty());
    }

    #[test]
    fn runtime_version_comes_from_the_user_agent() {
        let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) \
                  Chrome/140.0.0.0 Safari/537.36 Edg/140.0.3485.54";
        assert_eq!(webview2_version(ua), Some("140.0.3485.54"));
        assert_eq!(webview2_version("Mozilla/5.0 Safari/605.1.15"), None);
        assert_eq!(webview2_version("Edg/"), None);
    }

    #[test]
    fn only_the_island_page_is_served_and_allowed() {
        assert!(island_asset("/index.html").is_some());
        assert!(island_asset("/").is_some());
        assert!(island_asset("/../secret").is_none());
        assert!(is_island_url(ISLAND_URL));
        assert!(is_island_url("https://island.localhost/index.html"));
        assert!(!is_island_url("https://island.localhost.example.com/"));
        assert!(!is_island_url("https://example.com/"));
        assert!(!is_island_url("file:///C:/Windows/win.ini"));
    }

    #[test]
    fn shared_state_follows_the_page() {
        let shared = Shared::default();
        shared.on_page_message(r#"{"t":"ready","ua":"u","href":"h","secure":true}"#);
        assert!(shared.ready.borrow().as_ref().is_some_and(|r| r.secure));

        // Not tracking yet: the size is remembered but not timed.
        let size = r#"{"t":"size","w":960,"h":540,"dpr":1.5,"cssW":640,"cssH":360,"exact":true}"#;
        shared.bounds_sent(PhysRect {
            x: 0,
            y: 60,
            w: 960,
            h: 540,
        });
        shared.on_page_message(size);
        assert_eq!(shared.last_size.get().map(|s| s.dpr), Some(1.5));
        assert_eq!(shared.tracker.borrow().summary(F).samples, 0);
        assert_eq!(shared.tracker.borrow().summary(F).unmatched, 0);

        shared.tracking.set(true);
        shared.frame.set(7);
        shared.bounds_sent(PhysRect {
            x: 0,
            y: 60,
            w: 960,
            h: 540,
        });
        shared.frame.set(9);
        shared.on_page_message(size);
        assert_eq!(shared.tracker.borrow().summary(F).draws_max, Some(2));

        shared.on_page_message(r#"{"t":"pong","seq":4}"#);
        assert!(shared.pong_at(4).is_some());
        assert!(shared.pong_at(5).is_none());

        shared.on_page_message("{");
        assert_eq!(shared.bad_messages.get(), 1);
    }
}
