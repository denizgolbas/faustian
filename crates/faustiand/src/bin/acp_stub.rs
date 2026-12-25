//! `faustian-acp-stub`: a test stand-in for an ACP agent (faustiand's tests use it through
//! `FAUSTIAN_TEST_ACP`; never used otherwise). It answers `initialize` and `session/new`, and a
//! `session/prompt` with "echo: <text>" sent in three `agent_message_chunk` updates. A prompt
//! containing "permission" first asks for a permission (options `allow` = allow once, `reject` =
//! reject once), waits for the answer and adds it to the echo ("(allowed)", "(rejected)",
//! "(cancelled)"); one containing "exit" ends the process; one containing "refuse" ends its turn
//! with `stopReason` "refusal". In a folder whose name contains "no-session", `session/new`
//! fails, after the stub wrote its pid to `stub.pid` in that folder.

use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn send(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn main() {
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    let mut next = 1000u64;
    while let Some(Ok(line)) = lines.next() {
        let Ok(m) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let (Some(method), Some(id)) = (m["method"].as_str(), m.get("id").cloned()) else {
            continue;
        };
        match method {
            "initialize" => send(
                &json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentCapabilities": {}}}),
            ),
            "session/new" => {
                let cwd = m["params"]["cwd"].as_str().unwrap_or("");
                if cwd.contains("no-session") {
                    let _ = std::fs::write(
                        std::path::Path::new(cwd).join("stub.pid"),
                        std::process::id().to_string(),
                    );
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "no session here"}}),
                    );
                } else {
                    send(&json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "stub-1"}}))
                }
            }
            "session/prompt" => {
                let sid = m["params"]["sessionId"].clone();
                let text: String = m["params"]["prompt"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p["text"].as_str())
                    .collect();
                if text.contains("exit") {
                    std::process::exit(3);
                }
                let mut answer = String::new();
                if text.contains("permission") {
                    next += 1;
                    send(
                        &json!({"jsonrpc": "2.0", "id": next, "method": "session/request_permission",
                        "params": {"sessionId": sid, "toolCall": {"title": "touch a file", "kind": "edit",
                            "rawInput": {"description": "make it", "file_path": "/tmp/stub-file"}}, "options": [
                            {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                            {"optionId": "reject", "name": "Reject", "kind": "reject_once"}]}}),
                    );
                    // The answer to this request (a session/cancel may come first: ignored).
                    while let Some(Ok(l)) = lines.next() {
                        let Ok(r) = serde_json::from_str::<Value>(&l) else {
                            continue;
                        };
                        if r["id"] == json!(next) && r.get("method").is_none() {
                            let o = &r["result"]["outcome"];
                            answer = match (o["outcome"].as_str(), o["optionId"].as_str()) {
                                (Some("selected"), Some("allow")) => " (allowed)".into(),
                                (Some("selected"), _) => " (rejected)".into(),
                                _ => " (cancelled)".into(),
                            };
                            break;
                        }
                    }
                }
                let reply = format!("echo: {text}{answer}");
                let third = reply.len().div_ceil(3);
                let chars: Vec<char> = reply.chars().collect();
                for part in chars.chunks(third.max(1)) {
                    let s: String = part.iter().collect();
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": s}}}}),
                    );
                }
                let stop = if text.contains("refuse") {
                    "refusal"
                } else {
                    "end_turn"
                };
                send(&json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": stop}}));
            }
            _ => send(
                &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "not here"}}),
            ),
        }
    }
}
