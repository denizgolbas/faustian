//! `oracle report`: per-hub percentages, the transit table and the registered suites, from the
//! result files `oracle run` writes.

use crate::manifest::{Manifest, Problem, Registered};
use crate::run::{FileResult, Hub, Status};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What `oracle run` writes (one hub, one platform).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunResult {
    pub oracle: u32,
    pub hub: Hub,
    pub hub_bin: Option<String>,
    /// The CLI lane's binary (`oracle run --cli-bin`); absent in a hub lane's result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli_bin: Option<String>,
    pub platform: String,
    pub v2_commit: String,
    /// Invariance problems found before the run. Any makes the run red.
    pub invariance: Vec<Problem>,
    pub files: Vec<FileResult>,
}

#[derive(Debug, Serialize)]
pub struct HubLine {
    pub hub: Hub,
    pub platform: String,
    /// Hub tests in the oracle set (the manifest), not just those in this run.
    pub set: usize,
    pub green: usize,
    /// green / set × 100, one decimal. Files left out of the run count as not green.
    pub percent: f64,
    pub checks_passed: u64,
    pub checks_failed: u64,
    pub not_run: Vec<String>,
    pub invariance_ok: bool,
    /// Node/v2: everything green and the set unchanged. Rust: the Gate H criterion on this OS.
    pub ok: bool,
}

#[derive(Debug, Serialize)]
pub struct TransitLine {
    pub hub: Hub,
    pub platform: String,
    pub file: String,
    pub passed: u32,
    pub failed: u32,
    pub failures: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A Rust-hub file whose run said green (exit 0, no failure) but that passed fewer checks than the
/// Node hub in the same file on the same platform: it stopped early and quietly (a test waiting for
/// good on something the hub refuses, then ending with nothing left to do). It is not green.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FalseGreen {
    pub hub: Hub,
    pub platform: String,
    pub file: String,
    pub passed: u32,
    /// What the Node hub passed in the file.
    pub node_passed: u32,
}

/// The checks the Node hub passed in `file` on `platform`, when the report has its result.
pub fn node_passed(results: &[RunResult], platform: &str, file: &str) -> Option<u32> {
    results
        .iter()
        .find(|r| r.hub == Hub::Node && r.cli_bin.is_none() && r.platform == platform)
        .map(|r| {
            r.files
                .iter()
                .find(|f| f.file == file)
                .map_or(0, |f| f.passed)
        })
}

/// Whether a file is green: its run said so and, against the Node hub's passed checks in the same
/// file (`node_passed`, when known), it passed no fewer, so none was never reached. Exit 0 alone is
/// not enough (2mwct1).
pub fn is_green(f: &FileResult, node_passed: Option<u32>) -> bool {
    f.status == Status::Green && node_passed.is_none_or(|n| f.passed >= n)
}

/// Per file: how the oracle knows which hub answered.
#[derive(Debug, Serialize)]
pub struct ProofLine {
    pub hub: Hub,
    pub platform: String,
    pub file: String,
    pub hub_starts: u32,
    pub programs: Vec<String>,
    /// `<pid> <build>` from hub.json, one per start.
    pub answered: Vec<String>,
    pub noanswer: u32,
    pub unredirected: Vec<String>,
    pub not_equivalent: Vec<String>,
}

/// Ways a hub could start that the preload does not rewrite. Each one, when it happens, is logged
/// `unredirected` and makes its file red; this list names them so there is no silent gap.
pub const UNWRAPPED_PATHS: &[&str] = &[
    "exec / execSync, and spawn-family calls with shell: true or the hub named outside argv[0] (a command line): logged and red, never rewritten",
    "a v2 hub started by a non-Node program (a shell script, Electron) whose env has no NODE_OPTIONS: not seen at start; caught only if that hub runs under Node with the preload (the v2-hub-process catch-all) and, otherwise, by the hub.json build check of the starts the test did make",
    "worker_threads and native addons starting processes: not wrapped (no v2 test does this at the pinned commit)",
];

#[derive(Debug, Serialize)]
pub struct Report {
    pub v2_commit: String,
    pub hub_tests: usize,
    pub hubs: Vec<HubLine>,
    /// Rust-hub files that do not pass yet (iletim tablosu). Gate H needs it empty.
    pub transit: Vec<TransitLine>,
    /// Node/v2 files that failed: these are errors.
    pub red: Vec<TransitLine>,
    /// Rust-hub files that ended with exit 0 after fewer checks than the Node hub passed: not
    /// green (sahte yeşil).
    pub false_green: Vec<FalseGreen>,
    pub registered: Vec<Registered>,
    /// Which hub answered, per file and run.
    pub proof: Vec<ProofLine>,
    /// Hubs with no result in this report, and why ("rust: no Rust hub binary yet: skipped" only
    /// when the rust-hub job said so (`--rust-skipped`); otherwise "rust: no rust result").
    pub missing: Vec<String>,
    pub unwrapped_paths: Vec<String>,
    pub parity_cli: Option<crate::parity::ParityCli>,
    /// The run against `testing/oracle/transit-baseline.json` (`--baseline`): the transit table
    /// only shrinks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<crate::baseline::Comparison>,
}

fn line(r: &RunResult, f: &FileResult) -> TransitLine {
    TransitLine {
        hub: r.hub,
        platform: r.platform.clone(),
        file: f.file.clone(),
        passed: f.passed,
        failed: f.failed,
        failures: f.failures.clone(),
        note: f.note.clone(),
    }
}

pub fn build(
    manifest: &Manifest,
    results: &[RunResult],
    parity: Option<crate::parity::ParityCli>,
    // The CI rust-hub job found no Rust hub; without it a missing rust result is just missing.
    rust_skipped: bool,
) -> Report {
    let set: Vec<String> = manifest
        .hub_tests()
        .map(|p| p.rsplit('/').next().unwrap_or(p).to_string())
        .collect();
    let mut hubs = Vec::new();
    let mut transit = Vec::new();
    let mut red = Vec::new();
    let mut false_green = Vec::new();
    let mut proof = Vec::new();
    for r in results {
        // The CLI lane's result (rfmv8x) is no hub's: its files are a few of the set, and its
        // numbers are the transit baseline's `cli` table, not a hub line.
        if r.cli_bin.is_some() {
            continue;
        }
        if r.hub != Hub::V2 {
            for f in &r.files {
                proof.push(ProofLine {
                    hub: r.hub,
                    platform: r.platform.clone(),
                    file: f.file.clone(),
                    hub_starts: f.hub_spawns,
                    programs: {
                        let mut p = f.evidence.programs.clone();
                        p.sort();
                        p.dedup();
                        p
                    },
                    answered: f.evidence.answered.clone(),
                    noanswer: f.evidence.noanswer,
                    unredirected: f.evidence.unredirected.clone(),
                    not_equivalent: f.evidence.not_equivalent.clone(),
                });
            }
        }
        let by: BTreeMap<&str, &FileResult> =
            r.files.iter().map(|f| (f.file.as_str(), f)).collect();
        // The Rust hub's files are measured against the Node hub's on the same platform.
        let node = |file: &str| {
            (r.hub == Hub::Rust)
                .then(|| node_passed(results, &r.platform, file))
                .flatten()
        };
        for f in &r.files {
            if f.status == Status::Green && !is_green(f, node(&f.file)) {
                false_green.push(FalseGreen {
                    hub: r.hub,
                    platform: r.platform.clone(),
                    file: f.file.clone(),
                    passed: f.passed,
                    node_passed: node(&f.file).unwrap_or(0),
                });
            }
        }
        let green = set
            .iter()
            .filter(|f| by.get(f.as_str()).is_some_and(|x| is_green(x, node(f))))
            .count();
        let not_run: Vec<String> = set
            .iter()
            .filter(|f| !by.contains_key(f.as_str()))
            .cloned()
            .collect();
        for f in &r.files {
            match f.status {
                Status::Green => {}
                Status::Transit => transit.push(line(r, f)),
                Status::Red => red.push(line(r, f)),
            }
        }
        let percent = if set.is_empty() {
            0.0
        } else {
            (green as f64 * 1000.0 / set.len() as f64).round() / 10.0
        };
        let invariance_ok = r.invariance.is_empty() && r.v2_commit == manifest.v2_commit;
        hubs.push(HubLine {
            hub: r.hub,
            platform: r.platform.clone(),
            set: set.len(),
            green,
            percent,
            checks_passed: r.files.iter().map(|f| u64::from(f.passed)).sum(),
            checks_failed: r.files.iter().map(|f| u64::from(f.failed)).sum(),
            ok: invariance_ok && green == set.len() && !set.is_empty(),
            not_run,
            invariance_ok,
        });
    }
    Report {
        v2_commit: manifest.v2_commit.clone(),
        hub_tests: set.len(),
        hubs,
        transit,
        red,
        false_green,
        registered: manifest.registered.clone(),
        missing: [Hub::Node, Hub::Rust]
            .into_iter()
            .filter(|h| !results.iter().any(|r| r.hub == *h))
            .map(|h| match h {
                Hub::Rust if rust_skipped => {
                    "rust: no Rust hub binary yet: skipped (2mwct1)".to_string()
                }
                Hub::Rust => "rust: no rust result".to_string(),
                _ => format!("{}: no result", h.name()),
            })
            .collect(),
        proof,
        unwrapped_paths: UNWRAPPED_PATHS.iter().map(|s| s.to_string()).collect(),
        parity_cli: parity,
        baseline: None,
    }
}

/// The CLI lane's own summary (`oracle run --cli-bin`): per file its checks and, for one not
/// green, the failed checks and why. Its files are a few of the set, so no percent of the set.
pub fn cli_text(r: &RunResult) -> String {
    let mut s = format!(
        "CLI lane: {} against hub {} ({})\n",
        r.cli_bin.as_deref().unwrap_or("-"),
        r.hub.name(),
        r.platform
    );
    for f in &r.files {
        s += &format!(
            "  {:<8} {}: {} passed, {} failed{}\n",
            match f.status {
                Status::Green => "green",
                Status::Transit => "transit",
                Status::Red => "RED",
            },
            f.file,
            f.passed,
            f.failed,
            f.note
                .as_ref()
                .map(|n| format!(" ({n})"))
                .unwrap_or_default()
        );
        for x in &f.failures {
            s += &format!("      FAIL {x}\n");
        }
    }
    s
}

pub fn text(rep: &Report) -> String {
    let mut s = format!(
        "oracle set: {} hub tests from v2 {}\n",
        rep.hub_tests,
        &rep.v2_commit[..rep.v2_commit.len().min(12)]
    );
    for h in &rep.hubs {
        s += &format!(
            "  {:<5} {:<16} {:>3}/{:<3} {:>5.1}%  checks {} passed, {} failed{}{}\n",
            h.hub.name(),
            h.platform,
            h.green,
            h.set,
            h.percent,
            h.checks_passed,
            h.checks_failed,
            if h.invariance_ok {
                ""
            } else {
                "  INVARIANCE BROKEN"
            },
            if h.not_run.is_empty() {
                String::new()
            } else {
                format!("  not run: {}", h.not_run.len())
            }
        );
    }
    for (title, rows) in [("red", &rep.red), ("in transit (iletimde)", &rep.transit)] {
        if rows.is_empty() {
            continue;
        }
        s += &format!("{title}:\n");
        for t in rows {
            s += &format!(
                "  {} {} {}: {} passed, {} failed{}\n",
                t.hub.name(),
                t.platform,
                t.file,
                t.passed,
                t.failed,
                t.note
                    .as_ref()
                    .map(|n| format!(" ({n})"))
                    .unwrap_or_default()
            );
        }
    }
    if !rep.false_green.is_empty() {
        s += "false green (sahte yeşil), not counted green:\n";
        for g in &rep.false_green {
            s += &format!(
                "  {} {} {}: exit 0 but {}/{}\n",
                g.hub.name(),
                g.platform,
                g.file,
                g.passed,
                g.node_passed
            );
        }
    }
    for m in &rep.missing {
        s += &format!("{m}\n");
    }
    for r in &rep.registered {
        s += &format!(
            "registered: {} ({}, {}): {}\n",
            r.id, r.item, r.state, r.what
        );
    }
    if let Some(p) = &rep.parity_cli {
        s += &format!(
            "parity CLI column: {} rows (var {}, new item {}, exception {}); {} rows name v2 tests in the oracle set\n",
            p.rows.len(),
            p.var,
            p.new_item,
            p.exception,
            p.rows.iter().filter(|r| !r.oracle_tests.is_empty()).count()
        );
    }
    if let Some(c) = &rep.baseline {
        s += &crate::baseline::text(c);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The CLI lane's result names hub v2 (it runs against v2's hub) but is no hub's lane: it adds
    /// no hub line and nothing to the transit table; its numbers are the baseline's `cli` table.
    #[test]
    fn the_cli_lanes_result_is_no_hub_line() {
        let m = Manifest::load(&crate::repo_root().join("testing/oracle/manifest.json")).unwrap();
        let cli = RunResult {
            oracle: 1,
            hub: Hub::V2,
            hub_bin: None,
            cli_bin: Some("target/debug/faustian".into()),
            platform: "linux-x86_64".into(),
            v2_commit: m.v2_commit.clone(),
            invariance: vec![],
            files: vec![FileResult {
                file: "cli.test.js".into(),
                status: Status::Transit,
                passed: 5,
                failed: 20,
                exit: Some(1),
                seconds: 1,
                hub_spawns: 1,
                evidence: Default::default(),
                failures: vec![],
                note: None,
            }],
        };
        let rep = build(&m, &[cli], None, false);
        assert!(rep.hubs.is_empty(), "{:?}", rep.hubs);
        assert!(rep.transit.is_empty() && rep.red.is_empty());
    }

    fn file(name: &str, status: Status, passed: u32) -> FileResult {
        FileResult {
            file: name.into(),
            status,
            passed,
            failed: 0,
            exit: Some(0),
            seconds: 1,
            hub_spawns: 1,
            evidence: Default::default(),
            failures: vec![],
            note: None,
        }
    }

    fn lane(hub: Hub, v2_commit: &str, files: Vec<FileResult>) -> RunResult {
        RunResult {
            oracle: 1,
            hub,
            hub_bin: None,
            cli_bin: None,
            platform: "linux-x86_64".into(),
            v2_commit: v2_commit.into(),
            invariance: vec![],
            files,
        }
    }

    /// A sample file that ends with exit 0 and no failure after 1 of the 28 checks the Node hub
    /// passes (it waited for good on something the hub refuses): the Rust hub's line does not count
    /// it green, and the report says "exit 0 but 1/28". One that passes all 28 is green.
    #[test]
    fn a_file_ending_with_exit_0_after_fewer_checks_than_node_is_a_false_green() {
        let m = Manifest::load(&crate::repo_root().join("testing/oracle/manifest.json")).unwrap();
        let set: Vec<String> = m
            .hub_tests()
            .map(|p| p.rsplit('/').next().unwrap_or(p).to_string())
            .collect();
        let (sample, whole) = (set[0].as_str(), set[1].as_str());
        let node = lane(
            Hub::Node,
            &m.v2_commit,
            vec![
                file(sample, Status::Green, 28),
                file(whole, Status::Green, 5),
            ],
        );
        let rust = lane(
            Hub::Rust,
            &m.v2_commit,
            vec![
                file(sample, Status::Green, 1),
                file(whole, Status::Green, 5),
            ],
        );
        let rep = build(&m, &[node, rust], None, false);
        let line = |hub: Hub| rep.hubs.iter().find(|h| h.hub == hub).unwrap();
        assert_eq!(line(Hub::Rust).green, 1, "only the whole one");
        assert_eq!(line(Hub::Node).green, 2);
        assert_eq!(
            rep.false_green,
            [FalseGreen {
                hub: Hub::Rust,
                platform: "linux-x86_64".into(),
                file: sample.into(),
                passed: 1,
                node_passed: 28
            }]
        );
        assert!(
            text(&rep).contains(&format!("rust linux-x86_64 {sample}: exit 0 but 1/28")),
            "{}",
            text(&rep)
        );
    }

    /// Without a Node result on its platform a file's own status stands: nothing to measure it by.
    #[test]
    fn with_no_node_result_a_files_own_status_stands() {
        assert!(is_green(&file("a.test.js", Status::Green, 1), None));
        assert!(!is_green(&file("a.test.js", Status::Transit, 9), Some(1)));
        assert!(is_green(&file("a.test.js", Status::Green, 9), Some(9)));
    }
}
