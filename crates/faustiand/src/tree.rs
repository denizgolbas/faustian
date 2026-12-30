//! Which agent's process tree a connection comes from (o29j8t, plan/13 decision 3): the hub
//! knows an agent by its process tree, never by what a process says of itself (the hello's
//! `chat`, `FAUSTIAN_CHAT`). Each connection's process, as the system named it at accept
//! (`Conn::peer_pid`), is looked up once when it is let in, and said on the connection
//! ([`faustian_hub_wire::Origin`]): the user's, an agent's (and which chat's), or not known.
//!
//! How, by system ([`Tree::mode`], `hub.metrics`' `tree`):
//! - `chain`: the process's ancestors, from it up to the hub ([`by_chain`]). Under an agent the
//!   hub started (the same pid and start time) it is that agent's; under the hub but no agent
//!   (the hub's terminals, its own helpers) the user's. One no longer under the hub (a parent
//!   that ended left it to init or a subreaper) is an agent's still when it is in an agent's
//!   process group, or in the hub's own session (the hub leads one: the app starts it with
//!   `setsid`; the agents stay in it, the terminals each start one of their own). Only a
//!   process that both starts a session of its own and is left by its parent gets out; that is
//!   the known limit of this way (plan/19 §4).
//! - Not yet on macOS and Windows (o29j8t's next PRs): no origin is said there.
//!
//! This PR only says the origin; nothing is refused by it yet.

use faustian_agent::Agent;
use faustian_hub_wire::Origin;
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

/// How this hub tells an agent's process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// By the chain of parents ([`by_chain`]).
    Chain,
    /// Not on this system yet: no origin is said.
    None,
}

impl Mode {
    /// `hub.metrics`' `tree`.
    pub fn as_str(self) -> Option<&'static str> {
        match self {
            Mode::Chain => Some("chain"),
            Mode::None => None,
        }
    }
}

/// The agents the hub started, and how their processes are told.
pub struct Tree {
    hub: u32,
    mode: Mode,
    agents: Mutex<Vec<Entry>>,
}

struct Entry {
    agent: Weak<Agent>,
    known: Known,
}

impl Tree {
    /// This hub's: the way its system has.
    pub fn new() -> Self {
        let mode = if cfg!(target_os = "linux") {
            Mode::Chain
        } else {
            Mode::None
        };
        Self::with(std::process::id(), mode)
    }

    fn with(hub: u32, mode: Mode) -> Self {
        Self {
            hub,
            mode,
            agents: Mutex::new(Vec::new()),
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// An agent started for `chat` (none: for no chat). One whose process cannot be read (it
    /// ended already) is not kept.
    pub fn started(&self, agent: &Arc<Agent>, chat: Option<&str>) {
        let Some(pid) = agent.pid() else { return };
        let Some(info) = read(pid) else { return };
        self.agents.lock().unwrap().push(Entry {
            agent: Arc::downgrade(agent),
            known: Known {
                pid,
                start: info.start,
                chat: chat.map(str::to_string),
            },
        });
    }

    /// Where `peer` (the process the system named for a connection) is; `None` where this
    /// system has no way yet.
    pub fn origin(&self, peer: Option<u32>) -> Option<Origin> {
        if self.mode == Mode::None {
            return None;
        }
        let Some(peer) = peer else {
            return Some(Origin::Unknown);
        };
        let known: Vec<Known> = {
            let mut agents = self.agents.lock().unwrap();
            // An agent that ended is not kept: its pid may be another process's by now.
            agents.retain(|e| e.agent.upgrade().is_some_and(|a| !a.has_exited()));
            agents.iter().map(|e| e.known.clone()).collect()
        };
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
