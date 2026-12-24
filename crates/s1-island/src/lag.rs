//! Resize-lag arithmetic for the sweep. Pure, so it is tested without a window.
//!
//! Two lags are measured per GPUI frame `k` that lays the island out at size `S_k`:
//! - **native**: how many frames later the WKWebView's own frame (read back at the start of
//!   each render) equals `S_k`. 0 means GPUI moved the view in the same frame as the scene.
//! - **page**: the time from frame `k` until the page reports `innerWidth × innerHeight == S_k`
//!   (on `resize`, then again from the next `requestAnimationFrame`), measured on the host
//!   clock at message receipt, so it includes the IPC hop. Divided by the frame period it
//!   gives frames.

use serde::Serialize;

pub type Size = (f32, f32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSample {
    /// Host time of the render, ms since start.
    pub at_ms: f64,
    /// Island element size this frame laid out (logical px).
    pub island: Size,
    /// The web view's frame size read at the start of this render (what the previous frame
    /// applied), if the view is attached.
    pub native: Option<Size>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageSample {
    /// Host time the message arrived, ms since start.
    pub at_ms: f64,
    pub size: Size,
    pub kind: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Stats {
    pub n: usize,
    pub p50: f64,
    pub p95: f64,
    pub max: f64,
}

pub fn stats(values: &[f64]) -> Option<Stats> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    let pick = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    Some(Stats {
        n: v.len(),
        p50: pick(0.5),
        p95: pick(0.95),
        max: v[v.len() - 1],
    })
}

fn same(a: Size, b: Size) -> bool {
    (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5
}

/// Median interval between consecutive frames, ms.
pub fn frame_period_ms(frames: &[FrameSample]) -> Option<f64> {
    let gaps: Vec<f64> = frames.windows(2).map(|w| w[1].at_ms - w[0].at_ms).collect();
    stats(&gaps).map(|s| s.p50)
}

/// Native lag in frames for every frame whose size a later frame confirmed. A frame whose
/// size never shows up in the read-backs (superseded before it was applied) is counted in
/// `missed`.
pub fn native_lags(frames: &[FrameSample]) -> (Vec<f64>, usize) {
    let mut lags = Vec::new();
    let mut missed = 0;
    for (k, f) in frames.iter().enumerate() {
        // The last frame has no later read-back yet; skip it rather than count it as missed.
        if k + 1 >= frames.len() {
            break;
        }
        // Only frames that changed the size tell us anything about lag.
        if k > 0 && same(frames[k - 1].island, f.island) {
            continue;
        }
        let found = frames[k + 1..]
            .iter()
            .position(|later| later.native.is_some_and(|n| same(n, f.island)));
        match found {
            Some(j) => lags.push(j as f64),
            None => missed += 1,
        }
    }
    (lags, missed)
}

/// Page lag in ms for every page report of `kind`, against the first frame that laid out
/// that size before the report arrived. Reports of a size no frame produced are skipped.
pub fn page_lags_ms(frames: &[FrameSample], pages: &[PageSample], kind: &str) -> Vec<f64> {
    pages
        .iter()
        .filter(|p| p.kind == kind)
        .filter_map(|p| {
            frames
                .iter()
                .rev()
                .filter(|f| f.at_ms <= p.at_ms)
                // The latest run of frames with this size; its first frame is when it appeared.
                .skip_while(|f| !same(f.island, p.size))
                .take_while(|f| same(f.island, p.size))
                .last()
                .map(|f| p.at_ms - f.at_ms)
        })
        .collect()
}

/// How many of the sweep's distinct sizes the page never reported (coalesced resizes).
pub fn sizes_never_reported(frames: &[FrameSample], pages: &[PageSample]) -> usize {
    let mut distinct: Vec<Size> = Vec::new();
    for f in frames {
        if distinct.last().is_none_or(|&l| !same(l, f.island)) {
            distinct.push(f.island);
        }
    }
    distinct
        .iter()
        .filter(|s| !pages.iter().any(|p| same(p.size, **s)))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(at_ms: f64, w: f32, native: Option<f32>) -> FrameSample {
        FrameSample {
            at_ms,
            island: (w, 100.0),
            native: native.map(|n| (n, 100.0)),
        }
    }

    fn page(at_ms: f64, w: f32, kind: &str) -> PageSample {
        PageSample {
            at_ms,
            size: (w, 100.0),
            kind: kind.into(),
        }
    }

    #[test]
    fn stats_percentiles() {
        let s = stats(&[5.0, 1.0, 3.0, 2.0, 4.0]).unwrap();
        assert_eq!((s.n, s.p50, s.max), (5, 3.0, 5.0));
        assert_eq!(stats(&[]), None);
    }

    #[test]
    fn zero_lag_when_view_follows_in_the_same_frame() {
        // Each render reads back what the previous frame applied.
        let frames = [
            frame(0.0, 10.0, None),
            frame(8.0, 20.0, Some(10.0)),
            frame(16.0, 30.0, Some(20.0)),
            frame(24.0, 30.0, Some(30.0)),
        ];
        let (lags, missed) = native_lags(&frames);
        assert_eq!((lags, missed), (vec![0.0, 0.0, 0.0], 0));
        assert_eq!(frame_period_ms(&frames), Some(8.0));
    }

    #[test]
    fn one_frame_lag_and_missed_sizes() {
        let frames = [
            frame(0.0, 10.0, None),
            frame(8.0, 20.0, None),
            frame(16.0, 30.0, Some(10.0)),
            frame(24.0, 40.0, Some(30.0)), // 20 never applied
            frame(32.0, 40.0, Some(40.0)),
        ];
        let (lags, missed) = native_lags(&frames);
        assert_eq!(lags, vec![1.0, 0.0, 0.0]);
        assert_eq!(missed, 1);
    }

    #[test]
    fn page_lag_is_from_first_frame_of_that_size() {
        let frames = [
            frame(0.0, 10.0, None),
            frame(8.0, 20.0, None),
            frame(16.0, 20.0, None),
            frame(24.0, 30.0, None),
        ];
        let pages = [
            page(13.0, 20.0, "resize"),
            page(21.0, 20.0, "raf"),
            page(30.0, 30.0, "raf"),
            page(31.0, 99.0, "raf"),
        ];
        assert_eq!(page_lags_ms(&frames, &pages, "resize"), vec![5.0]);
        assert_eq!(page_lags_ms(&frames, &pages, "raf"), vec![13.0, 6.0]);
        assert_eq!(sizes_never_reported(&frames, &pages), 1);
    }
}
