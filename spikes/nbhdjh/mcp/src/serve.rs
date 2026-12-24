//! `faustian-mcp serve`: the one process that answers every chat's `faustian` MCP server.
//!
//! - `R/run/mcp.sock` (owner-only): NDJSON. The first line says what the connection is:
//!   - `{t:'hello', transport:'stdio', chatToken, mcpToken}`: a `faustian-mcp stdio` relay; then
//!     raw MCP lines both ways (one MCP session).
//!   - `{t:'hello', transport:'acp'}`: the hub's MCP-over-ACP relay, carrying many chats. Frames
//!     `{t:'acp', id, chatToken, mcpToken, envelope:{serverId, requestId, method, params}}` are
//!     answered `{t:'acp', id, outcome:{result}|{error}}`; `{t:'acp-close', chatToken, mcpToken}`
//!     ends a chat's session.
//!   - `{t:'hello', transport:'status'}`: one line of counters, then close.
//! - `http://127.0.0.1:<port>/mcp`: Streamable HTTP (JSON responses), `Authorization: Bearer`,
//!   `Mcp-Session-Id` from `initialize`, `DELETE` ends it, any `Origin` header is refused.
//! - `R/run/mcp.json`: `{v, pid, socket, port}`. `R/run/mcp.lock`: held (flock) for the process's
//!   life, so two starters never both serve and only the holder clears a stale socket.

use crate::hub::HubPool;
use crate::tools::{error_null, handle_line, Ctx, Session, ACP_VERSION};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;
use tokio::task::JoinSet;

pub struct ServeOpts {
    pub root: PathBuf,
    pub port: u16,
    /// Exit after this long with no session (0: never). The hub-owned `serve` of v3 ends with
    /// faustiand instead; a relay-started one must not outlive its users.
    pub idle_ms: u64,
}

/// An HTTP session (`Mcp-Session-Id`): kept only for a token the hub accepted, dropped after
/// `HTTP_IDLE` without a request (an agent that dies sends no DELETE), at most `HTTP_CAP` of them.
struct HttpSession {
    session: Arc<Session>,
    last: Instant,
}

const HTTP_CAP: usize = 256;

fn http_idle() -> Duration {
    Duration::from_millis(
        std::env::var("FAUSTIAN_MCP_HTTP_IDLE_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(600_000),
    )
}

struct Shared {
    ctx: Arc<Ctx>,
    port: u16,
    active: AtomicUsize,
    last_change: Mutex<Instant>,
    http: Mutex<HashMap<String, HttpSession>>,
    sessions_total: AtomicUsize,
    /// Requests or sessions by transport, for the oracle's log: [stdio relay, HTTP, ACP].
    by_transport: [AtomicUsize; 3],
}

/// Counts a live session; the idle clock restarts when the count changes.
struct Active(Arc<Shared>);
impl Active {
    fn new(s: &Arc<Shared>) -> Active {
        s.active.fetch_add(1, Ordering::SeqCst);
        *s.last_change.lock().unwrap() = Instant::now();
        Active(s.clone())
    }
}
impl Drop for Active {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::SeqCst);
        *self.0.last_change.lock().unwrap() = Instant::now();
    }
}

pub fn run_dir(root: &Path) -> PathBuf {
    root.join("run")
}

/// Takes `R/run/mcp.lock`; None when another live `serve` holds it.
fn take_lock(dir: &Path) -> std::io::Result<Option<std::fs::File>> {
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("mcp.lock"))?;
    // SAFETY: flock on an fd we own; the lock goes with the process.
    let r = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if r != 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() == Some(libc::EWOULDBLOCK) {
            return Ok(None);
        }
        return Err(e);
    }
    Ok(Some(f))
}

pub async fn serve(opts: ServeOpts, ops: crate::tools::Ops) -> std::io::Result<()> {
    let dir = run_dir(&opts.root);
    std::fs::create_dir_all(&dir)?;
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    let Some(_lock) = take_lock(&dir)? else {
        eprintln!("faustian-mcp serve: already running");
        return Ok(());
    };
    let sock = dir.join("mcp.sock");
    let _ = std::fs::remove_file(&sock); // only the lock holder gets here: any file is stale
    let listener = UnixListener::bind(&sock)?;
    std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600))?;
    let tcp = tokio::net::TcpListener::bind(("127.0.0.1", opts.port)).await?;
    let port = tcp.local_addr()?.port();

    let hub_sock = opts.root.join("remote").join("hub.sock");
    let version = ops.version.clone();
    let shared = Arc::new(Shared {
        ctx: Arc::new(Ctx {
            ops,
            pool: HubPool::new(hub_sock, version),
        }),
        port,
        active: AtomicUsize::new(0),
        last_change: Mutex::new(Instant::now()),
        http: Mutex::new(HashMap::new()),
        sessions_total: AtomicUsize::new(0),
        by_transport: [
            AtomicUsize::new(0),
            AtomicUsize::new(0),
            AtomicUsize::new(0),
        ],
    });

    let info = dir.join("mcp.json");
    let tmp = dir.join(format!("mcp.json.{}.tmp", std::process::id()));
    std::fs::write(
        &tmp,
        format!(
            "{}\n",
            json!({ "v": 1, "pid": std::process::id(), "socket": sock, "port": port, "build": "rust-spike" })
        ),
    )?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    std::fs::rename(&tmp, &info)?;

    let app = Router::new()
        .route("/mcp", post(http_post).delete(http_delete).get(http_get))
        .with_state(shared.clone());
    tokio::spawn(async move {
        let _ = axum::serve(tcp, app).await;
    });

    let s2 = shared.clone();
    tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    let s = s2.clone();
                    tokio::spawn(async move { on_sock(stream, s).await });
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
    });

    trace(&format!(
        "serve-start {} {}",
        std::process::id(),
        opts.root.display()
    ));
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        tokio::select! {
            _ = term.recv() => break,
            _ = tokio::signal::ctrl_c() => break,
            _ = tokio::time::sleep(Duration::from_millis(200)) => {
                let idle = http_idle();
                {
                    let mut map = shared.http.lock().unwrap();
                    let before = map.len();
                    map.retain(|_, s| s.last.elapsed() < idle);
                    if map.len() != before {
                        *shared.last_change.lock().unwrap() = Instant::now();
                    }
                }
                if opts.idle_ms > 0
                    && shared.active.load(Ordering::SeqCst) == 0
                    && shared.http.lock().unwrap().is_empty()
                    && shared.last_change.lock().unwrap().elapsed() >= Duration::from_millis(opts.idle_ms)
                {
                    break;
                }
            }
        }
    }
    trace(&format!(
        "serve-exit {} {} sessions={} stdio={} http={} acp={}",
        std::process::id(),
        opts.root.display(),
        shared.sessions_total.load(Ordering::SeqCst),
        shared.by_transport[0].load(Ordering::SeqCst),
        shared.by_transport[1].load(Ordering::SeqCst),
        shared.by_transport[2].load(Ordering::SeqCst)
    ));
    // Leave nothing behind that points at this process.
    let mine = std::fs::read_to_string(&info)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|j| j["pid"] == std::process::id());
    if mine {
        let _ = std::fs::remove_file(&info);
        let _ = std::fs::remove_file(&sock);
    }
    Ok(())
}

async fn on_sock(stream: UnixStream, shared: Arc<Shared>) {
    let (r, mut w) = stream.into_split();
    let mut reader = BufReader::new(r);
    let mut first = String::new();
    if reader.read_line(&mut first).await.unwrap_or(0) == 0 {
        return;
    }
    let Ok(hello) = serde_json::from_str::<Value>(&first) else {
        return;
    };
    let tok = |k: &str| hello[k].as_str().unwrap_or("").to_string();
    match hello["transport"].as_str() {
        Some("stdio") => {
            let _a = Active::new(&shared);
            shared.sessions_total.fetch_add(1, Ordering::SeqCst);
            shared.by_transport[0].fetch_add(1, Ordering::SeqCst);
            let session = Arc::new(Session::new(
                shared.ctx.clone(),
                &tok("chatToken"),
                &tok("mcpToken"),
            ));
            let (tx, mut rx) = mpsc::unbounded_channel::<String>();
            let writer = tokio::spawn(async move {
                while let Some(s) = rx.recv().await {
                    if w.write_all(s.as_bytes()).await.is_err() {
                        break;
                    }
                }
                let _ = w.shutdown().await;
            });
            let mut tasks = JoinSet::new();
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line).await {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let text = line.trim().to_string();
                if text.is_empty() {
                    continue;
                }
                let (s, tx) = (session.clone(), tx.clone());
                tasks.spawn(async move {
                    if let Some(out) = handle_line(&s, &text).await {
                        let _ = tx.send(format!("{out}\n"));
                    }
                });
                while tasks.try_join_next().is_some() {}
            }
            // As v2's server.js on stdin end: calls on their way are dropped with the session.
            tasks.abort_all();
            drop(tx);
            let _ = writer.await;
        }
        Some("acp") => acp_relay(reader, w, shared).await,
        Some("status") => {
            let st = json!({
                "pid": std::process::id(),
                "activeSessions": shared.active.load(Ordering::SeqCst),
                "httpSessions": shared.http.lock().unwrap().len(),
                "sessionsTotal": shared.sessions_total.load(Ordering::SeqCst),
                "hubConnections": shared.ctx.pool.open_connections(),
            });
            let _ = w.write_all(format!("{st}\n").as_bytes()).await;
        }
        _ => {}
    }
}

/// The hub's side of MCP-over-ACP: one connection, many chats, one session per chat token.
async fn acp_relay(
    mut reader: BufReader<tokio::net::unix::OwnedReadHalf>,
    mut w: tokio::net::unix::OwnedWriteHalf,
    shared: Arc<Shared>,
) {
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        while let Some(s) = rx.recv().await {
            if w.write_all(s.as_bytes()).await.is_err() {
                break;
            }
        }
        let _ = w.shutdown().await;
    });
    let mut chats: HashMap<(String, String), (Arc<Session>, Active)> = HashMap::new();
    let mut tasks = JoinSet::new();
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Ok(f) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let key = (
            f["chatToken"].as_str().unwrap_or("").to_string(),
            f["mcpToken"].as_str().unwrap_or("").to_string(),
        );
        match f["t"].as_str() {
            Some("acp-close") => {
                chats.remove(&key);
            }
            Some("acp") => {
                shared.by_transport[2].fetch_add(1, Ordering::SeqCst);
                let session = chats
                    .entry(key.clone())
                    .or_insert_with(|| {
                        shared.sessions_total.fetch_add(1, Ordering::SeqCst);
                        (
                            Arc::new(Session::new(shared.ctx.clone(), &key.0, &key.1)),
                            Active::new(&shared),
                        )
                    })
                    .0
                    .clone();
                let tx = tx.clone();
                let id = f["id"].clone();
                let env = f["envelope"].clone();
                tasks.spawn(async move {
                    let outcome = acp_outcome(&session, &env).await;
                    let _ = tx.send(format!(
                        "{}\n",
                        json!({ "t": "acp", "id": id, "outcome": outcome })
                    ));
                });
                while tasks.try_join_next().is_some() {}
            }
            _ => {}
        }
    }
    tasks.abort_all();
    drop(tx);
    let _ = writer.await;
}

/// One `mcp/message` envelope → its inner MCP outcome (`{result}` or `{error}`), as the ACP SDK's
/// `runServerHandler` checks it: the version and client capabilities ride in `params._meta`.
async fn acp_outcome(session: &Session, env: &Value) -> Value {
    let meta = &env["params"]["_meta"];
    let Some(version) = meta["io.modelcontextprotocol/protocolVersion"].as_str() else {
        return json!({ "error": { "code": -32602, "message": "Invalid params: missing io.modelcontextprotocol/protocolVersion in params._meta" } });
    };
    if !meta["io.modelcontextprotocol/clientCapabilities"].is_object() {
        return json!({ "error": { "code": -32602, "message": "Invalid params: missing io.modelcontextprotocol/clientCapabilities in params._meta" } });
    }
    let msg = json!({ "jsonrpc": "2.0", "id": env["requestId"], "method": env["method"], "params": env["params"] });
    let protocol = if version == ACP_VERSION || crate::tools::VERSIONS.contains(&version) {
        version
    } else {
        ACP_VERSION
    };
    match session.handle(&msg, Some(protocol)).await {
        Some(r) if r.get("error").is_some() => json!({ "error": r["error"] }),
        Some(r) => json!({ "result": r["result"] }),
        None => json!({ "result": {} }),
    }
}

/// One line to the oracle's log (FAUSTIAN_ORACLE_LOG), so a test run can count serve processes.
fn trace(line: &str) {
    if let Some(f) = std::env::var_os("FAUSTIAN_ORACLE_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(f)
        {
            let _ = writeln!(f, "{line}");
        }
    }
}

fn header<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    h.get(name).and_then(|v| v.to_str().ok())
}

fn json_response(status: StatusCode, body: &Value) -> Response {
    let mut r = (status, body.to_string()).into_response();
    r.headers_mut()
        .insert("content-type", HeaderValue::from_static("application/json"));
    r
}

/// Who calls, from the headers: (chat token, client token), or the refusal. No bearer is no
/// token, as a stdio relay without one: the server answers and every tool says to connect.
fn http_caller(h: &HeaderMap, port: u16) -> Result<(String, String), Response> {
    // DNS-rebinding guards: a browser page always sends Origin, and a rebound name shows in Host.
    if h.contains_key("origin") {
        return Err(json_response(
            StatusCode::FORBIDDEN,
            &error_null(-32600, "Origin not allowed"),
        ));
    }
    let host_ok = header(h, "host").is_some_and(|v| {
        [
            format!("127.0.0.1:{port}"),
            format!("localhost:{port}"),
            format!("[::1]:{port}"),
        ]
        .iter()
        .any(|ok| v.eq_ignore_ascii_case(ok))
    });
    if !host_ok {
        return Err(json_response(
            StatusCode::FORBIDDEN,
            &error_null(-32600, "Host not allowed"),
        ));
    }
    let token = header(h, "authorization")
        .and_then(|a| {
            let (scheme, rest) = a.split_once(' ')?;
            scheme.eq_ignore_ascii_case("bearer").then(|| rest.trim())
        })
        .unwrap_or("");
    // Spike only: the caller names the token's kind; the v3 hub must decide it (RAPOR §5).
    Ok(if header(h, "faustian-token-kind") == Some("client") {
        (String::new(), token.to_string())
    } else {
        (token.to_string(), String::new())
    })
}

/// 128 random bits, or None: never a guessable fallback.
fn new_session_id() -> Option<String> {
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .ok()?;
    Some(b.iter().map(|x| format!("{x:02x}")).collect())
}

async fn http_post(State(shared): State<Arc<Shared>>, h: HeaderMap, body: Bytes) -> Response {
    let (chat, client) = match http_caller(&h, shared.port) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let msg: Value = match serde_json::from_slice(&body) {
        Ok(Value::Object(m)) => Value::Object(m),
        Ok(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &error_null(-32600, "Invalid request"),
            )
        }
        Err(_) => {
            return json_response(StatusCode::BAD_REQUEST, &error_null(-32700, "Parse error"))
        }
    };
    let _busy = Active::new(&shared);
    shared.by_transport[1].fetch_add(1, Ordering::SeqCst);
    let sid = header(&h, "mcp-session-id").map(str::to_string);
    let session = match &sid {
        Some(id) => {
            let mut map = shared.http.lock().unwrap();
            match map.get_mut(id) {
                Some(s) if s.session.owned_by(&chat, &client) => {
                    s.last = Instant::now();
                    s.session.clone()
                }
                Some(_) => {
                    return json_response(
                        StatusCode::UNAUTHORIZED,
                        &error_null(-32600, "not this session's token"),
                    )
                }
                None => {
                    return json_response(
                        StatusCode::NOT_FOUND,
                        &error_null(-32600, "unknown session"),
                    )
                }
            }
        }
        None => {
            shared.sessions_total.fetch_add(1, Ordering::SeqCst);
            Arc::new(Session::new(shared.ctx.clone(), &chat, &client))
        }
    };
    // A request outside a session names its version in the header (MCP 2025-06-18+).
    let proto = if sid.is_none() && msg["method"] != "initialize" {
        header(&h, "mcp-protocol-version")
    } else {
        None
    };
    let out = session.handle(&msg, proto).await;
    // A session is kept only for a token the hub has accepted; otherwise every request stays
    // stateless (and costs nothing after it is answered).
    let mut new_sid = None;
    if sid.is_none() && msg["method"] == "initialize" && session.accepted().await {
        if let Some(id) = new_session_id() {
            let mut map = shared.http.lock().unwrap();
            if map.len() >= HTTP_CAP {
                if let Some(oldest) = map
                    .iter()
                    .min_by_key(|(_, s)| s.last)
                    .map(|(k, _)| k.clone())
                {
                    map.remove(&oldest);
                }
            }
            map.insert(
                id.clone(),
                HttpSession {
                    session: session.clone(),
                    last: Instant::now(),
                },
            );
            *shared.last_change.lock().unwrap() = Instant::now();
            new_sid = Some(id);
        }
    }
    let mut r = match out {
        None => StatusCode::ACCEPTED.into_response(),
        Some(out) => json_response(StatusCode::OK, &out),
    };
    if let Some(id) = new_sid {
        r.headers_mut()
            .insert("mcp-session-id", HeaderValue::from_str(&id).unwrap());
    }
    r
}

async fn http_delete(State(shared): State<Arc<Shared>>, h: HeaderMap) -> Response {
    let (chat, client) = match http_caller(&h, shared.port) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let Some(id) = header(&h, "mcp-session-id") else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let mut map = shared.http.lock().unwrap();
    match map.get(id) {
        Some(s) if s.session.owned_by(&chat, &client) => {
            map.remove(id);
            *shared.last_change.lock().unwrap() = Instant::now();
            StatusCode::OK.into_response()
        }
        Some(_) => StatusCode::UNAUTHORIZED.into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// No server-to-client stream: every answer comes back on its POST.
async fn http_get() -> Response {
    StatusCode::METHOD_NOT_ALLOWED.into_response()
}
