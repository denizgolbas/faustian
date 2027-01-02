//! Terminals for the hub (plan/05-deep §6, HUB-33).
//!
//! A [`Terminal`] is one program on a PTY (a Unix PTY, ConPTY on Windows) with:
//!
//! - a **byte ring** of its last output ([`ring::Ring`], 8 MB by default), addressed by `u64`
//!   offsets counted from its first byte, so a viewer that comes back can ask for what it missed;
//! - a **server-side screen** ([`screen::Screen`]) fed the same bytes, for [`Snapshot`]s and to
//!   answer terminal queries while nobody watches;
//! - any number of **viewers** ([`Viewer`]). A viewer that falls more than its limit behind
//!   (2 MB by default) is not sent more bytes; once it has read what it was sent it gets a
//!   [`Output::Gap`] with a snapshot and goes on from there (§6.4).
//!
//! [`Terminal::close`] hangs up the program's whole process group (Unix: `SIGHUP`, then `SIGKILL`
//! after a grace of 3 s; Windows: the pseudo console is closed, then the job object the program
//! runs in is terminated; the program starts inside it, so nothing it starts is outside). Faustian's own variables (`FAUSTIAN_*`) never reach a terminal.
//! Output is never logged here.
//!
//! A **display** terminal ([`Terminal::display`]) has no PTY and no program: its owner gives it
//! the text to show ([`Terminal::feed`]) and says when it ended ([`Terminal::end`]). The hub
//! shows an agent's commands in one (m8yolw): the agent runs them itself, and says what they
//! printed. It has the same ring, screen and viewers; it takes no input.

pub mod ring;
pub mod screen;
#[cfg(windows)]
mod win;

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
use portable_pty::native_pty_system;
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize};

pub use screen::Snapshot;

/// Bytes of output a terminal keeps for viewers that come back (plan/05-deep §6.2).
pub const RING_BYTES: usize = 8 * 1024 * 1024;
/// Lines of scrollback the server-side screen keeps for snapshots. Older output is still in the
/// byte ring; S6 measured ~30 MB for a full terminal with 10,000 lines (finding 2).
pub const HISTORY_LINES: usize = 2_000;
/// Time between the hang-up and the kill in [`Terminal::close`].
pub const CLOSE_GRACE: Duration = Duration::from_secs(3);
/// Bytes a viewer may have unread before it is skipped to a snapshot (§6.4: "after 2 MB behind").
pub const VIEWER_LIMIT: usize = 2 * 1024 * 1024;
/// How long the exit waits for the last output once the program is gone. ConPTY gives no end of
/// file while the pseudo console is open (S6 finding 6).
const DRAIN: Duration = Duration::from_secs(2);

/// A terminal's size in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

impl Size {
    fn at_least_one(self) -> Size {
        Size {
            cols: self.cols.max(1),
            rows: self.rows.max(1),
        }
    }

    fn pty(self) -> PtySize {
        let s = self.at_least_one();
        PtySize {
            cols: s.cols,
            rows: s.rows,
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}

/// What to run in a new terminal.
#[derive(Clone, Debug)]
pub struct Spawn {
    /// The program; `None` runs the user's login shell.
    pub program: Option<String>,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    /// Variables set on top of the environment (they win over `TERM` and `COLORTERM`).
    pub env: Vec<(String, String)>,
    /// Start from this process's environment (without `FAUSTIAN_*`); otherwise from an empty one.
    pub inherit_env: bool,
    pub size: Size,
    pub ring_bytes: usize,
    pub history_lines: usize,
    pub close_grace: Duration,
}

impl Spawn {
    /// `program` with `args`, in this process's environment, 80×24.
    pub fn program(program: impl Into<String>, args: &[&str]) -> Spawn {
        Spawn {
            program: Some(program.into()),
            args: args.iter().map(|a| a.to_string()).collect(),
            ..Spawn::shell()
        }
    }

    /// The user's login shell, in this process's environment, 80×24.
    pub fn shell() -> Spawn {
        Spawn {
            program: None,
            args: Vec::new(),
            cwd: None,
            env: Vec::new(),
            inherit_env: true,
            size: Size { cols: 80, rows: 24 },
            ring_bytes: RING_BYTES,
            history_lines: HISTORY_LINES,
            close_grace: CLOSE_GRACE,
        }
    }

    fn command(&self) -> CommandBuilder {
        let mut cb = match &self.program {
            Some(p) => {
                let mut cb = CommandBuilder::new(p);
                cb.args(&self.args);
                cb
            }
            None => CommandBuilder::new_default_prog(),
        };
        if self.inherit_env {
            let own: Vec<OsString> = std::env::vars_os()
                .map(|(k, _)| k)
                .filter(|k| k.to_string_lossy().starts_with("FAUSTIAN_"))
                .collect();
            for k in own {
                cb.env_remove(k);
            }
        } else {
            cb.env_clear();
        }
        cb.env("TERM", "xterm-256color");
        cb.env("COLORTERM", "truecolor");
        for (k, v) in &self.env {
            cb.env(k, v);
        }
        if let Some(cwd) = &self.cwd {
            cb.cwd(cwd);
        }
        cb
    }
}

/// How a terminal's program ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exit {
    /// The exit code; 1 when a signal ended it (Unix) or it was terminated (Windows).
    pub code: u32,
    /// The signal that ended it, when one did (Unix).
    pub signal: Option<String>,
    /// [`Terminal::close`] ended it, rather than the program itself (S6 finding 5: the sign-in
    /// card tells "the user closed it" from "it failed").
    pub closed: bool,
}

/// What a viewer receives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    /// Output bytes starting at offset `at`.
    Bytes { at: u64, data: Vec<u8> },
    /// The viewer fell behind: the bytes from `from` up to `snapshot.at` were not sent. The
    /// viewer redraws from the snapshot and goes on with the bytes after it.
    Gap { from: u64, snapshot: Snapshot },
    /// The program ended; nothing comes after.
    Exit(Exit),
}

/// Where a viewer starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// The bytes from `from` (the offset the viewer asked for) to the present, still in the ring.
    Replay { from: u64, data: Vec<u8> },
    /// What the screen shows now (a first attach, or what was asked for fell out of the ring).
    Snapshot(Snapshot),
}

impl Start {
    /// The offset the viewer's first [`Output::Bytes`] starts at.
    pub fn end(&self) -> u64 {
        match self {
            Start::Replay { from, data } => from + data.len() as u64,
            Start::Snapshot(s) => s.at,
        }
    }
}

enum Msg {
    Out(Output),
    /// The viewer was skipped from here: it should catch up with a snapshot.
    Behind,
}

struct Sub {
    id: u64,
    tx: Sender<Msg>,
    /// Bytes sent and not read yet.
    pending: Arc<AtomicUsize>,
    limit: usize,
    /// The offset from which bytes were skipped, while the viewer is behind.
    behind: Option<u64>,
}

struct State {
    screen: screen::Screen,
    ring: ring::Ring,
    subs: Vec<Sub>,
    next_sub: u64,
    exit: Option<Exit>,
    closing: bool,
    /// A display terminal's last fed byte was `\r` ([`Terminal::feed`]).
    cr: bool,
    /// Called once the program has ended ([`Terminal::on_exit`]).
    on_exit: Vec<Box<dyn FnOnce() + Send>>,
}

struct Shared {
    state: Mutex<State>,
    exited: Condvar,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    /// `None` for a display terminal: it has no program.
    killer: Mutex<Option<Box<dyn ChildKiller + Send + Sync>>>,
    pid: Option<u32>,
    grace: Duration,
    #[cfg(windows)]
    job: Option<win::Job>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let mut w = lock(&self.writer);
        let w = w.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        w.write_all(bytes)?;
        w.flush()
    }

    /// Feeds one chunk of output to the screen, the ring and the viewers.
    fn output(&self, bytes: &[u8]) {
        let reply = {
            let mut st = self.state();
            let reply = st.screen.feed(bytes);
            let at = st.ring.end();
            st.ring.push(bytes);
            st.subs.retain_mut(|sub| {
                if sub.behind.is_some() {
                    return true;
                }
                let pending = sub.pending.load(Ordering::SeqCst);
                if pending + bytes.len() > sub.limit {
                    sub.behind = Some(at);
                    return sub.tx.send(Msg::Behind).is_ok();
                }
                sub.pending.fetch_add(bytes.len(), Ordering::SeqCst);
                let out = Output::Bytes {
                    at,
                    data: bytes.to_vec(),
                };
                sub.tx.send(Msg::Out(out)).is_ok()
            });
            reply
        };
        // Written without the state lock: a program that does not read must not stop the
        // viewers (S6 review note).
        if !reply.is_empty() {
            let _ = self.write(&reply);
        }
    }

    fn ended(&self, exit: Exit) {
        let then = {
            let mut st = self.state();
            st.exit = Some(exit.clone());
            st.subs
                .retain(|sub| sub.tx.send(Msg::Out(Output::Exit(exit.clone()))).is_ok());
            self.exited.notify_all();
            std::mem::take(&mut st.on_exit)
        };
        // Outside the lock: what is called may look at the terminal.
        for f in then {
            f();
        }
    }

    /// Asks the program's process group to end (the first half of [`Terminal::close`]).
    fn hang_up(&self) {
        #[cfg(unix)]
        {
            match self.pid {
                // portable-pty starts the program in a session of its own (setsid), so its pid
                // is its process group.
                // SAFETY: kill() has no memory effects; a stale group gives ESRCH.
                Some(pid) => unsafe {
                    libc::kill(-(pid as libc::pid_t), libc::SIGHUP);
                },
                None => {
                    if let Some(k) = lock(&self.killer).as_mut() {
                        let _ = k.kill();
                    }
                }
            }
        }
        #[cfg(windows)]
        {
            // Closing the pseudo console sends CTRL_CLOSE_EVENT to every process attached to it.
            lock(&self.writer).take();
            lock(&self.master).take();
        }
    }

    /// Ends whatever is left of the program's processes (the second half of `close`).
    fn kill_tree(&self) {
        #[cfg(unix)]
        if let Some(pid) = self.pid {
            // SAFETY: as in hang_up.
            unsafe { libc::kill(-(pid as libc::pid_t), libc::SIGKILL) };
        }
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.terminate();
        }
        if self.state().exit.is_none()
            && let Some(k) = lock(&self.killer).as_mut()
        {
            let _ = k.kill();
        }
    }
}

/// Who is in a terminal's foreground ([`Terminal::foreground`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Foreground {
    /// Its own program (a shell at its prompt, or the program it was opened with).
    Own,
    /// Another program: one the shell runs (`vim`, a build). `pid` is its process group's leader
    /// (on Windows, where there are no groups: the first other process in the terminal's job);
    /// `name` its name as the system gives it (at most 64 characters), when it does.
    Other { pid: u32, name: Option<String> },
}

/// A process's name (macOS: `proc_name`; Linux: `/proc/<pid>/comm`), as [`clean_name`] gives it.
#[cfg(unix)]
fn process_name(pid: libc::pid_t) -> Option<String> {
    #[cfg(target_os = "macos")]
    let name = {
        let mut buf = [0u8; 256];
        // SAFETY: proc_name writes at most the given size into the buffer and returns how much.
        let n = unsafe { libc::proc_name(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
        let n = usize::try_from(n).ok().filter(|n| *n > 0)?;
        String::from_utf8_lossy(&buf[..n.min(buf.len())]).into_owned()
    };
    #[cfg(target_os = "linux")]
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let name: String = {
        let _ = pid;
        return None;
    };
    clean_name(&name)
}

/// A name as [`Foreground::Other`] says it: trimmed, no control characters, at most 64
/// characters; `None` for an empty one.
fn clean_name(name: &str) -> Option<String> {
    let name: String = name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    (!name.is_empty()).then_some(name)
}

/// One program on a PTY. Dropping it closes the terminal.
pub struct Terminal {
    shared: Arc<Shared>,
}

impl Terminal {
    /// Starts `spawn` on a new PTY.
    pub fn open(spawn: Spawn) -> io::Result<Terminal> {
        let size = spawn.size.at_least_one();
        #[cfg(unix)]
        let (master, mut child) = {
            let pair = native_pty_system().openpty(size.pty()).map_err(err)?;
            let child = pair.slave.spawn_command(spawn.command()).map_err(err)?;
            drop(pair.slave);
            (pair.master, child)
        };
        // Started inside its job object, so all it starts is in the job too (win.rs).
        #[cfg(windows)]
        let (master, mut child, job) = win::spawn(spawn.command(), size.pty())?;
        let pid = child.process_id();
        let reader = master.try_clone_reader().map_err(err)?;
        let writer = master.take_writer().map_err(err)?;
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                screen: screen::Screen::new(size, spawn.history_lines),
                ring: ring::Ring::new(spawn.ring_bytes.max(1)),
                subs: Vec::new(),
                next_sub: 0,
                exit: None,
                closing: false,
                cr: false,
                on_exit: Vec::new(),
            }),
            exited: Condvar::new(),
            writer: Mutex::new(Some(writer)),
            master: Mutex::new(Some(master)),
            killer: Mutex::new(Some(child.clone_killer())),
            pid,
            grace: spawn.close_grace,
            #[cfg(windows)]
            job,
        });

        let (done_tx, done_rx) = mpsc::channel::<()>();
        let pump = shared.clone();
        thread::Builder::new()
            .name("term-read".into())
            .spawn(move || read_loop(pump, reader, done_tx))?;
        let waiter = shared.clone();
        thread::Builder::new()
            .name("term-wait".into())
            .spawn(move || {
                let status = child.wait();
                let _ = done_rx.recv_timeout(DRAIN);
                let closed = waiter.state().closing;
                let exit = match status {
                    Ok(s) => Exit {
                        code: s.exit_code(),
                        signal: s.signal().map(str::to_string),
                        closed,
                    },
                    Err(_) => Exit {
                        code: 1,
                        signal: None,
                        closed,
                    },
                };
                waiter.ended(exit);
                lock(&waiter.writer).take();
                lock(&waiter.master).take();
            })?;
        Ok(Terminal { shared })
    }

    /// A terminal with no PTY and no program, `size` cells, keeping `ring_bytes` of output and
    /// `history_lines` of scrollback, as [`Terminal::open`]'s do: what it shows is what its owner
    /// [`feed`](Terminal::feed)s it, until it [`end`](Terminal::end)s. It takes no input
    /// ([`Terminal::write`] fails; [`Terminal::resize`] sizes its screen only), and closing it
    /// ends it at once.
    pub fn display(size: Size, ring_bytes: usize, history_lines: usize) -> Terminal {
        let size = size.at_least_one();
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                screen: screen::Screen::new(size, history_lines),
                ring: ring::Ring::new(ring_bytes.max(1)),
                subs: Vec::new(),
                next_sub: 0,
                exit: None,
                closing: false,
                cr: false,
                on_exit: Vec::new(),
            }),
            exited: Condvar::new(),
            writer: Mutex::new(None),
            master: Mutex::new(None),
            killer: Mutex::new(None),
            pid: None,
            grace: Duration::ZERO,
            #[cfg(windows)]
            job: None,
        });
        Terminal { shared }
    }

    /// Whether this is a display terminal ([`Terminal::display`]).
    pub fn is_display(&self) -> bool {
        self.shared.pid.is_none() && lock(&self.shared.killer).is_none()
    }

    /// Shows `text` on a display terminal, as a program that printed it would: a line feed not
    /// after a carriage return starts a new line at its left (`\n` becomes `\r\n`; a program's
    /// own terminal does that, a display terminal has none). Nothing once it has ended, and
    /// nothing on a terminal with a program.
    pub fn feed(&self, text: &[u8]) {
        if !self.is_display() {
            return;
        }
        let bytes = {
            let mut st = self.shared.state();
            if st.exit.is_some() || text.is_empty() {
                return;
            }
            let mut out = Vec::with_capacity(text.len() + text.len() / 16);
            let mut cr = st.cr;
            for &b in text {
                if b == b'\n' && !cr {
                    out.push(b'\r');
                }
                out.push(b);
                cr = b == b'\r';
            }
            st.cr = cr;
            out
        };
        self.shared.output(&bytes);
    }

    /// Ends a display terminal with `exit`: its viewers get it, nothing more is shown. Nothing on
    /// one that has ended, or on a terminal with a program.
    pub fn end(&self, exit: Exit) {
        if !self.is_display() || self.shared.state().exit.is_some() {
            return;
        }
        self.shared.ended(exit);
    }

    /// The program's process id.
    pub fn pid(&self) -> Option<u32> {
        self.shared.pid
    }

    /// Writes input to the program (keys, pasted text).
    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        self.shared.write(bytes)
    }

    /// Changes the size; the last resize wins when several viewers share a terminal.
    pub fn resize(&self, size: Size) -> io::Result<()> {
        let size = size.at_least_one();
        if self.is_display() {
            // No program to tell: only the screen its snapshots are taken from.
            self.shared.state().screen.resize(size);
            return Ok(());
        }
        {
            let master = lock(&self.shared.master);
            let master = master.as_ref().ok_or(io::ErrorKind::BrokenPipe)?;
            master.resize(size.pty()).map_err(err)?;
        }
        self.shared.state().screen.resize(size);
        Ok(())
    }

    pub fn size(&self) -> Size {
        self.shared.state().screen.size()
    }

    /// The number of bytes printed so far.
    pub fn offset(&self) -> u64 {
        self.shared.state().ring.end()
    }

    /// Who is in the terminal's foreground now, when the system says it ([`Foreground`]): on Unix
    /// the PTY's foreground process group; on Windows, where a pseudo console has no such group,
    /// whether the program's job holds a process other than the program (one it started that
    /// still runs, in the foreground or not). `None` once the program has ended, and on Windows
    /// without a job.
    pub fn foreground(&self) -> Option<Foreground> {
        #[cfg(unix)]
        {
            if self.exit().is_some() {
                return None;
            }
            let own = libc::pid_t::try_from(self.shared.pid?).ok()?;
            let group = lock(&self.shared.master)
                .as_ref()?
                .process_group_leader()
                .filter(|g| *g > 0)?;
            if group == own {
                return Some(Foreground::Own);
            }
            Some(Foreground::Other {
                pid: group as u32,
                name: process_name(group),
            })
        }
        #[cfg(windows)]
        {
            if self.exit().is_some() {
                return None;
            }
            let own = self.shared.pid?;
            let others = self.shared.job.as_ref()?.processes()?;
            match others.into_iter().find(|p| *p != own) {
                None => Some(Foreground::Own),
                Some(pid) => Some(Foreground::Other {
                    pid,
                    name: win::process_name(pid).as_deref().and_then(clean_name),
                }),
            }
        }
        #[cfg(not(any(unix, windows)))]
        None
    }

    /// What the screen shows now.
    pub fn snapshot(&self) -> Snapshot {
        let st = self.shared.state();
        st.screen.snapshot(st.ring.end())
    }

    /// A new viewer with the default limit ([`VIEWER_LIMIT`]).
    pub fn attach(&self, since: Option<u64>) -> (Start, Viewer) {
        self.attach_with_limit(since, VIEWER_LIMIT)
    }

    /// A new viewer that may have `limit` bytes unread before it is skipped to a snapshot.
    /// With `since`, it starts with the bytes from that offset when the ring still has them;
    /// otherwise with a snapshot. Taken under one lock with the subscription: no byte is lost
    /// or sent twice between the start and the first [`Output::Bytes`] (S6 finding 3).
    pub fn attach_with_limit(&self, since: Option<u64>, limit: usize) -> (Start, Viewer) {
        let mut st = self.shared.state();
        let start = match since.and_then(|from| st.ring.since(from).map(|d| (from, d))) {
            Some((from, data)) => Start::Replay { from, data },
            None => Start::Snapshot(st.screen.snapshot(st.ring.end())),
        };
        let (tx, rx) = mpsc::channel();
        if let Some(exit) = st.exit.clone() {
            let _ = tx.send(Msg::Out(Output::Exit(exit)));
        }
        let id = st.next_sub;
        st.next_sub += 1;
        let pending = Arc::new(AtomicUsize::new(0));
        st.subs.push(Sub {
            id,
            tx,
            pending: pending.clone(),
            limit: limit.max(1),
            behind: None,
        });
        let viewer = Viewer {
            id,
            rx,
            pending,
            shared: self.shared.clone(),
        };
        (start, viewer)
    }

    /// How the program ended, once it has.
    pub fn exit(&self) -> Option<Exit> {
        self.shared.state().exit.clone()
    }

    /// Calls `f` once the program has ended (at once when it has already), on the thread that
    /// saw it end. The hub uses it to look again whether it may stop.
    pub fn on_exit(&self, f: impl FnOnce() + Send + 'static) {
        let mut st = self.shared.state();
        if st.exit.is_none() {
            st.on_exit.push(Box::new(f));
            return;
        }
        drop(st);
        f();
    }

    /// [`Terminal::on_exit`] with how the program ended. It does not keep the terminal: one
    /// dropped first calls nothing.
    pub fn on_exit_with(&self, f: impl FnOnce(&Exit) + Send + 'static) {
        let shared = Arc::downgrade(&self.shared);
        self.on_exit(move || {
            if let Some(exit) = shared.upgrade().and_then(|s| s.state().exit.clone()) {
                f(&exit);
            }
        });
    }

    /// Waits at most `timeout` for the program to end.
    pub fn wait_timeout(&self, timeout: Duration) -> Option<Exit> {
        let deadline = Instant::now() + timeout;
        let mut st = self.shared.state();
        while st.exit.is_none() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            st = self
                .shared
                .exited
                .wait_timeout(st, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        st.exit.clone()
    }

    /// Ends the program and everything it started in its process group: a hang-up now, a kill
    /// after the grace (3 s by default) for what is left. Returns at once; the exit comes to the
    /// viewers with `closed: true`.
    pub fn close(&self) {
        if self.is_display() {
            self.end(Exit {
                code: 0,
                signal: None,
                closed: true,
            });
            return;
        }
        {
            let mut st = self.shared.state();
            // Once the program has ended its pid may be another process's: nothing is sent.
            if st.closing || st.exit.is_some() {
                return;
            }
            st.closing = true;
        }
        self.shared.hang_up();
        let shared = self.shared.clone();
        let _ = thread::Builder::new()
            .name("term-close".into())
            .spawn(move || {
                {
                    let st = shared.state();
                    // Only a grace: whether the program ended in it or not, what is left of
                    // its process group goes.
                    let _ = shared
                        .exited
                        .wait_timeout_while(st, shared.grace, |st| st.exit.is_none());
                }
                shared.kill_tree();
            });
    }
}

impl Terminal {
    /// Kills what is left of the program's process group at once (the hub is stopping, after
    /// [`Terminal::close`] had its short wait): also members that ignored the hang-up and
    /// outlived the program itself. The exit, if it comes now, says `closed: true`.
    pub fn kill(&self) {
        self.shared.state().closing = true;
        self.shared.kill_tree();
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        if self.shared.state().exit.is_none() {
            self.close();
        }
    }
}

fn read_loop(shared: Arc<Shared>, mut reader: Box<dyn Read + Send>, done: Sender<()>) {
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => shared.output(&buf[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    let _ = done.send(());
}

/// One viewer of a terminal. Dropping it stops the output to it.
pub struct Viewer {
    id: u64,
    rx: Receiver<Msg>,
    pending: Arc<AtomicUsize>,
    shared: Arc<Shared>,
}

impl Viewer {
    /// The next output; waits at most `timeout`. `Disconnected` after the exit was read.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<Output, RecvTimeoutError> {
        let msg = self.rx.recv_timeout(timeout)?;
        Ok(self.take(msg))
    }

    /// The next output when there is one.
    pub fn try_recv(&self) -> Result<Output, TryRecvError> {
        let msg = self.rx.try_recv()?;
        Ok(self.take(msg))
    }

    /// A handle that ends this viewer from another thread: a `recv` waiting on it then returns
    /// `Disconnected` (after what was sent before).
    pub fn closer(&self) -> Closer {
        Closer {
            id: self.id,
            shared: Arc::downgrade(&self.shared),
        }
    }

    /// Bytes sent to this viewer and not read yet.
    pub fn pending(&self) -> usize {
        self.pending.load(Ordering::SeqCst)
    }

    fn take(&self, msg: Msg) -> Output {
        match msg {
            Msg::Out(out) => {
                if let Output::Bytes { data, .. } = &out {
                    self.pending.fetch_sub(data.len(), Ordering::SeqCst);
                }
                out
            }
            // Everything sent before the skip has been read (the channel keeps order): catch up
            // under the state lock, so the next bytes sent start where the snapshot ends.
            Msg::Behind => {
                let mut st = self.shared.state();
                let at = st.ring.end();
                let from = st
                    .subs
                    .iter_mut()
                    .find(|s| s.id == self.id)
                    .and_then(|s| s.behind.take())
                    .unwrap_or(at);
                Output::Gap {
                    from,
                    snapshot: st.screen.snapshot(at),
                }
            }
        }
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.shared.state().subs.retain(|s| s.id != self.id);
    }
}

/// Ends a [`Viewer`] from elsewhere ([`Viewer::closer`]).
#[derive(Clone)]
pub struct Closer {
    id: u64,
    shared: std::sync::Weak<Shared>,
}

impl Closer {
    /// Stops the output to the viewer; nothing more is sent to it.
    pub fn close(&self) {
        if let Some(shared) = self.shared.upgrade() {
            shared.state().subs.retain(|s| s.id != self.id);
        }
    }
}

/// portable-pty's errors are `anyhow::Error`s; only their text is kept.
fn err(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}
