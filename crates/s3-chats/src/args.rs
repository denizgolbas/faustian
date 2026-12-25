//! The command line.

use std::{path::PathBuf, time::Duration};

use crate::mutate::Fault;

pub const USAGE: &str = "usage: faustian-s3-chats --scenario <origin|render|stream|switch|scroll|memory> \
--pages <v2 extension/media dir> --out <dir> [--strings <json>] [--sharing separate|shared] \
[--origin-mode strict|open|planted] [--csp plan|style-attr] [--chat-items N] [--exit-after-ms N] [--settle-ms N] [--steady-ms N] [--verbose] \
[--hidden] [--front] [--mutate <fault>]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    /// The origin check: a probe page on every island kind's origin.
    Origin,
    /// UI-S3.1: the shell and six chats draw, with nothing a console would call an error.
    Render,
    /// UI-S3.2: six chats stream at once.
    Stream,
    /// UI-S3.4: first paint, frozen to live, hidden to shown.
    Switch,
    /// UI-S3.5: scrolling a 5,000-item chat.
    Scroll,
    /// UI-S3.3 and `chats-5`: memory as islands are added.
    Memory,
}

impl Scenario {
    pub fn name(self) -> &'static str {
        match self {
            Scenario::Origin => "origin",
            Scenario::Render => "render",
            Scenario::Stream => "stream",
            Scenario::Switch => "switch",
            Scenario::Scroll => "scroll",
            Scenario::Memory => "memory",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        [
            Self::Origin,
            Self::Render,
            Self::Stream,
            Self::Switch,
            Self::Scroll,
            Self::Memory,
        ]
        .into_iter()
        .find(|x| x.name() == s)
    }
}

/// The origin scenario's probe page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginMode {
    /// With the island CSP, as every island page is served.
    Strict,
    /// With `connect-src` open: the page may try the network, so the DNS capture can show
    /// what the engine does with the island's own host name.
    Open,
    /// As `Open`, and the page also asks for a name that begins like an island's host name:
    /// the fault on purpose that the DNS check must report.
    Planted,
}

impl OriginMode {
    pub const ALL: [OriginMode; 3] = [OriginMode::Strict, OriginMode::Open, OriginMode::Planted];

    pub fn name(self) -> &'static str {
        match self {
            OriginMode::Strict => "strict",
            OriginMode::Open => "open",
            OriginMode::Planted => "planted",
        }
    }

    /// The probe page of this mode, as a path on an island's origin.
    pub fn page(self) -> &'static str {
        match self {
            OriginMode::Strict => "/origin-probe.html",
            OriginMode::Open => "/origin-probe-open.html",
            OriginMode::Planted => "/origin-probe-planted.html",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Args {
    pub scenario: Scenario,
    pub pages: PathBuf,
    pub out: PathBuf,
    /// v2's interface strings as JSON (`ci/prepare.sh`). Without it the pages show string keys.
    pub strings: Option<PathBuf>,
    /// One web process (Linux) or one browser environment (Windows) for all islands.
    pub shared: bool,
    pub origin_mode: OriginMode,
    /// Serve the pages with `style-src-attr 'unsafe-inline'` added to the plan's CSP: the
    /// debt plan/03 §4.5 allows for reused code that sets `style="…"`.
    pub style_attr: bool,
    /// Items in each synthetic chat of the memory scenario (300; a few shows the engine's
    /// own cost per island).
    pub chat_items: usize,
    pub exit_after: Duration,
    /// How long memory may settle after an island is ready, before it is sampled.
    pub settle: Duration,
    /// How long the `chats-5` state is held before its sample (plan/09: 30 s).
    pub steady: Duration,
    pub verbose: bool,
    /// macOS, on a desk machine: never show the window (RULES.md UPDATE 2). Not a
    /// measurement mode: a hidden web view may get no animation frames.
    pub hidden: bool,
    /// macOS, on a CI runner only: activate the window, so that the web views are surely on
    /// screen and get animation frames. Ignored outside GitHub Actions: on a desk machine
    /// nothing of this spike may come to the front.
    pub front: bool,
    pub mutate: Option<Fault>,
}

pub fn parse(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut scenario = None;
    let mut pages = None;
    let mut out = None;
    let mut args = Args {
        scenario: Scenario::Render,
        pages: PathBuf::new(),
        out: PathBuf::new(),
        strings: None,
        shared: true,
        origin_mode: OriginMode::Strict,
        style_attr: false,
        chat_items: 300,
        exit_after: Duration::from_secs(300),
        settle: Duration::from_secs(3),
        steady: Duration::from_secs(30),
        verbose: false,
        hidden: false,
        front: false,
        mutate: None,
    };
    let ms = |name: &str, v: Option<String>| -> Result<Duration, String> {
        v.and_then(|v| v.parse::<u64>().ok())
            .map(Duration::from_millis)
            .ok_or_else(|| format!("{name} needs a number of milliseconds"))
    };
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match a.as_str() {
            "--scenario" => {
                let v = value("--scenario")?;
                scenario =
                    Some(Scenario::parse(&v).ok_or_else(|| format!("unknown scenario: {v}"))?);
            }
            "--pages" => pages = Some(PathBuf::from(value("--pages")?)),
            "--out" => out = Some(PathBuf::from(value("--out")?)),
            "--strings" => args.strings = Some(PathBuf::from(value("--strings")?)),
            "--sharing" => {
                args.shared = match value("--sharing")?.as_str() {
                    "shared" => true,
                    "separate" => false,
                    v => return Err(format!("bad --sharing: {v} (separate or shared)")),
                }
            }
            "--origin-mode" => {
                let v = value("--origin-mode")?;
                args.origin_mode = OriginMode::ALL
                    .into_iter()
                    .find(|m| m.name() == v)
                    .ok_or_else(|| format!("bad --origin-mode: {v} (strict, open or planted)"))?;
            }
            "--csp" => {
                args.style_attr = match value("--csp")?.as_str() {
                    "style-attr" => true,
                    "plan" => false,
                    v => return Err(format!("bad --csp: {v} (plan or style-attr)")),
                }
            }
            "--chat-items" => {
                args.chat_items = value("--chat-items")?
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=20_000).contains(n))
                    .ok_or("--chat-items needs a number from 1 to 20000")?;
            }
            "--exit-after-ms" => args.exit_after = ms("--exit-after-ms", it.next())?,
            "--settle-ms" => args.settle = ms("--settle-ms", it.next())?,
            "--steady-ms" => args.steady = ms("--steady-ms", it.next())?,
            "--verbose" => args.verbose = true,
            "--hidden" => args.hidden = true,
            "--front" => args.front = true,
            "--mutate" => {
                let v = value("--mutate")?;
                if !cfg!(feature = "test-hooks") {
                    return Err("--mutate needs a build with the test-hooks feature".into());
                }
                args.mutate = Some(Fault::parse(&v).ok_or_else(|| format!("unknown fault: {v}"))?);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    args.scenario = scenario.ok_or("--scenario is required")?;
    args.pages = pages.ok_or("--pages is required")?;
    args.out = out.ok_or("--out is required")?;
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Result<Args, String> {
        parse(s.split_whitespace().map(str::to_string))
    }

    #[test]
    fn parses() {
        let a = p("--scenario memory --pages v2/extension/media --out out --sharing separate --settle-ms 500").unwrap();
        assert_eq!(a.scenario, Scenario::Memory);
        assert!(!a.shared);
        assert_eq!(a.settle, Duration::from_millis(500));
        let a = p("--scenario origin --pages m --out o --origin-mode open").unwrap();
        assert!(a.origin_mode == OriginMode::Open && !a.style_attr && !a.hidden);
        assert!(
            p("--scenario render --pages m --out o --hidden")
                .unwrap()
                .hidden
        );
        assert_eq!(
            p("--scenario origin --pages m --out o")
                .unwrap()
                .origin_mode,
            OriginMode::Strict
        );
        assert_eq!(
            p("--scenario origin --pages m --out o --origin-mode planted")
                .unwrap()
                .origin_mode,
            OriginMode::Planted
        );
        assert!(p("--scenario origin --pages m --out o --origin-mode wide").is_err());
        assert!(
            p("--scenario render --pages m --out o --csp style-attr")
                .unwrap()
                .style_attr
        );
        assert!(p("--scenario render --pages m --out o --csp none").is_err());
        assert_eq!(
            p("--scenario memory --pages m --out o --chat-items 4")
                .unwrap()
                .chat_items,
            4
        );
        assert_eq!(a.chat_items, 300);
        assert!(p("--scenario memory --pages m --out o --chat-items 0").is_err());
        for bad in [
            "--pages m --out o",
            "--scenario nope --pages m --out o",
            "--scenario render --pages m",
            "--scenario render --pages m --out o --sharing both",
            // The origin is the bridge's; it is not an argument any more.
            "--scenario render --pages m --out o --suffix .localhost",
            "--scenario render --pages m --out o --settle-ms x",
            "--scenario render --pages m --out o --what",
        ] {
            assert!(p(bad).is_err(), "{bad}");
        }
        #[cfg(not(feature = "test-hooks"))]
        assert!(p("--scenario render --pages m --out o --mutate page-error").is_err());
        #[cfg(feature = "test-hooks")]
        assert_eq!(
            p("--scenario render --pages m --out o --mutate page-error")
                .unwrap()
                .mutate,
            Some(Fault::PageError)
        );
    }
}
