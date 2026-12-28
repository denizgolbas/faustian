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

use faustian_hub_life::Root;
use faustian_hub_wire::Listener;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fq")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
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

/// `faustiand mcp` with `env` and `args`, sent `lines` as they are: what it answers, in order.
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
    answers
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_server_speaks_mcp_as_v2s_does() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path().join("remote")).unwrap();
    let address = faustiand::team::address(root.path(), &root.address());
    answering(&address).await;
    let agent_env = vec![
        ("FAUSTIAN_TEAM_TOKEN", TOKEN.to_string()),
        (
            "FAUSTIAN_TEAM_ADDRESS",
            faustiand::team::address_text(&address),
        ),
    ];
    let home = root.path().to_string_lossy().into_owned();
    let sessions = tokio::task::spawn_blocking(move || {
        let lines = |version: &str| vec![init(version), tools_list(), list_chats()];
        let current = raw(&[], &agent_env, &lines("2025-06-18"));
        let older = raw(&[], &agent_env, &lines("2024-11-05"));
        let unknown = raw(
            &[],
            &agent_env,
            &[
                init("2099-01-01"),
                tools_list(),
                request(3, "ping", json!({})),
                request(4, "nope/nothing", json!({})),
                request(
                    5,
                    "tools/call",
                    json!({"name": "delete_everything", "arguments": {}}),
                ),
                "{not json".to_string(),
                "[1, 2]".to_string(),
                request(6, "resources/list", json!({})),
                request(7, "prompts/list", json!({})),
                json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
                request(8, "ping", json!({})),
            ],
        );
        let outside = raw(
            &["--home", &home],
            &[("FAUSTIAN_MCP_TOKEN", TOKEN.to_string())],
            &[init("2025-06-18")],
        );
        (current, older, unknown, outside)
    });
    let (current, older, unknown, outside) =
        tokio::time::timeout(Duration::from_secs(30), sessions)
            .await
            .expect("every session answers")
            .unwrap();

    // The version asked for, and with it structured results.
    assert_eq!(current.len(), 3, "{current:?}");
    let init = &current[0]["result"];
    assert_eq!(init["protocolVersion"], "2025-06-18", "{init}");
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
        assert_eq!(
            tool["outputSchema"],
            json!({"type": "object", "additionalProperties": true}),
            "{tool}"
        );
        assert_eq!(tool["annotations"]["openWorldHint"], false, "{tool}");
        let read = matches!(
            tool["name"].as_str().unwrap(),
            "list_chats" | "read_chat" | "list_accounts" | "list_projects" | "get_limits"
        );
        assert_eq!(
            tool["annotations"]["readOnlyHint"], read,
            "read-only only with the read grant: {tool}"
        );
    }
    let answer = &current[2]["result"];
    assert_eq!(
        answer["structuredContent"],
        json!({"chats": []}),
        "{answer}"
    );

    // An older one is spoken: no output schema, no structured content, the text alone.
    assert_eq!(older.len(), 3, "{older:?}");
    assert_eq!(older[0]["result"]["protocolVersion"], "2024-11-05");
    for tool in tools(&older[1]) {
        assert!(tool.get("outputSchema").is_none(), "{tool}");
        assert!(tool["annotations"].is_object(), "{tool}");
    }
    let answer = &older[2]["result"];
    assert!(answer.get("structuredContent").is_none(), "{answer}");
    assert_ne!(answer["isError"], true, "{answer}");
    let text = answer["content"][0]["text"].as_str().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(text).unwrap(),
        json!({"chats": []})
    );

    // One it does not know: the newest. JSON-RPC's errors in v2's words; the notification gets
    // no answer.
    assert_eq!(unknown.len(), 10, "{unknown:?}");
    assert_eq!(unknown[0]["result"]["protocolVersion"], "2025-11-25");
    assert!(
        tools(&unknown[1])
            .iter()
            .all(|t| t["outputSchema"].is_object())
    );
    assert_eq!(unknown[2], json!({"jsonrpc": "2.0", "id": 3, "result": {}}));
    assert_eq!(
        unknown[3]["error"],
        json!({"code": -32601, "message": "Method not found: nope/nothing"})
    );
    assert_eq!(
        unknown[4]["error"],
        json!({"code": -32602, "message": "Unknown tool: delete_everything"})
    );
    assert_eq!(
        unknown[5],
        json!({"jsonrpc": "2.0", "id": null,
            "error": {"code": -32700, "message": "Parse error"}})
    );
    assert_eq!(
        unknown[6],
        json!({"jsonrpc": "2.0", "id": null,
            "error": {"code": -32600, "message": "Invalid request"}})
    );
    assert_eq!(unknown[7]["result"], json!({"resources": []}));
    assert_eq!(unknown[8]["result"], json!({"prompts": []}));
    assert_eq!(unknown[9], json!({"jsonrpc": "2.0", "id": 8, "result": {}}));

    // An outside client is told what the server is for it.
    assert_eq!(
        outside[0]["result"]["instructions"],
        "See and steer the agent chats running in Faustian on this computer.",
        "{outside:?}"
    );
}
