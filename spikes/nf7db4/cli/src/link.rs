//! Faustian Link, client side: NDJSON over the hub's Unix socket or Windows named pipe.
//! hello -> welcome{nonce?} -> auth{mac}? -> call -> result | bye.

use crate::auth;
use crate::codes::{self, EXIT_NOT_RUNNING, WORD_NOT_ALLOWED, WORD_NOT_RUNNING};
use faustian_proto::ErrorCode;
use serde_json::{json, Value};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct LinkError {
    pub exit: i32,
    pub word: String,
    pub message: String,
}

impl LinkError {
    pub fn new(exit: i32, word: impl Into<String>, message: impl Into<String>) -> Self {
        LinkError {
            exit,
            word: word.into(),
            message: message.into(),
        }
    }
    /// An error the schema names: its exit code and CLI word come from `faustian-proto`.
    pub fn coded(code: ErrorCode, message: impl Into<String>) -> Self {
        Self::new(codes::exit(code), code.word(None), message)
    }
    pub fn not_running() -> Self {
        Self::new(
            EXIT_NOT_RUNNING,
            WORD_NOT_RUNNING,
            "Faustian is not running. Start it, or pass --launch.",
        )
    }
}

/// Where the hub listens, as v2's platform.hubSocket(home) says.
pub fn hub_address(home: &Path) -> PathBuf {
    #[cfg(unix)]
    {
        home.join(".faustian").join("remote").join("hub.sock")
    }
    #[cfg(windows)]
    {
        use sha2::{Digest, Sha256};
        let user: String = std::env::var("USERNAME")
            .unwrap_or_else(|_| "user".into())
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let lower = home.to_string_lossy().to_lowercase();
        let digest = Sha256::digest(lower.as_bytes());
        let hash = auth::hex(&digest)[..8].to_string();
        PathBuf::from(format!(r"\\.\pipe\faustian-hub-{user}-{hash}"))
    }
}

/// One connection, used from one thread. A Windows named pipe opened without FILE_FLAG_OVERLAPPED
/// serialises I/O per handle: a reader thread blocked in ReadFile would hold up every write (found on
/// the first CI run, which hung). So there is no reader thread: reads wait with a timeout instead.
pub trait Wire {
    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()>;
    /// Reads what is there into `buf`: Ok(Some(n)) (0 = the peer closed), or Ok(None) on timeout.
    fn read_some(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<Option<usize>>;
}

#[cfg(unix)]
impl Wire for std::os::unix::net::UnixStream {
    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        io::Write::write_all(self, bytes)
    }
    fn read_some(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<Option<usize>> {
        self.set_read_timeout(Some(timeout.max(Duration::from_millis(1))))?;
        match io::Read::read(self, buf) {
            Ok(n) => Ok(Some(n)),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }
}

pub struct Link {
    wire: Box<dyn Wire>,
    buf: Vec<u8>,
    next_id: u64,
}

#[cfg(unix)]
fn open_stream(addr: &Path) -> Result<Box<dyn Wire>, LinkError> {
    let s = std::os::unix::net::UnixStream::connect(addr).map_err(|_| LinkError::not_running())?;
    Ok(Box::new(s))
}

#[cfg(windows)]
fn open_stream(addr: &Path) -> Result<Box<dyn Wire>, LinkError> {
    use std::fs::OpenOptions;
    let mut tries = 0;
    let f = loop {
        match OpenOptions::new().read(true).write(true).open(addr) {
            Ok(f) => break f,
            // ERROR_PIPE_BUSY: every instance is taken for a moment; the hub makes the next one.
            Err(e) if e.raw_os_error() == Some(231) && tries < 20 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return Err(LinkError::not_running()),
        }
    };
    // Squatting defence (plan/11 6.1): say nothing before the server is known to be ours.
    crate::win::check_pipe_owner(&f)?;
    Ok(Box::new(crate::win::PipeWire(f)))
}

impl Link {
    /// Connects, says hello and answers the cookie challenge when the hub sends a nonce.
    pub fn connect(home: &Path, name: &str, version: &str) -> Result<Link, LinkError> {
        let addr = hub_address(home);
        let wire = open_stream(&addr)?;
        let mut link = Link {
            wire,
            buf: Vec::new(),
            next_id: 1,
        };
        let hello = json!({"t":"hello","role":"client","client":{"name":name,"version":version}});
        link.send(&hello)?;
        let welcome = loop {
            let m = link.read_message(Duration::from_secs(5))?;
            match m["t"].as_str() {
                Some("welcome") => break m,
                Some("bye") => return Err(bye_error(&m)),
                _ => {}
            }
        };
        if let Some(nonce) = welcome["nonce"].as_str() {
            let cookie = auth::read_cookie(home).ok_or_else(|| {
                LinkError::coded(
                    ErrorCode::NotConnected,
                    "the hub wants proof of identity, and this user has no local.cookie to give it",
                )
            })?;
            let mac = auth::mac(&cookie, nonce, name);
            link.send(&json!({"t":"auth","mac":mac}))?;
        }
        Ok(link)
    }

    fn send(&mut self, v: &Value) -> Result<(), LinkError> {
        let mut line = v.to_string();
        line.push('\n');
        self.wire
            .write_all(line.as_bytes())
            .map_err(|_| LinkError::not_running())
    }

    fn read_message(&mut self, timeout: Duration) -> Result<Value, LinkError> {
        let until = Instant::now() + timeout;
        loop {
            if let Some(at) = self.buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=at).collect();
                if let Ok(v) = serde_json::from_slice::<Value>(&line) {
                    return Ok(v);
                }
                continue;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(LinkError::coded(
                    ErrorCode::Timeout,
                    "no answer from Faustian in time",
                ));
            }
            let mut chunk = [0u8; 8192];
            match self.wire.read_some(&mut chunk, left) {
                Ok(Some(0)) | Err(_) => {
                    return Err(LinkError::new(
                        EXIT_NOT_RUNNING,
                        WORD_NOT_RUNNING,
                        "Faustian closed the connection",
                    ))
                }
                Ok(Some(n)) => self.buf.extend_from_slice(&chunk[..n]),
                Ok(None) => {}
            }
        }
    }

    /// Calls an operation and returns its data.
    pub fn call(&mut self, op: &str, args: Value, timeout: Duration) -> Result<Value, LinkError> {
        let id = self.next_id;
        self.next_id += 1;
        if let Err(e) = self.send(&json!({"t":"call","id":id,"op":op,"args":args})) {
            // The hub may have refused us and closed: its `bye` says why, and is already here.
            if let Ok(m) = self.read_message(Duration::from_millis(300)) {
                if m["t"] == "bye" {
                    return Err(bye_error(&m));
                }
            }
            return Err(e);
        }
        loop {
            let m = self.read_message(timeout)?;
            match m["t"].as_str() {
                Some("bye") => return Err(bye_error(&m)),
                Some("result") if m["id"].as_u64() == Some(id) => {
                    if m["ok"].as_bool() == Some(true) {
                        return Ok(m["data"].clone());
                    }
                    let msg = m["error"].as_str().unwrap_or("failed").to_string();
                    return Err(map_hub_error(&msg, m["code"].as_str()));
                }
                _ => {}
            }
        }
    }
}

fn bye_error(m: &Value) -> LinkError {
    let msg = m["error"]
        .as_str()
        .unwrap_or("closed by Faustian")
        .to_string();
    match m["code"].as_str() {
        Some("unauthenticated") => LinkError::coded(ErrorCode::NotConnected, msg),
        _ => LinkError::new(codes::exit(ErrorCode::Refused), WORD_NOT_ALLOWED, msg),
    }
}

/// A small part of v2's fromHub(): enough for the two commands of this spike.
fn map_hub_error(msg: &str, code: Option<&str>) -> LinkError {
    if code == Some("unauthenticated") {
        return LinkError::coded(ErrorCode::NotConnected, msg);
    }
    if msg.starts_with("not allowed") || msg.contains("needs the") || msg.contains("refused") {
        return LinkError::new(codes::exit(ErrorCode::Refused), WORD_NOT_ALLOWED, msg);
    }
    if msg.contains("no Faustian window is open") {
        return LinkError::not_running();
    }
    LinkError::coded(ErrorCode::Failed, msg)
}
