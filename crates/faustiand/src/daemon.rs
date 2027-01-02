//! The hub's life: begin (lock, `hub.json` starting), cookie, listen, `ready`, serve until
//! `hub.stop`, a signal, or idle (no client connected, no agent at work and no terminal running
//! for the idle time: idle chats do not keep it), then stop: every agent is shut down (stdin closed, then killed
//! with what it started), and every terminal (hung up, then its process group killed).

use crate::hub::{Hub, Say};
use faustian_hub_life::{Begin, HubInfo, Root, SystemClock};
use faustian_hub_wire::{Listener, ServeOpts, Server};
use serde_json::json;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;

pub struct Opts {
    /// Exit after this long with no client connected and no agent at work; zero: never.
    pub idle: Duration,
}

/// `--ui-key-stdin`: the one line the starter wrote on this hub's stdin, then the pipe's end.
/// More than a line's bytes, or not a key, is refused.
pub fn read_ui_key(stdin: impl io::Read) -> Result<faustian_link::auth::UiKey, String> {
    use io::Read;
    let mut line = String::new();
    stdin
        .take(faustian_link::auth::HEX_LEN as u64 + 3)
        .read_to_string(&mut line)
        .map_err(|e| format!("--ui-key-stdin: cannot read stdin: {e}"))?;
    faustian_link::auth::UiKey::from_line(&line)
        .ok_or_else(|| "--ui-key-stdin: stdin did not carry a key".to_string())
}

/// Who the hub may give a fresh window's key: this build's verifier, which verifies nothing
/// (`faustian_hub_wire::verify::Real`), so none is given. With the test-only cargo feature
/// `test-verifier`, `FAUSTIAN_TEST_GENUINE` says instead: `hub-exe`, every process that runs this
/// hub's own executable (`verify::SameExe`: a test build of the app, opened again while its hub
/// runs on, is given a fresh key as a signed install is); otherwise the pids it names.
fn verifier() -> Arc<dyn faustian_hub_wire::verify::Verifier> {
    #[cfg(feature = "test-verifier")]
    if let Ok(pids) = std::env::var("FAUSTIAN_TEST_GENUINE") {
        if pids == "hub-exe"
            && let Ok(v) = faustian_hub_wire::verify::SameExe::of_self()
        {
            return Arc::new(v);
        }
        return Arc::new(faustian_hub_wire::verify::Fixed::of(
            pids.split(',').filter_map(|p| p.trim().parse().ok()),
        ));
    }
    Arc::new(faustian_hub_wire::verify::Real)
}

/// The default idle time: short, so the hub and its agents end soon after the window closes,
/// yet long enough to outlast a reconnect or the app being started again.
pub const IDLE: Duration = Duration::from_secs(30);

impl Default for Opts {
    fn default() -> Self {
        Opts { idle: IDLE }
    }
}

/// The hub's stdin from now on is the null device, and the pipe the window's key came on is
/// closed: what the hub starts (agents, terminals, tools) cannot get it, even one that would
/// inherit stdin. Nothing is left in that pipe once the key is read, but the pipe goes too.
pub fn stdin_to_null() {
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        if let Ok(null) = std::fs::File::open("/dev/null") {
            // SAFETY: both descriptors are open; dup2 closes the old stdin (the pipe) and makes
            // 0 a copy of the null device, whose own descriptor is closed with `null`.
            unsafe { libc::dup2(null.as_raw_fd(), libc::STDIN_FILENO) };
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::IntoRawHandle;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Console::{GetStdHandle, STD_INPUT_HANDLE, SetStdHandle};
        if let Ok(null) = std::fs::OpenOptions::new().read(true).open("NUL") {
            // SAFETY: the old handle is this process's stdin, closed once after it is replaced;
            // the null device's handle is kept as stdin for the life of the process.
            unsafe {
                let old = GetStdHandle(STD_INPUT_HANDLE);
                if SetStdHandle(STD_INPUT_HANDLE, null.into_raw_handle() as _) != 0
                    && !old.is_null()
                {
                    CloseHandle(old);
                }
            }
        }
    }
}

/// Runs the hub of `root` until it stops; the process exit code.
pub fn run(root: &Root, opts: &Opts) -> i32 {
    run_keyed(root, opts, None)
}

/// [`run`], with the window's key the app that started this hub gave it on stdin
/// (`--ui-key-stdin`, [`read_ui_key`]): the `ui` connection that proves it is the proven window
/// (`faustian_hub_wire::Conn::proven_ui`). In memory only, and kept only as
/// `faustian_hub_wire::verify::piped_key` says: a signed hub keeps it from the app alone.
pub fn run_keyed(root: &Root, opts: &Opts, ui_key: Option<faustian_link::auth::UiKey>) -> i32 {
    run_with(root, opts, ui_key, false)
}

/// [`run_keyed`], and `headless` (`--headless`): a server with no screen; `hub.status` says it,
/// and the CLI's commands run with no window open.
pub fn run_with(
    root: &Root,
    opts: &Opts,
    ui_key: Option<faustian_link::auth::UiKey>,
    headless: bool,
) -> i32 {
    // The key came on stdin: no process the hub starts gets the pipe it came in.
    if ui_key.is_some() {
        stdin_to_null();
    }
    // Asked at once: the starter waits for the hub, so it is still the parent.
    let ui_key = faustian_hub_wire::verify::piped_key(
        ui_key,
        &faustian_hub_wire::verify::Real,
        faustian_hub_wire::verify::parent_pid(),
    );
    let info = HubInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        build: "dev".into(),
    };
    let mut hub = match faustian_hub_life::Hub::begin(root, &info, &SystemClock) {
        Ok(Begin::Owner(h)) => h,
        Ok(Begin::AlreadyRunning { pid, state }) => {
            crate::errln!("faustiand: already running (pid {pid:?}, {state:?})");
            return 0;
        }
        Err(e) => {
            crate::errln!("faustiand: cannot start: {e}");
            return 1;
        }
    };
    let log = Mutex::new(hub.open_log().ok());
    let say: Say = Arc::new(move |what: &str, data: serde_json::Value| {
        if let Some(l) = log.lock().unwrap().as_mut() {
            let _ = l.event(crate::chats::now_ms(), what, Some(&data));
            let _ = l.flush();
        }
    });
    say("start", json!({"pid": std::process::id()}));
    // The end of the user's session, on Windows (yhlmru): told by a hidden window, which answers
    // Windows once `_session_finished` is dropped, at this function's end, the hub stopped.
    #[cfg(windows)]
    let crate::session_end::SessionEnd {
        ended: session_ended,
        note: session_note,
        finished: _session_finished,
    } = crate::session_end::listen();
    // The command MCP clients outside Faustian run (HUB-31): this build, written at each start.
    if let Ok(exe) = std::env::current_exe()
        && let Err(e) = crate::mcp::launcher::write(root.path(), &exe)
    {
        say("mcp.launcher", json!({"error": e.to_string()}));
    }
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            crate::errln!("faustiand: {e}");
            return 1;
        }
    };
    let served = rt.block_on(async {
        // Where its agents' processes are told from (o29j8t): taken before the hub listens or
        // starts any agent, so no connection is ever looked up before it.
        let tree = crate::tree::Tree::take().await;
        let tree_notes = tree.notes();
        let cookie = faustian_link::auth::write_cookie(&root.data_root().cookie())?;
        let listener = Listener::bind(&root.address())?;
        let (stop_tx, mut stop_rx) = watch::channel(false);
        let test_ops = std::env::var("FAUSTIAN_TEST_OPS").is_ok_and(|v| v == "1");
        let ops = Hub::new(
            root.path(),
            crate::chats::now_ms(),
            stop_tx,
            test_ops,
            say.clone(),
            tree,
        );
        let mut serve = ServeOpts::new(faustian_proto::HubInfo {
            version: info.version.clone(),
            build: Some(info.build.clone()),
            pid: Some(std::process::id() as u64),
            started: Some(crate::chats::now_ms()),
            safe_mode: Some(false),
            root: None,
        });
        serve.cookie = Some(cookie);
        serve.ui_key = ui_key;
        // Who may be given a fresh window's key ([`verifier`]); a hub with test ops gives none.
        serve.verifier = (!test_ops).then(verifier);
        serve.features = vec!["page".into()];
        let server = Server::new(serve, ops.clone());
        ops.set_server(server.clone());
        ops.set_headless(headless);
        // How the hub tells an agent's process, and why not by cgroup (o29j8t).
        for (key, note) in tree_notes {
            server.note(key, note);
        }
        // Whether the end of the session reaches the hub: `"window"`, else why not.
        #[cfg(windows)]
        server.note("sessionEnd", session_note.clone());
        // The team socket ([`crate::team`]); without it team chats get no tools.
        let team_at = crate::team::address(root.path(), &root.address());
        if let faustian_link::discover::Address::Socket(p) = &team_at {
            // One an earlier hub left (this one holds the lock).
            let _ = std::fs::remove_file(p);
        }
        match Listener::bind(&team_at) {
            Ok(l) => {
                ops.set_team_address(team_at);
                tokio::spawn(ops.clone().serve_team(l));
                // The one HTTP MCP endpoint of the team chats (HUB-31), kept while the hub
                // runs; dropped with the runtime, which ends it.
                if let Ok(exe) = std::env::current_exe() {
                    let (port, seen) = watch::channel(None);
                    ops.set_mcp_port(seen);
                    let keep = crate::mcp::keep::keep(exe, root.path().into(), say.clone(), port);
                    tokio::spawn(keep);
                }
            }
            Err(e) => (say)("team.unavailable", json!({"error": e.to_string()})),
        }
        // Signed in or out in a terminal: seen as it happens ([`crate::signins`]). Without a
        // watch, or when the system stops giving one, it says so once and the accounts are
        // read when asked.
        let (seen_tx, mut seen) = tokio::sync::mpsc::unbounded_channel();
        let mut told = false;
        let mut watch = match crate::signins::watch(root.path(), seen_tx) {
            Ok(w) => Some(w),
            Err(e) => {
                (say)("accounts.unwatched", json!({"error": e}));
                told = true;
                None
            }
        };
        let me = ops.clone();
        let tell = say.clone();
        tokio::spawn(async move {
            use crate::signins::Seen;
            let mut changed = true;
            loop {
                if changed {
                    if let Some(e) = watch.as_mut().and_then(crate::signins::Watch::follow)
                        && !std::mem::replace(&mut told, true)
                    {
                        (tell)("accounts.unwatched", json!({"error": e}));
                    }
                    me.accounts_seen();
                }
                let Some(first) = seen.recv().await else {
                    break;
                };
                // A burst of writes is looked at once.
                changed = false;
                for s in std::iter::once(first).chain(std::iter::from_fn(|| seen.try_recv().ok())) {
                    match s {
                        Seen::Changed => changed = true,
                        Seen::Failed(e) => {
                            if !std::mem::replace(&mut told, true) {
                                (tell)("accounts.unwatched", json!({"error": e}));
                            }
                        }
                    }
                }
            }
        });
        // A project's files changed (v2, an editor, git): seen as it happens
        // ([`crate::projects::watch`]); a burst goes to events subscribers once it is over.
        // `FAUSTIAN_TEST_NO_PROJECT_WATCH=1` (a test's own hub only): not watched, so that a
        // test of a file changed under a page that has not read it again is not decided by
        // how soon the watch tells it ([`crate::projects::watch::QUIET`]).
        let watched = !std::env::var("FAUSTIAN_TEST_NO_PROJECT_WATCH").is_ok_and(|v| v == "1");
        // `FAUSTIAN_TEST_PROJECT_WATCH_LATE_MS=<ms>` (a test's own hub only): each burst is
        // taken that much later, as on a busy machine, so that a test shows what the hub does
        // when the watch tells a change after the next one was made.
        let late = std::env::var("FAUSTIAN_TEST_PROJECT_WATCH_LATE_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .map(Duration::from_millis);
        let (projects_tx, mut projects_seen) = tokio::sync::mpsc::unbounded_channel();
        match watched.then(|| crate::projects::watch::watch(projects_tx)) {
            Some(Ok(w)) => {
                let me = ops.clone();
                tokio::task::block_in_place(|| me.set_projects_watch(w));
                tokio::spawn(async move {
                    while let Some(first) = projects_seen.recv().await {
                        if let Some(late) = late {
                            tokio::time::sleep(late).await;
                        }
                        let burst = crate::projects::watch::gather(first, &mut projects_seen).await;
                        me.projects_seen(burst);
                    }
                });
            }
            Some(Err(e)) => (say)("projects.unwatched", json!({"error": e})),
            None => {}
        }
        let loaded = ops.load();
        if loaded > 0 {
            (say)("chats.loaded", json!({"chats": loaded}));
        }
        // The item chats bound before the hub ended are bound again, from the items' runtime.
        tokio::task::block_in_place(|| ops.rebind_item_chats());
        hub.ready()?;
        let srv = server.clone();
        let serving = tokio::spawn(async move { srv.serve(listener).await });
        #[cfg(unix)]
        let terminated = Terminated::new();
        #[cfg(windows)]
        let terminated = Terminated::new(session_ended);
        let why = wait_for_stop(&server, &ops, &mut stop_rx, opts.idle, terminated).await;
        // From here on no new connection, and hub.json says so: a client that comes now finds
        // no hub and starts the next one (it waits for this one's lock), instead of reaching
        // this one as it goes. The connections there are stay until the end.
        serving.abort();
        let _ = serving.await;
        let _ = hub.set_state(faustian_hub_life::hub_json::HubState::Stopping);
        ops.not_listening();
        if why == "hub.stop" {
            // The answer to hub.stop leaves first: the end below drops the writer with it.
            ops.stop_answered(Duration::from_secs(3)).await;
        }
        // Together: the agents' and the terminals' grace times do not add up.
        tokio::join!(ops.stop_agents(), ops.close_terminals());
        ops.save_dirty();
        Ok::<_, io::Error>(why)
    });
    rt.shutdown_timeout(Duration::from_millis(500));
    match served {
        Ok(why) => {
            say("stop", json!({"why": why}));
            match hub.stop() {
                Ok(()) => 0,
                Err(e) => {
                    crate::errln!("faustiand: stopping: {e}");
                    1
                }
            }
        }
        Err(e) => {
            say("failed", json!({"error": e.to_string()}));
            crate::errln!("faustiand: {e}");
            1
        }
    }
}

/// How often changed chats are written: 500 ms, or `FAUSTIAN_SAVE_TICK_MS` (a test sets it long
/// to see that what must be kept is written at once).
fn save_tick() -> Duration {
    std::env::var("FAUSTIAN_SAVE_TICK_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map_or(Duration::from_millis(500), Duration::from_millis)
}

/// How often a chat waiting for something to be installed is looked at ([`Hub::setup_seen`]):
/// each second; `FAUSTIAN_SETUP_TICK_MS` sets it, 0 for never (a test that the asking alone
/// does it, `accounts.list`).
fn setup_tick() -> Option<Duration> {
    let ms = std::env::var("FAUSTIAN_SETUP_TICK_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    (ms > 0).then(|| Duration::from_millis(ms))
}

async fn wait_for_stop(
    server: &Server,
    ops: &Arc<Hub>,
    stop: &mut watch::Receiver<bool>,
    idle: Duration,
    mut terminated: Terminated,
) -> &'static str {
    use tokio::time::{Instant, sleep_until};
    // Nothing here wakes on its own while nothing happens: each step is due some time after
    // the hub was told something may have changed (`Hub::poke`: a call, a connection that
    // ended, a chat's change), or while it may change unsaid (an agent at work).
    let save_after = save_tick();
    // The chat list for events subscribers, at most one `chat.list` per 150 ms: at once after
    // a change when none went in the last 150 ms, else 150 ms after the last.
    let list_after = Duration::from_millis(150);
    let mut list_last = Instant::now() - list_after;
    // A chat waiting for something to be installed starts once it is ([`Hub::setup_seen`]).
    let setup_every = setup_tick();
    let far = || Instant::now() + Duration::from_secs(86_400);
    let mut list_due = Some(Instant::now());
    let mut save_due: Option<Instant> = None;
    let mut setup_due: Option<Instant> = None;
    // Since when no client is connected and no agent is at work (the window closed, say):
    // idle chats do not keep the hub; their agents end with it.
    let mut quiet_since: Option<Instant> = None;
    loop {
        let now = Instant::now();
        if setup_due.is_none()
            && let Some(every) = setup_every
            && ops.any_setup_waiting()
        {
            setup_due = Some(now + every);
        }
        let quiet =
            server.conns().is_empty() && ops.working_count() == 0 && ops.terminals_running() == 0;
        if !quiet {
            quiet_since = None;
        } else if quiet_since.is_none() {
            quiet_since = Some(now);
        }
        let idle_due = quiet_since.filter(|_| !idle.is_zero()).map(|q| q + idle);
        tokio::select! {
            _ = stop.changed() => return "hub.stop",
            why = terminated.recv() => return why,
            _ = ops.changed() => {
                let now = Instant::now();
                list_due.get_or_insert(now.max(list_last + list_after));
                save_due.get_or_insert(now + save_after);
            }
            _ = ops.save_wanted() => ops.save_dirty(),
            _ = sleep_until(list_due.unwrap_or_else(far)), if list_due.is_some() => {
                ops.publish_list();
                list_last = Instant::now();
                // An agent at work changes what its row says as it goes, without a call.
                list_due = ops.busy().then(|| Instant::now() + list_after);
            }
            _ = sleep_until(save_due.unwrap_or_else(far)), if save_due.is_some() => {
                ops.save_dirty();
                save_due = ops.busy().then(|| Instant::now() + save_after);
            }
            _ = sleep_until(setup_due.unwrap_or_else(far)), if setup_due.is_some() => {
                setup_due = None;
                ops.setup_seen();
            }
            _ = sleep_until(idle_due.unwrap_or_else(far)), if idle_due.is_some() => {
                if server.conns().is_empty()
                    && ops.working_count() == 0
                    && ops.terminals_running() == 0
                {
                    ops.save_dirty();
                    return "idle";
                }
            }
        }
        ops.woke();
    }
}

/// The signals that end the hub, listened to from before its loop to its end (5bzzdj): one that
/// comes while the loop does something else waits for its next turn. A listener made anew each
/// turn missed it: the signal reached none, and the hub ran on until killed.
#[cfg(unix)]
struct Terminated(Option<(tokio::signal::unix::Signal, tokio::signal::unix::Signal)>);

#[cfg(unix)]
impl Terminated {
    fn new() -> Self {
        use tokio::signal::unix::{SignalKind, signal};
        Terminated(
            match (
                signal(SignalKind::terminate()),
                signal(SignalKind::interrupt()),
            ) {
                (Ok(t), Ok(i)) => Some((t, i)),
                _ => None,
            },
        )
    }

    /// Once one comes: why the hub stops.
    async fn recv(&mut self) -> &'static str {
        match &mut self.0 {
            Some((t, i)) => {
                tokio::select! { _ = t.recv() => {}, _ = i.recv() => {} }
                "signal"
            }
            None => std::future::pending().await,
        }
    }
}

/// As on Unix, for a hub that runs with a console (Ctrl+C, its console closed); and the end of
/// the user's session, which reaches the hub Faustian starts with no console only through its
/// hidden window ([`crate::session_end`], yhlmru).
#[cfg(windows)]
struct Terminated {
    console: Option<(
        tokio::signal::windows::CtrlC,
        tokio::signal::windows::CtrlClose,
    )>,
    session: Option<tokio::sync::mpsc::UnboundedReceiver<()>>,
}

#[cfg(windows)]
impl Terminated {
    fn new(session: Option<tokio::sync::mpsc::UnboundedReceiver<()>>) -> Self {
        use tokio::signal::windows::{ctrl_c, ctrl_close};
        Terminated {
            console: match (ctrl_c(), ctrl_close()) {
                (Ok(c), Ok(x)) => Some((c, x)),
                _ => None,
            },
            session,
        }
    }

    /// Once one comes: why the hub stops.
    async fn recv(&mut self) -> &'static str {
        let Terminated { console, session } = self;
        let console = async {
            match console {
                Some((c, x)) => tokio::select! { _ = c.recv() => {}, _ = x.recv() => {} },
                None => std::future::pending().await,
            }
        };
        let session = async {
            // None from it: its window's thread is gone; nothing more comes.
            if let Some(s) = session
                && s.recv().await.is_some()
            {
                return;
            }
            std::future::pending::<()>().await
        };
        tokio::select! {
            _ = console => "signal",
            _ = session => "session end",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hub_waits_briefly_after_its_last_client() {
        let idle = Opts::default().idle;
        assert!(idle >= Duration::from_secs(10), "a reconnect fits in it");
        assert!(
            idle <= Duration::from_secs(60),
            "the window closed: end soon"
        );
    }
}
