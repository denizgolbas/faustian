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
//! `ready` or `draining` for a process that is gone. A hub that stopped on purpose (`stopping`:
//! `faustian hub stop`, idle exit, an upgrade's old hub) is not started again by a client that
//! merely stayed connected; the link keeps dialling with its back-off and finds the next hub
//! whoever starts it. The link then re-opens every subscription with `since` (faustian-link's
//! reconnect rule): the same hub replays what was missed; a new hub (new epoch) answers `reset`.
//!
//! Calls, subscriptions, back-pressure and reconnect are faustian-link's; this crate adds the
//! start and the policy around it, and nothing to the wire.

use crate::start::{StartError, Starter};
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
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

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
        }
    }

    pub fn may_start(mut self, on: bool) -> Self {
        self.may_start = on;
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
    /// Starting from inside a dial is armed after the first connection: before it,
    /// [`ensure_running`] runs the start itself and reports its errors as they are.
    armed: AtomicBool,
    /// Dials made (the first connection's, and every reconnect's).
    dials: AtomicU64,
}

impl Dial for LocalDial {
    fn dial(&self) -> DialFuture<'_> {
        Box::pin(async move {
            self.dials.fetch_add(1, Ordering::Relaxed);
            match self.target.dial().await {
                Err(LinkError::NotRunning(why)) if self.armed.load(Ordering::Acquire) => {
                    let Some(starter) = self.starter.as_ref().filter(|s| crashed(&s.root)) else {
                        return Err(LinkError::NotRunning(why));
                    };
                    match starter.start(|| self.target.dial()).await {
                        Ok(r) => r,
                        // Retryable: the link backs off and dials (and so starts) again.
                        Err(e) => Err(LinkError::NotRunning(format!("{why}; {e}"))),
                    }
                }
                r => r,
            }
        })
    }

    fn is_local(&self) -> bool {
        true
    }
}

/// The root's last hub ended without saying `stopping`: `hub.json` names a process that is gone
/// while `starting`, `ready` or `draining`. No file, an unreadable one, or any other state: not a
/// crash, so a reconnect does not start a hub. That includes `failed` (#155's next push): like
/// `stopping`, the hub let go, and only an explicit `ensure_running` starts the next one (the new
/// process waits for the lock in faustian-hub-life, then takes over).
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
        armed: AtomicBool::new(false),
        dials: AtomicU64::new(0),
    });
    let mut lo = opts.link.clone();
    lo.target = Target::Custom(dial.clone());
    lo.cookie = Some(opts.root.data_root().cookie());

    let link = match connect_once(&lo, opts.welcome_timeout).await {
        Ok(link) => link,
        Err(LinkError::NotRunning(why)) => {
            let Some(starter) = &dial.starter else {
                return Err(ConnectError::NotRunning(why));
            };
            match starter
                .start(|| connect_once(&lo, opts.welcome_timeout))
                .await
            {
                Ok(Ok(link)) => link,
                Ok(Err(e)) => return Err(classify(e, &opts.root)),
                Err(e) => return Err(ConnectError::Start(e)),
            }
        }
        Err(e) => return Err(classify(e, &opts.root)),
    };
    let protocol = link.hub().protocol;
    if protocol < opts.min_protocol {
        link.close().await;
        return Err(ConnectError::V2HubRunning { protocol });
    }
    dial.armed.store(true, Ordering::Release);
    Ok((link, dial))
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

    /// `faustian call <op> <json>`.
    pub async fn call_raw(&self, op: &str, args: Value) -> Result<Value, LinkError> {
        self.link.call_raw(op, args, None).await
    }

    /// A call with typed arguments and result.
    pub async fn call<A: Serialize, T: DeserializeOwned>(
        &self,
        op: &str,
        args: A,
    ) -> Result<T, LinkError> {
        self.link.call(op, args).await
    }

    /// `chat.subscribe {chat}`: the first page, and the chat's deltas, resumed by `seq` after a
    /// drop ([`faustian_link::StreamItem`]).
    pub async fn subscribe_chat(&self, chat: &str) -> Result<(Value, EventStream), LinkError> {
        self.link.subscribe(Subscription::chat(chat)).await
    }

    /// Closes the connection.
    pub async fn close(&self) {
        self.link.close().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
