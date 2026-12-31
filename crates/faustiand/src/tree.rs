//! Which agent's process tree a connection comes from (o29j8t, plan/13 decision 3): the hub
//! knows an agent by its process tree, never by what a process says of itself (the hello's
//! `chat`, `FAUSTIAN_CHAT`). Each connection's process, as the system named it at accept
//! (`Conn::peer_pid`), is looked up once when it is let in, and said on the connection
//! ([`faustian_hub_wire::Origin`]): the user's, an agent's (and which chat's), or not known.
//!
//! How, by system ([`Tree::mode`], `hub.metrics`' `tree`):
//! - `chain` (Linux when the cgroup way cannot be had): the process's ancestors, from it up to the hub ([`by_chain`]). Under an agent the
//!   hub started (the same pid and start time) it is that agent's; under the hub but no agent
//!   (the hub's terminals, its own helpers) the user's. One no longer under the hub (a parent
//!   that ended left it to init or a subreaper) is an agent's still when it is in an agent's
//!   process group, or in the hub's own session (the hub leads one: the app starts it with
//!   `setsid`; the agents stay in it, the terminals each start one of their own). Only a
//!   process that both starts a session of its own and is left by its parent gets out; that is
//!   the known limit of this way (plan/19 §4).
//! - `cgroup` (Linux, cgroup v2): before it takes any connection or starts any agent, the hub
//!   moves into a cgroup of its own ([`Tree::take`]: the one it is in when it was delegated to
//!   it, else a scope systemd's user manager makes for it, asked on its user bus) and into a leaf of
//!   it, `hub`. Each agent starts in `agent-<n>` beside it: its process writes itself in between
//!   the fork and the exec, so everything it ever starts is born there, whatever it does to its
//!   parent, group or session ([`by_cgroup`]). The hub's terminals and helpers stay in `hub`:
//!   the user's. Where it cannot (`hub.metrics`' `treeReason`: no cgroup v2, no session bus, the
//!   manager refused, not delegated, an agent's cgroup could not be made), the hub takes the
//!   chain way, and says so; nothing fails for it. Its known limit: the cgroups are the user's,
//!   so an agent that writes its own pid into another one of them on purpose is out (plan/19
//!   §4).
//! - Not yet on macOS and Windows (o29j8t's next PRs): no origin is said there.
//!
//! This PR only says the origin; nothing is refused by it yet.

use faustian_agent::Agent;
use faustian_hub_wire::{Note, Origin};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};

/// How far up a chain is followed: deeper than any real one, so a loop in a bad read ends.
const MAX_DEPTH: usize = 512;

/// A process as the chain walk reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcInfo {
    pub ppid: u32,
    pub pgid: u32,
    pub sid: u32,
    /// When it started, in the system's own unit: with the pid, it names the process (a pid
    /// is used again once its process ended).
    pub start: u64,
}

/// An agent the hub started, as the walk knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub pid: u32,
    pub start: u64,
    pub chat: Option<String>,
}

/// `peer`'s origin by its chain of parents (see the module docs). `read` reads a live process;
/// `None` for one that is gone or cannot be read.
pub fn by_chain(
    peer: u32,
    hub: u32,
    agents: &[Known],
    read: impl Fn(u32) -> Option<ProcInfo>,
) -> Origin {
    let Some(me) = read(peer) else {
        return Origin::Unknown;
    };
    let agent = |a: &Known| Origin::Agent {
        chat: a.chat.clone(),
    };
    let (mut pid, mut info) = (peer, me);
    for _ in 0..MAX_DEPTH {
        if pid == hub {
            return Origin::User;
        }
        if let Some(a) = agents
            .iter()
            .find(|a| a.pid == pid && a.start == info.start)
        {
            return agent(a);
        }
        if info.ppid == 0 || info.ppid == pid {
            break;
        }
        pid = info.ppid;
        match read(pid) {
            Some(i) => info = i,
            // A parent that ended while it was read: what it was cannot be told.
            None => return Origin::Unknown,
        }
    }
    // Not under the hub: left by its parent, or never under it.
    if let Some(a) = agents.iter().find(|a| a.pid == me.pgid) {
        return agent(a);
    }
    let hub_leads = read(hub).is_some_and(|h| h.sid == hub);
    if hub_leads && me.sid == hub {
        return Origin::Agent { chat: None };
    }
    Origin::User
}

/// A process as Linux says it (`/proc/<pid>/stat`).
#[cfg(target_os = "linux")]
pub fn read_proc(pid: u32) -> Option<ProcInfo> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    parse_stat(&stat)
}

/// `/proc/<pid>/stat`'s fields after the program's name (which may hold spaces and parentheses:
/// the last `)` ends it): state, ppid, pgrp, session, …, starttime (the 22nd field).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_stat(stat: &str) -> Option<ProcInfo> {
    let rest = &stat[stat.rfind(')')? + 1..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    Some(ProcInfo {
        ppid: f.get(1)?.parse().ok()?,
        pgid: f.get(2)?.parse().ok()?,
        sid: f.get(3)?.parse().ok()?,
        start: f.get(19)?.parse().ok()?,
    })
}

/// `peer`'s origin by the cgroup it is in (`/proc/<pid>/cgroup`, as `text`): one under the
/// hub's `base`, in `agent-<n>` or below, is agent `n`'s (its chat by `chat_of`, none when
/// unknown); anything else the user's. A text with no cgroup v2 line says unknown.
pub fn by_cgroup(text: &str, base: &str, chat_of: impl Fn(u64) -> Option<String>) -> Origin {
    let Some(path) = text.lines().find_map(|l| l.strip_prefix("0::")) else {
        return Origin::Unknown;
    };
    let Some(rest) = path
        .strip_prefix(base)
        .and_then(|r| r.strip_prefix("/agent-"))
    else {
        return Origin::User;
    };
    let n = rest.split('/').next().and_then(|n| n.parse().ok());
    Origin::Agent {
        chat: n.and_then(chat_of),
    }
}

/// How this hub tells an agent's process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// By the cgroup each agent starts in ([`by_cgroup`]).
    Cgroup,
    /// By the chain of parents ([`by_chain`]).
    Chain,
    /// Not on this system yet: no origin is said.
    None,
}

impl Mode {
    /// `hub.metrics`' `tree`.
    pub fn as_str(self) -> Option<&'static str> {
        match self {
            Mode::Cgroup => Some("cgroup"),
            Mode::Chain => Some("chain"),
            Mode::None => None,
        }
    }
}

/// The agents the hub started, and how their processes are told.
pub struct Tree {
    hub: u32,
    state: Mutex<State>,
    /// What `hub.metrics` says ([`Tree::notes`]): `tree`, `treeReason`.
    mode_note: Note,
    reason_note: Note,
}

struct State {
    mode: Mode,
    /// Why the cgroup way is not used where it could be (`hub.metrics`' `treeReason`).
    reason: Option<&'static str>,
    /// The hub's cgroup (cgroup way): its path, as `/proc/<pid>/cgroup` says it, and its
    /// folder.
    base: Option<(String, PathBuf)>,
    next: u64,
    agents: Vec<Entry>,
}

struct Entry {
    id: u64,
    chat: Option<String>,
    /// Its cgroup's folder (cgroup way), removed once its last process ended.
    dir: Option<PathBuf>,
    /// Once started.
    agent: Option<(Weak<Agent>, Known)>,
}

impl Entry {
    fn ended(&self) -> bool {
        self.agent
            .as_ref()
            .is_some_and(|(a, _)| a.upgrade().is_none_or(|a| a.has_exited()))
    }
}

/// An agent about to start ([`Tree::slot`]): its cgroup's `cgroup.procs` (cgroup way). Given
/// up when dropped before [`Tree::started`].
pub struct Slot<'a> {
    tree: &'a Tree,
    id: u64,
    pub procs: Option<PathBuf>,
    taken: bool,
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        if !self.taken {
            let mut st = self.tree.state.lock().unwrap();
            if let Some(i) = st.agents.iter().position(|e| e.id == self.id) {
                let e = st.agents.remove(i);
                if let Some(d) = e.dir {
                    let _ = std::fs::remove_dir(d);
                }
            }
        }
    }
}

impl Tree {
    /// The chain way on Linux (no cgroup asked for), none elsewhere: a hub made in a test.
    pub fn new() -> Self {
        let mode = if cfg!(target_os = "linux") {
            Mode::Chain
        } else {
            Mode::None
        };
        Self::with(mode, None, None)
    }

    /// This hub's, before it takes any connection or starts any agent: on Linux the hub moves
    /// into a cgroup of its own ([`cgroup::take`]) and each agent starts in one under it;
    /// where it cannot, the chain way, with why.
    pub async fn take() -> Self {
        #[cfg(target_os = "linux")]
        return match cgroup::take().await {
            Ok(base) => Self::with(Mode::Cgroup, None, Some(base)),
            Err(why) => Self::with(Mode::Chain, Some(why), None),
        };
        #[cfg(not(target_os = "linux"))]
        Self::new()
    }

    fn with(mode: Mode, reason: Option<&'static str>, base: Option<(String, PathBuf)>) -> Self {
        Self {
            mode_note: Arc::new(Mutex::new(serde_json::json!(mode.as_str()))),
            reason_note: Arc::new(Mutex::new(serde_json::json!(reason))),
            hub: std::process::id(),
            state: Mutex::new(State {
                mode,
                reason,
                base,
                next: 0,
                agents: Vec::new(),
            }),
        }
    }

    pub fn mode(&self) -> Mode {
        self.state.lock().unwrap().mode
    }

    /// `hub.metrics`' `tree` and `treeReason`, kept as they are ([`Server::note`]).
    ///
    /// [`Server::note`]: faustian_hub_wire::Server::note
    pub fn notes(&self) -> [(&'static str, Note); 2] {
        [
            ("tree", self.mode_note.clone()),
            ("treeReason", self.reason_note.clone()),
        ]
    }

    /// The chain way from now on, and why (an agent's cgroup could not be made or written).
    fn fall_back(&self, st: &mut State, why: &'static str) {
        st.mode = Mode::Chain;
        st.reason = Some(why);
        *self.mode_note.lock().unwrap() = serde_json::json!(st.mode.as_str());
        *self.reason_note.lock().unwrap() = serde_json::json!(why);
    }

    /// A place for an agent about to start for `chat` (none: for no chat). The cgroup way makes
    /// its cgroup, and checks that it can be written as the agent's process will write it;
    /// where it cannot, the hub takes the chain way from then on.
    pub fn slot(&self, chat: Option<&str>) -> Slot<'_> {
        let mut st = self.state.lock().unwrap();
        Self::sweep(&mut st);
        let id = st.next;
        st.next += 1;
        let mut dir = None;
        if st.mode == Mode::Cgroup
            && let Some((_, base)) = &st.base
        {
            let d = base.join(format!("agent-{id}"));
            let made = std::fs::create_dir(&d).and_then(|()| {
                std::fs::OpenOptions::new()
                    .write(true)
                    .open(d.join("cgroup.procs"))
                    .map(drop)
            });
            match made {
                Ok(()) => dir = Some(d),
                Err(_) => {
                    let _ = std::fs::remove_dir(&d);
                    self.fall_back(&mut st, "pre_exec");
                }
            }
        }
        let procs = dir.as_ref().map(|d| d.join("cgroup.procs"));
        st.agents.push(Entry {
            id,
            chat: chat.map(str::to_string),
            dir,
            agent: None,
        });
        Slot {
            tree: self,
            id,
            procs,
            taken: false,
        }
    }

    /// `slot`'s agent started. One whose process cannot be read (it ended already) is known by
    /// its cgroup only.
    pub fn started(&self, mut slot: Slot<'_>, agent: &Arc<Agent>) {
        slot.taken = true;
        let mut st = self.state.lock().unwrap();
        let Some(e) = st.agents.iter_mut().find(|e| e.id == slot.id) else {
            return;
        };
        let pid = agent.pid().unwrap_or(0);
        let start = read(pid).map_or(u64::MAX, |i| i.start);
        e.agent = Some((
            Arc::downgrade(agent),
            Known {
                pid,
                start,
                chat: e.chat.clone(),
            },
        ));
    }

    /// Agents that ended are let go; a cgroup is removed once nothing is left in it (until
    /// then what is left in it is still that agent's).
    fn sweep(st: &mut State) {
        st.agents.retain(|e| {
            if !e.ended() {
                return true;
            }
            match &e.dir {
                Some(d) => std::fs::remove_dir(d)
                    .is_err_and(|err| err.kind() != std::io::ErrorKind::NotFound),
                None => false,
            }
        });
    }

    /// Where `peer` (the process the system named for a connection) is; `None` where this
    /// system has no way yet.
    pub fn origin(&self, peer: Option<u32>) -> Option<Origin> {
        let mut st = self.state.lock().unwrap();
        if st.mode == Mode::None {
            return None;
        }
        let Some(peer) = peer else {
            return Some(Origin::Unknown);
        };
        Self::sweep(&mut st);
        if st.mode == Mode::Cgroup
            && let Some((base, _)) = &st.base
        {
            let Ok(text) = std::fs::read_to_string(format!("/proc/{peer}/cgroup")) else {
                return Some(Origin::Unknown);
            };
            let chat_of = |n: u64| {
                st.agents
                    .iter()
                    .find(|e| e.id == n)
                    .and_then(|e| e.chat.clone())
            };
            return Some(by_cgroup(&text, base, chat_of));
        }
        // An agent that ended is not looked for: its pid may be another process's by now.
        let known: Vec<Known> = st
            .agents
            .iter()
            .filter(|e| !e.ended())
            .filter_map(|e| e.agent.as_ref().map(|(_, k)| k.clone()))
            .collect();
        drop(st);
        Some(by_chain(peer, self.hub, &known, read))
    }
}

impl Default for Tree {
    fn default() -> Self {
        Self::new()
    }
}

fn read(pid: u32) -> Option<ProcInfo> {
    #[cfg(target_os = "linux")]
    return read_proc(pid);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        None
    }
}

/// The hub's own cgroup on Linux (cgroup v2).
#[cfg(target_os = "linux")]
mod cgroup {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    const FS: &str = "/sys/fs/cgroup";
    const SYSTEMD: &str = "org.freedesktop.systemd1";
    const MANAGER_PATH: &str = "/org/freedesktop/systemd1";
    const MANAGER: &str = "org.freedesktop.systemd1.Manager";
    /// How long systemd may take to answer before the hub goes on the chain way: a bus that
    /// never answers must not keep the hub from starting.
    const ANSWER: Duration = Duration::from_secs(10);

    /// The hub's cgroup, its own to make cgroups under: the one it is in when that is so (it was
    /// delegated to it), else a scope systemd's user manager makes for it (`Delegate=yes`).
    /// The hub then moves into a leaf of it, `hub` (a cgroup with cgroups under it has no
    /// processes of its own). Why not, as `hub.metrics` says it: `v1` (no cgroup v2), `no_bus`
    /// (neither systemd's user bus nor a session bus: no systemd user manager, a sandbox), `refused` (the manager said no or
    /// did not answer), `not_delegated` (the scope cannot be written), `move` (the hub could not
    /// move into its leaf).
    pub async fn take() -> Result<(String, PathBuf), &'static str> {
        if !Path::new(FS).join("cgroup.controllers").exists() {
            return Err("v1");
        }
        let mut path = own().ok_or("v1")?;
        if !writable(&folder(&path)) {
            match tokio::time::timeout(ANSWER, ask_systemd()).await {
                Ok(r) => r?,
                Err(_) => return Err("refused"),
            }
            path = own().ok_or("v1")?;
            if !writable(&folder(&path)) {
                return Err("not_delegated");
            }
        }
        let base = folder(&path);
        let leaf = base.join("hub");
        match std::fs::create_dir(&leaf) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err("move"),
        }
        // "0": the process that writes, all its threads.
        std::fs::write(leaf.join("cgroup.procs"), "0").map_err(|_| "move")?;
        Ok((path, base))
    }

    /// This process's cgroup v2 path (`/proc/self/cgroup`'s `0::` line).
    fn own() -> Option<String> {
        let text = std::fs::read_to_string("/proc/self/cgroup").ok()?;
        text.lines()
            .find_map(|l| l.strip_prefix("0::"))
            .map(|p| p.trim_end().to_string())
    }

    fn folder(path: &str) -> PathBuf {
        Path::new(FS).join(path.trim_start_matches('/'))
    }

    /// Whether this process may make cgroups in `dir` and move processes into them.
    fn writable(dir: &Path) -> bool {
        use std::os::unix::ffi::OsStrExt;
        let ok = |p: &Path| {
            std::ffi::CString::new(p.as_os_str().as_bytes())
                // SAFETY: access only reads the path it is given.
                .is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0)
        };
        ok(dir) && ok(&dir.join("cgroup.procs"))
    }

    /// Asks the user's systemd for a scope with this process in it, delegated to it, and waits
    /// for systemd to say its job is done (`JobRemoved`, listened for before the ask).
    async fn ask_systemd() -> Result<(), &'static str> {
        use zbus::message::Type;
        use zbus::{MatchRule, MessageStream, OwnedObjectPath, Variant};
        let conn = user_bus().await?;
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(SYSTEMD)
            .interface(MANAGER)
            .member("JobRemoved")
            .path(MANAGER_PATH)
            .build()
            .map_err(|_| "refused")?;
        let mut removed = MessageStream::for_match_rule(rule, &conn, None)
            .await
            .map_err(|_| "refused")?;
        // systemd sends its job signals only to those that subscribed.
        conn.call_method(Some(SYSTEMD), MANAGER_PATH, Some(MANAGER), "Subscribe", &())
            .await
            .map_err(|_| "refused")?;
        let pid = std::process::id();
        let unit = format!("faustian-hub-{pid}.scope");
        let props: Vec<(&str, Variant)> = vec![
            ("Description", Variant::from("Faustian hub")),
            ("PIDs", Variant::from(vec![pid])),
            ("Delegate", Variant::from(true)),
            ("CollectMode", Variant::from("inactive-or-failed")),
        ];
        let aux: Vec<(&str, Vec<(&str, Variant)>)> = Vec::new();
        let reply = conn
            .call_method(
                Some(SYSTEMD),
                MANAGER_PATH,
                Some(MANAGER),
                "StartTransientUnit",
                &(unit.as_str(), "fail", props, aux),
            )
            .await
            .map_err(|_| "refused")?;
        let job: OwnedObjectPath = reply.body().deserialize().map_err(|_| "refused")?;
        loop {
            let Some(Ok(m)) = next(&mut removed).await else {
                return Err("refused");
            };
            let Ok((_, done, _, result)) = m
                .body()
                .deserialize::<(u32, OwnedObjectPath, String, String)>()
            else {
                continue;
            };
            if done == job {
                return if result == "done" {
                    Ok(())
                } else {
                    Err("refused")
                };
            }
        }
    }

    /// systemd's user bus (`$XDG_RUNTIME_DIR/bus`), else the session bus the environment names: a
    /// session bus of its own (`dbus-run-session`) has no systemd on it.
    async fn user_bus() -> Result<zbus::Connection, &'static str> {
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR")
            && let Ok(stream) = std::os::unix::net::UnixStream::connect(Path::new(&dir).join("bus"))
            && let Ok(conn) = zbus::connection::Builder::unix_stream(stream).build().await
        {
            return Ok(conn);
        }
        zbus::Connection::session().await.map_err(|_| "no_bus")
    }

    async fn next(s: &mut zbus::MessageStream) -> Option<zbus::Result<zbus::Message>> {
        use zbus::export::futures_core::Stream;
        std::future::poll_fn(|cx| std::pin::Pin::new(&mut *s).poll_next(cx)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A process table: pid → (ppid, pgid, sid, start).
    fn table(rows: &[(u32, u32, u32, u32, u64)]) -> HashMap<u32, ProcInfo> {
        rows.iter()
            .map(|&(pid, ppid, pgid, sid, start)| {
                (
                    pid,
                    ProcInfo {
                        ppid,
                        pgid,
                        sid,
                        start,
                    },
                )
            })
            .collect()
    }

    fn agent(pid: u32, start: u64, chat: &str) -> Known {
        Known {
            pid,
            start,
            chat: Some(chat.into()),
        }
    }

    fn of(chat: &str) -> Origin {
        Origin::Agent {
            chat: Some(chat.into()),
        }
    }

    #[test]
    fn a_process_is_an_agents_under_it_and_the_users_under_the_hub_or_outside() {
        // init 1; the user's login session 50 with a terminal 60; the hub 100 leads its own
        // session; agent 200 (chat c1) in its own group of the hub's session; a shell 210
        // under it and a cli 220 under that; the hub's terminal 300 (a session of its own) with
        // a cli 310; the hub's MCP endpoint 400 (a helper, in the hub's session).
        let t = table(&[
            (1, 0, 1, 1, 1),
            (50, 1, 50, 50, 5),
            (60, 50, 60, 50, 6),
            (61, 60, 61, 50, 7),
            (100, 1, 100, 100, 10),
            (200, 100, 200, 100, 20),
            (210, 200, 200, 100, 21),
            (220, 210, 200, 100, 22),
            (300, 100, 300, 300, 30),
            (310, 300, 310, 300, 31),
            (400, 100, 100, 100, 40),
        ]);
        let read = |p: u32| t.get(&p).copied();
        let agents = [agent(200, 20, "c1")];
        assert_eq!(by_chain(220, 100, &agents, read), of("c1"));
        assert_eq!(by_chain(200, 100, &agents, read), of("c1"));
        assert_eq!(
            by_chain(310, 100, &agents, read),
            Origin::User,
            "the hub's terminal"
        );
        assert_eq!(
            by_chain(400, 100, &agents, read),
            Origin::User,
            "the hub's helper"
        );
        assert_eq!(
            by_chain(61, 100, &agents, read),
            Origin::User,
            "the user's terminal"
        );
        assert_eq!(by_chain(100, 100, &agents, read), Origin::User, "the hub");
        assert_eq!(by_chain(999, 100, &agents, read), Origin::Unknown, "gone");
    }

    #[test]
    fn a_process_left_by_its_parent_is_an_agents_by_its_group_or_the_hubs_session() {
        // Under init now: 230 kept the agent's group (a double fork); 240 a group of its own in
        // the hub's session (setpgid, then left); 250 a session of its own (setsid, then
        // left): the known limit, the user's.
        let t = table(&[
            (1, 0, 1, 1, 1),
            (100, 1, 100, 100, 10),
            (200, 100, 200, 100, 20),
            (230, 1, 200, 100, 23),
            (240, 1, 240, 100, 24),
            (250, 1, 250, 250, 25),
        ]);
        let read = |p: u32| t.get(&p).copied();
        let agents = [agent(200, 20, "c1")];
        assert_eq!(by_chain(230, 100, &agents, read), of("c1"));
        assert_eq!(
            by_chain(240, 100, &agents, read),
            Origin::Agent { chat: None }
        );
        assert_eq!(by_chain(250, 100, &agents, read), Origin::User);
    }

    #[test]
    fn the_hubs_session_says_nothing_when_the_hub_does_not_lead_it() {
        // A hub started from a terminal without setsid shares that terminal's session 50: a
        // process left in session 50 is not taken for an agent's by it.
        let t = table(&[
            (1, 0, 1, 1, 1),
            (50, 1, 50, 50, 5),
            (100, 50, 100, 50, 10),
            (240, 1, 240, 50, 24),
        ]);
        let read = |p: u32| t.get(&p).copied();
        assert_eq!(by_chain(240, 100, &[], read), Origin::User);
    }

    #[test]
    fn a_pid_used_again_is_not_the_agent_it_was() {
        // 200 ended and its pid is another process's (started later): not chat c1's.
        let t = table(&[
            (1, 0, 1, 1, 1),
            (100, 1, 100, 100, 10),
            (200, 100, 200, 100, 99),
            (220, 200, 200, 100, 100),
        ]);
        let read = |p: u32| t.get(&p).copied();
        let agents = [agent(200, 20, "c1")];
        assert_eq!(by_chain(220, 100, &agents, read), Origin::User);
    }

    #[test]
    fn a_parent_that_cannot_be_read_says_unknown() {
        let t = table(&[
            (1, 0, 1, 1, 1),
            (100, 1, 100, 100, 10),
            (220, 210, 220, 100, 22),
        ]);
        let read = |p: u32| t.get(&p).copied();
        assert_eq!(by_chain(220, 100, &[], read), Origin::Unknown);
    }

    #[test]
    fn a_process_in_an_agents_cgroup_or_below_is_that_agents_and_any_other_the_users() {
        let base = "/user.slice/user-1000.slice/user@1000.service/app.slice/faustian-hub-9.scope";
        let chat = |n: u64| (n == 3).then(|| "c3".to_string());
        let at = |p: &str| format!("0::{base}{p}\n");
        assert_eq!(by_cgroup(&at("/agent-3"), base, chat), of("c3"));
        assert_eq!(
            by_cgroup(&at("/agent-3/inner/deeper"), base, chat),
            of("c3"),
            "a cgroup the agent made under its own"
        );
        assert_eq!(
            by_cgroup(&at("/agent-7"), base, chat),
            Origin::Agent { chat: None },
            "an agent the hub no longer knows the chat of"
        );
        assert_eq!(
            by_cgroup(&at("/hub"), base, chat),
            Origin::User,
            "a terminal, a helper"
        );
        assert_eq!(
            by_cgroup(
                "0::/user.slice/user-1000.slice/session-2.scope\n",
                base,
                chat
            ),
            Origin::User,
            "the user's own terminal"
        );
        assert_eq!(
            by_cgroup(&format!("0::{base}x/agent-3\n"), base, chat),
            Origin::User,
            "another scope whose name starts the same"
        );
        assert_eq!(
            by_cgroup("12:pids:/x\n1:name=systemd:/y\n", base, chat),
            Origin::Unknown,
            "cgroup v1 only"
        );
    }

    #[test]
    fn linuxs_stat_is_read_past_a_name_with_spaces_and_parentheses() {
        let stat = "4242 (a b) (c)) S 7 4242 4240 0 -1 4194560 100 0 0 0 1 2 0 0 20 0 1 0 \
                    987654 1000 10 18446744073709551615";
        assert_eq!(
            parse_stat(stat),
            Some(ProcInfo {
                ppid: 7,
                pgid: 4242,
                sid: 4240,
                start: 987654
            })
        );
        assert_eq!(parse_stat("4242 (x) S 7"), None);
    }
}
