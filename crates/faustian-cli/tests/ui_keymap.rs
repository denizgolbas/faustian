//! 00fyzh, UI-1.11: `faustian ui keymap check [file] --json`. Runs the built `faustian` against
//! a temp data root (`--home`), never the real one; the app and the hub need not run.

use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn check(home: &Path, extra: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_faustian"))
        .args(["ui", "keymap", "check", "--home"])
        .arg(home)
        .args(extra)
        .env_remove("FAUSTIAN_HOME")
        // (A home of the test's own: nothing of who runs it is looked at.)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .output()
        .unwrap();
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

fn json(home: &Path, extra: &[&str]) -> (i32, Value) {
    let mut args = extra.to_vec();
    args.push("--json");
    let (code, out) = check(home, &args);
    let doc: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(doc["v"], 1);
    assert_eq!(doc["type"], "ui.keymap.check");
    assert_eq!(doc["ok"], true, "a report is a document, clean or not");
    (code, doc)
}

#[test]
fn no_keymap_json_checks_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let (code, doc) = json(dir.path(), &[]);
    assert_eq!(code, 0, "{doc}");
    assert_eq!(doc["file"], Value::Null);
    assert_eq!(doc["clean"], true);
    assert_eq!(doc["duplicates"], serde_json::json!([]));
    // VS Code's keys that Faustian's take over are reported, not refused.
    assert!(!doc["shadowed"].as_array().unwrap().is_empty());
    assert!(doc["bindings"].as_u64().unwrap() > 40);
    let (code, text) = check(dir.path(), &[]);
    assert_eq!(code, 0);
    assert!(
        text.starts_with("No keymap.json: the default keys, clean"),
        "{text}"
    );
}

#[test]
fn the_data_roots_keymap_json_and_a_file_given() {
    let dir = tempfile::tempdir().unwrap();
    // An imported VS Code file: comments, a trailing comma, a VS Code id, one of ours, a
    // removal, and one command we have nothing for.
    std::fs::write(
        dir.path().join("keymap.json"),
        r#"// VS Code keybindings
[
  { "key": "ctrl+alt+s", "command": "workbench.action.splitEditor" },
  { "key": "ctrl+alt+n", "command": "agent.new" },
  { "key": "ctrl+j", "command": "-workbench.action.togglePanel" },
  { "key": "ctrl+alt+t", "command": "workbench.action.selectTheme" },
]
"#,
    )
    .unwrap();
    let (code, doc) = json(dir.path(), &[]);
    assert_eq!(code, 1, "one entry was not taken: {doc}");
    assert!(doc["file"].as_str().unwrap().ends_with("keymap.json"));
    assert_eq!(doc["clean"], false);
    assert_eq!(doc["taken"], 3);
    let dropped = doc["dropped"].as_array().unwrap();
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0]["command"], "workbench.action.selectTheme");

    // A file given by path wins over the data root's; this one is clean.
    let mine = dir.path().join("mine.json");
    std::fs::write(&mine, r#"[{"key": "ctrl+alt+s", "command": "pane.split"}]"#).unwrap();
    let (code, doc) = json(dir.path(), &[mine.to_str().unwrap()]);
    assert_eq!(code, 0, "{doc}");
    assert_eq!(doc["clean"], true);
    assert_eq!(doc["taken"], 1);
}

#[test]
fn duplicates_a_broken_file_and_a_missing_one() {
    let dir = tempfile::tempdir().unwrap();
    let dup = dir.path().join("dup.json");
    std::fs::write(
        &dup,
        r#"[
  {"key": "ctrl+alt+p", "command": "pane.split"},
  {"key": "ctrl+alt+p", "command": "pane.close"}
]"#,
    )
    .unwrap();
    let (code, doc) = json(dir.path(), &[dup.to_str().unwrap()]);
    assert_eq!(code, 1);
    let d = &doc["duplicates"][0];
    assert_eq!(d["keys"], "ctrl-alt-p");
    assert_eq!(d["loser"]["action"], "pane.split");
    assert_eq!(d["loser"]["layer"], "user");
    assert_eq!(d["winner"]["action"], "pane.close");
    let (_, text) = check(dir.path(), &[dup.to_str().unwrap()]);
    assert!(
        text.contains("duplicate: ctrl-alt-p: pane.split (user) never runs, pane.close does"),
        "{text}"
    );

    // Not JSON: where it stops, and the defaults' report.
    let bad = dir.path().join("bad.json");
    std::fs::write(
        &bad,
        "[\n  {\"key\": \"f7\" \"command\": \"pane.split\"}\n]\n",
    )
    .unwrap();
    let (code, doc) = json(dir.path(), &[bad.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert_eq!(doc["invalid"]["line"], 2);
    assert_eq!(doc["invalid"]["column"], 16);
    assert_eq!(doc["taken"], 0);
    // The text form says it in the app's notice's words (`Invalid::notice`), line and column.
    let (code, text) = check(dir.path(), &[bad.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(
        text.contains(
            "keymap.json does not read (line 2, column 16): expected `,` or `}`. \
             The default keys stay."
        ),
        "{text}"
    );

    // A file given that is not there: not-found, exit 4, an error document.
    let out = Command::new(env!("CARGO_BIN_EXE_faustian"))
        .args(["ui", "keymap", "check", "--json", "--home"])
        .arg(dir.path())
        .arg(dir.path().join("nope.json"))
        .env_remove("FAUSTIAN_HOME")
        .env("HOME", dir.path())
        .env("USERPROFILE", dir.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(4));
    let err: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(err["ok"], false);
    assert_eq!(err["error"]["code"], "not-found");
}
