//! Stand-in agents for `chats-5` and `idle-cpu`: v2's Node stub agent (bench/stub-agent/stub-agent.js,
//! copied from v2 `extension/test/stub-agent.js`, MIT), spoken to over ACP on stdio. Plan/00 C14:
//! the Node stub first; a Rust port only if the harness must avoid Node's start cost.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

pub struct StubAgent {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    next: u64,
    pub session: String,
    /// `session/update` notifications seen so far.
    pub updates: usize,
}

/// Where the stub agent script is: `FAUSTIAN_STUB_AGENT`, else the repo copy.
pub fn script() -> PathBuf {
    std::env::var_os("FAUSTIAN_STUB_AGENT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bench/stub-agent/stub-agent.js")
        })
}

impl StubAgent {
    /// Starts one agent and opens a session in `cwd`.
    pub fn start(cwd: &std::path::Path) -> std::io::Result<Self> {
        let node = std::env::var("FAUSTIAN_NODE").unwrap_or_else(|_| "node".into());
        let mut child = Command::new(node)
            .arg(script())
            .env("STUB_AGENT_LOG", "")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(&line)
                    && tx.send(v).is_err()
                {
                    break;
                }
            }
        });
        let mut a = StubAgent {
            child,
            stdin,
            rx,
            next: 1,
            session: String::new(),
            updates: 0,
        };
        a.call(
            "initialize",
            json!({ "protocolVersion": 1, "clientCapabilities": {} }),
        )?;
        let r = a.call("session/new", json!({ "cwd": cwd, "mcpServers": [] }))?;
        a.session = r["sessionId"].as_str().unwrap_or_default().to_owned();
        Ok(a)
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Sends a request and waits for its answer, counting notifications on the way.
    pub fn call(&mut self, method: &str, params: Value) -> std::io::Result<Value> {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        writeln!(self.stdin, "{msg}")?;
        self.stdin.flush()?;
        loop {
            let m = self.rx.recv_timeout(Duration::from_secs(30)).map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!("no answer to {method}"),
                )
            })?;
            if m.get("method").and_then(Value::as_str) == Some("session/update") {
                self.updates += 1;
            }
            if m.get("id").and_then(Value::as_u64) == Some(id) && m.get("method").is_none() {
                if let Some(e) = m.get("error") {
                    return Err(std::io::Error::other(e.to_string()));
                }
                return Ok(m["result"].clone());
            }
        }
    }

    /// One turn: the script lines are the stub's instructions (`REPLY: …`).
    pub fn prompt(&mut self, text: &str) -> std::io::Result<Value> {
        let session = self.session.clone();
        self.call(
            "session/prompt",
            json!({ "sessionId": session, "prompt": [{ "type": "text", "text": text }] }),
        )
    }
}

impl Drop for StubAgent {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
