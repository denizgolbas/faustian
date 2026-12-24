//! MCP semantics, ported line for line from v2 `mcp-server/server.js`: versions, `tools/list`
//! filtered by grants and `agentsIf`, `tools/call` as Link ops, image content, error texts and
//! the long timeouts of `wait`. One `Session` per MCP connection (stdio relay, HTTP session, or
//! an ACP chat); all of them live in the one `serve` process.

use crate::hub::{CallError, HubConn, HubPool};
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// MCP versions spoken, newest first. Structured results came with 2025-06-18.
pub const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// The stateless revision MCP-over-ACP uses (no `initialize`; version in `_meta`).
pub const ACP_VERSION: &str = "2026-07-28";

fn structured(protocol: &str) -> bool {
    matches!(protocol, "2025-11-25" | "2025-06-18" | ACP_VERSION)
}

const NOT_RUNNING: &str = "Faustian is not running. Open Faustian and try again.";
const NOT_CONNECTED_AGENT: &str = "This chat is not known to Faustian any more (it was closed, or Faustian restarted). Reopen the chat to use these tools.";
const NOT_CONNECTED_CLIENT: &str = "not connected: run \"Faustian: Connect An MCP Client\" in Faustian and set the FAUSTIAN_MCP_TOKEN it gives.";

pub struct Arg {
    name: String,
    spec: Value,
    required: bool,
    cli: bool,
}

pub struct Op {
    name: String,
    tool: Option<String>,
    description: String,
    grant: Option<String>,
    agent_grant: Option<String>,
    agents: bool,
    agents_if: Option<String>,
    routable: bool,
    args: Vec<Arg>,
}

pub struct Ops {
    pub version: String,
    machine_arg: Value,
    ops: Vec<Op>,
}

impl Ops {
    pub fn parse(text: &str) -> Ops {
        let v: Value = serde_json::from_str(text).expect("ops.json");
        let s = |x: &Value| x.as_str().map(str::to_string);
        let ops = v["ops"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| Op {
                name: s(&o["name"]).unwrap(),
                tool: s(&o["tool"]),
                description: s(&o["description"]).unwrap_or_default(),
                grant: s(&o["grant"]),
                agent_grant: s(&o["agentGrant"]),
                agents: o["agents"].as_bool() != Some(false),
                agents_if: s(&o["agentsIf"]),
                routable: o["routable"].as_bool() == Some(true),
                args: o["args"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| Arg {
                        name: s(&a["name"]).unwrap(),
                        spec: a.clone(),
                        required: a["required"].as_bool() == Some(true),
                        cli: a["cli"].as_bool() == Some(true),
                    })
                    .collect(),
            })
            .collect();
        Ops {
            version: s(&v["version"]).unwrap_or_else(|| "0.0.0".into()),
            machine_arg: v["machineArg"].clone(),
            ops,
        }
    }

    fn by_tool(&self, name: &str) -> Option<&Op> {
        self.ops.iter().find(|o| o.tool.as_deref() == Some(name))
    }
}

/// An argument of the ops table as JSON Schema.
fn schema_of(spec: &Value) -> Value {
    let mut s = Map::new();
    s.insert("type".into(), spec["type"].clone());
    s.insert("description".into(), spec["description"].clone());
    match spec["type"].as_str() {
        Some("integer") => {
            if !spec["min"].is_null() {
                s.insert("minimum".into(), spec["min"].clone());
            }
            if !spec["max"].is_null() {
                s.insert("maximum".into(), spec["max"].clone());
            }
        }
        Some("string") => {
            let n = spec["maxLength"]
                .as_u64()
                .filter(|n| *n > 0)
                .unwrap_or(10000);
            s.insert("maxLength".into(), json!(n));
        }
        _ => {}
    }
    Value::Object(s)
}

fn tool_of(ops: &Ops, op: &Op, protocol: &str) -> Value {
    let mut args: Vec<(String, Value, bool)> = op
        .args
        .iter()
        .filter(|a| !a.cli)
        .map(|a| (a.name.clone(), a.spec.clone(), a.required))
        .collect();
    if op.routable && !op.args.iter().any(|a| a.name == "machine") {
        args.push(("machine".into(), ops.machine_arg.clone(), false));
    }
    let props: Map<String, Value> = args
        .iter()
        .map(|(n, s, _)| (n.clone(), schema_of(s)))
        .collect();
    let required: Vec<&String> = args.iter().filter(|a| a.2).map(|a| &a.0).collect();
    let mut tool = json!({
        "name": op.tool,
        "description": op.description,
        "inputSchema": { "type": "object", "properties": props, "required": required, "additionalProperties": false },
        "annotations": { "readOnlyHint": op.grant.as_deref() == Some("read"), "openWorldHint": false },
    });
    if structured(protocol) {
        tool["outputSchema"] = json!({ "type": "object", "additionalProperties": true });
    }
    tool
}

pub struct Ctx {
    pub ops: Ops,
    pub pool: HubPool,
}

pub struct Session {
    ctx: Arc<Ctx>,
    token: String,
    agent: bool,
    protocol: Mutex<String>,
    client_name: Mutex<String>,
    conn: tokio::sync::Mutex<Option<Arc<HubConn>>>,
}

fn tool_error(text: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": true })
}

impl Session {
    /// A chat's token always wins over a client token (server.js:21-24).
    pub fn new(ctx: Arc<Ctx>, chat_token: &str, mcp_token: &str) -> Session {
        let token = if chat_token.is_empty() {
            mcp_token
        } else {
            chat_token
        };
        Session {
            ctx,
            token: token.to_string(),
            agent: !chat_token.is_empty(),
            protocol: Mutex::new(VERSIONS[0].to_string()),
            client_name: Mutex::new("mcp client".into()),
            conn: tokio::sync::Mutex::new(None),
        }
    }

    /// Whether a request with these tokens may use this session (HTTP sessions are per token).
    pub fn owned_by(&self, chat_token: &str, mcp_token: &str) -> bool {
        let token = if chat_token.is_empty() {
            mcp_token
        } else {
            chat_token
        };
        self.token == token && self.agent == !chat_token.is_empty()
    }

    fn not_connected(&self) -> &'static str {
        if self.agent {
            NOT_CONNECTED_AGENT
        } else {
            NOT_CONNECTED_CLIENT
        }
    }

    /// The connection to the hub, made at the first call; a dead one is made again.
    async fn connection(&self) -> Result<Arc<HubConn>, CallError> {
        let mut held = self.conn.lock().await;
        if let Some(c) = held.as_ref().filter(|c| !c.is_dead()) {
            return Ok(c.clone());
        }
        let name = if self.agent {
            "faustian-mcp (agent)".to_string()
        } else {
            format!("faustian-mcp ({})", self.client_name.lock().unwrap())
        };
        let c = self.ctx.pool.get(&self.token, &name).await?;
        *held = Some(c.clone());
        Ok(c)
    }

    async fn call(&self, op: &str, args: Value, timeout: Duration) -> Result<Value, CallError> {
        self.connection().await?.call(op, args, timeout).await
    }

    /// Whether the hub knows this session's token (an HTTP session is kept only then).
    pub async fn accepted(&self) -> bool {
        self.whoami().await.is_some()
    }

    async fn whoami(&self) -> Option<Value> {
        if self.token.is_empty() {
            return None;
        }
        self.call("whoami", json!({}), Duration::from_secs(5))
            .await
            .ok()
    }

    async fn tools(&self, protocol: &str) -> Vec<Value> {
        let me = self.whoami().await;
        let grants: Vec<String> = match &me {
            Some(m) => m["grants"]
                .as_array()
                .map(|g| {
                    g.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            None if self.agent => ["read", "message", "start", "jobs"]
                .map(String::from)
                .to_vec(),
            None => ["read", "message"].map(String::from).to_vec(),
        };
        let has = |g: &Option<String>| g.as_ref().is_some_and(|g| grants.contains(g));
        let agent = self.agent || me.as_ref().is_some_and(|m| m["role"] == "chat");
        let ops = &self.ctx.ops;
        ops.ops
            .iter()
            .filter(|op| op.tool.is_some())
            .filter(|op| {
                has(&op.grant) || (agent && op.agent_grant.is_some() && has(&op.agent_grant))
            })
            .filter(|op| !(agent && !op.agents))
            .filter(|op| {
                !(agent
                    && op
                        .agents_if
                        .as_ref()
                        .is_some_and(|k| !me.as_ref().is_some_and(|m| truthy(&m[k.as_str()]))))
            })
            .map(|op| tool_of(ops, op, protocol))
            .collect()
    }

    async fn call_tool(&self, name: &str, args: &Value, protocol: &str) -> Option<Value> {
        let op = self.ctx.ops.by_tool(name)?;
        if self.token.is_empty() {
            return Some(tool_error(self.not_connected()));
        }
        if self.agent && !op.agents {
            return Some(tool_error(
                "Agents cannot answer permission questions; only the user can.",
            ));
        }
        let mut given = Map::new();
        if let Some(a) = args.as_object() {
            for (k, v) in a {
                if v.is_null() || op.args.iter().any(|x| &x.name == k && x.cli) {
                    continue;
                }
                given.insert(k.clone(), v.clone());
            }
        }
        // A call that waits for a reply, or for the user's "Allow?", holds the request open that long.
        let waits = if truthy(given.get("wait").unwrap_or(&Value::Null))
            || op.name == "reply.wait"
            || op.name == "runs.wait"
        {
            let secs = js_number(given.get("timeoutSeconds"))
                .filter(|n| *n != 0.0 && !n.is_nan())
                .unwrap_or(45.0);
            (secs * 1000.0).max(0.0) as u64
        } else {
            0
        };
        let timeout = Duration::from_millis(150_000 + waits);
        match self.call(&op.name, Value::Object(given), timeout).await {
            Ok(data) => {
                let list_key = match op.name.as_str() {
                    "chats.list" => "chats",
                    "accounts.list" => "accounts",
                    "projects.list" => "projects",
                    "jobs.list" => "jobs",
                    "jobs.history" => "runs",
                    _ => "items",
                };
                let mut st = match data {
                    Value::Array(_) => json!({ list_key: data }),
                    Value::Object(_) => data,
                    other => json!({ "result": other }),
                };
                // A picture (screenshot_page) goes to the agent as an image, and its bytes only there.
                let image = image_of(&st);
                if image.is_some() {
                    st.as_object_mut().unwrap().remove("image");
                }
                let text = serde_json::to_string_pretty(&st).unwrap();
                let mut content: Vec<Value> = image.into_iter().collect();
                content.push(json!({ "type": "text", "text": text }));
                let mut r = json!({ "content": content });
                if structured(protocol) {
                    r["structuredContent"] = st;
                }
                Some(r)
            }
            Err(e) if e.code == "NOT_RUNNING" => Some(tool_error(NOT_RUNNING)),
            Err(e) if e.code == "NOT_CONNECTED" => Some(tool_error(self.not_connected())),
            Err(e) => Some(tool_error(&e.message)),
        }
    }

    /// Answers one MCP message; None for a notification. `protocol` is set for the stateless
    /// MCP-over-ACP form, which carries its version in each request's `_meta`.
    pub async fn handle(&self, msg: &Value, protocol: Option<&str>) -> Option<Value> {
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let is_request = !id.is_null();
        let method = msg["method"].as_str().unwrap_or("");
        let params = &msg["params"];
        let reply = |result: Value| Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
        let fail = |code: i64, message: String| {
            Some(
                json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
            )
        };
        let proto = || {
            protocol
                .map(str::to_string)
                .unwrap_or_else(|| self.protocol.lock().unwrap().clone())
        };
        match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or("");
                let chosen = if VERSIONS.contains(&asked) || asked == ACP_VERSION {
                    asked
                } else {
                    VERSIONS[0]
                };
                *self.protocol.lock().unwrap() = chosen.to_string();
                if let Some(n) = params["clientInfo"]["name"].as_str() {
                    *self.client_name.lock().unwrap() = n.chars().take(60).collect();
                }
                reply(json!({
                    "protocolVersion": chosen,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "faustian", "title": "Faustian", "version": self.ctx.ops.version },
                    "instructions": if self.agent {
                        "Reach the other agents open in Faustian: list them, read their chats, message them and wait for their replies, start agents."
                    } else {
                        "See and steer the agent chats running in Faustian on this computer."
                    },
                }))
            }
            // MCP 2026-07-28: what the server speaks, asked before (or instead of) initialize.
            "server/discover" => reply(json!({
                "supportedVersions": [ACP_VERSION, VERSIONS[0], VERSIONS[1], VERSIONS[2], VERSIONS[3]],
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "faustian", "title": "Faustian", "version": self.ctx.ops.version },
            })),
            "ping" => {
                if is_request {
                    reply(json!({}))
                } else {
                    None
                }
            }
            "tools/list" => reply(json!({ "tools": self.tools(&proto()).await })),
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or("");
                match self.call_tool(name, &params["arguments"], &proto()).await {
                    Some(r) => reply(r),
                    None => fail(-32602, format!("Unknown tool: {}", js_str(&params["name"]))),
                }
            }
            "resources/list" => reply(json!({ "resources": [] })),
            "prompts/list" => reply(json!({ "prompts": [] })),
            _ => {
                if is_request {
                    fail(-32601, format!("Method not found: {method}"))
                } else {
                    None
                }
            }
        }
    }
}

/// One line of input: the reply, a parse error, or nothing (a notification).
pub async fn handle_line(session: &Session, line: &str) -> Option<Value> {
    match serde_json::from_str::<Value>(line) {
        Err(_) => Some(error_null(-32700, "Parse error")),
        Ok(Value::Object(m)) => session.handle(&Value::Object(m), None).await,
        Ok(_) => Some(error_null(-32600, "Invalid request")),
    }
}

pub fn error_null(code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": null, "error": { "code": code, "message": message } })
}

/// An answer's picture (`image: {mimeType, data}`, base64 PNG or JPEG) as MCP image content.
fn image_of(data: &Value) -> Option<Value> {
    let img = data.get("image")?;
    let mime = img["mimeType"].as_str()?;
    let b64 = img["data"].as_str()?;
    if mime != "image/png" && mime != "image/jpeg" {
        return None;
    }
    let head: String = b64.chars().take(200).collect();
    let body = head.trim_end_matches('=');
    if body.is_empty()
        || !body
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/')
    {
        return None;
    }
    Some(json!({ "type": "image", "data": b64, "mimeType": mime }))
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `Number(x)` of JavaScript, for the values a tool's arguments can hold.
fn js_number(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if s.trim().is_empty() => Some(0.0),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "undefined".into(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_needs_base64_and_a_known_type() {
        let ok = json!({ "image": { "mimeType": "image/png", "data": "iVBORw0KGgo=" } });
        assert!(image_of(&ok).is_some());
        let bad = json!({ "image": { "mimeType": "image/gif", "data": "iVBORw0KGgo=" } });
        assert!(image_of(&bad).is_none());
        let junk = json!({ "image": { "mimeType": "image/png", "data": "<script>" } });
        assert!(image_of(&junk).is_none());
    }

    #[test]
    fn string_schema_gets_a_default_max_length() {
        let s = schema_of(&json!({ "type": "string", "description": "d", "maxLength": null }));
        assert_eq!(s["maxLength"], 10000);
        let i = schema_of(&json!({ "type": "integer", "description": "d", "min": 1, "max": 600 }));
        assert_eq!(i["maximum"], 600);
    }

    #[test]
    fn js_numbers() {
        assert_eq!(js_number(Some(&json!("30"))), Some(30.0));
        assert_eq!(js_number(Some(&json!(5))), Some(5.0));
        assert_eq!(js_number(None), None);
    }
}
