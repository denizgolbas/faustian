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

use crate::proto::{AUTH_FILE, Fail, Hello, Request, Response, SCRATCH_MARK, TOKEN_FILE};

/// The hello the app must send. Spelled apart so this file is not the marker's only home.
const MARKER: &str = concat!("faustian-", "driver-v0");

/// A fresh scratch home: the mark file and two random tokens (the app's, which it sends in its
/// hello, and the runner's, which the app checks on the runner's first line). On unix the
/// folder is made 0700 and the files 0600 at creation, so nothing is ever readable by others;
/// on Windows there are no modes: they inherit the access list of the parent folder (the
/// runner's output folder), which this crate does not narrow.
pub struct Scratch {
    pub dir: PathBuf,
    pub token: String,
    pub auth: String,
}

fn create_private(path: &Path, text: &str) -> std::io::Result<()> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path)?.write_all(text.as_bytes())
}

impl Scratch {
    pub fn new(parent: &Path) -> std::io::Result<Self> {
        let token = random_hex(32);
        let auth = random_hex(32);
        std::fs::create_dir_all(parent)?;
        let dir = parent.join(format!("home-{}", &token[..8]));
        #[cfg_attr(not(unix), allow(unused_mut))] // only unix sets modes / reads urandom
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            b.mode(0o700);
        }
        b.create(&dir)?;
        create_private(&dir.join(SCRATCH_MARK), "")?;
        create_private(&dir.join(TOKEN_FILE), &token)?;
        Ok(Self { dir, token, auth })
    }

    /// The runner's token for the app: an owner-only file the app deletes on reading. Written
    /// just before each launch.
    pub fn write_auth_file(&self) -> std::io::Result<()> {
        create_private(&self.dir.join(AUTH_FILE), &self.auth)
    }
}

/// Random hex from the OS (`/dev/urandom` on unix; elsewhere the std hasher's random keys,
/// which the OS seeds), mixed with time and pid.
fn random_hex(n: usize) -> String {
    #[cfg_attr(not(unix), allow(unused_mut))] // only unix sets modes / reads urandom
    let mut seed = [0u8; 32];
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            let _ = f.read_exact(&mut seed);
        }
    }
    let mut out = String::new();
    let mut i = 0u64;
    while out.len() < n {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write(&seed);
        h.write_u64(i);
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        h.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", h.finish()));
        i += 1;
    }
    out.truncate(n);
    out
}

pub struct Listener {
    inner: TcpListener,
    pub addr: SocketAddr,
}

/// Reads one hello from `stream` within `limit` and checks it.
fn handshake(
    stream: TcpStream,
    scratch: &Scratch,
    limit: Duration,
) -> Result<(TcpStream, BufReader<TcpStream>, Hello), String> {
    stream.set_nodelay(true).ok();
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    // The timeout is set and cleared on the handle the reader thread keeps: on Windows a
    // cloned socket handle does not see a timeout cleared on the original.
    reader
        .get_ref()
        .set_read_timeout(Some(limit.max(Duration::from_millis(1))))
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
    let mut s = stream;
    let auth = serde_json::json!({ "auth": scratch.auth });
    writeln!(s, "{auth}").map_err(|e| format!("auth: {e}"))?;
    Ok((s, reader, hello))
}

impl Listener {
    pub fn bind() -> std::io::Result<Self> {
        let inner = TcpListener::bind("127.0.0.1:0")?;
        let addr = inner.local_addr()?;
        Ok(Self { inner, addr })
    }

    /// Waits up to `timeout` for the app to connect with the right hello. A connection that
    /// says something else (or nothing, within 5 s) is dropped and the wait goes on; the
    /// listener is closed as soon as the app is in. The `Vec` lists what was skipped.
    pub fn accept(
        self,
        scratch: &Scratch,
        timeout: Duration,
    ) -> Result<(Client, Hello, Vec<String>), String> {
        let deadline = Instant::now() + timeout;
        let (tx, rx) = mpsc::channel();
        let addr = self.addr;
        let inner = self.inner;
        thread::spawn(move || {
            for s in inner.incoming() {
                if tx.send(s).is_err() {
                    break;
                }
            }
        });
        let mut skipped = vec![];
        let found = loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let stream = match rx.recv_timeout(left) {
                Ok(Ok(s)) => s,
                Ok(Err(e)) => {
                    skipped.push(format!("accept: {e}"));
                    continue;
                }
                Err(_) => break None,
            };
            let left = deadline.saturating_duration_since(Instant::now());
            match handshake(stream, scratch, left.min(Duration::from_secs(5))) {
                Ok(ok) => break Some(ok),
                Err(e) => skipped.push(e),
            }
        };
        // Close the listener: drop the receiver, then wake the accept thread so it sees it.
        drop(rx);
        let _ = TcpStream::connect_timeout(&addr, Duration::from_secs(1));
        match found {
            Some((stream, reader, hello)) => Ok((Client::start(stream, reader), hello, skipped)),
            None if skipped.is_empty() => Err(format!("the app did not connect in {timeout:?}")),
            None => Err(format!(
                "no driver connection in {timeout:?}; skipped: {}",
                skipped.join("; ")
            )),
        }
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

    /// Closes the connection from this end, both ways, as a runner that went away would: the
    /// app sees it closed (its reading thread here holds the socket, so dropping the client
    /// alone does not).
    pub fn close(&self) {
        let _ = self
            .writer
            .lock()
            .unwrap()
            .shutdown(std::net::Shutdown::Both);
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

    fn hello(token: &str, marker: &str) -> String {
        json!({"hello": marker, "token": token, "pid": 1, "os": "x", "arch": "y"}).to_string()
    }

    /// A fake app: connects, says hello, checks the runner's auth line, answers calls out of
    /// order. Two stray connections come first and are skipped.
    #[test]
    fn calls_match_replies_by_id_in_any_order() {
        let parent = std::env::temp_dir().join(format!("t01-client-{}", std::process::id()));
        let scratch = Scratch::new(&parent).unwrap();
        assert!(scratch.dir.join(SCRATCH_MARK).is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&scratch.dir), 0o700);
            assert_eq!(mode(&scratch.dir.join(TOKEN_FILE)), 0o600);
            scratch.write_auth_file().unwrap();
            assert_eq!(mode(&scratch.dir.join(AUTH_FILE)), 0o600);
        }
        let listener = Listener::bind().unwrap();
        let (addr, token, auth) = (listener.addr, scratch.token.clone(), scratch.auth.clone());
        let app = thread::spawn(move || {
            // A stray that sends garbage, and one with the wrong token: both skipped.
            let mut stray = TcpStream::connect(addr).unwrap();
            writeln!(stray, "GET / HTTP/1.0").unwrap();
            let mut bad = TcpStream::connect(addr).unwrap();
            writeln!(bad, "{}", hello("nope", MARKER)).unwrap();
            let mut s = TcpStream::connect(addr).unwrap();
            writeln!(s, "{}", hello(&token, MARKER)).unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            assert!(crate::proto::auth_ok(&first, &auth), "{first}");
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
            drop((stray, bad));
        });
        let (client, hello, skipped) = listener.accept(&scratch, Duration::from_secs(10)).unwrap();
        assert_eq!(hello.pid, 1);
        assert_eq!(skipped.len(), 2, "{skipped:?}");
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
        // The listener is closed once the app is in.
        assert!(TcpStream::connect_timeout(&addr, Duration::from_secs(2)).is_err());
        std::fs::remove_dir_all(&parent).unwrap();
    }

    /// A runner that closes its end (`Client::close`): the app reads the end of the stream,
    /// though the client's own reading thread still holds the socket.
    #[test]
    fn a_closed_client_ends_the_apps_stream() {
        let parent = std::env::temp_dir().join(format!("t01-close-{}", std::process::id()));
        let scratch = Scratch::new(&parent).unwrap();
        scratch.write_auth_file().unwrap();
        let listener = Listener::bind().unwrap();
        let (addr, token) = (listener.addr, scratch.token.clone());
        let app = thread::spawn(move || {
            let mut s = TcpStream::connect(addr).unwrap();
            writeln!(s, "{}", hello(&token, MARKER)).unwrap();
            let mut r = BufReader::new(s);
            let mut auth = String::new();
            r.read_line(&mut auth).unwrap();
            let mut rest = String::new();
            r.read_line(&mut rest).unwrap()
        });
        let (client, _, _) = listener.accept(&scratch, Duration::from_secs(10)).unwrap();
        client.close();
        assert_eq!(app.join().unwrap(), 0, "the app read past the close");
        assert!(client.wait_closed(Duration::from_secs(5)));
        std::fs::remove_dir_all(&parent).unwrap();
    }

    #[test]
    fn wrong_token_or_marker_is_refused() {
        for (n, (tok, marker, want)) in [
            ("nope", MARKER, "wrong token"),
            ("", "some-other-hello", "not a driver hello"),
        ]
        .into_iter()
        .enumerate()
        {
            let parent =
                std::env::temp_dir().join(format!("t01-client-tok{n}-{}", std::process::id()));
            let scratch = Scratch::new(&parent).unwrap();
            let tok = if tok.is_empty() {
                scratch.token.clone()
            } else {
                tok.into()
            };
            let listener = Listener::bind().unwrap();
            let addr = listener.addr;
            let app = thread::spawn(move || {
                let mut s = TcpStream::connect(addr).unwrap();
                writeln!(s, "{}", hello(&tok, marker)).unwrap();
            });
            let err = listener
                .accept(&scratch, Duration::from_millis(1500))
                .err()
                .unwrap();
            assert!(err.contains(want), "{err}");
            app.join().unwrap();
            std::fs::remove_dir_all(&parent).unwrap();
        }
    }
}
