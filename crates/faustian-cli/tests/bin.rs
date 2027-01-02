//! The built `faustian`: the environment variables of plan/11 §3.2, and a reader that closes
//! the pipe early (`faustian … | head -1`). Each run has a temp home; every FAUSTIAN_* of the
//! test's own environment is removed.

use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

const VARS: &[&str] = &[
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

fn cmd(home: &std::path::Path, args: &[&str], env: &[(&str, &str)]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_faustian"));
    c.args(args).env("HOME", home).env("USERPROFILE", home);
    for v in VARS {
        c.env_remove(v);
    }
    // Every run has a temp data root; a test's own FAUSTIAN_HOME below replaces it.
    c.env("FAUSTIAN_HOME", home.join("R"));
    for (k, v) in env {
        c.env(k, v);
    }
    c
}

fn run(args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let out = cmd(dir.path(), args, env).output().unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn doc(s: &str) -> Value {
    serde_json::from_str(s.trim()).unwrap_or_else(|e| panic!("{e}: {s}"))
}

#[test]
fn faustian_json_and_its_version() {
    let (code, out, _) = run(&["version"], &[("FAUSTIAN_JSON", "1")]);
    assert_eq!((code, doc(&out)["type"].as_str()), (0, Some("version")));
    for off in ["0", "false", "no", "off"] {
        let (_, out, _) = run(&["version"], &[("FAUSTIAN_JSON", off)]);
        // Text: the version line (the number first, as v2's), not a document.
        assert!(
            !out.starts_with('{') && out.contains(" (faustian, protocol "),
            "{off}: {out}"
        );
    }
    let (code, out, _) = run(&["version", "--json"], &[("FAUSTIAN_JSON_VERSION", "1")]);
    assert_eq!((code, doc(&out)["v"].as_u64()), (0, Some(1)));
    let (code, out, _) = run(&["version", "--json"], &[("FAUSTIAN_JSON_VERSION", "2")]);
    assert_eq!(
        (code, doc(&out)["error"]["code"].as_str()),
        (2, Some("usage"))
    );
}

#[test]
fn faustian_home_names_the_data_root() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("elsewhere");
    let out = cmd(
        dir.path(),
        &["hub", "status", "--json"],
        &[("FAUSTIAN_HOME", root.to_str().unwrap())],
    )
    .output()
    .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let v = doc(std::str::from_utf8(&out.stdout).unwrap());
    assert_eq!(v["root"], root.display().to_string());
    // --home wins over it.
    let flag = dir.path().join("flag");
    let out = cmd(
        dir.path(),
        &["--home", flag.to_str().unwrap(), "hub", "status", "--json"],
        &[("FAUSTIAN_HOME", root.to_str().unwrap())],
    )
    .output()
    .unwrap();
    assert_eq!(
        doc(std::str::from_utf8(&out.stdout).unwrap())["root"],
        flag.display().to_string()
    );
}

#[test]
fn where_the_hub_is_comes_from_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    // (Windows: a pipe name no hub has.)
    let sock: std::path::PathBuf = if cfg!(windows) {
        format!(r"\\.\pipe\faustian-cli-test-none-{}", std::process::id()).into()
    } else {
        dir.path().join("none.sock")
    };
    // No hub there: not running, exit 3.
    let out = cmd(
        dir.path(),
        &["status", "--json"],
        &[("FAUSTIAN_SOCKET", sock.to_str().unwrap())],
    )
    .output()
    .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let (code, out, _) = run(&["status", "--json"], &[("FAUSTIAN_HOST", "tcp://box")]);
    assert_eq!(
        (code, doc(&out)["error"]["code"].as_str()),
        (2, Some("usage"))
    );
    let (code, out, _) = run(
        &["call", "whoami", "--json"],
        &[("FAUSTIAN_MACHINE", "box")],
    );
    assert_eq!(
        (code, doc(&out)["error"]["code"].as_str()),
        (2, Some("usage"))
    );
    let (code, _, _) = run(&["status", "--json"], &[("FAUSTIAN_TIMEOUT", "soon")]);
    assert_eq!(code, 2);
    for (k, v) in [
        ("FAUSTIAN_LAUNCH", "1"),
        ("FAUSTIAN_NO_START", "1"),
        ("FAUSTIAN_LOG", "debug"),
    ] {
        let (code, _, err) = run(&["version"], &[(k, v)]);
        assert_eq!(code, 0, "{k}: {err}");
    }
}

#[test]
fn no_color_in_the_environment() {
    // Colour is asked for with --color; NO_COLOR does not win over the flag, --no-color does.
    let (_, out, _) = run(&["--color", "help"], &[]);
    assert!(out.contains('\u{1b}'));
    let (_, out, _) = run(&["help"], &[("NO_COLOR", "1")]);
    assert!(!out.contains('\u{1b}'));
    let (_, out, _) = run(&["--color", "--no-color", "help"], &[]);
    assert!(!out.contains('\u{1b}'));
}

/// `faustian schema --ops | head -1`: the reader takes a line and goes; the writer ends with 0
/// and says nothing.
#[test]
fn a_reader_that_stops_early_leaves_exit_0() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = cmd(dir.path(), &["schema", "--ops"], &[])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut first)
        .unwrap();
    assert_eq!(first, "{\n");
    // (The reader is dropped: the rest of ops.json, far more than a pipe holds, meets a
    // closed pipe.)
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
}

#[cfg(unix)]
#[test]
fn head_1_in_a_shell() {
    let dir = tempfile::tempdir().unwrap();
    let sh = Command::new("sh")
        .arg("-c")
        .arg(r#"{ "$0" schema --ops; echo "exit=$?" >&2; } | head -1"#)
        .arg(env!("CARGO_BIN_EXE_faustian"))
        .env("HOME", dir.path())
        .env("FAUSTIAN_HOME", dir.path().join("R"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&sh.stdout), "{\n");
    assert_eq!(String::from_utf8_lossy(&sh.stderr), "exit=0\n");
}

/// The help names each variable, never the value the caller has in it.
#[test]
fn help_names_variables_never_their_values() {
    let (code, out, _) = run(
        &["--help"],
        &[
            ("FAUSTIAN_HOST", "ssh://someone@private-box"),
            ("FAUSTIAN_TIMEOUT", "77"),
        ],
    );
    assert_eq!(code, 0);
    assert!(out.contains("[env: FAUSTIAN_HOST]"), "{out}");
    assert!(!out.contains("private-box") && !out.contains("77"), "{out}");
}
