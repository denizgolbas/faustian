//! The transit table only shrinks (2mwct1): a baseline in the repo says, per hub test, how many
//! checks the Rust hub fails and how many it never reaches on one platform. `oracle report
//! --baseline=<file>` compares a run with it and is red when a file's gap grows (the checks the
//! Node hub passes there that the Rust hub does not: failed and never reached together) or a file
//! that was green is green no more. A check that moves between failed and never reached (a
//! timeout that comes a check earlier or later) leaves the gap as it was. When a gap falls, the
//! report says so; the baseline is then taken again with `oracle baseline` in the PR that made it
//! fall, so the table can only get smaller.
//!
//! "Never reached" (`not_run`) is counted against the Node hub on the same platform in the same
//! report: the checks the Node hub passes in that file, less those the Rust hub passed or failed.
//! A file that crashes early or times out has few failures but many checks it never reached, so
//! failures alone would hide most of the gap.
//!
//! The CLI lane (rfmv8x: v2's CLI tests, `*cli.test.js`, with v3's Rust `faustian` against v2's
//! hub) has its own table, `cli`, counted the same way against the Node lane. It is kept apart
//! from the Rust hub's: the same file there is another binary's numbers. An empty `cli` is not
//! compared.

use crate::report::RunResult;
use crate::run::Hub;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `testing/oracle/transit-baseline.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Baseline {
    /// Where the numbers come from, for people (a CI run).
    pub source: String,
    /// The v2 commit the numbers were measured at. Another pin changes the checks, so a run at
    /// another commit is compared with nothing until the baseline is taken again.
    pub v2_commit: String,
    /// The Rust hub's platform the numbers are for (`linux-x86_64`).
    pub platform: String,
    /// Per hub test file (the file name, as in the report).
    pub files: BTreeMap<String, Entry>,
    /// The CLI lane's files (`*cli.test.js`); empty when it was not measured.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cli: BTreeMap<String, Entry>,
}

/// Which run a table is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    /// The Rust hub (`oracle run --hub=rust`).
    Rust,
    /// The CLI lane (`oracle run --cli-bin`).
    Cli,
}

impl Lane {
    fn name(self) -> &'static str {
        match self {
            Lane::Rust => "rust",
            Lane::Cli => "cli lane",
        }
    }

    fn is(self, r: &RunResult) -> bool {
        match self {
            Lane::Rust => r.hub == Hub::Rust && r.cli_bin.is_none(),
            Lane::Cli => r.cli_bin.is_some(),
        }
    }

    /// The lane's files of the oracle set.
    fn set(self, set: &[String]) -> Vec<String> {
        set.iter()
            .filter(|f| self == Lane::Rust || f.ends_with("cli.test.js"))
            .cloned()
            .collect()
    }
}

/// One file of the baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub green: bool,
    /// Checks the Rust hub failed.
    pub failed: u32,
    /// Checks the Node hub passed that the Rust hub neither passed nor failed.
    pub not_run: u32,
}

impl Entry {
    /// The checks the Node hub passes in the file that the Rust hub does not.
    pub fn gap(&self) -> u32 {
        self.failed.saturating_add(self.not_run)
    }
}

/// What a run did against the baseline.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Comparison {
    pub platform: String,
    /// Each thing that grew or went from green to not green. Any makes the report red.
    pub worse: Vec<String>,
    /// Each thing that fell: time to take the baseline again.
    pub better: Vec<String>,
    /// Totals of the run, for the summary line.
    pub failed: u32,
    pub not_run: u32,
    pub baseline_failed: u32,
    pub baseline_not_run: u32,
    /// The CLI lane's totals, when the baseline has its table and the run the lane's result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cli: Option<Totals>,
}

/// A lane's totals now and in the baseline.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub failed: u32,
    pub not_run: u32,
    pub baseline_failed: u32,
    pub baseline_not_run: u32,
}

/// The numbers of one run: the lane's result on `platform` against the Node result there, for every
/// file of the lane's part of `set` (a file the lane's run left out counts as never reached in
/// full).
pub fn measure(
    results: &[RunResult],
    set: &[String],
    platform: &str,
    lane: Lane,
) -> Result<(String, BTreeMap<String, Entry>), String> {
    let rust = results
        .iter()
        .find(|r| lane.is(r) && r.platform == platform)
        .ok_or_else(|| format!("no {} result on {platform}", lane.name()))?;
    let node = results
        .iter()
        .find(|r| r.hub == Hub::Node && r.cli_bin.is_none() && r.platform == platform)
        .ok_or_else(|| {
            format!("no node result on {platform}: checks never reached cannot be counted")
        })?;
    let node_passed = |file: &str| {
        node.files
            .iter()
            .find(|f| f.file == file)
            .map_or(0, |f| f.passed)
    };
    let mut files = BTreeMap::new();
    for file in &lane.set(set) {
        let reach = node_passed(file);
        let entry = match rust.files.iter().find(|f| &f.file == file) {
            // Green as the report counts it: exit 0 after fewer checks than the Node hub passed
            // is a false green (crate::report::is_green).
            Some(f) => Entry {
                green: crate::report::is_green(f, Some(reach)),
                failed: f.failed,
                not_run: reach.saturating_sub(f.passed.saturating_add(f.failed)),
            },
            None => Entry {
                green: false,
                failed: 0,
                not_run: reach,
            },
        };
        files.insert(file.clone(), entry);
    }
    Ok((rust.v2_commit.clone(), files))
}

/// Compares a run with the baseline. `set` is the oracle set (file names).
pub fn compare(base: &Baseline, results: &[RunResult], set: &[String]) -> Comparison {
    let mut c = Comparison {
        platform: base.platform.clone(),
        baseline_failed: base.files.values().map(|e| e.failed).sum(),
        baseline_not_run: base.files.values().map(|e| e.not_run).sum(),
        ..Comparison::default()
    };
    if let Some(now) = lane(base, &base.files, results, set, Lane::Rust, &mut c) {
        c.failed = now.failed;
        c.not_run = now.not_run;
    }
    if !base.cli.is_empty() {
        c.cli = lane(base, &base.cli, results, set, Lane::Cli, &mut c);
    }
    c
}

/// One lane against its table: its lines go to `c`; its totals, when it could be measured.
fn lane(
    base: &Baseline,
    table: &BTreeMap<String, Entry>,
    results: &[RunResult],
    set: &[String],
    lane: Lane,
    c: &mut Comparison,
) -> Option<Totals> {
    // The CLI lane's lines say so; the Rust hub's are as they always were.
    let name = |file: &str| match lane {
        Lane::Rust => file.to_string(),
        Lane::Cli => format!("cli lane {file}"),
    };
    let (v2_commit, now) = match measure(results, set, &base.platform, lane) {
        Ok(m) => m,
        Err(e) => {
            c.worse.push(e);
            return None;
        }
    };
    let totals = Totals {
        failed: now.values().map(|e| e.failed).sum(),
        not_run: now.values().map(|e| e.not_run).sum(),
        baseline_failed: table.values().map(|e| e.failed).sum(),
        baseline_not_run: table.values().map(|e| e.not_run).sum(),
    };
    if v2_commit != base.v2_commit {
        c.worse.push(format!(
            "the baseline is for v2 {} and the {} run for v2 {}: take the baseline again (oracle baseline)",
            short(&base.v2_commit),
            lane.name(),
            short(&v2_commit)
        ));
        return Some(totals);
    }
    for (key, n) in &now {
        let file = &name(key);
        let Some(b) = table.get(key) else {
            if n.green {
                c.better.push(format!("{file}: new in the set, green"));
            } else {
                c.worse.push(format!(
                    "{file}: not in the baseline and not green ({} failed, {} never reached)",
                    n.failed, n.not_run
                ));
            }
            continue;
        };
        if b.green && !n.green {
            c.worse.push(format!(
                "{file}: was green, is not ({} failed, {} never reached)",
                n.failed, n.not_run
            ));
            continue;
        }
        if n.green && !b.green {
            c.better.push(format!("{file}: green now"));
            continue;
        }
        let line = || {
            format!(
                "{file}: not passed {} → {} (failed {} → {}, never reached {} → {})",
                b.gap(),
                n.gap(),
                b.failed,
                n.failed,
                b.not_run,
                n.not_run
            )
        };
        if n.gap() > b.gap() {
            c.worse.push(line());
        } else if n.gap() < b.gap() {
            c.better.push(line());
        }
    }
    for file in table.keys() {
        if !now.contains_key(file) {
            c.worse.push(format!(
                "{}: in the baseline but not in the oracle set: take the baseline again",
                name(file)
            ));
        }
    }
    Some(totals)
}

/// A new baseline from a run (`oracle baseline`).
pub fn take(
    results: &[RunResult],
    set: &[String],
    platform: &str,
    source: &str,
) -> Result<Baseline, String> {
    let (v2_commit, files) = measure(results, set, platform, Lane::Rust)?;
    // The CLI lane when the run has it, at the same v2 commit.
    let cli = if results
        .iter()
        .any(|r| Lane::Cli.is(r) && r.platform == platform)
    {
        let (cli_commit, cli) = measure(results, set, platform, Lane::Cli)?;
        if cli_commit != v2_commit {
            return Err(format!(
                "the rust run is for v2 {} and the cli lane run for v2 {}",
                short(&v2_commit),
                short(&cli_commit)
            ));
        }
        cli
    } else {
        BTreeMap::new()
    };
    Ok(Baseline {
        source: source.to_string(),
        v2_commit,
        platform: platform.to_string(),
        files,
        cli,
    })
}

/// Lines for the text report.
pub fn text(c: &Comparison) -> String {
    let mut s = format!(
        "transit baseline ({}): rust failed {} (baseline {}), never reached {} (baseline {}){}\n",
        c.platform,
        c.failed,
        c.baseline_failed,
        c.not_run,
        c.baseline_not_run,
        if c.worse.is_empty() { "" } else { "  GREW" }
    );
    if let Some(t) = &c.cli {
        s += &format!(
            "  cli lane: failed {} (baseline {}), never reached {} (baseline {})\n",
            t.failed, t.baseline_failed, t.not_run, t.baseline_not_run
        );
    }
    for w in &c.worse {
        s += &format!("  worse: {w}\n");
    }
    for b in &c.better {
        s += &format!("  better: {b}\n");
    }
    if c.worse.is_empty() && !c.better.is_empty() {
        s += "  the table shrank: take the baseline again in this PR (oracle baseline)\n";
    }
    s
}

fn short(sha: &str) -> &str {
    &sha[..sha.len().min(12)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Evidence, FileResult, Status};

    fn file(name: &str, status: Status, passed: u32, failed: u32) -> FileResult {
        FileResult {
            file: name.into(),
            status,
            passed,
            failed,
            exit: Some(0),
            seconds: 1,
            hub_spawns: 1,
            evidence: Evidence::default(),
            failures: vec![],
            note: None,
        }
    }

    fn run(hub: Hub, files: Vec<FileResult>) -> RunResult {
        RunResult {
            oracle: 1,
            hub,
            hub_bin: None,
            cli_bin: None,
            platform: "linux-x86_64".into(),
            v2_commit: "c0ffee".into(),
            invariance: vec![],
            files,
        }
    }

    fn set() -> Vec<String> {
        ["a.test.js", "b.test.js", "c.test.js"]
            .map(String::from)
            .to_vec()
    }

    fn node() -> RunResult {
        run(
            Hub::Node,
            vec![
                file("a.test.js", Status::Green, 10, 0),
                file("b.test.js", Status::Green, 20, 0),
                file("c.test.js", Status::Green, 5, 0),
            ],
        )
    }

    fn rust(b: (u32, u32), c: Status) -> RunResult {
        run(
            Hub::Rust,
            vec![
                file("a.test.js", Status::Transit, 4, 2),
                file("b.test.js", Status::Transit, b.0, b.1),
                file("c.test.js", c, 5, 0),
            ],
        )
    }

    fn base() -> Baseline {
        take(
            &[node(), rust((3, 1), Status::Green)],
            &set(),
            "linux-x86_64",
            "test",
        )
        .unwrap()
    }

    #[test]
    fn never_reached_is_what_node_passes_less_what_rust_passed_or_failed() {
        let b = base();
        assert_eq!(
            b.files["a.test.js"],
            Entry {
                green: false,
                failed: 2,
                not_run: 4
            }
        );
        assert_eq!(b.files["b.test.js"].not_run, 16);
        assert!(b.files["c.test.js"].green);
    }

    #[test]
    fn the_same_numbers_are_not_worse() {
        let c = compare(&base(), &[node(), rust((3, 1), Status::Green)], &set());
        assert!(c.worse.is_empty() && c.better.is_empty(), "{c:?}");
        assert_eq!((c.failed, c.not_run), (3, 20));
    }

    #[test]
    fn more_failures_or_fewer_checks_reached_is_worse() {
        // b: 3 passed, 1 failed → 1 passed, 1 failed: two more checks never reached.
        let c = compare(&base(), &[node(), rust((1, 1), Status::Green)], &set());
        assert_eq!(
            c.worse,
            ["b.test.js: not passed 17 → 19 (failed 1 → 1, never reached 16 → 18)"]
        );
        // 3 passed, 1 failed → 2 passed, 2 failed: one more failure, the same reached.
        let c = compare(&base(), &[node(), rust((2, 2), Status::Green)], &set());
        assert_eq!(
            c.worse,
            ["b.test.js: not passed 17 → 18 (failed 1 → 2, never reached 16 → 16)"]
        );
    }

    #[test]
    fn a_check_moving_between_failed_and_never_reached_is_neither() {
        // b: 3 passed, 1 failed → 3 passed, 0 failed: the failure is now never reached (a
        // timeout a check earlier), and the other way round; the gap is 17 each time.
        for now in [(3, 0), (3, 2)] {
            let c = compare(&base(), &[node(), rust(now, Status::Green)], &set());
            assert!(c.worse.is_empty() && c.better.is_empty(), "{now:?} {c:?}");
        }
    }

    #[test]
    fn a_green_file_that_is_green_no_more_is_worse() {
        let c = compare(&base(), &[node(), rust((3, 1), Status::Transit)], &set());
        assert_eq!(c.worse.len(), 1);
        assert!(c.worse[0].starts_with("c.test.js: was green"));
    }

    #[test]
    fn progress_is_better_and_asks_for_a_new_baseline() {
        let c = compare(&base(), &[node(), rust((10, 0), Status::Green)], &set());
        assert!(c.worse.is_empty());
        assert_eq!(
            c.better,
            ["b.test.js: not passed 17 → 10 (failed 1 → 0, never reached 16 → 10)"]
        );
        assert!(text(&c).contains("take the baseline again"));
    }

    #[test]
    fn a_missing_result_or_another_v2_pin_is_worse() {
        let c = compare(&base(), &[node()], &set());
        assert_eq!(c.worse, ["no rust result on linux-x86_64"]);
        let c = compare(&base(), &[rust((3, 1), Status::Green)], &set());
        assert!(c.worse[0].starts_with("no node result"));
        let mut other = base();
        other.v2_commit = "beef".into();
        let c = compare(&other, &[node(), rust((3, 1), Status::Green)], &set());
        assert!(c.worse[0].contains("take the baseline again"));
    }

    #[test]
    fn a_file_left_out_of_the_run_never_reached_anything() {
        let mut r = rust((3, 1), Status::Green);
        r.files.retain(|f| f.file != "b.test.js");
        let c = compare(&base(), &[node(), r], &set());
        assert_eq!(
            c.worse,
            ["b.test.js: not passed 17 → 20 (failed 1 → 0, never reached 16 → 20)"]
        );
        assert!(c.better.is_empty());
    }

    #[test]
    fn the_set_and_the_baseline_must_name_the_same_files() {
        let mut more = set();
        more.push("d.test.js".into());
        let c = compare(&base(), &[node(), rust((3, 1), Status::Green)], &more);
        assert_eq!(
            c.worse,
            ["d.test.js: not in the baseline and not green (0 failed, 0 never reached)"]
        );
        let c = compare(&base(), &[node(), rust((3, 1), Status::Green)], &set()[..2]);
        assert!(c.worse[0].starts_with("c.test.js: in the baseline but not"));
    }

    fn cli_set() -> Vec<String> {
        let mut s = set();
        s.push("x-cli.test.js".into());
        s
    }

    fn with_cli(rust_x: (u32, u32), cli_x: (u32, u32)) -> Vec<RunResult> {
        let mut n = node();
        n.files.push(file("x-cli.test.js", Status::Green, 30, 0));
        let mut r = rust((3, 1), Status::Green);
        r.files
            .push(file("x-cli.test.js", Status::Transit, rust_x.0, rust_x.1));
        let mut cli = run(
            Hub::V2,
            vec![file("x-cli.test.js", Status::Transit, cli_x.0, cli_x.1)],
        );
        cli.cli_bin = Some("faustian".into());
        vec![n, r, cli]
    }

    #[test]
    fn the_cli_lane_has_its_own_table_apart_from_the_rust_hubs() {
        let b = take(&with_cli((28, 0), (5, 20)), &cli_set(), "linux-x86_64", "t").unwrap();
        assert_eq!(b.files["x-cli.test.js"].gap(), 2, "the Rust hub's numbers");
        assert_eq!(
            b.cli.keys().collect::<Vec<_>>(),
            ["x-cli.test.js"],
            "only the CLI tests"
        );
        assert_eq!(
            b.cli["x-cli.test.js"],
            Entry {
                green: false,
                failed: 20,
                not_run: 5
            }
        );
        // The same numbers: nothing worse, and the report sees no extra hub.
        let c = compare(&b, &with_cli((28, 0), (5, 20)), &cli_set());
        assert!(c.worse.is_empty() && c.better.is_empty(), "{c:?}");
        assert_eq!(c.cli.as_ref().map(|t| (t.failed, t.not_run)), Some((20, 5)));
        // The CLI lane's gap grew; the Rust hub's is the same.
        let c = compare(&b, &with_cli((28, 0), (3, 20)), &cli_set());
        assert_eq!(
            c.worse,
            ["cli lane x-cli.test.js: not passed 25 → 27 (failed 20 → 20, never reached 5 → 7)"]
        );
        // It fell: better, and the Rust hub's growth is still its own line.
        let c = compare(&b, &with_cli((20, 0), (10, 2)), &cli_set());
        assert_eq!(
            c.better,
            ["cli lane x-cli.test.js: not passed 25 → 20 (failed 20 → 2, never reached 5 → 18)"]
        );
        assert_eq!(
            c.worse,
            ["x-cli.test.js: not passed 2 → 10 (failed 0 → 0, never reached 2 → 10)"]
        );
        assert!(text(&c).contains("cli lane: failed 2 (baseline 20)"));
    }

    #[test]
    fn a_baseline_with_a_cli_table_wants_the_cli_lanes_result() {
        let b = take(&with_cli((28, 0), (5, 20)), &cli_set(), "linux-x86_64", "t").unwrap();
        let mut runs = with_cli((28, 0), (5, 20));
        runs.pop();
        let c = compare(&b, &runs, &cli_set());
        assert_eq!(c.worse, ["no cli lane result on linux-x86_64"]);
        // A baseline without one does not ask for it, and its file has no `cli` key.
        let plain = base();
        assert!(plain.cli.is_empty());
        assert!(!serde_json::to_string(&plain).unwrap().contains("\"cli\""));
        let c = compare(&plain, &[node(), rust((3, 1), Status::Green)], &set());
        assert!(c.worse.is_empty() && c.cli.is_none(), "{c:?}");
    }

    /// The baseline's `green` is the report's: a file that ended with exit 0 after fewer checks
    /// than the Node hub passed is not green, and its checks never reached are counted.
    #[test]
    fn a_false_green_is_not_green_in_the_baseline() {
        let mut r = rust((3, 1), Status::Green);
        r.files[2].passed = 1;
        let b = take(&[node(), r], &set(), "linux-x86_64", "test").unwrap();
        assert_eq!(
            b.files["c.test.js"],
            Entry {
                green: false,
                failed: 0,
                not_run: 4
            }
        );
        // Against a baseline where it was green, it is worse.
        let mut r = rust((3, 1), Status::Green);
        r.files[2].passed = 1;
        let c = compare(&base(), &[node(), r], &set());
        assert_eq!(
            c.worse,
            ["c.test.js: was green, is not (0 failed, 4 never reached)"]
        );
    }
}
