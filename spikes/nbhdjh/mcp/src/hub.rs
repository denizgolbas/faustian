//! A Faustian Link client (v2 `link/client.js`): NDJSON over the hub's local socket.
//! `hello{role:'client', token}` → `welcome`, then `call{id, op, args}` → `result{id, ok, data|error, code}`.
//! `bye{error, code}` ends the connection with a reason.
//!
//! `serve` keeps one connection per token (the v2 hub has no "call on behalf of" field yet, plan
//! 05-deep §5.2), shared by every session that uses that token and closed when the last one ends.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::{mpsc, oneshot};

#[derive(Debug, Clone)]
pub struct CallError {
    pub code: String,
    pub message: String,
}

impl CallError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        CallError {
            code: code.to_string(),
            message: message.into(),
        }
    }
    pub fn not_running() -> Self {
        CallError::new("NOT_RUNNING", "Faustian is not running")
    }
}

type Pending = Mutex<HashMap<u64, oneshot::Sender<Result<Value, CallError>>>>;

struct Inner {
    pending: Pending,
    dead: AtomicBool,
}

impl Inner {
    fn fail_all(&self, err: &CallError) {
        self.dead.store(true, Ordering::SeqCst);
        let drained: Vec<_> = self.pending.lock().unwrap().drain().collect();
        for (_, tx) in drained {
            let _ = tx.send(Err(err.clone()));
        }
    }
}

/// One Link connection. Dropping the last handle closes it (the writer task ends and shuts the
/// socket down, so the hub sees the client leave, as when a v2 server.js exits).
pub struct HubConn {
    inner: Arc<Inner>,
    tx: mpsc::UnboundedSender<String>,
    next: AtomicU64,
}

impl HubConn {
    pub fn is_dead(&self) -> bool {
        self.inner.dead.load(Ordering::SeqCst)
    }

    async fn connect(
        sock: &Path,
        name: &str,
        version: &str,
        token: &str,
    ) -> Result<Arc<HubConn>, CallError> {
        let stream = connect_unix(sock)
            .await
            .map_err(|_| CallError::not_running())?;
        let (r, mut w) = stream.into_split();
        let mut hello = json!({ "t": "hello", "role": "client", "client": { "name": name, "version": version } });
        if !token.is_empty() {
            hello["token"] = json!(token);
        }
        w.write_all(format!("{hello}\n").as_bytes())
            .await
            .map_err(|_| CallError::not_running())?;
        let mut reader = BufReader::new(r);
        let mut line = String::new();
        let welcome = async {
            loop {
                line.clear();
                match reader.read_line(&mut line).await {
                    Ok(0) | Err(_) => return Err(CallError::not_running()),
                    Ok(_) => {}
                }
                let Ok(m) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                match m["t"].as_str() {
                    Some("welcome") => return Ok(()),
                    Some("bye") => return Err(bye_error(&m)),
                    _ => {}
                }
            }
        };
        match tokio::time::timeout(Duration::from_secs(10), welcome).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(e),
            Err(_) => return Err(CallError::not_running()),
        }
        let inner = Arc::new(Inner {
            pending: Mutex::new(HashMap::new()),
            dead: AtomicBool::new(false),
        });
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        let reader_inner = inner.clone();
        tokio::spawn(async move {
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line).await {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let Ok(m) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                match m["t"].as_str() {
                    Some("result") => {
                        let Some(id) = m["id"].as_u64() else { continue };
                        let tx = reader_inner.pending.lock().unwrap().remove(&id);
                        if let Some(tx) = tx {
                            let r = if m["ok"].as_bool() == Some(true) {
                                Ok(m.get("data").cloned().unwrap_or(Value::Null))
                            } else {
                                Err(CallError::new(
                                    m["code"].as_str().unwrap_or("REFUSED"),
                                    m["error"].as_str().unwrap_or("failed"),
                                ))
                            };
                            let _ = tx.send(r);
                        }
                    }
                    Some("bye") => {
                        reader_inner.fail_all(&bye_error(&m));
                        return;
                    }
                    _ => {}
                }
            }
            reader_inner.fail_all(&CallError::not_running());
        });
        let writer_inner = inner.clone();
        tokio::spawn(async move {
            while let Some(s) = rx.recv().await {
                if w.write_all(s.as_bytes()).await.is_err() {
                    writer_inner.fail_all(&CallError::not_running());
                    break;
                }
            }
            let _ = w.shutdown().await;
        });
        Ok(Arc::new(HubConn {
            inner,
            tx,
            next: AtomicU64::new(1),
        }))
    }

    /// Calls an operation; the hub's data, or its reason.
    pub async fn call(&self, op: &str, args: Value, timeout: Duration) -> Result<Value, CallError> {
        if self.is_dead() {
            return Err(CallError::not_running());
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.inner.pending.lock().unwrap().insert(id, tx);
        let msg = json!({ "t": "call", "id": id, "op": op, "args": args });
        if self.tx.send(format!("{msg}\n")).is_err() {
            self.inner.pending.lock().unwrap().remove(&id);
            return Err(CallError::not_running());
        }
        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_)) => Err(CallError::not_running()),
            Err(_) => {
                self.inner.pending.lock().unwrap().remove(&id);
                Err(CallError::new(
                    "TIMEOUT",
                    format!("{op}: no answer in time"),
                ))
            }
        }
    }
}

/// Connects to a Unix socket at any path length. Node (libuv) on macOS binds and connects paths
/// longer than `sun_path` (104 bytes) by passing a longer sockaddr with `sun_len`, which the
/// kernel accepts up to 252 path bytes; Rust's std refuses them. v2's tests (long temp HOMEs) hit
/// this, so a Rust client of a Node hub must do the same.
pub async fn connect_unix(p: &Path) -> std::io::Result<UnixStream> {
    use std::os::unix::ffi::OsStrExt;
    let b = p.as_os_str().as_bytes();
    if b.len() < 104 || !cfg!(target_os = "macos") {
        return UnixStream::connect(p).await;
    }
    // sun_len is one byte and counts itself, the family byte and the NUL: 2 + 252 + 1 = 255.
    if b.len() > 252 {
        return Err(std::io::Error::other("socket path too long"));
    }
    let b = b.to_vec();
    // connect(2) on a local socket is quick, but it blocks: keep it off the runtime's workers.
    let std_stream = tokio::task::spawn_blocking(move || connect_long(&b))
        .await
        .map_err(std::io::Error::other)??;
    std_stream.set_nonblocking(true)?;
    UnixStream::from_std(std_stream)
}

fn connect_long(b: &[u8]) -> std::io::Result<std::os::unix::net::UnixStream> {
    use std::os::fd::FromRawFd;
    // SAFETY: socket(2)/fcntl(2)/connect(2) on an fd we own and a buffer laid out as sockaddr_un
    // with a longer path (b.len() <= 252, so 2 + len + 1 <= 255 fits the 256-byte buffer and the
    // one-byte sun_len).
    unsafe {
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0);
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // Wrap at once so every error path closes it.
        let stream = std::os::unix::net::UnixStream::from_raw_fd(fd);
        if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut addr = [0u8; 256];
        let len = 2 + b.len() + 1;
        addr[0] = len as u8; // sun_len
        addr[1] = libc::AF_UNIX as u8; // sun_family
        addr[2..2 + b.len()].copy_from_slice(b);
        if libc::connect(
            fd,
            addr.as_ptr() as *const libc::sockaddr,
            len as libc::socklen_t,
        ) != 0
        {
            return Err(std::io::Error::last_os_error());
        }
        Ok(stream)
    }
}

fn bye_error(m: &Value) -> CallError {
    CallError::new(
        m["code"].as_str().unwrap_or("REFUSED"),
        m["error"].as_str().unwrap_or("closed by Faustian"),
    )
}

/// The connections of one `serve`, by token.
pub struct HubPool {
    sock: PathBuf,
    version: String,
    conns: Mutex<HashMap<String, Weak<HubConn>>>,
}

impl HubPool {
    pub fn new(sock: PathBuf, version: String) -> Self {
        HubPool {
            sock,
            version,
            conns: Mutex::new(HashMap::new()),
        }
    }

    /// The live connection for `token`, made now when there is none.
    pub async fn get(&self, token: &str, name: &str) -> Result<Arc<HubConn>, CallError> {
        if let Some(c) = self.live(token) {
            return Ok(c);
        }
        // No lock is held while connecting: two first calls with one token may both connect; the
        // second to finish keeps the first's connection and drops its own.
        let c = HubConn::connect(&self.sock, name, &self.version, token).await?;
        let mut conns = self.conns.lock().unwrap();
        if let Some(existing) = conns
            .get(token)
            .and_then(|w| w.upgrade())
            .filter(|e| !e.is_dead())
        {
            return Ok(existing);
        }
        conns.insert(token.to_string(), Arc::downgrade(&c));
        Ok(c)
    }

    fn live(&self, token: &str) -> Option<Arc<HubConn>> {
        let mut conns = self.conns.lock().unwrap();
        conns.retain(|_, w| w.strong_count() > 0);
        conns
            .get(token)
            .and_then(|w| w.upgrade())
            .filter(|c| !c.is_dead())
    }

    pub fn open_connections(&self) -> usize {
        let mut conns = self.conns.lock().unwrap();
        conns.retain(|_, w| w.strong_count() > 0);
        conns.len()
    }
}
