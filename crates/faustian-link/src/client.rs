//! [`Link`]: one connection to a hub, shared by every call and stream of a process (plan/11 §5.2).
//!
//! One task (the actor) owns the connection's writer and all state; a second task reads and hands
//! it what arrives. `Link` handles and [`EventStream`]s talk to the actor over a channel, so a
//! `Link` is cheap to clone and can be used from many tasks.
//!
//! **Reconnect** (when [`ConnectOpts::reconnect`] is set): when the connection drops, calls in
//! flight fail with `disconnected` (a call may have run, so it is never sent twice); streams get
//! [`StreamItem::Disconnected`]; the actor dials again with a doubling back-off. Calls made
//! meanwhile wait for the new connection (up to their deadline). Once a new welcome is in:
//! - every subscription is re-opened **with `since`** = the last `epoch`/`seq` its stream saw, so
//!   the hub replays exactly the missed events (duplicates are dropped by `seq`), or answers
//!   `reset` when it cannot ([`StreamItem::Resumed`] `exact: true`, or [`StreamItem::Reset`]);
//! - every v2 follow (`chat.follow` has no `seq`) is followed again, by its key, or by the handle
//!   it was opened with if the key is gone (a restarted v2 hub gives its windows new ids)
//!   ([`StreamItem::Resumed`] `exact: false`).
//!
//! A `bye` that a retry cannot fix (`UNAUTHENTICATED`, `PROTOCOL`), a squatted pipe and a
//! protocol mismatch are never retried.
//!
//! **Chunks** (protocol 4, `x-wire` chunkBytes): a hub sends a `result` over 256 KiB as `chunk`s
//! `n = 0 … of-1` with `id` = the call's id (NDJSON: `chunk` messages, `data` in base64; framed:
//! binary frames with the header `{"t":"chunk","id","n","of"}` and the raw bytes). Joined in order
//! they are the JSON of the whole `result` message, which is then handled as if it had come whole.
//! Other messages may come between two chunks. A gap, a repeated `n` or a changed `of` fails only
//! that call (`PROTOCOL`); a result above [`ConnectOpts::result_max`] fails it with `TOO_LARGE`;
//! the rest of a failed call's chunks, and chunks for a call nobody waits for, are dropped
//! ([`Stats::dropped`]).

use crate::LinkError;
use crate::auth;
use crate::codec::{Incoming, MsgReader, MsgWriter, ReadError, WriteError};
use crate::discover::{self, DataRoot};
use crate::stream::{EventStream, StreamItem, StreamTx};
use crate::transport::{BoxIo, Target};
use faustian_proto::frame::Frame;
use faustian_proto::{
    Auth, Call, Cancel, ClientInfo, Event, Framing, Hello, Msg, Role, Welcome, check_welcome,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{ReadHalf, WriteHalf};
use tokio::sync::{Notify, mpsc, oneshot, watch};
use tokio::time::Instant;

/// How to reconnect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    /// The first wait after a drop (v2's client: 500 ms).
    pub first: Duration,
    /// The longest wait (v2: 10 s).
    pub max: Duration,
    /// Give up after this long without a connection (`None`: never).
    pub give_up_after: Option<Duration>,
}

impl Default for Backoff {
    fn default() -> Self {
        Backoff {
            first: Duration::from_millis(500),
            max: Duration::from_secs(10),
            give_up_after: None,
        }
    }
}

/// How to connect.
#[derive(Clone)]
pub struct ConnectOpts {
    pub target: Target,
    /// `hello.client.name` (also bound into the cookie's MAC).
    pub name: String,
    pub version: String,
    /// `client` for the CLI and MCP (plan/11 §5.2).
    pub role: Role,
    /// NDJSON (every hub, v2's included) or framed (protocol 4 hubs).
    pub framing: Framing,
    /// A chat token or an outside client's token (`FAUSTIAN_CHAT_TOKEN`, `FAUSTIAN_TOKEN`).
    pub token: Option<String>,
    /// `FAUSTIAN_CHAT`.
    pub chat: Option<String>,
    /// The cookie file, read when the welcome carries a nonce. Local targets only.
    pub cookie: Option<PathBuf>,
    /// The window's key ([`auth::UiKey`]): with role `ui` and a nonce, the `auth` also carries
    /// its proof ([`auth::ui_mac`]). The app's, shared with the starter that gives it to the hub.
    pub ui_key: Option<auth::UiKey>,
    /// The handshake's deadline, and every call's unless it gives its own (v2: 60 s).
    pub timeout: Duration,
    /// Reconnect when the connection drops (`None`: a drop ends the link, as for one CLI command).
    pub reconnect: Option<Backoff>,
    /// `hello.features`: what this client understands.
    pub features: Vec<String>,
    /// How many items a stream holds for a reader that does not keep up before the link ends it
    /// with `too-slow` (and closes it at the hub). Not back-pressure: see the crate docs.
    pub stream_queue: usize,
    /// The same, in bytes on the wire: whichever is reached first ends the stream.
    pub stream_bytes: usize,
    /// The largest result taken in chunks: a call whose chunks add up to more fails with
    /// `TOO_LARGE`.
    pub result_max: usize,
}

/// The default [`ConnectOpts::result_max`].
pub const RESULT_MAX: usize = 64 * 1024 * 1024;

/// The default [`ConnectOpts::stream_bytes`]: plan/05 §3.8.1's outbound cap for a `cli`
/// connection (8 MB), applied per stream on the client side.
pub const STREAM_BYTES: usize = 8 * 1024 * 1024;

/// The default [`ConnectOpts::stream_queue`].
pub const STREAM_QUEUE: usize = 1024;

impl std::fmt::Debug for ConnectOpts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The token is a secret: shown only as present or not.
        f.debug_struct("ConnectOpts")
            .field("target", &self.target)
            .field("name", &self.name)
            .field("version", &self.version)
            .field("role", &self.role)
            .field("framing", &self.framing)
            .field("token", &self.token.as_ref().map(|_| "<set>"))
            .field("chat", &self.chat)
            .field("cookie", &self.cookie)
            .field("ui_key", &self.ui_key)
            .field("timeout", &self.timeout)
            .field("reconnect", &self.reconnect)
            .field("features", &self.features)
            .field("stream_queue", &self.stream_queue)
            .field("stream_bytes", &self.stream_bytes)
            .field("result_max", &self.result_max)
            .finish()
    }
}

impl ConnectOpts {
    /// Defaults for `target`: NDJSON, role `client`, 60 s, no reconnect, feature `page`. For a
    /// Unix socket, the cookie is the `local.cookie` beside it.
    pub fn new(target: impl Into<Target>, name: impl Into<String>) -> Self {
        let target = target.into();
        let cookie = match &target {
            Target::Socket(p) => p.parent().map(|d| d.join("local.cookie")),
            _ => None,
        };
        ConnectOpts {
            target,
            name: name.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            role: Role::Client,
            framing: Framing::Ndjson,
            token: None,
            chat: None,
            cookie,
            ui_key: None,
            timeout: Duration::from_secs(60),
            reconnect: None,
            features: vec!["page".into()],
            stream_queue: STREAM_QUEUE,
            stream_bytes: STREAM_BYTES,
            result_max: RESULT_MAX,
        }
    }

    /// The hub of a v3 data root (see [`DataRoot::from_env`]), and its cookie.
    pub fn local(root: &DataRoot, name: impl Into<String>) -> Self {
        let mut o = Self::new(Target::from(root.address()), name);
        o.cookie = Some(root.cookie());
        o
    }

    /// v2's hub under a home folder (the Node hub), and where its cookie would be.
    pub fn v2_home(home: &Path, name: impl Into<String>) -> Self {
        let mut o = Self::new(Target::from(discover::v2_address(home)), name);
        o.cookie = Some(auth::cookie_path(&discover::v2_root(home)));
        o
    }
}

/// What a subscription re-opens with after a reconnect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resume {
    /// `since: {epoch, seq}` (`chat.subscribe`, plan/05-deep §3.7.4).
    EpochSeq,
    /// `since: seq` (`events.subscribe`, plan/11 §7.3).
    Seq,
}

/// A subscribing op: its result carries `sub` (and `seq`, `epoch`), then events with that `sub`
/// and a growing `seq` follow.
#[derive(Debug, Clone)]
pub struct Subscription {
    pub op: String,
    pub args: Map<String, Value>,
    pub resume: Resume,
}

impl Subscription {
    /// `chat.subscribe {chat}`.
    pub fn chat(chat: impl Into<String>) -> Self {
        let mut args = Map::new();
        args.insert("chat".into(), Value::String(chat.into()));
        Subscription {
            op: "chat.subscribe".into(),
            args,
            resume: Resume::EpochSeq,
        }
    }

    /// `events.subscribe {kinds?, chats?}` (plan/11 §7.3; not in the hub yet).
    pub fn events(args: Map<String, Value>) -> Self {
        Subscription {
            op: "events.subscribe".into(),
            args,
            resume: Resume::Seq,
        }
    }

    /// Another argument (`tail`, `form`, `window`, or `since` to start from a known point).
    pub fn arg(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.args.insert(key.into(), value.into());
        self
    }

    /// The op that ends it.
    fn closing_op(&self) -> String {
        match self.op.strip_suffix(".subscribe") {
            Some(area) => format!("{area}.unsubscribe"),
            None => format!("{}.unsubscribe", self.op),
        }
    }
}

/// A connection to a hub.
#[derive(Clone)]
pub struct Link {
    cmd: mpsc::UnboundedSender<Cmd>,
    shared: Arc<Shared>,
}

struct Shared {
    welcome: Mutex<Welcome>,
    /// Why the link ended, once it has.
    dead: Mutex<Option<LinkError>>,
    ids: AtomicU64,
    timeout: Duration,
    stream_queue: usize,
    stream_bytes: usize,
    stats: Mutex<Stats>,
    /// Set by [`Link::close`]: a write waiting on a hub that does not read gives up at once.
    closing: watch::Sender<bool>,
}

/// Counters, for tests and `faustian doctor`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stats {
    /// Connections made (1 + reconnects).
    pub connections: u64,
    /// Events dropped because their `seq` had been seen (a replay overlapping what arrived).
    pub duplicates: u64,
    /// NDJSON lines read only after repairing lone surrogates or invalid UTF-8.
    pub repaired: u64,
    /// Lines or frames that were not messages.
    pub dropped: u64,
}

pub(crate) enum Cmd {
    Call {
        id: u64,
        op: String,
        args: Map<String, Value>,
        reply: oneshot::Sender<Result<Value, LinkError>>,
    },
    Cancel(u64),
    Open {
        id: u64,
        spec: Spec,
        tx: StreamTx,
        reply: oneshot::Sender<Result<Value, LinkError>>,
    },
    Drop(u64),
    Close(oneshot::Sender<()>),
    /// Leave the connection and dial again now ([`Link::redial`]).
    Redial,
}

/// Sends `Cancel(id)` when dropped while armed.
struct CancelOnDrop<'a> {
    cmd: &'a mpsc::UnboundedSender<Cmd>,
    id: u64,
    armed: bool,
}

impl Drop for CancelOnDrop<'_> {
    fn drop(&mut self) {
        if self.armed {
            let _ = self.cmd.send(Cmd::Cancel(self.id));
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Spec {
    Follow { handle: String },
    Sub(Subscription),
}

impl Link {
    /// Connects: dial, `hello` → `welcome` (→ `auth` when the welcome carries a nonce).
    pub async fn connect(opts: ConnectOpts) -> Result<Link, LinkError> {
        let conn = handshake(&opts).await?;
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            welcome: Mutex::new(conn.welcome.clone()),
            dead: Mutex::new(None),
            ids: AtomicU64::new(1),
            timeout: opts.timeout,
            stream_queue: opts.stream_queue,
            stream_bytes: opts.stream_bytes,
            closing: watch::channel(false).0,
            stats: Mutex::new(Stats {
                connections: 1,
                ..Stats::default()
            }),
        });
        let actor = Actor {
            opts,
            shared: shared.clone(),
            cmd: cmd_rx,
            pending: HashMap::new(),
            waiting: Vec::new(),
            streams: HashMap::new(),
            orphans: Vec::new(),
            reopen_at: None,
            abandoned: HashMap::new(),
            too_slow: Vec::new(),
            size: 0,
            next_wait: Duration::ZERO,
            chunks: HashMap::new(),
        };
        tokio::spawn(actor.run(conn));
        Ok(Link {
            cmd: cmd_tx,
            shared,
        })
    }

    /// The hub's welcome (the latest, after a reconnect).
    pub fn hub(&self) -> Welcome {
        self.shared.welcome.lock().unwrap().clone()
    }

    /// Why the link ended (its last error), for a call made after.
    fn ended(&self) -> LinkError {
        self.shared
            .dead
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| LinkError::Disconnected("the link is closed".into()))
    }

    /// Counters.
    pub fn stats(&self) -> Stats {
        self.shared.stats.lock().unwrap().clone()
    }

    /// Calls an op and returns its data (`null` when the hub gives none).
    pub async fn call_raw(
        &self,
        op: &str,
        args: Value,
        timeout: Option<Duration>,
    ) -> Result<Value, LinkError> {
        let args = match args {
            Value::Object(m) => m,
            Value::Null => Map::new(),
            other => {
                return Err(LinkError::Hub {
                    code: Some(faustian_proto::ErrorCode::BadArgs),
                    message: format!("{op}: arguments must be an object, not {other}"),
                    detail: None,
                    retry_after_ms: None,
                });
            }
        };
        let id = self.shared.ids.fetch_add(1, Ordering::Relaxed);
        let (reply, rx) = oneshot::channel();
        self.cmd
            .send(Cmd::Call {
                id,
                op: op.to_string(),
                args,
                reply,
            })
            .map_err(|_| self.ended())?;
        // A caller that stops waiting (timeout, or its future dropped) cancels the call.
        let mut guard = CancelOnDrop {
            cmd: &self.cmd,
            id,
            armed: true,
        };
        let deadline = timeout.unwrap_or(self.shared.timeout);
        match tokio::time::timeout(deadline, rx).await {
            Ok(Ok(r)) => {
                guard.armed = false;
                r
            }
            Ok(Err(_)) => {
                guard.armed = false;
                Err(self.ended())
            }
            Err(_) => {
                drop(guard);
                Err(LinkError::Timeout(format!(
                    "{op}: no answer in {} ms",
                    deadline.as_millis()
                )))
            }
        }
    }

    /// Calls an op with typed arguments and result.
    pub async fn call<A: Serialize, T: DeserializeOwned>(
        &self,
        op: &str,
        args: A,
    ) -> Result<T, LinkError> {
        let args =
            serde_json::to_value(args).map_err(|e| LinkError::Io(std::io::Error::other(e)))?;
        let data = self.call_raw(op, args, None).await?;
        serde_json::from_value(data).map_err(|e| LinkError::Protocol {
            hub: self.hub().protocol,
            ours: faustian_proto::PROTOCOL,
            why: format!("{op}: unexpected answer: {e}"),
        })
    }

    /// Follows a chat (v2's `chat.follow`): its result (`{chat: key, nickname, state}`) and a
    /// stream of its `chat.update` events, ending after `chat.gone`. Works with every hub.
    pub async fn follow(&self, chat: &str) -> Result<(Value, EventStream), LinkError> {
        self.open(Spec::Follow {
            handle: chat.to_string(),
        })
        .await
    }

    /// Opens a subscription (`chat.subscribe`, protocol 4): its first result (a chat page with
    /// `sub`, `epoch`, `seq`) and a stream of its events, resumed by `seq` after a reconnect.
    pub async fn subscribe(&self, sub: Subscription) -> Result<(Value, EventStream), LinkError> {
        self.open(Spec::Sub(sub)).await
    }

    async fn open(&self, spec: Spec) -> Result<(Value, EventStream), LinkError> {
        let id = self.shared.ids.fetch_add(1, Ordering::Relaxed);
        let (tx, rx, held) = StreamTx::new(self.shared.stream_queue, self.shared.stream_bytes);
        let (reply, answer) = oneshot::channel();
        self.cmd
            .send(Cmd::Open {
                id,
                spec,
                tx,
                reply,
            })
            .map_err(|_| self.ended())?;
        let stream = EventStream {
            id,
            rx,
            held,
            cmd: self.cmd.clone(),
            ended: false,
        };
        let data = match tokio::time::timeout(self.shared.timeout, answer).await {
            Ok(Ok(r)) => r?,
            Ok(Err(_)) => return Err(self.ended()),
            Err(_) => {
                return Err(LinkError::Timeout(
                    "no answer to the subscription in time".into(),
                ));
            }
        };
        Ok((data, stream))
    }

    /// Leaves the connection and dials again at once, as after a drop (ehv13x): the hello and its
    /// proof go again, calls waiting are sent on the new connection, streams say
    /// [`StreamItem::Disconnected`] and then come back ([`StreamItem::Resumed`] or
    /// [`StreamItem::Reset`]). One dial for each call; nothing while the link is already dialling
    /// or has no `reconnect` (then it is as a drop: it ends). A window let in unproven while the
    /// proven window's place was taken asks it once that place is free (`ui.free`).
    pub fn redial(&self) {
        let _ = self.cmd.send(Cmd::Redial);
    }

    /// Closes the connection: calls in flight fail, streams end. Returns within the link's
    /// timeout even when the hub has stopped reading (a write in progress gives up at once).
    pub async fn close(&self) {
        self.shared.closing.send_replace(true);
        let (tx, rx) = oneshot::channel();
        if self.cmd.send(Cmd::Close(tx)).is_ok() {
            let _ = tokio::time::timeout(self.shared.timeout, rx).await;
        }
    }
}

// ---------------------------------------------------------------- handshake

pub(crate) struct Conn {
    pub(crate) reader: MsgReader<ReadHalf<BoxIo>>,
    pub(crate) writer: MsgWriter<WriteHalf<BoxIo>>,
    pub(crate) welcome: Welcome,
}

fn read_error(e: ReadError) -> LinkError {
    match e {
        ReadError::Io(e) => LinkError::Disconnected(e.to_string()),
        ReadError::Codec(e) => LinkError::Disconnected(format!("unreadable stream: {e}")),
        ReadError::PreAuthCap { held, cap } => LinkError::Protocol {
            hub: 0,
            ours: faustian_proto::PROTOCOL,
            why: format!(
                "not a Faustian hub: {held} bytes before its welcome (at most {cap} are read)"
            ),
        },
    }
}

fn write_error(e: WriteError) -> LinkError {
    match e {
        WriteError::Io(e) => LinkError::Disconnected(e.to_string()),
        WriteError::Codec(e) => LinkError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            e.to_string(),
        )),
    }
}

/// Dial, hello, welcome, auth.
pub(crate) async fn handshake(opts: &ConnectOpts) -> Result<Conn, LinkError> {
    let what = format!("{:?}", opts.target);
    match tokio::time::timeout(opts.timeout, handshake_inner(opts)).await {
        Ok(r) => r,
        Err(_) => Err(LinkError::Timeout(format!(
            "no welcome from {what} in {} ms",
            opts.timeout.as_millis()
        ))),
    }
}

async fn handshake_inner(opts: &ConnectOpts) -> Result<Conn, LinkError> {
    let dialed = opts.target.dial().await?;
    let (r, w) = tokio::io::split(dialed.io);
    let mut reader = MsgReader::new(r, opts.framing);
    let mut writer = MsgWriter::new(w, opts.framing);
    let hello = Msg::Hello(Hello {
        role: opts.role,
        protocol: Some(faustian_proto::PROTOCOL as u64),
        client: Some(ClientInfo {
            name: opts.name.clone(),
            version: Some(opts.version.clone()),
            build: None,
        }),
        features: (!opts.features.is_empty()).then(|| opts.features.clone()),
        token: opts.token.clone(),
        chat: opts.chat.clone(),
        resume: None,
    });
    let sent = async {
        writer
            .start()
            .await
            .map_err(|e| LinkError::Disconnected(e.to_string()))?;
        writer.send(&hello).await.map_err(write_error)
    }
    .await;
    let first = match sent {
        Ok(()) => loop {
            match reader.next().await {
                // A ping before the welcome (not expected) is skipped.
                Ok(Some(Incoming::Ping(_) | Incoming::Pong(_))) => continue,
                other => break other,
            }
        },
        Err(e) => Err(ReadError::Io(std::io::Error::other(e.to_string()))),
    };
    let welcome = match first {
        Ok(Some(Incoming::Msg(Msg::Welcome(w)))) => w,
        Ok(Some(Incoming::Msg(Msg::Bye(b)))) => return Err(LinkError::from_bye(b.code, b.error)),
        Ok(Some(other)) => {
            return Err(LinkError::Protocol {
                hub: 0,
                ours: faustian_proto::PROTOCOL,
                why: format!("the first message was not a welcome: {other:?}"),
            });
        }
        // Closed (or failed) before the welcome: for ssh, its exit code and stderr say why.
        Ok(None) | Err(ReadError::Io(_)) if dialed.ssh.is_some() => {
            return Err(dialed.ssh.as_ref().expect("ssh").explain().await);
        }
        Ok(None) => {
            return Err(LinkError::NotRunning(
                crate::error::CLOSED_BEFORE_WELCOME.into(),
            ));
        }
        Err(e) => return Err(read_error(e)),
    };
    check_welcome(&welcome).map_err(|_| LinkError::Protocol {
        hub: welcome.protocol,
        ours: faustian_proto::PROTOCOL,
        why: "the hub is older than this client can talk to".into(),
    })?;
    if let Some(nonce) = &welcome.nonce {
        let path = opts
            .cookie
            .as_ref()
            .filter(|_| opts.target.is_local())
            .ok_or_else(|| {
                LinkError::Unauthenticated(
                    "the hub asks for the local cookie, and this target has none".into(),
                )
            })?;
        let cookie = auth::read_cookie(path).map_err(|e| {
            LinkError::Unauthenticated(format!("cannot read the cookie {}: {e}", path.display()))
        })?;
        let mac = auth::mac(&cookie, nonce, &opts.name);
        let ui = (opts.role == Role::Ui)
            .then_some(opts.ui_key.as_ref())
            .flatten()
            .map(|k| auth::ui_mac(k, nonce, &opts.name));
        writer
            .send(&Msg::Auth(Auth { mac, ui }))
            .await
            .map_err(write_error)?;
    }
    reader.lift_cap();
    Ok(Conn {
        reader,
        writer,
        welcome,
    })
}

// ---------------------------------------------------------------- the actor

enum Pending {
    User(oneshot::Sender<Result<Value, LinkError>>),
    /// The first answer of a follow or subscription.
    Open(u64, oneshot::Sender<Result<Value, LinkError>>),
    /// A re-open after a reconnect; `by_handle`: the follow's key was gone, so it went by handle.
    Reopen {
        stream: u64,
        by_handle: bool,
    },
    /// An unfollow or unsubscribe; nobody waits.
    Quiet,
}

struct Waiting {
    id: u64,
    op: String,
    args: Map<String, Value>,
    pending: Pending,
}

#[derive(Debug, PartialEq, Eq)]
enum StreamState {
    Opening,
    Open,
    /// Disconnected; re-opened after the next welcome.
    Reopening,
}

struct StreamEntry {
    spec: Spec,
    tx: StreamTx,
    state: StreamState,
    /// A follow's chat key (from its result).
    key: Option<String>,
    /// A subscription's id, epoch and last seq.
    sub: Option<String>,
    epoch: Option<u64>,
    seq: Option<u64>,
    /// Whether a re-open sent `since`.
    since_sent: bool,
    /// Since when re-opening has failed (the chat may come back: a restarted v2 hub learns its
    /// chats only when the windows join again), and the wait before the next try.
    reopen_since: Option<Instant>,
    reopen_wait: Duration,
    /// The first open was answered: after a drop this stream is re-opened (before it, its first
    /// open is simply sent again).
    opened_once: bool,
}

/// How long a stream keeps trying to re-open after a reconnect when no `give_up_after` is set.
const REOPEN_GRACE: Duration = Duration::from_secs(30);

enum Lost {
    /// The link was closed, or every handle is gone.
    Closed,
    /// The connection dropped.
    Dropped(LinkError),
    /// [`Link::redial`]: left on purpose, to dial again at once.
    Redial,
}

struct Actor {
    opts: ConnectOpts,
    shared: Arc<Shared>,
    cmd: mpsc::UnboundedReceiver<Cmd>,
    pending: HashMap<u64, Pending>,
    waiting: Vec<Waiting>,
    streams: HashMap<u64, StreamEntry>,
    /// Events for a subscription whose re-open answer (with its new `sub`) is still to come.
    orphans: Vec<(Event, usize)>,
    /// When to try re-opening streams whose re-open failed.
    reopen_at: Option<Instant>,
    /// Streams dropped while their (re-)open answer was on its way: closed at the hub once it
    /// comes.
    abandoned: HashMap<u64, Spec>,
    /// Streams whose reader fell behind by `stream_queue` items or `stream_bytes`: ended and
    /// closed after this message.
    too_slow: Vec<u64>,
    /// The wire size of the message being handled.
    size: usize,
    /// The reconnect floor: the wait before the next dial, kept across connections that did not
    /// last [`STABLE`], so a hub that takes every connection and drops it at once cannot make the
    /// link dial in a loop.
    next_wait: Duration,
    /// Results arriving in chunks, by call id.
    chunks: HashMap<u64, Chunks>,
}

/// A result being joined from its chunks.
struct Chunks {
    next: u64,
    of: u64,
    bytes: Vec<u8>,
}

const ORPHANS_MAX: usize = 10_000;

/// How long a dropped connection's reader may take to hand over what it still has.
const DRAIN_WAIT: Duration = Duration::from_millis(500);

/// The shortest reconnect wait (a zero `Backoff.first` would dial in a tight loop).
const MIN_WAIT: Duration = Duration::from_millis(10);

/// A connection that lasted this long was healthy: the next drop starts the back-off afresh.
const STABLE: Duration = Duration::from_secs(10);

#[allow(clippy::large_enum_variant)] // see codec::Incoming
enum FromReader {
    /// An item and its size on the wire.
    Got(Incoming, usize),
    Ended(LinkError),
}

impl Actor {
    fn wire(&self, w: MsgWriter<WriteHalf<BoxIo>>) -> Wire {
        Wire {
            w,
            closing: self.shared.closing.subscribe(),
            deadline: self.opts.timeout,
        }
    }

    async fn run(mut self, first: Conn) {
        let Conn { reader, writer, .. } = first;
        let mut writer = self.wire(writer);
        let mut reader = Some(reader);
        let mut reopen = false;
        loop {
            let since = Instant::now();
            let lost = match reader.take() {
                Some(r) => self.connected(&mut writer, r, reopen).await,
                None => Lost::Dropped(LinkError::Disconnected("no reader".into())),
            };
            if since.elapsed() >= STABLE {
                self.next_wait = Duration::ZERO;
            }
            // A write that gave up because the link is closing: closed, not dropped.
            let lost = if *self.shared.closing.borrow() {
                Lost::Closed
            } else {
                lost
            };
            let err = match lost {
                Lost::Closed => {
                    let _ =
                        tokio::time::timeout(Duration::from_millis(500), writer.shutdown()).await;
                    self.finish(LinkError::Disconnected("the link was closed".into()));
                    return;
                }
                Lost::Dropped(e) => e,
                Lost::Redial => {
                    // The hub sees this connection end (its place, if any, is free) before the
                    // next one says hello; the next one dials at once.
                    let _ =
                        tokio::time::timeout(Duration::from_millis(500), writer.shutdown()).await;
                    self.next_wait = MIN_WAIT;
                    LinkError::Disconnected("dialling again (redial)".into())
                }
            };
            let retry = self.opts.reconnect.filter(|_| err.may_retry());
            let Some(backoff) = retry else {
                self.finish(err);
                return;
            };
            self.dropped(&err);
            match self.reconnect(backoff).await {
                Ok(Some(c)) => {
                    *self.shared.welcome.lock().unwrap() = c.welcome.clone();
                    self.shared.stats.lock().unwrap().connections += 1;
                    reader = Some(c.reader);
                    writer = self.wire(c.writer);
                    reopen = true;
                }
                Ok(None) => {
                    self.finish(LinkError::Disconnected("the link was closed".into()));
                    return;
                }
                Err(e) => {
                    self.finish(e);
                    return;
                }
            }
        }
    }

    /// Serves one connection until it drops or the link is closed.
    async fn connected(
        &mut self,
        writer: &mut Wire,
        reader: MsgReader<ReadHalf<BoxIo>>,
        reopen: bool,
    ) -> Lost {
        // The reader runs in its own task: reading is then never cancelled half-way, and a busy
        // writer does not stop reading. It starts before anything is written, so every write on
        // this connection (re-opens and queued calls after a reconnect, calls, pongs, timed
        // re-opens) fails into the one place below that reads what the hub said first.
        // Unbounded in count, bounded in bytes (READ_AHEAD): the reader keeps reading while the
        // actor writes, so a hub that stops reading while its own write is blocked is never
        // locked against this link.
        let (in_tx, mut in_rx) = mpsc::unbounded_channel::<FromReader>();
        let shared = self.shared.clone();
        let budget = Arc::new(ReadBudget::default());
        let reading = tokio::spawn(read_loop(reader, in_tx, shared, budget.clone()));
        let first = if reopen {
            self.after_reconnect(writer).await.err()
        } else {
            None
        };
        let result = if let Some(e) = first {
            Lost::Dropped(e)
        } else {
            loop {
                tokio::select! {
                    cmd = self.cmd.recv() => {
                        let Some(cmd) = cmd else { break Lost::Closed };
                        if matches!(cmd, Cmd::Redial) {
                            break Lost::Redial;
                        }
                        match self.on_cmd(cmd, writer, true).await {
                            Ok(true) => {}
                            Ok(false) => break Lost::Closed,
                            Err(e) => break Lost::Dropped(e),
                        }
                    }
                    got = in_rx.recv() => match budget.took(got) {
                        Some(FromReader::Got(Incoming::Msg(m), size)) => {
                            self.size = size;
                            if let Err(e) = self.on_msg(m, writer).await {
                                break Lost::Dropped(e);
                            }
                        }
                        Some(FromReader::Got(Incoming::Ping(t), _)) => {
                            if let Err(e) = writer.send_frame(&Frame::Pong(t)).await {
                                break Lost::Dropped(write_error(e));
                            }
                        }
                        Some(FromReader::Got(Incoming::Bin { header, body }, size)) => {
                            self.size = size;
                            if let Some(m) = self.on_bin(&header, body)
                                && let Err(e) = self.on_msg(m, writer).await
                            {
                                break Lost::Dropped(e);
                            }
                        }
                        Some(FromReader::Got(..)) => {}
                        Some(FromReader::Ended(e)) => break Lost::Dropped(e),
                        None => break Lost::Dropped(LinkError::Disconnected("the reader stopped".into())),
                    },
                    _ = until(self.reopen_at) => {
                        self.reopen_at = None;
                        if let Err(e) = self.reopen_streams(writer).await {
                            break Lost::Dropped(e);
                        }
                    }
                }
            }
        };
        // A failed write must not hide what the hub said before it closed: a `bye` already in
        // the reader's queue decides the error (UNAUTHENTICATED, PROTOCOL: no reconnect).
        let result = match result {
            Lost::Dropped(e) => Lost::Dropped(self.drain(&mut in_rx, &budget, writer, e).await),
            closed => closed,
        };
        reading.abort();
        result
    }

    /// Reads what the reader still delivers, up to its end (or [`DRAIN_WAIT`]): answers and
    /// events are taken, and a `bye` replaces `err`.
    async fn drain(
        &mut self,
        in_rx: &mut mpsc::UnboundedReceiver<FromReader>,
        budget: &ReadBudget,
        writer: &mut Wire,
        err: LinkError,
    ) -> LinkError {
        let deadline = Instant::now() + DRAIN_WAIT;
        loop {
            match tokio::time::timeout_at(deadline, in_rx.recv())
                .await
                .map(|got| budget.took(got))
            {
                Ok(Some(FromReader::Got(Incoming::Msg(m @ Msg::Bye(_)), _))) => {
                    return match self.on_msg(m, writer).await {
                        Err(bye) => bye,
                        Ok(()) => err,
                    };
                }
                Ok(Some(FromReader::Got(
                    Incoming::Msg(m @ (Msg::Result(_) | Msg::Event(_) | Msg::Chunk(_))),
                    size,
                ))) => {
                    self.size = size;
                    // Writes it may cause fail on the dead connection; that changes nothing.
                    let _ = self.on_msg(m, writer).await;
                }
                Ok(Some(FromReader::Got(..))) => {}
                Ok(Some(FromReader::Ended(_)) | None) | Err(_) => return err,
            }
        }
    }

    /// A command. `Ok(false)`: close. `connected`: whether calls can go out now.
    async fn on_cmd(
        &mut self,
        cmd: Cmd,
        writer: &mut Wire,
        connected: bool,
    ) -> Result<bool, LinkError> {
        match cmd {
            Cmd::Call {
                id,
                op,
                args,
                reply,
            } => {
                self.send_call(id, op, args, Pending::User(reply), writer, connected)
                    .await?;
            }
            Cmd::Cancel(id) => {
                self.waiting.retain(|w| w.id != id);
                if self.pending.remove(&id).is_some()
                    && connected
                    && self.shared.welcome.lock().unwrap().protocol >= 4
                {
                    send(writer, &Msg::Cancel(Cancel { id })).await?;
                }
            }
            Cmd::Open {
                id,
                spec,
                tx,
                reply,
            } => {
                let (op, args) = match &spec {
                    Spec::Follow { handle } => {
                        ("chat.follow".to_string(), obj("chat", handle.clone()))
                    }
                    Spec::Sub(s) => (s.op.clone(), s.args.clone()),
                };
                self.streams.insert(
                    id,
                    StreamEntry {
                        spec,
                        tx,
                        state: StreamState::Opening,
                        key: None,
                        sub: None,
                        epoch: None,
                        seq: None,
                        since_sent: false,
                        reopen_since: None,
                        reopen_wait: Duration::ZERO,
                        opened_once: false,
                    },
                );
                let call_id = self.shared.ids.fetch_add(1, Ordering::Relaxed);
                self.send_call(
                    call_id,
                    op,
                    args,
                    Pending::Open(id, reply),
                    writer,
                    connected,
                )
                .await?;
            }
            Cmd::Drop(id) => {
                if let Some(entry) = self.streams.remove(&id) {
                    if entry.state == StreamState::Opening {
                        self.abandoned.insert(id, entry.spec);
                        return Ok(true);
                    }
                    let closing = match (&entry.spec, entry.state) {
                        (Spec::Follow { .. }, StreamState::Open) => entry
                            .key
                            .map(|k| ("chat.unfollow".to_string(), obj("chat", k))),
                        (Spec::Sub(s), StreamState::Open) => {
                            entry.sub.map(|sub| (s.closing_op(), obj("sub", sub)))
                        }
                        _ => None,
                    };
                    // Another stream on the same key keeps the hub's follow (v2 counts per client).
                    let shared_key = match &closing {
                        Some((op, args)) if op == "chat.unfollow" => {
                            self.streams.values().any(|e| {
                                matches!(e.spec, Spec::Follow { .. })
                                    && e.key.as_ref()
                                        == args
                                            .get("chat")
                                            .and_then(Value::as_str)
                                            .map(str::to_string)
                                            .as_ref()
                            })
                        }
                        _ => false,
                    };
                    if let (Some((op, args)), false, true) = (closing, shared_key, connected) {
                        let call_id = self.shared.ids.fetch_add(1, Ordering::Relaxed);
                        self.send_call(call_id, op, args, Pending::Quiet, writer, true)
                            .await?;
                    }
                }
            }
            Cmd::Close(done) => {
                let _ = done.send(());
                return Ok(false);
            }
            // Taken in `connected`; anywhere else the link is not on a connection.
            Cmd::Redial => {}
        }
        Ok(true)
    }

    async fn send_call(
        &mut self,
        id: u64,
        op: String,
        args: Map<String, Value>,
        pending: Pending,
        writer: &mut Wire,
        connected: bool,
    ) -> Result<(), LinkError> {
        if !connected {
            self.waiting.push(Waiting {
                id,
                op,
                args,
                pending,
            });
            return Ok(());
        }
        let msg = Msg::Call(Call {
            id,
            op,
            args: Some(args),
        });
        match writer.send(&msg).await {
            Ok(()) => {
                self.pending.insert(id, pending);
                Ok(())
            }
            Err(WriteError::Codec(e)) => {
                // Nothing was sent (too large): only this call fails.
                let err = LinkError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    e.to_string(),
                ));
                self.answer(pending, Err(err));
                Ok(())
            }
            Err(e) => {
                // It may or may not have gone out; it fails with the connection.
                self.pending.insert(id, pending);
                Err(write_error(e))
            }
        }
    }

    async fn on_msg(&mut self, m: Msg, writer: &mut Wire) -> Result<(), LinkError> {
        match m {
            Msg::Result(r) => {
                let Some(p) = self.pending.remove(&r.id) else {
                    return Ok(());
                };
                let res = if r.ok {
                    Ok(r.data.unwrap_or(Value::Null))
                } else {
                    Err(LinkError::Hub {
                        code: r.code,
                        message: r.error.unwrap_or_else(|| "failed".into()),
                        detail: r.detail,
                        retry_after_ms: r.retry_after_ms,
                    })
                };
                self.on_result(p, res, writer).await?;
            }
            Msg::Event(e) => self.on_event(e),
            Msg::Bye(b) => return Err(LinkError::from_bye(b.code, b.error)),
            Msg::Chunk(c) => {
                use base64::Engine;
                let bytes = base64::engine::general_purpose::STANDARD.decode(c.data.as_bytes());
                let joined = match bytes {
                    Ok(b) => self.on_chunk(c.id, c.n, c.of, b),
                    Err(e) => self.chunk_failed(
                        c.id,
                        faustian_proto::ErrorCode::Protocol,
                        format!("chunk {} of call {}: data is not base64: {e}", c.n, c.id),
                    ),
                };
                if let Some(m) = joined {
                    // A whole result (or a call's failure); never another chunk, so no loop.
                    return Box::pin(self.on_msg(m, writer)).await;
                }
            }
            _ => {}
        }
        self.end_too_slow(writer).await
    }

    /// A binary frame: a chunk (`{"t":"chunk","id","n","of"}` and raw bytes) is joined; other
    /// binary frames have no reader in the link yet and are dropped.
    fn on_bin(&mut self, header: &Map<String, Value>, body: Vec<u8>) -> Option<Msg> {
        let num = |k: &str| header.get(k).and_then(Value::as_u64);
        match (
            header.get("t").and_then(Value::as_str),
            num("id"),
            num("n"),
            num("of"),
        ) {
            (Some("chunk"), Some(id), Some(n), Some(of)) => self.on_chunk(id, n, of, body),
            _ => {
                self.shared.stats.lock().unwrap().dropped += 1;
                None
            }
        }
    }

    /// One chunk of call `id`'s result. Returns the whole `result` once its last chunk is in, or
    /// a failed `result` for the call when the chunks are wrong (see the module docs).
    fn on_chunk(&mut self, id: u64, n: u64, of: u64, bytes: Vec<u8>) -> Option<Msg> {
        if !self.pending.contains_key(&id) {
            // Nobody waits (unknown, cancelled, timed out, or a call that already failed).
            self.chunks.remove(&id);
            self.shared.stats.lock().unwrap().dropped += 1;
            return None;
        }
        let max = self.opts.result_max;
        let c = self.chunks.entry(id).or_insert(Chunks {
            next: 0,
            of,
            bytes: Vec::new(),
        });
        if n != c.next || of != c.of || n >= of {
            let why = format!(
                "chunk {n} of {of} for call {id}: expected chunk {} of {}",
                c.next, c.of
            );
            return self.chunk_failed(id, faustian_proto::ErrorCode::Protocol, why);
        }
        if c.bytes.len() + bytes.len() > max {
            let why = format!("the result of call {id} is larger than {max} bytes (result_max)");
            return self.chunk_failed(id, faustian_proto::ErrorCode::TooLarge, why);
        }
        c.bytes.extend_from_slice(&bytes);
        c.next += 1;
        if c.next < c.of {
            return None;
        }
        let c = self.chunks.remove(&id).expect("present");
        self.size = c.bytes.len();
        match serde_json::from_slice::<Msg>(&c.bytes) {
            Ok(Msg::Result(r)) if r.id == id => Some(Msg::Result(r)),
            Ok(other) => self.chunk_failed(
                id,
                faustian_proto::ErrorCode::Protocol,
                format!(
                    "the chunks of call {id} joined into something else than its result: {other:?}"
                ),
            ),
            Err(e) => self.chunk_failed(
                id,
                faustian_proto::ErrorCode::Protocol,
                format!("the chunks of call {id} are not one JSON message: {e}"),
            ),
        }
    }

    /// Call `id` fails: its partial chunks are forgotten and a failed `result` stands in for the
    /// hub's, so it reaches the caller (or stream) the one way results do.
    fn chunk_failed(
        &mut self,
        id: u64,
        code: faustian_proto::ErrorCode,
        why: String,
    ) -> Option<Msg> {
        self.chunks.remove(&id);
        Some(Msg::Result(faustian_proto::CallResult {
            id,
            ok: false,
            data: None,
            error: Some(why),
            code: Some(code),
            retry_after_ms: None,
            detail: None,
        }))
    }

    /// Ends the streams whose reader fell behind, and closes them at the hub.
    async fn end_too_slow(&mut self, writer: &mut Wire) -> Result<(), LinkError> {
        for id in std::mem::take(&mut self.too_slow) {
            let Some(entry) = self.streams.get(&id) else {
                continue;
            };
            entry.tx.send(StreamItem::End(LinkError::Hub {
                code: Some(faustian_proto::ErrorCode::TooSlow),
                message: format!(
                    "the stream's reader fell behind ({}); the link ended the stream \
                     (ConnectOpts::stream_queue, stream_bytes)",
                    entry.tx.why_full()
                ),
                detail: None,
                retry_after_ms: None,
            }));
            self.on_cmd(Cmd::Drop(id), writer, true).await?;
        }
        Ok(())
    }

    /// A stream dropped while opening got its answer: close it at the hub.
    async fn close_abandoned(
        &mut self,
        spec: Spec,
        data: &Value,
        writer: &mut Wire,
    ) -> Result<(), LinkError> {
        let closing = match &spec {
            Spec::Follow { .. } => data
                .get("chat")
                .and_then(Value::as_str)
                .map(|k| ("chat.unfollow".to_string(), obj("chat", k))),
            Spec::Sub(s) => data
                .get("sub")
                .and_then(Value::as_str)
                .map(|sub| (s.closing_op(), obj("sub", sub))),
        };
        let Some((op, args)) = closing else {
            return Ok(());
        };
        let key = args.get("chat").and_then(Value::as_str);
        let shared = op == "chat.unfollow"
            && self
                .streams
                .values()
                .any(|e| matches!(e.spec, Spec::Follow { .. }) && e.key.as_deref() == key);
        if !shared {
            let id = self.shared.ids.fetch_add(1, Ordering::Relaxed);
            self.send_call(id, op, args, Pending::Quiet, writer, true)
                .await?;
        }
        Ok(())
    }

    async fn on_result(
        &mut self,
        p: Pending,
        res: Result<Value, LinkError>,
        writer: &mut Wire,
    ) -> Result<(), LinkError> {
        match p {
            Pending::User(reply) => {
                let _ = reply.send(res);
            }
            Pending::Quiet => {}
            Pending::Open(sid, reply) => match res {
                Ok(data) if self.abandoned.contains_key(&sid) => {
                    let spec = self.abandoned.remove(&sid).expect("present");
                    self.close_abandoned(spec, &data, writer).await?;
                    let _ = reply.send(Ok(data));
                }
                Ok(data) => {
                    if let Some(e) = self.streams.get_mut(&sid) {
                        e.state = StreamState::Open;
                        e.opened_once = true;
                        e.take_answer(&data, true);
                    }
                    self.flush_orphans();
                    let _ = reply.send(Ok(data));
                }
                Err(err) => {
                    self.streams.remove(&sid);
                    self.abandoned.remove(&sid);
                    let _ = reply.send(Err(err));
                }
            },
            Pending::Reopen { stream, by_handle } => {
                if let Some(spec) = self.abandoned.remove(&stream) {
                    if let Ok(data) = &res {
                        self.close_abandoned(spec, data, writer).await?;
                    }
                    return Ok(());
                }
                let Some(entry) = self.streams.get_mut(&stream) else {
                    return Ok(());
                };
                match res {
                    Ok(data) => {
                        entry.state = StreamState::Open;
                        entry.reopen_since = None;
                        entry.reopen_wait = Duration::ZERO;
                        let item = match &entry.spec {
                            Spec::Follow { .. } => {
                                entry.take_answer(&data, true);
                                StreamItem::Resumed { exact: false, data }
                            }
                            Spec::Sub(_) => {
                                let reset = !entry.since_sent
                                    || data.get("reset").and_then(Value::as_bool) == Some(true);
                                entry.take_answer(&data, reset);
                                if reset {
                                    StreamItem::Reset(data)
                                } else {
                                    StreamItem::Resumed { exact: true, data }
                                }
                            }
                        };
                        entry.tx.send(item);
                        self.flush_orphans();
                    }
                    Err(err) => {
                        let handle = match &entry.spec {
                            Spec::Follow { handle }
                                if !by_handle && entry.key.as_deref() != Some(handle) =>
                            {
                                Some(handle.clone())
                            }
                            _ => None,
                        };
                        if let Some(handle) = handle {
                            let id = self.shared.ids.fetch_add(1, Ordering::Relaxed);
                            self.send_call(
                                id,
                                "chat.follow".into(),
                                obj("chat", handle),
                                Pending::Reopen {
                                    stream,
                                    by_handle: true,
                                },
                                writer,
                                true,
                            )
                            .await?;
                            return Ok(());
                        }
                        // Not there (yet): try again with back-off, for a while.
                        let backoff = self.opts.reconnect.unwrap_or_default();
                        let grace = backoff.give_up_after.unwrap_or(REOPEN_GRACE);
                        let now = Instant::now();
                        let since = *entry.reopen_since.get_or_insert(now);
                        if now.duration_since(since) < grace {
                            entry.reopen_wait = if entry.reopen_wait.is_zero() {
                                backoff.first
                            } else {
                                (entry.reopen_wait * 2).min(backoff.max)
                            };
                            entry.state = StreamState::Reopening;
                            let at = now + entry.reopen_wait;
                            self.reopen_at = Some(self.reopen_at.map_or(at, |t| t.min(at)));
                        } else {
                            let entry = self.streams.remove(&stream).expect("present");
                            entry.tx.send(StreamItem::End(err));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn on_event(&mut self, e: Event) {
        if let Some(sub) = e.sub.clone() {
            let target = self.streams.iter_mut().find(|(_, s)| {
                s.state == StreamState::Open && s.sub.as_deref() == Some(sub.as_str())
            });
            match target {
                Some((id, entry)) => {
                    if entry.take_event(&e) {
                        if !entry.tx.event(e, self.size) && !self.too_slow.contains(id) {
                            self.too_slow.push(*id);
                        }
                    } else {
                        self.shared.stats.lock().unwrap().duplicates += 1;
                    }
                }
                None => {
                    let waiting = self
                        .streams
                        .values()
                        .any(|s| matches!(s.spec, Spec::Sub(_)) && s.state != StreamState::Open);
                    if waiting && self.orphans.len() < ORPHANS_MAX {
                        self.orphans.push((e, self.size));
                    }
                }
            }
            return;
        }
        // The hub's new window's key, to this ui connection only: proven with it from now on.
        if e.event == "ui.key" {
            if self.opts.role == Role::Ui
                && let (Some(key), Some(line)) = (&self.opts.ui_key, e.data.get("key"))
                && let Some(line) = line.as_str()
            {
                key.take_line(line);
            }
            return;
        }
        // v2 follow events: chat.update and chat.gone, by chat key.
        let Some(chat) = e.data.get("chat").and_then(Value::as_str) else {
            return;
        };
        let gone = e.event == "chat.gone";
        let mut ended = Vec::new();
        for (id, entry) in self.streams.iter() {
            if matches!(entry.spec, Spec::Follow { .. })
                && entry.state == StreamState::Open
                && entry.key.as_deref() == Some(chat)
            {
                if gone {
                    entry.tx.send(StreamItem::Event(e.clone()));
                    ended.push(*id);
                } else if !entry.tx.event(e.clone(), self.size) && !self.too_slow.contains(id) {
                    self.too_slow.push(*id);
                }
            }
        }
        for id in ended {
            let entry = self.streams.remove(&id).expect("present");
            entry.tx.send(StreamItem::End(LinkError::Hub {
                code: Some(faustian_proto::ErrorCode::NotFound),
                message: format!("the chat {chat} closed"),
                detail: Some(obj("what", "chat")),
                retry_after_ms: None,
            }));
        }
    }

    /// Events that arrived before their subscription's (re-)open answer.
    fn flush_orphans(&mut self) {
        if self.orphans.is_empty() {
            return;
        }
        let orphans = std::mem::take(&mut self.orphans);
        let size = self.size;
        for (e, n) in orphans {
            self.size = n;
            self.on_event(e);
        }
        self.size = size;
    }

    fn answer(&mut self, p: Pending, res: Result<Value, LinkError>) {
        match p {
            Pending::User(reply) | Pending::Open(_, reply) => {
                let _ = reply.send(res);
            }
            Pending::Reopen { stream, .. } => {
                if let (Some(entry), Err(err)) = (self.streams.remove(&stream), res) {
                    entry.tx.send(StreamItem::End(err));
                }
            }
            Pending::Quiet => {}
        }
    }

    /// The connection dropped: calls in flight fail; streams wait for the next connection.
    fn dropped(&mut self, err: &LinkError) {
        for (_, p) in std::mem::take(&mut self.pending) {
            match p {
                Pending::User(reply) => {
                    let _ = reply.send(Err(err.clone()));
                }
                Pending::Open(sid, reply) => {
                    self.streams.remove(&sid);
                    let _ = reply.send(Err(err.clone()));
                }
                Pending::Reopen { .. } | Pending::Quiet => {}
            }
        }
        for entry in self.streams.values_mut().filter(|e| e.opened_once) {
            if entry.state == StreamState::Open {
                entry.tx.send(StreamItem::Disconnected(err.clone()));
            }
            entry.state = StreamState::Reopening;
        }
        self.orphans.clear();
        self.abandoned.clear();
        self.chunks.clear();
    }

    /// The link is over: everything ends with `err`.
    fn finish(&mut self, err: LinkError) {
        *self.shared.dead.lock().unwrap() = Some(err.clone());
        for (_, p) in std::mem::take(&mut self.pending) {
            self.answer(p, Err(err.clone()));
        }
        for w in std::mem::take(&mut self.waiting) {
            self.answer(w.pending, Err(err.clone()));
        }
        for (_, entry) in std::mem::take(&mut self.streams) {
            entry.tx.send(StreamItem::End(err.clone()));
        }
        // Commands sent from now on find a closed channel.
        self.cmd.close();
        while let Ok(cmd) = self.cmd.try_recv() {
            match cmd {
                Cmd::Call { reply, .. } | Cmd::Open { reply, .. } => {
                    let _ = reply.send(Err(err.clone()));
                }
                Cmd::Close(done) => {
                    let _ = done.send(());
                }
                Cmd::Cancel(_) | Cmd::Drop(_) | Cmd::Redial => {}
            }
        }
    }

    /// Dials again with back-off, serving commands meanwhile. `Ok(None)`: the link was closed.
    async fn reconnect(&mut self, backoff: Backoff) -> Result<Option<Conn>, LinkError> {
        // From the wait the last short connection left: a hub that answers every dial and drops
        // it at once is dialled ever more slowly. `give_up_after` counts time without a completed
        // handshake: from this drop, until a welcome (and auth) goes through.
        let since = Instant::now();
        let mut wait = if self.next_wait.is_zero() {
            backoff.first
        } else {
            self.next_wait
        }
        .max(MIN_WAIT);
        let mut last = LinkError::Disconnected("not reconnected yet".into());
        loop {
            if let Some(limit) = backoff.give_up_after
                && since.elapsed() >= limit
            {
                return Err(LinkError::Disconnected(format!(
                    "gave up reconnecting after {} ms: {last}",
                    limit.as_millis()
                )));
            }
            let sleep = tokio::time::sleep(wait);
            tokio::pin!(sleep);
            loop {
                tokio::select! {
                    _ = &mut sleep => break,
                    cmd = self.cmd.recv() => {
                        let Some(cmd) = cmd else { return Ok(None) };
                        if !self.on_cmd_offline(cmd) {
                            return Ok(None);
                        }
                    }
                }
            }
            // Commands are served during the handshake too, so `close()` does not wait for it.
            let opts = self.opts.clone();
            let shake = handshake(&opts);
            tokio::pin!(shake);
            let shaken = loop {
                tokio::select! {
                    r = &mut shake => break r,
                    cmd = self.cmd.recv() => {
                        let Some(cmd) = cmd else { return Ok(None) };
                        if !self.on_cmd_offline(cmd) {
                            return Ok(None);
                        }
                    }
                }
            };
            match shaken {
                Ok(conn) => {
                    self.next_wait = (wait * 2).min(backoff.max.max(MIN_WAIT));
                    return Ok(Some(conn));
                }
                // UNAUTHENTICATED, wrong-owner, PROTOCOL: dialling again cannot help.
                Err(e) if !e.may_retry() => return Err(e),
                Err(e) => last = e,
            }
            wait = (wait * 2).min(backoff.max);
        }
    }

    /// A command while disconnected. `false`: close.
    fn on_cmd_offline(&mut self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::Call {
                id,
                op,
                args,
                reply,
            } => self.waiting.push(Waiting {
                id,
                op,
                args,
                pending: Pending::User(reply),
            }),
            Cmd::Cancel(id) => self.waiting.retain(|w| w.id != id),
            Cmd::Open {
                id,
                spec,
                tx,
                reply,
            } => {
                let (op, args) = match &spec {
                    Spec::Follow { handle } => {
                        ("chat.follow".to_string(), obj("chat", handle.clone()))
                    }
                    Spec::Sub(s) => (s.op.clone(), s.args.clone()),
                };
                self.streams.insert(
                    id,
                    StreamEntry {
                        spec,
                        tx,
                        state: StreamState::Opening,
                        key: None,
                        sub: None,
                        epoch: None,
                        seq: None,
                        since_sent: false,
                        reopen_since: None,
                        reopen_wait: Duration::ZERO,
                        opened_once: false,
                    },
                );
                let call_id = self.shared.ids.fetch_add(1, Ordering::Relaxed);
                self.waiting.push(Waiting {
                    id: call_id,
                    op,
                    args,
                    pending: Pending::Open(id, reply),
                });
            }
            Cmd::Drop(id) => {
                // Not open at the hub (it forgot it with the connection); if its open is still
                // queued, it must not go out after the reconnect.
                self.streams.remove(&id);
                self.waiting
                    .retain(|w| !matches!(w.pending, Pending::Open(sid, _) if sid == id));
            }
            Cmd::Close(done) => {
                let _ = done.send(());
                return false;
            }
            // Already dialling: this dial is the one asked for.
            Cmd::Redial => {}
        }
        true
    }

    /// Re-opens every stream (subscriptions with `since`), then sends the calls that waited.
    async fn after_reconnect(&mut self, writer: &mut Wire) -> Result<(), LinkError> {
        self.reopen_at = None;
        self.reopen_streams(writer).await?;
        let mut queue = std::mem::take(&mut self.waiting).into_iter();
        while let Some(w) = queue.next() {
            if let Err(e) = self
                .send_call(w.id, w.op, w.args, w.pending, writer, true)
                .await
            {
                // The ones never written wait for the next connection.
                self.waiting.extend(queue);
                return Err(e);
            }
        }
        Ok(())
    }

    /// Re-opens the streams that wait for it.
    async fn reopen_streams(&mut self, writer: &mut Wire) -> Result<(), LinkError> {
        let ids: Vec<u64> = self
            .streams
            .iter()
            .filter(|(_, e)| e.state == StreamState::Reopening)
            .map(|(id, _)| *id)
            .collect();
        for sid in ids {
            let entry = self.streams.get_mut(&sid).expect("present");
            let (op, args) = match &entry.spec {
                Spec::Follow { handle } => (
                    "chat.follow".to_string(),
                    obj("chat", entry.key.clone().unwrap_or_else(|| handle.clone())),
                ),
                Spec::Sub(s) => {
                    let mut args = s.args.clone();
                    let since = match (s.resume, entry.epoch, entry.seq) {
                        (Resume::EpochSeq, Some(epoch), Some(seq)) => {
                            Some(serde_json::json!({"epoch": epoch, "seq": seq}))
                        }
                        (Resume::Seq, _, Some(seq)) => Some(Value::from(seq)),
                        _ => None,
                    };
                    entry.since_sent = since.is_some();
                    match since {
                        Some(v) => {
                            args.insert("since".into(), v);
                        }
                        None => {
                            args.remove("since");
                        }
                    }
                    (s.op.clone(), args)
                }
            };
            let id = self.shared.ids.fetch_add(1, Ordering::Relaxed);
            // Asked; Opening until the answer, so a second timer does not ask again.
            self.streams.get_mut(&sid).expect("present").state = StreamState::Opening;
            self.send_call(
                id,
                op,
                args,
                Pending::Reopen {
                    stream: sid,
                    by_handle: false,
                },
                writer,
                true,
            )
            .await?;
        }
        Ok(())
    }
}

impl StreamEntry {
    /// Takes key, sub, epoch and seq from an (re-)open answer. `fresh`: its `seq` is the new
    /// starting point (first open, reset); otherwise the replay continues from the kept `seq`.
    fn take_answer(&mut self, data: &Value, fresh: bool) {
        match &self.spec {
            Spec::Follow { .. } => {
                if let Some(k) = data.get("chat").and_then(Value::as_str) {
                    self.key = Some(k.to_string());
                }
            }
            Spec::Sub(_) => {
                self.sub = data.get("sub").and_then(Value::as_str).map(str::to_string);
                if fresh {
                    if let Some(e) = data.get("epoch").and_then(Value::as_u64) {
                        self.epoch = Some(e);
                    }
                    if let Some(s) = data.get("seq").and_then(Value::as_u64) {
                        self.seq = Some(s);
                    }
                }
            }
        }
    }

    /// Records a subscription event's seq and epoch; `false` when its seq was seen already.
    fn take_event(&mut self, e: &Event) -> bool {
        if let Some(s) = e.seq {
            if self.seq.is_some_and(|last| s <= last) {
                return false;
            }
            self.seq = Some(s);
        }
        if let Some(ep) = e.data.get("epoch").and_then(Value::as_u64) {
            self.epoch = Some(ep);
        }
        true
    }
}

async fn read_loop(
    mut reader: MsgReader<ReadHalf<BoxIo>>,
    out: mpsc::UnboundedSender<FromReader>,
    shared: Arc<Shared>,
    budget: Arc<ReadBudget>,
) {
    let (mut dropped, mut repaired) = (0, 0);
    loop {
        let item = reader.next().await;
        if reader.dropped() != dropped || reader.repaired() != repaired {
            let mut st = shared.stats.lock().unwrap();
            st.dropped += reader.dropped() - dropped;
            st.repaired += reader.repaired() - repaired;
            (dropped, repaired) = (reader.dropped(), reader.repaired());
        }
        let msg = match item {
            Ok(Some(i)) => FromReader::Got(i, reader.last_len()),
            Ok(None) => FromReader::Ended(LinkError::Disconnected(
                "the hub closed the connection".into(),
            )),
            Err(e) => FromReader::Ended(read_error(e)),
        };
        let end = matches!(msg, FromReader::Ended(_));
        if let FromReader::Got(_, n) = &msg {
            budget.add(*n).await;
        }
        if out.send(msg).is_err() || end {
            return;
        }
    }
}

/// How far the reader may read ahead of the actor, in bytes: past it, the reader waits (and
/// with it the hub's writes) until the actor catches up. Only a hub that sends this much while
/// the link's own write to it is blocked could still meet a full pipe; the write deadline in
/// [`Wire`] ends that.
const READ_AHEAD: usize = 64 * 1024 * 1024;

#[derive(Default)]
struct ReadBudget {
    held: std::sync::atomic::AtomicUsize,
    room: Notify,
}

impl ReadBudget {
    async fn add(&self, n: usize) {
        while self.held.load(Ordering::Acquire) > READ_AHEAD {
            self.room.notified().await;
        }
        self.held.fetch_add(n, Ordering::AcqRel);
    }

    fn took(&self, got: Option<FromReader>) -> Option<FromReader> {
        if let Some(FromReader::Got(_, n)) = &got {
            self.held.fetch_sub(*n, Ordering::AcqRel);
            self.room.notify_one();
        }
        got
    }
}

/// The actor's writer: every write gives up when the link is closing, or after the link's
/// timeout (a hub that does not read), so the actor is never stuck in a write.
pub(crate) struct Wire {
    w: MsgWriter<WriteHalf<BoxIo>>,
    closing: watch::Receiver<bool>,
    deadline: Duration,
}

impl Wire {
    async fn send(&mut self, m: &Msg) -> Result<(), WriteError> {
        guarded(self.w.send(m), self.closing.clone(), self.deadline).await
    }

    async fn send_frame(&mut self, f: &Frame) -> Result<(), WriteError> {
        guarded(self.w.send_frame(f), self.closing.clone(), self.deadline).await
    }

    async fn shutdown(&mut self) -> std::io::Result<()> {
        self.w.shutdown().await
    }
}

async fn guarded(
    write: impl Future<Output = Result<(), WriteError>>,
    mut closing: watch::Receiver<bool>,
    deadline: Duration,
) -> Result<(), WriteError> {
    tokio::select! {
        r = write => r,
        _ = closing.wait_for(|c| *c) => Err(WriteError::Io(std::io::Error::new(
            std::io::ErrorKind::Interrupted,
            "the link is closing",
        ))),
        _ = tokio::time::sleep(deadline) => Err(WriteError::Io(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            format!("the hub took nothing for {} ms", deadline.as_millis()),
        ))),
    }
}

/// Sleeps until `at`, or forever without one.
async fn until(at: Option<Instant>) {
    match at {
        Some(t) => tokio::time::sleep_until(t).await,
        None => std::future::pending().await,
    }
}

async fn send(writer: &mut Wire, m: &Msg) -> Result<(), LinkError> {
    writer.send(m).await.map_err(write_error)
}

fn obj(key: &str, value: impl Into<Value>) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert(key.into(), value.into());
    m
}
