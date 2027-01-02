//! `faustiand mcp` speaks MCP as v2's server does (v2's mcp-server.test.js, the protocol side).
//! - **Versions:** the one `initialize` asks for, when it is spoken; the newest otherwise.
//! - **Structured results** (an `outputSchema` on each tool, `structuredContent` on each
//!   answer) only from 2025-06-18; before it, the text alone.
//! - **Each tool's annotations:** read-only for a tool of the read grant, never the world
//!   outside.
//! - **`initialize`'s words:** what the server is for, to an agent and to an outside client.
//! - **JSON-RPC's errors:** an unknown method, an unknown tool, a broken line, a line that is
//!   not one message.
//! - **Empty resources and prompts.**

mod guard;

use faustian_hub_life::Root;
use faustian_hub_wire::Listener;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fq")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// A token made up for this test (only the stand-in hub below takes it).
const TOKEN: &str = "made-up-team-token-for-this-test-only";

/// A team socket that takes every token and answers every call with no chats at once.
async fn answering(address: &faustian_link::discover::Address) {
    let mut listener = Listener::bind(address).unwrap();
    tokio::spawn(async move {
        while let Ok(io) = listener.accept().await {
            tokio::spawn(async move {
                let (r, mut w) = tokio::io::split(io);
                let mut r = tokio::io::BufReader::new(r);
                let mut line = String::new();
                if r.read_line(&mut line).await.unwrap_or(0) == 0 {
                    return;
                }
                w.write_all(b"{\"ok\":true}\n").await.unwrap();
                line.clear();
                while r.read_line(&mut line).await.unwrap_or(0) > 0 {
                    let m: Value = serde_json::from_str(&line).unwrap();
                    let answer = json!({"id": m["id"], "result": {"chats": []}});
                    w.write_all(format!("{answer}\n").as_bytes()).await.unwrap();
                    line.clear();
                }
            });
        }
    });
}

/// `faustiand mcp` with `env` and `args`, sent `lines` as they are: what it answers, in the order
/// of the lines ([`in_sent_order`]).
fn raw(args: &[&str], env: &[(&str, String)], lines: &[String]) -> Vec<Value> {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_faustiand"));
    cmd.arg("mcp")
        .args(args)
        .env_remove("FAUSTIAN_TEAM_TOKEN")
        .env_remove("FAUSTIAN_TEAM_ADDRESS")
        .env_remove("FAUSTIAN_MCP_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    for l in lines {
        writeln!(input, "{l}").unwrap();
    }
    drop(input);
    let out = std::io::BufReader::new(child.stdout.take().unwrap());
    let answers = out
        .lines()
        .map_while(Result::ok)
        .map(|l| serde_json::from_str(&l).unwrap())
        .collect();
    child.wait().unwrap();
    in_sent_order(lines, answers)
}

/// The answers of `faustiand mcp` to the `sent` lines, in the order they were sent: each
/// request's by its id (the server answers each as it ends, as v2's did), a line that was no
/// message by the next `id: null` error; a notification has none.
fn in_sent_order(sent: &[String], mut answers: Vec<Value>) -> Vec<Value> {
    let mut ordered = Vec::new();
    for line in sent {
        let at = match serde_json::from_str::<Value>(line) {
            Ok(m) if m.is_object() && m.get("id").is_some_and(|id| !id.is_null()) => {
                answers.iter().position(|a| a["id"] == m["id"])
            }
            Ok(m) if m.is_object() => continue,
            _ => answers.iter().position(|a| a["id"].is_null()),
        };
        if let Some(at) = at {
            ordered.push(answers.remove(at));
        }
    }
    ordered.extend(answers);
    ordered
}

fn request(id: u64, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

fn init(version: &str) -> String {
    request(
        0,
        "initialize",
        json!({"protocolVersion": version, "capabilities": {},
            "clientInfo": {"name": "stand-in", "version": "1"}}),
    )
}

fn tools_list() -> String {
    request(1, "tools/list", json!({}))
}

fn list_chats() -> String {
    request(
        2,
        "tools/call",
        json!({"name": "list_chats", "arguments": {}}),
    )
}

fn tools(answer: &Value) -> &Vec<Value> {
    answer["result"]["tools"]
        .as_array()
        .unwrap_or_else(|| panic!("no tools: {answer}"))
}

/// What `faustiand mcp` answers `lines`, as a chat's agent (`outside`: as an outside client), with
/// a hub that answers every call with no chats.
async fn talk(outside: bool, lines: Vec<String>) -> Vec<Value> {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path().join("remote")).unwrap();
    let address = faustiand::team::address(root.path(), &root.address());
    answering(&address).await;
    let (args, env) = if outside {
        (
            vec![
                "--home".to_string(),
                root.path().to_string_lossy().into_owned(),
            ],
            vec![("FAUSTIAN_MCP_TOKEN", TOKEN.to_string())],
        )
    } else {
        (
            Vec::new(),
            vec![
                ("FAUSTIAN_TEAM_TOKEN", TOKEN.to_string()),
                (
                    "FAUSTIAN_TEAM_ADDRESS",
                    faustiand::team::address_text(&address),
                ),
            ],
        )
    };
    let answers = tokio::task::spawn_blocking(move || {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        raw(&args, &env, &lines)
    });
    let answers = tokio::time::timeout(Duration::from_secs(30), answers)
        .await
        .expect("the session answers")
        .unwrap();
    drop(dir);
    answers
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_server_speaks_mcp_as_v2s_does() {
    let current = talk(false, vec![init("2025-06-18"), tools_list()]).await;
    let unknown = talk(
        false,
        vec![
            init("2099-01-01"),
            request(3, "ping", json!({})),
            request(4, "nope/nothing", json!({})),
            "[1, 2]".to_string(),
            request(6, "resources/list", json!({})),
            request(7, "prompts/list", json!({})),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
            request(8, "ping", json!({})),
        ],
    )
    .await;
    let older = talk(false, vec![init("2024-11-05")]).await;
    let outside = talk(true, vec![init("2025-06-18")]).await;

    // The version asked for, as v2 has it.
    assert_eq!(current.len(), 2, "{current:?}");
    let init = &current[0]["result"];
    assert_eq!(init["protocolVersion"], "2025-06-18", "{init}");
    assert_eq!(older[0]["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(init["serverInfo"]["name"], "faustian", "{init}");
    assert_eq!(init["serverInfo"]["title"], "Faustian", "{init}");
    assert_eq!(
        init["capabilities"],
        json!({"tools": {"listChanged": false}}),
        "no tools/list_changed is sent: {init}"
    );
    assert_eq!(
        init["instructions"],
        "Reach the other agents open in Faustian: list them, read their chats, message them and wait for their replies, start agents.",
        "{init}"
    );
    let listed = tools(&current[1]);
    assert!(!listed.is_empty());
    for tool in listed {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert!(tool["description"].is_string(), "{tool}");
        assert_eq!(tool["annotations"]["openWorldHint"], false, "{tool}");
        let read = matches!(
            tool["name"].as_str().unwrap(),
            "list_chats"
                | "read_chat"
                | "list_accounts"
                | "list_projects"
                | "get_limits"
                | "list_machines"
        );
        assert_eq!(
            tool["annotations"]["readOnlyHint"], read,
            "read-only only with the read grant: {tool}"
        );
    }

    // One it does not know: the newest. JSON-RPC's errors in v2's words; the notification gets
    // no answer.
    assert_eq!(unknown.len(), 7, "{unknown:?}");
    assert_eq!(unknown[0]["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(unknown[1], json!({"jsonrpc": "2.0", "id": 3, "result": {}}));
    assert_eq!(
        unknown[2]["error"],
        json!({"code": -32601, "message": "Method not found: nope/nothing"})
    );
    assert_eq!(
        unknown[3],
        json!({"jsonrpc": "2.0", "id": null,
            "error": {"code": -32600, "message": "Invalid request"}})
    );
    assert_eq!(unknown[4]["result"], json!({"resources": []}));
    assert_eq!(unknown[5]["result"], json!({"prompts": []}));
    assert_eq!(unknown[6], json!({"jsonrpc": "2.0", "id": 8, "result": {}}));

    // An outside client is told what the server is for it.
    assert_eq!(
        outside[0]["result"]["instructions"],
        "See and steer the agent chats running in Faustian on this computer.",
        "{outside:?}"
    );
}

/// A tool it does not have is JSON-RPC's invalid params, in v2's words; not a tool's error.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_tool_is_a_json_rpc_error() {
    let answers = talk(
        false,
        vec![
            init("2025-06-18"),
            request(
                5,
                "tools/call",
                json!({"name": "delete_everything", "arguments": {}}),
            ),
        ],
    )
    .await;
    assert_eq!(
        answers[1],
        json!({"jsonrpc": "2.0", "id": 5,
            "error": {"code": -32602, "message": "Unknown tool: delete_everything"}}),
        "{answers:?}"
    );
}

/// A line that is not JSON is answered with JSON-RPC's parse error, in v2's words.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_broken_line_is_a_parse_error() {
    let answers = talk(false, vec![init("2025-06-18"), "{not json".to_string()]).await;
    assert_eq!(answers.len(), 2, "{answers:?}");
    assert_eq!(
        answers[1],
        json!({"jsonrpc": "2.0", "id": null,
            "error": {"code": -32700, "message": "Parse error"}})
    );
}

/// A broken line ends nothing: the call after it is answered as ever, by the hub.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn after_a_broken_line_the_next_call_is_answered() {
    let answers = talk(
        false,
        vec![init("2025-06-18"), "{not json".to_string(), list_chats()],
    )
    .await;
    assert_eq!(answers.len(), 3, "{answers:?}");
    let answer = &answers[2];
    assert_eq!(answer["id"], 2, "{answer}");
    assert_ne!(answer["result"]["isError"], true, "{answer}");
    assert_eq!(answer["result"]["structuredContent"], json!({"chats": []}));
}

/// From 2025-06-18 (structured results) every tool has an output schema, for an agent and an
/// outside client; the newest version too.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tools_have_an_output_schema_from_2025_06_18() {
    for (outside, version) in [
        (false, "2025-06-18"),
        (false, "2025-11-25"),
        (true, "2025-06-18"),
    ] {
        let answers = talk(outside, vec![init(version), tools_list()]).await;
        let listed = tools(&answers[1]);
        assert!(!listed.is_empty(), "{version}");
        for tool in listed {
            assert_eq!(
                tool["outputSchema"],
                json!({"type": "object", "additionalProperties": true}),
                "{version}, outside {outside}: {tool}"
            );
        }
    }
}

/// Before 2025-06-18 there are no structured results: no output schema on a tool, and an answer
/// is its text alone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_structured_content_before_2025_06_18() {
    for version in ["2024-11-05", "2025-03-26"] {
        let answers = talk(false, vec![init(version), tools_list(), list_chats()]).await;
        assert_eq!(answers.len(), 3, "{answers:?}");
        for tool in tools(&answers[1]) {
            assert!(tool.get("outputSchema").is_none(), "{version}: {tool}");
        }
        let answer = &answers[2]["result"];
        assert!(
            answer.get("structuredContent").is_none(),
            "{version}: {answer}"
        );
        assert_ne!(answer["isError"], true, "{answer}");
        let text = answer["content"][0]["text"].as_str().unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(text).unwrap(),
            json!({"chats": []})
        );
    }
}
