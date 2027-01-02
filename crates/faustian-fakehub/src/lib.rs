//! A fake hub for the CLI's golden tests (CLI-1.19, plan/11 §13). It speaks the real Link
//! protocol (faustian-proto's codecs, NDJSON or framed), answers `hello` with a `welcome` and
//! replays **recorded frames**: each line of a script is a call and the `result` (or `bye`) the
//! hub sent for it, as the wire has them.
//!
//! ```text
//! {"call": {"op": "hub.status"}, "result": {"ok": true, "data": {"protocol": 4}}}
//! {"call": {"op": "chat.read", "args": {"chat": "nope"}}, "result": {"ok": false, "code": "NOT_FOUND", "error": "no chat named nope", "detail": {"what": "chat"}}}
//! {"call": {"op": "test.drain"}, "bye": {"code": "DRAINING", "error": "upgrading"}}
//! ```
//!
//! A call takes the first line whose `op` is its op and whose `args` (when given) are all in its
//! args; a call no line answers gets `UNKNOWN_OP`, so a test sees a missing line instead of a
//! hang. It asks for no cookie (the CLI reaches it with `--socket`/`FAUSTIAN_SOCKET`).
//!
//! It runs on a thread of its own with its own runtime, so a synchronous test (trycmd) can start
//! it, point the CLI at [`FakeHub::address`], and read what it was asked ([`FakeHub::calls`]) and
//! who said hello ([`FakeHub::hellos`]).
//!
//! [`Script::v2`] greets as v2's Node hub does (`join` in v2's `extension/remote/hub.js`): only a
//! hello with `role: "client"` is a client (protocol 3, a welcome with `client`); any other role
//! is taken for a window: a welcome with `window` and no `client`, then the window's `status`,
//! and nothing it sends after is answered.

use faustian_proto::frame::{self, Frame, FrameDecoder};
use faustian_proto::{
    Bye, CallResult, ErrorCode, Framing, Msg, NdjsonDecoder, Welcome, detect, ndjson,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// One line of a script.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub call: CallMatch,
    /// The `result` frame as the hub sent it, without `t` and `id`.
    #[serde(default)]
    pub result: Option<Map<String, Value>>,
    /// Or the `bye` frame that ended the connection.
    #[serde(default)]
    pub bye: Option<Map<String, Value>>,
}

/// What call a line answers.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallMatch {
    pub op: String,
    /// These args, each equal in the call (others may be there too); none: any call of the op.
    #[serde(default)]
    pub args: Option<Map<String, Value>>,
}

impl CallMatch {
    fn matches(&self, op: &str, args: &Map<String, Value>) -> bool {
        self.op == op
            && self
                .args
                .as_ref()
                .is_none_or(|want| want.iter().all(|(k, v)| args.get(k) == Some(v)))
    }
}

/// The frames a fake hub replays.
#[derive(Debug, Clone, Default)]
pub struct Script {
    pub lines: Vec<Line>,
    /// Greets as v2's hub does (see the crate docs).
    pub v2: bool,
}

impl Script {
    /// JSON Lines; empty lines and lines starting with `//` are skipped. Each line must be a
    /// call with a `result` or a `bye` that faustian-proto reads.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = Vec::new();
        for (n, l) in text.lines().enumerate() {
            let l = l.trim();
            if l.is_empty() || l.starts_with("//") {
                continue;
            }
            let line: Line = serde_json::from_str(l).map_err(|e| format!("line {}: {e}", n + 1))?;
            match (&line.result, &line.bye) {
                (Some(r), None) => {
                    result_frame(0, r).map_err(|e| format!("line {}: result: {e}", n + 1))?;
                }
                (None, Some(b)) => {
                    serde_json::from_value::<Bye>(Value::Object(b.clone()))
                        .map_err(|e| format!("line {}: bye: {e}", n + 1))?;
                }
                _ => return Err(format!("line {}: give a result or a bye", n + 1)),
            }
            lines.push(line);
        }
        Ok(Script { lines, v2: false })
    }

    /// This script, greeted as v2's hub greets (see the crate docs).
    pub fn v2(mut self) -> Self {
        self.v2 = true;
        self
    }

    /// Every `*.jsonl` of `dir`, by name.
    pub fn load_dir(dir: &Path) -> Result<Self, String> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
            .collect();
        files.sort();
        let mut all = Script::default();
        for f in files {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let s = Script::parse(&text).map_err(|e| format!("{}: {e}", f.display()))?;
            all.lines.extend(s.lines);
        }
        Ok(all)
    }

    fn answer(&self, id: u64, op: &str, args: &Map<String, Value>) -> Msg {
        match self.lines.iter().find(|l| l.call.matches(op, args)) {
            Some(Line { bye: Some(b), .. }) => Msg::Bye(
                serde_json::from_value(Value::Object(b.clone())).expect("checked when parsed"),
            ),
            Some(Line {
                result: Some(r), ..
            }) => Msg::Result(result_frame(id, r).expect("checked when parsed")),
            _ => Msg::Result(CallResult {
                id,
                ok: false,
                data: None,
                error: Some(format!(
                    "fakehub: no line answers {op} {}",
                    Value::Object(args.clone())
                )),
                code: Some(ErrorCode::UnknownOp),
                retry_after_ms: None,
                detail: None,
            }),
        }
    }
}

fn result_frame(id: u64, r: &Map<String, Value>) -> Result<CallResult, serde_json::Error> {
    let mut r = r.clone();
    r.insert("id".into(), id.into());
    serde_json::from_value(Value::Object(r))
}

/// A running fake hub. Dropping it stops it.
pub struct FakeHub {
    address: String,
    log: Arc<Mutex<Vec<Value>>>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A fresh address in `dir` (a Unix socket) or a pipe name of this process (Windows).
pub fn temp_address(dir: &Path) -> String {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    if cfg!(windows) {
        let _ = dir;
        format!(r"\\.\pipe\faustian-fakehub-{}-{n}", std::process::id())
    } else {
        dir.join(format!("fakehub-{n}.sock")).display().to_string()
    }
}

impl FakeHub {
    /// Listens at `address` ([`temp_address`]) and serves `script` until dropped.
    pub fn start(script: Script, address: String) -> io::Result<Self> {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<io::Result<()>>();
        let (addr, log2) = (address.clone(), log.clone());
        let thread = std::thread::Builder::new()
            .name("fakehub".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                rt.block_on(serve(Arc::new(script), addr, log2, ready_tx, stop_rx));
            })?;
        ready_rx
            .recv()
            .map_err(|_| io::Error::other("the fake hub's thread ended"))??;
        Ok(FakeHub {
            address,
            log,
            stop: Some(stop_tx),
            thread: Some(thread),
        })
    }

    /// For `--socket` / `FAUSTIAN_SOCKET`.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The calls it received, in order: `{"op", "args"}`.
    pub fn calls(&self) -> Vec<Value> {
        self.log
            .lock()
            .expect("log")
            .iter()
            .filter(|e| e.get("op").is_some())
            .cloned()
            .collect()
    }

    /// The hellos its clients opened with, in order: each as the client sent it (its `token`
    /// among them, when it gave one).
    pub fn hellos(&self) -> Vec<Value> {
        self.log
            .lock()
            .expect("log")
            .iter()
            .filter_map(|e| e.get("hello").cloned())
            .collect()
    }
}

impl Drop for FakeHub {
    fn drop(&mut self) {
        if let Some(s) = self.stop.take() {
            let _ = s.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

type Log = Arc<Mutex<Vec<Value>>>;

#[cfg(unix)]
async fn serve(
    script: Arc<Script>,
    address: String,
    log: Log,
    ready: std::sync::mpsc::Sender<io::Result<()>>,
    mut stop: tokio::sync::oneshot::Receiver<()>,
) {
    let listener = match tokio::net::UnixListener::bind(&address) {
        Ok(l) => l,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let mut conn = 0u64;
    loop {
        tokio::select! {
            _ = &mut stop => break,
            a = listener.accept() => {
                let Ok((s, _)) = a else { continue };
                conn += 1;
                tokio::spawn(connection(s, conn, script.clone(), log.clone()));
            }
        }
    }
    let _ = std::fs::remove_file(&address);
}

#[cfg(windows)]
async fn serve(
    script: Arc<Script>,
    address: String,
    log: Log,
    ready: std::sync::mpsc::Sender<io::Result<()>>,
    mut stop: tokio::sync::oneshot::Receiver<()>,
) {
    use tokio::net::windows::named_pipe::ServerOptions;
    let mut server = match ServerOptions::new()
        .first_pipe_instance(true)
        .create(&address)
    {
        Ok(s) => s,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let mut conn = 0u64;
    loop {
        tokio::select! {
            _ = &mut stop => break,
            c = server.connect() => {
                if c.is_err() { continue; }
                let next = match ServerOptions::new().create(&address) {
                    Ok(s) => s,
                    Err(_) => break,
                };
                let s = std::mem::replace(&mut server, next);
                conn += 1;
                tokio::spawn(connection(s, conn, script.clone(), log.clone()));
            }
        }
    }
}

/// One client: hello → welcome, then each call's recorded answer.
async fn connection<S: AsyncRead + AsyncWrite + Unpin>(
    io: S,
    conn: u64,
    script: Arc<Script>,
    log: Log,
) {
    let (mut r, mut w) = tokio::io::split(io);
    let mut buf = Vec::new();
    let mut chunk = vec![0u8; 16 * 1024];
    let mut framing = None;
    let mut nd = NdjsonDecoder::new();
    let mut fr = FrameDecoder::new();
    let mut welcomed = false;
    // A v2 hub took this connection for a window.
    let mut window = false;
    loop {
        let n = match r.read(&mut chunk).await {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        match framing {
            None => {
                buf.extend_from_slice(&chunk[..n]);
                match detect(&buf) {
                    None => continue,
                    Some(Err(_)) => return,
                    Some(Ok(f)) => {
                        framing = Some(f);
                        match f {
                            Framing::Ndjson => nd.push(&buf),
                            Framing::Framed => fr.push(&buf),
                        }
                    }
                }
            }
            Some(Framing::Ndjson) => nd.push(&chunk[..n]),
            Some(Framing::Framed) => fr.push(&chunk[..n]),
        }
        let f = framing.expect("set above");
        loop {
            let msg = match f {
                Framing::Ndjson => match nd.next_msg() {
                    None => break,
                    Some(Ok(m)) => m,
                    Some(Err(e)) if e.is_fatal() => return,
                    Some(Err(_)) => continue,
                },
                Framing::Framed => match fr.next_frame() {
                    None => break,
                    Some(Ok(Frame::Msg(m))) => m,
                    Some(Ok(_)) => continue,
                    Some(Err(e)) if e.is_fatal() => return,
                    Some(Err(_)) => continue,
                },
            };
            let reply = if !welcomed {
                let Msg::Hello(hello) = msg else { return };
                welcomed = true;
                let role = serde_json::to_value(hello.role).unwrap_or(Value::Null);
                log.lock().expect("log").push(json!({
                    "hello": serde_json::to_value(&hello).unwrap_or(Value::Null)
                }));
                if script.v2 && f != Framing::Ndjson {
                    // v2's hub reads lines only.
                    return;
                }
                if script.v2 && role != "client" {
                    // v2's hub: a window's welcome, then (its hello read as a window's) the
                    // window's status; a window's messages are not calls.
                    let welcome = json!({"t": "welcome", "window": format!("w{conn}"),
                        "protocol": 3, "features": [], "built": 0});
                    let status = json!({"t": "status", "phone": false});
                    let lines = format!("{welcome}\n{status}\n");
                    if w.write_all(lines.as_bytes()).await.is_err() {
                        return;
                    }
                    window = true;
                    continue;
                }
                Msg::Welcome(Welcome {
                    protocol: if script.v2 {
                        3
                    } else {
                        faustian_proto::PROTOCOL as u64
                    },
                    features: if script.v2 {
                        Vec::new()
                    } else {
                        vec!["page".into()]
                    },
                    client: format!("fake{conn}"),
                    window: None,
                    built: None,
                    hub: None,
                    grants: None,
                    limits: None,
                    schema: None,
                    resume: None,
                    nonce: None,
                })
            } else if window {
                continue;
            } else if let Msg::Call(c) = msg {
                let args = c.args.unwrap_or_default();
                log.lock()
                    .expect("log")
                    .push(json!({"op": c.op, "args": Value::Object(args.clone())}));
                script.answer(c.id, &c.op, &args)
            } else {
                continue;
            };
            let mut bytes = Vec::new();
            let encoded = match f {
                Framing::Ndjson => ndjson::encode(&reply, &mut bytes),
                Framing::Framed => frame::encode_msg(&reply, &mut bytes),
            };
            if encoded.is_err() || w.write_all(&bytes).await.is_err() {
                return;
            }
            if matches!(reply, Msg::Bye(_)) {
                let _ = w.shutdown().await;
                return;
            }
        }
    }
}
