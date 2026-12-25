//! An ACP connection (Agent Client Protocol, JSON-RPC 2.0, one message per line on the agent's
//! stdio): the Rust form of v2's `acp.js`. The agent process is a child of the hub; no terminal.
//!
//! Requests from the agent are answered here: `session/request_permission` is refused
//! (`cancelled`, the preview has no permission cards yet) and reported to the session; anything
//! else gets "method not found".

use serde_json::{Value, json};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot};

/// What the agent tells the session.
#[derive(Debug)]
pub enum FromAgent {
    /// `session/update` params.
    Update(Value),
    /// The agent asked for a permission; it was refused.
    PermissionRefused(Value),
    /// The process ended: its exit code and the end of its stderr.
    Exited(Option<i32>, String),
}

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

/// Called for each thing the agent says, on the reader task, in the order the agent said them:
/// a result that follows an update is resolved only after that update was handled.
pub type Tell = Arc<dyn Fn(FromAgent) + Send + Sync>;

/// One agent process.
pub struct Acp {
    out: mpsc::UnboundedSender<String>,
    pending: Pending,
    next: AtomicU64,
    child: Mutex<Option<Child>>,
}

impl Acp {
    /// Starts `cmd` with piped stdio; what the agent says goes to `tell`.
    pub fn spawn(mut cmd: Command, tell: Tell) -> std::io::Result<Arc<Acp>> {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = cmd.spawn()?;
        let mut stdin = child.stdin.take().expect("piped");
        let stdout = child.stdout.take().expect("piped");
        let mut stderr = child.stderr.take().expect("piped");
        let (out, mut out_rx) = mpsc::unbounded_channel::<String>();
        let pending: Pending = Arc::default();
        let acp = Arc::new(Acp {
            out: out.clone(),
            pending: pending.clone(),
            next: AtomicU64::new(1),
            child: Mutex::new(Some(child)),
        });
        tokio::spawn(async move {
            while let Some(line) = out_rx.recv().await {
                if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
                    break;
                }
            }
        });
        let tail = Arc::new(Mutex::new(String::new()));
        let tail_w = tail.clone();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 4096];
            while let Ok(n) = stderr.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                let mut t = tail_w.lock().unwrap();
                t.push_str(&String::from_utf8_lossy(&buf[..n]));
                if t.len() > 4000 {
                    let cut = t.len() - 2000;
                    let cut = (cut..t.len()).find(|i| t.is_char_boundary(*i)).unwrap_or(0);
                    t.drain(..cut);
                }
            }
        });
        let me = acp.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                me.dispatch(msg, &tell);
            }
            let code = match me.child.lock().unwrap().as_mut() {
                Some(c) => c.try_wait().ok().flatten().and_then(|s| s.code()),
                None => None,
            };
            for (_, p) in me.pending.lock().unwrap().drain() {
                let _ = p.send(Err("the agent process exited".into()));
            }
            let t = tail.lock().unwrap().clone();
            tell(FromAgent::Exited(code, t));
        });
        Ok(acp)
    }

    fn dispatch(&self, msg: Value, tell: &Tell) {
        let method = msg.get("method").and_then(Value::as_str);
        let id = msg.get("id").cloned();
        match (method, id) {
            (Some(m), Some(id)) => {
                let params = msg.get("params").cloned().unwrap_or(Value::Null);
                let answer = if m == "session/request_permission" {
                    tell(FromAgent::PermissionRefused(params));
                    json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": {"outcome": "cancelled"}}})
                } else {
                    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("method not found: {m}")}})
                };
                self.write(&answer);
            }
            (Some("session/update"), None) => {
                tell(FromAgent::Update(
                    msg.get("params").cloned().unwrap_or(Value::Null),
                ));
            }
            (Some(_), None) => {}
            (None, Some(id)) => {
                let Some(id) = id.as_u64() else { return };
                if let Some(p) = self.pending.lock().unwrap().remove(&id) {
                    let r = match msg.get("error") {
                        Some(e) => Err(e
                            .get("message")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| e.to_string())),
                        None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
                    };
                    let _ = p.send(r);
                }
            }
            (None, None) => {}
        }
    }

    fn write(&self, msg: &Value) {
        let _ = self.out.send(format!("{msg}\n"));
    }

    /// Sends a request and waits for its result.
    pub async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        self.write(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        rx.await
            .unwrap_or_else(|_| Err("the agent process exited".into()))
    }

    /// Sends a notification.
    pub fn notify(&self, method: &str, params: Value) {
        self.write(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// Ends the process.
    pub fn kill(&self) {
        if let Some(c) = self.child.lock().unwrap().as_mut() {
            let _ = c.start_kill();
        }
    }
}
