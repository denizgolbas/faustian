//! CLI-1.19: the golden cases (plan/11 §13). `tests/golden/*.trycmd` run the built `faustian`
//! against the fake hub (`tests/golden/hub/*.jsonl`, recorded frames) with a temp data root;
//! stdout and stderr must be what the file says (`TRYCMD=overwrite cargo test -p faustian-cli
//! --test golden` writes them again after a deliberate change). Then every JSON line the cases
//! expect from a `--json` command must be valid against `schema/cli-output.v1.json`.

mod support;

use faustian_fakehub::{FakeHub, Script, temp_address};
use serde_json::Value;
use std::path::Path;

/// What the CLI reads from the environment: none of the caller's reaches a case.
const OWN_ENV: &[&str] = &[
    "FAUSTIAN_JSON",
    "FAUSTIAN_JSON_VERSION",
    "FAUSTIAN_MACHINE",
    "FAUSTIAN_HOST",
    "FAUSTIAN_HOME",
    "FAUSTIAN_SOCKET",
    "FAUSTIAN_TIMEOUT",
    "FAUSTIAN_LAUNCH",
    "FAUSTIAN_NO_START",
    "FAUSTIAN_CHAT",
    "FAUSTIAN_CHAT_TOKEN",
    "FAUSTIAN_TOKEN",
    "FAUSTIAN_MCP_TOKEN",
    "FAUSTIAN_LOG",
    "NO_COLOR",
];

#[test]
fn golden_cases() {
    for v in OWN_ENV {
        // SAFETY: this test binary has this one test; nothing else reads the environment
        // while it is changed, before any case starts.
        unsafe { std::env::remove_var(v) };
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("R");
    let script = Script::load_dir(Path::new("tests/golden/hub")).unwrap();
    let hub = FakeHub::start(script, temp_address(dir.path())).unwrap();
    let t = trycmd::TestCases::new();
    t.register_bin(
        "faustian",
        Path::new(env!("CARGO_BIN_EXE_faustian")).to_path_buf(),
    )
    .env("FAUSTIAN_SOCKET", hub.address())
    .env("FAUSTIAN_HOME", root.display().to_string())
    .env("HOME", dir.path().display().to_string())
    .env("USERPROFILE", dir.path().display().to_string())
    .timeout(std::time::Duration::from_secs(30))
    .case("tests/golden/*.trycmd");
    t.insert_var("[DATA]", root.display().to_string()).unwrap();
    t.run();
    drop(t);
    let calls = hub.calls();
    assert!(!calls.is_empty(), "the cases reached the fake hub");
    // `-m box` (and FAUSTIAN_MACHINE) routes a call: its args name the machine.
    assert!(
        calls
            .iter()
            .any(|c| c["op"] == "hub.status" && c["args"]["machine"] == "box"),
        "no hub.status for machine box among {calls:?}"
    );
}

/// One command of a `.trycmd` file and the output it expects.
struct Step {
    file: String,
    command: String,
    output: String,
}

fn steps() -> Vec<Step> {
    let mut out = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir("tests/golden")
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "trycmd"))
        .collect();
    files.sort();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
        let mut cur: Option<Step> = None;
        let mut in_block = false;
        for line in text.lines() {
            if line.starts_with("```") {
                in_block = !in_block;
                if let Some(s) = cur.take() {
                    out.push(s);
                }
                continue;
            }
            if !in_block {
                continue;
            }
            if let Some(cmd) = line.strip_prefix("$ ") {
                if let Some(s) = cur.take() {
                    out.push(s);
                }
                cur = Some(Step {
                    file: f.display().to_string(),
                    command: cmd.to_string(),
                    output: String::new(),
                });
            } else if let Some(s) = cur.as_mut()
                && !line.starts_with("? ")
                && !line.is_empty()
            {
                s.output.push_str(line);
                s.output.push('\n');
            }
        }
    }
    out
}

#[test]
fn there_are_at_least_150_cases() {
    let n = steps().len();
    assert!(n >= 150, "{n} golden cases; CLI-1.19 asks for at least 150");
}

/// Every line a `--json` case prints is one document of the schema (an error included: with
/// `--json` it is on stdout too), and nothing goes to stderr. The commands run again here, for
/// their real bytes: trycmd's files have path separators normalized (`\"` reads `/"` there).
#[test]
fn every_json_output_is_valid() {
    let schema: Value =
        serde_json::from_str(&std::fs::read_to_string("../../schema/cli-output.v1.json").unwrap())
            .unwrap();
    let v = support::schema::Validator::new(&schema);
    let dir = tempfile::tempdir().unwrap();
    let script = Script::load_dir(Path::new("tests/golden/hub")).unwrap();
    let hub = FakeHub::start(script, temp_address(dir.path())).unwrap();
    let mut checked = 0;
    for s in steps()
        .iter()
        .filter(|s| s.command.split_whitespace().any(|w| w == "--json"))
    {
        let argv = split(&s.command);
        assert_eq!(argv[0], "faustian", "{}", s.command);
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_faustian"));
        c.args(&argv[1..]);
        for k in OWN_ENV {
            c.env_remove(k);
        }
        let out = c
            .env("FAUSTIAN_SOCKET", hub.address())
            .env("FAUSTIAN_HOME", dir.path().join("R"))
            .env("HOME", dir.path())
            .env("USERPROFILE", dir.path())
            .output()
            .unwrap();
        let (stdout, stderr) = (
            String::from_utf8(out.stdout).unwrap(),
            String::from_utf8_lossy(&out.stderr),
        );
        assert_eq!(
            stderr, "",
            "{}: `{}` wrote to stderr with --json",
            s.file, s.command
        );
        assert!(
            !stdout.trim().is_empty(),
            "{}: `{}` prints nothing",
            s.file,
            s.command
        );
        for line in stdout.lines() {
            let doc: Value = serde_json::from_str(line).unwrap_or_else(|e| {
                panic!(
                    "{}: `{}` printed a line that is not JSON ({e}): {line}",
                    s.file, s.command
                )
            });
            let errors = v.errors(&doc);
            assert!(
                errors.is_empty(),
                "{}: `{}`: {errors:?}\n{line}",
                s.file,
                s.command
            );
            // The exit code is the document's own.
            if doc["type"] == "error" {
                assert_eq!(
                    Some(doc["error"]["exit"].as_i64().unwrap() as i32),
                    out.status.code(),
                    "{}",
                    s.command
                );
            }
            checked += 1;
        }
    }
    assert!(checked >= 100, "only {checked} JSON documents checked");
}

/// A `.trycmd` command's words (single quotes only, as the files write them).
fn split(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut quoted, mut any) = (false, false);
    for ch in cmd.chars() {
        match ch {
            '\'' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}
