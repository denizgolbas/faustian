//! `faustiand mcp serve` (HUB-31): one local HTTP MCP endpoint for every team chat of a data
//! root, in place of a `faustiand mcp` process per chat. MCP's Streamable HTTP, answered with
//! JSON: `POST /mcp`, one JSON-RPC message per request. It only translates, as the stdio
//! server does ([`super::answer`]): each tool call goes to the hub over the team socket with the
//! caller's token, and the hub applies every rule.
//!
//! - **Who calls:** `Authorization: Bearer <token>`, the chat's team token. The token is the
//!   only thing that says which chat calls; it opens the team socket for it, so the hub checks
//!   it (in constant time) before anything is answered, and again at every call. None, or one
//!   the hub does not know (a chat closed, a session ended): 401.
//! - **Only this machine:** it listens on 127.0.0.1 alone, at a port the system gives. A
//!   request with an `Origin` (a web page) or a `Host` other than `127.0.0.1:<port>` or
//!   `localhost:<port>` (a DNS rebinding) is refused 403. A body over [`BODY_MAX`] is refused
//!   413.
//! - **One per data root:** `R/run/mcp.lock` held for its life; a second one finds it held and
//!   ends. Its port and pid are in `R/run/mcp.json` (0600, written whole), never a token; one a
//!   dead process left is replaced.
//! - **For the hub** (`--hub`, [`super::keep`]): its first line out is `{"port": N}`, and it
//!   ends when its input closes (the hub went away). Started again, it is given the port it had
//!   (`--port N`), so the agents that have its address keep reaching it; when that port is
//!   taken it takes another.
//! - A token is kept only in memory, to keep its chat's team connection open; never in a file,
//!   a log, an answer or an error.

use super::{Conn, Dial, answer, connect, still_open};
use crate::team;
use faustian_hub_life::Root;
use hyper::body::{Body, Bytes, Frame, Incoming};
use hyper::{Method, Request, Response, StatusCode, header};
use serde_json::{Value, json};
use std::convert::Infallible;
use std::io;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

/// The largest request body: a team socket line.
pub const BODY_MAX: usize = team::LINE_MAX;

/// The most chats whose connections are kept at once; the oldest goes first.
const SESSIONS_MAX: usize = 256;

/// `R/run/mcp.json`: where the endpoint listens.
pub fn info_file(root: &Root) -> PathBuf {
    root.path().join("run").join("mcp.json")
}

fn lock_file(root: &Root) -> PathBuf {
    root.path().join("run").join("mcp.lock")
}

/// Runs the endpoint of `root` until it is stopped (or, `for_hub`, its input closes); the exit
/// code.
pub fn run(root: &Root, for_hub: bool, port: Option<u16>) -> i32 {
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("faustiand mcp serve: {e}");
            return 1;
        }
    };
    let served = rt.block_on(serve(root, for_hub, port));
    // A read of the input may still wait on a thread of its own: not waited for.
    rt.shutdown_timeout(Duration::from_millis(200));
    match served {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("faustiand mcp serve: {e}");
            1
        }
    }
}

async fn serve(root: &Root, for_hub: bool, want: Option<u16>) -> io::Result<()> {
    let run = root.path().join("run");
    faustian_hub_life::paths::ensure_private_dir(&run)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_file(root))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => {
            eprintln!("faustiand mcp serve: already running for this data root");
            return Ok(());
        }
        Err(std::fs::TryLockError::Error(e)) => return Err(e),
    }
    let wanted = match want {
        Some(p) => tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, p))
            .await
            .ok(),
        None => None,
    };
    let listener = match wanted {
        Some(l) => l,
        None => tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?,
    };
    let port = listener.local_addr()?.port();
    let info = json!({"port": port, "pid": std::process::id()});
    crate::private_file::write_private(&info_file(root), info.to_string().as_bytes())?;
    // For the hub: ends when the hub's end of its input closes.
    let mut gone: Pin<Box<dyn Future<Output = ()> + Send>> = if for_hub {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut out = tokio::io::stdout();
        out.write_all(format!("{}\n", json!({"port": port})).as_bytes())
            .await?;
        out.flush().await?;
        Box::pin(async {
            let mut input = tokio::io::stdin();
            let mut buf = [0u8; 64];
            while matches!(input.read(&mut buf).await, Ok(n) if n > 0) {}
        })
    } else {
        Box::pin(std::future::pending())
    };
    let state = Arc::new(State {
        port,
        address: team::address_text(&team::address(root.path(), &root.address())),
        sessions: Mutex::new(Vec::new()),
    });
    loop {
        let stream = tokio::select! {
            got = listener.accept() => match got {
                Ok((stream, _)) => stream,
                Err(_) => continue,
            },
            _ = tokio::signal::ctrl_c() => break,
            _ = gone.as_mut() => break,
        };
        let state = state.clone();
        tokio::spawn(async move {
            let service = hyper::service::service_fn(move |req| handle(state.clone(), req));
            let _ = hyper::server::conn::http1::Builder::new()
                .timer(hyper_util::rt::TokioTimer::new())
                .header_read_timeout(Duration::from_secs(10))
                .serve_connection(hyper_util::rt::TokioIo::new(stream), service)
                .await;
        });
    }
    let _ = std::fs::remove_file(info_file(root));
    drop(lock);
    Ok(())
}

/// A chat's open team connection, by its token.
/// A chat's session: its team connection, and the MCP version its `initialize` agreed on.
type Session = Arc<tokio::sync::Mutex<(Option<Conn>, &'static str)>>;

struct State {
    port: u16,
    /// The team socket's address.
    address: String,
    sessions: Mutex<Vec<(String, Session)>>,
}

impl State {
    /// The session of `token`, compared in constant time with every one kept.
    fn session(&self, token: &str) -> Option<Session> {
        let mut found = None;
        for (t, s) in self.sessions.lock().unwrap().iter() {
            if team::same_token(t, token) {
                found = Some(s.clone());
            }
        }
        found
    }

    fn keep(&self, token: &str, conn: Conn) -> Session {
        let s: Session = Arc::new(tokio::sync::Mutex::new((Some(conn), super::VERSIONS[0])));
        let mut sessions = self.sessions.lock().unwrap();
        if sessions.len() >= SESSIONS_MAX {
            sessions.remove(0);
        }
        sessions.push((token.to_string(), s.clone()));
        s
    }

    fn forget(&self, token: &str) {
        self.sessions
            .lock()
            .unwrap()
            .retain(|(t, _)| !team::same_token(t, token));
    }
}

async fn handle(state: Arc<State>, req: Request<Incoming>) -> Result<Response<Full>, Infallible> {
    Ok(respond(&state, req).await)
}

async fn respond(state: &State, req: Request<Incoming>) -> Response<Full> {
    let headers = req.headers();
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .map(str::to_ascii_lowercase);
    let port = state.port;
    if !host.is_some_and(|h| h == format!("127.0.0.1:{port}") || h == format!("localhost:{port}")) {
        return plain(
            StatusCode::FORBIDDEN,
            "this endpoint answers only 127.0.0.1",
        );
    }
    if headers.contains_key(header::ORIGIN) {
        return plain(StatusCode::FORBIDDEN, "no web page may call this endpoint");
    }
    if req.uri().path() != "/mcp" {
        return plain(StatusCode::NOT_FOUND, "the endpoint is /mcp");
    }
    if req.method() != Method::POST {
        let mut r = plain(StatusCode::METHOD_NOT_ALLOWED, "only POST");
        r.headers_mut()
            .insert(header::ALLOW, header::HeaderValue::from_static("POST"));
        return r;
    }
    let Some(token) = bearer(headers) else {
        return unauthorized();
    };
    let length = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.parse::<u64>().ok());
    if length.is_some_and(|n| n > BODY_MAX as u64) {
        return too_large();
    }
    let body = match read_body(req.into_body(), BODY_MAX).await {
        Ok(b) => b,
        Err(status) if status == StatusCode::PAYLOAD_TOO_LARGE => return too_large(),
        Err(status) => return plain(status, "the body could not be read"),
    };
    let Ok(m) = serde_json::from_slice::<Value>(&body) else {
        return json_rpc(
            StatusCode::BAD_REQUEST,
            &json!({"jsonrpc": "2.0", "id": null,
                "error": {"code": -32700, "message": "not JSON"}}),
        );
    };
    if !m.is_object() {
        return json_rpc(
            StatusCode::BAD_REQUEST,
            &json!({"jsonrpc": "2.0", "id": null,
                "error": {"code": -32600, "message": "one JSON-RPC message per request"}}),
        );
    }
    // The token opens its chat's team connection: the hub checks it before anything is answered.
    let session = match state.session(&token) {
        Some(s) => s,
        None => match connect(&token, &state.address).await {
            Ok(conn) => state.keep(&token, conn),
            Err(Dial::Refused(_)) => return unauthorized(),
            Err(Dial::Down) => {
                return plain(StatusCode::SERVICE_UNAVAILABLE, super::NOT_RUNNING);
            }
            Err(Dial::Silent) => {
                return plain(StatusCode::SERVICE_UNAVAILABLE, super::NOT_ANSWERING);
            }
        },
    };
    // Taken out while it is used and put back once its answer is read: a request cut meanwhile
    // (its caller hung up) drops it with the call, so the next one does not read that answer as
    // its own; it opens another. The session is locked only to take it and put it back, never
    // across a call: a call that waits (for a reply, or for the user's card) holds none of the
    // chat's other calls up; each of them meanwhile opens a connection of its own.
    let (taken, mut protocol) = {
        let mut kept = session.lock().await;
        (kept.0.take(), kept.1)
    };
    let mut conn = match taken {
        Some(c) => Some(c),
        None => match connect(&token, &state.address).await {
            Ok(c) => Some(c),
            Err(Dial::Refused(_)) => {
                state.forget(&token);
                return unauthorized();
            }
            Err(Dial::Down) => {
                return plain(StatusCode::SERVICE_UNAVAILABLE, super::NOT_RUNNING);
            }
            Err(Dial::Silent) => {
                return plain(StatusCode::SERVICE_UNAVAILABLE, super::NOT_ANSWERING);
            }
        },
    };
    // A tool call is the hub's to check; anything else is checked here first, at every request.
    if m["method"] != "tools/call" && !still_open(&mut conn).await {
        state.forget(&token);
        return unauthorized();
    }
    let initialize = m["method"] == "initialize";
    let answered = answer(&m, &mut conn, &mut protocol, &token, &state.address, false).await;
    {
        let mut kept = session.lock().await;
        // One connection is kept; another call's, put back first, is let go.
        if kept.0.is_none() {
            kept.0 = conn;
        }
        if initialize {
            kept.1 = protocol;
        }
    }
    match answered {
        None => empty(StatusCode::ACCEPTED),
        Some((_, true)) => {
            state.forget(&token);
            unauthorized()
        }
        Some((v, false)) => json_rpc(StatusCode::OK, &v),
    }
}

/// The bearer token of `Authorization`, when there is one.
fn bearer(headers: &hyper::HeaderMap) -> Option<String> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then(|| token.to_string())
}

/// The body, at most `max` bytes.
async fn read_body(mut body: Incoming, max: usize) -> Result<Vec<u8>, StatusCode> {
    let mut out = Vec::new();
    while let Some(frame) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {
        let frame = frame.map_err(|_| StatusCode::BAD_REQUEST)?;
        if let Ok(data) = frame.into_data() {
            if out.len() + data.len() > max {
                return Err(StatusCode::PAYLOAD_TOO_LARGE);
            }
            out.extend_from_slice(&data);
        }
    }
    Ok(out)
}

fn unauthorized() -> Response<Full> {
    let mut r = plain(
        StatusCode::UNAUTHORIZED,
        "a team chat's token is needed (Authorization: Bearer)",
    );
    r.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        header::HeaderValue::from_static("Bearer"),
    );
    r
}

fn too_large() -> Response<Full> {
    plain(
        StatusCode::PAYLOAD_TOO_LARGE,
        &format!("a request is at most {BODY_MAX} bytes"),
    )
}

fn plain(status: StatusCode, text: &str) -> Response<Full> {
    with(
        status,
        "text/plain; charset=utf-8",
        text.as_bytes().to_vec(),
    )
}

fn json_rpc(status: StatusCode, v: &Value) -> Response<Full> {
    with(status, "application/json", v.to_string().into_bytes())
}

fn empty(status: StatusCode) -> Response<Full> {
    let mut r = Response::new(Full(None));
    *r.status_mut() = status;
    r
}

fn with(status: StatusCode, kind: &'static str, body: Vec<u8>) -> Response<Full> {
    let mut r = Response::new(Full(Some(Bytes::from(body))));
    *r.status_mut() = status;
    r.headers_mut()
        .insert(header::CONTENT_TYPE, header::HeaderValue::from_static(kind));
    r
}

/// A whole body, sent at once.
pub struct Full(Option<Bytes>);

impl Body for Full {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Poll::Ready(self.0.take().map(|b| Ok(Frame::data(b))))
    }

    fn is_end_stream(&self) -> bool {
        self.0.is_none()
    }

    fn size_hint(&self) -> hyper::body::SizeHint {
        hyper::body::SizeHint::with_exact(self.0.as_ref().map_or(0, |b| b.len() as u64))
    }
}
