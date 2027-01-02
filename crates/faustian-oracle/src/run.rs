//! Runs v2 test files through v2's own runner (`node test/run.js <file>`), unchanged, with the
//! oracle preload switching the hub they start, and reads the runner's summary.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Which hub the tests are pointed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hub {
    /// v2's own `remote/hub.js` under Node: the baseline, nothing redirected.
    V2,
    /// The Node SEA `faustiand` (alpha hub). Failures are red.
    Node,
    /// The Rust hub. Failures are "in transit" (iletimde), not errors, until Gate H.
    Rust,
}

impl Hub {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "v2" => Ok(Hub::V2),
            "node" => Ok(Hub::Node),
            "rust" => Ok(Hub::Rust),
            _ => Err(format!("--hub={s}: expected node, rust or v2")),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Hub::V2 => "v2",
            Hub::Node => "node",
            Hub::Rust => "rust",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Green,
    Red,
    /// Rust hub only: not passing yet; listed in the transit table, not an error.
    Transit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileResult {
    pub file: String,
    pub status: Status,
    pub passed: u32,
    pub failed: u32,
    pub exit: Option<i32>,
    pub seconds: u64,
    /// Hub processes the test started, as the preload saw them.
    pub hub_spawns: u32,
    /// Which hub answered: the preload's evidence for this file (node/rust runs).
    #[serde(default)]
    pub evidence: Evidence,
    /// The runner's FAIL lines (check names), at most 20.
    pub failures: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

pub struct RunOpts {
    pub hub: Hub,
    pub hub_bin: Option<PathBuf>,
    /// The CLI lane (rfmv8x): v2's `cli/faustian.js` starts run this binary instead
    /// (testing/oracle/preload.js, FAUSTIAN_ORACLE_CLI). Its failures are in transit, not red.
    pub cli_bin: Option<PathBuf>,
    /// The `build` the chosen hub writes into hub.json (node: `node-sea`, rust: `rust`).
    pub expect_build: String,
    pub ext: PathBuf,
    pub preload: PathBuf,
    pub node: String,
    pub jobs: usize,
    pub log_dir: PathBuf,
    /// Scratch homes go here, one per file (crate::sandbox).
    pub sandbox_base: PathBuf,
}

/// One summary line of v2's test/run.js:
/// `ok   x.test.js: 41 passed, 0 failed, exit 0, 12s` or `FAIL x.test.js: …`.
pub fn parse_summary(out: &str, file: &str) -> Option<(u32, u32, Option<i32>)> {
    let tail = out.rsplit("=== summary").next()?;
    for line in tail.lines() {
        let Some(rest) = line
            .strip_prefix("ok   ")
            .or_else(|| line.strip_prefix("FAIL "))
        else {
            continue;
        };
        let Some(rest) = rest.strip_prefix(file).and_then(|r| r.strip_prefix(": ")) else {
            continue;
        };
        let num = |key: &str| -> Option<i64> {
            rest.split(", ").find_map(|part| {
                let (a, b) = part.split_once(' ')?;
                if b == key {
                    a.parse().ok()
                } else if a == key {
                    b.parse().ok()
                } else {
                    None
                }
            })
        };
        let passed = num("passed")? as u32;
        let failed = num("failed")? as u32;
        let exit = num("exit").map(|v| v as i32);
        return Some((passed, failed, exit));
    }
    None
}

/// The checks that failed: lines starting `FAIL ` before the summary.
pub fn failures(out: &str) -> Vec<String> {
    let body = out.split("\n=== summary").next().unwrap_or(out);
    body.lines()
        .filter_map(|l| l.strip_prefix("FAIL "))
        .map(|l| l.chars().take(160).collect())
        .take(20)
        .collect()
}

/// What the preload saw in one test file (see testing/oracle/preload.js for the log lines).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    /// Hub starts redirected to these programs (node/rust), or seen (v2).
    pub programs: Vec<String>,
    /// The pids of those starts (`-` when unknown).
    #[serde(default)]
    pub start_pids: Vec<String>,
    /// `<pid> <build>` from hub.json state ready, one per redirected start.
    pub answered: Vec<String>,
    /// Starts with no ready hub.json within 30 s (or before the test ended).
    pub noanswer: u32,
    /// Hub starts that were not redirected, by how they were made.
    pub unredirected: Vec<String>,
    /// What a test asked of its hub that this hub cannot do (a `--require` for a non-Node hub).
    #[serde(default)]
    pub not_equivalent: Vec<String>,
    /// Calls of the oracle's launch stub: the test tried to start Faustian (red in every lane).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub launched: Vec<String>,
    /// Hub starts the preload refused: the hub's home was not a scratch folder (red in every lane).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<String>,
    /// CLI starts redirected to these programs (the CLI lane).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cli: Vec<String>,
}

impl Evidence {
    pub fn spawns(&self) -> u32 {
        self.programs.len() as u32
    }
    pub fn builds(&self) -> Vec<&str> {
        self.answered
            .iter()
            .map(|a| a.split_once(' ').map(|(_, b)| b).unwrap_or(a.as_str()))
            .collect()
    }
    /// Why this file cannot count as tested against a hub writing `expect_build`; None when it can.
    /// Every start must be redirected, at least one start made, and every answer (at least one)
    /// must name the chosen hub. A start that got no answer is no proof either way and is red too.
    pub fn verdict(&self, expect_build: &str) -> Option<String> {
        if let Some(l) = self.launch_verdict() {
            return Some(l);
        }
        if let Some(r) = self.refused_verdict() {
            return Some(r);
        }
        if !self.unredirected.is_empty() {
            return Some(format!(
                "hub started without the oracle: {}",
                self.unredirected.join(", ")
            ));
        }
        if !self.not_equivalent.is_empty() {
            return Some(format!(
                "not equivalent: the test asked its hub for {} (a non-Node hub cannot honour it)",
                self.not_equivalent.join(", ")
            ));
        }
        if self.programs.is_empty() {
            return Some("the test started no hub of the chosen kind".into());
        }
        let wrong: Vec<&str> = self
            .builds()
            .into_iter()
            .filter(|b| *b != expect_build)
            .collect();
        if !wrong.is_empty() {
            return Some(format!(
                "hub.json named build {:?}, expected {expect_build:?}",
                wrong
            ));
        }
        if self.answered.is_empty() {
            return Some("no hub.json answer from the chosen hub".into());
        }
        // The hub that answered must be one the oracle started (not a hub from elsewhere that
        // happens to write the same build).
        let strangers: Vec<&str> = self
            .answered
            .iter()
            .filter_map(|a| a.split_once(' ').map(|(pid, _)| pid))
            .filter(|pid| !self.start_pids.iter().any(|s| s == pid))
            .collect();
        if !strangers.is_empty() {
            return Some(format!(
                "hub.json named pid(s) {strangers:?}, not a hub the oracle started"
            ));
        }
        let unaccounted = self
            .spawns()
            .saturating_sub(self.answered.len() as u32 + self.noanswer);
        if unaccounted > 0 {
            return Some(format!(
                "{unaccounted} hub start(s) with no answer line by the end of the run"
            ));
        }
        if self.noanswer > 0 {
            return Some(format!(
                "{} hub start(s) without a hub.json answer",
                self.noanswer
            ));
        }
        None
    }
}

impl Evidence {
    /// Why a CLI-lane file does not count as run against the Rust CLI; None when it does: at
    /// least one CLI start redirected, and no CLI start (or v2 CLI process) the oracle missed.
    pub fn cli_verdict(&self) -> Option<String> {
        let missed: Vec<&String> = self
            .unredirected
            .iter()
            .filter(|u| u.contains("cli-"))
            .collect();
        if !missed.is_empty() {
            return Some(format!(
                "CLI started without the oracle: {}",
                missed
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        self.cli
            .is_empty()
            .then(|| "the test started no CLI (nothing ran the Rust CLI)".into())
    }

    /// Red in every lane: a hub start would have kept its data outside the scratch folders.
    pub fn refused_verdict(&self) -> Option<String> {
        (!self.refused.is_empty())
            .then(|| format!("refused to start the hub: {}", self.refused.join("; ")))
    }

    /// Red in every lane (v2 and discover too): the test ran the launch command.
    pub fn launch_verdict(&self) -> Option<String> {
        (!self.launched.is_empty()).then(|| {
            format!(
                "tried to launch the app: {} (the oracle stub ran instead)",
                self.launched.join(", ")
            )
        })
    }
}

/// Reads the preload log (all lines belong to the file being run).
pub fn evidence(log: &str) -> Evidence {
    let mut e = Evidence::default();
    for line in log.lines() {
        let mut it = line.splitn(4, ' ');
        let (kind, _test, a, b) = (it.next(), it.next(), it.next(), it.next());
        match kind {
            Some("hub") => {
                e.start_pids.push(a.unwrap_or("-").to_string());
                e.programs.push(b.unwrap_or("-").to_string());
            }
            Some("answered") => {
                e.answered
                    .push(format!("{} {}", a.unwrap_or("-"), b.unwrap_or("(none)")))
            }
            Some("noanswer") => e.noanswer += 1,
            Some("notequivalent") => {
                e.not_equivalent
                    .push([a, b].into_iter().flatten().collect::<Vec<_>>().join(" "));
            }
            Some("refused") => {
                e.refused
                    .push([a, b].into_iter().flatten().collect::<Vec<_>>().join(" "));
            }
            Some("launch") => {
                e.launched
                    .push([a, b].into_iter().flatten().collect::<Vec<_>>().join(" "));
            }
            Some("unredirected") => {
                e.unredirected
                    .push([a, b].into_iter().flatten().collect::<Vec<_>>().join(" "));
            }
            Some("cli") => e.cli.push(b.unwrap_or("-").to_string()),
            _ => {}
        }
    }
    e
}

/// The manifest's not-equivalent files for `hub` (crate::manifest::NotEquivalent): each one's
/// result says why and never counts green; red and its other notes stay as they are.
pub fn not_equivalent(
    results: &mut [FileResult],
    hub: Hub,
    list: &[crate::manifest::NotEquivalent],
) {
    for r in results.iter_mut() {
        let Some(n) = list
            .iter()
            .find(|n| n.hub == hub.name() && base(&n.path) == r.file)
        else {
            continue;
        };
        let why = format!("not equivalent: {}", n.why);
        r.evidence.not_equivalent.push(n.why.clone());
        r.note = Some(match r.note.take() {
            Some(old) => format!("{why}; {old}"),
            None => why,
        });
        if r.status == Status::Green {
            r.status = Status::Transit;
        }
    }
}

fn base(file: &str) -> &str {
    file.rsplit(['/', '\\']).next().unwrap_or(file)
}

/// Runs one file; `log` is the preload log just for it.
fn run_one(o: &RunOpts, i: usize, file: &str) -> FileResult {
    let name = base(file).to_string();
    let tag = crate::sandbox::tag(i, file);
    let sandbox = match crate::sandbox::Sandbox::new(&o.sandbox_base, &tag) {
        Ok(s) => s,
        Err(e) => {
            return FileResult {
                file: name,
                status: Status::Red,
                passed: 0,
                failed: 0,
                exit: None,
                seconds: 0,
                hub_spawns: 0,
                evidence: Evidence::default(),
                failures: Vec::new(),
                note: Some(e),
            };
        }
    };
    let log = o.log_dir.join(format!("{name}.spawns"));
    let _ = std::fs::remove_file(&log);
    let preload = o.preload.to_string_lossy().replace('\\', "/");
    let mut node_options = std::env::var("NODE_OPTIONS").unwrap_or_default();
    node_options.push_str(&format!(" --require \"{preload}\""));
    let mut cmd = Command::new(&o.node);
    cmd.arg(o.ext.join("test").join("run.js"))
        .arg(o.ext.join(file))
        .current_dir(&o.ext)
        .env("NODE_OPTIONS", node_options.trim())
        .env("FAUSTIAN_ORACLE_LOG", &log)
        // The preload lets a non-Node hub keep its data only under this root or the temp folder,
        // and never in the real home (testing/oracle/preload.js, notScratch).
        .env("FAUSTIAN_ORACLE_ROOT", &sandbox.root)
        .env_remove("FAUSTIAN_ORACLE_TEST")
        .env_remove("HUB_NODE")
        .stdin(Stdio::null());
    match crate::sandbox::real_home() {
        Some(h) => cmd.env("FAUSTIAN_ORACLE_REAL_HOME", h),
        None => cmd.env_remove("FAUSTIAN_ORACLE_REAL_HOME"),
    };
    let stub = o.preload.with_file_name("launch-stub.js");
    sandbox.apply(
        &mut cmd,
        &crate::sandbox::launch_command(&o.node, &stub, &log),
    );
    match &o.cli_bin {
        Some(bin) => cmd.env("FAUSTIAN_ORACLE_CLI", bin),
        None => cmd.env_remove("FAUSTIAN_ORACLE_CLI"),
    };
    match (&o.hub_bin, o.hub) {
        (Some(bin), Hub::Node | Hub::Rust) => {
            cmd.env("FAUSTIAN_ORACLE_HUB", bin)
                .env("FAUSTIAN_ORACLE_HUB_KIND", o.hub.name());
        }
        _ => {
            cmd.env_remove("FAUSTIAN_ORACLE_HUB");
        }
    }
    let started = Instant::now();
    let output = cmd.output();
    let seconds = started.elapsed().as_secs();
    let (out, spawn_err) = match output {
        Ok(out) => (
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
            None,
        ),
        Err(e) => (
            String::new(),
            Some(format!("could not start {}: {e}", o.node)),
        ),
    };
    let _ = std::fs::write(o.log_dir.join(format!("{name}.txt")), &out);
    sandbox.remove();
    let ev = evidence(&std::fs::read_to_string(&log).unwrap_or_default());
    let spawns = ev.spawns();
    let (passed, failed, exit) = parse_summary(&out, &name).unwrap_or((0, 0, None));
    let ok = spawn_err.is_none() && exit == Some(0) && failed == 0 && passed > 0;
    let mut note = spawn_err;
    if note.is_none() && exit.is_none() {
        note = Some("no summary line from test/run.js".into());
    }
    let proof = if o.hub == Hub::V2 {
        ev.launch_verdict()
    } else {
        ev.verdict(&o.expect_build)
    };
    // The CLI lane: the file must have run the Rust CLI (and only it).
    let proof = match (proof, &o.cli_bin) {
        (Some(p), _) => Some(p),
        (None, Some(_)) => ev.cli_verdict(),
        (None, None) => None,
    };
    let redirected = proof.is_none();
    let launched = !ev.launched.is_empty() || !ev.refused.is_empty();
    if let Some(p) = proof {
        note = Some(match note {
            Some(n) => format!("{n}; {p}"),
            None => p,
        });
    }
    let status = match (ok && redirected, o.hub) {
        _ if launched => Status::Red,
        (true, _) => Status::Green,
        (false, Hub::Rust) => Status::Transit,
        // The CLI lane: what the Rust CLI does not do yet is in transit (rfmv8x), not red.
        (false, _) if o.cli_bin.is_some() => Status::Transit,
        (false, _) => Status::Red,
    };
    FileResult {
        file: name,
        status,
        passed,
        failed,
        exit,
        seconds,
        hub_spawns: spawns,
        evidence: ev,
        failures: failures(&out),
        note,
    }
}

/// Runs the files `jobs` at a time; results in the order given.
pub fn run_files(o: &RunOpts, files: &[String]) -> Vec<FileResult> {
    std::fs::create_dir_all(&o.log_dir).ok();
    let queue = Arc::new(Mutex::new(
        files.iter().cloned().enumerate().collect::<Vec<_>>(),
    ));
    let results = Arc::new(Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..o.jobs.max(1) {
            let queue = Arc::clone(&queue);
            let results = Arc::clone(&results);
            s.spawn(move || {
                loop {
                    let next = queue.lock().unwrap().pop();
                    let Some((i, f)) = next else { break };
                    let r = run_one(o, i, &f);
                    eprintln!(
                        "oracle: {:<28} {:?} {} passed, {} failed, {}s; hub starts {}, answered {:?}, no answer {}, unredirected {}{}",
                        r.file,
                        r.status,
                        r.passed,
                        r.failed,
                        r.seconds,
                        r.hub_spawns,
                        r.evidence.builds(),
                        r.evidence.noanswer,
                        r.evidence.unredirected.len(),
                        r.note.as_deref().map(|n| format!(" ({n})")).unwrap_or_default()
                    );
                    results.lock().unwrap().push((i, r));
                }
            });
        }
    });
    let _ = std::fs::remove_dir_all(&o.sandbox_base);
    let mut v = Arc::try_unwrap(results).unwrap().into_inner().unwrap();
    v.sort_by_key(|(i, _)| *i);
    v.into_iter().map(|(_, r)| r).collect()
}

/// Every `*.test.js` v2's runner would run on this platform by default (no `-live`).
pub fn all_v2_tests(ext: &Path) -> Result<Vec<String>, String> {
    let dir = ext.join("test");
    let mut v: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".test.js") && !n.contains("-live"))
        .filter(|n| !(cfg!(windows) && n == "snap.test.js"))
        .map(|n| format!("test/{n}"))
        .collect();
    v.sort();
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(file: &str, status: Status) -> FileResult {
        FileResult {
            file: file.into(),
            status,
            passed: 3,
            failed: 0,
            exit: Some(0),
            seconds: 1,
            hub_spawns: 1,
            evidence: Evidence::default(),
            failures: Vec::new(),
            note: None,
        }
    }

    /// A file the manifest names not equivalent for the rust hub never counts green there, and
    /// says why; the same file on another hub, and other files, are left as they were.
    #[test]
    fn a_not_equivalent_file_is_never_green_for_its_hub() {
        let list = vec![crate::manifest::NotEquivalent {
            path: "test/link-hub.test.js".into(),
            hub: "rust".into(),
            why: "v2's window protocol".into(),
        }];
        let mut rust = vec![
            result("link-hub.test.js", Status::Green),
            result("cli.test.js", Status::Green),
        ];
        not_equivalent(&mut rust, Hub::Rust, &list);
        assert_eq!(rust[0].status, Status::Transit);
        assert_eq!(
            rust[0].note.as_deref(),
            Some("not equivalent: v2's window protocol")
        );
        assert_eq!(rust[0].evidence.not_equivalent, ["v2's window protocol"]);
        assert_eq!(
            (rust[1].status, rust[1].note.as_deref()),
            (Status::Green, None)
        );
        let mut node = vec![result("link-hub.test.js", Status::Green)];
        not_equivalent(&mut node, Hub::Node, &list);
        assert_eq!(
            (node[0].status, node[0].note.as_deref()),
            (Status::Green, None)
        );
        let mut red = vec![result("link-hub.test.js", Status::Red)];
        red[0].note = Some("no summary line".into());
        not_equivalent(&mut red, Hub::Rust, &list);
        assert_eq!(red[0].status, Status::Red);
        assert_eq!(
            red[0].note.as_deref(),
            Some("not equivalent: v2's window protocol; no summary line")
        );
    }

    #[test]
    fn reads_the_runner_summary() {
        let out = "=== link-hub.test.js\nPASS a\nFAIL b went wrong\n\n=== summary\nFAIL link-hub.test.js: 40 passed, 1 failed, exit 1, 12s\n";
        assert_eq!(
            parse_summary(out, "link-hub.test.js"),
            Some((40, 1, Some(1)))
        );
        assert_eq!(failures(out), vec!["b went wrong".to_string()]);
        let ok = "\n=== summary\nok   x.test.js: 3 passed, 0 failed, exit 0, 1s\n";
        assert_eq!(parse_summary(ok, "x.test.js"), Some((3, 0, Some(0))));
        assert_eq!(parse_summary("no summary", "x.test.js"), None);
    }

    #[test]
    fn reads_the_evidence() {
        let log = "hub a.test.js 10 /bin/faustiand\nhub a.test.js 11 /bin/faustiand\nanswered a.test.js 10 node-sea\nanswered a.test.js 10 node-sea\n";
        let e = evidence(log);
        assert_eq!(e.spawns(), 2);
        assert_eq!(e.builds(), vec!["node-sea", "node-sea"]);
        assert_eq!(e.verdict("node-sea"), None);
    }

    #[test]
    fn any_unredirected_start_is_red() {
        let e = evidence(
            "hub a.test.js 10 /bin/faustiand\nanswered a.test.js 10 node-sea\nunredirected a.test.js exec\n",
        );
        assert!(e.verdict("node-sea").unwrap().contains("exec"));
    }

    #[test]
    fn a_hub_option_this_hub_cannot_honour_is_not_green() {
        let e = evidence(
            "hub a.test.js 10 /bin/r\nanswered a.test.js 10 rust\nnotequivalent a.test.js NODE_OPTIONS=--require \"/x/clock-behind.js\"\n",
        );
        assert!(e.verdict("rust").unwrap().starts_with("not equivalent"));
    }

    #[test]
    fn a_wrong_or_missing_build_is_red() {
        let stranger = evidence("hub a.test.js 10 /bin/x\nanswered a.test.js 99 node-sea\n");
        assert!(
            stranger
                .verdict("node-sea")
                .unwrap()
                .contains("not a hub the oracle started")
        );
        let wrong = evidence("hub a.test.js 10 /bin/x\nanswered a.test.js 10 v2\n");
        assert!(wrong.verdict("node-sea").unwrap().contains("\"v2\""));
        let none = evidence("hub a.test.js 10 /bin/x\nanswered a.test.js 10 (none)\n");
        assert!(none.verdict("node-sea").is_some());
        let silent = evidence("hub a.test.js 10 /bin/x\n");
        assert!(silent.verdict("node-sea").is_some());
        let partly = evidence(
            "hub a.test.js 10 /bin/x\nhub a.test.js 11 /bin/x\nanswered a.test.js 10 node-sea\nnoanswer a.test.js 11\n",
        );
        assert!(partly.verdict("node-sea").is_some());
        assert!(evidence("").verdict("node-sea").is_some());
    }
}
