//! A minimal CDP client over Chrome's `--remote-debugging-pipe`.
//!
//! Chrome reads commands on fd 3 and writes replies and events on fd 4. Each message is one JSON
//! object followed by a NUL byte. With `Target.attachToTarget { flatten: true }` every page has a
//! `sessionId` and its commands and events travel on the same pipe.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// How long a command may wait for its reply.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CdpError {
    /// Chrome answered with an error object.
    Protocol {
        method: String,
        message: String,
    },
    /// No reply in time.
    Timeout(String),
    /// The pipe closed (Chrome exited).
    Closed,
    Io(String),
}

impl fmt::Display for CdpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CdpError::Protocol { method, message } => write!(f, "{method}: {message}"),
            CdpError::Timeout(m) => write!(f, "{m}: no reply in time"),
            CdpError::Closed => write!(f, "the browser pipe closed"),
            CdpError::Io(e) => write!(f, "pipe: {e}"),
        }
    }
}

impl std::error::Error for CdpError {}

/// An event Chrome sent without being asked.
#[derive(Debug, Clone)]
pub struct Event {
    pub method: String,
    pub session: Option<String>,
    pub params: Value,
}

type Reply = Result<Value, CdpError>;

struct Subscriber {
    method: String,
    session: Option<String>,
    tx: Sender<Event>,
}

#[derive(Default)]
struct Shared {
    pending: HashMap<u64, Sender<Reply>>,
    subscribers: Vec<Subscriber>,
    closed: bool,
}

/// One connection to one browser. Cheap to share behind an `Arc`.
pub struct Cdp {
    writer: Mutex<Box<dyn Write + Send>>,
    next_id: AtomicU64,
    shared: Arc<Mutex<Shared>>,
}

impl Cdp {
    /// Starts the reader thread on `reader` (Chrome's fd 4) and writes to `writer` (Chrome's fd 3).
    pub fn new(
        reader: impl Read + Send + 'static,
        writer: impl Write + Send + 'static,
    ) -> Arc<Cdp> {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let s2 = Arc::clone(&shared);
        thread::Builder::new()
            .name("cdp-reader".into())
            .spawn(move || read_loop(BufReader::new(reader), &s2))
            .expect("spawn cdp reader");
        Arc::new(Cdp {
            writer: Mutex::new(Box::new(writer)),
            next_id: AtomicU64::new(1),
            shared,
        })
    }

    /// Sends one command and waits for its reply (`result`).
    pub fn call(&self, session: Option<&str>, method: &str, params: Value) -> Reply {
        self.call_within(session, method, params, CALL_TIMEOUT)
    }

    /// [`Cdp::call`] with its own wait (the first call after launch can be slow on a busy machine).
    pub fn call_within(
        &self,
        session: Option<&str>,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Reply {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        {
            let mut sh = self.shared.lock().unwrap();
            if sh.closed {
                return Err(CdpError::Closed);
            }
            sh.pending.insert(id, tx);
        }
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(s) = session {
            msg["sessionId"] = json!(s);
        }
        let mut bytes = serde_json::to_vec(&msg).expect("json");
        bytes.push(0);
        {
            let mut w = self.writer.lock().unwrap();
            if let Err(e) = w.write_all(&bytes).and_then(|()| w.flush()) {
                self.shared.lock().unwrap().pending.remove(&id);
                return Err(CdpError::Io(e.to_string()));
            }
        }
        match rx.recv_timeout(timeout) {
            Ok(r) => r.map_err(|e| match e {
                CdpError::Protocol { message, .. } => CdpError::Protocol {
                    method: method.to_string(),
                    message,
                },
                other => other,
            }),
            Err(RecvTimeoutError::Timeout) => {
                self.shared.lock().unwrap().pending.remove(&id);
                Err(CdpError::Timeout(method.to_string()))
            }
            Err(RecvTimeoutError::Disconnected) => Err(CdpError::Closed),
        }
    }

    /// Events named `method` (from `session` only, when given) from now on.
    pub fn subscribe(&self, method: &str, session: Option<&str>) -> Receiver<Event> {
        let (tx, rx) = mpsc::channel();
        self.shared.lock().unwrap().subscribers.push(Subscriber {
            method: method.to_string(),
            session: session.map(str::to_string),
            tx,
        });
        rx
    }
}

fn read_loop(mut r: impl BufRead, shared: &Mutex<Shared>) {
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match r.read_until(0, &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if buf.last() == Some(&0) {
            buf.pop();
        }
        let Ok(msg) = serde_json::from_slice::<Value>(&buf) else {
            continue;
        };
        dispatch(msg, shared);
    }
    let mut sh = shared.lock().unwrap();
    sh.closed = true;
    for (_, tx) in sh.pending.drain() {
        let _ = tx.send(Err(CdpError::Closed));
    }
    sh.subscribers.clear();
}

fn dispatch(msg: Value, shared: &Mutex<Shared>) {
    let mut sh = shared.lock().unwrap();
    if let Some(id) = msg.get("id").and_then(Value::as_u64) {
        if let Some(tx) = sh.pending.remove(&id) {
            let reply = match msg.get("error") {
                Some(e) => Err(CdpError::Protocol {
                    method: String::new(),
                    message: e
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("error")
                        .to_string(),
                }),
                None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
            };
            let _ = tx.send(reply);
        }
        return;
    }
    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        return;
    };
    let ev = Event {
        method: method.to_string(),
        session: msg
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::to_string),
        params: msg.get("params").cloned().unwrap_or(Value::Null),
    };
    // Send to every matching subscriber; forget the ones whose receiver is gone.
    sh.subscribers.retain(|s| {
        if s.method != ev.method || (s.session.is_some() && s.session != ev.session) {
            return true;
        }
        s.tx.send(ev.clone()).is_ok()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A fake browser: replies are canned, written requests are kept.
    struct Sink(Arc<Mutex<Vec<u8>>>);
    impl Write for Sink {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn routes_replies_errors_and_events() {
        let shared = Mutex::new(Shared::default());
        let (tx1, rx1) = mpsc::channel();
        let (tx2, rx2) = mpsc::channel();
        let (etx, erx) = mpsc::channel();
        {
            let mut sh = shared.lock().unwrap();
            sh.pending.insert(1, tx1);
            sh.pending.insert(2, tx2);
            sh.subscribers.push(Subscriber {
                method: "Page.loadEventFired".into(),
                session: Some("S".into()),
                tx: etx,
            });
        }
        let wire =
            b"{\"id\":1,\"result\":{\"a\":1}}\0{\"id\":2,\"error\":{\"message\":\"nope\"}}\0\
{\"method\":\"Page.loadEventFired\",\"sessionId\":\"T\",\"params\":{}}\0\
{\"method\":\"Page.loadEventFired\",\"sessionId\":\"S\",\"params\":{\"t\":2}}\0";
        read_loop(Cursor::new(&wire[..]), &shared);
        assert_eq!(rx1.recv().unwrap().unwrap()["a"], 1);
        assert!(
            matches!(rx2.recv().unwrap(), Err(CdpError::Protocol { message, .. }) if message == "nope")
        );
        let ev = erx.recv().unwrap();
        assert_eq!(
            ev.params["t"], 2,
            "the other session's event is filtered out"
        );
        assert!(shared.lock().unwrap().closed);
    }

    #[test]
    fn call_writes_nul_framed_json() {
        let out = Arc::new(Mutex::new(Vec::new()));
        // A reader that stays open and never answers: the call times out, the bytes stay.
        let (r, _w) = std::io::pipe().unwrap();
        let cdp = Cdp::new(r, Sink(Arc::clone(&out)));
        let e = cdp.call_within(
            Some("S1"),
            "Page.navigate",
            json!({ "url": "https://example.com/" }),
            Duration::from_millis(100),
        );
        assert_eq!(e, Err(CdpError::Timeout("Page.navigate".into())));
        let bytes = out.lock().unwrap().clone();
        assert_eq!(bytes.last(), Some(&0), "each message ends with NUL");
        assert_eq!(
            bytes.iter().filter(|b| **b == 0).count(),
            1,
            "exactly one message"
        );
        let msg: Value = serde_json::from_slice(&bytes[..bytes.len() - 1]).unwrap();
        assert_eq!(msg["id"], 1);
        assert_eq!(msg["method"], "Page.navigate");
        assert_eq!(msg["sessionId"], "S1");
        assert_eq!(msg["params"]["url"], "https://example.com/");
    }

    #[test]
    fn call_fails_when_closed() {
        let cdp = Cdp::new(Cursor::new(Vec::new()), Sink(Arc::default()));
        // The empty reader closes at once, so the call ends with Closed, not a timeout.
        thread::sleep(Duration::from_millis(50));
        assert_eq!(
            cdp.call(None, "Browser.getVersion", json!({})),
            Err(CdpError::Closed)
        );
    }
}
