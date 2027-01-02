//! CLI-1.2/1.3 end to end, in this process: argv in, stdout/stderr/exit out. Every run names a
//! temp data root (`--home`); nothing of who runs the test is read.

use faustian_cli::run_io;
use serde_json::Value;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);
impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Buf {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

/// A stdout the reader closed after `room` bytes (`| head -c room`).
struct Closes {
    room: usize,
}
impl Write for Closes {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.room == 0 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let n = b.len().min(self.room);
        self.room -= n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Run {
    code: i32,
    out: String,
    err: String,
}

impl Run {
    fn json(&self) -> Value {
        assert_eq!(self.out.lines().count(), 1, "one line: {}", self.out);
        serde_json::from_str(self.out.trim()).unwrap()
    }
}

fn run_env(args: &[&str], env: &[(&str, &str)], tty: bool) -> Run {
    faustian_cli::ctx::forbid_default_root();
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("R");
    let mut argv = vec![
        "faustian".to_string(),
        "--home".into(),
        home.display().to_string(),
    ];
    argv.extend(args.iter().map(|s| s.to_string()));
    let env: Vec<(String, String)> = env
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let lookup = move |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    let (o, e) = (Buf::default(), Buf::default());
    let code = run_io(argv, &lookup, tty, Box::new(o.clone()), Box::new(e.clone()));
    Run {
        code,
        out: o.text(),
        err: e.text(),
    }
}

fn run(args: &[&str]) -> Run {
    run_env(args, &[], false)
}

#[test]
fn status_with_no_hub_is_a_document_and_exit_3() {
    let r = run(&["status", "--json"]);
    assert_eq!(r.code, 3);
    assert_eq!(
        r.json(),
        serde_json::json!({"v": 1, "type": "status", "ok": true, "running": false})
    );
    let r = run(&["status"]);
    assert_eq!((r.code, r.out.as_str()), (3, "Faustian is not running.\n"));
}

#[test]
fn hub_status_keeps_its_document() {
    let r = run(&["hub", "status", "--json"]);
    assert_eq!(r.code, 3);
    let v = r.json();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(&keys[..5], ["v", "type", "ok", "running", "state"]);
    assert_eq!(
        (v["type"].as_str(), v["state"].as_str()),
        (Some("hub.status"), Some("stopped"))
    );
}

#[test]
fn version_answers_without_a_hub() {
    let r = run(&["version", "--json"]);
    assert_eq!(r.code, 0);
    let v = r.json();
    assert_eq!(v["type"], "version");
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["protocol"], faustian_proto::PROTOCOL);
    assert_eq!(v["schema"], 1);
    assert_eq!(v["hub"]["running"], false);
    for args in [&["--version"][..], &["-v"]] {
        faustian_cli::ctx::forbid_default_root();
        let mut argv = vec!["faustian".to_string()];
        argv.extend(args.iter().map(|s| s.to_string()));
        let o = Buf::default();
        let code = run_io(
            argv,
            &|_| None,
            false,
            Box::new(o.clone()),
            Box::new(io::sink()),
        );
        assert_eq!(code, 0);
        // The number first, as v2's `--version` (scripts match `^\d+\.\d+`).
        assert!(
            o.text()
                .starts_with(&format!("{} (faustian, ", env!("CARGO_PKG_VERSION"))),
            "{}",
            o.text()
        );
    }
}

#[test]
fn help_json_is_the_whole_tree() {
    let r = run(&["help", "--json"]);
    assert_eq!(r.code, 0);
    let v = r.json();
    let cmds = v["commands"].as_array().unwrap();
    assert_eq!(cmds.len(), faustian_cli::spec::COMMANDS.len());
    // v2's fields for each command, and its exit table.
    for c in cmds {
        for k in ["name", "usage", "about", "options"] {
            assert!(!c[k].is_null(), "{k} of {c}");
        }
    }
    let send = cmds.iter().find(|c| c["name"] == "chat send").unwrap();
    assert!(
        send["usage"]
            .as_str()
            .unwrap()
            .starts_with("faustian chat send <chat> <text> [--stdin]")
    );
    assert_eq!(send["v2"], serde_json::json!(["send"]));
    assert!(
        send["options"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["flag"] == "--on-permission" && o["type"] == "enum")
    );
    let on: Vec<&str> = cmds
        .iter()
        .filter(|c| c["implemented"] == true)
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        on,
        [
            "status",
            "call",
            "schema",
            "version",
            "help",
            "completion",
            "__complete",
            "chat list",
            "chat show",
            "perm list",
            "account list",
            "project list",
            "mcp clients list",
            "mcp clients add",
            "mcp clients remove",
            "mcp clients grants",
            "hub status",
            "ui keymap check"
        ]
    );
    assert_eq!(v["exitCodes"]["130"], "interrupted (Ctrl+C) during a wait");
    assert!(
        v["globals"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["env"] == "FAUSTIAN_HOST")
    );

    let r = run(&["help", "chat", "--json"]);
    let v = r.json();
    assert!(
        v["commands"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["name"].as_str().unwrap().starts_with("chat "))
    );
    assert_eq!(v["nouns"].as_array().unwrap().len(), 1);
}

#[test]
fn help_text_for_the_root_a_noun_and_a_command() {
    for args in [
        &[][..],
        &["help"],
        &["--help"],
        &["help", "chat"],
        &["chat", "--help"],
        &["plan"],
    ] {
        let r = run(args);
        assert_eq!(r.code, 0, "{args:?}: {}", r.err);
        assert!(r.out.contains("Usage: faustian"), "{args:?}: {}", r.out);
    }
    let r = run(&["help", "--all"]);
    assert!(r.out.contains("faustian chat send"));
    let r = run(&["help", "--agents"]);
    assert!(r.out.contains("Exit codes"));
    let r = run(&["help", "nope"]);
    assert_eq!(r.code, 2);
}

#[test]
fn a_usage_error_is_a_document_on_stdout_with_json() {
    let r = run(&["--json", "chat", "lisst"]);
    assert_eq!(r.code, 2);
    let v = r.json();
    assert_eq!(
        (v["type"].as_str(), v["ok"].as_bool()),
        (Some("error"), Some(false))
    );
    assert_eq!(v["error"]["code"], "usage");
    assert_eq!(v["error"]["exit"], 2);
    assert_eq!(r.err, "");

    let r = run(&["call", "--json"]);
    assert_eq!(
        r.json()["error"]["message"],
        "the following required arguments were not provided: <OP>"
    );

    let r = run_env(&["chat", "lisst"], &[("FAUSTIAN_JSON", "1")], false);
    assert_eq!(r.json()["error"]["code"], "usage");

    let r = run(&["chat", "lisst"]);
    assert_eq!((r.code, r.out.as_str()), (2, ""));
    assert!(r.err.starts_with("error: "), "{}", r.err);
}

#[test]
fn a_command_not_in_this_build_says_not_available() {
    let r = run(&["job", "list", "--json"]);
    assert_eq!(r.code, 1);
    assert_eq!(r.json()["error"]["code"], "not-available");
    // v2's words and a noun alone reach the same command.
    for args in [&["jobs"][..], &["job"]] {
        let r = run(args);
        assert_eq!(r.code, 1);
        assert_eq!(
            r.err,
            "faustian: `faustian job list` is not in this build yet\n"
        );
    }
    // An unknown first word opens the app (v2's dispatch rule).
    let r = run(&["./src"]);
    assert_eq!(
        r.err,
        "faustian: `faustian open` is not in this build yet\n"
    );
}

#[test]
fn machine_is_refused_for_an_op_that_stays_here() {
    let r = run(&["-m", "box", "call", "whoami", "--json"]);
    assert_eq!(r.code, 2);
    assert!(
        r.json()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("whoami")
    );
}

#[test]
fn call_reads_args_and_needs_a_hub() {
    let r = run(&["call", "hub.status", "--args", "[1]", "--json"]);
    assert_eq!(
        (r.code, r.json()["error"]["code"].as_str()),
        (2, Some("usage"))
    );
    let r = run(&["call", "hub.status", "--args", "{", "--json"]);
    assert_eq!(r.code, 2);
    let r = run(&["call", "hub.status", "--json"]);
    assert_eq!(
        (r.code, r.json()["error"]["code"].as_str()),
        (3, Some("not-running"))
    );
}

#[test]
fn schema_prints_the_checked_in_file() {
    let r = run(&["schema"]);
    assert_eq!(r.out, faustian_cli::docs::cli_output_schema_text());
    let r = run(&["schema", "--json"]);
    let v = r.json();
    assert_eq!(
        (v["type"].as_str(), v["name"].as_str()),
        (Some("schema"), Some("cli-output"))
    );
    for (flag, key) in [
        ("--ops", "ops"),
        ("--items", "$defs"),
        ("--events", "$defs"),
    ] {
        let r = run(&["schema", flag]);
        let v: Value = serde_json::from_str(&r.out).unwrap();
        assert!(!v[key].is_null(), "{flag}");
    }
    for name in [&["hub", "status"][..], &["hub.status"]] {
        let mut args = vec!["schema"];
        args.extend(name);
        let v: Value = serde_json::from_str(&run(&args).out).unwrap();
        assert_eq!(v["$ref"], "#/$defs/hub.status");
    }
    assert_eq!(run(&["schema", "job", "list"]).code, 1);
    assert_eq!(run(&["schema", "--ops", "--items"]).code, 2);
}

#[test]
fn no_color_turns_colour_off_on_a_terminal() {
    let esc = |r: &Run| r.out.contains('\u{1b}');
    assert!(
        esc(&run_env(&["help"], &[], true)),
        "a terminal gets colour"
    );
    assert!(!esc(&run_env(&["help"], &[("NO_COLOR", "1")], true)));
    assert!(!esc(&run_env(&["--no-color", "help"], &[], true)));
    assert!(!esc(&run_env(&["help"], &[], false)), "a pipe gets none");
    assert!(esc(&run_env(&["--color", "help"], &[], false)));
    // A JSON document never has any.
    assert!(!esc(&run_env(&["--color", "version", "--json"], &[], true)));
}

#[test]
fn a_closed_stdout_ends_with_exit_0() {
    for args in [
        &["schema", "--ops"][..],
        &["help", "--json"],
        &["help", "--all"],
        &["help"],
        &["version", "--json"],
    ] {
        for room in [0, 10] {
            faustian_cli::ctx::forbid_default_root();
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path().join("R").display().to_string();
            let mut argv = vec!["faustian".to_string(), "--home".into(), home];
            argv.extend(args.iter().map(|s| s.to_string()));
            let e = Buf::default();
            let code = run_io(
                argv,
                &|_| None,
                false,
                Box::new(Closes { room }),
                Box::new(e.clone()),
            );
            assert_eq!((code, e.text()), (0, String::new()), "{args:?} {room}");
        }
    }
}

/// The guard every test here runs under: a command that would reach the default data root (the
/// user's real one) panics, so a test that forgot its temp root fails instead of reading it.
#[test]
fn a_test_without_its_own_root_fails() {
    faustian_cli::ctx::forbid_default_root();
    for args in [&["hub", "status"][..], &["version"], &["status"]] {
        let mut argv = vec!["faustian".to_string()];
        argv.extend(args.iter().map(|s| s.to_string()));
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_io(
                argv,
                &|_| None,
                false,
                Box::new(io::sink()),
                Box::new(io::sink()),
            )
        }));
        let why = ran.expect_err("the default root was used");
        let why = why
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| why.downcast_ref::<&str>().copied())
            .unwrap_or("");
        assert!(why.contains("default data root"), "{args:?}: {why}");
    }
    // FAUSTIAN_HOME given by the environment is a root of its own.
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("R").display().to_string();
    let env = move |k: &str| (k == "FAUSTIAN_HOME").then(|| home.clone());
    let o = Buf::default();
    let code = run_io(
        vec![
            "faustian".into(),
            "hub".into(),
            "status".into(),
            "--json".into(),
        ],
        &env,
        false,
        Box::new(o.clone()),
        Box::new(io::sink()),
    );
    assert_eq!(code, 3);
    let v: Value = serde_json::from_str(o.text().trim()).unwrap();
    assert_eq!(v["root"], dir.path().join("R").display().to_string());
}

/// Usage and help name `faustian`, whatever argv[0] is (`faustian.exe` on Windows, a path).
#[test]
fn usage_names_faustian_whatever_argv0_is() {
    faustian_cli::ctx::forbid_default_root();
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("R").display().to_string();
    for argv0 in [
        r"C:\Program Files\Faustian\faustian.exe",
        "/opt/x/renamed-copy",
    ] {
        for (args, want) in [
            (vec!["status", "--nope"], "Usage: faustian status [OPTIONS]"),
            (vec!["help"], "Usage: faustian [OPTIONS] [COMMAND]"),
        ] {
            let mut argv = vec![argv0.to_string(), "--home".into(), home.clone()];
            argv.extend(args.iter().map(|s| s.to_string()));
            let (o, e) = (Buf::default(), Buf::default());
            let lookup = |_: &str| None;
            run_io(
                argv,
                &lookup,
                false,
                Box::new(o.clone()),
                Box::new(e.clone()),
            );
            let all = o.text() + &e.text();
            assert!(all.contains(want), "{argv0} {args:?}: {all}");
            assert!(
                !all.contains(".exe") && !all.contains("renamed-copy"),
                "{argv0}: {all}"
            );
        }
    }
}
