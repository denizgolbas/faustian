//! Starting faustiand on demand (plan/05 §2.3 `ensure_running`, steps 3–5).
//!
//! ```text
//! 3  spawn faustiand detached (setsid on Unix; DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP |
//!    CREATE_NO_WINDOW on Windows), FAUSTIAN_HOME = the data root, stderr → R/run/start.err
//! 4  poll hub.json every 50 ms until it says `ready` for a live process (pid + start time),
//!    then probe: connect (or dial) — `ready` alone is never trusted (pid reuse, review of #155)
//!    the child exits non-zero → StartFailed at once, with the log tail
//!    the child exits 0 → another starter's hub holds the lock ("already running"): keep waiting
//! 5  the probe answers → done; the deadline (10 s) passes → StartTimeout, with the log tail
//! ```
//!
//! Two starters at once spawn two processes; the lock (faustian-hub-life) lets one be the hub and
//! the other exit 0, and both starters then reach the one hub.

use faustian_hub_life::Root;
use faustian_hub_life::hub_json::{self, HubState};
use faustian_hub_life::liveness::same_process;
use faustian_hub_life::paths::ensure_private_dir;
use faustian_link::LinkError;
use std::ffi::OsString;
use std::fmt;
use std::future::Future;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tokio::time::Instant;

/// The environment variable naming the hub program (tests, a relocated install).
pub const HUBD_ENV: &str = "FAUSTIAN_HUBD";

/// How often `hub.json` is read while a start is awaited (plan/05 §2.3: "fallback poll 50 ms").
pub const POLL: Duration = Duration::from_millis(50);

/// How much of the logs a start error carries.
const TAIL_BYTES: u64 = 4096;

/// The program that is faustiand, and what it is started with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubProgram {
    pub path: PathBuf,
    pub args: Vec<OsString>,
    /// Extra environment (`FAUSTIAN_HOME` is always set to the data root).
    pub env: Vec<(OsString, OsString)>,
}

impl HubProgram {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        HubProgram {
            path: path.into(),
            args: Vec::new(),
            env: Vec::new(),
        }
    }

    pub fn arg(mut self, a: impl Into<OsString>) -> Self {
        self.args.push(a.into());
        self
    }

    pub fn env(mut self, k: impl Into<OsString>, v: impl Into<OsString>) -> Self {
        self.env.push((k.into(), v.into()));
        self
    }

    /// `FAUSTIAN_HUBD` if set, else `faustiand` beside the running executable (the install puts
    /// both binaries in one folder).
    pub fn from_env() -> Option<Self> {
        if let Some(p) = std::env::var_os(HUBD_ENV).filter(|p| !p.is_empty()) {
            return Some(Self::new(p));
        }
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;
        Some(Self::new(
            dir.join(format!("faustiand{}", std::env::consts::EXE_SUFFIX)),
        ))
    }
}

/// Why a start did not give a hub.
#[derive(Debug, Clone)]
pub enum StartError {
    /// No program to start (`FAUSTIAN_HUBD` unset and no `faustiand` beside this executable).
    NoProgram,
    /// The program could not be spawned (missing, not executable).
    Spawn { program: PathBuf, error: String },
    /// The hub process exited with an error before it was ready.
    Failed { status: String, log_tail: String },
    /// No ready hub answered in time.
    Timeout { waited: Duration, log_tail: String },
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::NoProgram => write!(
                f,
                "no faustiand to start (set {HUBD_ENV}, or install faustiand beside this program)"
            ),
            StartError::Spawn { program, error } => {
                write!(f, "cannot start {}: {error}", program.display())
            }
            StartError::Failed { status, log_tail } => {
                write!(f, "Faustian's service did not start ({status})")?;
                tail(f, log_tail)
            }
            StartError::Timeout { waited, log_tail } => {
                write!(
                    f,
                    "Faustian's service was not ready after {} ms",
                    waited.as_millis()
                )?;
                tail(f, log_tail)
            }
        }
    }
}

fn tail(f: &mut fmt::Formatter<'_>, log_tail: &str) -> fmt::Result {
    if log_tail.trim().is_empty() {
        Ok(())
    } else {
        write!(f, "; last log lines:\n{}", log_tail.trim_end())
    }
}

impl std::error::Error for StartError {}

/// Starts the hub of one data root.
#[derive(Debug, Clone)]
pub struct Starter {
    pub root: Root,
    /// `None`: [`HubProgram::from_env`] at the time of the start.
    pub program: Option<HubProgram>,
    pub timeout: Duration,
    /// Every process this starter (and its clones) spawned.
    spawned: Arc<Mutex<Vec<Spawned>>>,
}

impl Starter {
    pub fn new(root: Root) -> Self {
        Starter {
            root,
            program: None,
            timeout: Duration::from_secs(10),
            spawned: Arc::default(),
        }
    }

    /// The processes this starter spawned: pid, and the exit status once one has ended. A
    /// spawned process that found the lock held exits 0 at once; one that arrived as the hub
    /// stopped may have become the next hub (tests use this to leave nothing running).
    pub fn spawned(&self) -> Vec<(u32, Option<ExitStatus>)> {
        self.spawned
            .lock()
            .unwrap()
            .iter()
            .map(|s| (s.pid, s.exited()))
            .collect()
    }

    /// Waits until every process this starter spawned has ended (reaped), for at most `limit`.
    /// `true` when all have.
    pub fn wait_spawned(&self, limit: Duration) -> bool {
        let deadline = std::time::Instant::now() + limit;
        let all: Vec<Spawned> = self.spawned.lock().unwrap().clone();
        all.iter().all(|s| s.wait_until(deadline))
    }

    /// Spawns the hub and waits until `probe` succeeds against a ready hub. `probe` is tried only
    /// once `hub.json` says `ready` for a live process; a probe that fails with a retryable error
    /// (not running yet, a stale `ready`) is tried again on the next poll. Any other probe error
    /// ends the wait at once.
    pub async fn start<T, F, Fut>(&self, mut probe: F) -> Result<Result<T, LinkError>, StartError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, LinkError>>,
    {
        let program = self
            .program
            .clone()
            .or_else(HubProgram::from_env)
            .ok_or(StartError::NoProgram)?;
        let child = spawn_detached(&program, &self.root).map_err(|e| StartError::Spawn {
            program: program.path.clone(),
            error: e.to_string(),
        })?;
        self.spawned.lock().unwrap().push(child.clone());
        let begun = Instant::now();
        let deadline = begun + self.timeout;
        loop {
            if self.ready() {
                match probe().await {
                    Ok(v) => return Ok(Ok(v)),
                    Err(e) if e.may_retry() => {}
                    Err(e) => return Ok(Err(e)),
                }
            }
            if let Some(status) = child.exited()
                && !status.success()
            {
                return Err(StartError::Failed {
                    status: status.to_string(),
                    log_tail: log_tail(&self.root),
                });
            }
            if Instant::now() >= deadline {
                return Err(StartError::Timeout {
                    waited: begun.elapsed(),
                    log_tail: log_tail(&self.root),
                });
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// `hub.json` says `ready` for a live process. A hint only: the probe decides.
    fn ready(&self) -> bool {
        matches!(
            hub_json::read(&self.root.hub_json()),
            Ok(Some(j)) if j.state == HubState::Ready && same_process(j.pid, j.pid_start)
        )
    }
}

/// `R/run/start.err`: the stderr of the last spawned hub (what it says before its log is open).
pub fn start_err(root: &Root) -> PathBuf {
    root.run_dir().join("start.err")
}

/// A spawned hub process, reaped by a thread so an early exit is seen (and no zombie is left).
#[derive(Debug, Clone)]
struct Spawned {
    pid: u32,
    /// The exit status once the reaper has it; the condition variable is told then.
    status: Arc<(Mutex<Option<ExitStatus>>, Condvar)>,
}

impl Spawned {
    fn exited(&self) -> Option<ExitStatus> {
        *self.status.0.lock().unwrap()
    }

    fn wait_until(&self, deadline: std::time::Instant) -> bool {
        let (m, cv) = &*self.status;
        let mut g = m.lock().unwrap();
        while g.is_none() {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return false;
            }
            g = cv.wait_timeout(g, left).unwrap().0;
        }
        true
    }
}

fn spawn_detached(program: &HubProgram, root: &Root) -> io::Result<Spawned> {
    ensure_private_dir(&root.run_dir())?;
    let err = open_private_truncated(&start_err(root))?;
    let mut cmd = Command::new(&program.path);
    cmd.args(&program.args)
        .env(faustian_link::discover::HOME_ENV, root.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(err));
    for (k, v) in &program.env {
        cmd.env(k, v);
    }
    detach(&mut cmd);
    let mut child = cmd.spawn()?;
    let pid = child.id();
    let status = Arc::new((Mutex::new(None), Condvar::new()));
    let slot = status.clone();
    std::thread::Builder::new()
        .name("faustiand-reaper".into())
        .spawn(move || {
            if let Ok(s) = child.wait() {
                *slot.0.lock().unwrap() = Some(s);
                slot.1.notify_all();
            }
        })?;
    Ok(Spawned { pid, status })
}

#[cfg(unix)]
fn detach(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    // The hub inherits no descriptor but its stdio. Where pipes cannot be made close-on-exec
    // atomically (macOS has no pipe2), a spawn on another thread of this process can be between
    // `pipe` and setting FD_CLOEXEC when this child forks, and the child would carry that pipe's
    // write end into the hub, which outlives everyone. The other spawn waits for EOF on that pipe
    // to learn that its exec worked, so it would wait for as long as the hub runs (seen with six
    // `ensure_running` at once). So every descriptor above stderr is marked close-on-exec here.
    let max = open_max();
    // SAFETY: setsid and fcntl are async-signal-safe and touch no memory of the parent; they run
    // in the child between fork and exec. A new session: no controlling terminal, so closing the
    // terminal or Ctrl+C in it does not reach the hub.
    unsafe {
        cmd.pre_exec(move || {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            for fd in 3..max {
                let flags = libc::fcntl(fd, libc::F_GETFD);
                if flags >= 0 && flags & libc::FD_CLOEXEC == 0 {
                    libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC);
                }
            }
            Ok(())
        });
    }
}

/// How many descriptors a process may have open (the soft limit), capped so the sweep in
/// [`detach`] stays short. Read in the parent: getrlimit is not on the async-signal-safe list.
#[cfg(unix)]
fn open_max() -> libc::c_int {
    const CAP: libc::rlim_t = 65_536;
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes only into `lim`.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) } != 0 || lim.rlim_cur == 0 {
        return 4096;
    }
    lim.rlim_cur.min(CAP) as libc::c_int
}

#[cfg(windows)]
fn detach(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
}

#[cfg(not(any(unix, windows)))]
fn detach(_cmd: &mut Command) {}

fn open_private_truncated(path: &Path) -> io::Result<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    o.open(path)
}

/// The last lines of `remote/hub.log` and of `run/start.err`, for an error message.
pub fn log_tail(root: &Root) -> String {
    let mut out = String::new();
    for (label, path) in [("hub.log", root.log_file()), ("start.err", start_err(root))] {
        if let Some(t) = file_tail(&path)
            && !t.trim().is_empty()
        {
            out.push_str(&format!("[{label}]\n{}\n", t.trim_end()));
        }
    }
    out
}

fn file_tail(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let from = len.saturating_sub(TAIL_BYTES);
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut b = Vec::new();
    f.read_to_end(&mut b).ok()?;
    let s = String::from_utf8_lossy(&b).into_owned();
    // Start at a whole line when the tail cut one.
    Some(match (from > 0, s.find('\n')) {
        (true, Some(i)) => s[i + 1..].to_string(),
        _ => s,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A descriptor this process left inheritable (as a pipe on another thread is for a moment
    /// on macOS) does not reach the hub: once our end is closed, its reader sees EOF while the
    /// spawned process still runs.
    #[cfg(unix)]
    #[test]
    fn the_hub_inherits_no_stray_descriptor() {
        let d = tempfile::tempdir().unwrap();
        let root = Root::new(d.path());
        let mut fds = [0 as libc::c_int; 2];
        // SAFETY: pipe writes two descriptors into `fds`; plain pipe, so not close-on-exec.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let spawned = spawn_detached(&HubProgram::new("/bin/sleep").arg("30"), &root).unwrap();
        // SAFETY: closes our own write end, and polls and reads our own read end.
        let (ready, n) = unsafe {
            libc::close(fds[1]);
            let mut p = libc::pollfd {
                fd: fds[0],
                events: libc::POLLIN,
                revents: 0,
            };
            let ready = libc::poll(&mut p, 1, 10_000);
            let mut b = [0u8; 1];
            let n = if ready > 0 {
                libc::read(fds[0], b.as_mut_ptr().cast(), 1)
            } else {
                -1
            };
            libc::close(fds[0]);
            (ready, n)
        };
        let alive = spawned.status.0.lock().unwrap().is_none();
        // SAFETY: signals the child this test spawned.
        unsafe { libc::kill(spawned.pid as libc::pid_t, libc::SIGKILL) };
        let (lock, cv) = &*spawned.status;
        let (st, _) = cv
            .wait_timeout_while(lock.lock().unwrap(), Duration::from_secs(10), |s| {
                s.is_none()
            })
            .unwrap();
        assert!(st.is_some(), "the child is reaped");
        assert!(alive, "the child still ran when the pipe was checked");
        assert_eq!(
            (ready, n),
            (1, 0),
            "EOF: the child holds no copy of the pipe"
        );
    }

    #[test]
    fn tails_start_at_a_whole_line() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.log");
        let mut s = String::new();
        for i in 0..2000 {
            s.push_str(&format!("line {i}\n"));
        }
        std::fs::write(&p, &s).unwrap();
        let t = file_tail(&p).unwrap();
        assert!(t.starts_with("line "), "{t:.20}");
        assert!(t.ends_with("line 1999\n"));
        assert!(t.len() as u64 <= TAIL_BYTES);
        assert_eq!(file_tail(&d.path().join("none")), None);
    }

    #[test]
    fn the_program_comes_from_the_environment_or_beside_the_executable() {
        let p = HubProgram::from_env().unwrap();
        match std::env::var_os(HUBD_ENV) {
            Some(v) if !v.is_empty() => assert_eq!(p.path, PathBuf::from(v)),
            _ => assert_eq!(
                p.path.file_name().unwrap().to_string_lossy(),
                format!("faustiand{}", std::env::consts::EXE_SUFFIX)
            ),
        }
    }
}
