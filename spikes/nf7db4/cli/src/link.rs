//! Faustian Link, client side: NDJSON over the hub's Unix socket or Windows named pipe.
//! hello -> welcome{nonce?} -> auth{mac}? -> call -> result | bye.

use crate::auth;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::Duration;

/// Exit codes of v2 (plan/11 §4.4) that this spike needs.
pub const EXIT_FAILED: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_NOT_RUNNING: i32 = 3;
pub const EXIT_NOT_ALLOWED: i32 = 5;
pub const EXIT_TIMEOUT: i32 = 124;

#[derive(Debug)]
pub struct LinkError {
    pub exit: i32,
    pub word: &'static str,
    pub message: String,
}

impl LinkError {
    pub fn new(exit: i32, word: &'static str, message: impl Into<String>) -> Self {
        LinkError {
            exit,
            word,
            message: message.into(),
        }
    }
    pub fn not_running() -> Self {
        Self::new(
            EXIT_NOT_RUNNING,
            "not-running",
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

type Halves = (Box<dyn Read + Send>, Box<dyn Write + Send>);

pub struct Link {
    writer: Box<dyn Write + Send>,
    rx: Receiver<String>,
    next_id: u64,
}

#[cfg(unix)]
fn open_stream(addr: &Path) -> Result<Halves, LinkError> {
    use std::os::unix::net::UnixStream;
    let s = UnixStream::connect(addr).map_err(|_| LinkError::not_running())?;
    let r = s
        .try_clone()
        .map_err(|e| LinkError::new(EXIT_FAILED, "failed", e.to_string()))?;
    Ok((Box::new(r), Box::new(s)))
}

#[cfg(windows)]
fn open_stream(addr: &Path) -> Result<Halves, LinkError> {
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
    // Squatting defence (plan/11 §6.1): say nothing before the server is known to be ours.
    crate::win::check_pipe_owner(&f)?;
    let r = f
        .try_clone()
        .map_err(|e| LinkError::new(EXIT_FAILED, "failed", e.to_string()))?;
    Ok((Box::new(r), Box::new(f)))
}

impl Link {
    /// Connects, says hello and answers the cookie challenge when the hub sends a nonce.
    pub fn connect(home: &Path, name: &str, version: &str) -> Result<Link, LinkError> {
        let addr = hub_address(home);
        let (reader, mut writer) = open_stream(&addr)?;
        let (tx, rx) = channel::<String>();
        std::thread::spawn(move || {
            let mut r = BufReader::new(reader);
            let mut line = String::new();
            loop {
                line.clear();
                match r.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if tx.send(line.trim_end().to_string()).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        let hello = json!({"t":"hello","role":"client","client":{"name":name,"version":version}});
        write_line(&mut writer, &hello)?;
        let mut link = Link {
            writer,
            rx,
            next_id: 1,
        };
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
                LinkError::new(
                    EXIT_NOT_ALLOWED,
                    "unauthenticated",
                    "the hub wants proof of identity, and this user has no local.cookie to give it",
                )
            })?;
            let mac = auth::mac(&cookie, nonce, name);
            write_line(&mut link.writer, &json!({"t":"auth","mac":mac}))?;
        }
        Ok(link)
    }

    fn read_message(&mut self, timeout: Duration) -> Result<Value, LinkError> {
        loop {
            match self.rx.recv_timeout(timeout) {
                Ok(line) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&line) {
                        return Ok(v);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(LinkError::new(
                        EXIT_TIMEOUT,
                        "timeout",
                        "no answer from Faustian in time",
                    ))
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(LinkError::new(
                        EXIT_NOT_RUNNING,
                        "not-running",
                        "Faustian closed the connection",
                    ))
                }
            }
        }
    }

    /// Calls an operation and returns its data.
    pub fn call(&mut self, op: &str, args: Value, timeout: Duration) -> Result<Value, LinkError> {
        let id = self.next_id;
        self.next_id += 1;
        if let Err(e) = write_line(
            &mut self.writer,
            &json!({"t":"call","id":id,"op":op,"args":args}),
        ) {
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

fn write_line(w: &mut dyn Write, v: &Value) -> Result<(), LinkError> {
    let mut s = v.to_string();
    s.push('\n');
    w.write_all(s.as_bytes())
        .and_then(|_| w.flush())
        .map_err(|_| LinkError::not_running())
}

fn bye_error(m: &Value) -> LinkError {
    let msg = m["error"]
        .as_str()
        .unwrap_or("closed by Faustian")
        .to_string();
    match m["code"].as_str() {
        Some("unauthenticated") => LinkError::new(EXIT_NOT_ALLOWED, "unauthenticated", msg),
        _ => LinkError::new(EXIT_NOT_ALLOWED, "not-allowed", msg),
    }
}

/// A small part of v2's fromHub(): enough for the two commands of this spike.
fn map_hub_error(msg: &str, code: Option<&str>) -> LinkError {
    if code == Some("unauthenticated") {
        return LinkError::new(EXIT_NOT_ALLOWED, "unauthenticated", msg);
    }
    if msg.starts_with("not allowed") || msg.contains("needs the") || msg.contains("refused") {
        return LinkError::new(EXIT_NOT_ALLOWED, "not-allowed", msg);
    }
    if msg.contains("no Faustian window is open") {
        return LinkError::not_running();
    }
    LinkError::new(EXIT_FAILED, "failed", msg)
}
