//! The start and stop sequence (plan/05 §2.3 "faustiand main", steps 1–3 and 6).
//!
//! ```text
//! 1  open R/run/faustiand.lock (a plain file in an owner-only run/), try exclusive lock
//!      held → read hub.json; the same live process (pid + start time), settled
//!             → "already running" (exit 0)
//!             stopping/failed, no file yet, or a dead pid → wait a little, then try again
//! 2  check the folders (the root resolved, and those above it); hub.json naming a live hub
//!    that is starting/ready/draining → refuse (its lock file was deleted); dial the address
//!    for up to 200 ms: still answering → refuse; refused → a stale socket, remove it (Unix;
//!    safe, because we hold the lock). Nothing is written before this passes.
//! 3  crash journal: a previous hub that ended without writing `stopping` or `failed` crashed
//! 4  write hub.json {state: starting}
//!    … the caller listens, loads sessions (dropping the Hub now writes `failed`) …
//! 5  hub.ready() → hub.json {state: ready}
//!    … idle policy, `hub stop`, upgrade …
//! 6  hub.stop() → hub.json {state: stopping} (`failed` if never ready), release the lock
//! ```
//!
//! On stop the socket file is left in place: removing it before the lock is released opens a gap
//! in which a client finds no socket, spawns a new hub, and that hub sees the lock still held and
//! gives up (the nbhdjh spike's `serve` had this race, RAPOR §5.2). The next lock holder removes
//! the file instead. A starter that finds the lock held by a hub that is `stopping` (or `failed`)
//! waits for it.

use crate::clock::Clock;
use crate::hub_json::{self, HubJson, HubState};
use crate::liveness::{process_start, same_process};
use crate::lock::{HubLock, LockAttempt};
use crate::log::RotatingLog;
use crate::paths::{Root, check_private_dir, ensure_private_dir};
use std::io;
use std::time::Duration;

/// Starts within this window that ended without `stopping` or `failed` count towards a crash loop
/// (plan/05 §2.5: 3 within 5 min → safe mode, which is HUB-28's).
pub const CRASH_WINDOW_MS: u64 = 5 * 60 * 1000;
/// The journal keeps at most this many crash times.
pub const CRASHES_KEPT: usize = 16;
/// Unclean ends within the window that make a crash loop (plan/05 §2.5; HUB-28 acts on it).
pub const CRASH_LOOP: usize = 3;
/// How long a start keeps dialling an address that answers before it refuses to start.
pub const DIAL_WINDOW: Duration = Duration::from_millis(200);
/// The real pause between those dials.
pub const DIAL_STEP: Duration = Duration::from_millis(5);
/// Dials at most, whatever the clock says (a clock that does not move cannot loop forever).
const MAX_DIALS: u32 = 41;

/// Whether a crash journal is a crash loop.
pub fn crash_loop(crashes: &[u64]) -> bool {
    crashes.len() >= CRASH_LOOP
}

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
    /// Called between dials of an address that still answers (the real one sleeps
    /// [`DIAL_STEP`]; tests advance a fake clock or end a child here).
    pub dial_pause: &'a mut dyn FnMut(),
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
/// without writing `stopping`, which the next start counts as a crash (before `ready` it writes
/// `failed`). Call [`Hub::stop`] for a clean end.
#[derive(Debug)]
pub struct Hub {
    root: Root,
    lock: Option<HubLock>,
    json: HubJson,
    /// Reached `ready` at least once.
    came_up: bool,
}

impl Hub {
    /// Steps 1–4 with the real pause (50 ms, up to 10 s while the lock is held by no live,
    /// settled hub).
    pub fn begin(root: &Root, info: &HubInfo, clock: &dyn Clock) -> io::Result<Begin> {
        let mut pause = || std::thread::sleep(Duration::from_millis(50));
        let mut dial_pause = || std::thread::sleep(DIAL_STEP);
        Self::begin_with(
            root,
            info,
            StartOpts {
                clock,
                busy_tries: 200,
                pause: &mut pause,
                dial_pause: &mut dial_pause,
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
                    // holder is a hub that is stopping or failed, a new hub that has not written
                    // its file yet, or a killed hub's copy in a child mid-spawn: all let go soon.
                    let settled = live
                        .is_some_and(|j| !matches!(j.state, HubState::Stopping | HubState::Failed));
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
        check_root_chain(root.path())?;
        ensure_private_dir(&root.remote_dir())?;
        check_private_dir(&root.remote_dir(), true)?;
        hub_json::remove_orphan_temps(&root.hub_json())?;
        let previous = hub_json::read(&root.hub_json())?;
        refuse_live_hub(previous.as_ref())?;
        let address = root.address_text();
        clear_address(&address, opts.clock, opts.dial_pause)?;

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
            came_up: false,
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
        if matches!(state, HubState::Ready | HubState::Draining) {
            self.came_up = true;
        }
        self.json.state = state;
        self.save()
    }

    /// Unclean ends within the crash window make a crash loop (HUB-28's safe mode).
    pub fn crash_loop(&self) -> bool {
        crash_loop(&self.json.crashes)
    }

    /// Opens `R/remote/hub.log` with the plan's rotation.
    pub fn open_log(&self) -> io::Result<RotatingLog> {
        RotatingLog::open(self.root.log_file())
    }

    /// A clean end: `hub.json` says `stopping`, then the lock goes. Close the listener first.
    /// A hub that never reached `ready` says `failed` instead: only a hub that came up and
    /// stopped cleanly clears the crash journal.
    pub fn stop(self) -> io::Result<()> {
        self.stop_with(|_| {})
    }

    /// [`Hub::stop`], calling `between` after `stopping` is written and before the lock is
    /// released (tests check that order).
    #[doc(hidden)]
    pub fn stop_with(mut self, between: impl FnOnce(&Hub)) -> io::Result<()> {
        let end = if self.came_up {
            HubState::Stopping
        } else {
            HubState::Failed
        };
        let r = self.set_state(end);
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
    /// A hub dropped while still `starting` never came up (its caller failed to listen or load,
    /// a handled error): say `failed`, so it is not shown as starting, not counted as a crash,
    /// and the crash journal is carried. A hub dropped after `ready` keeps its state, which the
    /// next start counts as a crash. The lock goes either way.
    fn drop(&mut self) {
        if self.lock.is_some() && self.json.state == HubState::Starting {
            self.json.state = HubState::Failed;
            let _ = self.save();
        }
    }
}

/// The crash times to carry into the new `hub.json` (we hold the lock, so the previous writer
/// is gone).
/// - `stopping`: a hub that came up and stopped cleanly. The only outcome that clears the list.
/// - `failed`: a start that failed with a handled error. Not a crash; the list is carried.
/// - `starting`, `ready`, `draining`: the process died without saying so (killed, aborted,
///   crashed), whether or not it had come up. A crash: its start time joins the list.
///
/// A refused start (address in use, folder refused, lock busy) writes nothing, so it neither
/// adds nor clears. Entries older than the window, or later than now (the clock was set back),
/// fall out.
pub fn crash_journal(previous: Option<&HubJson>, now_ms: u64) -> Vec<u64> {
    let Some(prev) = previous else {
        return Vec::new();
    };
    let this_one = match prev.state {
        HubState::Stopping => return Vec::new(),
        HubState::Failed => None,
        HubState::Starting | HubState::Ready | HubState::Draining => Some(prev.started),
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

/// Refuses the start when `hub.json` names a live hub of ours that is starting, ready or
/// draining, even though we got the lock: its lock file was deleted under it. (Our own pid is
/// skipped: a process never restarts as itself, and in-process tests drop and restart hubs.)
fn refuse_live_hub(previous: Option<&HubJson>) -> io::Result<()> {
    let Some(p) = previous else { return Ok(()) };
    let active = matches!(
        p.state,
        HubState::Starting | HubState::Ready | HubState::Draining
    );
    if active && p.pid != std::process::id() && same_process(p.pid, p.pid_start) {
        return Err(io::Error::new(
            io::ErrorKind::ResourceBusy,
            format!(
                "hub.json names a hub that is still {} (pid {}), but its run/faustiand.lock is gone. Not starting a second one; stop that hub first.",
                p.state.as_str(),
                p.pid
            ),
        ));
    }
    Ok(())
}

/// Checks the data root as it really is: the root after resolving links (a root that is a link
/// is fine if its target passes) must be ours and not writable by others, and no folder above
/// it, up to the user's home (or the file system root if the home is not above it), may be
/// writable by group or others without the sticky bit: whoever can write there could swap the
/// folder under us. Nothing is changed; the error says how to fix it. Windows: only the root's
/// own checks of [`check_private_dir`] apply (no modes there).
pub fn check_root_chain(root: &std::path::Path) -> io::Result<()> {
    let resolved = std::fs::canonicalize(root)?;
    check_private_dir(&resolved, false)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let home = faustian_link::discover::home_from_env().and_then(|h| h.canonicalize().ok());
        for dir in resolved.ancestors().skip(1) {
            let mode = std::fs::metadata(dir)?.mode();
            if mode & 0o022 != 0 && mode & 0o1000 == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!(
                        "{} (above Faustian's data folder {}) can be changed by other users (mode {:o}, no sticky bit). Run: chmod go-w '{}'",
                        dir.display(),
                        root.display(),
                        mode & 0o7777,
                        dir.display()
                    ),
                ));
            }
            if home.as_deref() == Some(dir) {
                break;
            }
        }
    }
    Ok(())
}

/// Makes the hub's address free to listen on, or refuses the start.
///
/// We hold the lock, so no hub that follows the rules listens there. But one might anyway (its
/// `faustiand.lock` was deleted under it, or something else took the name), and removing its
/// socket would cut it off from every client. So the address is dialled first. A dead socket
/// can still accept for a moment (a child being spawned holds a copy of the dead hub's listening
/// descriptor until its exec), so an address that answers is dialled again for up to
/// [`DIAL_WINDOW`]:
/// - one "connection refused" or "no such file" → dead: a stale socket file is removed;
/// - still answering, or any other error (timeout, would block, a path too long to dial) at the
///   end of the window → refuse (`AddrInUse`), nothing touched.
///
/// A live hub whose accept queue is full reads as "refused" on macOS; such a hub is still named
/// live in `hub.json`, which [`refuse_live_hub`] checks first.
///
/// Unix: anything other than a socket at the path → refuse (`AlreadyExists`), untouched.
/// Windows: a pipe that exists (open succeeds, is busy, or is someone else's) is "answering"; a
/// pipe ends with its server, so there is never a stale one to remove.
fn clear_address(address: &str, clock: &dyn Clock, dial_pause: &mut dyn FnMut()) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        let path = std::path::Path::new(address);
        match std::fs::symlink_metadata(path) {
            Ok(m) if m.file_type().is_socket() => {}
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("{address} exists and is not a socket; remove it and start again"),
                ));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        }
    }
    let dead = |e: &io::Error| {
        if cfg!(windows) {
            e.raw_os_error() == Some(2) // ERROR_FILE_NOT_FOUND: no pipe of that name
        } else {
            matches!(
                e.kind(),
                io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
            )
        }
    };
    let t0 = clock.now();
    let mut dials = 0;
    let last = loop {
        let r = dial(address);
        dials += 1;
        match r {
            Err(e) if dead(&e) => {
                #[cfg(unix)]
                match std::fs::remove_file(address) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
                return Ok(());
            }
            r => {
                if clock.now().saturating_duration_since(t0) >= DIAL_WINDOW || dials >= MAX_DIALS {
                    break r;
                }
                dial_pause();
            }
        }
    };
    Err(match last {
        Ok(()) => io::Error::new(
            io::ErrorKind::AddrInUse,
            format!(
                "something still answers at {address}: another hub may be running without its lock (was run/faustiand.lock removed?). Not starting; stop that hub first."
            ),
        ),
        Err(e) => io::Error::new(
            io::ErrorKind::AddrInUse,
            format!("cannot tell whether {address} is still in use ({e}); not starting"),
        ),
    })
}

/// One dial; `Ok` if something accepted.
fn dial(address: &str) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::net::UnixStream::connect(address).map(drop)
    }
    #[cfg(windows)]
    {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(address)
            .map(drop)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = address;
        Err(io::Error::from(io::ErrorKind::Unsupported))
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
        // A hub that died without saying so crashed, whether or not it had come up: its start
        // joins the list.
        for s in [HubState::Starting, HubState::Ready, HubState::Draining] {
            assert_eq!(
                crash_journal(Some(&prev(s, now - 1_000, vec![now - 2_000])), now),
                [now - 2_000, now - 1_000]
            );
        }
        // A start that failed with a handled error is not a crash; earlier ones are carried.
        assert_eq!(
            crash_journal(
                Some(&prev(HubState::Failed, now - 1_000, vec![now - 2_000])),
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
    fn three_crashes_make_a_crash_loop() {
        assert!(!crash_loop(&[1, 2]));
        assert!(crash_loop(&[1, 2, 3]));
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
