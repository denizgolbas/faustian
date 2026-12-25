//! The runner's end (feature `runner`): a scratch home with a token, a loopback listener the
//! app connects to, and calls with replies matched by id. Every wait here is a blocking receive
//! with a deadline (a channel or a socket read), never a sleep loop.

use std::{
    collections::HashMap,
    hash::{BuildHasher, Hasher},
    io::{BufRead, BufReader, ErrorKind, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::proto::{Fail, Hello, Request, Response, SCRATCH_MARK, TOKEN_FILE};

/// The hello the app must send. Spelled apart so this file is not the marker's only home.
const MARKER: &str = concat!("faustian-", "driver-v0");

/// A fresh scratch home: the mark file and a random token, owner-only where the OS has modes.
pub struct Scratch {
    pub dir: PathBuf,
    pub token: String,
}

impl Scratch {
    pub fn new(parent: &Path) -> std::io::Result<Self> {
        let token = random_hex(32);
        let dir = parent.join(format!("home-{}", &token[..8]));
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join(SCRATCH_MARK), "")?;
        let file = dir.join(TOKEN_FILE);
        std::fs::write(&file, &token)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(Self { dir, token })
    }
}

/// Not for cryptography: enough to tell our app from a stray connection on loopback.
fn random_hex(n: usize) -> String {
    let mut out = String::new();
    while out.len() < n {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        h.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out.truncate(n);
    out
}

pub struct Listener {
    inner: TcpListener,
    pub addr: SocketAddr,
}

impl Listener {
    pub fn bind() -> std::io::Result<Self> {
        let inner = TcpListener::bind("127.0.0.1:0")?;
        let addr = inner.local_addr()?;
        Ok(Self { inner, addr })
    }

    /// Waits up to `timeout` for the app to connect with the right hello.
    pub fn accept(self, scratch: &Scratch, timeout: Duration) -> Result<(Client, Hello), String> {
        let (tx, rx) = mpsc::channel();
        let inner = self.inner;
        thread::spawn(move || {
            let _ = tx.send(inner.accept());
        });
        let (stream, _) = match rx.recv_timeout(timeout) {
            Ok(r) => r.map_err(|e| format!("accept: {e}"))?,
            Err(_) => return Err(format!("the app did not connect in {timeout:?}")),
        };
        stream.set_nodelay(true).ok();
        let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        // The timeout is set and cleared on the handle the reader thread keeps: on Windows a
        // cloned socket handle does not see a timeout cleared on the original.
        reader
            .get_ref()
            .set_read_timeout(Some(Duration::from_secs(10)))
            .map_err(|e| e.to_string())?;
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| format!("hello: {e}"))?;
        let hello: Hello = serde_json::from_str(&line).map_err(|e| format!("hello: {e}"))?;
        if hello.hello != MARKER {
            return Err(format!("not a driver hello: {:?}", hello.hello));
        }
        if hello.token != scratch.token {
            return Err("wrong token".into());
        }
        reader
            .get_ref()
            .set_read_timeout(None)
            .map_err(|e| e.to_string())?;
        Ok((Client::start(stream, reader), hello))
    }
}

/// Calls waiting for a reply; `None` once the app has closed the connection.
type Waiters = Arc<Mutex<Option<HashMap<u64, Sender<Response>>>>>;

pub struct Client {
    writer: Mutex<TcpStream>,
    waiters: Waiters,
    next: Mutex<u64>,
    closed: Mutex<Option<Receiver<()>>>,
}

/// A call in flight.
pub struct Pending {
    pub id: u64,
    rx: Receiver<Response>,
    pub sent: Instant,
}

impl Pending {
    /// The reply, or a `timeout` failure after `timeout`.
    pub fn wait(self, timeout: Duration) -> Result<Value, Fail> {
        match self.rx.recv_timeout(timeout) {
            Ok(r) if r.ok => Ok(r.r.unwrap_or(Value::Null)),
            Ok(r) => Err(r.err.unwrap_or(Fail {
                code: "error".into(),
                msg: String::new(),
            })),
            Err(RecvTimeoutError::Timeout) => Err(Fail {
                code: "no_reply".into(),
                msg: format!("no reply in {timeout:?}"),
            }),
            Err(RecvTimeoutError::Disconnected) => Err(Fail {
                code: "closed".into(),
                msg: "the app closed the connection".into(),
            }),
        }
    }
}

impl Client {
    fn start(stream: TcpStream, reader: BufReader<TcpStream>) -> Self {
        let waiters: Waiters = Arc::new(Mutex::new(Some(HashMap::new())));
        let (closed_tx, closed_rx) = mpsc::channel();
        let w = waiters.clone();
        thread::spawn(move || {
            for line in reader.lines() {
                let line = match line {
                    Ok(l) => l,
                    Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {
                        continue;
                    }
                    Err(_) => break,
                };
                let Ok(r) = serde_json::from_str::<Response>(&line) else {
                    eprintln!("t01-drive: bad line from app: {line}");
                    continue;
                };
                let tx = w.lock().unwrap().as_mut().and_then(|m| m.remove(&r.re));
                if let Some(tx) = tx {
                    let _ = tx.send(r);
                } else {
                    eprintln!("t01-drive: reply nobody waits for: {line}");
                }
            }
            // Dropping every sender ends the calls in flight; later calls fail at once.
            *w.lock().unwrap() = None;
            let _ = closed_tx.send(());
        });
        Self {
            writer: Mutex::new(stream),
            waiters,
            next: Mutex::new(0),
            closed: Mutex::new(Some(closed_rx)),
        }
    }

    /// Sends a call without waiting for its reply.
    pub fn send(&self, m: &str, p: Value) -> Pending {
        let id = {
            let mut n = self.next.lock().unwrap();
            *n += 1;
            *n
        };
        let (tx, rx) = mpsc::channel();
        if let Some(m) = self.waiters.lock().unwrap().as_mut() {
            m.insert(id, tx);
        }
        let line =
            serde_json::to_string(&Request { id, m: m.into(), p }).expect("request serializes");
        let _ = writeln!(self.writer.lock().unwrap(), "{line}");
        Pending {
            id,
            rx,
            sent: Instant::now(),
        }
    }

    pub fn call(&self, m: &str, p: Value, timeout: Duration) -> Result<Value, Fail> {
        self.send(m, p).wait(timeout)
    }

    /// Waits up to `timeout` for the app to close the connection (it quit).
    pub fn wait_closed(&self, timeout: Duration) -> bool {
        match self.closed.lock().unwrap().take() {
            Some(rx) => !matches!(rx.recv_timeout(timeout), Err(RecvTimeoutError::Timeout)),
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::Response;
    use serde_json::json;

    /// A fake app: connects, says hello, answers calls out of order.
    #[test]
    fn calls_match_replies_by_id_in_any_order() {
        let parent = std::env::temp_dir().join(format!("t01-client-{}", std::process::id()));
        let scratch = Scratch::new(&parent).unwrap();
        assert!(scratch.dir.join(SCRATCH_MARK).is_file());
        let listener = Listener::bind().unwrap();
        let (addr, token) = (listener.addr, scratch.token.clone());
        let app = thread::spawn(move || {
            let mut s = TcpStream::connect(addr).unwrap();
            let hello = json!({"hello": MARKER, "token": token, "pid": 1, "os": "x", "arch": "y"});
            writeln!(s, "{hello}").unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut reqs = vec![];
            for _ in 0..2 {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                reqs.push(serde_json::from_str::<Request>(&line).unwrap());
            }
            for q in reqs.iter().rev() {
                let r = Response::ok(q.id, json!({"m": q.m}));
                writeln!(s, "{}", serde_json::to_string(&r).unwrap()).unwrap();
            }
        });
        let (client, hello) = listener.accept(&scratch, Duration::from_secs(10)).unwrap();
        assert_eq!(hello.pid, 1);
        let a = client.send("a", json!({}));
        let b = client.send("b", json!({}));
        assert_eq!(b.wait(Duration::from_secs(5)).unwrap()["m"], "b");
        assert_eq!(a.wait(Duration::from_secs(5)).unwrap()["m"], "a");
        app.join().unwrap();
        assert!(client.wait_closed(Duration::from_secs(5)));
        let t = Instant::now();
        let e = client
            .call("late", json!({}), Duration::from_secs(20))
            .unwrap_err();
        assert_eq!(e.code, "closed");
        assert!(t.elapsed() < Duration::from_secs(5));
        std::fs::remove_dir_all(&parent).unwrap();
    }

    #[test]
    fn wrong_token_is_refused() {
        let parent = std::env::temp_dir().join(format!("t01-client-tok-{}", std::process::id()));
        let scratch = Scratch::new(&parent).unwrap();
        let listener = Listener::bind().unwrap();
        let addr = listener.addr;
        let app = thread::spawn(move || {
            let mut s = TcpStream::connect(addr).unwrap();
            let hello = json!({"hello": MARKER, "token": "nope", "pid": 1, "os": "x", "arch": "y"});
            writeln!(s, "{hello}").unwrap();
        });
        let err = listener
            .accept(&scratch, Duration::from_secs(10))
            .err()
            .unwrap();
        assert_eq!(err, "wrong token");
        app.join().unwrap();
        std::fs::remove_dir_all(&parent).unwrap();
    }
}
