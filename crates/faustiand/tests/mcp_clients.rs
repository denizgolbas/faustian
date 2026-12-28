//! HUB-31: an MCP client outside Faustian (Claude Desktop, Claude Code in a terminal, …) runs
//! `faustiand mcp` with the client token the user gave it (`FAUSTIAN_MCP_TOKEN`). The hub knows
//! it by the token's hash in `remote/clients.json` (v2's file, as v2 wrote it) and lets it do
//! what its grants allow, with v2's words for the rest; for now it reads (list_chats,
//! read_chat), the other tools come in the next steps.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::Subscription;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::io::{BufRead, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Clients' tokens, as "Connect An MCP Client" makes them (made up here, for this test only).
const DESK: &str = "5d1e6f0a9c2b4e7d8a3f1c6b0e9d2a7f4c8b1e5d0a6f3c9b2e7d4a1f8c5b0e3d";
const BLIND: &str = "a3c8e1f6b9d2a5c0e7f4b1d8a3c6e9f2b5d0a7c4e1f8b3d6a9c2e5f0b7d4a1c8";
const UNKNOWN: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fc")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `remote/clients.json` as v2 wrote it: Desk with no grants written (v2's defaults: reading
/// and messaging), Blind with reading off.
fn v2_clients(root: &Root) -> std::path::PathBuf {
    let dir = root.path().join("remote");
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let file = dir.join("clients.json");
    std::fs::write(
        &file,
        json!([
            {"id": "d1", "name": "Desk", "hash": hash(DESK), "created": 1, "lastSeen": 0},
            {"id": "b1", "name": "Blind", "hash": hash(BLIND), "created": 1,
                "grants": {"read": false, "message": true, "autoChats": false, "start": false,
                    "permissions": false, "jobs": false, "jobsAdmin": false}},
        ])
        .to_string(),
    )
    .unwrap();
    file
}

/// `faustiand mcp --home <root>` run as an outside client with `env`: initialize, then each of
/// `calls` (`tools/list`, or a tool and its arguments); the answers to them, in order.
fn outside(root: &Root, env: &[(&str, &str)], calls: &[(&str, Value)]) -> Vec<Value> {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_faustiand"));
    cmd.args(["mcp", "--home"])
        .arg(root.path())
        .env_remove("FAUSTIAN_TEAM_TOKEN")
        .env_remove("FAUSTIAN_TEAM_ADDRESS")
        .env_remove("FAUSTIAN_MCP_TOKEN")
        .env("HOME", root.path().join("home"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut lines = vec![
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "desk", "version": "1"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    ];
    for (n, (tool, args)) in calls.iter().enumerate() {
        let id = n + 1;
        lines.push(if *tool == "tools/list" {
            json!({"jsonrpc": "2.0", "id": id, "method": "tools/list"})
        } else {
            json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
                "params": {"name": tool, "arguments": args}})
        });
    }
    for l in &lines {
        writeln!(input, "{l}").unwrap();
    }
    drop(input);
    let out = std::io::BufReader::new(child.stdout.take().unwrap());
    let answers: Vec<Value> = out
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str(&l).ok())
        .collect();
    child.wait().unwrap();
    assert_eq!(answers.len(), calls.len() + 1, "{answers:?}");
    answers[1..].iter().map(|a| a["result"].clone()).collect()
}

fn names(list: &Value) -> Vec<String> {
    list["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect()
}

fn text(result: &Value) -> String {
    result["content"][0]["text"].as_str().unwrap().to_string()
}

/// The text of every file under `dir`.
fn files(dir: &Path, out: &mut Vec<(String, String)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else if let Ok(bytes) = std::fs::read(&p) {
            out.push((
                p.display().to_string(),
                String::from_utf8_lossy(&bytes).to_string(),
            ));
        }
    }
}

async fn page_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            last = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
                .await
                .unwrap();
            if want(&last) {
                return last.clone();
            }
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("not in time: {last}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_outside_client_reads_the_chats_with_its_token_as_its_grants_allow() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let file = v2_clients(&root);
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (_, mut events) = c.subscribe(Subscription::events(Map::new())).await.unwrap();
    let folder = dir.path().join("w");
    std::fs::create_dir_all(&folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(),
                "prompt": "hello from the user", "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle"
            && p["items"]
                .as_array()
                .is_some_and(|i| i.iter().any(|i| i["kind"] == "agent"))
    })
    .await;

    // Desk, with v2's default grants: the reading tools, and what they give.
    let r = {
        let root = root.clone();
        let chat = chat.clone();
        tokio::task::spawn_blocking(move || {
            outside(
                &root,
                &[("FAUSTIAN_MCP_TOKEN", DESK)],
                &[
                    ("tools/list", json!({})),
                    ("list_chats", json!({})),
                    ("read_chat", json!({"chat": chat})),
                    ("send_message", json!({"chat": chat, "text": "hi"})),
                ],
            )
        })
        .await
        .unwrap()
    };
    assert_eq!(names(&r[0]), ["list_chats", "read_chat"]);
    let rows = &r[1]["structuredContent"]["chats"];
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["chat"] == json!(chat))
        .unwrap_or_else(|| panic!("{rows}"));
    assert!(row.get("you").is_none(), "no chat of its own: {row}");
    assert!(row.get("canMessage").is_none(), "{row}");
    assert!(
        text(&r[2]).contains("hello from the user"),
        "{}",
        text(&r[2])
    );
    assert_eq!(r[3]["isError"], true);
    assert!(
        text(&r[3]).starts_with("team_client_not_yet: chat.send"),
        "{}",
        text(&r[3])
    );

    // Blind may not read; one the hub does not know, none; no token at all, none.
    let (blind, unknown, none, chat_wins) = tokio::task::spawn_blocking({
        let root = root.clone();
        move || {
            (
                outside(
                    &root,
                    &[("FAUSTIAN_MCP_TOKEN", BLIND)],
                    &[("tools/list", json!({})), ("list_chats", json!({}))],
                ),
                outside(
                    &root,
                    &[("FAUSTIAN_MCP_TOKEN", UNKNOWN)],
                    &[("tools/list", json!({})), ("list_chats", json!({}))],
                ),
                outside(&root, &[], &[("list_chats", json!({}))]),
                // A chat's token wins over a client's (v2): this one opens no chat.
                outside(
                    &root,
                    &[
                        ("FAUSTIAN_MCP_TOKEN", DESK),
                        ("FAUSTIAN_TEAM_TOKEN", UNKNOWN),
                        ("FAUSTIAN_TEAM_ADDRESS", "/nowhere"),
                    ],
                    &[("list_chats", json!({}))],
                ),
            )
        }
    })
    .await
    .unwrap();
    assert_eq!(names(&blind[0]), Vec::<String>::new());
    assert_eq!(
        text(&blind[1]),
        "team_not_allowed: not allowed: chats.list needs the read grant"
    );
    let not_connected = "not connected: run \"Faustian: Connect An MCP Client\" in Faustian and set the FAUSTIAN_MCP_TOKEN it gives.";
    // Not known: the tools it would usually have, each saying how to connect (v2).
    assert_eq!(names(&unknown[0]), ["list_chats", "read_chat"]);
    assert_eq!(text(&unknown[1]), not_connected);
    assert_eq!(unknown[1]["isError"], true);
    assert_eq!(text(&none[0]), not_connected);
    assert!(
        text(&chat_wins[0]).starts_with("Faustian's hub is not reachable"),
        "{}",
        text(&chat_wins[0])
    );

    // Seen: noted in clients.json, where its token is not; nor anywhere else in the data root,
    // nor in what the hub said to the app.
    let mut said = String::new();
    while let Some(item) = events.try_next() {
        said.push_str(&format!("{item:?}\n"));
    }
    assert!(!said.is_empty(), "the events were read");
    for t in [DESK, BLIND, UNKNOWN] {
        assert!(!said.contains(t), "a client's token in the events");
    }
    let after: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert!(after[0]["lastSeen"].as_u64().unwrap() > 0, "{after}");
    let mut all = Vec::new();
    files(root.path(), &mut all);
    for (path, body) in &all {
        for t in [DESK, BLIND, UNKNOWN] {
            assert!(!body.contains(t), "a client's token in {path}");
        }
    }

    // The hub gone: the client is told to open Faustian.
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
    let gone = tokio::task::spawn_blocking(move || {
        outside(
            &root,
            &[("FAUSTIAN_MCP_TOKEN", DESK)],
            &[("list_chats", json!({}))],
        )
    })
    .await
    .unwrap();
    assert_eq!(
        text(&gone[0]),
        "Faustian is not running. Open Faustian and try again."
    );
}
