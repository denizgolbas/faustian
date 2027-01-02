//! HUB-31: an MCP client outside Faustian (Claude Desktop, Claude Code in a terminal, …) runs
//! `faustiand mcp` with the client token the user gave it (`FAUSTIAN_MCP_TOKEN`). The hub knows
//! it by the token's hash in `remote/clients.json` (v2's file, as v2 wrote it) and lets it do
//! what its grants allow (v2's table), with v2's words for the rest.

mod guard;
mod window;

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
/// The tools a client with v2's default grants (read, message) lists.
const READ_AND_MESSAGE: [&str; 13] = [
    "list_chats",
    "read_chat",
    "send_message",
    "wait_reply",
    "stop",
    "set_chat_flag",
    "list_accounts",
    "list_projects",
    "set_chat_option",
    "get_limits",
    "list_machines",
    "list_mcp_servers",
    "list_chat_mcp_servers",
];
const UNKNOWN: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fc")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// [`opts`] for a connection of `role` (the app's own: `Role::Ui`).
fn as_role(root: &Root, role: faustian_proto::Role) -> HubOpts {
    let mut o = opts(root);
    o.link.role = role;
    o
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
    clients_file(
        root,
        &json!([
            {"id": "d1", "name": "Desk", "hash": hash(DESK), "created": 1, "lastSeen": 0},
            {"id": "b1", "name": "Blind", "hash": hash(BLIND), "created": 1,
                "grants": {"read": false, "message": true, "autoChats": false, "start": false,
                    "permissions": false, "jobs": false, "jobsAdmin": false}},
        ]),
    )
}

/// `remote/clients.json` with `records`, in a private folder, as v2 wrote it.
fn clients_file(root: &Root, records: &Value) -> std::path::PathBuf {
    let dir = root.path().join("remote");
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let file = dir.join("clients.json");
    std::fs::write(&file, records.to_string()).unwrap();
    file
}

/// `faustiand mcp --home <root>` run as an outside client with `env`: initialize, then each of
/// `calls` (`tools/list`, or a tool and its arguments); the answers to them, in order.
fn outside(root: &Root, env: &[(&str, &str)], calls: &[(&str, Value)]) -> Vec<Value> {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_faustiand"));
    cmd.args(["mcp", "--home"]).arg(root.path());
    outside_by(cmd, root, env, calls)
}

/// [`outside`] with the command `cmd` (the one the hub writes for clients, say).
fn outside_by(
    mut cmd: Command,
    root: &Root,
    env: &[(&str, &str)],
    calls: &[(&str, Value)],
) -> Vec<Value> {
    cmd.env_remove("FAUSTIAN_TEAM_TOKEN")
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
    // As a client does: each request's answer read before the next line is written (the server
    // answers each as it ends, so calls that depend on each other go one after the other).
    let mut out = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let mut answers: Vec<Value> = Vec::new();
    for l in &lines {
        writeln!(input, "{l}").unwrap();
        if l.get("id").is_none() {
            continue;
        }
        let answer = out
            .by_ref()
            .map_while(Result::ok)
            .filter_map(|a| serde_json::from_str::<Value>(&a).ok())
            .find(|a| a["id"] == l["id"]);
        match answer {
            Some(a) => answers.push(a),
            None => break,
        }
    }
    drop(input);
    child.wait().unwrap();
    assert_eq!(answers.len(), calls.len() + 1, "{answers:?}");
    answers[1..].iter().map(|a| a["result"].clone()).collect()
}

/// What came on `events`, as text. `some`: there must be something, so the first item is waited
/// for (the hub may hold its pushes back a moment); else what came so far, maybe nothing.
async fn heard(events: &mut faustian_link::EventStream, some: bool) -> String {
    let mut said = String::new();
    if some {
        let first = tokio::time::timeout(Duration::from_secs(10), events.next())
            .await
            .expect("an event within 10 s")
            .expect("the stream is open");
        said.push_str(&format!("{first:?}\n"));
    }
    while let Some(item) = events.try_next() {
        said.push_str(&format!("{item:?}\n"));
    }
    said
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
                    ("start_agent", json!({"prompt": "hi"})),
                    ("list_machines", json!({})),
                    ("list_jobs", json!({})),
                ],
            )
        })
        .await
        .unwrap()
    };
    assert_eq!(names(&r[0]), READ_AND_MESSAGE);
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
    assert_eq!(
        text(&r[3]),
        "team_not_allowed: not allowed: agent.start needs the start grant"
    );
    // v2's tools whose ops are not here yet (g19yb1): the grant first, as for any tool, then
    // what the client is to do, with the item that brings the op.
    assert_eq!(r[4]["isError"], true);
    assert_eq!(
        text(&r[4]),
        "not_yet: list_machines is not in this Faustian yet: other computers come with work \
         item 53q4cd. Nothing was done; trying again will not help until then. Tell the user \
         if the task needs it."
    );
    assert_eq!(
        text(&r[5]),
        "team_not_allowed: not allowed: jobs.list needs the jobs grant"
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
    // Messaging, not reading: the tools of the message grant only.
    assert_eq!(
        names(&blind[0]),
        [
            "send_message",
            "wait_reply",
            "stop",
            "set_chat_flag",
            "set_chat_option"
        ]
    );
    assert_eq!(
        text(&blind[1]),
        "team_not_allowed: not allowed: chats.list needs the read grant"
    );
    let not_connected = "not connected: run \"Faustian: Connect An MCP Client\" in Faustian and set the FAUSTIAN_MCP_TOKEN it gives.";
    // Not known: the tools it would usually have, each saying how to connect (v2).
    assert_eq!(names(&unknown[0]), READ_AND_MESSAGE);
    assert_eq!(text(&unknown[1]), not_connected);
    assert_eq!(unknown[1]["isError"], true);
    assert_eq!(text(&none[0]), not_connected);
    assert!(
        text(&chat_wins[0]) == faustiand::mcp::NOT_RUNNING,
        "{}",
        text(&chat_wins[0])
    );

    // Seen: noted in clients.json, where its token is not; nor anywhere else in the data root,
    // nor in what the hub said to the app.
    // Its chat's start was told: something to search.
    let said = heard(&mut events, true).await;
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

/// The status of `tools/list` posted to the hub's HTTP endpoint at `port` with `token`.
fn http_status(port: u16, token: &str) -> u16 {
    use std::io::Read;
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let head = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n\
         Authorization: Bearer {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).unwrap();
    s.write_all(body.as_bytes()).unwrap();
    let mut got = String::new();
    let _ = s.read_to_string(&mut got);
    got.split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0)
}

/// The port of the hub's HTTP endpoint, once the hub gives it (`hub.status`).
async fn endpoint(c: &HubClient) -> u16 {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let s = c.call_raw("hub.status", json!({})).await.unwrap();
            if let Some(p) = s["mcpPort"].as_u64() {
                return u16::try_from(p).unwrap();
            }
        }
    })
    .await
    .expect("the hub's endpoint")
}

/// A team connection opened with `token` as `faustiand mcp` opens it, and the hub's first answer.
async fn team_conn(
    root: &Root,
    token: &str,
) -> (
    tokio::io::BufReader<tokio::io::ReadHalf<faustian_link::transport::BoxIo>>,
    tokio::io::WriteHalf<faustian_link::transport::BoxIo>,
    Value,
) {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let address = faustiand::team::address(root.path(), &root.address());
    let io = faustian_link::transport::Target::from(address)
        .dial()
        .await
        .unwrap()
        .io;
    let (r, mut w) = tokio::io::split(io);
    let mut r = tokio::io::BufReader::new(r);
    w.write_all(format!("{}\n", json!({"token": token})).as_bytes())
        .await
        .unwrap();
    let mut first = String::new();
    r.read_line(&mut first).await.unwrap();
    (r, w, serde_json::from_str(&first).unwrap())
}

/// The app connects a client (its token given once), changes what it may do and removes it: its
/// open connection is cut at once, and its token opens nothing after. None of it is anyone
/// else's to do, nor a window's that did not start the hub (`proven_window_only`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_connects_changes_and_removes_an_outside_client() {
    use tokio::io::AsyncBufReadExt;
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let mut first = opts(&root);
    let key = window::key_for(&mut first);
    let cli = HubClient::connect(first).await.unwrap();
    let app = HubClient::connect(window::window(
        as_role(&root, faustian_proto::Role::Ui),
        &key,
    ))
    .await
    .unwrap();
    let unproven = HubClient::connect(as_role(&root, faustian_proto::Role::Ui))
        .await
        .unwrap();
    let (_, mut events) = app
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();

    // Not a window's that did not start the hub: the proven window's (plan/19-pencere-kaniti-tr.md
    // §3). The user's terminal has its own way ([`the_users_terminal_lists_clients_and_changes_them_on_an_owner_card`]).
    for (op, args) in [
        ("mcpClients.list", json!({})),
        ("mcpClients.add", json!({"name": "Desk"})),
        ("mcpClients.update", json!({"client": "x", "grants": {}})),
        ("mcpClients.remove", json!({"client": "x"})),
    ] {
        match unproven.call_raw(op, args.clone()).await {
            Err(faustian_link::LinkError::Hub {
                detail: Some(d), ..
            }) => assert_eq!(d["code"], "proven_window_only", "{op}"),
            other => panic!("{op}: {other:?}"),
        }
    }
    unproven.close().await;

    let added = app
        .call_raw("mcpClients.add", json!({"name": "  Desk  "}))
        .await
        .unwrap();
    let token = added["token"].as_str().unwrap().to_string();
    let id = added["id"].as_str().unwrap().to_string();
    assert!(
        token.starts_with("fmcp_") && token.len() > 40,
        "a new token"
    );
    assert_eq!(added["name"], "Desk");
    // What it runs, for the settings the user pastes: the command the hub writes.
    let command = root.path().join("bin").join(if cfg!(windows) {
        "faustian-mcp.cmd"
    } else {
        "faustian-mcp"
    });
    let run: Vec<Value> = if cfg!(windows) {
        vec![json!("cmd"), json!("/c"), json!(command.to_string_lossy())]
    } else {
        vec![json!(command.to_string_lossy())]
    };
    let mut said = vec![added["command"].clone()];
    said.extend(added["args"].as_array().unwrap().iter().cloned());
    assert_eq!(said, run, "{added}");
    assert!(command.is_file(), "the command is there to run");
    let file = root.path().join("remote").join("clients.json");
    let kept = std::fs::read_to_string(&file).unwrap();
    assert!(!kept.contains(&token), "only its hash is kept");
    assert!(kept.contains(&hash(&token)));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let a = app.call_raw("mcpClients.add", json!({"name": " "})).await;
    assert!(a.unwrap_err().to_string().contains("a name is needed"));

    // It reads with its token, as v2's defaults let it.
    let r = {
        let (root, token) = (root.clone(), token.clone());
        tokio::task::spawn_blocking(move || {
            outside(
                &root,
                &[("FAUSTIAN_MCP_TOKEN", &token)],
                &[("tools/list", json!({})), ("list_chats", json!({}))],
            )
        })
        .await
        .unwrap()
    };
    assert_eq!(names(&r[0]), READ_AND_MESSAGE);
    assert_ne!(r[1]["isError"], true, "{}", text(&r[1]));

    // The list: its grants, when it was seen, never a token or a hash.
    let list = app.call_raw("mcpClients.list", json!({})).await.unwrap();
    let row = &list["clients"][0];
    assert_eq!(row["id"], json!(id));
    assert_eq!(row["grants"]["read"], true);
    assert_eq!(row["grants"]["message"], true);
    assert_eq!(row["grants"]["start"], false);
    assert!(row["lastSeen"].as_u64().unwrap() > 0, "{row}");
    assert!(
        row.get("hash").is_none() && row.get("token").is_none(),
        "{row}"
    );

    // Reading taken away: refused at its next call; given back.
    let changed = app
        .call_raw(
            "mcpClients.update",
            json!({"client": id, "grants": {"read": false}}),
        )
        .await
        .unwrap();
    assert_eq!(changed["grants"]["read"], false);
    assert_eq!(changed["grants"]["message"], true, "the others stay");
    let r = {
        let (root, token) = (root.clone(), token.clone());
        tokio::task::spawn_blocking(move || {
            outside(
                &root,
                &[("FAUSTIAN_MCP_TOKEN", &token)],
                &[("list_chats", json!({}))],
            )
        })
        .await
        .unwrap()
    };
    assert_eq!(
        text(&r[0]),
        "team_not_allowed: not allowed: chats.list needs the read grant"
    );
    app.call_raw(
        "mcpClients.update",
        json!({"client": id, "grants": {"read": true}}),
    )
    .await
    .unwrap();

    // Open while it is removed: counted, then cut at once (told first), and nothing after;
    // over HTTP too.
    let (mut r, _w, hello) = team_conn(&root, &token).await;
    assert_eq!(hello["ok"], true, "{hello}");
    let list = app.call_raw("mcpClients.list", json!({})).await.unwrap();
    assert_eq!(list["clients"][0]["online"], 1, "{list}");
    let port = endpoint(&app).await;
    let http = {
        let token = token.clone();
        tokio::task::spawn_blocking(move || http_status(port, &token))
            .await
            .unwrap()
    };
    assert_eq!(http, 200, "its token opens the endpoint");
    app.call_raw("mcpClients.remove", json!({"client": id}))
        .await
        .unwrap();
    let mut bye = String::new();
    tokio::time::timeout(Duration::from_secs(5), r.read_line(&mut bye))
        .await
        .expect("cut at once")
        .unwrap();
    assert!(bye.contains("team_off"), "{bye}");
    let mut rest = String::new();
    let n = tokio::time::timeout(Duration::from_secs(5), r.read_line(&mut rest))
        .await
        .expect("closed")
        .unwrap();
    assert_eq!(n, 0, "the connection ends: {rest}");
    let (_, _, again) = team_conn(&root, &token).await;
    assert!(again["error"].is_object(), "{again}");
    let http = {
        let token = token.clone();
        tokio::task::spawn_blocking(move || http_status(port, &token))
            .await
            .unwrap()
    };
    assert_eq!(http, 401, "nor the endpoint");
    assert_eq!(
        app.call_raw("mcpClients.list", json!({})).await.unwrap()["clients"],
        json!([])
    );
    assert!(
        !std::fs::read_to_string(&file)
            .unwrap()
            .contains(&hash(&token))
    );
    let r = {
        let (root, token) = (root.clone(), token.clone());
        tokio::task::spawn_blocking(move || {
            outside(
                &root,
                &[("FAUSTIAN_MCP_TOKEN", &token)],
                &[("list_chats", json!({}))],
            )
        })
        .await
        .unwrap()
    };
    assert_eq!(
        text(&r[0]),
        "not connected: run \"Faustian: Connect An MCP Client\" in Faustian and set the FAUSTIAN_MCP_TOKEN it gives."
    );
    let missing = app
        .call_raw("mcpClients.remove", json!({"client": id}))
        .await;
    assert!(missing.unwrap_err().to_string().contains("no such client"));

    // The token was in the answer that made it and nowhere else: no file, no event.
    let said = heard(&mut events, false).await;
    assert!(!said.contains(&token), "the token in the events");
    let mut all = Vec::new();
    files(root.path(), &mut all);
    for (path, body) in &all {
        assert!(!body.contains(&token), "the token in {path}");
    }
    drop(cli);
    app.call_raw("hub.stop", json!({})).await.unwrap();
}

/// The grants of v2's table an outside client may hold here, each once allowed and once refused
/// (permissions: the test after this one; jobs and jobsAdmin have no tool in this version):
/// `read` lists, reads and sees accounts and projects; `message` sends (in its own name, the answer in the call or kept for
/// wait_reply), stops, marks and sets; `autoChats` is needed for a chat that runs without
/// permission questions; `start` starts an agent with the account and in the folder it names
/// (start without it: the first test). `create_project` is never a client's.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_outside_client_messages_starts_stops_marks_and_sets_as_its_grants_allow() {
    const READER: &str = "7a1c3e5b9d2f4a6c8e0b1d3f5a7c9e2b4d6f8a0c1e3b5d7f9a2c4e6b8d0f1a3c";
    const AUTO: &str = "e9b7d5c3a1f8e6d4b2c0a9f7e5d3b1c8a6f4e2d0b9c7a5e3f1d8b6c4a2e0f9d7";
    const STARTER: &str = "4f2d8b6a0c9e7f5d3b1a8c6e4f2d0b9a7c5e3f1d8b6a4c2e0f9d7b5a3c1e8f6d";
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let off = json!({"read": true, "message": false, "autoChats": false, "start": false,
        "permissions": false, "jobs": false, "jobsAdmin": false});
    let mut auto = off.clone();
    auto["message"] = json!(true);
    auto["autoChats"] = json!(true);
    let mut starts = off.clone();
    starts["start"] = json!(true);
    clients_file(
        &root,
        &json!([
            {"id": "d1", "name": "Desk", "hash": hash(DESK), "created": 1},
            {"id": "r1", "name": "Reader", "hash": hash(READER), "created": 1, "grants": off},
            {"id": "a1", "name": "Auto", "hash": hash(AUTO), "created": 1, "grants": auto},
            {"id": "s1", "name": "Starter", "hash": hash(STARTER), "created": 1,
                "grants": starts},
        ]),
    );
    // The hub `c` starts takes the app's connection as its proven window.
    let mut first = opts(&root);
    let key = window::key_for(&mut first);
    let c = HubClient::connect(first).await.unwrap();
    let app = HubClient::connect(window::window(
        as_role(&root, faustian_proto::Role::Ui),
        &key,
    ))
    .await
    .unwrap();
    let folder = dir.path().join("w");
    std::fs::create_dir_all(&folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(),
                "prompt": "hello", "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let idle = |p: &Value| {
        p["meta"]["state"] == "idle"
            && p["items"]
                .as_array()
                .is_some_and(|i| i.iter().any(|i| i["kind"] == "agent"))
    };
    page_until(&c, &chat, idle).await;
    let run = |token: &'static str, calls: Vec<(&'static str, Value)>| {
        let root = root.clone();
        tokio::task::spawn_blocking(move || {
            outside(&root, &[("FAUSTIAN_MCP_TOKEN", token)], &calls)
        })
    };

    // message: sent in its own name and answered in the call; sent without waiting, the answer
    // is kept for its wait_reply; a stop; a mark; a setting.
    let r = run(
        DESK,
        vec![
            (
                "send_message",
                json!({"chat": chat, "text": "from the desk", "wait": true}),
            ),
            (
                "send_message",
                json!({"chat": chat, "text": "later please"}),
            ),
        ],
    )
    .await
    .unwrap();
    let answered = &r[0]["structuredContent"];
    assert_eq!(answered["status"], "answered", "{}", text(&r[0]));
    assert!(
        answered["answer"]
            .as_str()
            .unwrap()
            .starts_with("echo: from the desk"),
        "its words as written: {answered}"
    );
    let later = &r[1]["structuredContent"];
    assert_eq!(
        later["note"],
        "Call wait_reply with this messageId for the reply."
    );
    let id = later["messageId"].as_str().unwrap().to_string();
    page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle"
            && p["items"].as_array().is_some_and(|i| {
                i.iter().any(|i| {
                    i["kind"] == "agent"
                        && i["text"].as_str().unwrap_or("").contains("later please")
                })
            })
    })
    .await;
    let page = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap();
    assert!(
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["kind"] == "user" && i["label"] == "Desk (MCP)"),
        "the chat shows whose message it is: {page}"
    );
    let r = run(
        DESK,
        vec![
            ("wait_reply", json!({"messageId": id})),
            ("wait_reply", json!({"messageId": id})),
            ("stop", json!({"chat": chat})),
            (
                "set_chat_flag",
                json!({"chat": chat, "flag": "starred", "on": true}),
            ),
            ("set_chat_option", json!({"chat": chat, "mode": "plan"})),
            ("list_accounts", json!({})),
            ("list_projects", json!({})),
            (
                "create_project",
                json!({"folder": folder.to_string_lossy(), "title": "x"}),
            ),
        ],
    )
    .await
    .unwrap();
    let kept = &r[0]["structuredContent"];
    assert_eq!(kept["status"], "answered", "{}", text(&r[0]));
    assert!(
        kept["answer"].as_str().unwrap().contains("later please"),
        "{kept}"
    );
    assert!(
        text(&r[1]).starts_with("team_unknown_message"),
        "given once: {}",
        text(&r[1])
    );
    for (n, tool) in [
        (2, "stop"),
        (3, "set_chat_flag"),
        (4, "set_chat_option"),
        (5, "list_accounts"),
        (6, "list_projects"),
    ] {
        assert_ne!(r[n]["isError"], true, "{tool}: {}", text(&r[n]));
    }
    assert_eq!(
        text(&r[7]),
        "team_not_allowed: not allowed: project.create needs the projects grant"
    );
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == json!(chat))
        .unwrap()
        .clone();
    assert_eq!(row["starred"], true, "{row}");

    // read without message: it reads, sees accounts and projects; it may not send, stop, mark
    // or set.
    let r = run(
        READER,
        vec![
            ("tools/list", json!({})),
            ("list_accounts", json!({})),
            ("send_message", json!({"chat": chat, "text": "x"})),
            ("wait_reply", json!({"messageId": "1"})),
            ("stop", json!({"chat": chat})),
            (
                "set_chat_flag",
                json!({"chat": chat, "flag": "starred", "on": false}),
            ),
            ("set_chat_option", json!({"chat": chat, "mode": "default"})),
        ],
    )
    .await
    .unwrap();
    assert_eq!(
        names(&r[0]),
        [
            "list_chats",
            "read_chat",
            "list_accounts",
            "list_projects",
            "get_limits",
            "list_machines",
            "list_mcp_servers",
            "list_chat_mcp_servers"
        ]
    );
    assert_ne!(r[1]["isError"], true, "{}", text(&r[1]));
    for (n, op) in [
        (2, "chat.send"),
        (3, "reply.wait"),
        (4, "chat.stop"),
        (5, "chat.flag"),
        (6, "chat.setOption"),
    ] {
        assert_eq!(
            text(&r[n]),
            format!("team_not_allowed: not allowed: {op} needs the message grant")
        );
    }

    // autoChats: a chat that runs without permission questions takes a message or a setting
    // only from a client that has it.
    app.call_raw(
        "chat.autoApprove",
        json!({"chat": chat, "on": true, "confirmed": "yes"}),
    )
    .await
    .unwrap();
    let r = run(
        DESK,
        vec![
            ("send_message", json!({"chat": chat, "text": "x"})),
            ("set_chat_option", json!({"chat": chat, "mode": "default"})),
        ],
    )
    .await
    .unwrap();
    assert!(
        text(&r[0]).starts_with("team_automatic_chat: ")
            && text(&r[0]).ends_with("messaging it needs the autoChats grant."),
        "{}",
        text(&r[0])
    );
    assert!(
        text(&r[1]).ends_with("changing it needs the autoChats grant."),
        "{}",
        text(&r[1])
    );
    let r = run(
        AUTO,
        vec![(
            "send_message",
            json!({"chat": chat, "text": "auto ok", "wait": true}),
        )],
    )
    .await
    .unwrap();
    assert_eq!(
        r[0]["structuredContent"]["status"],
        "answered",
        "{}",
        text(&r[0])
    );
    // Nor in a mode that acts without asking, automatic approval off (v2's mcp-agents: "...nor
    // one in an automatic mode").
    app.call_raw("chat.autoApprove", json!({"chat": chat, "on": false}))
        .await
        .unwrap();
    app.call_raw(
        "chat.option",
        json!({"chat": chat, "option": "mode", "value": "bypassPermissions", "confirmed": "yes"}),
    )
    .await
    .unwrap();
    let r = run(
        DESK,
        vec![("send_message", json!({"chat": chat, "text": "x"}))],
    )
    .await
    .unwrap();
    assert!(
        text(&r[0]).starts_with("team_automatic_chat: "),
        "{}",
        text(&r[0])
    );
    app.call_raw(
        "chat.option",
        json!({"chat": chat, "option": "mode", "value": "default"}),
    )
    .await
    .unwrap();

    // start (without message): an agent with the account and in the folder it names, any
    // folder but Faustian's own data; its first message the client's, answered in the call.
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let r = run(
        STARTER,
        vec![
            ("tools/list", json!({})),
            (
                "start_agent",
                json!({"account": "claude", "folder": elsewhere.to_string_lossy(),
                    "prompt": "begin here", "wait": true}),
            ),
            (
                "start_agent",
                json!({"folder": elsewhere.to_string_lossy(), "prompt": "x"}),
            ),
            (
                "start_agent",
                json!({"account": "claude", "folder": root.path().join("remote").to_string_lossy(),
                    "prompt": "x"}),
            ),
            ("send_message", json!({"chat": chat, "text": "x"})),
        ],
    )
    .await
    .unwrap();
    assert!(
        names(&r[0]).contains(&"start_agent".to_string()),
        "{:?}",
        names(&r[0])
    );
    let started = &r[1]["structuredContent"];
    assert_eq!(started["status"], "answered", "{}", text(&r[1]));
    assert!(
        started["answer"]
            .as_str()
            .unwrap()
            .starts_with("echo: begin here"),
        "its words as written: {started}"
    );
    assert!(
        text(&r[2]).ends_with(": agent.start: account is required"),
        "v2's words: {}",
        text(&r[2])
    );
    assert!(
        text(&r[3]).starts_with("team_folder_outside: ")
            && text(&r[3]).contains("Faustian's own data"),
        "{}",
        text(&r[3])
    );
    assert_eq!(
        text(&r[4]),
        "team_not_allowed: not allowed: chat.send needs the message grant"
    );
    let new = started["chat"].as_str().unwrap();
    let page = c
        .call_raw("chat.page", json!({"chat": new, "tail": 200}))
        .await
        .unwrap();
    assert_eq!(
        Path::new(page["meta"]["cwd"].as_str().unwrap()),
        faustiand::places::real(&elsewhere),
        "{page}"
    );
    let items = page["items"].as_array().unwrap();
    assert!(
        items
            .iter()
            .any(|i| i["code"] == "started_by_client" && i["args"]["name"] == "Starter (MCP)"),
        "its head says who started it: {page}"
    );
    assert!(
        items
            .iter()
            .any(|i| i["kind"] == "user" && i["label"] == "Starter (MCP)"),
        "{page}"
    );
    // link-hub 10 (v2: an outside agent's start has its name and no key): the list says who
    // started it, by name, with no chat; the app's list and the client's list_chats alike.
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == json!(new))
        .unwrap();
    assert_eq!(row["startedBy"], json!({"name": "Starter (MCP)"}), "{row}");
    let r = run(STARTER, vec![("list_chats", json!({}))]).await.unwrap();
    let row = r[0]["structuredContent"]["chats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["chat"] == json!(new))
        .cloned()
        .unwrap_or_else(|| panic!("{}", text(&r[0])));
    assert_eq!(row["startedBy"], json!({"name": "Starter (MCP)"}), "{row}");
    drop(c);
    app.call_raw("hub.stop", json!({})).await.unwrap();
}

/// The command an outside client keeps (`R/bin/faustian-mcp`, `.cmd` on Windows), as the hub
/// writes it at each start: owner-only, with no token or account data in it, only this build's
/// path and its `mcp --home R` call, written again when it says something else. Through it a
/// client with its token reads, messages and starts, before and after the hub starts again; without a token it is told how to connect,
/// and the HTTP endpoint answers 401.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_outside_client_messages_and_starts_through_the_command_the_hub_writes() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let both = json!({"read": true, "message": true, "autoChats": false, "start": true,
        "permissions": false, "jobs": false, "jobsAdmin": false});
    clients_file(
        &root,
        &json!([{"id": "d1", "name": "Desk", "hash": hash(DESK), "created": 1, "grants": both}]),
    );
    let folder = dir.path().join("w");
    std::fs::create_dir_all(&folder).unwrap();
    let command = root.path().join("bin").join(if cfg!(windows) {
        "faustian-mcp.cmd"
    } else {
        "faustian-mcp"
    });
    let run = |calls: Vec<(&'static str, Value)>, token: Option<&'static str>| {
        let root = root.clone();
        let command = command.clone();
        tokio::task::spawn_blocking(move || {
            let env: Vec<(&str, &str)> = token
                .map(|t| vec![("FAUSTIAN_MCP_TOKEN", t)])
                .unwrap_or_default();
            outside_by(Command::new(&command), &root, &env, &calls)
        })
    };
    for round in ["first", "again"] {
        let c = HubClient::connect(opts(&root)).await.unwrap();
        let text_of = std::fs::read_to_string(&command)
            .unwrap_or_else(|e| panic!("{round}: the hub wrote no command: {e}"));
        assert!(
            text_of.contains(env!("CARGO_BIN_EXE_faustiand"))
                && text_of.contains(&root.path().to_string_lossy().to_string()),
            "{round}: {text_of}"
        );
        for secret in [DESK, &hash(DESK), "FAUSTIAN_MCP_TOKEN="] {
            assert!(
                !text_of.contains(secret),
                "{round}: a secret in the command"
            );
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&command), 0o700, "{round}");
            assert_eq!(mode(command.parent().unwrap()), 0o700, "{round}");
        }
        let r = run(
            vec![
                ("list_chats", json!({})),
                (
                    "start_agent",
                    json!({"account": "claude", "folder": folder.to_string_lossy(),
                        "prompt": format!("start {round}"), "wait": true}),
                ),
            ],
            Some(DESK),
        )
        .await
        .unwrap();
        assert_ne!(r[0]["isError"], true, "{round}: {}", text(&r[0]));
        let started = &r[1]["structuredContent"];
        assert_eq!(started["status"], "answered", "{round}: {}", text(&r[1]));
        let chat = started["chat"].as_str().unwrap().to_string();
        let r = run(
            vec![(
                "send_message",
                json!({"chat": chat, "text": format!("message {round}"), "wait": true}),
            )],
            Some(DESK),
        )
        .await
        .unwrap();
        let answered = &r[0]["structuredContent"];
        assert_eq!(answered["status"], "answered", "{round}: {}", text(&r[0]));
        assert!(
            answered["answer"]
                .as_str()
                .unwrap()
                .starts_with(&format!("echo: message {round}")),
            "{round}: {answered}"
        );
        // Without a token: told how to connect; the endpoint, 401.
        let r = run(vec![("list_chats", json!({}))], None).await.unwrap();
        assert_eq!(
            text(&r[0]),
            faustiand::mcp::OUTSIDE_NOT_CONNECTED,
            "{round}"
        );
        let port = endpoint(&c).await;
        let status = tokio::task::spawn_blocking(move || http_status(port, ""))
            .await
            .unwrap();
        assert_eq!(status, 401, "{round}");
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
        // An old build's command (or one changed by hand): the next start writes it again.
        std::fs::write(&command, "stale").unwrap();
    }
}

/// The permissions grant (v2's answer_permission, outside clients only): with it a client lists
/// the tool, reads the open question's item id with read_chat (v2's page `permission`) and answers an agent's open permission question "allow once" or "reject once", the
/// card saying who decided it; never "always" (the user's choice), never what is no open
/// question. Without it, refused; an agent never has the tool.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_outside_client_answers_a_permission_question_as_its_grants_allow() {
    const KEEPER: &str = "6c4a2e0f8d6b4a2c0e8f6d4b2a0c8e6f4d2b0a8c6e4f2d0b8a6c4e2f0d8b6a4c";
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let keeper = json!({"read": true, "message": false, "autoChats": false, "start": false,
        "permissions": true, "jobs": false, "jobsAdmin": false});
    clients_file(
        &root,
        &json!([
            {"id": "d1", "name": "Desk", "hash": hash(DESK), "created": 1},
            {"id": "k1", "name": "Keeper", "hash": hash(KEEPER), "created": 1, "grants": keeper},
        ]),
    );
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let folder = dir.path().join("w");
    std::fs::create_dir_all(&folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(),
                "prompt": "permission-forever please"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let asked = page_until(&c, &chat, |p| {
        p["items"].as_array().is_some_and(|i| {
            i.iter()
                .any(|i| i["kind"] == "permission" && i["state"] == "open")
        })
    })
    .await;
    let card = asked["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "permission")
        .unwrap()
        .clone();
    let item = card["id"].as_str().unwrap().to_string();
    let option = |kind: &str| {
        card["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["kind"] == kind)
            .unwrap_or_else(|| panic!("no {kind} option: {card}"))["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (once, always) = (option("allow_once"), option("allow_always"));
    let user_item = asked["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "user")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let run = |token: &'static str, calls: Vec<(&'static str, Value)>| {
        let root = root.clone();
        tokio::task::spawn_blocking(move || {
            outside(&root, &[("FAUSTIAN_MCP_TOKEN", token)], &calls)
        })
    };
    let answer = |item: &str, option: &str| json!({"chat": chat, "item": item, "option": option});

    // Without the grant: no tool, and refused.
    let r = run(
        DESK,
        vec![
            ("tools/list", json!({})),
            ("answer_permission", answer(&item, &once)),
            ("read_chat", json!({"chat": chat})),
        ],
    )
    .await
    .unwrap();
    assert!(!names(&r[0]).contains(&"answer_permission".to_string()));
    let page = &r[2]["structuredContent"];
    assert!(
        page["items"].is_array() && page.get("permission").is_none(),
        "no question without the grant: {page}"
    );
    assert_eq!(
        text(&r[1]),
        "team_not_allowed: not allowed: permission.answer needs the permissions grant"
    );

    // With it, read_chat gives the open question, as v2's page did: its id is what the client
    // answers, with its options.
    let r = run(KEEPER, vec![("read_chat", json!({"chat": chat}))])
        .await
        .unwrap();
    let q = &r[0]["structuredContent"]["permission"];
    assert_eq!(q["id"], json!(item), "{}", text(&r[0]));
    let kinds: Vec<&str> = q["options"]
        .as_array()
        .unwrap_or_else(|| panic!("no options: {q}"))
        .iter()
        .map(|o| o["kind"].as_str().unwrap_or(""))
        .collect();
    assert!(kinds.contains(&"allow_once"), "{q}");
    assert!(
        q["options"][0]["label"].is_string() && q["title"].is_string(),
        "{q}"
    );

    // With it: never "always", never what is no open question; "allow once", decided by it.
    let r = run(
        KEEPER,
        vec![
            ("tools/list", json!({})),
            ("answer_permission", answer(&item, &always)),
            ("answer_permission", answer(&user_item, &once)),
            ("answer_permission", answer(&item, "nope")),
            ("answer_permission", answer(&item, &once)),
            ("answer_permission", answer(&item, &once)),
        ],
    )
    .await
    .unwrap();
    assert_eq!(
        names(&r[0]),
        [
            "list_chats",
            "read_chat",
            "list_accounts",
            "list_projects",
            "get_limits",
            "list_machines",
            "answer_permission",
            "list_mcp_servers",
            "list_chat_mcp_servers"
        ]
    );
    assert!(
        text(&r[1]).starts_with("team_option_once: "),
        "{}",
        text(&r[1])
    );
    assert!(
        text(&r[2]).starts_with("team_no_question: "),
        "{}",
        text(&r[2])
    );
    assert!(
        text(&r[3]).starts_with("team_no_option: "),
        "{}",
        text(&r[3])
    );
    let decided = &r[4]["structuredContent"];
    assert_eq!(
        (&decided["decision"], &decided["decidedBy"]),
        (&json!("allow_once"), &json!("Keeper (MCP)")),
        "{}",
        text(&r[4])
    );
    assert!(
        text(&r[5]).starts_with("team_no_question: "),
        "answered once: {}",
        text(&r[5])
    );
    let done = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle"
            && p["items"].as_array().is_some_and(|i| {
                i.iter().any(|i| {
                    i["kind"] == "agent" && i["text"].as_str().unwrap_or("").contains("(allowed)")
                })
            })
    })
    .await;
    let card = done["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == json!(item))
        .unwrap()
        .clone();
    assert_eq!(
        (&card["decision"], &card["decidedBy"]),
        (&json!("allow_once"), &json!("Keeper (MCP)")),
        "{card}"
    );
    c.call_raw("hub.stop", json!({})).await.unwrap();
}

/// [`opts`] for a connection of `role` whose hello carries `token` (`FAUSTIAN_TOKEN`).
fn with_token(root: &Root, role: faustian_proto::Role, token: &str) -> HubOpts {
    let mut o = as_role(root, role);
    o.link.token = Some(token.to_string());
    o
}

/// A call's refusal, as text (an answer where one was refused: a failure).
async fn refused(c: &HubClient, op: &str, args: Value) -> String {
    match c.call_raw(op, args).await {
        Ok(v) => panic!("{op} was answered: {v}"),
        Err(e) => e.to_string(),
    }
}

/// CLI-1.13: a connection to the hub's own socket whose hello carries an outside client's token
/// is that client, and nothing more: its team ops under its grants, whatever role it claims;
/// every other op refused. A token that is no client's is refused at every call, as v2's hub
/// does, never let in with the rights of a connection with no token, and its connection stays
/// open; a client the user removes is cut at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hub_connection_with_a_client_token_is_that_client_and_nothing_more() {
    use faustian_proto::Role;
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    v2_clients(&root);
    let app = HubClient::connect(window::proven(as_role(&root, Role::Ui)))
        .await
        .unwrap();
    let folder = dir.path().join("w");
    std::fs::create_dir_all(&folder).unwrap();
    let r = app
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(),
                "prompt": "hello from the user", "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    page_until(&app, &chat, |p| {
        p["meta"]["state"] == "idle"
            && p["items"]
                .as_array()
                .is_some_and(|i| i.iter().any(|i| i["kind"] == "agent"))
    })
    .await;

    // Desk (reading and messaging), on a connection that says it is the app.
    let desk = HubClient::connect(with_token(&root, Role::Ui, DESK))
        .await
        .unwrap();
    let me = desk.call_raw("whoami", json!({})).await.unwrap();
    assert_eq!(me["role"], "client", "{me}");
    assert_eq!(me["name"], "Desk (MCP)", "{me}");
    assert_eq!(me["grants"], json!(["read", "message"]), "{me}");
    let list = desk.call_raw("team.list", json!({})).await.unwrap();
    assert!(
        list["chats"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|r| r["chat"] == json!(chat))),
        "{list}"
    );
    let read = desk
        .call_raw("team.read", json!({"chat": chat}))
        .await
        .unwrap();
    assert!(read.to_string().contains("hello from the user"), "{read}");
    // A grant it does not have.
    let e = refused(&desk, "team.start", json!({"prompt": "hi"})).await;
    assert!(
        e.contains("not allowed: agent.start needs the start grant"),
        "{e}"
    );
    // Nothing but the team ops, whatever its grants and its role: not the app's own ops, not
    // what a connection with no token reads.
    for (op, args) in [
        ("chats.list", json!({})),
        ("accounts.list", json!({})),
        ("chat.page", json!({"chat": chat, "tail": 5})),
        ("chat.send", json!({"chat": chat, "text": "hi"})),
        (
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(),
            "prompt": "hi"}),
        ),
        ("mcpClients.list", json!({})),
        ("reach.set", json!({})),
        ("hub.stop", json!({})),
    ] {
        let e = refused(&desk, op, args).await;
        assert!(
            e.contains(&format!(
                "not allowed: {op} is not open to an outside client"
            )),
            "{op}: {e}"
        );
    }

    // An item's question is the user's to answer (v2's words), whatever the connection says it
    // is.
    let e = refused(&desk, "item.answer", json!({"item": "x", "answer": "Yes."})).await;
    assert!(e.contains("not allowed: only the user answers"), "{e}");

    // Blind may not read.
    let blind = HubClient::connect(with_token(&root, Role::Client, BLIND))
        .await
        .unwrap();
    let e = refused(&blind, "team.list", json!({})).await;
    assert!(
        e.contains("not allowed: chats.list needs the read grant"),
        "{e}"
    );

    // A token that is no client's (one the hub does not know, a chat's): every call refused with
    // NOT_CONNECTED, before its op is looked at, and nothing done; the connection stays open, as
    // v2's hub keeps it, so a client that calls right after its hello reads why.
    let chat_token = {
        let s: Value =
            serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap())
                .unwrap();
        s[0]["env"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == "FAUSTIAN_TEAM_TOKEN")
            .and_then(|e| e["value"].as_str())
            .unwrap()
            .to_string()
    };
    let chats_before = app.call_raw("chats.list", json!({})).await.unwrap();
    let open = |s: Value| s["clients"].as_u64().unwrap();
    let open_before = open(app.call_raw("hub.status", json!({})).await.unwrap());
    let mut kept = Vec::new();
    for (token, what) in [
        (UNKNOWN, "an unknown token"),
        (chat_token.as_str(), "a chat's token"),
    ] {
        let c = HubClient::connect(with_token(&root, Role::Ui, token))
            .await
            .unwrap_or_else(|e| panic!("{what}: not let in to be refused: {e}"));
        for (op, args) in [
            ("chats.list", json!({})),
            ("whoami", json!({})),
            ("team.list", json!({})),
            (
                "team.send",
                json!({"chat": chat, "text": "from a stale token"}),
            ),
            (
                "chat.send",
                json!({"chat": chat, "text": "from a stale token"}),
            ),
            (
                "agent.start",
                json!({"account": "claude", "folder": folder.to_string_lossy(),
                    "prompt": "from a stale token"}),
            ),
            ("no.such.op", json!({})),
            // Asked again: still open, still refused.
            ("chats.list", json!({})),
        ] {
            match c.call_raw(op, args).await {
                Err(faustian_link::LinkError::Hub {
                    code: Some(faustian_proto::ErrorCode::NotConnected),
                    message,
                    ..
                }) => {
                    assert!(message.contains("not connected"), "{what} {op}: {message}");
                    for secret in [
                        token,
                        &*folder.to_string_lossy(),
                        &*root.path().to_string_lossy(),
                        "claude",
                    ] {
                        assert!(!message.contains(secret), "{what} {op}: {message}");
                    }
                }
                other => panic!("{what} {op}: not refused on its own: {other:?}"),
            }
        }
        // All on the one connection it opened.
        assert_eq!(c.link().stats().connections, 1, "{what}: redialled");
        kept.push(c);
    }
    // The hub still has both open: it closed neither.
    let open_now = open(app.call_raw("hub.status", json!({})).await.unwrap());
    assert_eq!(open_now, open_before + 2, "the hub closed a connection");
    for c in kept {
        c.close().await;
    }
    // Nothing was done on them: no chat started, nothing written in the chat.
    let chats_after = app.call_raw("chats.list", json!({})).await.unwrap();
    let keys = |l: &Value| -> Vec<Value> {
        l.as_array()
            .unwrap()
            .iter()
            .map(|r| r["key"].clone())
            .collect()
    };
    assert_eq!(keys(&chats_before), keys(&chats_after));
    let page = app
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    assert!(!page.to_string().contains("from a stale token"), "{page}");

    // One the app adds works until the app removes it: then it is cut at once.
    let added = app
        .call_raw("mcpClients.add", json!({"name": "Pad"}))
        .await
        .unwrap();
    let pad_token = added["token"].as_str().unwrap().to_string();
    let pad = HubClient::connect(with_token(&root, Role::Client, &pad_token))
        .await
        .unwrap();
    pad.call_raw("team.list", json!({})).await.unwrap();
    let online = app.call_raw("mcpClients.list", json!({})).await.unwrap();
    let row = online["clients"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == added["id"])
        .unwrap_or_else(|| panic!("{online}"))
        .clone();
    assert_eq!(row["online"], 1, "it is counted while it is open: {row}");
    app.call_raw("mcpClients.remove", json!({"client": added["id"]}))
        .await
        .unwrap();
    let e = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Err(e) = pad.call_raw("team.list", json!({})).await {
                return e.to_string();
            }
        }
    })
    .await
    .expect("cut within 5 s");
    assert!(e.contains("not connected"), "{e}");

    // A connection with no token is as it was.
    app.call_raw("chats.list", json!({})).await.unwrap();
    app.call_raw("hub.stop", json!({})).await.unwrap();
    let said = std::fs::read_to_string(root.log_file()).unwrap();
    for t in [
        DESK,
        BLIND,
        UNKNOWN,
        chat_token.as_str(),
        pad_token.as_str(),
    ] {
        assert!(!said.contains(t), "a token in the hub's log");
    }
}

/// plan/18: an agent reads the limit registry with get_limits, with its chat's own token, and
/// so does an outside client with the read grant: the rows `limits.list` gives the app, or the
/// one named; one that is not there is said so. One without the read grant has no such tool.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_and_an_outside_client_read_the_limits_with_get_limits() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    v2_clients(&root);
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let folder = dir.path().join("w");
    std::fs::create_dir_all(&folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(),
                "prompt": "hello", "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    page_until(&c, &chat, |p| p["meta"]["state"] == "idle").await;
    let given: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap()).unwrap();
    let env_of = |name: &str| {
        given[0]["env"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == name)
            .and_then(|e| e["value"].as_str())
            .unwrap()
            .to_string()
    };
    let (token, address) = (
        env_of("FAUSTIAN_TEAM_TOKEN"),
        env_of("FAUSTIAN_TEAM_ADDRESS"),
    );
    let all = c.call_raw("limits.list", json!({})).await.unwrap();
    let key = all["limits"][0]["key"].as_str().unwrap().to_string();

    let calls = [
        ("tools/list", json!({})),
        ("get_limits", json!({})),
        ("get_limits", json!({"key": key})),
        ("get_limits", json!({"key": "nope.nothing"})),
    ];
    let (agent, desk, blind) = tokio::task::spawn_blocking({
        let root = root.clone();
        move || {
            (
                outside(
                    &root,
                    &[
                        ("FAUSTIAN_TEAM_TOKEN", &token),
                        ("FAUSTIAN_TEAM_ADDRESS", &address),
                    ],
                    &calls,
                ),
                outside(&root, &[("FAUSTIAN_MCP_TOKEN", DESK)], &calls),
                outside(
                    &root,
                    &[("FAUSTIAN_MCP_TOKEN", BLIND)],
                    &[("tools/list", json!({})), ("get_limits", json!({}))],
                ),
            )
        }
    })
    .await
    .unwrap();
    for (who, r) in [("the agent", &agent), ("Desk", &desk)] {
        assert!(names(&r[0]).contains(&"get_limits".to_string()), "{who}");
        assert_eq!(r[1]["structuredContent"], all, "{who}: every limit");
        let one = r[2]["structuredContent"]["limits"].as_array().unwrap();
        assert_eq!(one.len(), 1, "{who}");
        assert_eq!(one[0]["key"], json!(key), "{who}");
        assert_eq!(r[3]["isError"], true, "{who}");
        assert!(
            text(&r[3]).starts_with("team_no_limit: There is no limit \"nope.nothing\""),
            "{who}: {}",
            text(&r[3])
        );
    }
    assert!(!names(&blind[0]).contains(&"get_limits".to_string()));
    assert_eq!(
        text(&blind[1]),
        "team_not_allowed: not allowed: limits.list needs the read grant"
    );
    c.call_raw("hub.stop", json!({})).await.unwrap();
}

/// The open `set_limit` card in `chat`, once it is there.
async fn limit_card(c: &HubClient, chat: &str) -> Value {
    let p =
        page_until(c, chat, |p| {
            p["items"].as_array().unwrap().iter().any(|i| {
                i["kind"] == "permission" && i["code"] == "set_limit" && i["state"] == "open"
            })
        })
        .await;
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|i| i["kind"] == "permission" && i["code"] == "set_limit" && i["state"] == "open")
        .cloned()
        .unwrap()
}

/// plan/18 §2: an agent changes a limit with set_limit, with its chat's token: a neutral one at
/// once; a protective or security one only as the user answers its card in the agent's chat
/// (allowed: changed; denied: refused, nothing written), each in the agent's words. An outside
/// client has no such tool, whatever its grants (it has no chat of its own for the card).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_changes_a_limit_with_set_limit_and_an_outside_client_cannot() {
    const FULL: &str = "7c2e9a4f1b8d3e6a0c5f2b9e4d7a1c8f3b6e0d5a2c9f4b7e1d8a3c6f0b5e2d9a";
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    clients_file(
        &root,
        &json!([
            {"id": "d1", "name": "Desk", "hash": hash(DESK), "created": 1},
            {"id": "f1", "name": "Full", "hash": hash(FULL), "created": 1,
                "grants": {"read": true, "message": true, "autoChats": true, "start": true,
                    "permissions": true, "jobs": true, "jobsAdmin": true}},
        ]),
    );
    // The app's own connection, the proven window: the only one that answers a card.
    let c = HubClient::connect(window::proven(as_role(&root, faustian_proto::Role::Ui)))
        .await
        .unwrap();
    let folder = dir.path().join("w");
    std::fs::create_dir_all(&folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(),
                "prompt": "hello", "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    page_until(&c, &chat, |p| p["meta"]["state"] == "idle").await;
    let given: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap()).unwrap();
    let env_of = |name: &str| {
        given[0]["env"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == name)
            .and_then(|e| e["value"].as_str())
            .unwrap()
            .to_string()
    };
    let (token, address) = (
        env_of("FAUSTIAN_TEAM_TOKEN"),
        env_of("FAUSTIAN_TEAM_ADDRESS"),
    );

    let agent = tokio::task::spawn_blocking({
        let root = root.clone();
        move || {
            outside(
                &root,
                &[
                    ("FAUSTIAN_TEAM_TOKEN", &token),
                    ("FAUSTIAN_TEAM_ADDRESS", &address),
                ],
                &[
                    ("tools/list", json!({})),
                    ("set_limit", json!({"key": "ui.fontSize", "value": 15})),
                    ("set_limit", json!({"key": "ui.fontSize", "value": 99})),
                    ("set_limit", json!({"key": "nope.nothing", "value": 1})),
                    ("set_limit", json!({"key": "ui.fontSize", "chat": "x"})),
                    (
                        "set_limit",
                        json!({"key": "agents.messagesPerHour", "value": 100}),
                    ),
                    (
                        "set_limit",
                        json!({"key": "crash.send", "choice": "always"}),
                    ),
                ],
            )
        }
    });
    // The user allows the protective change and denies the security one.
    let answer =
        |card: &Value, option: &str| json!({"chat": chat, "item": card["id"], "option": option});
    let k = limit_card(&c, &chat).await;
    assert_eq!(k["args"]["key"], "agents.messagesPerHour", "{k}");
    c.call_raw("permission.answer", answer(&k, "allow"))
        .await
        .unwrap();
    let g = limit_card(&c, &chat).await;
    assert_eq!(g["args"]["key"], "crash.send", "{g}");
    c.call_raw("permission.answer", answer(&g, "reject"))
        .await
        .unwrap();
    let r = tokio::time::timeout(Duration::from_secs(60), agent)
        .await
        .expect("the agent's calls end")
        .unwrap();

    assert!(names(&r[0]).contains(&"set_limit".to_string()));
    let set = r[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "set_limit")
        .unwrap();
    assert_eq!(set["inputSchema"]["required"], json!(["key"]));
    assert_eq!(set["annotations"]["readOnlyHint"], false);
    assert_eq!(r[1]["structuredContent"]["limit"]["key"], "ui.fontSize");
    assert_eq!(
        r[1]["structuredContent"]["limit"]["parts"][0]["value"], 15,
        "a neutral limit at once: {}",
        r[1]
    );
    for (n, starts) in [
        (2, "limit_refused: "),
        (3, "limit_unknown: There is no limit \"nope.nothing\""),
        (4, "team_bad_args: limits.agentSet: unknown argument chat"),
        (
            6,
            "limit_not_allowed: The user did not let you change crash.send",
        ),
    ] {
        assert_eq!(r[n]["isError"], true, "{n}: {}", r[n]);
        assert!(text(&r[n]).starts_with(starts), "{n}: {}", text(&r[n]));
    }
    assert!(text(&r[2]).contains("9–32 px"), "{}", text(&r[2]));
    assert_eq!(
        r[5]["structuredContent"]["limit"]["parts"][0]["value"], 100,
        "allowed on the card: {}",
        r[5]
    );
    let value = |key: &'static str| {
        let c = c.clone();
        async move {
            c.call_raw("limits.list", json!({"key": key}))
                .await
                .unwrap()["limits"][0]["parts"][0]["value"]
                .clone()
        }
    };
    assert_eq!(value("ui.fontSize").await, 15);
    assert_eq!(value("agents.messagesPerHour").await, 100);
    assert_eq!(value("crash.send").await, 0, "denied: as it was");
    let lines = c.call_raw("limits.history", json!({})).await.unwrap()["changes"].clone();
    let said: Vec<(Value, Value, Value, Value)> = lines
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["key"].clone(),
                l["who"].clone(),
                l["from"].clone(),
                l["approval"].clone(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (
                json!("ui.fontSize"),
                json!("agent"),
                json!("mcp"),
                json!("none")
            ),
            (
                json!("agents.messagesPerHour"),
                json!("agent"),
                json!("mcp"),
                json!("card")
            ),
        ]
    );

    // Outside clients: not listed, and refused, with v2's grants or every one.
    let calls = [
        ("tools/list", json!({})),
        ("set_limit", json!({"key": "ui.fontSize", "value": 16})),
    ];
    let (desk, full) = tokio::task::spawn_blocking({
        let root = root.clone();
        move || {
            (
                outside(&root, &[("FAUSTIAN_MCP_TOKEN", DESK)], &calls),
                outside(&root, &[("FAUSTIAN_MCP_TOKEN", FULL)], &calls),
            )
        }
    })
    .await
    .unwrap();
    for (who, r) in [("Desk", &desk), ("Full", &full)] {
        assert!(!names(&r[0]).contains(&"set_limit".to_string()), "{who}");
        assert_eq!(
            text(&r[1]),
            "team_not_allowed: not allowed: limits.agentSet needs the control grant",
            "{who}"
        );
    }
    assert_eq!(value("ui.fontSize").await, 15);
    c.call_raw("hub.stop", json!({})).await.unwrap();
}

/// v2's workitems-agents, checks 25 and 26: an outside client is never offered
/// `create_project`, whatever its grants and while agents may make projects; calling it anyway
/// is refused in v2's words, and nothing is made.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_outside_client_with_every_grant_never_makes_a_project() {
    const EVERY: &str = "9e7c5a3f1d8b6e4c2a0f9d7b5e3c1a8f6d4b2e0c9a7f5d3b1e8c6a4f2d0b9e7c";
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let every = json!({"read": true, "message": true, "autoChats": true, "start": true,
        "permissions": true, "jobs": true, "jobsAdmin": true});
    clients_file(
        &root,
        &json!([{"id": "e1", "name": "Claude Desktop", "hash": hash(EVERY), "created": 1,
            "grants": every}]),
    );
    let mut first = opts(&root);
    let key = window::key_for(&mut first);
    let c = HubClient::connect(first).await.unwrap();
    let app = HubClient::connect(window::window(
        as_role(&root, faustian_proto::Role::Ui),
        &key,
    ))
    .await
    .unwrap();
    let on = app
        .call_raw("reach.set", json!({"mayCreateProjects": true}))
        .await
        .unwrap();
    assert_eq!(on["mayCreateProjects"], true);
    let folder = dir.path().join("w");
    std::fs::create_dir_all(&folder).unwrap();
    let r = {
        let (root, folder) = (root.clone(), folder.to_string_lossy().into_owned());
        tokio::task::spawn_blocking(move || {
            outside(
                &root,
                &[("FAUSTIAN_MCP_TOKEN", EVERY)],
                &[
                    ("tools/list", json!({})),
                    (
                        "create_project",
                        json!({"folder": folder, "title": "Desktop"}),
                    ),
                ],
            )
        })
        .await
        .unwrap()
    };
    let listed = names(&r[0]);
    assert!(listed.contains(&"start_agent".to_string()), "{listed:?}");
    assert!(
        !listed.contains(&"create_project".to_string()),
        "{listed:?}"
    );
    assert_eq!(r[1]["isError"], true, "{}", r[1]);
    assert_eq!(
        text(&r[1]),
        "team_not_allowed: not allowed: project.create needs the projects grant"
    );
    assert!(!folder.join(".faustian").exists(), "a project was made");
    app.close().await;
    c.call_raw("hub.stop", json!({})).await.unwrap();
}

/// The next `owner.card` in `state`: its data.
async fn card(events: &mut faustian_link::EventStream, state: &str) -> Value {
    use faustian_link::StreamItem;
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on")
                && ev.event == "owner.card"
                && ev.data["state"] == state
            {
                return Value::Object(ev.data);
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("owner.card {state} in time"))
}

/// 98k3ly box 5: an outside client reads the MCP servers with its read grant (never a key's
/// value); changing one needs the `mcpServers` grant (off until the user turns it on, in the
/// proven window), and even then the owner allows each change on an owner card that names the
/// client.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_outside_client_reads_the_mcp_servers_and_changes_one_only_with_its_grant_and_the_owners_card()
 {
    const SECRETS: [&str; 2] = ["header-secret-7d1e", "env-secret-41ab"];
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    clients_file(
        &root,
        &json!([
            {"id": "d1", "name": "Desk", "hash": hash(DESK), "created": 1, "lastSeen": 0},
            {"id": "k1", "name": "Keeper", "hash": hash(BLIND), "created": 1,
                "grants": {"read": true, "message": false, "autoChats": false, "start": false,
                    "permissions": false, "jobs": false, "jobsAdmin": false,
                    "mcpServers": true}},
        ]),
    );
    std::fs::write(
        root.path().join("mcp.json"),
        json!({"servers": [{"name": "own", "type": "http", "url": "https://own.example/mcp",
            "headers": {"Authorization": SECRETS[0]}}]})
        .to_string(),
    )
    .unwrap();
    let app = HubClient::connect(window::proven(as_role(&root, faustian_proto::Role::Ui)))
        .await
        .unwrap();
    let (_, mut events) = app
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();

    // Desk (v2's grants): it reads them, with no key; it has no tool to change one, and a call
    // is refused for the grant.
    let desk = tokio::task::spawn_blocking({
        let root = root.clone();
        move || {
            outside(
                &root,
                &[("FAUSTIAN_MCP_TOKEN", DESK)],
                &[
                    ("tools/list", json!({})),
                    ("list_mcp_servers", json!({})),
                    ("add_mcp_server", json!({"name": "x", "command": "x-mcp"})),
                ],
            )
        }
    })
    .await
    .unwrap();
    let tools = names(&desk[0]);
    assert!(tools.iter().any(|t| t == "list_mcp_servers"), "{tools:?}");
    assert!(!tools.iter().any(|t| t == "add_mcp_server"), "{tools:?}");
    let listed = desk[1]["structuredContent"]["servers"].clone();
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["key"] == "faustian::own" && s["headerKeys"] == json!(["Authorization"])),
        "{listed}"
    );
    assert_eq!(
        text(&desk[2]),
        "team_not_allowed: not allowed: mcpServers.add needs the mcpServers grant"
    );

    // Keeper (the grant on): its add waits for the owner, on a card that names it.
    let keeper = tokio::task::spawn_blocking({
        let root = root.clone();
        move || {
            outside(
                &root,
                &[("FAUSTIAN_MCP_TOKEN", BLIND)],
                &[
                    ("tools/list", json!({})),
                    (
                        "add_mcp_server",
                        json!({"name": "db", "command": "db-mcp",
                            "env": [{"name": "DB_TOKEN", "value": SECRETS[1]}]}),
                    ),
                ],
            )
        }
    });
    let open = card(&mut events, "open").await;
    assert_eq!(open["op"], "mcpServers.add");
    assert_eq!(open["by"], json!({"kind": "client", "name": "Keeper"}));
    assert_eq!(open["what"]["envKeys"], json!(["DB_TOKEN"]));
    card(&mut events, "armed").await;
    app.call_raw("owner.answer", json!({"card": open["card"], "allow": true}))
        .await
        .unwrap();
    let keeper = keeper.await.unwrap();
    let tools = names(&keeper[0]);
    for t in [
        "list_mcp_servers",
        "list_chat_mcp_servers",
        "add_mcp_server",
        "edit_mcp_server",
        "set_mcp_server",
        "remove_mcp_server",
        "set_chat_mcp_server",
    ] {
        assert!(tools.iter().any(|x| x == t), "{t} in {tools:?}");
    }
    assert_ne!(keeper[1]["isError"], true, "{}", text(&keeper[1]));
    assert!(
        text(&keeper[1]).contains("faustian::db"),
        "{}",
        text(&keeper[1])
    );
    for said in [desk[1].to_string(), keeper[1].to_string(), open.to_string()] {
        for s in SECRETS {
            assert!(!said.contains(s), "{s} in {said}");
        }
    }
}

/// The next `owner.card` in `state`, with every event that came before it written to `seen`.
async fn card_seen(
    events: &mut faustian_link::EventStream,
    state: &str,
    seen: &mut String,
) -> Value {
    use faustian_link::StreamItem;
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let item = events.next().await.expect("the stream goes on");
            seen.push_str(&format!("{item:?}\n"));
            if let StreamItem::Event(ev) = item
                && ev.event == "owner.card"
                && ev.data["state"] == state
            {
                return Value::Object(ev.data);
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("owner.card {state} in time"))
}

/// A refusal's code.
async fn refusal_code(c: &HubClient, op: &str, args: Value) -> String {
    match c.call_raw(op, args).await {
        Err(faustian_link::LinkError::Hub {
            detail: Some(d), ..
        }) => d["code"].as_str().unwrap_or_default().to_string(),
        other => panic!("{op}: {other:?}"),
    }
}

/// The hub's logs as text: `R/remote/hub.log` and `R/run/start.err`, those that are there.
fn logs(root: &Root) -> String {
    [root.log_file(), root.path().join("run").join("start.err")]
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

/// CLI-1.13 (g19yb1), plan/19 §3c: the user's terminal lists the outside MCP clients with no card
/// (it only reads; never a token, its hash or anything made of it), and adds, changes and removes
/// one only as the owner allows it on an owner card in the window that started the hub. The card
/// says it is the terminal's and what would be done (a name and grants; never a token). A
/// rejected card writes nothing; an allowed add gives its token to the terminal that asked, in
/// that answer only: not in the hub's logs, not on the event stream.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_users_terminal_lists_clients_and_changes_them_on_an_owner_card() {
    use faustian_proto::Role;
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let mut first = as_role(&root, Role::Cli);
    let key = window::key_for(&mut first);
    let cli = HubClient::connect(first).await.unwrap();
    let app = HubClient::connect(window::window(as_role(&root, Role::Ui), &key))
        .await
        .unwrap();
    let (_, mut events) = app
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();
    let mut seen = String::new();
    let file = root.path().join("remote").join("clients.json");

    // Listed with no card: none yet.
    assert_eq!(
        cli.call_raw("mcpClients.list", json!({})).await.unwrap(),
        json!({"clients": []})
    );

    // Rejected: nothing is written.
    let add = json!({"name": "  Desk  ", "grants": {"start": true}});
    let window = async {
        let open = card_seen(&mut events, "open", &mut seen).await;
        assert_eq!(open["op"], "mcpClients.add");
        assert_eq!(open["by"], json!({"kind": "terminal"}));
        assert_eq!(
            open["what"],
            json!({"name": "Desk", "grants": {"read": true, "message": true,
                "autoChats": false, "start": true, "permissions": false, "jobs": false,
                "jobsAdmin": false, "mcpServers": false}}),
            "{open}"
        );
        app.call_raw(
            "owner.answer",
            json!({"card": open["card"], "allow": false}),
        )
        .await
        .unwrap();
    };
    let (code, ()) = tokio::join!(refusal_code(&cli, "mcpClients.add", add.clone()), window);
    assert_eq!(code, "owner_card_rejected");
    assert!(!file.exists(), "a rejected add writes nothing");
    assert_eq!(
        cli.call_raw("mcpClients.list", json!({})).await.unwrap(),
        json!({"clients": []})
    );

    // Allowed: the token comes to the terminal that asked, in its answer.
    let window = async {
        let open = card_seen(&mut events, "open", &mut seen).await;
        card_seen(&mut events, "armed", &mut seen).await;
        app.call_raw("owner.answer", json!({"card": open["card"], "allow": true}))
            .await
            .unwrap();
        card_seen(&mut events, "allowed", &mut seen).await;
    };
    let (added, ()) = tokio::join!(cli.call_raw("mcpClients.add", add), window);
    let added = added.unwrap();
    let token = added["token"].as_str().unwrap().to_string();
    let id = added["id"].as_str().unwrap().to_string();
    assert!(token.starts_with("fmcp_"), "{added}");
    assert_eq!(added["name"], "Desk");
    let made = [token.clone(), hash(&token)];

    // Listed: what is not secret, and nothing of the token.
    let list = cli.call_raw("mcpClients.list", json!({})).await.unwrap();
    let row = list["clients"][0].as_object().unwrap();
    let mut fields: Vec<&str> = row.keys().map(String::as_str).collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        ["created", "grants", "id", "lastSeen", "name", "online"],
        "{list}"
    );
    assert_eq!(row["id"], json!(id));
    assert_eq!(row["name"], "Desk");
    assert_eq!(row["grants"]["start"], true, "{list}");
    assert_eq!(row["grants"]["jobs"], false, "{list}");
    for m in &made {
        assert!(!list.to_string().contains(m.as_str()), "{m} in {list}");
    }

    // Its grants changed, on a card that names it.
    let window = async {
        let open = card_seen(&mut events, "open", &mut seen).await;
        assert_eq!(open["op"], "mcpClients.update");
        assert_eq!(open["what"]["client"], json!(id));
        assert_eq!(open["what"]["name"], "Desk");
        assert_eq!(open["what"]["grants"]["jobs"], true);
        assert_eq!(open["what"]["grants"]["start"], true);
        card_seen(&mut events, "armed", &mut seen).await;
        app.call_raw("owner.answer", json!({"card": open["card"], "allow": true}))
            .await
            .unwrap();
    };
    let (changed, ()) = tokio::join!(
        cli.call_raw(
            "mcpClients.update",
            json!({"client": id, "grants": {"jobs": true}})
        ),
        window
    );
    assert_eq!(changed.unwrap()["grants"]["jobs"], true);

    // A client that is not one opens no card: refused at once.
    let e = refused(&cli, "mcpClients.remove", json!({"client": "nope"})).await;
    assert!(e.contains("no such client"), "{e}");

    // Removed, on a card that names it; rejected first, so it is still there.
    let window = async {
        let open = card_seen(&mut events, "open", &mut seen).await;
        assert_eq!(open["op"], "mcpClients.remove");
        assert_eq!(open["what"], json!({"client": id, "name": "Desk"}));
        app.call_raw(
            "owner.answer",
            json!({"card": open["card"], "allow": false}),
        )
        .await
        .unwrap();
    };
    let remove = json!({"client": id});
    let (code, ()) = tokio::join!(
        refusal_code(&cli, "mcpClients.remove", remove.clone()),
        window
    );
    assert_eq!(code, "owner_card_rejected");
    assert!(std::fs::read_to_string(&file).unwrap().contains(&id));
    let window = async {
        let open = card_seen(&mut events, "open", &mut seen).await;
        card_seen(&mut events, "armed", &mut seen).await;
        app.call_raw("owner.answer", json!({"card": open["card"], "allow": true}))
            .await
            .unwrap();
        card_seen(&mut events, "allowed", &mut seen).await;
    };
    let (removed, ()) = tokio::join!(cli.call_raw("mcpClients.remove", remove), window);
    removed.unwrap();
    assert_eq!(
        cli.call_raw("mcpClients.list", json!({})).await.unwrap(),
        json!({"clients": []})
    );

    // The token and its hash: in no event the window heard, in no log line (read once the hub
    // is gone, all of it written).
    seen.push_str(&heard(&mut events, false).await);
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    app.close().await;
    cli.call_raw("hub.stop", json!({})).await.unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
    let log = logs(&root);
    for done in [
        "mcp.client.added",
        "mcp.client.changed",
        "mcp.client.removed",
    ] {
        assert!(log.contains(done), "{done} in the log: {log}");
    }
    for m in &made {
        assert!(
            !seen.contains(m.as_str()),
            "{m} on the event stream: {seen}"
        );
        assert!(!log.contains(m.as_str()), "{m} in the log: {log}");
    }
}

/// A card for an outside client not answered in time ends `owner_card_expired`, and nothing is
/// written.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_the_owner_did_not_allow_in_time_is_not_added() {
    use faustian_proto::Role;
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let short = |role| {
        let mut o = as_role(&root, role);
        let program = o.starter.program.take().unwrap();
        o.starter.program = Some(program.env("FAUSTIAN_REACH_ASK_SECONDS", "2"));
        o
    };
    let mut first = short(Role::Cli);
    let key = window::key_for(&mut first);
    let cli = HubClient::connect(first).await.unwrap();
    let app = HubClient::connect(window::window(short(Role::Ui), &key))
        .await
        .unwrap();
    let (_, mut events) = app
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();
    let (code, open) = tokio::join!(
        refusal_code(&cli, "mcpClients.add", json!({"name": "Late"})),
        card(&mut events, "open")
    );
    assert_eq!(open["op"], "mcpClients.add");
    assert_eq!(code, "owner_card_expired");
    assert!(!root.path().join("remote").join("clients.json").exists());
    app.close().await;
    cli.call_raw("hub.stop", json!({})).await.unwrap();
}
