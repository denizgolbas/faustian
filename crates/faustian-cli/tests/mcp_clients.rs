//! CLI-1.13: `faustian mcp clients list|add|remove|grants` against a fake hub, in v2's words
//! (`mcp-server/clients.js`) and exit codes. The hub asks the owner on a card for each change;
//! here its answers are recorded: allowed (the op's data) or refused (`REFUSED`, exit 5). A new
//! client's token is written once: once in the text, once in `add`'s document, in no other.

mod support;

use faustian_fakehub::{FakeHub, Script, temp_address};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const TOKEN: &str = "fmcp_s3cr3tTOKENvalue";

const STATUS: &str = r#"{"call": {"op": "hub.status"}, "result": {"ok": true, "data": {"protocol": 4, "state": "ready", "windows": [{"id": "w1", "label": "One", "chats": 0}], "headless": false}}}"#;

/// Two clients: Cursor (online, last seen 2027-01-02 09:30 UTC) and Claude Desktop (never).
const LIST: &str = r#"{"call": {"op": "mcpClients.list"}, "result": {"ok": true, "data": {"clients": [{"id": "c1a", "name": "Cursor", "grants": {"read": true, "message": true, "autoChats": false, "start": true, "permissions": false, "jobs": false, "jobsAdmin": false}, "created": 1798800000000, "lastSeen": 1798882200000, "online": 1}, {"id": "c2b", "name": "Claude Desktop", "grants": {"read": true, "message": true}, "created": 1798800000000, "lastSeen": 0, "online": 0}]}}}"#;

const REJECTED: &str = r#"{"ok": false, "code": "REFUSED", "error": "The owner rejected this in the Faustian window.", "detail": {"code": "owner_card_rejected", "args": {}}}"#;

struct Hub {
    _dir: tempfile::TempDir,
    home: std::path::PathBuf,
    hub: FakeHub,
}

fn hub(lines: &[&str]) -> Hub {
    let dir = tempfile::tempdir().unwrap();
    let script = Script::parse(&lines.join("\n")).unwrap();
    let hub = FakeHub::start(script, temp_address(dir.path())).unwrap();
    Hub {
        home: dir.path().to_path_buf(),
        _dir: dir,
        hub,
    }
}

fn answer(op: &str, result: &str) -> String {
    format!(r#"{{"call": {{"op": "{op}"}}, "result": {result}}}"#)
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
    fn all(&self) -> String {
        format!("{}{}", self.out, self.err)
    }
}

fn run(h: &Hub, args: &[&str]) -> Run {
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
        .output()
        .unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        out: String::from_utf8(out.stdout).unwrap(),
        err: String::from_utf8(out.stderr).unwrap(),
    }
}

/// The document's type, and valid against `schema/cli-output.v1.json`.
fn check(doc: &Value, kind: &str) {
    assert_eq!(doc["type"], kind, "{doc}");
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

/// The args of the hub's calls of `op`.
fn asked(h: &Hub, op: &str) -> Vec<Value> {
    h.hub
        .calls()
        .into_iter()
        .filter(|c| c["op"] == op)
        .map(|c| c["args"].clone())
        .collect()
}

#[test]
fn the_list_is_each_client_its_grants_and_when_it_last_connected_and_never_a_token() {
    let h = hub(&[STATUS, LIST]);
    let r = run(&h, &["mcp", "clients", "list"]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(
        r.out,
        "● Cursor (c1a)  Read, Message, Start agents  last connected 2027-01-02 09:30 UTC\n\
         Claude Desktop (c2b)  Read, Message  never connected\n"
    );
    let j = run(&h, &["mcp", "clients", "list", "--json"]);
    let doc = j.json();
    check(&doc, "mcp.clients.list");
    assert_eq!(doc["clients"][0]["id"], "c1a");
    assert_eq!(doc["clients"][0]["lastSeen"], 1_798_882_200_000u64);
    assert_eq!(
        doc["clients"][1]["grants"],
        json!({"read": true, "message": true})
    );
    assert!(!j.all().contains("token") && !j.all().contains("fmcp_"));

    let none = hub(&[
        STATUS,
        &answer(
            "mcpClients.list",
            r#"{"ok": true, "data": {"clients": []}}"#,
        ),
    ]);
    let r = run(&none, &["mcp", "clients", "list"]);
    assert_eq!((r.code, r.out.as_str()), (0, ""));
    assert_eq!(r.err, "No MCP client is connected yet.\n");
}

#[test]
fn an_added_client_s_token_is_written_once_and_only_in_the_add_document() {
    let made = format!(
        r#"{{"ok": true, "data": {{"id": "c9z", "name": "Cursor", "token": "{TOKEN}", "command": "/R/bin/faustian mcp", "args": []}}}}"#
    );
    let h = hub(&[STATUS, &answer("mcpClients.add", &made)]);
    let r = run(
        &h,
        &[
            "mcp",
            "clients",
            "add",
            "--name",
            " Cursor ",
            "--grant",
            "read",
            "--grant",
            "message,start",
        ],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(r.all().matches(TOKEN).count(), 1, "{}", r.all());
    assert_eq!(
        r.out,
        format!(
            "Connect Cursor\n\
             Put these into the client's settings, then restart the client. The token is shown \
             only now and Faustian keeps only a hash of it: copy it now. To cut the client off, \
             remove it with: faustian mcp clients remove c9z\n\
             It may: Read, Message, Start agents.\n\
             \n\
             Cursor and others: this command and variable\n\
             command: \"/R/bin/faustian mcp\"\n\
             FAUSTIAN_MCP_TOKEN={TOKEN}\n"
        )
    );
    assert!(r.err.contains("Faustian window"), "{}", r.err);
    assert_eq!(
        asked(&h, "mcpClients.add"),
        [
            json!({"name": "Cursor", "grants": {"read": true, "message": true,
            "autoChats": false, "start": true, "permissions": false, "jobs": false,
            "jobsAdmin": false}})
        ]
    );

    let j = run(&h, &["mcp", "clients", "add", "--name", "Cursor", "--json"]);
    assert_eq!(j.code, 0, "{}", j.err);
    assert_eq!(j.all().matches(TOKEN).count(), 1, "{}", j.all());
    let doc = j.json();
    check(&doc, "mcp.clients.add");
    assert_eq!(
        (doc["id"].as_str(), doc["token"].as_str()),
        (Some("c9z"), Some(TOKEN))
    );
    // No --grant: v2's DEFAULT_GRANTS, reading and messaging.
    assert_eq!(
        asked(&h, "mcpClients.add")[1]["grants"],
        json!({"read": true, "message": true, "autoChats": false, "start": false,
            "permissions": false, "jobs": false, "jobsAdmin": false})
    );
}

#[test]
fn a_change_the_owner_rejects_exits_5_with_the_hub_s_words_and_no_token() {
    let h = hub(&[
        STATUS,
        LIST,
        &answer("mcpClients.add", REJECTED),
        &answer("mcpClients.remove", REJECTED),
        &answer("mcpClients.update", REJECTED),
    ]);
    for args in [
        &["mcp", "clients", "add", "--name", "Cursor"][..],
        &["mcp", "clients", "remove", "Cursor"],
        &["mcp", "clients", "grants", "Cursor", "--grant", "jobs"],
    ] {
        let r = run(&h, args);
        assert_eq!(r.code, 5, "{args:?}: {}", r.all());
        assert!(
            r.err
                .ends_with("faustian: The owner rejected this in the Faustian window.\n"),
            "{args:?}: {}",
            r.err
        );
        assert_eq!(r.out, "", "{args:?}");
        let mut j = args.to_vec();
        j.push("--json");
        let r = run(&h, &j);
        let doc = r.json();
        check(&doc, "error");
        assert_eq!(
            (
                doc["error"]["code"].as_str(),
                doc["error"]["exit"].as_i64(),
                doc["error"]["detail"]["code"].as_str()
            ),
            (Some("not-allowed"), Some(5), Some("owner_card_rejected")),
            "{doc}"
        );
        assert!(!r.all().contains("fmcp_"));
    }
}

#[test]
fn a_client_is_removed_by_its_name_or_id() {
    let h = hub(&[
        STATUS,
        LIST,
        &answer("mcpClients.remove", r#"{"ok": true, "data": {}}"#),
    ]);
    let r = run(&h, &["mcp", "clients", "remove", "cursor"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (0, "Cursor is removed.\n"),
        "{}",
        r.err
    );
    assert!(
        r.err.starts_with("Remove Cursor? It is cut off at once."),
        "{}",
        r.err
    );
    let j = run(&h, &["mcp", "clients", "remove", "c2b", "--json"]);
    let doc = j.json();
    check(&doc, "mcp.clients.remove");
    assert_eq!(doc["name"], "Claude Desktop");
    assert_eq!(
        asked(&h, "mcpClients.remove"),
        [json!({"client": "c1a"}), json!({"client": "c2b"})]
    );
    let r = run(&h, &["mcp", "clients", "remove", "Codex"]);
    assert_eq!(r.code, 4, "{}", r.err);
    assert_eq!(r.err, "faustian: no MCP client named Codex\n");
    assert!(asked(&h, "mcpClients.remove").len() == 2, "nothing asked");
}

#[test]
fn grants_are_read_and_changed_the_others_staying() {
    let h = hub(&[
        STATUS,
        LIST,
        &answer(
            "mcpClients.update",
            r#"{"ok": true, "data": {"id": "c1a", "grants": {"read": true, "message": true, "autoChats": false, "start": false, "permissions": false, "jobs": true, "jobsAdmin": false}}}"#,
        ),
    ]);
    let r = run(&h, &["mcp", "clients", "grants", "Cursor"]);
    assert_eq!(
        (r.code, r.out.as_str()),
        (0, "Cursor may: Read, Message, Start agents.\n")
    );
    assert!(asked(&h, "mcpClients.update").is_empty(), "only read");
    let r = run(
        &h,
        &[
            "mcp", "clients", "grants", "c1", "--grant", "jobs", "--revoke", "start",
        ],
    );
    assert_eq!(
        (r.code, r.out.as_str()),
        (0, "Saved. Cursor may now: Read, Message, Jobs.\n"),
        "{}",
        r.err
    );
    assert_eq!(
        asked(&h, "mcpClients.update"),
        [json!({"client": "c1a", "grants": {"jobs": true, "start": false}})]
    );
    let j = run(
        &h,
        &[
            "mcp", "clients", "grants", "Cursor", "--grant", "jobs", "--json",
        ],
    );
    let doc = j.json();
    check(&doc, "mcp.clients.grants");
    assert_eq!(
        (doc["changed"].as_bool(), doc["grants"]["jobs"].as_bool()),
        (Some(true), Some(true))
    );

    let bad = run(
        &h,
        &["mcp", "clients", "grants", "Cursor", "--grant", "admin"],
    );
    assert_eq!(bad.code, 2, "{}", bad.err);
    assert!(
        bad.err.contains("--grant must be one of read, message,"),
        "{}",
        bad.err
    );
    let both = run(
        &h,
        &[
            "mcp", "clients", "grants", "Cursor", "--grant", "jobs", "--revoke", "jobs",
        ],
    );
    assert_eq!(both.code, 2, "{}", both.err);
    assert_eq!(
        asked(&h, "mcpClients.update").len(),
        2,
        "no call for a wrong word"
    );
}

/// `--grant`'s words are the op table's `grants` of `mcpClients.add` and `.update`: a grant the
/// table takes is one the CLI gives, and no other.
#[test]
fn the_grant_words_are_the_op_tables() {
    let ops: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/ops.json"),
        )
        .unwrap(),
    )
    .unwrap();
    for name in ["mcpClients.add", "mcpClients.update"] {
        let op = ops["ops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["name"] == name)
            .unwrap();
        let table: Vec<&str> = op["args"]["properties"]["grants"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(table, faustian_cli::cmd::mcp::GRANT_WORDS, "{name}");
    }
}
