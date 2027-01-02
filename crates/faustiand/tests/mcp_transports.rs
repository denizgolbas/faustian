//! HUB-31: v2's MCP server checks (v2's mcp-server.test.js, the protocol side) answer alike on
//! every way Faustian's MCP server is reached, with a real hub:
//! - **stdio, a chat's own:** the `faustiand mcp` a team chat's agent runs (its token in its
//!   environment);
//! - **HTTP:** the hub's one endpoint (`faustiand mcp serve`), for an agent that takes MCP
//!   servers over HTTP (its token in its `Authorization` header);
//! - **stdio, outside:** the stable command an MCP client outside Faustian runs
//!   (`R/bin/faustian-mcp`, `.cmd` on Windows), with its client token.
//!
//! Each gets the same messages: initialize, tools/list, ping, an unknown method, an unknown
//! tool, a broken line, arguments out of range, list_chats, and a tool whose op is not here yet.
//! What they answer is the same, but for what is the caller's own: which tools its grants
//! list, and its own chat marked `you`. On HTTP a call that waits for the user's card is
//! answered once the card is, while the same chat's other calls are answered meanwhile
//! (nbhdjh §5 item 10).

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// An outside client's token (made up here, for this test only).
const DESK: &str = "7c2e9a4f1b8d3e6a0c5f2b9e4d7a1c8f3b6e0d9a2c5f8b1e4d7a0c3f6b9e2d5a";

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("ft")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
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

/// `remote/clients.json` with Desk, of v2's default grants (reading and messaging).
fn clients_file(root: &Root) {
    let dir = root.path().join("remote");
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let hash: String = Sha256::digest(DESK.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    std::fs::write(
        dir.join("clients.json"),
        json!([{"id": "d1", "name": "Desk", "hash": hash, "created": 1, "lastSeen": 0}])
            .to_string(),
    )
    .unwrap();
}

/// Starts a team chat in `folder` and waits for its first answer.
async fn start(c: &HubClient, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hello",
                "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
                .await
                .unwrap();
            let answered = p["items"]
                .as_array()
                .is_some_and(|i| i.iter().any(|i| i["kind"] == "agent"));
            if p["meta"]["state"] == "idle" && answered {
                return;
            }
        }
    })
    .await
    .expect("the chat answered");
    chat
}

/// The MCP server the chat's agent in `folder` was given, as the stand-in wrote it.
fn given(folder: &Path) -> Value {
    let text = std::fs::read_to_string(folder.join("mcp.json")).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()[0].clone()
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

/// What was sent: a JSON-RPC message, or a line that is not JSON.
enum Sent {
    Message(Value),
    Broken(&'static str),
}

/// The messages every transport gets, in order; `other` is a chat to read.
fn script(other: &str) -> Vec<Sent> {
    let call = |id: u64, name: &str, args: Value| {
        Sent::Message(json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": name, "arguments": args}}))
    };
    vec![
        Sent::Message(
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "transports", "version": "1"}}}),
        ),
        Sent::Message(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})),
        Sent::Message(json!({"jsonrpc": "2.0", "id": 3, "method": "ping"})),
        Sent::Message(json!({"jsonrpc": "2.0", "id": 4, "method": "nope/nothing"})),
        call(5, "delete_everything", json!({})),
        Sent::Broken("{not json"),
        call(6, "read_chat", json!({"chat": other, "limit": 5000})),
        call(7, "list_chats", json!({})),
        call(8, "list_machines", json!({})),
    ]
}

/// Each answer of a stdio session of `cmd` to [`script`], in the script's order (the broken
/// line's too).
fn over_stdio(mut cmd: Command, other: &str) -> Vec<Value> {
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    let sent = script(other);
    for s in &sent {
        match s {
            Sent::Message(m) => writeln!(input, "{m}").unwrap(),
            Sent::Broken(line) => writeln!(input, "{line}").unwrap(),
        }
    }
    drop(input);
    let out = std::io::BufReader::new(child.stdout.take().unwrap());
    let mut answers: Vec<Value> = out
        .lines()
        .map_while(Result::ok)
        .map(|l| serde_json::from_str(&l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect();
    child.wait().unwrap();
    // In the script's order: a message's answer by its id (a server may answer each as it
    // ends, as v2's did), the broken line's by its `id: null`.
    let mut ordered = Vec::new();
    for s in &sent {
        let at = match s {
            Sent::Message(m) => answers.iter().position(|a| a["id"] == m["id"]),
            Sent::Broken(_) => answers.iter().position(|a| a["id"].is_null()),
        };
        if let Some(at) = at {
            ordered.push(answers.remove(at));
        }
    }
    ordered.extend(answers);
    ordered
}

/// A POST of `body` to the endpoint at `port` with `token`: its status and JSON body (null
/// when it has none).
fn post(port: u16, token: &str, body: &str) -> (u16, Value) {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let head = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\nAuthorization: Bearer {token}\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).unwrap();
    s.write_all(body.as_bytes()).unwrap();
    let mut got = String::new();
    let _ = s.read_to_string(&mut got);
    let status = got
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let json = got
        .split_once("\r\n\r\n")
        .and_then(|(_, b)| serde_json::from_str(b).ok())
        .unwrap_or(Value::Null);
    (status, json)
}

/// Each answer of the endpoint to [`script`], one request each, in order.
fn over_http(port: u16, token: &str, other: &str) -> Vec<Value> {
    script(other)
        .into_iter()
        .map(|sent| {
            let body = match sent {
                Sent::Message(m) => m.to_string(),
                Sent::Broken(line) => line.to_string(),
            };
            post(port, token, &body).1
        })
        .collect()
}

fn text(answer: &Value) -> &str {
    answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("")
}

fn tools(answer: &Value) -> Vec<Value> {
    answer["result"]["tools"]
        .as_array()
        .unwrap_or_else(|| panic!("no tools: {answer}"))
        .clone()
}

/// v2's checks on the answers of one transport (`who` names it).
fn v2s_checks(who: &str, a: &[Value]) {
    assert_eq!(a.len(), 9, "{who}: {a:?}");
    let init = &a[0]["result"];
    assert_eq!(init["protocolVersion"], "2025-06-18", "{who}: {init}");
    assert_eq!(init["serverInfo"]["name"], "faustian", "{who}: {init}");
    assert!(init["capabilities"]["tools"].is_object(), "{who}: {init}");
    // Tools have input and output schemas from the ops table.
    for t in tools(&a[1]) {
        assert_eq!(t["inputSchema"]["type"], "object", "{who}: {t}");
        assert!(t["outputSchema"].is_object(), "{who}: {t}");
        assert!(t["description"].is_string(), "{who}: {t}");
    }
    let send = tools(&a[1])
        .into_iter()
        .find(|t| t["name"] == "send_message")
        .unwrap_or_else(|| panic!("{who}: no send_message"));
    assert_eq!(
        send["inputSchema"]["required"],
        json!(["chat", "text"]),
        "{who}"
    );
    assert_eq!(
        send["inputSchema"]["properties"]["timeoutSeconds"]["maximum"], 600,
        "{who}"
    );
    assert_eq!(a[2]["result"], json!({}), "{who}: ping");
    assert_eq!(a[3]["error"]["code"], -32601, "{who}: {}", a[3]);
    assert_eq!(
        a[4]["error"],
        json!({"code": -32602, "message": "Unknown tool: delete_everything"}),
        "{who}"
    );
    assert_eq!(a[5]["error"]["code"], -32700, "{who}: {}", a[5]);
    assert_eq!(a[6]["result"]["isError"], true, "{who}: {}", a[6]);
    assert!(text(&a[6]).contains("at most 100"), "{who}: {}", a[6]);
    let listed = &a[7]["result"];
    assert_ne!(listed["isError"], true, "{who}: {listed}");
    assert!(
        listed["structuredContent"]["chats"].is_array(),
        "{who}: {listed}"
    );
    let as_text: Value = serde_json::from_str(text(&a[7])).unwrap();
    assert_eq!(
        as_text, listed["structuredContent"],
        "{who}: the same as text"
    );
    assert_eq!(a[8]["result"]["isError"], true, "{who}: {}", a[8]);
    assert!(
        text(&a[8]).starts_with("not_yet: list_machines is not in this Faustian yet"),
        "{who}: {}",
        a[8]
    );
}

/// The chats of a list_chats answer, each without what is said of it as the caller sees it
/// (`you`, `canMessage`, `sameWork`).
fn chats_seen(answer: &Value) -> Value {
    let mut rows = answer["result"]["structuredContent"]["chats"].clone();
    for row in rows.as_array_mut().into_iter().flatten() {
        if let Some(o) = row.as_object_mut() {
            o.remove("you");
            o.remove("canMessage");
            o.remove("sameWork");
        }
    }
    rows
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn v2s_mcp_checks_answer_alike_on_stdio_http_and_the_outside_command() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    clients_file(&root);
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let port = endpoint(&c).await;
    let web = dir.path().join("w-mcp-http");
    let plain = dir.path().join("w-plain");
    let a = start(&c, &web).await;
    let b = start(&c, &plain).await;

    // HTTP: chat a's agent, with the token in its header.
    let s = given(&web);
    assert_eq!(s["type"], "http", "{s}");
    let token = s["headers"][0]["value"]
        .as_str()
        .unwrap()
        .strip_prefix("Bearer ")
        .unwrap()
        .to_string();
    let other = b.clone();
    let http = tokio::task::spawn_blocking(move || over_http(port, &token, &other))
        .await
        .unwrap();
    // stdio: chat b's own server, as its agent runs it.
    let s = given(&plain);
    let mut cmd = Command::new(s["command"].as_str().unwrap());
    cmd.args(
        s["args"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str),
    );
    for e in s["env"].as_array().unwrap() {
        cmd.env(e["name"].as_str().unwrap(), e["value"].as_str().unwrap());
    }
    let other = a.clone();
    let stdio = tokio::task::spawn_blocking(move || over_stdio(cmd, &other))
        .await
        .unwrap();
    // stdio, outside: the command the hub writes for clients, with Desk's token.
    let mut cmd = Command::new(root.path().join("bin").join(if cfg!(windows) {
        "faustian-mcp.cmd"
    } else {
        "faustian-mcp"
    }));
    cmd.env_remove("FAUSTIAN_TEAM_TOKEN")
        .env_remove("FAUSTIAN_TEAM_ADDRESS")
        .env("HOME", root.path().join("home"))
        .env("FAUSTIAN_MCP_TOKEN", DESK);
    let other = a.clone();
    let outside = tokio::task::spawn_blocking(move || over_stdio(cmd, &other))
        .await
        .unwrap();

    v2s_checks("http", &http);
    v2s_checks("stdio", &stdio);
    v2s_checks("outside", &outside);

    // The two agents: the same tools, word for word; the same answers but for whose they are.
    assert_eq!(tools(&http[1]), tools(&stdio[1]));
    for n in [0, 2, 3, 4, 6, 8] {
        assert_eq!(http[n]["result"], stdio[n]["result"], "answer {n}");
        assert_eq!(
            http[n]["error"]["code"], stdio[n]["error"]["code"],
            "answer {n}"
        );
    }
    let mine = |answer: &Value| {
        answer["result"]["structuredContent"]["chats"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["you"] == true)
            .map(|r| r["chat"].clone())
    };
    assert_eq!(mine(&http[7]), Some(json!(a)));
    assert_eq!(mine(&stdio[7]), Some(json!(b)));
    assert_eq!(chats_seen(&http[7]), chats_seen(&stdio[7]));
    // The outside client: its grants' tools, each as the agents have it; the same chats, none
    // its own.
    let agents = tools(&stdio[1]);
    for t in tools(&outside[1]) {
        if let Some(same) = agents.iter().find(|x| x["name"] == t["name"]) {
            assert_eq!(&t, same);
        }
    }
    assert_eq!(mine(&outside[7]), None);
    assert_eq!(chats_seen(&outside[7]), chats_seen(&stdio[7]));
    assert_eq!(text(&outside[8]), text(&stdio[8]));
    c.call_raw("hub.stop", json!({})).await.unwrap();
}

/// nbhdjh §5 item 10 (a request with no session of its own, once the one before had expired,
/// was never answered while a question waited): on v3's endpoint a call that waits for the
/// user (set_limit loosening a protective limit: a card in the chat) holds no other call of
/// the same chat up, each of them on its own connection to the hub; and once the card is
/// answered the waiting call is answered. v3's endpoint keeps no MCP session that expires (a
/// chat is its token); what it keeps per chat is its team connection, taken out while a call
/// uses it, and the chat's session is never locked across a call (it was: every other call of
/// the chat waited for the card).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn over_http_a_call_waiting_for_the_users_card_holds_no_other_call_up() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // As the app connects (its proven window): the only connection that answers the card.
    let mut o = opts(&root);
    o.starter.program = o
        .starter
        .program
        .take()
        .map(|p| p.env("FAUSTIAN_REACH_ASK_SECONDS", "60"));
    let c = HubClient::connect(window::proven(o)).await.unwrap();
    let port = endpoint(&c).await;
    let web = dir.path().join("w-mcp-http");
    let chat = start(&c, &web).await;
    let s = given(&web);
    let token = s["headers"][0]["value"]
        .as_str()
        .unwrap()
        .strip_prefix("Bearer ")
        .unwrap()
        .to_string();
    // A protective limit made looser: the call waits for the user's card.
    let key = "agents.messagesPerHour";
    let value = async |c: &HubClient| {
        c.call_raw("limits.list", json!({"key": key}))
            .await
            .unwrap()["limits"][0]["parts"][0]["value"]
            .clone()
    };
    assert_eq!(value(&c).await, 30);
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "set_limit", "arguments": {"key": key, "value": 100}}})
    .to_string();
    let waiting = {
        let token = token.clone();
        tokio::task::spawn_blocking(move || post(port, &token, &body))
    };
    // The card is open in the chat.
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let card = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 20}))
                .await
                .unwrap();
            let open = p["items"].as_array().and_then(|i| {
                i.iter()
                    .find(|i| {
                        i["kind"] == "permission"
                            && i["code"] == "set_limit"
                            && i["state"] == "open"
                    })
                    .cloned()
            });
            if let Some(card) = open {
                return card;
            }
        }
    })
    .await
    .expect("the card within 20 s");
    // Meanwhile the same chat's other calls are answered, each at once.
    for id in 2..5 {
        let token = token.clone();
        let listed = tokio::task::spawn_blocking(move || {
            post(
                port,
                &token,
                &json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
                    "params": {"name": "list_chats", "arguments": {}}})
                .to_string(),
            )
        });
        let (status, answer) = tokio::time::timeout(Duration::from_secs(20), listed)
            .await
            .expect("answered while the card waits")
            .unwrap();
        assert_eq!(status, 200, "{answer}");
        assert_ne!(answer["result"]["isError"], true, "{answer}");
    }
    assert!(!waiting.is_finished(), "it waits for the user");
    // The user allows it: the waiting call is answered, with the limit's row.
    let item = card["id"].as_str().unwrap();
    c.call_raw(
        "permission.answer",
        json!({"chat": chat, "item": item, "option": "allow"}),
    )
    .await
    .unwrap();
    let (status, answer) = tokio::time::timeout(Duration::from_secs(20), waiting)
        .await
        .expect("answered once the card is")
        .unwrap();
    assert_eq!(status, 200, "{answer}");
    assert_ne!(answer["result"]["isError"], true, "{answer}");
    assert_eq!(
        answer["result"]["structuredContent"]["limit"]["parts"][0]["value"],
        100
    );
    assert_eq!(value(&c).await, 100);
    c.call_raw("hub.stop", json!({})).await.unwrap();
}
