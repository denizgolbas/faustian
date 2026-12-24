//! Runs v2 test files through v2's own runner (`node test/run.js <file>`), unchanged, with the
//! oracle preload switching the hub they start, and reads the runner's summary.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
    /// Hub processes the test started, as the preload saw them. A hub test that started none of
    /// the chosen hub did not test it, so that is red too.
    pub hub_spawns: u32,
    /// The runner's FAIL lines (check names), at most 20.
    pub failures: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

pub struct RunOpts {
    pub hub: Hub,
    pub hub_bin: Option<PathBuf>,
    pub ext: PathBuf,
    pub preload: PathBuf,
    pub node: String,
    pub jobs: usize,
    pub log_dir: PathBuf,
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

/// Counts hub spawns per test file from the preload log (`hub <test> <program>`).
pub fn spawns_by_test(log: &str) -> BTreeMap<String, u32> {
    let mut m = BTreeMap::new();
    for line in log.lines() {
        let mut it = line.splitn(3, ' ');
        if it.next() == Some("hub")
            && let Some(test) = it.next()
        {
            *m.entry(test.to_string()).or_default() += 1;
        }
    }
    m
}

fn base(file: &str) -> &str {
    file.rsplit(['/', '\\']).next().unwrap_or(file)
}

/// Runs one file; `log` is the preload log just for it.
fn run_one(o: &RunOpts, file: &str) -> FileResult {
    let name = base(file).to_string();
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
        .env_remove("FAUSTIAN_ORACLE_TEST")
        .env_remove("HUB_NODE")
        .stdin(Stdio::null());
    match (&o.hub_bin, o.hub) {
        (Some(bin), Hub::Node | Hub::Rust) => {
            cmd.env("FAUSTIAN_ORACLE_HUB", bin);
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
    let spawns = std::fs::read_to_string(&log)
        .map(|t| spawns_by_test(&t).values().sum())
        .unwrap_or(0);
    let (passed, failed, exit) = parse_summary(&out, &name).unwrap_or((0, 0, None));
    let ok = spawn_err.is_none() && exit == Some(0) && failed == 0 && passed > 0;
    let mut note = spawn_err;
    if note.is_none() && exit.is_none() {
        note = Some("no summary line from test/run.js".into());
    }
    let redirected = o.hub == Hub::V2 || spawns > 0;
    if ok && !redirected {
        note = Some("the test started no hub of the chosen kind".into());
    }
    let status = match (ok && redirected, o.hub) {
        (true, _) => Status::Green,
        (false, Hub::Rust) => Status::Transit,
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
                    let r = run_one(o, &f);
                    eprintln!(
                        "oracle: {:<28} {:?} {} passed, {} failed, {}s",
                        r.file, r.status, r.passed, r.failed, r.seconds
                    );
                    results.lock().unwrap().push((i, r));
                }
            });
        }
    });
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
    fn counts_spawns_per_test() {
        let log =
            "hub a.test.js /bin/faustiand\nhub a.test.js /bin/faustiand\nhub b.test.js node\n";
        let m = spawns_by_test(log);
        assert_eq!(m["a.test.js"], 2);
        assert_eq!(m["b.test.js"], 1);
    }
}
