//! Starting faustiand on demand (plan/05 §2.3 `ensure_running`, steps 3–5).
//!
//! ```text
//! 3  take R/run/start.lock (one starter on this computer spawns at a time; the others wait for
//!    its hub), then spawn faustiand detached (setsid on Unix; DETACHED_PROCESS |
//!    CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW on Windows), FAUSTIAN_HOME = the data root,
//!    stdin and stdout the null device, stderr → R/run/start.err, no other descriptor or handle
//! 4  poll hub.json every 50 ms until it says `ready` for a live process (pid + start time),
//!    then probe: connect (or dial) — `ready` alone is never trusted (pid reuse, review of #155)
//!    the child exits non-zero → StartFailed at once, with the log tail
//!    no process is spawned while hub.json names a live hub that is starting/ready/draining: it
//!      is waited for; once it does not (that hub was stopping as we came), the process is
//!      spawned, and waits for the lock in hub-life
//!    the child exits 0 → another hub held the lock ("already running"): the same rule says
//!      whether to wait for that hub or to spawn again
//! 5  the probe answers → done. 10 s ([`Starter::late`]) is only "late": after it the start
//!    waits on while the process it spawned (or the hub hub.json names) is alive, as a hub the
//!    system is slow to run (a loaded machine, the first run of a new binary) comes up all the
//!    same; with none alive → StartTimeout. The limit (60 s, [`Starter::timeout`]) passes →
//!    StartTimeout, with the log tail; the process exiting with an error ends it at once
//! ```
//!
//! The hub's own lock (faustian-hub-life) decides who the hub is; `start.lock` only keeps many
//! clients from spawning a process each at the same moment (a reconnect storm).

use faustian_hub_life::Root;
use faustian_hub_life::hub_json::{self, HubState};
use faustian_hub_life::liveness::same_process;
use faustian_hub_life::paths::ensure_private_dir;
use faustian_link::LinkError;
pub use faustian_link::auth::UiKey;
use std::ffi::OsString;
use std::fmt;
use std::fs::File;
use std::future::Future;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
#[cfg(not(windows))]
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tokio::time::Instant;

/// The environment variable naming the hub program (tests, a relocated install).
pub const HUBD_ENV: &str = "FAUSTIAN_HUBD";

/// How often `hub.json` is read while a start is awaited (plan/05 §2.3: "fallback poll 50 ms").
pub const POLL: Duration = Duration::from_millis(50);

/// How much of the logs a start error carries.
const TAIL_BYTES: u64 = 4096;

/// The argument a hub gets when its stdin carries the window's key ([`Starter::ui_key`]).
pub const UI_KEY_STDIN_ARG: &str = "--ui-key-stdin";

/// Processes one start may spawn: the first, and again each time the one before found the lock
/// held by a hub that then left (a start that met a stop).
const MAX_SPAWNS: u32 = 5;

/// The program that is faustiand, and what it is started with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubProgram {
    pub path: PathBuf,
    pub args: Vec<OsString>,
    /// Extra environment (`FAUSTIAN_HOME` is always set to the data root).
    pub env: Vec<(OsString, OsString)>,
    /// The hub's home folder is one of its own in the data root ([`HubProgram::own_home`]).
    pub own_home: bool,
}

impl HubProgram {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        HubProgram {
            path: path.into(),
            args: Vec::new(),
            env: Vec::new(),
            own_home: false,
        }
    }

    /// The hub gets a home folder of its own, `home` in its data root, as `HOME` and
    /// `USERPROFILE` (made when it is started), instead of the user's: a hub of a test never
    /// looks at the home of who runs the test (the adapter v2 installed there, the folders
    /// under it), and the git it runs reads no settings of the user's or the system's. What [`HubProgram::env`] sets comes after, and wins.
    pub fn own_home(mut self) -> Self {
        self.own_home = true;
        self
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
    /// The data folder cannot be used (not a folder, no permission, cannot be made).
    Folder { path: PathBuf, error: String },
    /// [`Starter::close`] was called: this starter starts no more hubs.
    Closed,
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
            StartError::Folder { path, error } => {
                write!(
                    f,
                    "cannot use Faustian's data folder {}: {error}",
                    path.display()
                )
            }
            StartError::Closed => write!(f, "closing: Faustian's service is not started"),
        }
    }
}

fn tail(f: &mut fmt::Formatter<'_>, log_tail: &str) -> fmt::Result {
    if log_tail.trim().is_empty() {
        write!(f, "; it wrote nothing to its log")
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
    /// After this a start waits only while a hub process is alive: the one it spawned, or the
    /// one `hub.json` names. 10 s.
    pub late: Duration,
    /// The most a start waits, whatever is alive. 60 s.
    pub timeout: Duration,
    /// The window's key (the app's only): each hub this starter spawns gets
    /// [`UI_KEY_STDIN_ARG`] and the key on its stdin, as one line, and nowhere else.
    pub ui_key: Option<UiKey>,
    /// Every process this starter (and its clones) spawned, and whether it was closed.
    spawned: Arc<Mutex<Spawns>>,
}

#[derive(Debug, Default)]
struct Spawns {
    all: Vec<Spawned>,
    /// [`Starter::close`]: no more spawns. Kept under the same lock as `all`, and a spawn holds
    /// it until its process is listed, so nothing is spawned after `close` returns that the list
    /// does not have.
    closed: bool,
}

impl Starter {
    pub fn new(root: Root) -> Self {
        Starter {
            root,
            program: None,
            late: Duration::from_secs(10),
            timeout: Duration::from_secs(60),
            ui_key: None,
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
            .all
            .iter()
            .map(|s| (s.pid, s.exited()))
            .collect()
    }

    /// This starter and its clones start no more hubs: a start (also one inside a client's
    /// reconnect) that has not spawned yet ends with [`StartError::Closed`]. A spawn under way
    /// finishes first, so once this returns, [`Starter::spawned`] lists every process there will
    /// be. For whoever is going away while a reconnect may still be starting a hub (a test
    /// cleaning its folder, the app quitting).
    pub fn close(&self) {
        self.spawned.lock().unwrap().closed = true;
    }

    /// Waits until every process this starter spawned has ended (reaped), for at most `limit`.
    /// `true` when all have.
    pub fn wait_spawned(&self, limit: Duration) -> bool {
        let deadline = std::time::Instant::now() + limit;
        let all: Vec<Spawned> = self.spawned.lock().unwrap().all.clone();
        all.iter().all(|s| s.wait_until(deadline))
    }

    /// Spawns the hub and waits until `probe` succeeds against a ready hub. `probe` is tried only
    /// once `hub.json` says `ready` for a live process; a probe that fails with a retryable error
    /// (not running yet, a stale `ready`, a hub that is closing) is tried again on the next poll.
    /// Any other probe error ends the wait at once. See the module docs for when a process is
    /// spawned.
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
        if let Some((path, error)) = folder_problem(&self.root) {
            return Err(StartError::Folder { path, error });
        }
        let begun = Instant::now();
        let deadline = begun + self.timeout;
        // Held from the first spawn until this start returns.
        let mut lock: Option<File> = None;
        let mut child: Option<Spawned> = None;
        let mut spawns = 0;
        loop {
            if self.ready() {
                match probe().await {
                    Ok(v) => return Ok(Ok(v)),
                    Err(e) if e.may_retry() => {}
                    Err(e) => return Ok(Err(e)),
                }
            }
            let exited = child.as_ref().and_then(Spawned::exited);
            if let Some(status) = exited
                && !status.success()
            {
                return Err(StartError::Failed {
                    status: status.to_string(),
                    log_tail: log_tail(&self.root),
                });
            }
            // A process is wanted when none of ours runs (none yet, or ours found the lock held:
            // "already running", exit 0) and hub.json names no live hub to wait for: one that is
            // stopping, or gone, is not.
            let ours_ended = match exited {
                None => child.is_none(),
                Some(_) => true,
            };
            if ours_ended && spawns < MAX_SPAWNS && !hub_alive(&self.root) {
                if lock.is_none() {
                    lock = start_lock(&self.root)?;
                }
                // Without the lock, another starter is spawning: wait for its hub. With it, look
                // once more: the last holder may have just made the hub ready.
                if lock.is_some() && !hub_alive(&self.root) {
                    let mut listed = self.spawned.lock().unwrap();
                    if listed.closed {
                        return Err(StartError::Closed);
                    }
                    let c = spawn_detached(&program, &self.root, self.ui_key.as_ref())?;
                    listed.all.push(c.clone());
                    drop(listed);
                    child = Some(c);
                    spawns += 1;
                }
            }
            // Late, with nothing alive to wait for: no hub is coming.
            let ours_alive = child.as_ref().is_some_and(|c| c.exited().is_none());
            let late = Instant::now() >= begun + self.late;
            if Instant::now() >= deadline || (late && !ours_alive && !hub_alive(&self.root)) {
                let waited = begun.elapsed();
                return Err(StartError::Timeout {
                    waited,
                    log_tail: last_words(&self.root, child.as_ref()).await,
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

/// `hub.json` names a live hub that is `starting`, `ready` or `draining`: one to wait for.
fn hub_alive(root: &Root) -> bool {
    matches!(
        hub_json::read(&root.hub_json()),
        Ok(Some(j)) if matches!(j.state, HubState::Starting | HubState::Ready | HubState::Draining)
            && same_process(j.pid, j.pid_start)
    )
}

/// `R/run/start.err`: the stderr of the last spawned hub (what it says before its log is open).
pub fn start_err(root: &Root) -> PathBuf {
    root.run_dir().join("start.err")
}

/// `R/run/start.lock`: held by the starter that is spawning (see the module docs).
pub fn start_lock_path(root: &Root) -> PathBuf {
    root.run_dir().join("start.lock")
}

/// Takes `start.lock` without waiting: `None` when another starter holds it.
fn start_lock(root: &Root) -> Result<Option<File>, StartError> {
    let run = root.run_dir();
    ensure_private_dir(&run).map_err(|e| folder_error(&run, e))?;
    let path = start_lock_path(root);
    let mut o = std::fs::OpenOptions::new();
    o.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let f = o.open(&path).map_err(|e| folder_error(&path, e))?;
    match f.try_lock() {
        Ok(()) => Ok(Some(f)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(folder_error(&path, e)),
    }
}

fn folder_error(path: &Path, e: io::Error) -> StartError {
    StartError::Folder {
        path: path.to_path_buf(),
        error: e.to_string(),
    }
}

/// What is wrong with the data folder, if it exists and cannot be used: not a folder, or not
/// readable. A folder that does not exist yet is fine (the start makes it).
pub fn folder_problem(root: &Root) -> Option<(PathBuf, String)> {
    let path = root.path().to_path_buf();
    match std::fs::metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => Some((path, e.to_string())),
        Ok(m) if !m.is_dir() => Some((path, "it is a file, not a folder".into())),
        Ok(_) => match std::fs::read_dir(&path) {
            Ok(_) => None,
            Err(e) => Some((path, e.to_string())),
        },
    }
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

fn spawn_detached(
    program: &HubProgram,
    root: &Root,
    key: Option<&UiKey>,
) -> Result<Spawned, StartError> {
    let run = root.run_dir();
    ensure_private_dir(&run).map_err(|e| folder_error(&run, e))?;
    let err_path = start_err(root);
    let err = open_private_truncated(&err_path).map_err(|e| folder_error(&err_path, e))?;
    let spawn_error = |e: io::Error| StartError::Spawn {
        program: program.path.clone(),
        error: e.to_string(),
    };
    let (pid, wait) = spawn_process(program, root, err, key).map_err(spawn_error)?;
    let status = Arc::new((Mutex::new(None), Condvar::new()));
    let slot = status.clone();
    std::thread::Builder::new()
        .name("faustiand-reaper".into())
        .spawn(move || {
            if let Some(s) = wait() {
                *slot.0.lock().unwrap() = Some(s);
                slot.1.notify_all();
            }
        })
        .map_err(spawn_error)?;
    Ok(Spawned { pid, status })
}

/// The home of its own a hub asked for ([`HubProgram::own_home`]), made in its data root: what
/// it gets as `HOME` and `USERPROFILE`, and what keeps the git it runs off the user's and the
/// system's settings.
fn own_home(program: &HubProgram, root: &Root) -> io::Result<Vec<(OsString, OsString)>> {
    if !program.own_home {
        return Ok(Vec::new());
    }
    let home = root.path().join("home");
    std::fs::create_dir_all(&home)?;
    let config = home.join(".config");
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    Ok(vec![
        ("HOME".into(), home.clone().into()),
        ("USERPROFILE".into(), home.into()),
        ("XDG_CONFIG_HOME".into(), config.into()),
        ("GIT_CONFIG_GLOBAL".into(), null.into()),
        ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
    ])
}

/// Waits for a spawned process and gives its exit status (on the reaper thread).
type Wait = Box<dyn FnOnce() -> Option<ExitStatus> + Send>;

#[cfg(not(windows))]
fn spawn_process(
    program: &HubProgram,
    root: &Root,
    err: File,
    key: Option<&UiKey>,
) -> io::Result<(u32, Wait)> {
    let mut cmd = Command::new(&program.path);
    cmd.args(&program.args);
    if key.is_some() {
        cmd.arg(UI_KEY_STDIN_ARG);
    }
    cmd.env(faustian_link::discover::HOME_ENV, root.path())
        .stdin(if key.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::null())
        .stderr(Stdio::from(err));
    for (k, v) in own_home(program, root)? {
        cmd.env(k, v);
    }
    for (k, v) in &program.env {
        cmd.env(k, v);
    }
    detach(&mut cmd);
    let mut child = cmd.spawn()?;
    if let (Some(key), Some(mut stdin)) = (key, child.stdin.take()) {
        // 65 bytes: within any pipe's buffer, so this does not wait for the hub to read. A hub
        // gone before it reads makes this fail; its exit says why, as any failed start does.
        use std::io::Write;
        let _ = stdin.write_all(key.to_line().as_bytes());
    }
    let pid = child.id();
    Ok((pid, Box::new(move || child.wait().ok())))
}

#[cfg(windows)]
fn spawn_process(
    program: &HubProgram,
    root: &Root,
    err: File,
    key: Option<&UiKey>,
) -> io::Result<(u32, Wait)> {
    let mut env: Vec<(OsString, OsString)> = vec![(
        faustian_link::discover::HOME_ENV.into(),
        root.path().as_os_str().to_owned(),
    )];
    env.extend(own_home(program, root)?);
    env.extend(program.env.iter().cloned());
    let mut args = program.args.clone();
    if key.is_some() {
        args.push(UI_KEY_STDIN_ARG.into());
    }
    let line = key.map(UiKey::to_line);
    let (pid, process) = win::spawn(&program.path, &args, &env, err, line.as_deref())?;
    Ok((pid, Box::new(move || win::wait(&process))))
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

#[cfg(not(any(unix, windows)))]
fn detach(_cmd: &mut Command) {}

/// Windows: `CreateProcessW` with an explicit list of the handles the hub inherits (its three
/// standard handles), so it gets none of the caller's inheritable handles; std's `Command` would
/// hand it every one (its `raw_attribute` is not stable).
#[cfg(windows)]
mod win {
    use std::ffi::{OsStr, OsString, c_void};
    use std::fs::File;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::os::windows::process::ExitStatusExt;
    use std::path::Path;
    use std::process::ExitStatus;
    use windows_sys::Win32::Foundation::{
        CloseHandle, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
        DETACHED_PROCESS, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
        GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList,
        LPPROC_THREAD_ATTRIBUTE_LIST, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION,
        STARTF_USESTDHANDLES, STARTUPINFOEXW, UpdateProcThreadAttribute, WaitForSingleObject,
    };

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    /// One argument, quoted as the C runtime's parser reads it back (backslashes double only
    /// before a quote).
    fn push_arg(out: &mut Vec<u16>, arg: &OsStr) {
        let a: Vec<u16> = arg.encode_wide().collect();
        let plain = !a.is_empty() && !a.iter().any(|&c| c == 0x20 || c == 0x09 || c == 0x22);
        if plain {
            out.extend(a);
            return;
        }
        out.push(0x22);
        let mut backslashes = 0;
        for c in a {
            if c == 0x5c {
                backslashes += 1;
            } else {
                if c == 0x22 {
                    out.extend(std::iter::repeat_n(0x5c, backslashes + 1));
                }
                backslashes = 0;
            }
            out.push(c);
        }
        out.extend(std::iter::repeat_n(0x5c, backslashes));
        out.push(0x22);
    }

    pub(super) fn command_line(program: &Path, args: &[OsString]) -> Vec<u16> {
        let mut line = Vec::new();
        push_arg(&mut line, program.as_os_str());
        for a in args {
            line.push(0x20);
            push_arg(&mut line, a);
        }
        line.push(0);
        line
    }

    /// This process's environment with `set` on top, as a sorted `NAME=value\0…\0` block (names
    /// compare without case, as Windows does).
    pub(super) fn env_block(set: &[(OsString, OsString)]) -> Vec<u16> {
        let mut vars: Vec<(OsString, OsString)> = std::env::vars_os().collect();
        for (k, v) in set {
            let key = k.to_string_lossy().to_uppercase();
            vars.retain(|(n, _)| n.to_string_lossy().to_uppercase() != key);
            vars.push((k.clone(), v.clone()));
        }
        vars.sort_by_key(|(n, _)| n.to_string_lossy().to_uppercase());
        let mut block = Vec::new();
        for (k, v) in vars {
            block.extend(k.encode_wide());
            block.push(0x3d);
            block.extend(v.encode_wide());
            block.push(0);
        }
        if block.is_empty() {
            block.push(0);
        }
        block.push(0);
        block
    }

    fn inheritable(f: &impl AsRawHandle) -> io::Result<HANDLE> {
        let h = f.as_raw_handle() as HANDLE;
        // SAFETY: `h` is a live handle owned by `f`.
        if unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(h)
    }

    pub(super) fn spawn(
        program: &Path,
        args: &[OsString],
        env: &[(OsString, OsString)],
        err: File,
        stdin_line: Option<&str>,
    ) -> io::Result<(u32, OwnedHandle)> {
        let null = || {
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open("NUL")
        };
        // The window's key goes in a pipe whose read end is the hub's stdin; NUL otherwise.
        let (stdin, mut feed): (OwnedHandle, Option<std::io::PipeWriter>) = match stdin_line {
            Some(_) => {
                let (r, w) = std::io::pipe()?;
                (r.into(), Some(w))
            }
            None => (null()?.into(), None),
        };
        let stdout = null()?;
        let handles: [HANDLE; 3] = [
            inheritable(&stdin)?,
            inheritable(&stdout)?,
            inheritable(&err)?,
        ];
        let app = wide(program.as_os_str());
        let mut line = command_line(program, args);
        let block = env_block(env);

        let mut size = 0usize;
        // SAFETY: a null list asks only for the size it needs (this call fails by design).
        unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut size) };
        let mut buf = vec![0usize; size.div_ceil(size_of::<usize>()).max(1)];
        let list = buf.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST;
        // SAFETY: `buf` is at least `size` bytes, aligned for pointers, and outlives `list`.
        if unsafe { InitializeProcThreadAttributeList(list, 1, 0, &mut size) } == 0 {
            return Err(io::Error::last_os_error());
        }
        struct List(LPPROC_THREAD_ATTRIBUTE_LIST);
        impl Drop for List {
            fn drop(&mut self) {
                // SAFETY: initialised above, deleted once.
                unsafe { DeleteProcThreadAttributeList(self.0) }
            }
        }
        let _list = List(list);
        // SAFETY: `handles` outlives CreateProcessW below; the size is the array's.
        let ok = unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                handles.as_ptr() as *const c_void,
                size_of_val(&handles),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: zero is a valid STARTUPINFOEXW / PROCESS_INFORMATION before the fields are set.
        let mut si: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
        si.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        si.StartupInfo.hStdInput = handles[0];
        si.StartupInfo.hStdOutput = handles[1];
        si.StartupInfo.hStdError = handles[2];
        si.lpAttributeList = list;
        let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        let flags = DETACHED_PROCESS
            | CREATE_NEW_PROCESS_GROUP
            | CREATE_NO_WINDOW
            | CREATE_UNICODE_ENVIRONMENT
            | EXTENDED_STARTUPINFO_PRESENT;
        // SAFETY: every pointer is to a live, NUL-terminated buffer of this frame; inheriting is
        // on, but only for the three handles in the attribute list.
        let ok = unsafe {
            CreateProcessW(
                app.as_ptr(),
                line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
                flags,
                block.as_ptr() as *const c_void,
                std::ptr::null(),
                &si.StartupInfo,
                &mut pi,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: CreateProcessW gave us both handles; the thread's is not needed.
        unsafe { CloseHandle(pi.hThread) };
        let process = unsafe { OwnedHandle::from_raw_handle(pi.hProcess as _) };
        // Our copy of the read end goes first, so the hub alone holds it; then the line, then
        // the write end is closed: the hub reads the line and the end of the pipe.
        drop(stdin);
        if let (Some(w), Some(line)) = (feed.as_mut(), stdin_line) {
            use std::io::Write;
            let _ = w.write_all(line.as_bytes());
        }
        drop(feed);
        Ok((pi.dwProcessId, process))
    }

    pub(super) fn wait(process: &OwnedHandle) -> Option<ExitStatus> {
        let h = process.as_raw_handle() as HANDLE;
        let mut code = 0u32;
        // SAFETY: `h` is our live process handle.
        unsafe {
            if WaitForSingleObject(h, INFINITE) != WAIT_OBJECT_0
                || GetExitCodeProcess(h, &mut code) == 0
            {
                return None;
            }
        }
        Some(ExitStatus::from_raw(code))
    }
}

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

/// How long a timed-out start waits for the first log line of the hub it spawned, while that
/// process still runs and has written nothing: one slow to come up (the first start of a newly
/// installed binary is checked by the system first) says what it is doing a moment later, and
/// the error quotes that instead of nothing. Readiness is not waited for any longer.
const LOG_GRACE: Duration = Duration::from_secs(1);

/// [`log_tail`] at the end of a timed-out start: read once more, and while the logs are empty
/// and our process still runs, again until it writes or [`LOG_GRACE`] has passed.
async fn last_words(root: &Root, child: Option<&Spawned>) -> String {
    let until = Instant::now() + LOG_GRACE;
    loop {
        let tail = log_tail(root);
        let running = child.is_some_and(|c| c.exited().is_none());
        if !tail.is_empty() || !running || Instant::now() >= until {
            return tail;
        }
        tokio::time::sleep(POLL).await;
    }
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
        let spawned =
            spawn_detached(&HubProgram::new("/bin/sleep").arg("30"), &root, None).unwrap();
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

    /// Windows: an inheritable handle of this process does not reach the hub (only its three
    /// standard handles are in the list): once our end is dropped, the reader sees EOF while the
    /// spawned process still runs.
    #[cfg(windows)]
    #[test]
    fn the_hub_inherits_no_stray_handle() {
        use std::io::Read;
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
        let d = tempfile::tempdir().unwrap();
        let root = Root::new(d.path());
        let (mut reader, writer) = std::io::pipe().unwrap();
        // SAFETY: the handle is `writer`'s, alive here.
        let ok = unsafe {
            SetHandleInformation(
                writer.as_raw_handle() as _,
                HANDLE_FLAG_INHERIT,
                HANDLE_FLAG_INHERIT,
            )
        };
        assert_ne!(ok, 0);
        let ping = HubProgram::new(r"C:\Windows\System32\PING.EXE")
            .arg("-n")
            .arg("30")
            .arg("127.0.0.1");
        let spawned = spawn_detached(&ping, &root, None).unwrap();
        drop(writer);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = tx.send(reader.read_to_end(&mut b).map(|_| b.len()).ok());
        });
        let got = rx.recv_timeout(Duration::from_secs(10));
        let alive = spawned.exited().is_none();
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/PID", &spawned.pid.to_string()])
            .output();
        assert!(spawned.wait_until(std::time::Instant::now() + Duration::from_secs(10)));
        assert!(alive, "the child still ran when the pipe was checked");
        assert_eq!(got, Ok(Some(0)), "EOF: the child holds no copy of the pipe");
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
