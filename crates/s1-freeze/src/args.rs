//! Command line of `faustian-freeze`.

use std::{path::PathBuf, time::Duration};

/// When the web view is hidden, relative to the popup's first frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// This spike's order: the snapshot is always drawn under the web view; freeze hides the
    /// web view (and waits until the window system has done it), then the popup is drawn in
    /// the next GPUI frame.
    #[default]
    HideFirst,
    /// The plan's literal order (§4.7): draw the snapshot and the popup, then hide the web
    /// view once that frame is out. Measured for comparison, not gated.
    Plan,
}

impl Order {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HideFirst => "hide-first",
            Self::Plan => "plan",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub exit_after: Duration,
    pub cycles: u32,
    pub order: Order,
    /// Where to write report.json and the evidence captures.
    pub out: Option<PathBuf>,
    /// Test only (cargo feature `test-hooks`).
    pub fault: Option<crate::fault::Fault>,
    /// macOS: show the window and bring it to the front, which the screen part of the test
    /// needs (it reads the window's pixels as the screen shows them and types into it).
    /// Only on a CI runner ([`Args::shown`]); otherwise the window is never shown, as a test
    /// on a desk Mac must be (RULES.md UPDATE 2), and the screen part cannot pass. Linux and
    /// Windows always show the window.
    pub front: bool,
}

impl Args {
    /// Whether the macOS window is shown and in front: `--front`, on a GitHub Actions runner
    /// (`ci`: `GITHUB_ACTIONS` is `true`) and nowhere else.
    pub fn shown(&self, ci: bool) -> bool {
        self.front && ci
    }
}

impl Default for Args {
    fn default() -> Self {
        Self {
            exit_after: Duration::from_secs(120),
            cycles: 8,
            order: Order::default(),
            out: None,
            fault: None,
            front: false,
        }
    }
}

pub const USAGE: &str = "usage: faustian-freeze [--cycles N] [--order hide-first|plan] [--out DIR] [--exit-after-ms N] [--front]";

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--exit-after-ms" => out.exit_after = Duration::from_millis(number(&value()?)?),
            "--cycles" => {
                out.cycles = number(&value()?)? as u32;
                if !(1..=100).contains(&out.cycles) {
                    return Err("--cycles must be 1–100".into());
                }
            }
            "--order" => {
                out.order = match value()?.as_str() {
                    "hide-first" => Order::HideFirst,
                    "plan" => Order::Plan,
                    other => return Err(format!("unknown order: {other}")),
                }
            }
            "--out" => out.out = Some(PathBuf::from(value()?)),
            "--front" => out.front = true,
            #[cfg(feature = "test-hooks")]
            "--fault" => {
                let name = value()?;
                out.fault = Some(
                    crate::fault::Fault::parse(&name)
                        .ok_or_else(|| format!("unknown fault: {name}"))?,
                );
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(out)
}

fn number(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("not a number: {s}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn parses() {
        assert_eq!(parse(s(&[])).unwrap(), Args::default());
        let a = parse(s(&[
            "--cycles",
            "3",
            "--order",
            "plan",
            "--out",
            "o",
            "--exit-after-ms",
            "5",
        ]))
        .unwrap();
        assert_eq!(a.cycles, 3);
        assert_eq!(a.order, Order::Plan);
        assert_eq!(a.out, Some(PathBuf::from("o")));
        assert_eq!(a.exit_after, Duration::from_millis(5));
        assert!(!a.front);
        // macOS: shown only when asked for and on a CI runner.
        let front = parse(s(&["--front"])).unwrap();
        assert!(front.front);
        assert!(front.shown(true));
        assert!(!front.shown(false));
        assert!(!a.shown(true));
        for bad in [
            &["--cycles", "0"][..],
            &["--cycles"],
            &["--order", "x"],
            &["--nope"],
        ] {
            assert!(parse(s(bad)).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn faults_only_with_test_hooks() {
        let got = parse(s(&["--fault", "late-hide"]));
        #[cfg(feature = "test-hooks")]
        assert_eq!(got.unwrap().fault, Some(crate::fault::Fault::LateHide));
        #[cfg(not(feature = "test-hooks"))]
        assert!(got.is_err());
    }
}
