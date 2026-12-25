//! The start and stop sequence (plan/05 §2.3 "faustiand main", steps 1–3 and 6).
//!
//! ```text
//! 1  open R/run/faustiand.lock, try exclusive lock
//!      held → read hub.json; a live pid → "already running" (exit 0)
//!             a live pid that is stopping → wait for it to let go, then try again
//! 2  crash journal: the previous hub.json not marked `stopping` was an unclean end
//! 3  write hub.json {state: starting}
//! 4  remove a stale socket file (Unix; safe, because we hold the lock)
//!    … the caller listens, loads sessions …
//! 5  hub.ready() → hub.json {state: ready}
//!    … idle policy, `hub stop`, upgrade …
//! 6  hub.stop() → hub.json {state: stopping}, release the lock
//! ```
//!
//! On stop the socket file is left in place: removing it before the lock is released opens a gap
//! in which a client finds no socket, spawns a new hub, and that hub sees the lock still held and
//! gives up (the nbhdjh spike's `serve` had this race, RAPOR §5.2). The next lock holder removes
//! the file instead. A starter that finds the lock held by a hub that is `stopping` waits for it.

use crate::clock::Clock;
use crate::hub_json::{self, HubJson, HubState};
use crate::liveness::pid_alive;
use crate::lock::{HubLock, LockAttempt};
use crate::log::RotatingLog;
use crate::paths::{Root, ensure_private_dir};
use crate::standin;
use std::io;
use std::time::Duration;

/// Starts within this window that ended without `stopping` count towards a crash loop
/// (plan/05 §2.5: 3 within 5 min → safe mode, which is HUB-28's).
pub const CRASH_WINDOW_MS: u64 = 5 * 60 * 1000;
/// The journal keeps at most this many crash times.
pub const CRASHES_KEPT: usize = 16;

/// What this hub says about itself in `hub.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubInfo {
    pub version: String,
    pub build: String,
}

/// How a starter waits for a hub that is stopping.
pub struct StartOpts<'a> {
    pub clock: &'a dyn Clock,
    /// Tries while the lock is held by a live hub in state `stopping`.
    pub stopping_tries: u32,
    /// Called between those tries (the real one sleeps 50 ms; tests release the old hub here).
    pub pause: &'a mut dyn FnMut(),
}

// Made once per process; boxing the owner would only add an allocation.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum Begin {
    /// We hold the lock and are the hub.
    Owner(Hub),
    /// Another live process holds the lock. `pid` and `state` come from its `hub.json`, if it
    /// has written one yet.
    AlreadyRunning {
        pid: Option<u32>,
        state: Option<HubState>,
    },
}

/// The running hub's life-cycle handle. Dropping it releases the lock without writing
/// `stopping`, which the next start counts as a crash; call [`Hub::stop`] for a clean end.
#[derive(Debug)]
pub struct Hub {
    root: Root,
    lock: Option<HubLock>,
    json: HubJson,
}

impl Hub {
    /// Steps 1–4 with the real pause (50 ms, up to 10 s for a stopping hub).
    pub fn begin(root: &Root, info: &HubInfo, clock: &dyn Clock) -> io::Result<Begin> {
        let mut pause = || std::thread::sleep(Duration::from_millis(50));
        Self::begin_with(
            root,
            info,
            StartOpts {
                clock,
                stopping_tries: 200,
                pause: &mut pause,
            },
        )
    }

    pub fn begin_with(root: &Root, info: &HubInfo, opts: StartOpts<'_>) -> io::Result<Begin> {
        let mut tries = 0;
        let lock = loop {
            match HubLock::try_acquire(root)? {
                LockAttempt::Acquired(lock) => break lock,
                LockAttempt::Busy => {
                    let other = hub_json::read(&root.hub_json())?;
                    let live = other.as_ref().filter(|j| pid_alive(j.pid));
                    let stopping = live.is_some_and(|j| j.state == HubState::Stopping);
                    if stopping && tries < opts.stopping_tries {
                        tries += 1;
                        (opts.pause)();
                        continue;
                    }
                    // A dead pid in a held lock's hub.json: a new hub took the lock and has not
                    // written its own file yet.
                    return Ok(Begin::AlreadyRunning {
                        pid: live.map(|j| j.pid),
                        state: live.map(|j| j.state),
                    });
                }
            }
        };

        let now = opts.clock.wall_ms();
        let previous = hub_json::read(&root.hub_json())?;
        let crashes = crash_journal(previous.as_ref(), now);
        let json = HubJson {
            v: hub_json::VERSION,
            pid: std::process::id(),
            version: info.version.clone(),
            build: info.build.clone(),
            protocol: standin::PROTOCOL,
            socket: standin::socket_address(root),
            http_port: None,
            mcp_port: None,
            started: now,
            state: HubState::Starting,
            crashes,
        };
        hub_json::write(&root.hub_json(), &json)?;
        ensure_private_dir(&root.remote_dir())?;
        remove_stale_socket(&json.socket)?;
        Ok(Begin::Owner(Hub {
            root: root.clone(),
            lock: Some(lock),
            json,
        }))
    }

    pub fn root(&self) -> &Root {
        &self.root
    }

    pub fn json(&self) -> &HubJson {
        &self.json
    }

    pub fn state(&self) -> HubState {
        self.json.state
    }

    /// Unclean ends within the crash window, including the one just before this start.
    pub fn recent_crashes(&self) -> usize {
        self.json.crashes.len()
    }

    /// Records the HTTP and MCP ports (`127.0.0.1:0` picks them; plan/05 §2.3 step 4).
    pub fn set_ports(&mut self, http_port: Option<u16>, mcp_port: Option<u16>) -> io::Result<()> {
        self.json.http_port = http_port;
        self.json.mcp_port = mcp_port;
        self.save()
    }

    /// Step 6: listening, sessions loaded; clients waiting in `ensure_running` may go on.
    pub fn ready(&mut self) -> io::Result<()> {
        self.set_state(HubState::Ready)
    }

    /// `ready` → `draining` for an upgrade (plan/05 §2.4).
    pub fn set_state(&mut self, state: HubState) -> io::Result<()> {
        self.json.state = state;
        self.save()
    }

    /// Opens `R/remote/hub.log` with the plan's rotation.
    pub fn open_log(&self) -> io::Result<RotatingLog> {
        RotatingLog::open(self.root.log_file())
    }

    /// A clean end: `hub.json` says `stopping`, then the lock goes. Close the listener first.
    pub fn stop(mut self) -> io::Result<()> {
        let r = self.set_state(HubState::Stopping);
        if let Some(lock) = self.lock.take() {
            lock.release();
        }
        r
    }

    fn save(&self) -> io::Result<()> {
        hub_json::write(&self.root.hub_json(), &self.json)
    }
}

/// The crash times to carry into the new `hub.json`. A previous hub that wrote `stopping` ended
/// cleanly and breaks the streak; one that did not adds its start time.
pub fn crash_journal(previous: Option<&HubJson>, now_ms: u64) -> Vec<u64> {
    let Some(prev) = previous else {
        return Vec::new();
    };
    if prev.state == HubState::Stopping {
        return Vec::new();
    }
    let mut v: Vec<u64> = prev
        .crashes
        .iter()
        .copied()
        .chain(std::iter::once(prev.started))
        .filter(|t| now_ms.saturating_sub(*t) <= CRASH_WINDOW_MS)
        .collect();
    v.sort_unstable();
    v.dedup();
    let extra = v.len().saturating_sub(CRASHES_KEPT);
    v.drain(..extra);
    v
}

/// Removes a socket file left by a hub that died (we hold the lock, so nobody listens on it).
/// Only a socket is removed; anything else at that path is an error for the caller to report.
fn remove_stale_socket(address: &str) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        let path = std::path::Path::new(address);
        match std::fs::symlink_metadata(path) {
            Ok(m) if m.file_type().is_socket() => std::fs::remove_file(path),
            Ok(_) => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{address} exists and is not a socket"),
            )),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
    #[cfg(not(unix))]
    {
        // A named pipe ends with its server; there is never a stale one to remove.
        let _ = address;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prev(state: HubState, started: u64, crashes: Vec<u64>) -> HubJson {
        HubJson {
            v: 1,
            pid: 1,
            version: String::new(),
            build: String::new(),
            protocol: 4,
            socket: String::new(),
            http_port: None,
            mcp_port: None,
            started,
            state,
            crashes,
        }
    }

    #[test]
    fn crash_journal_counts_unclean_ends_in_the_window() {
        let now = 10 * 60 * 1000;
        assert!(crash_journal(None, now).is_empty());
        // A clean end clears the streak.
        assert!(
            crash_journal(Some(&prev(HubState::Stopping, now - 1, vec![now - 2])), now).is_empty()
        );
        // Any other state was a crash: its start joins the list.
        for s in [HubState::Starting, HubState::Ready, HubState::Draining] {
            assert_eq!(
                crash_journal(Some(&prev(s, now - 1_000, vec![now - 2_000])), now),
                [now - 2_000, now - 1_000]
            );
        }
        // Older than 5 min falls out.
        assert_eq!(
            crash_journal(
                Some(&prev(
                    HubState::Ready,
                    now - 1_000,
                    vec![now - CRASH_WINDOW_MS - 1, now - CRASH_WINDOW_MS]
                )),
                now
            ),
            [now - CRASH_WINDOW_MS, now - 1_000]
        );
    }

    #[test]
    fn crash_journal_is_bounded() {
        let now = 1_000_000;
        let many: Vec<u64> = (0..40).map(|i| now - i).collect();
        let v = crash_journal(Some(&prev(HubState::Ready, now, many)), now);
        assert_eq!(v.len(), CRASHES_KEPT);
        assert_eq!(*v.last().unwrap(), now, "the newest are kept");
    }
}
