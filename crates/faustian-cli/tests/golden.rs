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
    t.register_bin("faustian", Path::new(env!("CARGO_BIN_EXE_faustian")).to_path_buf())
        .env("FAUSTIAN_SOCKET", hub.address())
        .env("FAUSTIAN_HOME", root.display().to_string())
        .env("HOME", dir.path().display().to_string())
        .env("USERPROFILE", dir.path().display().to_string())
        .timeout(std::time::Duration::from_secs(30))
        .case("tests/golden/*.trycmd");
    t.insert_var("[DATA]", root.display().to_string()).unwrap();
    t.run();
    drop(t);
    assert!(!hub.calls().is_empty(), "the cases reached the fake hub");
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
/// `--json` it is on stdout too, and nothing else is printed).
#[test]
fn every_json_output_is_valid() {
    let schema: Value =
        serde_json::from_str(&std::fs::read_to_string("../../schema/cli-output.v1.json").unwrap())
            .unwrap();
    let v = support::schema::Validator::new(&schema);
    let mut checked = 0;
    for s in steps().iter().filter(|s| s.command.split_whitespace().any(|w| w == "--json")) {
        assert!(!s.output.trim().is_empty(), "{}: `{}` prints nothing", s.file, s.command);
        // (A JSON document is never an empty line; trycmd keeps one before the fence.)
        for line in s.output.lines() {
            let doc: Value = serde_json::from_str(line).unwrap_or_else(|e| {
                panic!("{}: `{}` printed a line that is not JSON ({e}): {line}", s.file, s.command)
            });
            let errors = v.errors(&doc);
            assert!(errors.is_empty(), "{}: `{}`: {errors:?}\n{line}", s.file, s.command);
            checked += 1;
        }
    }
    assert!(checked >= 100, "only {checked} JSON documents checked");
}
