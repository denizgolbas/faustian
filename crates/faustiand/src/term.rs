//! Terminals in the hub (HUB-33, fpbz85): the `term.*` ops over [`faustian_term`].
//!
//! A terminal lives in the hub process, so it outlives the app's window: the app closes and
//! opens again and finds it (`term.list`, `term.subscribe` with a snapshot). Moving the PTYs to a
//! sidecar that also outlives the hub (plan/05-deep §6.2) comes later.
//!
//! - Only the hub's proven window (the app that started it, plan/19) may call these ops: the hub
//!   refuses any other connection `proven_window_only` before they reach this module, and no
//!   agent, MCP tool or other client reaches a terminal.
//! - A watcher gets `term.output` in order (a binary frame on a framed connection, base64 on
//!   NDJSON); each event's `seq` is the output offset it reaches, so a reconnect resumes with
//!   `since: <last seq>` from the terminal's 8 MB ring. A watcher whose connection's queue stays
//!   over [`HIGH`] is not read on, falls behind in faustian-term and gets a `term.gap` with a
//!   snapshot instead of the bytes it missed (§6.4), so a flood never ends the app's connection.
//! - The program's environment is the hub's, with the user's program folders on `PATH`
//!   ([`faustian_agent::program_path`]: an app started from the desktop has a short one) and
//!   without Faustian's own variables, plus what `term.open` gives.
//! - A terminal whose program runs keeps the hub: it does not stop when idle with no window
//!   ([`Terms::running`]), so closing the app does not end the user's shells.
//! - A terminal's input and output are never written to the hub's log.
//! - `accounts.signIn` opens an account's sign-in terminal ([`Terms::open_sign_in`]): the tool's
//!   sign-in with the account's folder, purpose `signin`, its account in `term.list`. When its
//!   program ends with code 0 by itself, the hub reads the account again
//!   ([`Terms::on_signed_in`]).
//! - A `term.list` row says whether another program is in the terminal's foreground than its
//!   own (`busy`: a shell running `vim` is, one at its prompt is not) and that program's name
//!   (`program`), read when it is asked ([`Terminal::foreground`]: on Windows, a process the
//!   program started that still runs); without `busy` once the program has ended.
//! - `docker.shell` opens a shell in a container ([`Terms::open_docker`]): `docker exec -it`,
//!   purpose `docker`, its container in `term.list`.
//! - `term.rerun` starts a terminal whose program ended again as it was opened ([`Terms::rerun`]),
//!   under the same id; what it was opened with is kept in memory only.
//! - `term.rename` gives a tab another name ([`Terms::rename`]); an empty one gives back the name
//!   it was opened with. A rerun keeps it.
//! - When the list changes (a terminal opened, renamed, started again or closed, or its program
//!   ended) the hub is told ([`Terms::new`]'s `changed`): the app's connections get `term.list`
//!   on `events.subscribe`, so another window's tabs follow.
//! - An agent's commands show in a terminal of its chat (m8yolw, purpose `agent`,
//!   [`Terms::agent_show`]): the agent runs them itself (ACP `terminal: false`); its adapter says
//!   what they printed (`_meta.terminal_info`, `terminal_output_delta`, `terminal_exit` of its
//!   tool calls; Codex's also `terminal_input`, what was typed into one, shown faint), and the
//!   hub shows it in a display terminal, one per chat, each command under a
//!   `$ <command>` line. It is read-only: `term.input` and `term.rerun` are refused
//!   `agent_term_read_only`, `term.open` makes none. It ends when the chat's agent does
//!   ([`Terms::agent_ended`]); a later agent of the chat shows in it again, anew.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use base64::Engine;
use faustian_hub_wire::{Conn, HubError, Lane};
use faustian_proto::{ErrorCode, Event, Framing, Msg, Role};
use faustian_term::{
    Closer, Exit, Foreground, Output, Size, Snapshot, Spawn, Start, Terminal, Viewer,
};
use serde_json::{Map, Value, json};

/// A watcher's connection with more than this queued is not sent more output until it drains
/// to [`LOW`]; meanwhile faustian-term skips it to a snapshot once it is 2 MB behind.
pub const HIGH: usize = 1024 * 1024;
const LOW: usize = 256 * 1024;
/// How often a held-back watcher looks whether its connection drained.
const DRAIN_LOOK: Duration = Duration::from_millis(20);

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn bad(msg: impl Into<String>) -> HubError {
    HubError::new(ErrorCode::BadArgs, msg)
}

struct Entry {
    terminal: Arc<Terminal>,
    title: String,
    /// The program it runs, by its file's name only ([`command_name`]).
    command: String,
    purpose: String,
    /// The account a sign-in terminal signs in ([`Terms::open_sign_in`]).
    account: Option<String>,
    /// The terminals sharing a tab side by side have the same group (`term.open` `beside`):
    /// the first one's id; one opened on its own has its own. In memory, as long as the hub.
    group: String,
    /// What it was opened with, for `term.rerun`: in memory only (a sign-in's environment has
    /// the account's folder), never in a list, an answer or the log.
    opening: Opening,
    /// The chat whose agent's commands it shows (purpose `agent`).
    chat: Option<String>,
    /// What it shows of the agent's commands now.
    agent: AgentShown,
}

impl Entry {
    /// `p`'s command line, for a running command of this agent terminal that had none: the tab
    /// then says it, when it began last (a name given with `term.rename` stays). Whether the
    /// list changed.
    fn named(&mut self, nickname: &str, p: &AgentPiece) -> bool {
        if p.command.trim().is_empty() {
            return false;
        }
        let Some(i) = self
            .agent
            .running
            .iter()
            .position(|(id, c)| *id == p.id && c.is_empty())
        else {
            return false;
        };
        self.agent.running[i].1 = p.command.clone();
        if i + 1 == self.agent.running.len() {
            let title = title_of(nickname, &p.command);
            if self.title == self.opening.title {
                self.title = title.clone();
            }
            self.opening.title = title;
            self.command = program_of(&p.command).unwrap_or_default();
        }
        true
    }
}

/// An agent terminal's commands, as shown so far ([`Terms::agent_show`]).
#[derive(Default)]
struct AgentShown {
    /// The commands said and not ended yet, in the order they began: (id, command line).
    running: Vec<(String, String)>,
    /// The command whose lines were shown last: another one's come under a `$` line of its own.
    last: Option<String>,
    /// The last commands that ended (at most [`ENDED_KEPT`]): an adapter that says
    /// `terminal_info` again on a later update of one does not begin it again.
    ended: std::collections::VecDeque<String>,
    /// Nothing shown yet, or what was shown ends its line.
    at_line_start: bool,
    /// What each command not ended yet printed so far, to show only the new part of a whole
    /// output said after it (`terminal_output`); `None` past [`SAID_MAX`] bytes.
    said: HashMap<String, Option<String>>,
}

/// The most of a command's output an agent terminal keeps to compare a whole output said
/// after it with ([`AgentShown::said`]).
const SAID_MAX: usize = 64 * 1024;

/// One tool call's part of an agent's commands ([`Terms::agent_show`]): its adapter's
/// `_meta.terminal_info` (it is a command: `begins`), `terminal_output_delta` (`text`, what it
/// printed since), `terminal_output` (`text` with `whole`: all it printed so far, in place of
/// what was said before; Claude's adapter ends a command whose output came in deltas so) and
/// `terminal_exit` (`exit`: its code, or `None` when it is not known).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentPiece {
    /// The tool call's terminal id.
    pub id: String,
    /// Its command line, as the tool call says it (the chat item's `input`).
    pub command: String,
    pub begins: bool,
    pub text: Option<String>,
    /// `text` is all the command printed so far (`terminal_output`), not what it printed since.
    pub whole: bool,
    /// What was typed into it (Codex's adapter says it, `terminal_input`): shown faint, as an
    /// echo; nothing is ever typed here.
    pub input: Option<String>,
    pub exit: Option<Option<i64>>,
}

/// How many ended commands an agent terminal remembers ([`AgentShown::ended`]).
const ENDED_KEPT: usize = 64;

/// The purpose of an agent's terminal ([`Terms::agent_show`]).
pub const AGENT: &str = "agent";
/// An agent terminal's size until a window gives it one (`term.resize`).
const AGENT_SIZE: Size = Size {
    cols: 120,
    rows: 30,
};

/// What a terminal is opened with.
#[derive(Clone)]
struct Opening {
    program: Option<String>,
    args: Vec<String>,
    cwd: Option<PathBuf>,
    /// Set on top of the hub's environment.
    env: Vec<(String, String)>,
    size: Size,
    title: String,
    purpose: String,
    account: Option<String>,
    /// The container a docker terminal's shell runs in ([`Terms::open_docker`]).
    container: Option<String>,
    /// The group it joins (`term.open` `beside`); its own when none.
    group: Option<String>,
}

struct Watch {
    conn: u64,
    closer: Closer,
    /// The terminal it watches: `term.rerun` puts another under the same id.
    terminal: Weak<Terminal>,
}

#[derive(Default)]
struct Inner {
    terms: BTreeMap<String, Entry>,
    subs: HashMap<String, Watch>,
    next_term: u64,
    next_sub: u64,
}

/// The hub's terminals (a clone shares them).
#[derive(Clone)]
pub struct Terms {
    inner: Arc<Mutex<Inner>>,
    /// `PATH` for the programs terminals run; `None`: the hub's own.
    path: Option<OsString>,
    home: Option<PathBuf>,
    /// Called when a terminal's program ends: the hub looks again whether it may stop.
    ended: Arc<dyn Fn() + Send + Sync>,
    /// Called when the list changed ([`Terms::rows`] differs), never under this one's lock.
    changed: Arc<dyn Fn() + Send + Sync>,
    /// Called with the account when a sign-in terminal's program ended well by itself (code 0,
    /// not closed): the hub reads the account again ([`Terms::on_signed_in`]).
    signed_in: Arc<dyn Fn(&str) + Send + Sync>,
}

impl Terms {
    pub fn new(
        path: Option<OsString>,
        home: Option<PathBuf>,
        ended: Arc<dyn Fn() + Send + Sync>,
        changed: Arc<dyn Fn() + Send + Sync>,
    ) -> Terms {
        Terms {
            inner: Arc::default(),
            path,
            home,
            ended,
            changed,
            signed_in: Arc::new(|_| {}),
        }
    }

    /// What is called with the account when a sign-in terminal's program ends with code 0 by
    /// itself (not closed, no signal): the tool says it signed in.
    pub fn on_signed_in(mut self, f: Arc<dyn Fn(&str) + Send + Sync>) -> Terms {
        self.signed_in = f;
        self
    }

    /// Terminals whose program still runs: they keep the hub (it does not stop when idle, nor on
    /// `hub.stop {ifIdle}`), as an agent at work does.
    pub fn running(&self) -> usize {
        self.lock()
            .terms
            .values()
            .filter(|e| e.terminal.exit().is_none() && !e.terminal.is_display())
            .count()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Answers a `term.*` call. The hub hands it only the proven window's
    /// (`proven_window_only` for any other, plan/19-pencere-kaniti-tr.md §3); a connection that
    /// is not the app's is refused here too.
    pub fn call(&self, conn: &Conn, id: u64, op: &str, args: &Map<String, Value>) {
        if conn.role() != Role::Ui {
            let e = HubError::new(
                ErrorCode::Refused,
                format!("{op}: only the Faustian app reaches terminals"),
            );
            return conn.reply(id, Err(e));
        }
        if matches!(op, "term.input" | "term.rerun")
            && let Some(term) = args.get("term").and_then(Value::as_str)
            && self
                .lock()
                .terms
                .get(term)
                .is_some_and(|e| e.purpose == AGENT)
        {
            return conn.reply(id, Err(read_only(op, term)));
        }
        let r = match op {
            "term.open" => self.open(args),
            "term.list" => Ok(self.list()),
            "term.subscribe" => return self.subscribe(conn, id, args),
            "term.unsubscribe" => self.unsubscribe(conn, args),
            "term.input" => self.input(args),
            "term.resize" => self.resize(args),
            "term.close" => self.close(args),
            "term.rerun" => self.rerun(args),
            "term.rename" => self.rename(args),
            other => Err(HubError::new(
                ErrorCode::UnknownOp,
                format!("unknown operation: {other}"),
            )),
        };
        conn.reply(id, r);
    }

    /// The hub is stopping: every terminal is hung up, gets at most `grace` to end, then what is
    /// left of each process group is killed, so no shell outlives the hub.
    pub fn close_all(&self, grace: Duration) {
        let terms: Vec<Arc<Terminal>> = std::mem::take(&mut self.lock().terms)
            .into_values()
            .map(|e| e.terminal)
            .collect();
        for t in &terms {
            t.close();
        }
        let deadline = std::time::Instant::now() + grace;
        for t in &terms {
            t.wait_timeout(deadline.saturating_duration_since(std::time::Instant::now()));
        }
        for t in &terms {
            t.kill();
        }
    }

    /// [`Terms::close_all`] on a blocking thread: the async task that awaits it, and what is
    /// joined with it (the agents ending as the hub stops), go on meanwhile.
    pub async fn close_all_async(&self, grace: Duration) {
        let terms = self.clone();
        let _ = tokio::task::spawn_blocking(move || terms.close_all(grace)).await;
    }

    /// A connection ended: its watchers stop; the terminals go on.
    pub fn closed(&self, conn: &Conn) {
        let mut inner = self.lock();
        inner.subs.retain(|_, w| {
            if w.conn == conn.id() {
                w.closer.close();
                return false;
            }
            true
        });
    }

    fn terminal(&self, args: &Map<String, Value>) -> Result<(String, Arc<Terminal>), HubError> {
        let term = str_arg(args, "term")?.ok_or_else(|| bad("term is required"))?;
        let t = self.lock().terms.get(&term).map(|e| e.terminal.clone());
        t.map(|t| (term.clone(), t))
            .ok_or_else(|| HubError::new(ErrorCode::NotFound, format!("no terminal {term}")))
    }

    fn open(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let size = size_arg(args)?;
        let program = str_arg(args, "cmd")?;
        let list = match args.get("args") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => a
                .iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| bad("args must be strings"))?,
            Some(_) => return Err(bad("args must be a list")),
        };
        let cwd = match str_arg(args, "cwd")? {
            Some(c) => {
                let p = PathBuf::from(c);
                if !p.is_absolute() || !p.is_dir() {
                    return Err(bad("cwd must be an existing folder, as a full path"));
                }
                Some(p)
            }
            None => self.home.clone().filter(|h| h.is_dir()),
        };
        let mut env = Vec::new();
        if let Some(path) = &self.path {
            env.push(("PATH".to_string(), path.to_string_lossy().into_owned()));
        }
        match args.get("env") {
            None | Some(Value::Null) => {}
            Some(Value::Object(m)) => {
                for (k, v) in m {
                    let v = v
                        .as_str()
                        .ok_or_else(|| bad("env values must be strings"))?;
                    env.push((k.clone(), v.to_string()));
                }
            }
            Some(_) => return Err(bad("env must be an object")),
        }
        let purpose = str_arg(args, "purpose")?.unwrap_or_else(|| "user".into());
        if purpose == AGENT {
            return Err(bad(
                "term.open: an agent's terminal is the hub's, opened by its commands",
            ));
        }
        let title =
            str_arg(args, "title")?.unwrap_or_else(|| default_title(program.as_deref(), &env));
        // Beside another: its group, looked for before anything starts.
        let group = match str_arg(args, "beside")? {
            Some(b) => Some(
                self.lock()
                    .terms
                    .get(&b)
                    .map(|e| e.group.clone())
                    .ok_or_else(|| {
                        HubError::new(ErrorCode::NotFound, format!("no terminal {b}"))
                    })?,
            ),
            None => None,
        };
        self.start(Opening {
            program,
            args: list,
            cwd,
            env,
            size,
            title,
            purpose,
            account: None,
            container: None,
            group,
        })
    }

    /// A terminal that signs `account` in (`accounts.signIn`): `program` with `args` and `env` on
    /// top, in the home, purpose `signin`. One of the account's sign-in terminals whose program
    /// still runs is given again (`again: true`) instead of a second one.
    pub fn open_sign_in(
        &self,
        account: &str,
        program: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
        size: Size,
        title: String,
    ) -> Result<Value, HubError> {
        if let Some(data) = self.signing_in(account) {
            return Ok(data);
        }
        let mut all = Vec::new();
        if let Some(path) = &self.path {
            all.push(("PATH".to_string(), path.to_string_lossy().into_owned()));
        }
        all.extend(env);
        self.start(Opening {
            program: Some(program),
            args,
            cwd: self.home.clone().filter(|h| h.is_dir()),
            env: all,
            size,
            title,
            purpose: "signin".into(),
            account: Some(account.into()),
            container: None,
            group: None,
        })
    }

    /// A shell in `container` (`docker.shell`): `program` (docker or podman) `exec -it`
    /// [`--user user`] `container`, then bash when the container has it, else sh; in the home,
    /// purpose `docker`, titled with the container.
    pub fn open_docker(
        &self,
        program: String,
        container: &str,
        user: Option<&str>,
        size: Size,
    ) -> Result<Value, HubError> {
        let mut args = vec!["exec".to_string(), "-it".to_string()];
        if let Some(user) = user {
            args.extend(["--user".to_string(), user.to_string()]);
        }
        args.extend(
            [
                container,
                "sh",
                "-c",
                "command -v bash >/dev/null && exec bash || exec sh",
            ]
            .map(str::to_string),
        );
        let mut env = Vec::new();
        if let Some(path) = &self.path {
            env.push(("PATH".to_string(), path.to_string_lossy().into_owned()));
        }
        self.start(Opening {
            program: Some(program),
            args,
            cwd: self.home.clone().filter(|h| h.is_dir()),
            env,
            size,
            title: container.to_string(),
            purpose: "docker".into(),
            account: None,
            container: Some(container.to_string()),
            group: None,
        })
    }

    /// The account's sign-in terminal whose program still runs, as `{term, again, pid?}`.
    fn signing_in(&self, account: &str) -> Option<Value> {
        let inner = self.lock();
        let (term, e) = inner.terms.iter().find(|(_, e)| {
            e.purpose == "signin"
                && e.account.as_deref() == Some(account)
                && e.terminal.exit().is_none()
        })?;
        let mut data = json!({"term": term, "again": true});
        if let Some(pid) = e.terminal.pid() {
            data["pid"] = json!(pid);
        }
        Some(data)
    }

    /// The program of `o` on a new PTY; its end tells the hub to look whether it may stop.
    fn spawn(&self, o: &Opening) -> Result<Terminal, HubError> {
        let spawn = Spawn {
            program: o.program.clone(),
            args: o.args.clone(),
            cwd: o.cwd.clone(),
            env: o.env.clone(),
            size: o.size,
            ..Spawn::shell()
        };
        let terminal = Terminal::open(spawn).map_err(|e| {
            HubError::new(
                ErrorCode::Refused,
                format!("the terminal did not start: {e}"),
            )
        })?;
        let (ended, changed) = (self.ended.clone(), self.changed.clone());
        terminal.on_exit(move || {
            ended();
            changed();
        });
        if o.purpose == "signin"
            && let Some(account) = o.account.clone()
        {
            let signed_in = self.signed_in.clone();
            terminal.on_exit_with(move |exit| {
                if exit.code == 0 && !exit.closed && exit.signal.is_none() {
                    signed_in(&account);
                }
            });
        }
        Ok(terminal)
    }

    fn start(&self, o: Opening) -> Result<Value, HubError> {
        let terminal = self.spawn(&o)?;
        let pid = terminal.pid();
        let mut inner = self.lock();
        inner.next_term += 1;
        let term = format!("t{}", inner.next_term);
        inner.terms.insert(
            term.clone(),
            Entry {
                terminal: Arc::new(terminal),
                title: o.title.clone(),
                command: command_name(o.program.as_deref(), &o.env),
                purpose: o.purpose.clone(),
                account: o.account.clone(),
                group: o.group.clone().unwrap_or_else(|| term.clone()),
                opening: o,
                chat: None,
                agent: AgentShown::default(),
            },
        );
        drop(inner);
        (self.changed)();
        let mut data = json!({ "term": term });
        if let Some(pid) = pid {
            data["pid"] = json!(pid);
        }
        Ok(data)
    }

    /// `term.rerun`: a terminal whose program ended starts it again as it was opened, under the
    /// same id (so in the same place in `term.list`), at the size asked or its last one. Its old
    /// watchers are let go; a sign-in whose account has another sign-in running gives that one.
    fn rerun(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let (term, old) = self.terminal(args)?;
        if old.exit().is_none() {
            return Err(HubError::new(
                ErrorCode::Refused,
                format!("term.rerun: the program in {term} still runs"),
            ));
        }
        let size = match (args.get("cols"), args.get("rows")) {
            (None | Some(Value::Null), None | Some(Value::Null)) => old.size(),
            _ => size_arg(args)?,
        };
        let gone = || HubError::new(ErrorCode::NotFound, format!("no terminal {term}"));
        let mut o = {
            let inner = self.lock();
            match inner.terms.get(&term) {
                Some(e) if Arc::ptr_eq(&e.terminal, &old) => e.opening.clone(),
                _ => return Err(gone()),
            }
        };
        o.size = size;
        if o.purpose == "signin"
            && let Some(account) = &o.account
            && let Some(data) = self.signing_in(account)
        {
            return Ok(data);
        }
        let terminal = Arc::new(self.spawn(&o)?);
        let pid = terminal.pid();
        let mut inner = self.lock();
        match inner.terms.get_mut(&term) {
            // Closed (or started again) meanwhile: the new one goes.
            Some(e) if Arc::ptr_eq(&e.terminal, &old) => e.terminal = terminal,
            _ => {
                drop(inner);
                terminal.close();
                return Err(gone());
            }
        }
        // The old program's watchers: their stream has ended; the app subscribes again.
        inner.subs.retain(|_, w| {
            let old_one = w.terminal.upgrade().is_none_or(|t| Arc::ptr_eq(&t, &old));
            if old_one {
                w.closer.close();
            }
            !old_one
        });
        drop(inner);
        (self.changed)();
        let mut data = json!({ "term": term });
        if let Some(pid) = pid {
            data["pid"] = json!(pid);
        }
        Ok(data)
    }

    fn list(&self) -> Value {
        json!({ "terms": self.rows() })
    }

    /// Shows `pieces` of `chat`'s agent's commands in the chat's agent terminal, made when it has
    /// none (titled `nickname` · its command), and made anew when its agent's had ended. A
    /// command's lines come under a `$ <command>` line, its end on a line of its own when it did
    /// not end well (`[exit <code>]`, `[ended]` when its code is not known). A piece of a command
    /// not begun here (no `begins` before it) is shown too. A piece that only says a command
    /// line (its tool call's input came after its `terminal_info`) names a running command that
    /// had none; it makes no terminal.
    pub fn agent_show(&self, chat: &str, nickname: &str, pieces: &[AgentPiece]) {
        let shows = pieces.iter().any(|p| {
            p.begins
                || p.exit.is_some()
                || p.text.as_ref().is_some_and(|t| !t.is_empty())
                || p.input.as_ref().is_some_and(|t| !t.is_empty())
        });
        if !shows {
            let mut changed = false;
            {
                let mut inner = self.lock();
                if let Some(e) = inner.terms.values_mut().find(|e| {
                    e.purpose == AGENT
                        && e.chat.as_deref() == Some(chat)
                        && e.terminal.exit().is_none()
                }) {
                    for p in pieces {
                        changed |= e.named(nickname, p);
                    }
                }
            }
            if changed {
                (self.changed)();
            }
            return;
        }
        let mut changed = false;
        let mut inner = self.lock();
        let found = inner
            .terms
            .iter()
            .find(|(_, e)| e.purpose == AGENT && e.chat.as_deref() == Some(chat))
            .map(|(term, e)| (term.clone(), e.terminal.exit().is_some()));
        let term = match found {
            Some((term, false)) => term,
            Some((term, true)) => {
                // Its agent ended: a fresh one under the same id; the old one's watchers go.
                let old = inner.terms.get(&term).map(|e| e.terminal.clone());
                let size = old.as_ref().map_or(AGENT_SIZE, |t| t.size());
                if let Some(e) = inner.terms.get_mut(&term) {
                    e.terminal = Arc::new(display(size));
                    e.agent = AgentShown {
                        at_line_start: true,
                        ..AgentShown::default()
                    };
                }
                inner.subs.retain(|_, w| {
                    let old_one = w
                        .terminal
                        .upgrade()
                        .is_none_or(|t| old.as_ref().is_some_and(|o| Arc::ptr_eq(&t, o)));
                    if old_one {
                        w.closer.close();
                    }
                    !old_one
                });
                changed = true;
                term
            }
            None => {
                inner.next_term += 1;
                let term = format!("t{}", inner.next_term);
                let title = nickname.to_string();
                inner.terms.insert(
                    term.clone(),
                    Entry {
                        terminal: Arc::new(display(AGENT_SIZE)),
                        title: title.clone(),
                        command: String::new(),
                        purpose: AGENT.into(),
                        account: None,
                        group: term.clone(),
                        opening: Opening {
                            program: None,
                            args: Vec::new(),
                            cwd: None,
                            env: Vec::new(),
                            size: AGENT_SIZE,
                            title,
                            purpose: AGENT.into(),
                            account: None,
                            container: None,
                            group: None,
                        },
                        chat: Some(chat.into()),
                        agent: AgentShown {
                            at_line_start: true,
                            ..AgentShown::default()
                        },
                    },
                );
                changed = true;
                term
            }
        };
        let Some(e) = inner.terms.get_mut(&term) else {
            return;
        };
        let t = e.terminal.clone();
        let mut out = String::new();
        for p in pieces {
            if p.begins
                && !e.agent.running.iter().any(|(id, _)| *id == p.id)
                && !e.agent.ended.contains(&p.id)
            {
                e.agent.running.push((p.id.clone(), String::new()));
                changed = true;
            }
            changed |= e.named(nickname, p);
            let command = e
                .agent
                .running
                .iter()
                .find(|(id, _)| *id == p.id)
                .map(|(_, c)| c.clone())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| p.command.clone());
            let shown = &mut e.agent;
            let typed = p.input.as_deref().filter(|t| !t.is_empty());
            // What of its output is new: a whole output shows only what follows what was shown
            // of it; one that does not follow it is shown whole again, under a faint line.
            let (text, again) = match p.text.as_deref() {
                None => (None, false),
                Some(t) if !p.whole => {
                    let said = shown
                        .said
                        .entry(p.id.clone())
                        .or_insert(Some(String::new()));
                    if let Some(s) = said {
                        s.push_str(t);
                        if s.len() > SAID_MAX {
                            *said = None;
                        }
                    }
                    (Some(t.to_string()), false)
                }
                Some(w) => {
                    let before = shown
                        .said
                        .insert(p.id.clone(), (w.len() <= SAID_MAX).then(|| w.to_string()));
                    match before.as_ref().map(Option::as_deref) {
                        None | Some(Some("")) => (Some(w.to_string()), false),
                        Some(Some(s)) if w.starts_with(s) => {
                            (Some(w[s.len()..].to_string()), false)
                        }
                        _ => (Some(w.to_string()), true),
                    }
                }
            };
            let text = text.filter(|t| !t.is_empty() || again);
            let has_text = text.is_some() || typed.is_some();
            let bad_end = p.exit.is_some_and(|code| code != Some(0));
            if (has_text || bad_end) && shown.last.as_deref() != Some(p.id.as_str()) {
                if !shown.at_line_start {
                    out.push('\n');
                }
                out.push_str(&format!("\x1b[1m$ {}\x1b[0m\n", one_line(&command)));
                shown.last = Some(p.id.clone());
                shown.at_line_start = true;
            }
            if let Some(typed) = typed {
                // Faint, and its own control characters made plain: it is shown, never run.
                let plain: String = typed
                    .chars()
                    .map(|c| match c {
                        '\r' | '\n' => '\n',
                        c if c.is_control() => ' ',
                        c => c,
                    })
                    .collect();
                out.push_str(&format!("\x1b[2m{plain}\x1b[0m"));
                shown.at_line_start = plain.ends_with('\n');
            }
            if again {
                if !shown.at_line_start {
                    out.push('\n');
                }
                out.push_str("\x1b[2m[whole output]\x1b[0m\n");
                shown.at_line_start = true;
            }
            if let Some(text) = text.as_deref().filter(|t| !t.is_empty()) {
                out.push_str(text);
                shown.at_line_start = text.ends_with('\n');
            }
            if let Some(code) = p.exit {
                if bad_end {
                    if !shown.at_line_start {
                        out.push('\n');
                    }
                    match code {
                        Some(c) => out.push_str(&format!("\x1b[2m[exit {c}]\x1b[0m\n")),
                        None => out.push_str("\x1b[2m[ended]\x1b[0m\n"),
                    }
                    shown.at_line_start = true;
                }
                shown.said.remove(&p.id);
                let before = shown.running.len();
                shown.running.retain(|(id, _)| *id != p.id);
                changed |= shown.running.len() != before;
                if !shown.ended.contains(&p.id) {
                    if shown.ended.len() == ENDED_KEPT {
                        shown.ended.pop_front();
                    }
                    shown.ended.push_back(p.id.clone());
                }
            }
        }
        drop(inner);
        t.feed(out.as_bytes());
        if changed {
            (self.changed)();
        }
    }

    /// `chat`'s agent ended: its terminal ends too (it stays in the list, with its exit, until
    /// it is closed); what it showed as running is not any more.
    pub fn agent_ended(&self, chat: &str) {
        let t = {
            let mut inner = self.lock();
            let Some(e) = inner
                .terms
                .values_mut()
                .find(|e| e.purpose == AGENT && e.chat.as_deref() == Some(chat))
            else {
                return;
            };
            e.agent.running.clear();
            e.agent.said.clear();
            e.terminal.clone()
        };
        if t.exit().is_some() {
            return;
        }
        t.end(Exit {
            code: 0,
            signal: None,
            closed: false,
        });
        (self.changed)();
    }

    /// `term.rename`: the tab's name, trimmed; empty, the one it was opened with. Only a
    /// name that really changes tells the windows (`changed`); the same name again, or an
    /// empty one on a tab that has its starting name, sends no `term.list`.
    fn rename(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let term = str_arg(args, "term")?.ok_or_else(|| bad("term is required"))?;
        let title = str_arg(args, "title")?.ok_or_else(|| bad("title is required"))?;
        let title = title.trim();
        if title.chars().any(char::is_control) {
            return Err(bad(
                "term.rename: a name has no line break or other control character",
            ));
        }
        if title.chars().count() > 200 {
            return Err(bad("term.rename: title is too long"));
        }
        let (now, moved) = {
            let mut inner = self.lock();
            let e = inner
                .terms
                .get_mut(&term)
                .ok_or_else(|| HubError::new(ErrorCode::NotFound, format!("no terminal {term}")))?;
            let next = if title.is_empty() {
                e.opening.title.clone()
            } else {
                title.to_string()
            };
            let moved = next != e.title;
            e.title = next;
            (e.title.clone(), moved)
        };
        if moved {
            (self.changed)();
        }
        Ok(json!({ "term": term, "title": now }))
    }

    /// The `term.list` rows: each terminal as it is now.
    pub fn rows(&self) -> Vec<Value> {
        let inner = self.lock();
        inner
            .terms
            .iter()
            .map(|(term, e)| {
                let t = &e.terminal;
                let size = t.size();
                let mut row = json!({
                    "term": term,
                    "title": e.title,
                    "command": e.command,
                    "purpose": e.purpose,
                    "group": e.group,
                    "cols": size.cols,
                    "rows": size.rows,
                    "offset": t.offset(),
                });
                if let Some(pid) = t.pid() {
                    row["pid"] = json!(pid);
                }
                if let Some(account) = &e.account {
                    row["account"] = json!(account);
                }
                if let Some(chat) = &e.chat {
                    row["chat"] = json!(chat);
                }
                if let Some(container) = &e.opening.container {
                    row["container"] = json!(container);
                }
                if e.purpose == AGENT && t.exit().is_none() {
                    // Its foreground: the command that began last of those still running.
                    match e.agent.running.last() {
                        None => row["busy"] = json!(false),
                        Some((_, command)) => {
                            row["busy"] = json!(true);
                            if let Some(name) = program_of(command) {
                                row["program"] = json!(name);
                            }
                        }
                    }
                }
                match t.foreground() {
                    Some(Foreground::Own) => row["busy"] = json!(false),
                    Some(Foreground::Other { name, .. }) => {
                        row["busy"] = json!(true);
                        if let Some(name) = name {
                            row["program"] = json!(name);
                        }
                    }
                    None => {}
                }
                if let Some(exit) = t.exit() {
                    row["exit"] = exit_json(&exit);
                }
                row
            })
            .collect()
    }

    fn subscribe(&self, conn: &Conn, id: u64, args: &Map<String, Value>) {
        let (term, t) = match self.terminal(args) {
            Ok(x) => x,
            Err(e) => return conn.reply(id, Err(e)),
        };
        let since = match args.get("since") {
            None | Some(Value::Null) => None,
            Some(v) => match v.as_u64() {
                Some(n) => Some(n),
                None => return conn.reply(id, Err(bad("since must be an offset"))),
            },
        };
        let (start, viewer) = t.attach(since);
        let sub = {
            let mut inner = self.lock();
            inner.next_sub += 1;
            let sub = format!("ts{}", inner.next_sub);
            inner.subs.insert(
                sub.clone(),
                Watch {
                    conn: conn.id(),
                    closer: viewer.closer(),
                    terminal: Arc::downgrade(&t),
                },
            );
            sub
        };
        let seq = start.end();
        let mut data = json!({ "sub": sub, "seq": seq, "term": term });
        match &start {
            Start::Replay { data: bytes, .. } => data["replay"] = json!(b64(bytes)),
            Start::Snapshot(s) => data["snapshot"] = snapshot_json(s),
        }
        if let Some(exit) = t.exit() {
            data["exit"] = exit_json(&exit);
        }
        // In the events' lane: a large first answer must not be overtaken by the output after it.
        conn.reply_in(Lane::Chat, id, Ok(data));
        let fwd = Forward {
            conn: conn.clone(),
            sub: sub.clone(),
            term,
            seq,
            framed: conn.framing() == Framing::Framed,
        };
        let inner = self.inner.clone();
        let spawned = std::thread::Builder::new()
            .name("term-watch".into())
            .spawn(move || {
                fwd.run(viewer);
                inner
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .subs
                    .remove(&sub);
            });
        if spawned.is_err() {
            crate::errln!("faustiand: a terminal watcher could not start");
        }
    }

    fn unsubscribe(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        let sub = str_arg(args, "sub")?.ok_or_else(|| bad("sub is required"))?;
        let mut inner = self.lock();
        match inner.subs.get(&sub) {
            Some(w) if w.conn == conn.id() => {
                if let Some(w) = inner.subs.remove(&sub) {
                    w.closer.close();
                }
                Ok(json!({ "sub": sub }))
            }
            _ => Err(HubError::new(
                ErrorCode::NotFound,
                format!("no subscription {sub}"),
            )),
        }
    }

    fn input(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let (term, t) = self.terminal(args)?;
        let data = str_arg(args, "data")?.ok_or_else(|| bad("data is required"))?;
        t.write(data.as_bytes()).map_err(|e| {
            HubError::new(
                ErrorCode::Refused,
                format!("the terminal takes no input: {e}"),
            )
        })?;
        Ok(json!({ "term": term }))
    }

    fn resize(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let (term, t) = self.terminal(args)?;
        t.resize(size_arg(args)?).map_err(|e| {
            HubError::new(
                ErrorCode::Refused,
                format!("the terminal was not resized: {e}"),
            )
        })?;
        Ok(json!({ "term": term }))
    }

    fn close(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let (term, t) = self.terminal(args)?;
        {
            // Only the terminal looked up: one `term.rerun` put there meanwhile stays.
            let mut inner = self.lock();
            if inner
                .terms
                .get(&term)
                .is_some_and(|e| Arc::ptr_eq(&e.terminal, &t))
            {
                inner.terms.remove(&term);
            }
        }
        (self.changed)();
        // Its watchers keep their end of it until the exit reaches them.
        t.close();
        Ok(json!({ "term": term }))
    }
}

/// One watcher: reads its viewer and sends what it gets to its connection.
struct Forward {
    conn: Conn,
    sub: String,
    term: String,
    /// The output offset sent up to.
    seq: u64,
    framed: bool,
}

impl Forward {
    fn run(mut self, viewer: Viewer) {
        loop {
            let out = match viewer.recv_timeout(Duration::from_secs(3600)) {
                Ok(out) => out,
                Err(RecvTimeoutError::Timeout) if !self.conn.is_closed() => continue,
                Err(_) => return,
            };
            let ended = matches!(out, Output::Exit(_));
            if self.send(out).is_err() || ended {
                return;
            }
            // Held back while the connection is full: faustian-term then skips this watcher to
            // a snapshot instead of the hub queueing the flood for it.
            if self.conn.queued() > HIGH {
                while self.conn.queued() > LOW {
                    if self.conn.is_closed() {
                        return;
                    }
                    std::thread::sleep(DRAIN_LOOK);
                }
            }
        }
    }

    fn event(&self, event: &str, seq: u64, mut data: Map<String, Value>) -> Msg {
        data.insert("term".into(), json!(self.term));
        Msg::Event(Event {
            event: event.into(),
            sub: Some(self.sub.clone()),
            seq: Some(seq),
            data,
        })
    }

    fn send(&mut self, out: Output) -> Result<(), faustian_hub_wire::SendError> {
        match out {
            Output::Bytes { at, data } => {
                self.seq = at + data.len() as u64;
                if self.framed {
                    let mut header = Map::new();
                    header.insert("t".into(), json!("term.output"));
                    header.insert("sub".into(), json!(self.sub));
                    header.insert("seq".into(), json!(self.seq));
                    header.insert("term".into(), json!(self.term));
                    header.insert("at".into(), json!(at));
                    return self.conn.send_bin(Lane::Chat, header, data);
                }
                let mut m = Map::new();
                m.insert("at".into(), json!(at));
                m.insert("data".into(), json!(b64(&data)));
                let msg = self.event("term.output", self.seq, m);
                self.conn.send_in(Lane::Chat, &msg)
            }
            Output::Gap { from, snapshot } => {
                self.seq = snapshot.at;
                let mut m = Map::new();
                m.insert("from".into(), json!(from));
                m.insert("snapshot".into(), snapshot_json(&snapshot));
                let msg = self.event("term.gap", self.seq, m);
                self.conn.send_in(Lane::Chat, &msg)
            }
            Output::Exit(exit) => {
                let Value::Object(m) = exit_json(&exit) else {
                    unreachable!("exit_json gives an object")
                };
                let msg = self.event("term.exit", self.seq + 1, m);
                self.conn.send_in(Lane::Chat, &msg)
            }
        }
    }
}

/// A display terminal for an agent's commands, with the scrollback of a terminal's.
fn display(size: Size) -> Terminal {
    Terminal::display(
        size,
        faustian_term::RING_BYTES,
        faustian_term::HISTORY_LINES,
    )
}

/// `term.input` or `term.rerun` on an agent's terminal.
fn read_only(op: &str, term: &str) -> HubError {
    let mut e = HubError::new(
        ErrorCode::Refused,
        format!(
            "{op}: {term} shows an agent's commands, which the agent runs itself; it takes no input"
        ),
    );
    e.detail = json!({"code": "agent_term_read_only", "args": {"op": op, "term": term}})
        .as_object()
        .cloned();
    e
}

/// A command on one line: line breaks as spaces.
fn one_line(command: &str) -> String {
    command
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// An agent terminal's tab: the chat's name, then the command, cut to 200 characters in all.
fn title_of(nickname: &str, command: &str) -> String {
    let command = one_line(command);
    let title = if command.is_empty() {
        nickname.to_string()
    } else {
        format!("{nickname} · {command}")
    };
    title.chars().take(200).collect()
}

/// The program a command line runs first, by its file's name only (at most 64 characters).
fn program_of(command: &str) -> Option<String> {
    let first = command.split_whitespace().next()?;
    let name = first.rsplit(['/', '\\']).next()?.trim_matches(['"', '\'']);
    let name: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
    (!name.is_empty()).then_some(name)
}

fn str_arg(args: &Map<String, Value>, key: &str) -> Result<Option<String>, HubError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(bad(format!("{key} must be a string"))),
    }
}

pub(crate) fn size_arg(args: &Map<String, Value>) -> Result<Size, HubError> {
    let n = |k: &str| {
        args.get(k)
            .and_then(Value::as_u64)
            .filter(|n| (1..=1000).contains(n))
            .map(|n| n as u16)
            .ok_or_else(|| bad(format!("{k} must be a whole number from 1 to 1000")))
    };
    Ok(Size {
        cols: n("cols")?,
        rows: n("rows")?,
    })
}

/// The file name (no folder, no arguments) of what a terminal runs: `program`, else the login
/// shell the PTY starts (`SHELL` on Unix, `ComSpec` on Windows; from `env` set on top, else the
/// hub's own), as `CommandBuilder::new_default_prog` picks it.
fn command_name(program: Option<&str>, env: &[(String, String)]) -> String {
    let var = if cfg!(windows) { "ComSpec" } else { "SHELL" };
    let fallback = if cfg!(windows) { "cmd.exe" } else { "sh" };
    let from_env = || {
        env.iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(var))
            .map(|(_, v)| v.clone())
            .or_else(|| std::env::var(var).ok())
            .filter(|v| !v.is_empty())
    };
    let path = program.map(str::to_string).or_else(from_env);
    let path = path.as_deref().unwrap_or(fallback);
    // Both separators: a Windows path read on any system.
    path.rsplit(['/', '\\'])
        .next()
        .filter(|n| !n.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

/// The program's name, or the login shell's ([`command_name`]: `ComSpec` on Windows, `SHELL`
/// elsewhere, `env` set on top first), without its extension.
fn default_title(program: Option<&str>, env: &[(String, String)]) -> String {
    let name = command_name(program, env);
    std::path::Path::new(&name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or(name)
}

fn snapshot_json(s: &Snapshot) -> Value {
    json!({
        "at": s.at,
        "cols": s.size.cols,
        "rows": s.size.rows,
        "lines": s.lines,
        "cursor": [s.cursor.0, s.cursor.1],
        "alt": s.alt_screen,
        "ansi": b64(&s.ansi),
    })
}

fn exit_json(e: &Exit) -> Value {
    let mut v = json!({ "code": e.code, "closed": e.closed });
    if let Some(sig) = &e.signal {
        v["signal"] = json!(sig);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(id: &str, command: &str) -> AgentPiece {
        AgentPiece {
            id: id.into(),
            command: command.into(),
            ..AgentPiece::default()
        }
    }

    fn agent_rows(terms: &Terms) -> Vec<Value> {
        terms
            .rows()
            .into_iter()
            .filter(|r| r["purpose"] == AGENT)
            .collect()
    }

    fn lines(terms: &Terms, term: &str) -> Vec<String> {
        let t = terms.lock().terms[term].terminal.clone();
        let lines = t.snapshot().lines;
        let end = lines
            .iter()
            .rposition(|l| !l.is_empty())
            .map_or(0, |i| i + 1);
        lines[..end].to_vec()
    }

    /// m8yolw: one agent terminal per chat; a command's lines under its `$` line, another's
    /// under its own when they come between; Codex's adapter says `terminal_info` on every
    /// update, also after the end; a command line said after `terminal_info` names it then.
    #[test]
    fn an_agents_commands_show_one_terminal_per_chat() {
        let changes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = changes.clone();
        let terms = Terms::new(
            None,
            None,
            Arc::new(|| {}),
            Arc::new(move || {
                seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }),
        );
        // A tool call that is no command, nor says one: no terminal.
        terms.agent_show("c1", "Ödeme", &[]);
        terms.agent_show("c1", "Ödeme", &[piece("x", "")]);
        assert!(agent_rows(&terms).is_empty());

        terms.agent_show(
            "c1",
            "Ödeme",
            &[AgentPiece {
                begins: true,
                ..piece("a", "")
            }],
        );
        let row = &agent_rows(&terms)[0];
        let term = row["term"].as_str().unwrap().to_string();
        assert_eq!(
            (
                &row["chat"],
                &row["title"],
                &row["busy"],
                row.get("program")
            ),
            (&json!("c1"), &json!("Ödeme"), &json!(true), None)
        );
        // Its input comes after: the tab says it now.
        terms.agent_show("c1", "Ödeme", &[piece("a", "cargo build --release")]);
        let row = &agent_rows(&terms)[0];
        assert_eq!(
            (&row["title"], &row["program"]),
            (&json!("Ödeme · cargo build --release"), &json!("cargo"))
        );
        let b = AgentPiece {
            begins: true,
            text: Some("b1\n".into()),
            ..piece("b", "/usr/bin/make all")
        };
        terms.agent_show("c1", "Ödeme", &[b]);
        let text = |id: &str, t: &str| AgentPiece {
            begins: true,
            text: Some(t.into()),
            ..piece(id, "")
        };
        terms.agent_show("c1", "Ödeme", &[text("a", "a1\na2")]);
        terms.agent_show("c1", "Ödeme", &[text("a", "\n"), text("b", "b2\n")]);
        let end = |id: &str, code: Option<i64>| AgentPiece {
            begins: true,
            exit: Some(code),
            ..piece(id, "")
        };
        terms.agent_show("c1", "Ödeme", &[end("a", Some(0))]);
        assert_eq!(agent_rows(&terms)[0]["program"], "make", "b runs still");
        terms.agent_show("c1", "Ödeme", &[end("b", Some(2))]);
        // Said again after its end (Codex): not begun again.
        terms.agent_show("c1", "Ödeme", &[text("a", "")]);
        assert_eq!(agent_rows(&terms)[0]["busy"], false);
        assert_eq!(
            lines(&terms, &term),
            [
                "$ /usr/bin/make all",
                "b1",
                "$ cargo build --release",
                "a1",
                "a2",
                "$ /usr/bin/make all",
                "b2",
                "[exit 2]"
            ]
        );

        // Renamed, it keeps its name; its agent ends: it ends and stays; the next agent of the
        // chat shows anew under the same id.
        let args = |v: Value| v.as_object().unwrap().clone();
        terms
            .rename(&args(json!({"term": term, "title": "Benim"})))
            .unwrap();
        terms.agent_show(
            "c1",
            "Ödeme",
            &[AgentPiece {
                begins: true,
                ..piece("c", "ls")
            }],
        );
        assert_eq!(agent_rows(&terms)[0]["title"], "Benim");
        terms.agent_ended("c1");
        let row = &agent_rows(&terms)[0];
        assert!(
            row.get("exit").is_some() && row.get("busy").is_none(),
            "{row}"
        );
        assert_eq!(terms.running(), 0, "an agent terminal keeps no hub");
        terms.agent_show("c1", "Ödeme", &[text("d", "again\n")]);
        let rows = agent_rows(&terms);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["term"], json!(term));
        assert!(rows[0].get("exit").is_none());
        assert_eq!(lines(&terms, &term), ["$", "again"]);

        // A whole output after its pieces (Claude's): only what follows them; one that does
        // not follow them, whole again under a faint line.
        let whole = |id: &str, t: &str| AgentPiece {
            text: Some(t.into()),
            whole: true,
            ..piece(id, "")
        };
        terms.agent_show(
            "c1",
            "Ödeme",
            &[text("d", "x1\n"), whole("d", "again\nx1\nx2\n")],
        );
        assert_eq!(lines(&terms, &term), ["$", "again", "x1", "x2"]);
        terms.agent_show("c1", "Ödeme", &[whole("d", "other\n")]);
        assert_eq!(
            lines(&terms, &term),
            ["$", "again", "x1", "x2", "[whole output]", "other"]
        );

        // What Codex says was typed in: shown, faint, its line breaks as lines.
        terms.agent_show(
            "c1",
            "Ödeme",
            &[AgentPiece {
                input: Some("y\r".into()),
                ..piece("d", "")
            }],
        );
        assert_eq!(
            lines(&terms, &term),
            ["$", "again", "x1", "x2", "[whole output]", "other", "y"]
        );

        // Another chat's: its own terminal.
        terms.agent_show("c2", "Fatura", &[text("e", "x")]);
        assert_eq!(agent_rows(&terms).len(), 2);
        assert!(changes.load(std::sync::atomic::Ordering::SeqCst) > 0);
    }

    #[test]
    fn an_agent_terminals_program_is_its_commands_first_word() {
        assert_eq!(program_of("pnpm test").as_deref(), Some("pnpm"));
        assert_eq!(program_of("  /usr/bin/env  x").as_deref(), Some("env"));
        assert_eq!(
            program_of(r"C:\tools\cargo.exe build").as_deref(),
            Some("cargo.exe")
        );
        assert_eq!(program_of("\"git\" status").as_deref(), Some("git"));
        assert_eq!(program_of("   "), None);
        assert_eq!(title_of("Ödeme", "a\nb"), "Ödeme · a b");
        assert_eq!(title_of("Ödeme", ""), "Ödeme");
        assert_eq!(title_of("x", &"y".repeat(300)).chars().count(), 200);
    }

    #[test]
    fn sizes_are_checked() {
        let args = |v: Value| v.as_object().unwrap().clone();
        assert_eq!(
            size_arg(&args(json!({"cols": 80, "rows": 24}))).unwrap(),
            Size { cols: 80, rows: 24 }
        );
        for bad in [
            json!({"cols": 0, "rows": 24}),
            json!({"cols": 80, "rows": 1001}),
            json!({"cols": "80", "rows": 24}),
            json!({"rows": 24}),
        ] {
            assert!(size_arg(&args(bad.clone())).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_command_is_the_programs_file_name_only() {
        assert_eq!(command_name(Some("/usr/local/bin/pwsh"), &[]), "pwsh");
        assert_eq!(
            command_name(Some(r"C:\Windows\System32\cmd.exe"), &[]),
            "cmd.exe"
        );
        assert_eq!(command_name(Some("zsh"), &[]), "zsh");
        let shell = if cfg!(windows) { "ComSpec" } else { "SHELL" };
        let env = [(shell.to_string(), "/opt/bin/fish".to_string())];
        assert_eq!(
            command_name(None, &env),
            "fish",
            "the login shell set on top"
        );
    }

    #[test]
    fn the_default_title_is_the_program_name() {
        assert_eq!(default_title(Some("/usr/bin/vim"), &[]), "vim");
        assert_eq!(default_title(Some("claude.exe"), &[]), "claude");
        // No program: the login shell the PTY starts, as it is named where it runs: `ComSpec`
        // on Windows (not a `SHELL` some tool set there), `SHELL` elsewhere.
        let env = [
            ("SHELL".to_string(), "/opt/bin/fish".to_string()),
            ("ComSpec".to_string(), r"C:\tools\tcc.exe".to_string()),
        ];
        let shell = if cfg!(windows) { "tcc" } else { "fish" };
        assert_eq!(default_title(None, &env), shell);
    }

    #[test]
    fn an_exit_says_whether_it_was_closed() {
        let e = Exit {
            code: 1,
            signal: Some("Hangup".into()),
            closed: true,
        };
        assert_eq!(
            exit_json(&e),
            json!({"code": 1, "closed": true, "signal": "Hangup"})
        );
    }

    /// The hub stops: closing its terminals waits on a blocking thread, so the agents' ending
    /// joined with it goes on meanwhile and the two grace times do not add up. (On a
    /// one-thread runtime: a wait on the async thread would hold the other branch for the grace
    /// time.)
    #[cfg(unix)]
    #[test]
    fn closing_every_terminal_lets_the_rest_of_the_stop_go_on() {
        use faustian_term::Output;
        use std::time::Instant;
        let home = tempfile::tempdir().unwrap();
        let terms = Terms::new(None, None, Arc::new(|| {}), Arc::new(|| {}));
        // A program that ignores the hang-up: closing it takes the whole grace time.
        let opened = terms
            .open(
                json!({
                    "cmd": "/bin/sh",
                    "args": ["-c", "trap '' HUP; echo ready; exec sleep 30"],
                    "cwd": home.path(),
                    "env": {"HOME": home.path(), "ENV": ""},
                    "cols": 80,
                    "rows": 24,
                })
                .as_object()
                .unwrap(),
            )
            .unwrap();
        let term = opened["term"].as_str().unwrap().to_string();
        let terminal = terms.lock().terms[&term].terminal.clone();
        let (start, viewer) = terminal.attach(Some(0));
        let mut seen = match start {
            faustian_term::Start::Replay { data, .. } => data,
            faustian_term::Start::Snapshot(s) => s.ansi,
        };
        let until = Instant::now() + Duration::from_secs(10);
        while !String::from_utf8_lossy(&seen).contains("ready") {
            let left = until.saturating_duration_since(Instant::now());
            match viewer.recv_timeout(left) {
                Ok(Output::Bytes { data, .. }) => seen.extend(data),
                other => panic!("no \"ready\" within 10 s: {other:?}"),
            }
        }
        drop(viewer);
        drop(terminal);

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let began = Instant::now();
        let (closed, other) = rt.block_on(async {
            tokio::join!(
                async {
                    terms.close_all_async(Duration::from_secs(1)).await;
                    Instant::now()
                },
                async {
                    tokio::task::yield_now().await;
                    Instant::now()
                },
            )
        });
        assert!(
            closed - began >= Duration::from_millis(900),
            "the hang-up is ignored, so the grace time is waited"
        );
        assert!(
            other - began < Duration::from_millis(500),
            "the other branch waited {:?} for the terminals",
            other - began
        );
        assert_eq!(terms.running(), 0);
    }
}
