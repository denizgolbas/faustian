//! `faustian-hubd-stub`: a **test-only stand-in** for faustiand, for `faustian-hub-client`'s
//! integration test, until the hub's wire layer and ops exist (zzweap, 2mwct1; the alpha hub is
//! the Node SEA one). Built only with the feature `test-hub-stub`; never shipped. It must not grow
//! into a second hub: the test runs against the real faustiand with `FAUSTIAN_TEST_HUBD`.
//!
//! **Real:** the life cycle is faustian-hub-life's (`Hub::begin`: the lock, `hub.json`
//! starting → ready → stopping, the crash journal, the stale-socket rule; `remote/hub.log`), the
//! address is `faustian_link::discover`'s, the cookie is written fresh at each start and checked
//! with `faustian_link::auth`, and the codec is faustian-link's over `faustian-proto`.
//!
//! **Stand-in:** NDJSON only, and these ops (shapes from faustian-proto's generated types):
//! - `hub.status` → `{protocol, pid, epoch, connections, resumes, resets}`
//! - `hub.stop` → answers, then stops cleanly (`hub.json` `stopping`)
//! - `chat.subscribe {chat, since?: {epoch, seq}}` → `{chat, epoch, seq, sub, items: []}`, then
//!   the deltas after `since` from the chat's ring; `reset: true` when the epoch differs or `since`
//!   left the ring. Every chat name exists (it is made on first use).
//! - `chat.unsubscribe {sub}`
//! - `test.emit {chat, n?, text?}` → `n` deltas (`chat.delta`, `seq` + 1 each); answers
//!   `{seq, live}`, `live` = deltas handed to subscribers.
//! - `test.drop {client?}` → closes that connection (the welcome's `client`; default the caller's).
//!
//! The epoch is the start time in ms, so a restarted hub has a new one and cannot replay.
//!
//! Flags: `--idle-ms N` (exit when no connection for N ms; default 60000), `--ring N` (deltas kept
//! per chat; default 1000), `--fail-start` (print a line on stderr and exit 1 before anything),
//! `--fail-start-file PATH` (the same while PATH exists), `--never-ready` (listen, but never
//! write `ready`), `--mute` (accept connections but never send a welcome: a hung hub),
//! `--exit-0-once PATH` (when PATH does not exist: make it, say "already running" and exit 0,
//! as a process that lost the lock does), `--linger-ms N` (after closing the listener, wait N ms before `hub.json` says `stopping`: the
//! window a real hub spends flushing; `hub.log` says `closed` when it opens).

use faustian_hub_life::{Begin, Hub, HubInfo, Root, SystemClock};
use faustian_link::auth;
use faustian_link::codec::{Incoming, MsgReader, MsgWriter};
use faustian_link::discover::Address;
use faustian_link::transport::BoxIo;
use faustian_proto::generated::ops::{
    ChatSubscribeArgs, ChatUnsubscribeArgs, ChatUnsubscribeData, HubStatusData,
};
use faustian_proto::generated::types::{ChatDelta, ChatPage, DeltaOp, DeltaText};
use faustian_proto::{Bye, CallResult, ErrorCode, Event, Framing, Msg, Welcome};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::{mpsc, watch};

struct Flags {
    idle: Duration,
    ring: usize,
    fail_start: bool,
    fail_start_file: Option<std::path::PathBuf>,
    exit_0_once: Option<std::path::PathBuf>,
    never_ready: bool,
    mute: bool,
    linger: Duration,
}

fn flags() -> Result<Flags, String> {
    let mut f = Flags {
        idle: Duration::from_secs(60),
        ring: 1000,
        fail_start: false,
        fail_start_file: None,
        exit_0_once: None,
        never_ready: false,
        mute: false,
        linger: Duration::ZERO,
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut num = |name: &str| -> Result<u64, String> {
            it.next()
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| format!("{name} needs a number"))
        };
        match a.as_str() {
            "--idle-ms" => f.idle = Duration::from_millis(num("--idle-ms")?),
            "--ring" => f.ring = num("--ring")?.max(1) as usize,
            "--fail-start" => f.fail_start = true,
            "--never-ready" => f.never_ready = true,
            "--mute" => f.mute = true,
            "--linger-ms" => f.linger = Duration::from_millis(num("--linger-ms")?),
            "--exit-0-once" => {
                f.exit_0_once = Some(it.next().ok_or("--exit-0-once needs a path")?.into())
            }
            "--fail-start-file" => {
                f.fail_start_file = Some(it.next().ok_or("--fail-start-file needs a path")?.into())
            }
            "--detach" => {} // plan/05 §2.3's flag: the starter already detached us
            other => return Err(format!("unknown flag {other}")),
        }
    }
    Ok(f)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn main() -> ExitCode {
    let f = match flags() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("faustian-hubd-stub: {e}");
            return ExitCode::from(2);
        }
    };
    if f.fail_start || f.fail_start_file.as_ref().is_some_and(|p| p.exists()) {
        eprintln!("faustian-hubd-stub: planted start failure (--fail-start)");
        return ExitCode::from(1);
    }
    if let Some(p) = &f.exit_0_once
        && std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(p)
            .is_ok()
    {
        eprintln!("faustian-hubd-stub: already running (planted: --exit-0-once)");
        return ExitCode::SUCCESS;
    }
    let Some(root) = Root::from_env() else {
        eprintln!("faustian-hubd-stub: no data root (FAUSTIAN_HOME or a home folder)");
        return ExitCode::from(2);
    };
    let info = HubInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        build: "stub".into(),
    };
    let mut hub = match Hub::begin(&root, &info, &SystemClock) {
        Ok(Begin::Owner(h)) => h,
        Ok(Begin::AlreadyRunning { pid, state }) => {
            eprintln!("faustian-hubd-stub: already running (pid {pid:?}, {state:?})");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("faustian-hubd-stub: cannot start: {e}");
            return ExitCode::from(1);
        }
    };
    let log = Arc::new(Mutex::new(hub.open_log().ok()));
    let say = {
        let log = log.clone();
        move |what: &str, data: Option<Value>| {
            if let Some(l) = log.lock().unwrap().as_mut() {
                let _ = l.event(now_ms(), what, data.as_ref());
                let _ = l.flush();
            }
        }
    };
    say("start", Some(json!({"pid": std::process::id()})));
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("faustian-hubd-stub: {e}");
            return ExitCode::from(1);
        }
    };
    let why = rt.block_on(async {
        let cookie = auth::write_cookie(&root.data_root().cookie())?;
        let listener = Listener::bind(&root.address())?;
        if !f.never_ready {
            hub.ready()?;
        }
        say("ready", None);
        Ok::<_, io::Error>(serve(listener, cookie, &f).await)
    });
    rt.shutdown_timeout(Duration::from_millis(500));
    if why.is_ok() {
        // The listener is closed; `hub.json` still says `ready` and the lock is held.
        say("closed", None);
        std::thread::sleep(f.linger);
    }
    match why {
        Ok(why) => {
            say("stop", Some(json!({"why": why})));
            match hub.stop() {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("faustian-hubd-stub: stopping: {e}");
                    ExitCode::from(1)
                }
            }
        }
        Err(e) => {
            say("failed", Some(json!({"error": e.to_string()})));
            eprintln!("faustian-hubd-stub: {e}");
            ExitCode::from(1)
        }
    }
}

// ---------------------------------------------------------------- listening

enum Listener {
    #[cfg(unix)]
    Unix(tokio::net::UnixListener),
    #[cfg(windows)]
    Pipe {
        name: String,
        next: tokio::net::windows::named_pipe::NamedPipeServer,
    },
}

impl Listener {
    fn bind(address: &Address) -> io::Result<Listener> {
        match address {
            #[cfg(unix)]
            Address::Socket(p) => Ok(Listener::Unix(tokio::net::UnixListener::bind(p)?)),
            #[cfg(windows)]
            Address::Pipe(name) => {
                use tokio::net::windows::named_pipe::ServerOptions;
                // First instance: a pipe of this name made by anyone else fails the start.
                let next = ServerOptions::new()
                    .first_pipe_instance(true)
                    .reject_remote_clients(true)
                    .create(name)?;
                Ok(Listener::Pipe {
                    name: name.clone(),
                    next,
                })
            }
            #[allow(unreachable_patterns)]
            other => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("cannot listen at {other:?} on this OS"),
            )),
        }
    }

    async fn accept(&mut self) -> io::Result<BoxIo> {
        match self {
            #[cfg(unix)]
            Listener::Unix(l) => Ok(Box::new(l.accept().await?.0)),
            #[cfg(windows)]
            Listener::Pipe { name, next } => {
                use tokio::net::windows::named_pipe::ServerOptions;
                next.connect().await?;
                let fresh = ServerOptions::new()
                    .reject_remote_clients(true)
                    .create(&*name)?;
                Ok(Box::new(std::mem::replace(next, fresh)))
            }
        }
    }
}

// ---------------------------------------------------------------- state

struct Chat {
    seq: u64,
    ring: VecDeque<(u64, Map<String, Value>)>,
}

#[allow(clippy::large_enum_variant)] // one per message in flight; boxing buys nothing here
enum Out {
    Msg(Msg),
    Close,
}

struct Conn {
    client: String,
    out: mpsc::UnboundedSender<Out>,
    subs: HashMap<String, String>, // sub → chat
}

struct State {
    epoch: u64,
    ring: usize,
    chats: HashMap<String, Chat>,
    conns: HashMap<u64, Conn>,
    next_conn: u64,
    next_sub: u64,
    resumes: u64,
    resets: u64,
    last_seen: tokio::time::Instant,
    /// `--mute`: no welcome, ever.
    mute: bool,
}

type Shared = Arc<Mutex<State>>;

async fn serve(mut listener: Listener, cookie: Vec<u8>, f: &Flags) -> &'static str {
    let st: Shared = Arc::new(Mutex::new(State {
        epoch: now_ms(),
        ring: f.ring,
        chats: HashMap::new(),
        conns: HashMap::new(),
        next_conn: 0,
        next_sub: 0,
        resumes: 0,
        resets: 0,
        last_seen: tokio::time::Instant::now(),
        mute: f.mute,
    }));
    let cookie = Arc::new(cookie);
    let (stop_tx, mut stop_rx) = watch::channel(false);
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    let why = loop {
        tokio::select! {
            a = listener.accept() => match a {
                Ok(io) => {
                    let (st, cookie, stop) = (st.clone(), cookie.clone(), stop_tx.clone());
                    tokio::spawn(async move { conn(io, st, cookie, stop).await });
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
            },
            _ = stop_rx.changed() => break "hub.stop",
            _ = tick.tick() => {
                let mut s = st.lock().unwrap();
                if !s.conns.is_empty() {
                    s.last_seen = tokio::time::Instant::now();
                } else if s.last_seen.elapsed() >= f.idle {
                    break "idle";
                }
            }
            _ = terminated() => break "signal",
        }
    };
    // Close every connection; the hub's process ends right after.
    for c in st.lock().unwrap().conns.values() {
        let _ = c.out.send(Out::Close);
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    why
}

#[cfg(unix)]
async fn terminated() {
    use tokio::signal::unix::{SignalKind, signal};
    match (
        signal(SignalKind::terminate()),
        signal(SignalKind::interrupt()),
    ) {
        (Ok(mut t), Ok(mut i)) => {
            tokio::select! { _ = t.recv() => {}, _ = i.recv() => {} }
        }
        _ => std::future::pending().await,
    }
}

#[cfg(not(unix))]
async fn terminated() {
    std::future::pending::<()>().await
}

// ---------------------------------------------------------------- one connection

async fn conn(io: BoxIo, st: Shared, cookie: Arc<Vec<u8>>, stop: watch::Sender<bool>) {
    let (r, w) = tokio::io::split(io);
    let mut reader = MsgReader::new(r, Framing::Ndjson).with_cap(Some(64 * 1024));
    let mut writer = MsgWriter::new(w, Framing::Ndjson);
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Out>();
    let id = {
        let mut s = st.lock().unwrap();
        s.next_conn += 1;
        let id = s.next_conn;
        s.conns.insert(
            id,
            Conn {
                client: format!("c{id}"),
                out: out_tx.clone(),
                subs: HashMap::new(),
            },
        );
        id
    };
    // Reading in its own task: MsgReader::next is not cancel-safe.
    let (in_tx, mut in_rx) = mpsc::unbounded_channel::<Msg>();
    let reading = tokio::spawn(async move {
        loop {
            match reader.next().await {
                Ok(Some(Incoming::Msg(m))) => {
                    let authed = matches!(m, Msg::Auth(_));
                    if in_tx.send(m).is_err() {
                        return;
                    }
                    if authed {
                        reader.lift_cap();
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => return,
            }
        }
    });
    let mut phase = Phase::Hello;
    loop {
        tokio::select! {
            m = in_rx.recv() => {
                let Some(m) = m else { break };
                match step(&mut phase, m, id, &st, &cookie, &stop, &out_tx) {
                    Ok(()) => {}
                    Err(()) => break,
                }
            }
            o = out_rx.recv() => match o {
                Some(Out::Msg(m)) => {
                    let bye = matches!(m, Msg::Bye(_));
                    if writer.send(&m).await.is_err() || bye {
                        break;
                    }
                }
                Some(Out::Close) | None => break,
            },
        }
    }
    let _ = writer.shutdown().await;
    reading.abort();
    st.lock().unwrap().conns.remove(&id);
}

enum Phase {
    Hello,
    Auth { nonce: String, name: String },
    Open,
}

fn step(
    phase: &mut Phase,
    m: Msg,
    id: u64,
    st: &Shared,
    cookie: &[u8],
    stop: &watch::Sender<bool>,
    out: &mpsc::UnboundedSender<Out>,
) -> Result<(), ()> {
    let send = |m: Msg| {
        let _ = out.send(Out::Msg(m));
    };
    match std::mem::replace(phase, Phase::Open) {
        Phase::Hello => {
            let Msg::Hello(h) = m else {
                return Err(());
            };
            if st.lock().unwrap().mute {
                *phase = Phase::Hello;
                return Ok(());
            }
            let nonce = auth::new_nonce().map_err(|_| ())?;
            send(Msg::Welcome(Welcome {
                protocol: faustian_proto::PROTOCOL as u64,
                features: vec!["page".into()],
                client: format!("c{id}"),
                window: None,
                built: None,
                hub: None,
                grants: None,
                limits: None,
                schema: None,
                resume: None,
                nonce: Some(nonce.clone()),
            }));
            *phase = Phase::Auth {
                nonce,
                name: h.client.map(|c| c.name).unwrap_or_default(),
            };
        }
        Phase::Auth { nonce, name } => {
            let ok = matches!(&m, Msg::Auth(a) if auth::verify(cookie, &nonce, &name, &a.mac));
            if !ok {
                send(Msg::Bye(Bye {
                    code: ErrorCode::Unauthenticated,
                    error: Some("unauthenticated: the local cookie did not match".into()),
                }));
            }
        }
        Phase::Open => {
            if let Msg::Call(c) = m {
                on_call(st, id, c.id, &c.op, c.args.unwrap_or_default(), stop);
            }
        }
    }
    Ok(())
}

fn result(id: u64, r: Result<Value, (ErrorCode, String)>) -> Msg {
    match r {
        Ok(data) => Msg::Result(CallResult {
            id,
            ok: true,
            data: Some(data),
            error: None,
            code: None,
            retry_after_ms: None,
            detail: None,
        }),
        Err((code, error)) => Msg::Result(CallResult {
            id,
            ok: false,
            data: None,
            error: Some(error),
            code: Some(code),
            retry_after_ms: None,
            detail: None,
        }),
    }
}

/// A generated type as JSON (they always serialise).
fn wire<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).expect("generated types serialise")
}

fn delta(sub: &str, seq: u64, fields: &Map<String, Value>) -> Msg {
    Msg::Event(Event {
        event: "chat.delta".into(),
        sub: Some(sub.to_string()),
        seq: Some(seq),
        data: fields.clone(),
    })
}

fn on_call(
    st: &Shared,
    conn: u64,
    id: u64,
    op: &str,
    args: Map<String, Value>,
    stop: &watch::Sender<bool>,
) {
    let mut s = st.lock().unwrap();
    // Dropped by `test.drop` while this call was on its way: nothing more is answered.
    let Some(out) = s.conns.get(&conn).map(|c| c.out.clone()) else {
        return;
    };
    let reply = |r| {
        let _ = out.send(Out::Msg(result(id, r)));
    };
    let str_arg = |k: &str| args.get(k).and_then(Value::as_str).map(str::to_string);
    match op {
        "hub.status" => {
            // faustian-proto's HubStatusData, plus the stand-in's own counters (a real hub need
            // not have them; the test reads them only when present).
            let mut v = wire(&HubStatusData {
                protocol: faustian_proto::PROTOCOL as u64,
                phone: None,
                phones: None,
                windows: None,
                jobs: None,
                version: Some(env!("CARGO_PKG_VERSION").into()),
                pid: Some(std::process::id() as u64),
                state: Some("ready".into()),
            });
            v["epoch"] = json!(s.epoch);
            v["connections"] = json!(s.conns.len());
            v["resumes"] = json!(s.resumes);
            v["resets"] = json!(s.resets);
            reply(Ok(v))
        }
        "hub.stop" => {
            reply(Ok(json!({"stopping": true})));
            drop(s);
            // Give the answer a moment to leave before the connections close.
            let stop = stop.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(50)).await;
                let _ = stop.send(true);
            });
        }
        "chat.subscribe" => {
            let a: ChatSubscribeArgs = match serde_json::from_value(Value::Object(args)) {
                Ok(a) => a,
                Err(e) => return reply(Err((ErrorCode::BadArgs, format!("chat.subscribe: {e}")))),
            };
            let chat = a.chat;
            let since = a.since.map(|s| (s.epoch, s.seq));
            s.next_sub += 1;
            let sub = format!("s{}", s.next_sub);
            let (epoch, ring) = (s.epoch, s.ring);
            let c = s.chats.entry(chat.clone()).or_insert_with(|| Chat {
                seq: 0,
                ring: VecDeque::with_capacity(ring.min(1024)),
            });
            let first_kept = c.ring.front().map_or(c.seq + 1, |(n, _)| *n);
            let replay: Option<Vec<(u64, Map<String, Value>)>> = match since {
                Some((e, n)) if e == epoch && n + 1 >= first_kept && n <= c.seq => {
                    Some(c.ring.iter().filter(|(k, _)| *k > n).cloned().collect())
                }
                _ => None,
            };
            // The stand-in keeps no items: an empty page (first = total = seq).
            let mut page = ChatPage {
                chat: chat.clone(),
                epoch,
                seq: c.seq,
                total: c.seq,
                first: c.seq,
                items: Vec::new(),
                next_before: None,
                meta: None,
                open_cards: None,
                form: None,
                sub: Some(sub.clone()),
                reset: None,
            };
            match (&since, &replay) {
                (Some(_), None) => {
                    page.reset = Some(true);
                    s.resets += 1;
                }
                (Some(_), Some(_)) => s.resumes += 1,
                _ => {}
            }
            if let Some(c) = s.conns.get_mut(&conn) {
                c.subs.insert(sub.clone(), chat);
            }
            reply(Ok(wire(&page)));
            for (n, fields) in replay.unwrap_or_default() {
                let _ = out.send(Out::Msg(delta(&sub, n, &fields)));
            }
        }
        "chat.unsubscribe" => {
            let a: ChatUnsubscribeArgs = match serde_json::from_value(Value::Object(args)) {
                Ok(a) => a,
                Err(e) => {
                    return reply(Err((ErrorCode::BadArgs, format!("chat.unsubscribe: {e}"))));
                }
            };
            if let Some(c) = s.conns.get_mut(&conn) {
                c.subs.remove(&a.sub);
            }
            reply(Ok(wire(&ChatUnsubscribeData { sub: a.sub })));
        }
        "test.emit" => {
            let Some(chat) = str_arg("chat") else {
                return reply(Err((ErrorCode::BadArgs, "test.emit needs chat".into())));
            };
            let n = args.get("n").and_then(Value::as_u64).unwrap_or(1);
            let text = str_arg("text").unwrap_or_else(|| "delta".into());
            let (epoch, ring) = (s.epoch, s.ring);
            let mut live = 0u64;
            let mut last = 0;
            for _ in 0..n {
                let c = s.chats.entry(chat.clone()).or_insert_with(|| Chat {
                    seq: 0,
                    ring: VecDeque::new(),
                });
                c.seq += 1;
                let seq = c.seq;
                let Value::Object(fields) = wire(&ChatDelta {
                    chat: chat.clone(),
                    epoch,
                    total: seq,
                    ops: vec![DeltaOp::Text(DeltaText {
                        n: 0,
                        field: "text".into(),
                        at: 0,
                        add: format!("{text} {seq}"),
                    })],
                    meta: None,
                }) else {
                    unreachable!("a struct serialises to an object")
                };
                c.ring.push_back((seq, fields.clone()));
                while c.ring.len() > ring {
                    c.ring.pop_front();
                }
                last = seq;
                for k in s.conns.values() {
                    for (sub, ch) in &k.subs {
                        if *ch == chat && k.out.send(Out::Msg(delta(sub, seq, &fields))).is_ok() {
                            live += 1;
                        }
                    }
                }
            }
            reply(Ok(json!({"seq": last, "live": live})));
        }
        "test.drop" => {
            let client = str_arg("client").unwrap_or_else(|| format!("c{conn}"));
            let target = s
                .conns
                .iter()
                .find(|(_, c)| c.client == client)
                .map(|(k, _)| *k);
            match target {
                Some(k) => {
                    // Gone from the hub's view at once: its subscriptions get nothing more.
                    let c = s.conns.remove(&k).expect("present");
                    let _ = c.out.send(Out::Close);
                    if k != conn {
                        reply(Ok(json!({"dropped": true})));
                    }
                }
                None => reply(Ok(json!({"dropped": false}))),
            }
        }
        other => reply(Err((
            ErrorCode::UnknownOp,
            format!("unknown operation: {other}"),
        ))),
    }
}
