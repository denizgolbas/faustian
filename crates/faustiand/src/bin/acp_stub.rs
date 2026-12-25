//! `faustian-acp-stub`: a test stand-in for an ACP agent (faustiand's tests use it through
//! `FAUSTIAN_TEST_ACP`; never used otherwise). It answers `initialize` and `session/new`, and a
//! `session/prompt` with "echo: <text>" sent in three `agent_message_chunk` updates. A prompt
//! containing "permission" first asks for a permission; one containing "exit" ends the process;
//! one containing "refuse" ends its turn with `stopReason` "refusal".

use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn send(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn main() {
    let stdin = std::io::stdin();
    let mut next = 1000u64;
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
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
                send(&json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "stub-1"}}))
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
                if text.contains("permission") {
                    next += 1;
                    send(
                        &json!({"jsonrpc": "2.0", "id": next, "method": "session/request_permission",
                        "params": {"sessionId": sid, "toolCall": {"title": "touch a file"}, "options": []}}),
                    );
                }
                let reply = format!("echo: {text}");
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
