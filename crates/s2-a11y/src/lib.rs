//! S2 spike (item zna5th): screen-reader support with the pinned GPUI 0.3.0.
//!
//! GPUI 0.3.0 ships AccessKit itself: `role`, `aria_*`, `accessibility_id` and
//! `a11y_synthetic_children` on elements, and the macOS / Windows / Linux adapters inside
//! `gpui_platform`. This crate is the smallest window that uses them for the four controls S2
//! asks about (list, button, text field, editor line), plus the bits GPUI leaves to the app:
//! text runs and caret for text inputs ([`text`]).

pub mod text;
pub mod view;

#[cfg(target_os = "macos")]
pub mod macos_probe;

use std::{path::PathBuf, time::Duration};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// Open the window without showing or focusing it (local runs on a desk machine).
    pub hidden: bool,
    /// Quit after this long.
    pub exit_after: Option<Duration>,
    /// Keep writing GPUI's own view of the AccessKit tree here while it is active.
    pub dump_tree: Option<PathBuf>,
    /// macOS: read the tree back through NSAccessibility inside the process, then quit.
    pub self_probe: bool,
    /// macOS: draw ~4 s with the tree off, activate it through NSAccessibility, draw ~4 s with
    /// it on, quit. The `draw_stats` lines give the cost of building the tree.
    pub measure: bool,
}

/// A hidden window can't be closed by hand, so it always gets an exit timer.
pub const HIDDEN_DEFAULT_EXIT: Duration = Duration::from_secs(30);

impl Args {
    pub fn effective_exit_after(&self) -> Option<Duration> {
        self.exit_after
            .or(self.hidden.then_some(HIDDEN_DEFAULT_EXIT))
    }
}

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--hidden" => out.hidden = true,
            "--self-probe" => out.self_probe = true,
            "--measure" => out.measure = true,
            "--exit-after-ms" => {
                let ms = it.next().ok_or("--exit-after-ms needs a number")?;
                let ms: u64 = ms
                    .parse()
                    .map_err(|_| format!("bad --exit-after-ms: {ms}"))?;
                out.exit_after = Some(Duration::from_millis(ms));
            }
            "--dump-tree" => {
                let p = it.next().ok_or("--dump-tree needs a path")?;
                out.dump_tree = Some(PathBuf::from(p));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(out)
}

/// One JSON object per line on stdout, so CI and the report can grep it.
pub fn report(event: &str, fields: &str) {
    println!(
        "{{\"event\":\"{event}\",\"os\":\"{}\",\"pid\":{}{fields}}}",
        std::env::consts::OS,
        std::process::id()
    );
}

/// JSON string literal (quotes and escapes) for [`report`] fields.
pub fn js(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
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
            "--self-probe",
            "--exit-after-ms",
            "900",
            "--dump-tree",
            "t.json",
        ]))
        .unwrap();
        assert!(a.hidden && a.self_probe);
        assert_eq!(a.exit_after, Some(Duration::from_millis(900)));
        assert_eq!(a.dump_tree, Some(PathBuf::from("t.json")));
        assert!(parse_args(s(&["--exit-after-ms", "x"])).is_err());
        assert!(parse_args(s(&["--what"])).is_err());
    }

    #[test]
    fn hidden_always_has_an_exit_timer() {
        let a = parse_args(s(&["--hidden"])).unwrap();
        assert_eq!(a.effective_exit_after(), Some(HIDDEN_DEFAULT_EXIT));
        assert_eq!(Args::default().effective_exit_after(), None);
    }

    #[test]
    fn json_strings_are_escaped() {
        assert_eq!(js("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
        assert_eq!(js("ğ"), "\"ğ\"");
    }
}
