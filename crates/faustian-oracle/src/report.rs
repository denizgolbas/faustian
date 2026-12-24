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

#[derive(Debug, Serialize)]
pub struct Report {
    pub v2_commit: String,
    pub hub_tests: usize,
    pub hubs: Vec<HubLine>,
    /// Rust-hub files that do not pass yet (iletim tablosu). Gate H needs it empty.
    pub transit: Vec<TransitLine>,
    /// Node/v2 files that failed: these are errors.
    pub red: Vec<TransitLine>,
    pub registered: Vec<Registered>,
    pub parity_cli: Option<crate::parity::ParityCli>,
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
) -> Report {
    let set: Vec<String> = manifest
        .hub_tests()
        .map(|p| p.rsplit('/').next().unwrap_or(p).to_string())
        .collect();
    let mut hubs = Vec::new();
    let mut transit = Vec::new();
    let mut red = Vec::new();
    for r in results {
        let by: BTreeMap<&str, &FileResult> =
            r.files.iter().map(|f| (f.file.as_str(), f)).collect();
        let green = set
            .iter()
            .filter(|f| {
                by.get(f.as_str())
                    .is_some_and(|x| x.status == Status::Green)
            })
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
        registered: manifest.registered.clone(),
        parity_cli: parity,
    }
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
    s
}
