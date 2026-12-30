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
//! - `accounts.signIn` opens an account's sign-in terminal ([`Terms::open_sign_in`]): Claude
//!   Code with the account's folder, purpose `signin`, its account in `term.list`.
//! - A `term.list` row says whether another program is in the terminal's foreground than its
//!   own (`busy`: a shell running `vim` is, one at its prompt is not) and that program's name
//!   (`program`), read when it is asked ([`Terminal::foreground`]: on Windows, a process the
//!   program started that still runs); without `busy` once the program has ended.
//! - `term.rerun` starts a terminal whose program ended again as it was opened ([`Terms::rerun`]),
//!   under the same id; what it was opened with is kept in memory only.
//! - `term.rename` gives a tab another name ([`Terms::rename`]); an empty one gives back the name
//!   it was opened with. A rerun keeps it.
//! - When the list changes (a terminal opened, renamed, started again or closed, or its program
//!   ended) the hub is told ([`Terms::new`]'s `changed`): the app's connections get `term.list`
//!   on `events.subscribe`, so another window's tabs follow.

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
}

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
        }
    }

    /// Terminals whose program still runs: they keep the hub (it does not stop when idle, nor on
    /// `hub.stop {ifIdle}`), as an agent at work does.
    pub fn running(&self) -> usize {
        self.lock()
            .terms
            .values()
            .filter(|e| e.terminal.exit().is_none())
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
