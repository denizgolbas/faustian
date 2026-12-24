//! S1.2 spike: a WKWebView island under a native GPUI top bar.
//!
//! Everything here is platform-free so it can be tested without a display: argument
//! parsing, the probe page's files and the resize-lag arithmetic. Bridge v0 itself (envelope,
//! `sys.*` messages, origin rule, CSP, `bridge.js`) is s1-bridge, shared with the Windows
//! and Linux hosts since UI-S1.6. The macOS glue is in `main.rs` / `mac.rs` / `app.rs`.

use std::time::Duration;

pub mod lag;
pub mod page;

/// The exact GPUI release this workspace is pinned to (see the root `Cargo.toml`).
pub const GPUI_VERSION: &str = "0.3.0";

/// Height of the native top bar, in logical pixels. The island fills the rest.
pub const TOP_BAR_HEIGHT: f32 = 40.0;

#[derive(Debug, Default, PartialEq)]
pub struct Args {
    /// Open the window without showing or focusing it (local checks on a desk machine).
    pub hidden: bool,
    /// Quit after this long even if nothing else happened.
    pub exit_after: Option<Duration>,
    /// Run the resize sweep, print the lag summary, then quit.
    pub resize_test: bool,
    /// Steps in the resize sweep (one window size per GPUI frame).
    pub steps: usize,
    /// Host -> page -> host pings to time once the bridge is ready.
    pub pings: usize,
    /// Sweep frame interval, ms (8 ≈ a 120 Hz panel, 16 ≈ 60 Hz).
    pub period_ms: u64,
    /// Run the scripted bridge test (s1-bridge) instead of the pings and the sweep.
    pub bridge_test: bool,
}

/// A hidden window can't be closed by hand, so without `--exit-after-ms` it quits after this.
pub const HIDDEN_DEFAULT_EXIT: Duration = Duration::from_secs(30);
pub const DEFAULT_STEPS: usize = 240;
pub const DEFAULT_PINGS: usize = 50;
pub const DEFAULT_PERIOD_MS: u64 = 8;

impl Args {
    /// The quit timer to arm: the explicit one, or [`HIDDEN_DEFAULT_EXIT`] in hidden mode.
    pub fn effective_exit_after(&self) -> Option<Duration> {
        self.exit_after
            .or(self.hidden.then_some(HIDDEN_DEFAULT_EXIT))
    }
}

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args {
        steps: DEFAULT_STEPS,
        pings: DEFAULT_PINGS,
        period_ms: DEFAULT_PERIOD_MS,
        ..Args::default()
    };
    let mut it = args.into_iter();
    let number = |it: &mut dyn Iterator<Item = String>, flag: &str| -> Result<u64, String> {
        let v = it.next().ok_or(format!("{flag} needs a number"))?;
        v.parse().map_err(|_| format!("bad {flag}: {v}"))
    };
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--hidden" => out.hidden = true,
            "--resize-test" => out.resize_test = true,
            "--bridge-test" => out.bridge_test = true,
            "--exit-after-ms" => {
                out.exit_after = Some(Duration::from_millis(number(&mut it, &arg)?));
            }
            "--steps" => out.steps = number(&mut it, &arg)?.max(2) as usize,
            "--pings" => out.pings = number(&mut it, &arg)? as usize,
            "--period-ms" => out.period_ms = number(&mut it, &arg)?.max(1),
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(out)
}

/// Window content size (logical px) for step `i` of an `n`-step sweep: width and height
/// move together along a triangle wave, like a corner drag out and back.
pub fn sweep_size(i: usize, n: usize) -> (f32, f32) {
    let (w0, w1, h0, h1) = (640.0_f32, 1100.0_f32, 420.0_f32, 760.0_f32);
    let half = (n / 2).max(1) as f32;
    let i = (i % n.max(1)) as f32;
    let t = if i <= half {
        i / half
    } else {
        (2.0 * half - i) / half
    };
    let t = t.clamp(0.0, 1.0);
    ((w0 + (w1 - w0) * t).round(), (h0 + (h1 - h0) * t).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn parses_flags() {
        let a = parse_args(s(&[
            "--hidden",
            "--resize-test",
            "--steps",
            "60",
            "--pings",
            "5",
            "--period-ms",
            "16",
            "--exit-after-ms",
            "900",
            "--bridge-test",
        ]))
        .unwrap();
        assert!(a.hidden && a.resize_test && a.bridge_test);
        assert_eq!((a.steps, a.pings, a.period_ms), (60, 5, 16));
        assert_eq!(a.exit_after, Some(Duration::from_millis(900)));
    }

    #[test]
    fn defaults_and_errors() {
        let a = parse_args(Vec::<String>::new()).unwrap();
        assert_eq!(
            (a.steps, a.pings, a.hidden),
            (DEFAULT_STEPS, DEFAULT_PINGS, false)
        );
        assert_eq!(a.effective_exit_after(), None);
        assert!(parse_args(s(&["--steps", "many"])).is_err());
        assert!(parse_args(s(&["--nope"])).is_err());
        let hidden = parse_args(s(&["--hidden"])).unwrap();
        assert_eq!(hidden.effective_exit_after(), Some(HIDDEN_DEFAULT_EXIT));
    }

    #[test]
    fn sweep_goes_out_and_back() {
        let n = 100;
        assert_eq!(sweep_size(0, n), (640.0, 420.0));
        assert_eq!(sweep_size(50, n), (1100.0, 760.0));
        assert_eq!(sweep_size(100, n), (640.0, 420.0));
        // Every step changes the size, so every frame of the sweep is a resize frame.
        for i in 0..n - 1 {
            assert_ne!(sweep_size(i, n), sweep_size(i + 1, n), "step {i}");
        }
    }
}
