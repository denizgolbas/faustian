//! Shared by the integration tests: a hub on a real socket or pipe in a scratch data root, and a
//! raw protocol client on `faustian-proto`'s codecs that joins chunks and can read slowly.

#![allow(dead_code)]

use faustian_hub_life::Root;
use faustian_hub_life::paths::ensure_private_dir;
use faustian_hub_wire::encode::Rejoin;
use faustian_hub_wire::metrics::ClosedConn;
use faustian_hub_wire::{Conn, Handler, HubError, Listener, ServeOpts, Server};
use faustian_link::discover::Address;
use faustian_link::transport::{BoxIo, Target};
use faustian_proto::frame::{self, Frame, FrameDecoder};
use faustian_proto::{
    Auth, Call, ClientInfo, Event, Framing, Hello, HubInfo, Msg, NdjsonDecoder, Role, Welcome,
    ndjson,
};
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt, ReadHalf, WriteHalf};

/// A scratch folder with a short path (a Unix socket path must stay under ~100 bytes).
pub fn scratch() -> tempfile::TempDir {
    let base = if cfg!(unix) {
        PathBuf::from("/tmp")
    } else {
        std::env::temp_dir()
    };
    tempfile::Builder::new()
        .prefix("fhw")
        .tempdir_in(base)
        .unwrap()
}

/// A data root under `dir`, with its owner-only `remote/`.
pub fn root_in(dir: &std::path::Path) -> Root {
    let root = Root::new(dir.join("R"));
    ensure_private_dir(&root.remote_dir()).unwrap();
    root
}

pub fn hub_info() -> HubInfo {
    HubInfo {
        version: "3.0.0-test".into(),
        build: Some("test".into()),
        pid: Some(std::process::id() as u64),
        started: None,
        safe_mode: Some(false),
        root: None,
    }
}

/// The test ops:
/// - `echo {…}` → its args;
/// - `body {bytes}` → a string of that many bytes;
/// - `flood {n, size, event?}` → sends `n` events of about `size` bytes (each in the chat lane),
///   then answers `{sent, refused}`;
/// - `ask {n}` → sends one `ask` event with `n`.
pub struct TestOps;

impl Handler for TestOps {
    fn call(&self, conn: &Conn, call: Call) {
        let args = call.args.clone().unwrap_or_default();
        match call.op.as_str() {
            "echo" => conn.reply(call.id, Ok(Value::Object(args))),
            "body" => {
                let n = args.get("bytes").and_then(Value::as_u64).unwrap_or(0) as usize;
                conn.reply(call.id, Ok(Value::from("b".repeat(n))));
            }
            // A stream's first answer, then its events: answered in the events' lane.
            "subscribe" => {
                let n = args.get("bytes").and_then(Value::as_u64).unwrap_or(0) as usize;
                conn.reply_in(
                    faustian_hub_wire::Lane::Chat,
                    call.id,
                    Ok(json!({"sub": "s1", "items": "p".repeat(n)})),
                );
                for seq in 1..=3u64 {
                    let mut e = event("chat.delta", json!({"chat": "c"}));
                    if let Msg::Event(ev) = &mut e {
                        ev.sub = Some("s1".into());
                        ev.seq = Some(seq);
                    }
                    conn.send(&e).unwrap();
                }
            }
            "flood" => {
                let n = args.get("n").and_then(Value::as_u64).unwrap_or(0);
                let size = args.get("size").and_then(Value::as_u64).unwrap_or(0) as usize;
                let pad = "f".repeat(size);
                let mut sent = 0;
                let mut refused = Value::Null;
                for i in 0..n {
                    match conn.send(&event("chat.delta", json!({"i": i, "pad": pad}))) {
                        Ok(()) => sent += 1,
                        Err(e) => {
                            refused = Value::from(format!("{e:?}"));
                            break;
                        }
                    }
                }
                conn.reply(call.id, Ok(json!({"sent": sent, "refused": refused})));
            }
            _ => conn.reply(
                call.id,
                Err(HubError::new(
                    faustian_proto::ErrorCode::UnknownOp,
                    format!("unknown operation: {}", call.op),
                )),
            ),
        }
    }
}

pub fn event(name: &str, fields: Value) -> Msg {
    let Value::Object(data) = fields else {
        panic!()
    };
    Msg::Event(Event {
        event: name.into(),
        sub: None,
        seq: None,
        data,
    })
}

/// A hub serving `opts` at `root`'s address.
pub struct TestHub {
    pub server: Server,
    pub address: Address,
    task: tokio::task::JoinHandle<()>,
}

impl TestHub {
    pub async fn start(root: &Root, opts: ServeOpts) -> TestHub {
        Self::start_at(root.address(), opts, Arc::new(TestOps)).await
    }

    pub async fn start_at(address: Address, opts: ServeOpts, h: Arc<dyn Handler>) -> TestHub {
        let listener = Listener::bind(&address).unwrap();
        let server = Server::new(opts, h);
        let s = server.clone();
        let task = tokio::spawn(async move {
            let _ = s.serve(listener).await;
        });
        TestHub {
            server,
            address,
            task,
        }
    }

    pub fn target(&self) -> Target {
        Target::from(self.address.clone())
    }

    /// The one connection whose `hello.client.name` is `name`.
    pub async fn conn(&self, name: &str) -> Conn {
        wait_some(
            &format!("a connection named {name}"),
            Duration::from_secs(5),
            || self.server.conns().into_iter().find(|c| c.name() == name),
        )
        .await
    }

    /// The record of the closed connection named `name`, once it is closed.
    pub async fn closed(&self, name: &str, limit: Duration) -> ClosedConn {
        wait_some(&format!("{name} to be closed"), limit, || {
            self.server.closed().into_iter().find(|c| c.name == name)
        })
        .await
    }

    pub fn stop(self) {
        self.task.abort();
    }
}

/// Reads at most this many bytes per second (on average; bursts catch up after a late timer).
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    pub bytes_per_s: f64,
}

/// A raw client: the protocol by hand, on the codecs.
pub struct Raw {
    r: ReadHalf<BoxIo>,
    w: WriteHalf<BoxIo>,
    pub framing: Framing,
    nd: NdjsonDecoder,
    fr: FrameDecoder,
    rejoin: Rejoin,
    buf: Vec<u8>,
    /// Bytes read from the OS so far.
    pub bytes: u64,
    pub pace: Option<Pace>,
    /// The pace's clock: each tick allows a millisecond's worth of bytes.
    pace_tick: Option<tokio::time::Interval>,
    pace_budget: usize,
    /// Chunks seen.
    pub chunks: u64,
    pub pongs: Vec<u64>,
}

impl Raw {
    pub async fn open(target: &Target, framing: Framing) -> Raw {
        Self::from_io(target.dial().await.unwrap().io, framing).await
    }

    /// A raw client on `io`, the other end of which a test serves itself.
    pub async fn from_io(io: BoxIo, framing: Framing) -> Raw {
        let (r, mut w) = tokio::io::split(io);
        if framing == Framing::Framed {
            w.write_all(frame::magic()).await.unwrap();
        }
        Raw {
            r,
            w,
            framing,
            nd: NdjsonDecoder::new(),
            fr: FrameDecoder::without_magic(),
            rejoin: Rejoin::default(),
            buf: vec![0; 64 * 1024],
            bytes: 0,
            pace: None,
            pace_tick: None,
            pace_budget: 0,
            chunks: 0,
            pongs: Vec::new(),
        }
    }

    pub async fn write_raw(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.w.write_all(bytes).await?;
        self.w.flush().await
    }

    pub async fn send(&mut self, msg: &Msg) {
        let mut out = Vec::new();
        match self.framing {
            Framing::Ndjson => ndjson::encode(msg, &mut out).unwrap(),
            Framing::Framed => frame::encode_msg(msg, &mut out).unwrap(),
        }
        self.write_raw(&out).await.unwrap();
    }

    pub async fn send_frame(&mut self, f: &Frame) {
        let mut out = Vec::new();
        frame::encode(f, &mut out).unwrap();
        self.write_raw(&out).await.unwrap();
    }

    pub fn hello_msg(role: Role, protocol: Option<u64>, name: &str) -> Msg {
        Msg::Hello(Hello {
            role,
            protocol,
            client: Some(ClientInfo {
                name: name.into(),
                version: Some("0".into()),
                build: None,
            }),
            features: None,
            token: None,
            chat: None,
            resume: None,
        })
    }

    /// hello → welcome (and auth with `cookie` when the welcome asks).
    pub async fn hello(
        &mut self,
        role: Role,
        protocol: Option<u64>,
        name: &str,
        cookie: Option<&[u8]>,
    ) -> Welcome {
        self.send(&Self::hello_msg(role, protocol, name)).await;
        let Some(Msg::Welcome(w)) = self.next().await else {
            panic!("no welcome")
        };
        if let (Some(nonce), Some(cookie)) = (&w.nonce, cookie) {
            let mac = faustian_link::auth::mac(cookie, nonce, name);
            self.send(&Msg::Auth(Auth { mac, ui: None })).await;
        }
        w
    }

    pub async fn call(&mut self, id: u64, op: &str, args: Value) {
        let Value::Object(args) = args else { panic!() };
        self.send(&Msg::Call(Call {
            id,
            op: op.into(),
            args: Some(args),
        }))
        .await;
    }

    /// The next message (chunks joined, pongs noted); `None` at the end of the stream.
    pub async fn next(&mut self) -> Option<Msg> {
        loop {
            if let Some(m) = self.decoded() {
                return Some(m);
            }
            let want = match self.pace {
                // A token bucket: every millisecond tick adds that millisecond's bytes (late
                // ticks fire at once); a read takes at most what is saved, up to 256 KiB.
                Some(p) => {
                    let per_tick = ((p.bytes_per_s / 1000.0) as usize).max(1);
                    let tick = self
                        .pace_tick
                        .get_or_insert_with(|| tokio::time::interval(Duration::from_millis(1)));
                    while self.pace_budget == 0 {
                        tick.tick().await;
                        self.pace_budget = (self.pace_budget + per_tick).min(256 * 1024);
                    }
                    self.pace_budget.min(self.buf.len())
                }
                None => self.buf.len(),
            };
            let n = match self.r.read(&mut self.buf[..want]).await {
                Ok(0) | Err(_) => return None,
                Ok(n) => n,
            };
            self.bytes += n as u64;
            self.pace_budget = self.pace_budget.saturating_sub(n);
            match self.framing {
                Framing::Ndjson => self.nd.push(&self.buf[..n]),
                Framing::Framed => self.fr.push(&self.buf[..n]),
            }
        }
    }

    fn decoded(&mut self) -> Option<Msg> {
        loop {
            match self.framing {
                Framing::Ndjson => match self.nd.next_msg()? {
                    Ok(Msg::Chunk(c)) => {
                        self.chunks += 1;
                        if let Some(m) = self.rejoin.add_msg(&c).unwrap() {
                            return Some(m);
                        }
                    }
                    Ok(m) => return Some(m),
                    Err(e) => panic!("{e}"),
                },
                Framing::Framed => match self.fr.next_frame()? {
                    Ok(Frame::Msg(m)) => return Some(m),
                    Ok(Frame::Bin { header, body }) if header.get("t") == Some(&json!("chunk")) => {
                        self.chunks += 1;
                        let n = |k: &str| header[k].as_u64().unwrap();
                        if let Some(m) = self.rejoin.add(n("id"), n("n"), n("of"), &body).unwrap() {
                            return Some(m);
                        }
                    }
                    Ok(Frame::Pong(t)) => self.pongs.push(t),
                    Ok(_) => {}
                    Err(e) => panic!("{e}"),
                },
            }
        }
    }

    /// Reads until the end of the stream; the messages seen.
    /// A hub that should close but does not fails the test (in 20 s) instead of hanging it.
    pub async fn drain(&mut self) -> Vec<Msg> {
        let mut v = Vec::new();
        let read = async {
            while let Some(m) = self.next().await {
                v.push(m);
            }
        };
        if tokio::time::timeout(Duration::from_secs(20), read)
            .await
            .is_err()
        {
            panic!("the hub did not close the connection in 20 s");
        }
        v
    }
}

pub fn result_of(m: &Msg) -> Option<(u64, &Value)> {
    match m {
        Msg::Result(r) => Some((r.id, r.data.as_ref().unwrap_or(&Value::Null))),
        _ => None,
    }
}

pub fn obj(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!(),
    }
}

/// Gives `data` at most `chunk` bytes per read.
pub struct Chunked {
    data: Vec<u8>,
    at: usize,
    chunk: usize,
}

impl Chunked {
    pub fn new(data: Vec<u8>, chunk: usize) -> Self {
        Chunked { data, at: 0, chunk }
    }
}

impl tokio::io::AsyncRead for Chunked {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let n = self
            .chunk
            .min(self.data.len() - self.at)
            .min(buf.remaining());
        let at = self.at;
        buf.put_slice(&self.data[at..at + n]);
        self.at += n;
        std::task::Poll::Ready(Ok(()))
    }
}

/// Waits until `cond` gives a value, looking every 2 ms; fails the test after `limit`. A wait
/// on a condition, not a fixed sleep.
pub async fn wait_some<T>(what: &str, limit: Duration, mut cond: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + limit;
    let mut look = tokio::time::interval(Duration::from_millis(2));
    loop {
        if let Some(v) = cond() {
            return v;
        }
        assert!(Instant::now() < end, "waited {limit:?} for {what}");
        look.tick().await;
    }
}

/// Waits until `cond` holds (see [`wait_some`]).
pub async fn wait_for(what: &str, limit: Duration, mut cond: impl FnMut() -> bool) {
    wait_some(what, limit, || cond().then_some(())).await
}
