//! A scripted protocol 4 hub for the tests, on `faustian-proto`'s codecs: no Node hub has
//! subscriptions with `seq` yet (z5s6ps brings them to the hub), so seq resume is shown here.
//!
//! It serves one byte stream per connection (in-process over `tokio::io::duplex`, or a real Unix
//! socket / named pipe), detects NDJSON or framed, asks for the cookie when it has one, and knows:
//! `hub.status`, `echo`, `slow` (never answers), `test.bye {code}`, `chat.follow` /
//! `chat.unfollow` (v2 style, no seq), and `chat.subscribe {chat, since?}` / `chat.unsubscribe`
//! with a ring of deltas per chat (replayed from `since`, or `reset` when it cannot).

#![allow(dead_code)]

use faustian_link::transport::{BoxIo, Dial, DialFuture, Dialed};
use faustian_link::{LinkError, auth};
use faustian_proto::frame::{self, Frame, FrameDecoder};
use faustian_proto::{
    Bye, CallResult, ErrorCode, Event, Framing, Msg, NdjsonDecoder, Welcome, detect, ndjson,
};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, watch};

#[derive(Default)]
struct Chat {
    key: String,
    nickname: String,
    epoch: u64,
    seq: u64,
    /// (seq, event fields) kept for replay.
    ring: Vec<(u64, Map<String, Value>)>,
}

struct ConnState {
    out: mpsc::UnboundedSender<Msg>,
    subs: HashMap<String, String>, // sub id -> chat key
    follows: Vec<String>,
}

#[derive(Default)]
struct State {
    cookie: Option<Vec<u8>>,
    protocol: u64,
    chats: Vec<Chat>,
    conns: HashMap<u64, ConnState>,
    next_conn: u64,
    next_sub: u64,
    /// Every message received, as JSON, in order.
    log: Vec<Value>,
    /// Replay from `since.seq` (inclusive) instead of after it: a sloppy hub, to show duplicates
    /// are dropped.
    overlap: bool,
    /// Chat keys get this prefix (a restarted v2 hub gives windows new ids).
    key_prefix: String,
    /// The hub "is not running": dials fail.
    down: bool,
    dials: Vec<tokio::time::Instant>,
    /// Framed: a ping frame before the welcome (a hub may ping at any time).
    ping_first: bool,
    /// Never answers a hello (a hub stuck before its welcome).
    mute: bool,
}

/// The test hub. Clone to share.
#[derive(Clone)]
pub struct TestHub {
    st: Arc<Mutex<State>>,
    kill: watch::Sender<u64>,
}

impl TestHub {
    pub fn new() -> Self {
        let st = State {
            protocol: 4,
            key_prefix: "w1".into(),
            chats: vec![
                Chat {
                    key: "w1:c1".into(),
                    nickname: "Deli Recep".into(),
                    epoch: 1,
                    seq: 10,
                    ..Chat::default()
                },
                Chat {
                    key: "w1:c2".into(),
                    nickname: "Varyemez Temel".into(),
                    epoch: 1,
                    seq: 0,
                    ..Chat::default()
                },
            ],
            ..State::default()
        };
        TestHub {
            st: Arc::new(Mutex::new(st)),
            kill: watch::channel(0).0,
        }
    }

    pub fn with_cookie(self, cookie: Vec<u8>) -> Self {
        self.st.lock().unwrap().cookie = Some(cookie);
        self
    }

    pub fn with_protocol(self, p: u64) -> Self {
        self.st.lock().unwrap().protocol = p;
        self
    }

    pub fn mute(&self, on: bool) {
        self.st.lock().unwrap().mute = on;
    }

    pub fn ping_first(&self, on: bool) {
        self.st.lock().unwrap().ping_first = on;
    }

    /// The protocol the next welcomes carry.
    pub fn set_protocol(&self, p: u64) {
        self.st.lock().unwrap().protocol = p;
    }

    pub fn overlap(&self, on: bool) {
        self.st.lock().unwrap().overlap = on;
    }

    pub fn set_down(&self, down: bool) {
        self.st.lock().unwrap().down = down;
    }

    /// What it received, in order.
    pub fn log(&self) -> Vec<Value> {
        self.st.lock().unwrap().log.clone()
    }

    /// The calls of op `op` it received.
    pub fn calls(&self, op: &str) -> Vec<Value> {
        self.log()
            .into_iter()
            .filter(|m| m["t"] == "call" && m["op"] == op)
            .collect()
    }

    pub fn dial_times(&self) -> Vec<tokio::time::Instant> {
        self.st.lock().unwrap().dials.clone()
    }

    /// Connections served so far (on every transport).
    pub fn served(&self) -> u64 {
        self.st.lock().unwrap().next_conn
    }

    pub fn connections(&self) -> usize {
        self.st.lock().unwrap().conns.len()
    }

    /// Cuts every connection, as a crash or a network drop would.
    pub fn drop_all(&self) {
        self.kill.send_modify(|n| *n += 1);
    }

    /// The hub restarts: chat keys change (as v2's window ids do) and, with `forget`, the rings
    /// and epochs are gone.
    pub fn restart(&self, prefix: &str, forget: bool) {
        let mut st = self.st.lock().unwrap();
        st.key_prefix = prefix.to_string();
        for c in &mut st.chats {
            let local = c.key.split(':').nth(1).unwrap().to_string();
            c.key = format!("{prefix}:{local}");
            if forget {
                c.epoch += 1;
                c.ring.clear();
            }
        }
        drop(st);
        self.drop_all();
    }

    /// The ring of `nickname` loses everything (the client's `since` is older than the ring).
    pub fn forget_ring(&self, nickname: &str) {
        let mut st = self.st.lock().unwrap();
        let c = st
            .chats
            .iter_mut()
            .find(|c| c.nickname == nickname)
            .unwrap();
        c.ring.clear();
    }

    /// A change of the chat: a `chat.delta` (seq + 1) to its subscribers, and a `chat.update` to
    /// its followers. Returns the new seq.
    pub fn change(&self, nickname: &str, text: &str) -> u64 {
        let mut st = self.st.lock().unwrap();
        let ci = st
            .chats
            .iter()
            .position(|c| c.nickname == nickname)
            .unwrap();
        let (key, epoch, seq) = {
            let c = &mut st.chats[ci];
            c.seq += 1;
            let mut fields = Map::new();
            fields.insert("chat".into(), c.key.clone().into());
            fields.insert("epoch".into(), c.epoch.into());
            fields.insert("total".into(), c.seq.into());
            fields.insert(
                "ops".into(),
                json!([{ "op": "text", "n": 0, "field": "text", "at": 0, "add": text }]),
            );
            c.ring.push((c.seq, fields));
            (c.key.clone(), c.epoch, c.seq)
        };
        let _ = epoch;
        let fields = st.chats[ci].ring.last().unwrap().1.clone();
        for conn in st.conns.values() {
            for (sub, k) in &conn.subs {
                if *k == key {
                    let _ = conn.out.send(delta(sub, seq, &fields));
                }
            }
            if conn.follows.contains(&key) {
                let mut data = Map::new();
                data.insert("chat".into(), key.clone().into());
                data.insert("state".into(), "running".into());
                data.insert(
                    "items".into(),
                    json!([{ "at": seq, "kind": "agent", "text": text }]),
                );
                let _ = conn.out.send(Msg::Event(Event {
                    event: "chat.update".into(),
                    sub: None,
                    seq: None,
                    data,
                }));
            }
        }
        seq
    }

    /// The chat closes: `chat.gone` to its followers.
    pub fn gone(&self, nickname: &str) {
        let st = self.st.lock().unwrap();
        let key = st
            .chats
            .iter()
            .find(|c| c.nickname == nickname)
            .unwrap()
            .key
            .clone();
        for conn in st.conns.values() {
            if conn.follows.contains(&key) {
                let mut data = Map::new();
                data.insert("chat".into(), key.clone().into());
                let _ = conn.out.send(Msg::Event(Event {
                    event: "chat.gone".into(),
                    sub: None,
                    seq: None,
                    data,
                }));
            }
        }
    }

    /// An in-process dialer (`Target::Custom`).
    pub fn dialer(&self) -> Arc<dyn Dial> {
        Arc::new(self.clone())
    }

    /// Serves one connection until it ends or `drop_all`.
    pub async fn serve(&self, io: BoxIo) {
        let (mut r, mut w) = tokio::io::split(io);
        let mut kill = self.kill.subscribe();
        kill.mark_unchanged();
        let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Msg>();
        let id = {
            let mut st = self.st.lock().unwrap();
            st.next_conn += 1;
            let id = st.next_conn;
            st.conns.insert(
                id,
                ConnState {
                    out: out_tx.clone(),
                    subs: HashMap::new(),
                    follows: Vec::new(),
                },
            );
            id
        };
        let mut buf = Vec::new();
        let mut chunk = vec![0u8; 16 * 1024];
        let mut framing = None;
        let mut nd = NdjsonDecoder::new();
        let mut fr = FrameDecoder::new();
        let mut nonce: Option<String> = None;
        let mut authed = self.st.lock().unwrap().cookie.is_none();
        let mut name = String::new();
        let mut welcomed = false;
        'conn: loop {
            tokio::select! {
                _ = kill.changed() => break 'conn,
                m = out_rx.recv() => {
                    let Some(m) = m else { break 'conn };
                    let mut bytes = Vec::new();
                    if matches!(m, Msg::Unknown) {
                        frame::encode(&Frame::Ping(7), &mut bytes).unwrap();
                        if w.write_all(&bytes).await.is_err() { break 'conn; }
                        continue;
                    }
                    match framing.unwrap_or(Framing::Ndjson) {
                        Framing::Ndjson => ndjson::encode(&m, &mut bytes).unwrap(),
                        Framing::Framed => frame::encode_msg(&m, &mut bytes).unwrap(),
                    }
                    if w.write_all(&bytes).await.is_err() { break 'conn; }
                    let close = matches!(m, Msg::Bye(_));
                    if close { let _ = w.shutdown().await; break 'conn; }
                }
                n = r.read(&mut chunk) => {
                    let n = match n { Ok(0) | Err(_) => break 'conn, Ok(n) => n };
                    match framing {
                        None => {
                            buf.extend_from_slice(&chunk[..n]);
                            match detect(&buf) {
                                None => continue,
                                Some(Err(_)) => break 'conn,
                                Some(Ok(f)) => {
                                    framing = Some(f);
                                    match f { Framing::Ndjson => nd.push(&buf), Framing::Framed => fr.push(&buf) }
                                }
                            }
                        }
                        Some(Framing::Ndjson) => nd.push(&chunk[..n]),
                        Some(Framing::Framed) => fr.push(&chunk[..n]),
                    }
                    loop {
                        let msg = match framing.unwrap() {
                            Framing::Ndjson => match nd.next_msg() { None => break, Some(Ok(m)) => m, Some(Err(e)) if e.is_fatal() => break 'conn, Some(Err(_)) => continue },
                            Framing::Framed => match fr.next_frame() {
                                None => break,
                                Some(Ok(Frame::Msg(m))) => m,
                                Some(Ok(Frame::Pong(t))) => { self.st.lock().unwrap().log.push(json!({"t": "pong", "ts": t})); continue }
                                Some(Ok(_)) => continue,
                                Some(Err(e)) if e.is_fatal() => break 'conn,
                                Some(Err(_)) => continue,
                            },
                        };
                        self.st.lock().unwrap().log.push(serde_json::to_value(&msg).unwrap_or(Value::Null));
                        if !welcomed {
                            let Msg::Hello(h) = msg else { break 'conn };
                            name = h.client.map(|c| c.name).unwrap_or_default();
                            if !authed { nonce = Some(auth::new_nonce().unwrap()); }
                            let (protocol, ping_first, mute) = { let st = self.st.lock().unwrap(); (st.protocol, st.ping_first, st.mute) };
                            if mute { continue; }
                            if ping_first && framing == Some(Framing::Framed) {
                                let _ = out_tx.send(Msg::Unknown);
                            }
                            let _ = out_tx.send(Msg::Welcome(Welcome {
                                protocol, features: vec!["page".into()], client: format!("c{id}"), window: None, built: None, hub: None,
                                grants: None, limits: None, schema: None, resume: None, nonce: nonce.clone(),
                            }));
                            welcomed = true;
                            if framing == Some(Framing::Framed) {
                                // Msg::Unknown is never sent; here it stands for "a ping, after the welcome".
                                let _ = out_tx.send(Msg::Unknown);
                            }
                            continue;
                        }
                        if !authed {
                            let ok = matches!(&msg, Msg::Auth(a) if {
                                let st = self.st.lock().unwrap();
                                auth::verify(st.cookie.as_ref().unwrap(), nonce.as_ref().unwrap(), &name, &a.mac)
                            });
                            if !ok {
                                let _ = out_tx.send(Msg::Bye(Bye { code: ErrorCode::Unauthenticated, error: Some("unauthenticated: the local cookie did not match".into()) }));
                                continue;
                            }
                            authed = true;
                            continue;
                        }
                        if let Msg::Call(c) = msg {
                            self.on_call(id, c.id, &c.op, c.args.unwrap_or_default());
                        }
                    }
                }
            }
        }
        self.st.lock().unwrap().conns.remove(&id);
    }

    fn on_call(&self, conn: u64, id: u64, op: &str, args: Map<String, Value>) {
        let mut st = self.st.lock().unwrap();
        let out = st.conns[&conn].out.clone();
        let ok = |data: Value| {
            Msg::Result(CallResult {
                id,
                ok: true,
                data: Some(data),
                error: None,
                code: None,
                retry_after_ms: None,
                detail: None,
            })
        };
        let fail = |code: Option<ErrorCode>, error: String| {
            Msg::Result(CallResult {
                id,
                ok: false,
                data: None,
                error: Some(error),
                code,
                retry_after_ms: None,
                detail: None,
            })
        };
        let find = |st: &State, handle: &str| {
            st.chats.iter().position(|c| {
                c.key == handle
                    || c.nickname == handle
                    || c.nickname.ends_with(&format!(" {handle}"))
            })
        };
        let handle = args
            .get("chat")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let reply = match op {
            "hub.status" => ok(json!({ "protocol": st.protocol })),
            "echo" => ok(Value::Object(args)),
            "slow" => return,
            "test.bye" => {
                let code: ErrorCode =
                    serde_json::from_value(args.get("code").cloned().unwrap_or(json!("DRAINING")))
                        .unwrap();
                Msg::Bye(Bye {
                    code,
                    error: Some("bye from the test hub".into()),
                })
            }
            "chat.follow" => match find(&st, &handle) {
                // v2 says "no chat named …" with no code.
                None => fail(None, format!("no chat named {handle}")),
                Some(ci) => {
                    let (key, nick) = (st.chats[ci].key.clone(), st.chats[ci].nickname.clone());
                    let c = st.conns.get_mut(&conn).unwrap();
                    if !c.follows.contains(&key) {
                        c.follows.push(key.clone());
                    }
                    ok(json!({ "chat": key, "nickname": nick, "state": "idle" }))
                }
            },
            "chat.unfollow" => {
                st.conns
                    .get_mut(&conn)
                    .unwrap()
                    .follows
                    .retain(|k| *k != handle);
                ok(json!({ "chat": handle }))
            }
            "chat.subscribe" => match find(&st, &handle) {
                None => fail(Some(ErrorCode::NotFound), format!("no chat named {handle}")),
                Some(ci) => {
                    st.next_sub += 1;
                    let sub = format!("s{}", st.next_sub);
                    let overlap = st.overlap;
                    let c = &st.chats[ci];
                    let since = args
                        .get("since")
                        .and_then(|s| Some((s.get("epoch")?.as_u64()?, s.get("seq")?.as_u64()?)));
                    let first_kept = c.ring.first().map(|(s, _)| *s).unwrap_or(c.seq + 1);
                    let replay = match since {
                        Some((epoch, seq))
                            if epoch == c.epoch && seq + 1 >= first_kept && seq <= c.seq =>
                        {
                            let from = if overlap { seq } else { seq + 1 };
                            Some(
                                c.ring
                                    .iter()
                                    .filter(|(s, _)| *s >= from)
                                    .cloned()
                                    .collect::<Vec<_>>(),
                            )
                        }
                        _ => None,
                    };
                    let mut page = json!({ "chat": c.key, "epoch": c.epoch, "seq": c.seq, "total": c.seq, "first": c.seq, "items": [], "sub": sub });
                    if since.is_some() && replay.is_none() {
                        page["reset"] = json!(true);
                    }
                    let key = c.key.clone();
                    st.conns
                        .get_mut(&conn)
                        .unwrap()
                        .subs
                        .insert(sub.clone(), key);
                    let _ = out.send(ok(page));
                    for (s, fields) in replay.unwrap_or_default() {
                        let _ = out.send(delta(&sub, s, &fields));
                    }
                    return;
                }
            },
            "chat.unsubscribe" => {
                let sub = args
                    .get("sub")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                st.conns.get_mut(&conn).unwrap().subs.remove(&sub);
                ok(json!({ "sub": sub }))
            }
            _ => fail(
                Some(ErrorCode::UnknownOp),
                format!("unknown operation: {op}"),
            ),
        };
        let _ = out.send(reply);
    }
}

fn delta(sub: &str, seq: u64, fields: &Map<String, Value>) -> Msg {
    Msg::Event(Event {
        event: "chat.delta".into(),
        sub: Some(sub.to_string()),
        seq: Some(seq),
        data: fields.clone(),
    })
}

impl Dial for TestHub {
    fn dial(&self) -> DialFuture<'_> {
        Box::pin(async move {
            {
                let mut st = self.st.lock().unwrap();
                st.dials.push(tokio::time::Instant::now());
                if st.down {
                    return Err(LinkError::NotRunning("the test hub is down".into()));
                }
            }
            let (a, b) = tokio::io::duplex(64 * 1024);
            let hub = self.clone();
            tokio::spawn(async move { hub.serve(Box::new(b)).await });
            Ok(Dialed::plain(Box::new(a)))
        })
    }
}

/// Serves the test hub on a Unix socket until the task is dropped.
#[cfg(unix)]
pub fn listen_unix(hub: &TestHub, path: &std::path::Path) -> tokio::task::JoinHandle<()> {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let listener = tokio::net::UnixListener::bind(path).unwrap();
    let hub = hub.clone();
    tokio::spawn(async move {
        loop {
            let Ok((s, _)) = listener.accept().await else {
                return;
            };
            if hub.st.lock().unwrap().down {
                continue;
            }
            let hub = hub.clone();
            tokio::spawn(async move { hub.serve(Box::new(s)).await });
        }
    })
}

/// Serves the test hub on a named pipe until the task is dropped.
#[cfg(windows)]
pub fn listen_pipe(hub: &TestHub, name: &str) -> tokio::task::JoinHandle<()> {
    use tokio::net::windows::named_pipe::ServerOptions;
    let hub = hub.clone();
    let name = name.to_string();
    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(&name)
        .unwrap();
    tokio::spawn(async move {
        loop {
            if server.connect().await.is_err() {
                return;
            }
            let conn = server;
            server = ServerOptions::new().create(&name).unwrap();
            let hub = hub.clone();
            tokio::spawn(async move { hub.serve(Box::new(conn)).await });
        }
    })
}
