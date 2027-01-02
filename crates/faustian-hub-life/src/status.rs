//! What `faustian hub status --json` prints, read from `hub.json` without connecting.
//!
//! It never takes the lock: a status probe holding it for even a moment could make a starter
//! racing it see "busy" and give up. Liveness comes from `hub.json`'s pid instead (a hint, see
//! [`crate::liveness`]). Clients, sessions and phones need the hub's `hub.status` op over the wire
//! (faustian-link); this file-level status is what is known even when the hub does not answer.
//!
//! The document follows the CLI's JSON rules (plan/11 §5.2: `v`, `type`, `ok`).

use crate::clock::Clock;
use crate::hub_json::{self, HubState};
use crate::liveness::same_process;
use crate::paths::Root;
use serde::Serialize;
use std::io;

/// The CLI output schema version (stand-in for `faustian_proto::CLI_SCHEMA`).
pub const CLI_SCHEMA: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HubStatus {
    pub v: u32,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub ok: bool,
    pub running: bool,
    /// `starting | ready | draining` while running; `stopping` (or `failed`, a start that
    /// failed) while that hub is still exiting (`running: false`); `stopped` when its process is
    /// gone.
    pub state: String,
    /// A `hub.json` is there but its process is gone without having written `stopping` or
    /// `failed`: the last hub crashed (or was killed), also while still starting. Counted in
    /// `crashes` already.
    pub stale: bool,
    pub pid: Option<u32>,
    pub version: Option<String>,
    pub build: Option<String>,
    pub protocol: Option<u32>,
    pub socket: Option<String>,
    pub http_port: Option<u16>,
    pub mcp_port: Option<u16>,
    pub started: Option<u64>,
    pub uptime_ms: Option<u64>,
    pub crashes: Vec<u64>,
    /// [`crate::start::CRASH_LOOP`] or more unclean ends within the crash window: what HUB-28's
    /// safe mode acts on.
    pub crash_loop: bool,
    pub root: String,
    pub lock_file: String,
    pub hub_json: String,
    pub log_file: String,
}

impl HubStatus {
    pub fn read(root: &Root, clock: &dyn Clock) -> io::Result<Self> {
        let json = hub_json::read(&root.hub_json())?;
        let alive = json
            .as_ref()
            .is_some_and(|j| same_process(j.pid, j.pid_start));
        let j = json.as_ref();
        // A hub that wrote `stopping` (or `failed`) takes nothing new; for a client it is gone.
        let ended = |j: &crate::HubJson| matches!(j.state, HubState::Stopping | HubState::Failed);
        let running = alive && j.is_some_and(|j| !ended(j));
        let stale = j.is_some_and(|j| !alive && !ended(j));
        // A hub that died without saying so is a crash the next start will count: show it now.
        let crashes = match j {
            Some(j) if stale => crate::start::crash_journal(Some(j), clock.wall_ms()),
            Some(j) => j.crashes.clone(),
            None => Vec::new(),
        };
        Ok(Self {
            v: CLI_SCHEMA,
            kind: "hub.status",
            ok: true,
            running,
            state: match j {
                Some(j) if alive => j.state.as_str().to_string(),
                _ => "stopped".into(),
            },
            stale,
            crash_loop: crate::start::crash_loop(&crashes),
            pid: j.filter(|_| alive).map(|j| j.pid),
            version: j.map(|j| j.version.clone()),
            build: j.map(|j| j.build.clone()),
            protocol: j.map(|j| j.protocol),
            socket: j.map(|j| j.socket.clone()),
            http_port: j.filter(|_| running).and_then(|j| j.http_port),
            mcp_port: j.filter(|_| running).and_then(|j| j.mcp_port),
            started: j.map(|j| j.started),
            uptime_ms: j
                .filter(|_| running)
                .map(|j| clock.wall_ms().saturating_sub(j.started)),
            crashes,
            root: root.path().display().to_string(),
            lock_file: root.lock_file().display().to_string(),
            hub_json: root.hub_json().display().to_string(),
            log_file: root.log_file().display().to_string(),
        })
    }

    /// The human form.
    pub fn text(&self) -> String {
        let mut s = String::new();
        if self.running {
            s.push_str(&format!(
                "Faustian's hub is {} (pid {}).\n",
                self.state,
                self.pid.unwrap_or_default()
            ));
            if let Some(v) = &self.version {
                s.push_str(&format!(
                    "  version   {v} ({})\n",
                    self.build.as_deref().unwrap_or("")
                ));
            }
            if let Some(ms) = self.uptime_ms {
                s.push_str(&format!("  up        {}\n", human_duration(ms)));
            }
            if let Some(sock) = &self.socket {
                s.push_str(&format!("  socket    {sock}\n"));
            }
        } else if self.state == "stopping" {
            s.push_str(&format!(
                "Faustian's hub is stopping (pid {}).\n",
                self.pid.unwrap_or_default()
            ));
        } else if self.state == "failed" {
            s.push_str(&format!(
                "Faustian's hub failed to start and is ending (pid {}).\n",
                self.pid.unwrap_or_default()
            ));
        } else if self.stale {
            s.push_str(
                "Faustian's hub is not running. The last one ended without stopping cleanly.\n",
            );
        } else {
            s.push_str("Faustian's hub is not running.\n");
        }
        if !self.crashes.is_empty() {
            s.push_str(&format!(
                "  crashes   {} in the last 5 minutes\n",
                self.crashes.len()
            ));
        }
        if self.crash_loop {
            s.push_str("  crash loop yes\n");
        }
        s.push_str(&format!("  data      {}\n", self.root));
        s.push_str(&format!("  log       {}\n", self.log_file));
        s
    }
}

fn human_duration(ms: u64) -> String {
    let s = ms / 1000;
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min {} s", s / 60, s % 60),
        _ => format!("{} h {} min", s / 3600, (s / 60) % 60),
    }
}
