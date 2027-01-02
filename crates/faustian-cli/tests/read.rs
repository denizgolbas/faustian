//! rfmv8x (HUB-35): the reading commands in v2's words, texts, documents and exit codes, against
//! fake hubs: one as v2's hub answers (two windows, v2's test fixture of `cli.test.js`), one as
//! v3's hub answers with no window but `--headless`, and one with no window at all. The JSON
//! documents are checked as v2's test checks them (`matches` of `cli.test.js`, with the fields
//! of v2's `cli/schema.json`) and against `schema/cli-output.v1.json`.

mod support;

use faustian_fakehub::{FakeHub, Script, temp_address};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

/// v2's hub, with v2's test fixture: windows One (Deli Recep idle, Varyemez Temel waiting for
/// permission) and Two (Uzun Temel working).
const V2_HUB: &str = r##"
{"call": {"op": "hub.status"}, "result": {"ok": true, "data": {"protocol": 3, "phone": false, "phones": 0, "windows": [{"id": "0a1b2c3d", "label": "One", "chats": 2}, {"id": "9f8e7d6c", "label": "Two", "chats": 1}]}}}
{"call": {"op": "chats.list"}, "result": {"ok": true, "data": [
  {"key": "0a1b2c3d:c1", "window": "0a1b2c3d", "windowLabel": "One", "nickname": "Deli Recep", "tool": "claude", "toolName": "Claude Code", "account": "Work", "folder": "/p/proj", "project": "proj", "title": "about Deli Recep", "state": "idle", "waitingPermission": false, "autoApprove": false, "automatic": false, "options": [], "lastActivity": 3},
  {"key": "0a1b2c3d:c2", "window": "0a1b2c3d", "windowLabel": "One", "nickname": "Varyemez Temel", "tool": "claude", "toolName": "Claude Code", "account": "Work", "folder": "/p/proj", "project": "proj", "title": "about Varyemez Temel", "state": "permission", "waitingPermission": true, "autoApprove": false, "automatic": false, "options": [], "lastActivity": 2},
  {"key": "9f8e7d6c:c3", "window": "9f8e7d6c", "windowLabel": "Two", "nickname": "Uzun Temel", "tool": "codex", "toolName": "Codex", "account": "Work", "folder": "/p/site", "project": "site", "title": "about Uzun Temel", "state": "running", "waitingPermission": false, "autoApprove": false, "automatic": false, "options": [], "lastActivity": 1}]}}
{"call": {"op": "chat.read", "args": {"chat": "0a1b2c3d:c1", "limit": 2}}, "result": {"ok": true, "data": {"nickname": "Deli Recep", "state": "idle", "total": 4, "nextBefore": 2, "items": [
  {"at": 2, "kind": "tool", "title": "Edit src/x.js", "toolKind": "edit", "status": "completed", "changes": [{"path": "/p/proj/src/x.js", "added": 2, "removed": 1}]},
  {"at": 3, "kind": "agent", "text": "All tests pass."}], "chat": "0a1b2c3d:c1"}}}
{"call": {"op": "chat.read", "args": {"chat": "0a1b2c3d:c1"}}, "result": {"ok": true, "data": {"nickname": "Deli Recep", "state": "idle", "total": 4, "nextBefore": null, "items": [
  {"at": 0, "kind": "user", "text": "Run the tests"},
  {"at": 1, "kind": "tool", "title": "npm test", "toolKind": "execute", "status": "completed", "output": "ok"},
  {"at": 2, "kind": "tool", "title": "Edit src/x.js", "toolKind": "edit", "status": "completed", "changes": [{"path": "/p/proj/src/x.js", "added": 2, "removed": 1}]},
  {"at": 3, "kind": "agent", "text": "All tests pass."}], "chat": "0a1b2c3d:c1"}}}
{"call": {"op": "chat.read", "args": {"chat": "0a1b2c3d:c2"}}, "result": {"ok": true, "data": {"nickname": "Varyemez Temel", "state": "permission", "total": 1, "nextBefore": null, "items": [], "permission": {"id": "p1", "title": "Run rm -rf build", "detail": "rm -rf build", "toolKind": "execute", "options": [{"id": "once", "label": "Allow", "kind": "allow_once"}, {"id": "no", "label": "Reject", "kind": "reject_once"}]}, "chat": "0a1b2c3d:c2"}}}
{"call": {"op": "chat.read", "args": {"chat": "9f8e7d6c:c3"}}, "result": {"ok": true, "data": {"nickname": "Uzun Temel", "state": "running", "total": 0, "items": [], "chat": "9f8e7d6c:c3"}}}
{"call": {"op": "accounts.list"}, "result": {"ok": true, "data": [{"id": "claude-work", "toolName": "Claude Code", "label": "Work", "color": "#f00"}, {"id": "codex-home", "toolName": "Codex", "label": "Home"}]}}
{"call": {"op": "projects.list"}, "result": {"ok": true, "data": [{"name": "proj", "path": "/p/proj", "display": "/p/proj", "open": true}, {"name": "site", "path": "/p/site", "display": "/p/site"}]}}
"##;

/// v3's hub started `--headless`: no window, its own row and list shapes, no `projects.list`.
const HEADLESS_HUB: &str = r##"
{"call": {"op": "hub.status"}, "result": {"ok": true, "data": {"protocol": 4, "version": "3.0.0-fake", "pid": 4242, "state": "ready", "epoch": 7, "chats": 1, "clients": 1, "windows": [], "phone": null, "headless": true, "working": 0, "mcpPort": null}}}
{"call": {"op": "chats.list"}, "result": {"ok": true, "data": [{"key": "h:c1", "nickname": "Server Recep", "tool": "claude", "folder": "/srv/app", "state": "idle", "lastActivity": 5}]}}
{"call": {"op": "accounts.list"}, "result": {"ok": true, "data": {"accounts": [{"id": "claude", "tool": "claude", "label": "Claude", "signedIn": false}], "setup": []}}}
{"call": {"op": "project.list"}, "result": {"ok": true, "data": [{"id": "p1", "title": "app", "folder": "/srv/app", "personal": false, "items": 0, "progress": "", "complete": false}]}}
"##;

/// v3's hub with no window and not headless: the app is closed.
const NO_WINDOW_HUB: &str = r##"
{"call": {"op": "hub.status"}, "result": {"ok": true, "data": {"protocol": 4, "state": "ready", "chats": 0, "clients": 1, "windows": [], "phone": null, "headless": false}}}
{"call": {"op": "chats.list"}, "result": {"ok": true, "data": []}}
"##;

struct Hub {
    _dir: tempfile::TempDir,
    home: std::path::PathBuf,
    hub: FakeHub,
}

fn hub(script: &str) -> Hub {
    let dir = tempfile::tempdir().unwrap();
    // One call a line: a fixture's line that does not start a call goes on the one before.
    let mut lines: Vec<String> = Vec::new();
    for l in script.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match lines.last_mut() {
            Some(last) if !l.starts_with(r#"{"call""#) => last.push_str(l),
            _ => lines.push(l.to_string()),
        }
    }
    let script = Script::parse(&lines.join("\n")).unwrap();
    let hub = FakeHub::start(script, temp_address(dir.path())).unwrap();
    Hub {
        home: dir.path().to_path_buf(),
        _dir: dir,
        hub,
    }
}

struct Run {
    code: i32,
    out: String,
    err: String,
}

impl Run {
    fn json(&self) -> Value {
        serde_json::from_str(self.out.trim()).unwrap_or_else(|e| panic!("{e}: {}", self.out))
    }
}

fn run_env(h: &Hub, args: &[&str], env: &[(&str, &str)]) -> Run {
    let mut c = Command::new(env!("CARGO_BIN_EXE_faustian"));
    for (k, _) in std::env::vars() {
        if k.starts_with("FAUSTIAN_") || k == "NO_COLOR" {
            c.env_remove(k);
        }
    }
    let out = c
        .args(args)
        .env("FAUSTIAN_SOCKET", h.hub.address())
        .env("FAUSTIAN_HOME", h.home.join("R"))
        .env("HOME", &h.home)
        .env("USERPROFILE", &h.home)
        .env("NO_COLOR", "1")
        .envs(env.iter().copied())
        .output()
        .unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        out: String::from_utf8(out.stdout).unwrap(),
        err: String::from_utf8(out.stderr).unwrap(),
    }
}

fn run(h: &Hub, args: &[&str]) -> Run {
    run_env(h, args, &[])
}

/// Field names and v2's type words (`typeof`, with `array` and `null`).
type Fields = &'static [(&'static str, &'static str)];

/// v2's `matches(doc, name)` (`cli.test.js`) with the entry of v2's `cli/schema.json`: each
/// field of the entry with its type, `v` 1, and each item of its list with the item fields.
fn v2_mismatch(doc: &Value, name: &str) -> Option<String> {
    let (fields, list, items): (Fields, &str, Fields) = match name {
        "status" => (&[("v", "number"), ("running", "boolean")], "", &[]),
        "status.running" => (
            &[
                ("v", "number"),
                ("running", "boolean"),
                ("phone", "boolean"),
                ("windows", "array"),
                ("chats", "object"),
            ],
            "windows",
            &[("id", "string"), ("label", "string"), ("chats", "number")],
        ),
        "chats" => (
            &[("v", "number"), ("chats", "array")],
            "chats",
            &[
                ("key", "string"),
                ("window", "string"),
                ("nickname", "string"),
                ("tool", "string"),
                ("toolName", "string"),
                ("account", "string"),
                ("folder", "string"),
                ("state", "string"),
                ("waitingPermission", "boolean"),
                ("autoApprove", "boolean"),
            ],
        ),
        "show" => (
            &[
                ("v", "number"),
                ("chat", "string"),
                ("nickname", "string"),
                ("state", "string"),
                ("total", "number"),
                ("items", "array"),
            ],
            "items",
            &[("at", "number"), ("kind", "string")],
        ),
        "accounts" => (
            &[("v", "number"), ("accounts", "array")],
            "accounts",
            &[
                ("id", "string"),
                ("toolName", "string"),
                ("label", "string"),
            ],
        ),
        "projects" => (
            &[("v", "number"), ("projects", "array")],
            "projects",
            &[("name", "string"), ("path", "string")],
        ),
        "permissions" => (
            &[("v", "number"), ("permissions", "array")],
            "permissions",
            &[
                ("chat", "string"),
                ("nickname", "string"),
                ("id", "string"),
                ("title", "string"),
                ("options", "array"),
            ],
        ),
        "error" => (
            &[("v", "number"), ("ok", "boolean"), ("error", "object")],
            "",
            &[],
        ),
        other => panic!("no v2 schema entry {other}"),
    };
    let ty = |x: Option<&Value>| match x {
        None => "undefined",
        Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "boolean",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    };
    for (k, t) in fields {
        if ty(doc.get(*k)) != *t {
            return Some(format!("{name}.{k} is {}, not {t}", ty(doc.get(*k))));
        }
    }
    if doc["v"] != 1 {
        return Some(format!("{name}: v is {}", doc["v"]));
    }
    for el in doc
        .get(list)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        for (k, t) in items {
            if ty(el.get(*k)) != *t {
                return Some(format!("{name}[].{k} is {}, not {t}", ty(el.get(*k))));
            }
        }
    }
    None
}

/// The document is v2's and valid against `schema/cli-output.v1.json`.
fn check(doc: &Value, v2: &str) {
    assert_eq!(v2_mismatch(doc, v2), None, "{doc}");
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/cli-output.v1.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let errors = support::schema::Validator::new(&schema).errors(doc);
    assert!(errors.is_empty(), "{doc}: {errors:?}");
}

fn nicknames(doc: &Value) -> String {
    doc["chats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["nickname"].as_str().unwrap())
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn status_gives_v2s_text_and_fields() {
    let h = hub(V2_HUB);
    let st = run(&h, &["status"]);
    assert_eq!(st.code, 0, "{}", st.err);
    assert_eq!(
        st.out,
        "Faustian is running: 2 windows, 3 chats (1 working, 1 waiting for permission).\n\
         Phone access is off.\n  One  2 chats\n  Two  1 chat\n"
    );
    let doc = run(&h, &["status", "--json"]).json();
    check(&doc, "status.running");
    assert_eq!(
        doc["chats"],
        json!({"total": 3, "working": 1, "waiting": 1, "idle": 1})
    );
    assert_eq!(
        (doc["protocol"].clone(), doc["phone"].clone()),
        (json!(3), json!(false))
    );
}

#[test]
fn chats_filters_and_lists_as_v2_did() {
    let h = hub(V2_HUB);
    let t = run(&h, &["chats"]);
    assert_eq!(t.code, 0, "{}", t.err);
    assert_eq!(
        t.out,
        "CHAT            AGENT             STATE                   PROJECT  TITLE\n\
         Deli Recep      Claude Code/Work  idle                    proj     about Deli Recep\n\
         Varyemez Temel  Claude Code/Work  waiting for permission  proj     about Varyemez Temel\n\
         Uzun Temel      Codex/Work        working                 site     about Uzun Temel\n"
    );
    let all = run(&h, &["chats", "--json"]).json();
    check(&all, "chats");
    assert_eq!(all["chats"].as_array().unwrap().len(), 3);
    let filtered = |args: &[&str]| {
        let mut a = vec!["chats", "--json"];
        a.extend(args);
        nicknames(&run(&h, &a).json())
    };
    assert_eq!(filtered(&["--waiting"]), "Varyemez Temel");
    assert_eq!(filtered(&["--tool", "codex"]), "Uzun Temel");
    assert_eq!(filtered(&["--window", "Two"]), "Uzun Temel");
    assert_eq!(
        filtered(&["--window", "0a1b2c3d"]),
        "Deli Recep,Varyemez Temel"
    );
    assert_eq!(filtered(&["--folder", "/p/site"]), "Uzun Temel");
    // v3's word for it takes the same.
    assert_eq!(
        nicknames(&run(&h, &["chat", "list", "--json", "--tool", "Claude"]).json()),
        "Deli Recep,Varyemez Temel"
    );
    assert_eq!(run(&h, &["chats", "--last"]).code, 2, "not a flag of chats");
}

#[test]
fn show_names_a_chat_v2s_ways() {
    let h = hub(V2_HUB);
    let s = run(&h, &["show", "Recep"]);
    assert_eq!(s.code, 0, "{}", s.err);
    assert_eq!(
        s.out,
        "› Run the tests\n• npm test · done\n• Edit src/x.js · done\n  +2 −1 /p/proj/src/x.js\n\
         Deli Recep: All tests pass.\n[idle]\n"
    );
    let last = run(&h, &["show", "deli recep", "--json", "--last", "2"]).json();
    check(&last, "show");
    assert_eq!(last["items"].as_array().unwrap().len(), 2);
    assert_eq!(last["items"][1]["text"], "All tests pass.");
    assert_eq!(last["nextBefore"], 2);
    assert_eq!(last["permission"], Value::Null);
    assert_eq!(
        run(&h, &["show", "0a1b2c3d:c1", "--json"]).json()["nickname"],
        "Deli Recep"
    );
    assert_eq!(
        run(&h, &["show", "9f8e7", "--json"]).json()["chat"],
        "9f8e7d6c:c3"
    );
    let amb = run(&h, &["show", "Temel"]);
    assert_eq!(amb.code, 4);
    assert!(
        amb.err.contains("Varyemez Temel") && amb.err.contains("Uzun Temel"),
        "{}",
        amb.err
    );
    let ambj = run(&h, &["show", "Temel", "--json"]).json();
    check(&ambj, "error");
    assert_eq!(ambj["error"]["code"], "ambiguous");
    let none = run(&h, &["show", "Nobody"]);
    assert_eq!(none.code, 4);
    assert!(none.err.contains("no chat named Nobody"), "{}", none.err);
    assert_eq!(run(&h, &["show"]).code, 2);
}

#[test]
fn accounts_projects_and_permissions() {
    let h = hub(V2_HUB);
    let a = run(&h, &["accounts"]);
    assert_eq!(a.code, 0, "{}", a.err);
    assert!(
        a.out
            .lines()
            .any(|l| l.split_whitespace().take(4).collect::<Vec<_>>()
                == ["claude-work", "Claude", "Code", "Work"]),
        "{}",
        a.out
    );
    let aj = run(&h, &["accounts", "--json"]).json();
    check(&aj, "accounts");
    assert_eq!(aj["accounts"].as_array().unwrap().len(), 2);

    let p = run(&h, &["projects"]);
    assert_eq!(p.out, "proj  /p/proj  open\nsite  /p/site\n", "{}", p.err);
    check(&run(&h, &["projects", "--json"]).json(), "projects");

    let c = run(&h, &["permissions"]);
    assert_eq!(c.code, 0, "{}", c.err);
    assert_eq!(
        c.out,
        "Varyemez Temel: ? Run rm -rf build · waiting\n  rm -rf build\n  [once] Allow (allow_once)\n  [no] Reject (reject_once)\n  card p1\n"
    );
    let cj = run(&h, &["permissions", "--json"]).json();
    check(&cj, "permissions");
    assert_eq!(cj["permissions"][0]["id"], "p1");
    assert_eq!(cj["permissions"][0]["chat"], "0a1b2c3d:c2");
    assert_eq!(cj["permissions"][0]["detail"], "rm -rf build");
    // One chat's, by its name.
    assert_eq!(
        run(&h, &["permissions", "varyemez temel", "--json"]).json()["permissions"][0]["id"],
        "p1"
    );
}

#[test]
fn completion_asks_the_hub_for_nicknames() {
    let h = hub(V2_HUB);
    let c = run(&h, &["__complete", "chats"]);
    assert_eq!(
        (c.code, c.out.as_str()),
        (0, "Deli Recep\nVaryemez Temel\nUzun Temel\n")
    );
    assert_eq!(run(&h, &["__complete", "accounts"]).out, "Work\nHome\n");
    for sh in ["zsh", "bash", "fish"] {
        let r = run(&h, &["completion", sh]);
        assert_eq!(r.code, 0, "{sh}: {}", r.err);
        assert!(
            r.out.contains("faustian __complete chats") && r.out.contains("follow"),
            "{sh}: {}",
            r.out
        );
    }
    assert_eq!(run(&h, &["completion", "tcsh"]).code, 2);
}

#[test]
fn help_lists_v2s_words_and_version_starts_with_the_number() {
    let h = hub(V2_HUB);
    let help = run(&h, &["--help"]);
    assert_eq!(help.code, 0);
    for w in [
        "status",
        "chats",
        "show",
        "follow",
        "send",
        "allow",
        "start",
        "completion",
    ] {
        assert!(help.out.contains(&format!("  {w}")), "{w}: {}", help.out);
    }
    let v = run(&h, &["--version"]);
    assert_eq!(v.code, 0);
    let digits: String = v
        .out
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    assert!(digits.split('.').count() >= 2, "{}", v.out);
}

#[test]
fn a_hub_with_no_window_is_not_running() {
    let h = hub(NO_WINDOW_HUB);
    for args in [
        &["chats"][..],
        &["show", "x"],
        &["accounts"],
        &["projects"],
        &["permissions"],
    ] {
        let r = run(&h, args);
        assert_eq!(r.code, 3, "{args:?}: {}", r.err);
        assert!(
            r.err
                .contains("Faustian is not running. Start it, or pass --launch."),
            "{args:?}: {}",
            r.err
        );
    }
    let j = run(&h, &["chats", "--json"]);
    assert_eq!(j.code, 3);
    let doc = j.json();
    check(&doc, "error");
    assert_eq!(doc["error"]["code"], "not-running");
    let st = run(&h, &["status"]);
    assert_eq!(
        (st.code, st.out.as_str()),
        (3, "Faustian is not running.\n")
    );
    let sj = run(&h, &["status", "--json"]);
    assert_eq!(sj.code, 3);
    check(&sj.json(), "status");
    assert_eq!(sj.json()["running"], false);
}

#[test]
fn nothing_answering_is_not_running() {
    let dir = tempfile::tempdir().unwrap();
    let h = hub(NO_WINDOW_HUB);
    // A socket where no hub listens: a stale file.
    let stale = dir.path().join("stale.sock");
    std::fs::write(&stale, "").unwrap();
    let r = run_env(
        &h,
        &["chats"],
        &[("FAUSTIAN_SOCKET", stale.to_str().unwrap())],
    );
    assert_eq!(r.code, 3, "{}", r.err);
    assert!(r.err.contains("Faustian is not running."), "{}", r.err);
}

#[test]
fn a_headless_hub_runs_with_no_window() {
    let h = hub(HEADLESS_HUB);
    let c = run(&h, &["chats", "--json"]);
    assert_eq!(c.code, 0, "{}", c.err);
    let doc = c.json();
    check(&doc, "chats");
    assert_eq!(doc["chats"][0]["window"], "", "v3's row, in v2's fields");
    let st = run(&h, &["status", "--json"]);
    assert_eq!(st.code, 0, "{}", st.err);
    let sdoc = st.json();
    check(&sdoc, "status.running");
    assert_eq!(sdoc["phone"], false, "v3's null, as v2 said it");
    assert_eq!(sdoc["headless"], true);
    assert_eq!(
        sdoc["chats"]["total"], 1,
        "v2's counts, not the hub's number"
    );
    assert!(
        run(&h, &["status"])
            .out
            .contains("The hub runs headless: no window.")
    );
    let a = run(&h, &["accounts", "--json"]).json();
    check(&a, "accounts");
    assert_eq!(a["accounts"][0]["toolName"], "claude");
    // v3's hub has no `projects.list`: its projects, as v2's rows.
    let p = run(&h, &["projects", "--json"]).json();
    check(&p, "projects");
    assert_eq!(
        (
            p["projects"][0]["name"].clone(),
            p["projects"][0]["path"].clone()
        ),
        (json!("app"), json!("/srv/app"))
    );
}

#[cfg(unix)]
#[test]
fn launch_starts_faustian_and_gives_up_in_time() {
    let h = hub(NO_WINDOW_HUB);
    let mark = h.home.join("launched");
    let cmd = format!("echo started > {}", mark.display());
    let r = run_env(
        &h,
        &["chats", "--launch", "--launch-timeout", "1"],
        &[("FAUSTIAN_LAUNCH_COMMAND", cmd.as_str())],
    );
    assert!(r.err.contains("Starting Faustian…"), "{}", r.err);
    assert_eq!(r.code, 3, "{}", r.err);
    assert!(
        r.err.contains("Faustian did not start in time."),
        "{}",
        r.err
    );
    assert!(mark.exists(), "the launch command ran");
    // `FAUSTIAN_LAUNCH=1` is `--launch`.
    let e = run_env(
        &h,
        &["chats", "--launch-timeout", "0"],
        &[
            ("FAUSTIAN_LAUNCH_COMMAND", cmd.as_str()),
            ("FAUSTIAN_LAUNCH", "1"),
        ],
    );
    assert!(e.err.contains("Starting Faustian…"), "{}", e.err);
    // status never launches.
    let s = run_env(
        &h,
        &["status", "--launch"],
        &[("FAUSTIAN_LAUNCH_COMMAND", "exit 9")],
    );
    assert_eq!(s.code, 3);
    assert!(!s.err.contains("Starting"), "{}", s.err);
}

/// CLI-1.13: `FAUSTIAN_TOKEN` (or `FAUSTIAN_MCP_TOKEN`) goes in the hello of the CLI's connection,
/// and nowhere else: the hub then takes the connection as that outside MCP client, with its
/// grants and nothing more (faustiand's `mcp_clients.rs`,
/// `a_hub_connection_with_a_client_token_is_that_client_and_nothing_more`). A chat's token
/// (`FAUSTIAN_CHAT_TOKEN`) wins over both; with none, the hello has no token (the user's
/// terminal). The token is never on the CLI's output.
#[test]
fn faustian_token_goes_in_the_hello_and_nowhere_else() {
    const TOKEN: &str = "fmcp_made_up_for_this_test_only_0123456789abcdef";
    const CHAT: &str = "chat_token_made_up_for_this_test_only_0123456789";
    let token_of = |env: &[(&str, &str)]| {
        let h = hub(HEADLESS_HUB);
        let r = run_env(&h, &["chat", "list", "--json"], env);
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        for t in [TOKEN, CHAT] {
            assert!(
                !r.out.contains(t) && !r.err.contains(t),
                "a token on the output"
            );
        }
        let hellos = h.hub.hellos();
        assert!(!hellos.is_empty());
        hellos[0].get("token").cloned().unwrap_or(Value::Null)
    };
    assert_eq!(token_of(&[("FAUSTIAN_TOKEN", TOKEN)]), json!(TOKEN));
    assert_eq!(token_of(&[("FAUSTIAN_MCP_TOKEN", TOKEN)]), json!(TOKEN));
    assert_eq!(
        token_of(&[("FAUSTIAN_TOKEN", TOKEN), ("FAUSTIAN_CHAT_TOKEN", CHAT)]),
        json!(CHAT)
    );
    assert_eq!(token_of(&[]), Value::Null);
}
