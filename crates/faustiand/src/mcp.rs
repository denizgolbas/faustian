//! `faustiand mcp`: the stdio MCP server a team chat's agent runs ([`crate::team`]). JSON-RPC
//! 2.0, one message per line. It only translates: each tool call goes to the hub over the team
//! socket with the chat's token ([`crate::team::TOKEN_ENV`]); the hub applies every rule. Its
//! errors never carry the token.

use crate::team::{self, LINE_MAX};
use serde_json::{Value, json};
use tokio::io::{AsyncWriteExt, BufReader, ReadHalf, WriteHalf};

/// MCP versions spoken, newest first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const NOT_RUNNING: &str = "Faustian's hub is not reachable (it stopped or started again); the team tools work again in the chat's next session.";

/// Runs the server on stdin and stdout until stdin ends; the exit code.
pub fn run() -> i32 {
    let token = std::env::var(team::TOKEN_ENV).unwrap_or_default();
    let address = std::env::var(team::ADDRESS_ENV).unwrap_or_default();
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("faustiand mcp: {e}");
            return 1;
        }
    };
    rt.block_on(serve(token, address));
    0
}

/// The tools, as `tools/list` gives them.
pub fn tools() -> Value {
    json!([
        {
            "name": "list_chats",
            "description": "The chats of your team (the chats started with the team on, yours among them, marked \"you\"): each one's key, nickname, state, account and folder, and whether it is closed.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
        },
        {
            "name": "read_chat",
            "description": "The latest messages of a team chat: what the user and the agents wrote, and the titles of the agent's tool calls.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "chat": {"type": "string", "description": "The chat's key or nickname (list_chats gives them)."},
                    "tail": {"type": "integer", "minimum": 1, "maximum": team::limits::READ_TAIL,
                        "description": "How many of its latest items (20 when not given)."},
                },
                "required": ["chat"],
                "additionalProperties": false,
            },
        },
        {
            "name": "send_message",
            "description": "Sends a message to another chat of your team. It waits its turn there as the user's messages do; the agent there answers it, and the answer comes back to your chat as a new message. With wait, the answer comes in this call instead (when it comes within timeoutSeconds). A chain of messages between agents stops after a few in a row; the user's next message starts a new one.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "chat": {"type": "string", "description": "The chat's key or nickname (list_chats gives them)."},
                    "text": {"type": "string", "maxLength": team::limits::TEXT_MAX},
                    "wait": {"type": "boolean", "description": "Wait for the answer in this call (false by default)."},
                    "timeoutSeconds": {"type": "integer", "minimum": 1, "maximum": team::limits::WAIT_MAX,
                        "description": "With wait, how long to wait (45 when not given)."},
                },
                "required": ["chat", "text"],
                "additionalProperties": false,
            },
        },
        {
            "name": "start_agent",
            "description": "Starts a new agent in a new chat of your team, with your account, in your folder or a folder inside it. prompt is its first message, from you: its answer comes back to your chat as a new message (with wait, in this call). The new chat says you started it; the user sees it and may stop it. Only a few may be open at a time, and a chain of agents starting agents is short.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "prompt": {"type": "string", "maxLength": team::limits::TEXT_MAX, "description": "Its first message."},
                    "folder": {"type": "string", "description": "Where it works: your folder (when not given), or a folder inside it (a full path, or one relative to your folder)."},
                    "wait": {"type": "boolean", "description": "Wait for its answer to the first message in this call (false by default)."},
                    "timeoutSeconds": {"type": "integer", "minimum": 1, "maximum": team::limits::WAIT_MAX,
                        "description": "With wait, how long to wait (45 when not given)."},
                },
                "required": ["prompt"],
                "additionalProperties": false,
            },
        },
        from_ops("reply.wait"),
        from_ops("chat.stop"),
    ])
}

/// The MCP tool of hub op `name` as the op table (`schema/ops.json`) has it, so its name,
/// arguments and words are v2's: the arguments for the user's terminal only are left out, and
/// the team's limits are put on the ones that have them.
fn from_ops(name: &str) -> Value {
    let op = faustian_proto::generated::ops::op(name).expect("an op of the table");
    let mut properties = serde_json::Map::new();
    let mut required = Vec::new();
    for a in op.args.iter().filter(|a| !a.cli) {
        let mut p = json!({"type": a.kind, "description": a.description});
        if a.name == "timeoutSeconds" {
            p["minimum"] = json!(1);
            p["maximum"] = json!(team::limits::WAIT_MAX);
        }
        properties.insert(a.name.into(), p);
        if a.required {
            required.push(a.name);
        }
    }
    json!({
        "name": op.tool.expect("an op with a tool"),
        "description": op.description,
        "inputSchema": {"type": "object", "properties": properties, "required": required,
            "additionalProperties": false},
    })
}

/// The hub op behind a tool.
fn op_of(tool: &str) -> Option<&'static str> {
    match tool {
        "list_chats" => Some("team.list"),
        "read_chat" => Some("team.read"),
        "send_message" => Some("team.send"),
        "start_agent" => Some("team.start"),
        "wait_reply" => Some("team.wait"),
        "stop" => Some("team.stopTurn"),
        _ => None,
    }
}

struct Conn {
    reader: BufReader<ReadHalf<faustian_link::transport::BoxIo>>,
    writer: WriteHalf<faustian_link::transport::BoxIo>,
    next: u64,
}

async fn serve(token: String, address: String) {
    let mut stdin = BufReader::new(tokio::io::stdin());
    let mut stdout = tokio::io::stdout();
    let mut hub: Option<Conn> = None;
    while let Ok(Some(line)) = team::read_line(&mut stdin, LINE_MAX).await {
        let Ok(m) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        // A notification (`notifications/initialized`, a cancel): nothing to answer.
        let Some(id) = m.get("id").cloned() else {
            continue;
        };
        let answer = match m["method"].as_str().unwrap_or("") {
            "initialize" => {
                let asked = m["params"]["protocolVersion"].as_str().unwrap_or("");
                let version = VERSIONS
                    .into_iter()
                    .find(|v| *v == asked)
                    .unwrap_or(VERSIONS[0]);
                json!({"jsonrpc": "2.0", "id": id, "result": {
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "faustian", "version": env!("CARGO_PKG_VERSION")},
                }})
            }
            "ping" => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
            "tools/list" => json!({"jsonrpc": "2.0", "id": id, "result": {"tools": tools()}}),
            "tools/call" => {
                let result = call(&mut hub, &token, &address, &m["params"]).await;
                json!({"jsonrpc": "2.0", "id": id, "result": result})
            }
            _ => json!({"jsonrpc": "2.0", "id": id,
                "error": {"code": -32601, "message": "method not found"}}),
        };
        let mut out = answer.to_string();
        out.push('\n');
        if stdout.write_all(out.as_bytes()).await.is_err() || stdout.flush().await.is_err() {
            break;
        }
    }
}

/// A tool call's MCP result: the hub's answer as text (and structured), or its refusal.
async fn call(hub: &mut Option<Conn>, token: &str, address: &str, params: &Value) -> Value {
    let name = params["name"].as_str().unwrap_or("");
    let Some(op) = op_of(name) else {
        return failed(&format!("There is no tool named {name:?}."));
    };
    let args = match &params["arguments"] {
        Value::Null => json!({}),
        a => a.clone(),
    };
    if hub.is_none() {
        match connect(token, address).await {
            Ok(c) => *hub = Some(c),
            Err(message) => return failed(&message),
        }
    }
    let conn = hub.as_mut().expect("connected above");
    conn.next += 1;
    let id = conn.next;
    match ask(conn, &json!({"id": id, "op": op, "args": args})).await {
        Some(r) if r.get("result").is_some() => {
            let result = r["result"].clone();
            json!({
                "content": [{"type": "text", "text": serde_json::to_string_pretty(&result).unwrap_or_default()}],
                "structuredContent": result,
            })
        }
        Some(r) => failed(&refusal(&r["error"])),
        None => {
            *hub = None;
            failed(NOT_RUNNING)
        }
    }
}

fn failed(message: &str) -> Value {
    json!({"content": [{"type": "text", "text": message}], "isError": true})
}

/// A refusal as the agent reads it: its code, then the hub's words.
fn refusal(e: &Value) -> String {
    let message = e["message"].as_str().unwrap_or("refused");
    match e["code"].as_str() {
        Some(code) => format!("{code}: {message}"),
        None => message.to_string(),
    }
}

async fn connect(token: &str, address: &str) -> Result<Conn, String> {
    if token.is_empty() || address.is_empty() {
        return Err(NOT_RUNNING.into());
    }
    let target = faustian_link::Target::from(team::address_from(address));
    let dialed = target.dial().await.map_err(|_| NOT_RUNNING.to_string())?;
    let (r, w) = tokio::io::split(dialed.io);
    let mut conn = Conn {
        reader: BufReader::new(r),
        writer: w,
        next: 0,
    };
    match ask(&mut conn, &json!({"token": token})).await {
        Some(r) if r["ok"] == true => Ok(conn),
        Some(r) => Err(refusal(&r["error"])),
        None => Err(NOT_RUNNING.into()),
    }
}

/// Sends one line and reads the answer; none when the connection broke.
async fn ask(conn: &mut Conn, msg: &Value) -> Option<Value> {
    let mut line = msg.to_string();
    line.push('\n');
    conn.writer.write_all(line.as_bytes()).await.ok()?;
    conn.writer.flush().await.ok()?;
    let answer = team::read_line(&mut conn.reader, LINE_MAX).await.ok()??;
    serde_json::from_str(&answer).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each tool is a tool of the op table (v2's name) and reaches a hub op; the ones made from
    /// the table take what it says, as v2's tools did.
    #[test]
    fn the_tools_are_v2s_tools_and_each_reaches_the_hub() {
        let tools = tools();
        let mut names = Vec::new();
        for t in tools.as_array().unwrap() {
            let name = t["name"].as_str().unwrap();
            assert!(op_of(name).is_some(), "{name} reaches no hub op");
            let op = faustian_proto::generated::ops::OPS
                .iter()
                .find(|o| o.tool == Some(name))
                .unwrap_or_else(|| panic!("{name} is no tool of the op table"));
            if ["wait_reply", "stop"].contains(&name) {
                let props = t["inputSchema"]["properties"].as_object().unwrap();
                let args: Vec<&str> = op.args.iter().filter(|a| !a.cli).map(|a| a.name).collect();
                assert_eq!(props.keys().map(String::as_str).collect::<Vec<_>>(), {
                    let mut a = args.clone();
                    a.sort_unstable();
                    a
                });
                let required: Vec<&str> = op
                    .args
                    .iter()
                    .filter(|a| a.required)
                    .map(|a| a.name)
                    .collect();
                assert_eq!(t["inputSchema"]["required"], json!(required), "{name}");
                assert_eq!(t["description"], op.description, "{name}");
            }
            assert!(!names.contains(&name), "{name} twice");
            names.push(name);
        }
        assert_eq!(
            names,
            [
                "list_chats",
                "read_chat",
                "send_message",
                "start_agent",
                "wait_reply",
                "stop"
            ]
        );
    }
}
