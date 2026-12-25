//! v2's Node hub (`extension/remote/hub.js` at the pinned commit, from `FAUSTIAN_V2`) in a scratch
//! home, and a fake v2 window on its socket that owns chats, answers transcript requests and sends
//! update rounds (as v2's own `test/link-hub.test.js` does).
//!
//! The hub runs with its own HOME / USERPROFILE, so it listens at that home's address and writes
//! only there; it is killed through its own child handle, never by name.

#![allow(dead_code)]

use faustian_link::discover;
use faustian_link::transport::Target;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;

/// v2's extension folder, or `None` (the test is skipped, loudly) when `FAUSTIAN_V2` is not set.
/// With `FAUSTIAN_LINK_REQUIRE_NODE=1` (CI) a missing `FAUSTIAN_V2` fails instead.
pub fn v2_extension() -> Option<PathBuf> {
    match std::env::var_os("FAUSTIAN_V2") {
        Some(p) => Some(PathBuf::from(p)),
        None if std::env::var("FAUSTIAN_LINK_REQUIRE_NODE").as_deref() == Ok("1") => {
            panic!("FAUSTIAN_V2 is not set, and FAUSTIAN_LINK_REQUIRE_NODE=1")
        }
        None => {
            eprintln!(
                "SKIPPED: FAUSTIAN_V2 (v2's extension folder) is not set; the Node hub tests did not run"
            );
            None
        }
    }
}

/// A scratch home with a short path (a Unix socket path must stay under ~100 bytes).
pub fn scratch_home() -> tempfile::TempDir {
    let base = if cfg!(unix) {
        PathBuf::from("/tmp")
    } else {
        std::env::temp_dir()
    };
    tempfile::Builder::new()
        .prefix("flk-h")
        .tempdir_in(base)
        .unwrap()
}

pub fn node() -> String {
    std::env::var("FAUSTIAN_NODE").unwrap_or_else(|_| "node".into())
}

/// Clears what would make the hub or a v2 client think it runs inside a Faustian chat.
pub fn scrub(cmd: &mut Command, home: &Path) {
    for v in [
        "FAUSTIAN_CHAT",
        "FAUSTIAN_CHAT_TOKEN",
        "FAUSTIAN_TOKEN",
        "FAUSTIAN_MCP_TOKEN",
        "FAUSTIAN_HOST",
        "FAUSTIAN_HOME",
    ] {
        cmd.env_remove(v);
    }
    cmd.env("HOME", home).env("USERPROFILE", home);
}

/// v2's hub.
pub struct NodeHub {
    child: Child,
    pub home: PathBuf,
    ext: PathBuf,
}

impl NodeHub {
    /// Starts it and waits until its socket or pipe answers.
    pub async fn start(ext: &Path, home: &Path) -> NodeHub {
        let mut cmd = Command::new(node());
        cmd.arg(ext.join("remote").join("hub.js")).current_dir(ext);
        scrub(&mut cmd, home);
        cmd.env("ELECTRON_RUN_AS_NODE", "1")
            // Stay up between the tests' connections.
            .env("FAUSTIAN_HUB_IDLE_MS", "600000")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::inherit())
            .kill_on_drop(true);
        let child = cmd.spawn().expect("node runs v2's hub");
        let hub = NodeHub {
            child,
            home: home.to_path_buf(),
            ext: ext.to_path_buf(),
        };
        hub.wait_up().await;
        hub
    }

    pub fn target(&self) -> Target {
        Target::from(discover::v2_address(&self.home))
    }

    /// Polls the address until it accepts (the hub process says nothing when it is ready; v2's
    /// own tests poll the same way). Real waiting: an outside process, no clock to fake.
    async fn wait_up(&self) {
        let target = self.target();
        for _ in 0..400 {
            if target.dial().await.is_ok() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("v2's hub did not come up at {target:?}");
    }

    /// Kills it (a crash: no goodbye), through its own handle.
    pub async fn kill(&mut self) {
        let _ = self.child.kill().await;
    }

    /// Starts it again in the same home.
    pub async fn restart(&mut self) {
        self.kill().await;
        let again = NodeHub::start(&self.ext, &self.home).await;
        *self = again;
    }
}

/// One chat a fake window owns.
#[derive(Clone)]
pub struct WinChat {
    pub id: String,
    pub nickname: String,
    pub state: String,
    pub items: Vec<Value>,
}

impl WinChat {
    pub fn new(id: &str, nickname: &str, state: &str, n: usize) -> Self {
        let items = (0..n).map(|i| json!({"id": format!("{id}-{i}"), "kind": "agent", "text": format!("line {i}")})).collect();
        WinChat {
            id: id.into(),
            nickname: nickname.into(),
            state: state.into(),
            items,
        }
    }

    fn summary(&self) -> Value {
        json!({ "id": self.id, "nickname": self.nickname, "tool": "claude", "toolName": "Claude Code", "accountLabel": "Work",
                "cwd": "/p/proj", "project": "proj", "title": "t", "state": self.state, "autoApprove": false, "options": [] })
    }
}

/// A fake v2 window: joins with `hello{role:'window'}` and its chats.
pub struct FakeWindow {
    out: mpsc::UnboundedSender<Value>,
    chats: Arc<Mutex<HashMap<String, WinChat>>>,
    pub id: Arc<Mutex<Option<String>>>,
    /// `follow` messages the hub sent (chat id, on).
    pub follows: Arc<Mutex<Vec<(String, bool)>>>,
    _task: tokio::task::JoinHandle<()>,
}

impl FakeWindow {
    pub async fn join(target: &Target, chats: Vec<WinChat>) -> FakeWindow {
        let io = target.dial().await.expect("the hub is up").io;
        let (r, mut w) = tokio::io::split(io);
        let (out, mut out_rx) = mpsc::unbounded_channel::<Value>();
        let map: HashMap<String, WinChat> =
            chats.iter().map(|c| (c.id.clone(), c.clone())).collect();
        let chats_arc = Arc::new(Mutex::new(map));
        let id = Arc::new(Mutex::new(None));
        let follows = Arc::new(Mutex::new(Vec::new()));
        out.send(json!({"t": "hello", "role": "window", "label": "One"}))
            .unwrap();
        out.send(
            json!({"t": "chats", "list": chats.iter().map(WinChat::summary).collect::<Vec<_>>()}),
        )
        .unwrap();
        let (welcomed_tx, mut welcomed_rx) = mpsc::channel::<()>(1);
        let task = {
            let (out, chats, id, follows) =
                (out.clone(), chats_arc.clone(), id.clone(), follows.clone());
            tokio::spawn(async move {
                let mut lines = BufReader::new(r).lines();
                loop {
                    tokio::select! {
                        m = out_rx.recv() => {
                            let Some(m) = m else { return };
                            let mut line = serde_json::to_vec(&m).unwrap();
                            line.push(b'\n');
                            if w.write_all(&line).await.is_err() { return; }
                        }
                        line = lines.next_line() => {
                            let Ok(Some(line)) = line else { return };
                            let Ok(m) = serde_json::from_str::<Value>(&line) else { continue };
                            match m["t"].as_str() {
                                Some("welcome") => {
                                    *id.lock().unwrap() = m["window"].as_str().map(str::to_string);
                                    let _ = welcomed_tx.send(()).await;
                                }
                                Some("request") if m["kind"] == "transcript" => {
                                    let chats = chats.lock().unwrap();
                                    let items = chats.get(m["chat"].as_str().unwrap_or("")).map(|c| c.items.clone()).unwrap_or_default();
                                    let end = m["before"].as_u64().map(|b| b as usize).unwrap_or(items.len()).min(items.len());
                                    let start = end.saturating_sub(m["limit"].as_u64().unwrap_or(20) as usize);
                                    let page: Vec<Value> = items[start..end].iter().enumerate().map(|(n, i)| json!({"at": start + n, "kind": i["kind"], "text": i["text"]})).collect();
                                    let next = if start > 0 { json!(start) } else { Value::Null };
                                    let _ = out.send(json!({"t": "reply", "id": m["id"], "ok": true, "data": {"state": "idle", "items": page, "nextBefore": next}}));
                                }
                                Some("request") if m["kind"] == "accounts" => {
                                    let _ = out.send(json!({"t": "reply", "id": m["id"], "ok": true, "data": [{"id": "a1", "toolName": "Claude Code", "label": "Work"}]}));
                                }
                                Some("request") => {
                                    let _ = out.send(json!({"t": "reply", "id": m["id"], "ok": false, "error": "no"}));
                                }
                                Some("follow") => {
                                    let chat = m["chat"].as_str().unwrap_or("").to_string();
                                    let on = m["on"].as_bool().unwrap_or(false);
                                    follows.lock().unwrap().push((chat.clone(), on));
                                    if on {
                                        // A newly followed chat gets a whole round, as a window sends it.
                                        let chats = chats.lock().unwrap();
                                        if let Some(c) = chats.get(&chat) {
                                            let _ = out.send(update_msg(c, &c.items, true));
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            })
        };
        tokio::time::timeout(Duration::from_secs(20), welcomed_rx.recv())
            .await
            .expect("the hub welcomed the window");
        FakeWindow {
            out,
            chats: chats_arc,
            id,
            follows,
            _task: task,
        }
    }

    /// The chat's key at the hub: `<window id>:<chat id>`.
    pub fn key(&self, chat: &str) -> String {
        format!("{}:{chat}", self.id.lock().unwrap().clone().unwrap())
    }

    /// A new item in a chat, sent as an update round with only that item.
    pub fn add(&self, chat: &str, kind: &str, text: &str) {
        let mut chats = self.chats.lock().unwrap();
        let c = chats.get_mut(chat).unwrap();
        let item = json!({"id": format!("{chat}-{}", c.items.len()), "kind": kind, "text": text});
        c.items.push(item.clone());
        let _ = self.out.send(update_msg(c, &[item], false));
    }

    /// The window drops the chat (it closed).
    pub fn close_chat(&self, chat: &str) {
        let mut chats = self.chats.lock().unwrap();
        chats.remove(chat);
        let list: Vec<Value> = chats.values().map(WinChat::summary).collect();
        let _ = self.out.send(json!({"t": "chats", "list": list}));
    }
}

fn update_msg(c: &WinChat, items: &[Value], full: bool) -> Value {
    let order: Vec<Value> = c.items.iter().map(|i| i["id"].clone()).collect();
    json!({"t": "update", "chat": c.id, "msg": {"full": full, "order": order, "items": items, "meta": {"nickname": c.nickname, "state": c.state}}})
}

/// Runs v2's own `link/client.js` against `target`: each op of `calls` in turn, printing one JSON
/// line per call: `{"ok": data}` or `{"err": {"code", "message"}}`.
pub async fn v2_client_calls(
    ext: &Path,
    home: &Path,
    target: &Target,
    calls: &[(&str, Value)],
) -> Vec<Value> {
    let socket = match target {
        Target::Socket(p) => p.display().to_string(),
        Target::Pipe(p) => p.clone(),
        other => panic!("not a local target: {other:?}"),
    };
    let script = r#"
const { LinkClient } = require(process.argv[1]);
const calls = JSON.parse(process.argv[3]);
(async () => {
  const c = new LinkClient({ name: 'faustian-cli', version: '2', socket: process.argv[2], reconnect: false, timeout: 20000 });
  for (const [op, args] of calls) {
    try { const d = await c.call(op, args); process.stdout.write(JSON.stringify({ ok: d === undefined ? null : d }) + '\n'); }
    catch (e) { process.stdout.write(JSON.stringify({ err: { code: e.code, message: e.message } }) + '\n'); }
  }
  c.close();
})();
"#;
    let calls_json = serde_json::to_string(
        &calls
            .iter()
            .map(|(op, a)| json!([op, a]))
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let mut cmd = Command::new(node());
    cmd.arg("-e")
        .arg(script)
        .arg(ext.join("link").join("client.js"))
        .arg(socket)
        .arg(calls_json);
    scrub(&mut cmd, home);
    let out = cmd.output().await.expect("node runs v2's client");
    assert!(
        out.status.success(),
        "v2 client failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}
