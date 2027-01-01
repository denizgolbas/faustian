//! One connection, end to end (plan/05-deep §3.1–3.3, §3.8): framing detection, `hello` →
//! `welcome` (→ `auth` when the hub has a cookie), then calls go to a [`Handler`] and everything
//! the hub sends goes through the connection's [`Outbox`] and one writer task.
//!
//! ```text
//! reader task                      Conn (any task)               writer task
//! ConnReader::next ─ call ─▶ Handler::call ─ conn.reply/send ─▶ Outbox (4 lanes, cap)
//!                                                               └─▶ pop highest lane, write piece
//! ```
//!
//! - A failed cookie, a first message other than `auth`, or a missing one closes with its own
//!   `bye UNAUTHENTICATED` (CLI word `unauthenticated`, exit 5; decided for s0dggk).
//! - A protocol below `MIN_PROTOCOL` and an unknown role get `bye PROTOCOL`.
//! - v2's `window` role gets `bye V3_OWNS` (plan/05-deep §2.6): v3's hub serves no windows, and
//!   a v2 window that meets it learns that this data is managed by Faustian 3.
//! - A line or frame over 16 MiB, or more than the pre-auth cap before the handshake is over:
//!   `bye TOO_LARGE`.
//! - Over the byte cap for the grace (30 s), or over the hard limit: closed, `TOO_SLOW`. The bye
//!   is written only when the writer is between two pieces (a bye inside a half-written frame would
//!   be garbage); a client that reads nothing gets no bye, only the close.
//! - `hub.metrics` is answered here ([`crate::metrics`]); every other op goes to the handler.
//! - The proven window ([`Conn::proven_ui`]): a `ui` connection whose `auth.ui` is right for the
//!   hub's window key ([`ServeOpts::ui_key`], [`auth::ui_verify`]), while no other proven one is
//!   open. One at a time: a second right proof is let in as an unproven `ui`, it does not take the
//!   first one's place. The place is free again the moment the proven connection stops reading
//!   (its writer's last 2 s do not hold it). A missing or wrong proof is let in as before, unproven,
//!   unless no proven window is open and the hub's verifier ([`ServeOpts::verifier`],
//!   [`crate::verify`]) takes its process as the app: it is then given a fresh key on its own
//!   connection (event `ui.key`, before any other message after the welcome) and is the proven
//!   window. A role other than `ui` is never given a key. The place freed, the handler hears it
//!   ([`Handler::seat_freed`], ehv13x), so that a window let in unproven while it was taken can
//!   come again; hearing it seats no one.
//! - Where the connection's process is in the hub's process tree ([`Conn::origin`], o29j8t): the
//!   user's, an agent's (and which chat's), or not known. The handler says it once, in
//!   [`Handler::opened`] ([`Conn::set_origin`]), from the process the system named at accept,
//!   never from what the hello says. `hub.metrics` shows it (`origin`, `agentOf`).

use crate::encode::Encoder;
use crate::lanes::{self, Lane, Outbox, Refused};
use crate::listen::Listener;
use crate::metrics::{ClosedConn, Registry};
use crate::reader::{ConnReader, Incoming, ReadEnd};
use faustian_hub_life::{Clock, SystemClock};
use faustian_link::auth;
use faustian_link::transport::BoxIo;
use faustian_proto::{
    Bye, Call, CallResult, CodecError, ErrorCode, Framing, Hello, HubInfo, Limits, Msg, Role,
    Welcome, negotiate,
};
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncWrite, AsyncWriteExt, WriteHalf};
use tokio::sync::{Notify, watch};

/// What the hub tells clients, and how it treats them.
#[derive(Clone)]
pub struct ServeOpts {
    pub hub: HubInfo,
    /// `welcome.features`.
    pub features: Vec<String>,
    /// `welcome.schema` (`faustian_proto::SCHEMA_HASH`); `None` sends none (a v2 hub's welcome).
    pub schema: Option<String>,
    /// The highest protocol this hub speaks (`PROTOCOL`; a test stands in for a v2 hub with 3).
    pub protocol: u32,
    /// v2's `welcome.window` (only a test's v2 hub sets it).
    pub window: Option<String>,
    /// `welcome.built` (ms).
    pub built: Option<f64>,
    /// The local cookie: when set, every welcome carries a nonce and the client must answer.
    pub cookie: Option<Vec<u8>>,
    /// The window's key, as the app that started this hub gave it on stdin: a `ui` connection
    /// that proves it is the proven window. Needs `cookie` (the proof answers its nonce).
    pub ui_key: Option<auth::UiKey>,
    /// Who may be given a fresh key ([`crate::verify`]): `None` gives none (a hub with test
    /// ops, a test hub).
    pub verifier: Option<Arc<dyn crate::verify::Verifier>>,
    /// The outbound byte cap of a role (plan/05-deep §3.8.1 rule 1).
    pub cap: fn(Role) -> usize,
    /// How long a client may stay over its cap (30 s).
    pub grace: Duration,
    /// How often the writer looks at the cap while it waits.
    pub tick: Duration,
    pub chunk_bytes: usize,
    pub pre_auth_cap: usize,
    /// How long a client has for `hello` (and `auth`).
    pub handshake_timeout: Duration,
    pub clock: Arc<dyn Clock>,
}

impl ServeOpts {
    pub fn new(hub: HubInfo) -> Self {
        ServeOpts {
            hub,
            features: Vec::new(),
            schema: Some(faustian_proto::SCHEMA_HASH.to_string()),
            protocol: faustian_proto::PROTOCOL,
            window: None,
            built: None,
            cookie: None,
            ui_key: None,
            verifier: None,
            cap: lanes::cap_for,
            grace: lanes::GRACE,
            tick: Duration::from_millis(250),
            chunk_bytes: faustian_proto::wire::CHUNK_BYTES,
            pre_auth_cap: crate::reader::PRE_AUTH_CAP,
            handshake_timeout: Duration::from_secs(10),
            clock: Arc::new(SystemClock),
        }
    }
}

/// An error a handler answers a call with.
#[derive(Debug, Clone, PartialEq)]
pub struct HubError {
    pub code: ErrorCode,
    pub message: String,
    pub detail: Option<Map<String, Value>>,
}

impl HubError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        HubError {
            code,
            message: message.into(),
            detail: None,
        }
    }
}

/// The ops behind the wire.
pub trait Handler: Send + Sync + 'static {
    /// A call arrived. Answer with [`Conn::reply`], now or later (spawn for slow work: this runs
    /// on the connection's reader task).
    fn call(&self, conn: &Conn, call: Call);
    /// A connection was let in: its hello was taken and, when the hub has a cookie, its answer
    /// to the cookie's nonce was right. Before its first call.
    fn opened(&self, _conn: &Conn) {}
    /// The connection ended.
    fn closed(&self, _conn: &Conn) {}
    /// The proven window's place is free again (ehv13x): its connection stopped reading. Said
    /// once, at that moment, before its writer's last wait and [`Handler::closed`]. Hearing it
    /// is not being seated: a window that comes next is seated as any is (its proof, or the
    /// verifier), and only while the place is still free.
    fn seat_freed(&self) {}
}

/// A handler that knows no op: every call is `UNKNOWN_OP`.
pub struct NoOps;

impl Handler for NoOps {
    fn call(&self, conn: &Conn, call: Call) {
        conn.reply(
            call.id,
            Err(HubError::new(
                ErrorCode::UnknownOp,
                format!("unknown operation: {}", call.op),
            )),
        );
    }
}

/// Why a send was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum SendError {
    /// The connection is closed (or closing) with this code.
    Closed(ErrorCode),
    /// The message alone is larger than the client's byte cap; nothing was sent and the
    /// connection stays up.
    TooLarge {
        bytes: usize,
        cap: usize,
    },
    Codec(CodecError),
}

pub(crate) struct ConnShared {
    pub(crate) id: u64,
    pub(crate) role: Role,
    pub(crate) name: String,
    pub(crate) version: Option<String>,
    /// `hello.token`: a secret, never in a log, the metrics or an error.
    token: Option<String>,
    pub(crate) framing: Framing,
    pub(crate) protocol: u32,
    pub(crate) started: std::time::Instant,
    pub(crate) enc: Encoder,
    pub(crate) outbox: Mutex<Outbox>,
    wake: Notify,
    /// Told each time the writer has written a piece, and when it ends ([`Conn::sent`]).
    sent: Notify,
    stop: watch::Sender<bool>,
    pub(crate) bytes_in: AtomicU64,
    pub(crate) msgs_in: AtomicU64,
    pub(crate) dropped_in: AtomicU64,
    pub(crate) bytes_out: AtomicU64,
    pub(crate) pieces_out: AtomicU64,
    pub(crate) msgs_out: AtomicU64,
    pub(crate) chunked_out: AtomicU64,
    /// Why it closed, when the hub closed it.
    pub(crate) reason: Mutex<Option<ErrorCode>>,
    /// The proven window ([`Conn::proven_ui`]); set before [`Handler::opened`], never after.
    pub(crate) proven_ui: AtomicBool,
    /// The client's process, as the system named it at accept ([`Conn::peer`]).
    peer: Option<crate::verify::Peer>,
    /// Where that process is in the hub's process tree ([`Conn::origin`]); said once.
    pub(crate) origin: OnceLock<Origin>,
    clock: Arc<dyn Clock>,
}

/// Where a connection's process is in the hub's process tree (o29j8t, plan/13 decision 3), as
/// the hub found it from the process the system named, not from the hello.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// Not in any agent's tree: the user's terminal (the hub's own included), the app, the
    /// hub's own helpers.
    User,
    /// In the tree of an agent the hub started: the chat it works for, or none (an agent the
    /// hub starts for no chat, as a sign-in renewal's).
    Agent { chat: Option<String> },
    /// The hub could not tell (no process named, or it could not be read).
    Unknown,
}

impl Origin {
    /// The word `hub.metrics` says (`origin`).
    pub fn as_str(&self) -> &'static str {
        match self {
            Origin::User => "user",
            Origin::Agent { .. } => "agent",
            Origin::Unknown => "unknown",
        }
    }

    /// The chat of the agent whose tree it is in (`agentOf`).
    pub fn chat(&self) -> Option<&str> {
        match self {
            Origin::Agent { chat } => chat.as_deref(),
            _ => None,
        }
    }
}

/// A connection, as the handler and the rest of the hub see it. Cheap to clone.
#[derive(Clone)]
pub struct Conn(pub(crate) Arc<ConnShared>);

impl Conn {
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// `c<id>`: `welcome.client`.
    pub fn label(&self) -> String {
        format!("c{}", self.0.id)
    }

    pub fn role(&self) -> Role {
        self.0.role
    }

    /// Whether this is the proven window: role `ui`, its `auth.ui` right for the hub's key, and
    /// no other proven one open when it came (see the module docs).
    pub fn proven_ui(&self) -> bool {
        self.0.proven_ui.load(Ordering::Relaxed)
    }

    /// The client's process id, as the system said it when the connection was accepted (not
    /// what the client says): `None` when the system did not say, or for a connection served
    /// with [`Server::serve_io`].
    pub fn peer_pid(&self) -> Option<u32> {
        self.0.peer.map(|p| p.pid)
    }

    /// The client's process as the system named it at accept: its pid, and on macOS its audit
    /// token. `None` as for [`Conn::peer_pid`].
    pub fn peer(&self) -> Option<crate::verify::Peer> {
        self.0.peer
    }

    /// Where its process is in the hub's process tree, once the handler said it
    /// ([`Conn::set_origin`]); `None` before, or when the handler never says it.
    pub fn origin(&self) -> Option<&Origin> {
        self.0.origin.get()
    }

    /// Says [`Conn::origin`]: once, in [`Handler::opened`]; a second time changes nothing.
    pub fn set_origin(&self, origin: Origin) {
        let _ = self.0.origin.set(origin);
    }

    /// `hello.client.name`.
    pub fn name(&self) -> &str {
        &self.0.name
    }

    /// `hello.token` (an outside client's `FAUSTIAN_TOKEN`, say), when it gave one: a secret,
    /// for the hub to check and never to show.
    pub fn token(&self) -> Option<&str> {
        self.0.token.as_deref()
    }

    pub fn protocol(&self) -> u32 {
        self.0.protocol
    }

    pub fn framing(&self) -> Framing {
        self.0.framing
    }

    /// Sends a message in the lane [`lanes::classify`] picks.
    pub fn send(&self, msg: &Msg) -> Result<(), SendError> {
        self.send_lane(None, msg)
    }

    /// Sends a message in a given lane.
    pub fn send_in(&self, lane: Lane, msg: &Msg) -> Result<(), SendError> {
        self.send_lane(Some(lane), msg)
    }

    fn send_lane(&self, lane: Option<Lane>, msg: &Msg) -> Result<(), SendError> {
        let enc = self.0.enc.encode(msg).map_err(SendError::Codec)?;
        let lane = lane.unwrap_or_else(|| lanes::classify(msg, enc.json_len));
        let chunked = enc.chunked;
        self.push(lane, enc.pieces)?;
        self.0.msgs_out.fetch_add(1, Ordering::Relaxed);
        if chunked {
            self.0.chunked_out.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }

    /// Sends a binary frame (framed connections only), in `lane` (bulk for files and device
    /// frames, chat for terminal output).
    pub fn send_bin(
        &self,
        lane: Lane,
        header: Map<String, Value>,
        body: Vec<u8>,
    ) -> Result<(), SendError> {
        let piece = self
            .0
            .enc
            .encode_bin(header, body)
            .map_err(SendError::Codec)?;
        self.push(lane, vec![piece])?;
        self.0.msgs_out.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn push(&self, lane: Lane, pieces: Vec<Vec<u8>>) -> Result<(), SendError> {
        let now = self.0.clock.now();
        let r = self.0.outbox.lock().unwrap().push(lane, pieces, now);
        match r {
            Ok(()) => {
                self.0.wake.notify_one();
                Ok(())
            }
            Err(Refused::Closed(code)) => {
                if code == ErrorCode::TooSlow {
                    // Over the hard limit: the outbox has closed itself; end the connection.
                    self.0.set_reason(code);
                    let _ = self.0.stop.send(true);
                }
                Err(SendError::Closed(code))
            }
            Err(Refused::TooLarge { bytes, cap }) => Err(SendError::TooLarge { bytes, cap }),
        }
    }

    /// Answers call `id` in a given lane. An op whose answer opens a stream must answer in the
    /// lane of the stream's events (`chat.subscribe`: [`Lane::Chat`]): within a lane the order is
    /// kept, but a page over 64 KiB would otherwise be a body and be overtaken by the deltas sent
    /// after it.
    pub fn reply_in(&self, lane: Lane, id: u64, r: Result<Value, HubError>) {
        self.reply_lane(Some(lane), id, r)
    }

    /// Answers call `id`. A result that cannot be sent is answered `TOO_LARGE` instead, and the
    /// connection stays up: one larger than the client's byte cap, or one too large for a
    /// protocol 3 client (which gets no chunks).
    pub fn reply(&self, id: u64, r: Result<Value, HubError>) {
        self.reply_lane(None, id, r)
    }

    fn reply_lane(&self, lane: Option<Lane>, id: u64, r: Result<Value, HubError>) {
        let msg = Msg::Result(match r {
            Ok(data) => CallResult {
                id,
                ok: true,
                data: Some(data),
                error: None,
                code: None,
                retry_after_ms: None,
                detail: None,
            },
            Err(e) => error_result(id, e),
        });
        let why = match self.send_lane(lane, &msg) {
            Err(SendError::Codec(e)) => format!("the answer cannot be sent: {e}"),
            Err(SendError::TooLarge { bytes, cap }) => {
                format!("the answer is {bytes} bytes, over this client's limit of {cap} bytes")
            }
            _ => return,
        };
        let _ = self.send(&Msg::Result(error_result(
            id,
            HubError::new(ErrorCode::TooLarge, why),
        )));
    }

    /// Closes with a `bye`: what is queued is dropped, the bye is written, then the connection
    /// ends.
    pub fn close(&self, code: ErrorCode, error: impl Into<String>) {
        self.0.set_reason(code);
        let bye = Msg::Bye(Bye {
            code,
            error: Some(error.into()),
        });
        if let Ok(enc) = self.0.enc.encode(&bye) {
            let mut o = self.0.outbox.lock().unwrap();
            for p in enc.pieces {
                o.finish_with(p);
            }
        }
        self.0.wake.notify_one();
    }

    /// Ends the connection at once with no `bye`, as if the socket broke: what is queued is
    /// dropped. (For tests of a client's reconnect; a hub says why with [`Conn::close`].)
    pub fn abort(&self) {
        let _ = self.0.stop.send(true);
        self.0.wake.notify_one();
    }

    /// Queued and in-flight bytes.
    pub fn queued(&self) -> usize {
        self.0.outbox.lock().unwrap().total()
    }

    /// Whether the connection has ended (or is ending).
    pub fn is_closed(&self) -> bool {
        *self.0.stop.borrow()
    }

    /// Once the connection has ended (or is ending).
    pub async fn ended(&self) {
        let mut stop = self.0.stop.subscribe();
        let _ = stop.wait_for(|s| *s).await;
    }

    /// Once all that was queued is written to the system, or the connection has ended: an
    /// answer the hub must not lose as it goes ends there, not in its queue.
    pub async fn sent(&self) {
        loop {
            let told = self.0.sent.notified();
            tokio::pin!(told);
            told.as_mut().enable();
            if self.queued() == 0 || self.is_closed() {
                return;
            }
            told.await;
        }
    }
}

impl ConnShared {
    fn set_reason(&self, code: ErrorCode) {
        self.reason.lock().unwrap().get_or_insert(code);
    }
}

fn error_result(id: u64, e: HubError) -> CallResult {
    CallResult {
        id,
        ok: false,
        data: None,
        error: Some(e.message),
        code: Some(e.code),
        retry_after_ms: None,
        detail: e.detail,
    }
}

struct Inner {
    opts: ServeOpts,
    handler: Arc<dyn Handler>,
    registry: Registry,
    /// The id of the proven window's connection, while it reads.
    ui_seat: Mutex<Option<u64>>,
    /// The window's key now: [`ServeOpts::ui_key`] at first, then the last one given.
    ui_key: Mutex<Option<auth::UiKey>>,
    /// What the hub adds to `hub.metrics` ([`Server::note`]).
    notes: Mutex<Vec<(&'static str, Note)>>,
}

/// A value the hub keeps up to date and `hub.metrics` says as it is when asked
/// ([`Server::note`]).
pub type Note = Arc<Mutex<Value>>;

/// The wire side of a hub. Clone to share.
#[derive(Clone)]
pub struct Server(Arc<Inner>);

impl Server {
    pub fn new(opts: ServeOpts, handler: Arc<dyn Handler>) -> Self {
        let ui_key = opts.ui_key.clone();
        Server(Arc::new(Inner {
            opts,
            handler,
            registry: Registry::default(),
            ui_seat: Mutex::new(None),
            ui_key: Mutex::new(ui_key),
            notes: Mutex::new(Vec::new()),
        }))
    }

    pub fn opts(&self) -> &ServeOpts {
        &self.0.opts
    }

    /// Accepts until the listener fails; each connection runs on its own task.
    pub async fn serve(&self, mut listener: Listener) -> std::io::Result<()> {
        loop {
            let (io, peer) = listener.accept_peer().await?;
            let me = self.clone();
            tokio::spawn(async move { me.serve_io_peer(io, peer).await });
        }
    }

    /// The open connections.
    pub fn conns(&self) -> Vec<Conn> {
        self.0.registry.conns().into_iter().map(Conn).collect()
    }

    /// `hub.metrics`' data, with the hub's own notes beside the wire's ([`Server::note`]).
    pub fn metrics(&self) -> Value {
        let mut m = self.0.registry.snapshot(self.0.opts.clock.now());
        if let Some(o) = m.as_object_mut() {
            for (key, note) in self.0.notes.lock().unwrap().iter() {
                let v = note.lock().unwrap_or_else(|e| e.into_inner()).clone();
                o.insert((*key).into(), v);
            }
        }
        m
    }

    /// `hub.metrics` says `note` under `key` from now on, as it is each time it is asked: what
    /// the hub knows of itself that the wire does not (on Windows, whether the end of the
    /// session reaches it, `sessionEnd`).
    pub fn note(&self, key: &'static str, note: Note) {
        self.0.notes.lock().unwrap().push((key, note));
    }

    /// A `ui` connection whose cookie was right: the proven window when no other is open and
    /// either its proof is right for the hub's key, or its process is the app ([`verify`]); in
    /// that case it is given a fresh key first, on its own connection (event `ui.key`), and that
    /// is the hub's key from then on. The seat's lock is held across the verifier, so two windows
    /// coming at once cannot both be seated.
    fn seat_ui(&self, conn: &Conn, nonce: &str, proof: Option<&str>) {
        let mut seat = self.0.ui_seat.lock().unwrap();
        if seat.is_some() {
            return;
        }
        let mut key = self.0.ui_key.lock().unwrap();
        let proven = match (key.as_ref(), proof) {
            (Some(k), Some(p)) => auth::ui_verify(k, nonce, conn.name(), p),
            _ => false,
        };
        if !proven {
            let (Some(v), Some(peer)) = (&self.0.opts.verifier, conn.peer()) else {
                return;
            };
            if v.genuine_peer(&peer).is_err() {
                return;
            }
            let Ok(fresh) = auth::UiKey::new() else {
                return;
            };
            let mut data = Map::new();
            data.insert(
                "key".into(),
                Value::from(fresh.to_line().trim_end().to_string()),
            );
            let given = Msg::Event(faustian_proto::Event {
                event: "ui.key".into(),
                sub: None,
                seq: None,
                data,
            });
            if conn.send_in(Lane::Control, &given).is_err() {
                return;
            }
            *key = Some(fresh);
        }
        *seat = Some(conn.id());
        conn.0.proven_ui.store(true, Ordering::Relaxed);
    }

    /// Connections that ended, newest last (the last 64).
    pub fn closed(&self) -> Vec<ClosedConn> {
        self.0.registry.closed()
    }

    /// Serves one connection until it ends.
    pub async fn serve_io(&self, io: BoxIo) {
        self.serve_io_from(io, None).await
    }

    /// [`Server::serve_io`] for a client whose process id the listener knows.
    pub async fn serve_io_from(&self, io: BoxIo, peer_pid: Option<u32>) {
        self.serve_io_peer(io, peer_pid.map(crate::verify::Peer::pid))
            .await
    }

    /// [`Server::serve_io`] for a client whose process the listener named
    /// ([`Listener::accept_peer`]).
    pub async fn serve_io_peer(&self, io: BoxIo, peer: Option<crate::verify::Peer>) {
        let opts = &self.0.opts;
        let (r, mut w) = tokio::io::split(io);
        let mut reader = ConnReader::new(r).with_cap(Some(opts.pre_auth_cap));

        // hello
        let hello = match first_hello(&mut reader, opts.handshake_timeout).await {
            Ok(h) => h,
            Err(end) => {
                if let (Some(f), Some((code, why))) = (reader.framing(), end) {
                    bye_raw(&mut w, f, code, &why).await;
                }
                return;
            }
        };
        let framing = reader
            .framing()
            .expect("a hello was read, so the framing is known");
        let protocol = match negotiate(&hello) {
            Ok(p) if hello.role != Role::Window => p.min(opts.protocol),
            Ok(_) => {
                // What its user should do, in plain words (nothing of the data: no path, no account).
                let why = "This data is now managed by Faustian 3: close this window and open Faustian 3 instead.";
                return bye_raw(&mut w, framing, ErrorCode::V3Owns, why).await;
            }
            Err(code) => {
                let why = format!(
                    "protocol: hello speaks {} as role {:?}; this hub serves {}–{}",
                    hello.speaks(),
                    hello.role.as_str(),
                    faustian_proto::MIN_PROTOCOL,
                    opts.protocol
                );
                return bye_raw(&mut w, framing, code, &why).await;
            }
        };

        let (stop, mut stopped) = watch::channel(false);
        let client = hello.client.clone();
        let shared = Arc::new(ConnShared {
            id: self.0.registry.next_id(),
            role: hello.role,
            name: client.as_ref().map(|c| c.name.clone()).unwrap_or_default(),
            version: client.and_then(|c| c.version),
            token: hello.token.clone().filter(|t| !t.is_empty()),
            framing,
            protocol,
            started: opts.clock.now(),
            enc: Encoder::new(framing, protocol).with_chunk_bytes(opts.chunk_bytes),
            outbox: Mutex::new(Outbox::new((opts.cap)(hello.role), opts.grace)),
            wake: Notify::new(),
            sent: Notify::new(),
            stop,
            bytes_in: AtomicU64::new(reader.bytes_in()),
            msgs_in: AtomicU64::new(1),
            dropped_in: AtomicU64::new(0),
            bytes_out: AtomicU64::new(0),
            pieces_out: AtomicU64::new(0),
            msgs_out: AtomicU64::new(0),
            chunked_out: AtomicU64::new(0),
            reason: Mutex::new(None),
            proven_ui: AtomicBool::new(false),
            peer,
            origin: OnceLock::new(),
            clock: opts.clock.clone(),
        });
        let conn = Conn(shared.clone());
        self.0.registry.insert(shared.clone());
        let writer = tokio::spawn(write_loop(w, shared.clone(), opts.tick));

        // welcome (and auth)
        let nonce = opts
            .cookie
            .as_ref()
            .map(|_| auth::new_nonce().expect("random bytes"));
        let welcome = Msg::Welcome(Welcome {
            protocol: protocol as u64,
            features: opts.features.clone(),
            client: conn.label(),
            window: opts.window.clone(),
            built: opts.built,
            hub: Some(opts.hub.clone()),
            grants: None,
            limits: Some(Limits {
                max_frame: Some(faustian_proto::wire::MAX_FRAME as u64),
                max_inflight: None,
                default_window: None,
                max_subs: None,
            }),
            schema: opts.schema.clone(),
            resume: None,
            nonce: nonce.clone(),
        });
        let _ = conn.send_in(Lane::Control, &welcome);
        let mut authed = nonce.is_none();
        if !authed {
            let got = tokio::time::timeout(opts.handshake_timeout, reader.next()).await;
            let nonce = nonce.as_deref().expect("checked");
            let ok = match &got {
                Ok(Ok(Incoming::Msg(Msg::Auth(a)))) => auth::verify(
                    opts.cookie.as_deref().expect("a nonce means a cookie"),
                    nonce,
                    conn.name(),
                    &a.mac,
                ),
                _ => false,
            };
            if ok {
                authed = true;
                if conn.role() == Role::Ui {
                    let proof = match &got {
                        Ok(Ok(Incoming::Msg(Msg::Auth(a)))) => a.ui.as_deref(),
                        _ => None,
                    };
                    self.seat_ui(&conn, nonce, proof);
                }
                conn.0.msgs_in.fetch_add(1, Ordering::Relaxed);
            } else {
                conn.close(
                    ErrorCode::Unauthenticated,
                    "unauthenticated: the local cookie did not match",
                );
            }
        }

        if authed {
            reader.lift_cap();
            self.0.handler.opened(&conn);
            loop {
                let item = tokio::select! {
                    item = reader.next() => item,
                    _ = stopped.wait_for(|s| *s) => break,
                };
                conn.0.bytes_in.store(reader.bytes_in(), Ordering::Relaxed);
                conn.0.dropped_in.store(reader.dropped(), Ordering::Relaxed);
                match item {
                    Ok(Incoming::Msg(m)) => {
                        conn.0.msgs_in.fetch_add(1, Ordering::Relaxed);
                        match m {
                            Msg::Call(c) if c.op == "hub.metrics" => {
                                conn.reply(c.id, Ok(self.metrics()))
                            }
                            Msg::Call(c) => self.0.handler.call(&conn, c),
                            Msg::Bye(_) => break,
                            // cancel, ack, chunk (uploads): the ops' business, later items.
                            _ => {}
                        }
                    }
                    Ok(Incoming::Ping(t)) => {
                        if let Some(p) = conn.0.enc.encode_pong(t) {
                            let _ = conn.push(Lane::Control, vec![p]);
                        }
                    }
                    Ok(Incoming::Pong(_) | Incoming::Bin { .. }) => {}
                    Err(ReadEnd::Fatal {
                        bye: Some(code),
                        why,
                    }) => {
                        conn.close(code, why);
                        break;
                    }
                    Err(_) => {
                        // The client went away (or is not Faustian): nothing to tell it.
                        let _ = conn.0.stop.send(true);
                        break;
                    }
                }
            }
        }

        // It reads no more: the proven window's place is free, before its writer's last wait.
        let freed = {
            let mut seat = self.0.ui_seat.lock().unwrap();
            let mine = *seat == Some(conn.id());
            if mine {
                *seat = None;
            }
            mine
        };
        if freed {
            self.0.handler.seat_freed();
        }
        // Let a bye that is queued go out, but never wait long for a client that does not read.
        let mut writer = writer;
        if tokio::time::timeout(Duration::from_secs(2), &mut writer)
            .await
            .is_err()
        {
            let _ = conn.0.stop.send(true);
            writer.abort();
        }
        conn.0.bytes_in.store(reader.bytes_in(), Ordering::Relaxed);
        self.0.handler.closed(&conn);
        self.0.registry.remove(&shared, opts.clock.now());
    }
}

/// Reads up to the first message; it must be a hello. Pings before it are skipped. On failure,
/// the bye to send (if the client can be told) and why.
async fn first_hello<R: tokio::io::AsyncRead + Unpin>(
    reader: &mut ConnReader<R>,
    limit: Duration,
) -> Result<Hello, Option<(ErrorCode, String)>> {
    let read = async {
        loop {
            match reader.next().await {
                Ok(Incoming::Msg(Msg::Hello(h))) => return Ok(h),
                Ok(Incoming::Ping(_) | Incoming::Pong(_)) => continue,
                Ok(other) => {
                    return Err(Some((
                        ErrorCode::Protocol,
                        format!("protocol: the first message must be a hello, not {other:?}"),
                    )));
                }
                Err(ReadEnd::Fatal {
                    bye: Some(code),
                    why,
                }) => return Err(Some((code, why))),
                Err(_) => return Err(None),
            }
        }
    };
    match tokio::time::timeout(limit, read).await {
        Ok(r) => r,
        Err(_) => Err(Some((
            ErrorCode::Timeout,
            format!("no hello in {} ms", limit.as_millis()),
        ))),
    }
}

/// A bye before the connection has an outbox (the handshake failed).
async fn bye_raw<W: AsyncWrite + Unpin>(w: &mut W, framing: Framing, code: ErrorCode, why: &str) {
    let bye = Msg::Bye(Bye {
        code,
        error: Some(why.to_string()),
    });
    if let Ok(enc) = Encoder::new(framing, 3).encode(&bye) {
        let send = async {
            for p in enc.pieces {
                w.write_all(&p).await?;
            }
            w.flush().await?;
            w.shutdown().await
        };
        let _ = tokio::time::timeout(Duration::from_secs(1), send).await;
    }
}

/// The writer: the highest lane first, one piece at a time, watching the cap while it waits.
async fn write_loop(mut w: WriteHalf<BoxIo>, c: Arc<ConnShared>, tick: Duration) {
    let mut stop = c.stop.subscribe();
    loop {
        if *stop.borrow() {
            break;
        }
        let now = c.clock.now();
        let next = {
            let mut o = c.outbox.lock().unwrap();
            match o.check(now) {
                Some(ErrorCode::TooSlow) => Err(true),
                _ => match o.pop(now) {
                    Some((_, p)) => Ok(p),
                    None if o.closed().is_some() => Err(false),
                    None => Ok(Vec::new()),
                },
            }
        };
        match next {
            // Over the cap for the grace, between two pieces: the bye can still be read.
            Err(true) => {
                c.set_reason(ErrorCode::TooSlow);
                bye_raw(
                    &mut w,
                    c.framing,
                    ErrorCode::TooSlow,
                    "too slow: over the outbound byte cap for too long; resume",
                )
                .await;
                break;
            }
            // Finished (the last bye is out).
            Err(false) => {
                let _ = tokio::time::timeout(Duration::from_secs(1), async {
                    let _ = w.flush().await;
                    let _ = w.shutdown().await;
                })
                .await;
                break;
            }
            Ok(p) if p.is_empty() => {
                tokio::select! {
                    _ = c.wake.notified() => {}
                    _ = tokio::time::sleep(tick) => {}
                    _ = stop.wait_for(|s| *s) => break,
                }
            }
            Ok(p) => {
                let len = p.len();
                let write = w.write_all(&p);
                tokio::pin!(write);
                let done = loop {
                    tokio::select! {
                        r = &mut write => break r.is_ok(),
                        _ = tokio::time::sleep(tick) => {
                            // Stuck inside a piece: past the grace the client is cut off with no
                            // bye (it would land inside a half-written frame).
                            let now = c.clock.now();
                            if c.outbox.lock().unwrap().check(now) == Some(ErrorCode::TooSlow) {
                                c.set_reason(ErrorCode::TooSlow);
                                break false;
                            }
                        }
                        _ = stop.wait_for(|s| *s) => break false,
                    }
                };
                if !done {
                    break;
                }
                c.outbox.lock().unwrap().written(c.clock.now());
                c.bytes_out.fetch_add(len as u64, Ordering::Relaxed);
                c.pieces_out.fetch_add(1, Ordering::Relaxed);
                c.sent.notify_waiters();
            }
        }
    }
    c.outbox.lock().unwrap().close(ErrorCode::Draining);
    let _ = c.stop.send(true);
    c.sent.notify_waiters();
}
