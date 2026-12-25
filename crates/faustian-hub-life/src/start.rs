//! The start and stop sequence (plan/05 §2.3 "faustiand main", steps 1–3 and 6).
//!
//! ```text
//! 1  open R/run/faustiand.lock (a plain file in an owner-only run/), try exclusive lock
//!      held → read hub.json; the same live process (pid + start time), settled
//!             → "already running" (exit 0)
//!             stopping, no file yet, or a dead pid → wait a little, then try again
//! 2  check the folders; dial the address: something answers → refuse; a stale socket → remove
//!    (Unix; safe, because we hold the lock). Nothing is written before this passes.
//! 3  crash journal: a previous hub that reached `ready` and ended without `stopping` crashed
//! 4  write hub.json {state: starting}
//!    … the caller listens, loads sessions (dropping the Hub now writes `stopping`) …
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
use crate::liveness::{process_start, same_process};
use crate::lock::{HubLock, LockAttempt};
use crate::log::RotatingLog;
use crate::paths::{Root, check_private_dir, ensure_private_dir};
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
    /// Tries while the lock is busy but no live hub has settled in it (it is stopping, has not
    /// written `hub.json` yet, or is a dead hub's copy held by a child mid-spawn).
    pub busy_tries: u32,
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

/// The running hub's life-cycle handle. Dropping it releases the lock; after `ready` it does so
/// without writing `stopping`, which the next start counts as a crash. Call [`Hub::stop`] for a
/// clean end.
#[derive(Debug)]
pub struct Hub {
    root: Root,
    lock: Option<HubLock>,
    json: HubJson,
}

impl Hub {
    /// Steps 1–4 with the real pause (50 ms, up to 10 s while the lock is held by no live,
    /// settled hub).
    pub fn begin(root: &Root, info: &HubInfo, clock: &dyn Clock) -> io::Result<Begin> {
        let mut pause = || std::thread::sleep(Duration::from_millis(50));
        Self::begin_with(
            root,
            info,
            StartOpts {
                clock,
                busy_tries: 200,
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
                    let live = other.as_ref().filter(|j| same_process(j.pid, j.pid_start));
                    // Settled: a live hub that is starting, ready or draining. Otherwise the
                    // holder is a hub that is stopping, a new hub that has not written its file
                    // yet, or a killed hub's copy in a child mid-spawn: all let go soon.
                    let settled = live.is_some_and(|j| j.state != HubState::Stopping);
                    if !settled && tries < opts.busy_tries {
                        tries += 1;
                        (opts.pause)();
                        continue;
                    }
                    return Ok(Begin::AlreadyRunning {
                        pid: live.map(|j| j.pid),
                        state: live.map(|j| j.state),
                    });
                }
            }
        };

        // Everything that can refuse the start happens before hub.json is written, so a refused
        // start leaves the previous file (and its crash journal) as it was.
        check_private_dir(root.path(), false)?;
        ensure_private_dir(&root.remote_dir())?;
        check_private_dir(&root.remote_dir(), true)?;
        hub_json::remove_orphan_temps(&root.hub_json())?;
        let previous = hub_json::read(&root.hub_json())?;
        let address = root.address_text();
        clear_address(&address)?;

        let now = opts.clock.wall_ms();
        let pid = std::process::id();
        let json = HubJson {
            v: hub_json::VERSION,
            pid,
            pid_start: process_start(pid),
            version: info.version.clone(),
            build: info.build.clone(),
            protocol: faustian_proto::PROTOCOL,
            socket: address,
            http_port: None,
            mcp_port: None,
            started: now,
            state: HubState::Starting,
            crashes: crash_journal(previous.as_ref(), now),
        };
        hub_json::write(&root.hub_json(), &json)?;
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
    pub fn stop(self) -> io::Result<()> {
        self.stop_with(|_| {})
    }

    /// [`Hub::stop`], calling `between` after `stopping` is written and before the lock is
    /// released (tests check that order).
    #[doc(hidden)]
    pub fn stop_with(mut self, between: impl FnOnce(&Hub)) -> io::Result<()> {
        let r = self.set_state(HubState::Stopping);
        between(&self);
        if let Some(lock) = self.lock.take() {
            lock.release();
        }
        r
    }

    fn save(&self) -> io::Result<()> {
        hub_json::write(&self.root.hub_json(), &self.json)
    }
}

impl Drop for Hub {
    /// A hub dropped while still `starting` never came up (its caller failed to listen or load):
    /// say `stopping` so it is not shown as starting nor counted as a crash. A hub dropped after
    /// `ready` keeps its state, which the next start counts as a crash. The lock goes either way.
    fn drop(&mut self) {
        if self.lock.is_some() && self.json.state == HubState::Starting {
            self.json.state = HubState::Stopping;
            let _ = self.save();
        }
    }
}

/// The crash times to carry into the new `hub.json`.
/// - A previous hub that wrote `stopping` ended cleanly and breaks the streak.
/// - One that reached `ready` (or `draining`) and ended without `stopping` crashed: its start
///   time joins the list.
/// - One still `starting` never came up: nothing is added (a failed start is not a crash, so a
///   stray file cannot walk the count to safe mode), and the earlier entries are carried.
///
/// Entries older than the window, or later than now (the clock was set back), fall out.
pub fn crash_journal(previous: Option<&HubJson>, now_ms: u64) -> Vec<u64> {
    let Some(prev) = previous else {
        return Vec::new();
    };
    let this_one = match prev.state {
        HubState::Stopping => return Vec::new(),
        HubState::Starting => None,
        HubState::Ready | HubState::Draining => Some(prev.started),
    };
    let mut v: Vec<u64> = prev
        .crashes
        .iter()
        .copied()
        .chain(this_one)
        .filter(|t| *t <= now_ms && now_ms - *t <= CRASH_WINDOW_MS)
        .collect();
    v.sort_unstable();
    v.dedup();
    let extra = v.len().saturating_sub(CRASHES_KEPT);
    v.drain(..extra);
    v
}

/// Makes the hub's address free to listen on, or refuses the start.
///
/// We hold the lock, so no hub that follows the rules listens there. But one might anyway (its
/// `faustiand.lock` was deleted under it, or something else took the name), and removing its
/// socket would cut it off from every client. So the address is dialled first:
/// - Unix: a socket that accepts → refuse (`AddrInUse`); one that refuses or is gone → stale,
///   removed. Anything other than a socket at the path → refuse (`AlreadyExists`), untouched.
/// - Windows: a pipe of that name that exists (open succeeds, is busy, or is someone else's) →
///   refuse. A pipe ends with its server, so there is never a stale one to remove.
fn clear_address(address: &str) -> io::Result<()> {
    let answering = || {
        io::Error::new(
            io::ErrorKind::AddrInUse,
            format!(
                "something already answers at {address}: another hub may be running without its lock (was run/faustiand.lock removed?). Not starting; stop that hub first."
            ),
        )
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        let path = std::path::Path::new(address);
        match std::fs::symlink_metadata(path) {
            Ok(m) if m.file_type().is_socket() => {
                match std::os::unix::net::UnixStream::connect(path) {
                    Ok(_) => Err(answering()),
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
                        ) =>
                    {
                        std::fs::remove_file(path)
                    }
                    Err(e) => Err(io::Error::new(
                        e.kind(),
                        format!("cannot tell whether {address} is still in use: {e}"),
                    )),
                }
            }
            Ok(_) => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{address} exists and is not a socket; remove it and start again"),
            )),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
    #[cfg(windows)]
    {
        const ERROR_FILE_NOT_FOUND: i32 = 2;
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(address)
        {
            Ok(_) => Err(answering()),
            Err(e) if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND) => Ok(()),
            // ERROR_PIPE_BUSY (231), ERROR_ACCESS_DENIED (5) and the rest: a pipe is there.
            Err(_) => Err(answering()),
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (address, answering);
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
            pid_start: None,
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
        // A hub that came up and ended without `stopping` crashed: its start joins the list.
        for s in [HubState::Ready, HubState::Draining] {
            assert_eq!(
                crash_journal(Some(&prev(s, now - 1_000, vec![now - 2_000])), now),
                [now - 2_000, now - 1_000]
            );
        }
        // A start that never came up is not a crash; earlier ones are carried.
        assert_eq!(
            crash_journal(
                Some(&prev(HubState::Starting, now - 1_000, vec![now - 2_000])),
                now
            ),
            [now - 2_000]
        );
        // Entries after now (the clock was set back) fall out.
        assert_eq!(
            crash_journal(
                Some(&prev(HubState::Ready, now - 1_000, vec![now + 60_000])),
                now
            ),
            [now - 1_000]
        );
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
