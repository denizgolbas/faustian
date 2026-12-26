//! [`ensure_running`] and [`HubClient`] (plan/05 §2.3, §4 `faustian-hub-client`).
//!
//! ```text
//! ensure_running(opts):
//!   1  connect → hello → welcome (→ auth)             fast path
//!      welcome.protocol >= min_protocol → done
//!      an older hub (v2's Node hub, protocol 3) → V2HubRunning (plan/05 §2.6)
//!      connected, but no welcome in welcome_timeout (5 s) → NotAnswering {pid from hub.json};
//!        never killed automatically (plan/05 §9: "offers `faustian hub stop --kill`")
//!   2  nothing there and !may_start → NotRunning      (CLI without --launch, read commands)
//!   3–5 crate::start::Starter: spawn detached, wait for `ready`, connect
//! ```
//!
//! The link's own dialler is wrapped ([`LocalDial`]): after the first connection, a reconnect that
//! finds no hub starts one again when `may_start` is set **and the hub crashed** (plan/05 §2.5:
//! "the first client that needs the hub runs `ensure_running`"): `hub.json` says `starting`,
//! `ready` or `draining` for a process that is gone. Before it starts, it waits a random 0–300 ms
//! and dials once more (another client may have started it meanwhile); `start.lock` lets one
//! starter spawn at a time (crate::start); after [`MAX_RESTARTS`] failed starts in a row it stops
//! starting until a connection works again. So N clients after a crash do not spawn N processes
//! a round, for ever.
//!
//! A client that keeps its hub ([`HubOpts::keep_hub`]: the app, its window open) starts one again
//! whenever a reconnect finds none, a hub that stopped on purpose too (one that was stopping as
//! the app came, say, after its last window closed); closing its starter ([`Starter::close`], a
//! closing app) ends that. Any other client does not start a hub that stopped on purpose
//! (`stopping`: `faustian hub stop`, idle exit, an upgrade's old
//! hub, or `failed`) when it merely stayed connected; the link keeps
//! dialling with its back-off and finds the next hub whoever starts it (an upgrade's new hub). In
//! the meantime a call does not wait for its timeout: it fails at once with `not-running`, as
//! plan/05 §2.3 step 2 has it for a caller that may not start the hub, and the caller runs
//! `ensure_running` when it wants one. The link re-opens every subscription with `since`
//! (faustian-link's reconnect rule): the same hub replays what was missed; a new hub (new epoch)
//! answers `reset`.
//!
//! Calls, subscriptions, back-pressure and reconnect are faustian-link's; this crate adds the
//! start and the policy around it, and nothing to the wire.

use crate::start::{StartError, Starter, folder_problem};
use faustian_hub_life::Root;
use faustian_hub_life::hub_json::{self, HubState};
use faustian_hub_life::liveness::same_process;
use faustian_link::transport::{Dial, DialFuture, Target};
use faustian_link::{Backoff, ConnectOpts, EventStream, Link, LinkError, Subscription};
use faustian_proto::{ClientCode, ErrorCode, Welcome};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::watch;

/// Failed starts in a row after which a client's reconnects stop starting the hub.
pub const MAX_RESTARTS: u32 = 3;

/// The longest random wait before a reconnect starts the hub.
const RESTART_JITTER: Duration = Duration::from_millis(300);

/// How to reach (and, if allowed, start) the hub of one data root.
#[derive(Debug, Clone)]
pub struct HubOpts {
    pub root: Root,
    /// Name, role, token, chat, timeouts, reconnect, stream caps: faustian-link's options. Its
    /// `target` is replaced by the root's address (wrapped so a reconnect can start the hub); its
    /// `cookie` is the root's.
    pub link: ConnectOpts,
    /// Start the hub when none answers (the app, a relay, the jobs tick, the CLI with
    /// `--launch`). Read commands and phones leave it off.
    pub may_start: bool,
    /// How the hub is started; its `program` defaults to `FAUSTIAN_HUBD` or `faustiand` beside
    /// this executable.
    pub starter: Starter,
    /// How long a connected hub may take to send its welcome before it counts as hung (plan/05
    /// §9: 5 s).
    pub welcome_timeout: Duration,
    /// The oldest protocol accepted. 4: a v2 hub (3) is reported, not used.
    pub min_protocol: u64,
    /// With `may_start`: a reconnect that finds no hub starts one even when the last stopped
    /// on purpose, not only after a crash (the app while its window is open; see the module
    /// docs). Off by default.
    pub keep_hub: bool,
}

impl HubOpts {
    /// Defaults: reconnect with faustian-link's back-off, no start, 10 s to start, 5 s to welcome,
    /// protocol 4 or newer.
    pub fn new(root: Root, name: impl Into<String>) -> Self {
        let mut link = ConnectOpts::local(root.data_root(), name);
        link.reconnect = Some(Backoff::default());
        HubOpts {
            starter: Starter::new(root.clone()),
            root,
            link,
            may_start: false,
            welcome_timeout: Duration::from_secs(5),
            min_protocol: 4,
            keep_hub: false,
        }
    }

    pub fn may_start(mut self, on: bool) -> Self {
        self.may_start = on;
        self
    }

    pub fn keep_hub(mut self, on: bool) -> Self {
        self.keep_hub = on;
        self
    }
}

/// Why no hub connection was made.
#[derive(Debug, Clone)]
pub enum ConnectError {
    /// Nothing answers, and starting was not allowed. CLI `not-running`, exit 3.
    NotRunning(String),
    /// A hub older than `min_protocol` answers: v2's Node hub (plan/05 §2.6). CLI `protocol`,
    /// exit 10.
    V2HubRunning { protocol: u64 },
    /// Something holds the address and accepts, but sends no welcome: a hung hub. `pid` is the
    /// hub's from `hub.json` when that process is alive. CLI `timeout`, exit 124.
    NotAnswering { pid: Option<u32>, why: String },
    /// Starting the hub failed. CLI `not-running`, exit 3.
    Start(StartError),
    /// The data folder cannot be used: `path` and the reason. CLI `failed`, exit 1.
    Folder { path: PathBuf, why: String },
    /// Anything else from the link (refused cookie, wrong owner, …): its own word and exit.
    Link(LinkError),
}

impl ConnectError {
    /// The CLI's exit code (plan/11 §4.4).
    pub fn exit(&self) -> i32 {
        match self {
            ConnectError::NotRunning(_) | ConnectError::Start(_) => ClientCode::NotRunning.exit(),
            ConnectError::V2HubRunning { .. } => ErrorCode::Protocol.exit(),
            ConnectError::NotAnswering { .. } => ErrorCode::Timeout.exit(),
            ConnectError::Folder { .. } => ErrorCode::Failed.exit(),
            ConnectError::Link(e) => e.exit(),
        }
    }

    /// The CLI's `error.code` word (plan/11 §4.4).
    pub fn word(&self) -> String {
        match self {
            ConnectError::NotRunning(_) | ConnectError::Start(_) => {
                ClientCode::NotRunning.word().into()
            }
            ConnectError::V2HubRunning { .. } => ErrorCode::Protocol.word(None),
            ConnectError::NotAnswering { .. } => ErrorCode::Timeout.word(None),
            ConnectError::Folder { .. } => ErrorCode::Failed.word(None),
            ConnectError::Link(e) => e.word(),
        }
    }
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConnectError::NotRunning(why) => write!(f, "Faustian is not running ({why})"),
            ConnectError::V2HubRunning { protocol } => write!(
                f,
                "an older Faustian (protocol {protocol}) is running at this address; quit it first"
            ),
            ConnectError::NotAnswering { pid, why } => {
                write!(f, "Faustian's service is not answering ({why})")?;
                match pid {
                    Some(p) => write!(
                        f,
                        "; it runs as pid {p}: `faustian hub stop --kill` ends it"
                    ),
                    None => Ok(()),
                }
            }
            ConnectError::Start(e) => write!(f, "{e}"),
            ConnectError::Folder { path, why } => {
                write!(
                    f,
                    "cannot use Faustian's data folder {}: {why}",
                    path.display()
                )
            }
            ConnectError::Link(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ConnectError {}

/// The link's dialler: the root's socket or pipe, and, once armed, a start when nothing answers.
/// Local, so the link answers the hub's cookie challenge.
struct LocalDial {
    target: Target,
    starter: Option<Starter>,
    /// [`HubOpts::keep_hub`]: a reconnect starts a hub that stopped on purpose too.
    keep: bool,
    /// Starting from inside a dial is armed after the first connection: before it,
    /// [`ensure_running`] runs the start itself and reports its errors as they are.
    armed: AtomicBool,
    /// Dials made (the first connection's, and every reconnect's).
    dials: AtomicU64,
    /// Failed starts since the last connection that worked.
    failed_starts: AtomicU32,
    /// When the first of them failed, and why the last one did: the give-up note says both.
    failing: std::sync::Mutex<Option<(std::time::Instant, String)>>,
    /// Why there is no hub, while a reconnect found none and will not start one (it stopped on
    /// purpose, starting is not allowed, or [`MAX_RESTARTS`] starts failed); `None` while
    /// connected or starting. Calls fail at once while it is set.
    no_hub: watch::Sender<Option<String>>,
}

impl LocalDial {
    fn connected(&self) {
        self.failed_starts.store(0, Ordering::Relaxed);
        *self.failing.lock().unwrap() = None;
        self.no_hub.send_replace(None);
    }

    /// A start failed with `error`: counted, with when the first one failed.
    fn start_failed(&self, error: String) {
        self.failed_starts.fetch_add(1, Ordering::Relaxed);
        let mut f = self.failing.lock().unwrap();
        let since = f.as_ref().map_or_else(std::time::Instant::now, |(t, _)| *t);
        *f = Some((since, error));
    }

    fn gone(&self, why: String) -> LinkError {
        self.no_hub.send_replace(Some(why.clone()));
        LinkError::NotRunning(why)
    }

    async fn redial(&self, why: String) -> Result<faustian_link::transport::Dialed, LinkError> {
        let Some(starter) = self
            .starter
            .as_ref()
            .filter(|s| self.keep || crashed(&s.root))
        else {
            return Err(self.gone(why));
        };
        if self.failed_starts.load(Ordering::Relaxed) >= MAX_RESTARTS {
            // How long it tried and why the last start failed, so the note says what to fix.
            let (secs, last) = self
                .failing
                .lock()
                .unwrap()
                .as_ref()
                .map(|(t, e)| (t.elapsed().as_secs_f64().ceil() as u64, e.clone()))
                .unwrap_or_default();
            return Err(self.gone(format!(
                "{why}; {MAX_RESTARTS} starts failed in {secs} s (the last: {last}), so this \
                 client starts no more (run ensure_running)"
            )));
        }
        // Many clients see the crash at once: spread them, and look again first.
        tokio::time::sleep(jitter(RESTART_JITTER)).await;
        if let Ok(d) = self.target.dial().await {
            self.connected();
            return Ok(d);
        }
        match starter.start(|| self.target.dial()).await {
            Ok(Ok(d)) => {
                self.connected();
                Ok(d)
            }
            Ok(Err(e)) => Err(e),
            Err(e) => {
                self.start_failed(e.to_string());
                // Retryable: the link backs off and dials (and so starts) again.
                Err(self.gone(format!("{why}; {e}")))
            }
        }
    }
}

impl Dial for LocalDial {
    fn dial(&self) -> DialFuture<'_> {
        Box::pin(async move {
            self.dials.fetch_add(1, Ordering::Relaxed);
            match self.target.dial().await {
                Ok(d) => {
                    self.connected();
                    Ok(d)
                }
                Err(LinkError::NotRunning(why)) if self.armed.load(Ordering::Acquire) => {
                    self.redial(why).await
                }
                r => r,
            }
        })
    }

    fn is_local(&self) -> bool {
        true
    }
}

/// A random wait up to `max` (std's hasher keys are random per process and call).
fn jitter(max: Duration) -> Duration {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
    );
    let max_ms = max.as_millis().max(1) as u64;
    Duration::from_millis(h.finish() % (max_ms + 1))
}

/// The root's last hub ended without saying `stopping`: `hub.json` names a process that is gone
/// while `starting`, `ready` or `draining`. No file, an unreadable one, or any other state: not a
/// crash, so a reconnect does not start a hub. That includes [`HubState::Failed`]: like `stopping`,
/// the hub let go, and only an explicit `ensure_running` starts the next one (the new process
/// waits for the lock in faustian-hub-life, then takes over).
fn crashed(root: &Root) -> bool {
    matches!(
        hub_json::read(&root.hub_json()),
        Ok(Some(j)) if matches!(j.state, HubState::Starting | HubState::Ready | HubState::Draining)
            && !same_process(j.pid, j.pid_start)
    )
}

/// Connects to the root's hub, starting it first when allowed and needed. See the module docs.
pub async fn ensure_running(opts: &HubOpts) -> Result<Link, ConnectError> {
    Ok(ensure(opts).await?.0)
}

async fn ensure(opts: &HubOpts) -> Result<(Link, Arc<LocalDial>), ConnectError> {
    let dial = Arc::new(LocalDial {
        target: Target::from(opts.root.address()),
        starter: opts.may_start.then(|| opts.starter.clone()),
        keep: opts.keep_hub,
        armed: AtomicBool::new(false),
        dials: AtomicU64::new(0),
        failed_starts: AtomicU32::new(0),
        failing: std::sync::Mutex::new(None),
        no_hub: watch::channel(None).0,
    });
    let mut lo = opts.link.clone();
    lo.target = Target::Custom(dial.clone());
    lo.cookie = Some(opts.root.data_root().cookie());

    let first = closed_tries(
        || connect_once(&lo, opts.welcome_timeout),
        || hub_said(&opts.root),
    );
    let link = match first.await {
        Ok(link) => link,
        Err(e) => {
            // A data folder that cannot be used says so, with its path, whatever the dial said.
            if let Some((path, why)) = folder_problem(&opts.root) {
                return Err(ConnectError::Folder { path, why });
            }
            let LinkError::NotRunning(why) = e else {
                return Err(classify(e, &opts.root));
            };
            let Some(starter) = &dial.starter else {
                return Err(ConnectError::NotRunning(why));
            };
            match starter
                .start(|| connect_once(&lo, opts.welcome_timeout))
                .await
            {
                Ok(Ok(link)) => link,
                Ok(Err(e)) => return Err(classify(e, &opts.root)),
                Err(StartError::Folder { path, error }) => {
                    return Err(ConnectError::Folder { path, why: error });
                }
                Err(e) => return Err(ConnectError::Start(e)),
            }
        }
    };
    let protocol = link.hub().protocol;
    if protocol < opts.min_protocol {
        link.close().await;
        return Err(ConnectError::V2HubRunning { protocol });
    }
    dial.armed.store(true, Ordering::Release);
    Ok((link, dial))
}

/// How many times a first connection that the other side closed before its welcome is tried
/// again ([`LinkError::closed_before_welcome`]: a hub stopping as it is reached; seen once on
/// Windows as "the pipe is being closed", os error 232), and how long to wait before each. The
/// same rule on every system. A refused cookie, a squatted pipe, a protocol the link cannot
/// speak or a data folder that cannot be used are not tried again.
pub const CLOSED_WAITS_MS: [u64; 3] = [50, 150, 300];
/// Tries again only while this long has not passed since the first one.
pub const CLOSED_FOR: Duration = Duration::from_secs(2);

/// `attempt` until it gives anything but a connection closed before its welcome, at most
/// [`CLOSED_WAITS_MS`] more times and within [`CLOSED_FOR`]. The error of the last one, when
/// that was closed too, says how many were and what `about` says (where the hub is).
pub async fn closed_tries<T, F, Fut>(
    mut attempt: F,
    about: impl Fn() -> String,
) -> Result<T, LinkError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, LinkError>>,
{
    let began = tokio::time::Instant::now();
    let mut closed = 0;
    loop {
        let e = match attempt().await {
            Err(e) if e.closed_before_welcome() => e,
            done => return done,
        };
        let wait = CLOSED_WAITS_MS
            .get(closed)
            .map(|ms| Duration::from_millis(*ms));
        closed += 1;
        match wait {
            Some(w) if began.elapsed() + w < CLOSED_FOR => tokio::time::sleep(w).await,
            _ => {
                let note = format!(
                    "closed before its welcome {closed} time{} while connecting; {}",
                    if closed == 1 { "" } else { "s" },
                    about()
                );
                return Err(noted(e, &note));
            }
        }
    }
}

/// `e` of the same kind, its message followed by `note`.
fn noted(e: LinkError, note: &str) -> LinkError {
    match e {
        LinkError::NotRunning(why) => LinkError::NotRunning(format!("{why} ({note})")),
        LinkError::Disconnected(why) => LinkError::Disconnected(format!("{why} ({note})")),
        LinkError::Io(io) => {
            LinkError::Io(std::io::Error::new(io.kind(), format!("{io} ({note})")))
        }
        e => e,
    }
}

/// What `hub.json` says of the root's hub, for a connection that failed: its state and whether
/// its process lives.
fn hub_said(root: &Root) -> String {
    match hub_json::read(&root.hub_json()) {
        Ok(Some(j)) => format!(
            "hub.json says {:?}, pid {} {}",
            j.state,
            j.pid,
            if same_process(j.pid, j.pid_start) {
                "alive"
            } else {
                "gone"
            }
        )
        .to_lowercase(),
        Ok(None) => "no hub.json".into(),
        Err(e) => format!("hub.json unreadable: {e}"),
    }
}

/// One connection attempt, with the welcome deadline on top of the link's own.
async fn connect_once(lo: &ConnectOpts, welcome: Duration) -> Result<Link, LinkError> {
    match tokio::time::timeout(welcome, Link::connect(lo.clone())).await {
        Ok(r) => r,
        Err(_) => Err(LinkError::Timeout(format!(
            "connected, but no welcome in {} ms",
            welcome.as_millis()
        ))),
    }
}

fn classify(e: LinkError, root: &Root) -> ConnectError {
    match e {
        LinkError::Timeout(why) => ConnectError::NotAnswering {
            pid: hub_json::read(&root.hub_json())
                .ok()
                .flatten()
                .filter(|j| same_process(j.pid, j.pid_start))
                .map(|j| j.pid),
            why,
        },
        LinkError::NotRunning(why) => ConnectError::NotRunning(why),
        LinkError::Protocol { hub, .. } if hub > 0 => ConnectError::V2HubRunning { protocol: hub },
        e => ConnectError::Link(e),
    }
}

/// A connection to faustiand (plan/05 §4 `HubClient`): a [`Link`] made by [`ensure_running`].
/// Cheap to clone; every clone shares the one connection.
#[derive(Clone)]
pub struct HubClient {
    link: Link,
    dial: Arc<LocalDial>,
}

impl HubClient {
    /// [`ensure_running`], then a client on its link.
    pub async fn connect(opts: HubOpts) -> Result<HubClient, ConnectError> {
        let (link, dial) = ensure(&opts).await?;
        Ok(HubClient { link, dial })
    }

    /// Dials the link has made: the first connection's, and every reconnect's (`faustian doctor`,
    /// tests that wait for a few reconnect rounds).
    pub fn dials(&self) -> u64 {
        self.dial.dials.load(Ordering::Relaxed)
    }

    /// The link underneath (stats, `follow`, `events.subscribe`).
    pub fn link(&self) -> &Link {
        &self.link
    }

    /// The hub's latest welcome (a reconnect replaces it).
    pub fn welcome(&self) -> Welcome {
        self.link.hub()
    }

    /// Why there is no hub right now, while the link found none and will not start one (see the
    /// module docs); `None` while connected, reconnecting to a live hub, or starting one.
    pub fn no_hub(&self) -> Option<String> {
        self.dial.no_hub.borrow().clone()
    }

    /// Runs a request, unless there is no hub: then it fails at once (or as soon as the link
    /// finds none) with `not-running`, instead of waiting for its timeout.
    async fn unless_gone<T>(
        &self,
        request: impl Future<Output = Result<T, LinkError>>,
    ) -> Result<T, LinkError> {
        let mut gone = self.dial.no_hub.subscribe();
        if let Some(why) = gone.borrow_and_update().clone() {
            return Err(LinkError::NotRunning(why));
        }
        tokio::select! {
            r = request => r,
            Ok(why) = async {
                gone.wait_for(Option::is_some).await.map(|w| w.clone().unwrap_or_default())
            } => Err(LinkError::NotRunning(why)),
        }
    }

    /// `faustian call <op> <json>`.
    pub async fn call_raw(&self, op: &str, args: Value) -> Result<Value, LinkError> {
        self.unless_gone(self.link.call_raw(op, args, None)).await
    }

    /// A call with typed arguments and result.
    pub async fn call<A: Serialize, T: DeserializeOwned>(
        &self,
        op: &str,
        args: A,
    ) -> Result<T, LinkError> {
        self.unless_gone(self.link.call(op, args)).await
    }

    /// `chat.subscribe {chat}`: the first page, and the chat's deltas, resumed by `seq` after a
    /// drop ([`faustian_link::StreamItem`]).
    pub async fn subscribe_chat(&self, chat: &str) -> Result<(Value, EventStream), LinkError> {
        self.subscribe(Subscription::chat(chat)).await
    }

    /// Any subscription (`chat.subscribe` with `tail`/`form`, `events.subscribe`). Its arguments
    /// are sent again, with `since`, each time the link re-opens it.
    pub async fn subscribe(&self, s: Subscription) -> Result<(Value, EventStream), LinkError> {
        self.unless_gone(self.link.subscribe(s)).await
    }

    /// Closes the connection.
    pub async fn close(&self) {
        self.link.close().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faustian_hub_life::hub_json::HubJson;
    use faustian_hub_life::liveness::process_start;

    /// What [`closed_tries`] does with each kind of failure: tries again only a connection the
    /// other side closed before its welcome, however the system said it, a bounded number of
    /// times; anything else, and a success, at once.
    #[tokio::test]
    async fn only_a_connection_closed_before_its_welcome_is_tried_again_and_not_for_ever() {
        use std::io::{Error, ErrorKind};
        use std::sync::atomic::AtomicUsize;
        let closed = || -> Vec<LinkError> {
            vec![
                LinkError::Disconnected("broken pipe".into()),
                LinkError::Io(Error::new(
                    ErrorKind::BrokenPipe,
                    "The pipe is being closed. (os error 232)",
                )),
                LinkError::Io(Error::new(ErrorKind::ConnectionReset, "reset")),
                LinkError::NotRunning(faustian_link::error::CLOSED_BEFORE_WELCOME.into()),
            ]
        };
        // Closed twice, then answered: one success, three attempts.
        for e in closed() {
            let tries = AtomicUsize::new(0);
            let mut first = Some(e);
            let mut second = Some(LinkError::Disconnected("again".into()));
            let r = closed_tries(
                || {
                    tries.fetch_add(1, Ordering::Relaxed);
                    let r = match (first.take(), second.take()) {
                        (Some(e), s) => {
                            second = s;
                            Err(e)
                        }
                        (None, Some(e)) => Err(e),
                        (None, None) => Ok(7),
                    };
                    async move { r }
                },
                || "about".into(),
            )
            .await;
            assert_eq!(r.unwrap(), 7);
            assert_eq!(tries.load(Ordering::Relaxed), 3);
        }
        // Closed every time: given up after the waits, within the time, saying how often and
        // where the hub is; of the same kind as the last one.
        for e in closed() {
            let kind = std::mem::discriminant(&e);
            let tries = AtomicUsize::new(0);
            let began = std::time::Instant::now();
            let mut each = closed().into_iter().cycle();
            let mut last = Some(e);
            let r: Result<(), LinkError> = closed_tries(
                || {
                    let n = tries.fetch_add(1, Ordering::Relaxed);
                    let e = if n == CLOSED_WAITS_MS.len() {
                        last.take().unwrap()
                    } else {
                        each.next().unwrap()
                    };
                    async move { Err(e) }
                },
                || "hub.json says stopping".into(),
            )
            .await;
            let e = r.unwrap_err();
            assert_eq!(tries.load(Ordering::Relaxed), CLOSED_WAITS_MS.len() + 1);
            assert!(began.elapsed() < CLOSED_FOR, "{:?}", began.elapsed());
            assert_eq!(std::mem::discriminant(&e), kind, "{e:?}");
            let said = e.to_string();
            assert!(
                said.contains("closed before its welcome 4 times while connecting")
                    && said.contains("hub.json says stopping"),
                "{said}"
            );
        }
        // Not tried again: nothing there, a squatted pipe, a refused cookie, an old protocol.
        for e in [
            LinkError::NotRunning("no hub at /r/remote/hub.sock".into()),
            LinkError::WrongOwner("not ours".into()),
            LinkError::Unauthenticated("cookie".into()),
            LinkError::Protocol {
                hub: 3,
                ours: 4,
                why: "old".into(),
            },
            LinkError::Io(Error::new(ErrorKind::PermissionDenied, "denied")),
        ] {
            let want = e.to_string();
            let tries = AtomicUsize::new(0);
            let mut once = Some(e);
            let r: Result<(), LinkError> = closed_tries(
                || {
                    tries.fetch_add(1, Ordering::Relaxed);
                    let e = once.take().expect("tried once");
                    async move { Err(e) }
                },
                || "about".into(),
            )
            .await;
            assert_eq!(tries.load(Ordering::Relaxed), 1);
            assert_eq!(r.unwrap_err().to_string(), want, "unchanged");
        }
    }

    fn with_hub_json(root: &Root, pid: u32, pid_start: Option<u64>, state: HubState) {
        faustian_hub_life::paths::ensure_private_dir(&root.run_dir()).unwrap();
        let j = HubJson {
            v: 1,
            pid,
            version: "0.0.0".into(),
            build: "test".into(),
            protocol: 4,
            socket: "test".into(),
            pid_start,
            http_port: None,
            mcp_port: None,
            started: 0,
            state,
            crashes: Vec::new(),
        };
        hub_json::write(&root.hub_json(), &j).unwrap();
    }

    /// A reconnect restarts only a hub that crashed: one `hub.json` names as starting, ready or
    /// draining, whose process is gone. Not a live one, not one that stopped or failed, not when
    /// there is no file.
    #[test]
    fn only_a_crashed_hub_is_restarted() {
        let d = tempfile::tempdir().unwrap();
        let root = Root::new(d.path());
        assert!(!crashed(&root), "no hub.json");
        // A process that has ended (reaped, so its pid names nothing of ours).
        let mut gone = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let dead = gone.id();
        gone.wait().unwrap();
        let me = std::process::id();
        let alive = process_start(me);
        for (state, want) in [
            (HubState::Starting, true),
            (HubState::Ready, true),
            (HubState::Draining, true),
            (HubState::Stopping, false),
            (HubState::Failed, false),
        ] {
            with_hub_json(&root, dead, Some(1), state);
            assert_eq!(crashed(&root), want, "{state:?}, process gone");
            with_hub_json(&root, me, alive, state);
            assert!(!crashed(&root), "{state:?}, process alive");
        }
    }

    #[test]
    fn words_and_exits() {
        let cases: Vec<(ConnectError, &str, i32)> = vec![
            (ConnectError::NotRunning("x".into()), "not-running", 3),
            (ConnectError::Start(StartError::NoProgram), "not-running", 3),
            (ConnectError::V2HubRunning { protocol: 3 }, "protocol", 10),
            (
                ConnectError::NotAnswering {
                    pid: Some(7),
                    why: "x".into(),
                },
                "timeout",
                124,
            ),
            (
                ConnectError::Link(LinkError::Unauthenticated("x".into())),
                "unauthenticated",
                5,
            ),
        ];
        for (e, word, exit) in cases {
            assert_eq!((e.word().as_str(), e.exit()), (word, exit), "{e:?}");
        }
        let hung = ConnectError::NotAnswering {
            pid: Some(7),
            why: "no welcome".into(),
        };
        assert!(hung.to_string().contains("hub stop --kill"), "{hung}");
    }
}
