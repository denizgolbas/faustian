//! HUB-11's integration test (item c98tv5): against a hub process started on demand, on the
//! socket (Unix) or pipe (Windows) the data root names.
//!
//! **The hub comes from one place, [`hub_under_test`]:** `FAUSTIAN_TEST_HUBD` (the real faustiand,
//! once it has its wire layer; started with `FAUSTIAN_TEST_OPS=1`), else the test-only stand-in
//! `faustian-hubd-stub` (faustian-hub-life's real life cycle with a few ops; see its docs). What
//! the tests need from a hub:
//! - the handshake: NDJSON, `welcome` with protocol 4, `client` and `nonce`, then the cookie's
//!   `auth`;
//! - `hub.status` (`HubStatusData` with `protocol` and `pid`), `hub.stop` (clean stop);
//! - `chat.subscribe {chat, since?}` → `ChatPage` with `sub`, `epoch`, `seq`, then `chat.delta`
//!   events with the subscription's `seq`; with `since` in the ring, exactly the missed deltas,
//!   else `reset: true`; a new epoch for each start; `chat.unsubscribe {sub}`;
//! - test ops: `test.emit {chat, n, text}` → `{seq, live}` (deltas whose text op adds
//!   `"<text> <seq>"`), `test.drop {client}` (closes that connection at once).
//!
//! The tests of the client's own start errors (a failed start, a hub never ready) use the stand-in
//! always: they need a hub that fails on purpose.
//!
//! Every test uses its own scratch data root, and kills every hub process it spawned (the
//! `Starter` records them), never by name.

use faustian_hub_client::{
    ConnectError, HubClient, HubOpts, HubProgram, StartError, ensure_running,
};
use faustian_hub_life::Root;
use faustian_hub_life::hub_json::{self, HubState};
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{Backoff, StreamItem};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::{Instant, timeout};

const STUB: &str = env!("CARGO_BIN_EXE_faustian-hubd-stub");

/// A scratch data root with a short path (a Unix socket path must stay under ~100 bytes). On
/// drop, the hub it ran (if still alive) is killed.
struct Scratch {
    dir: tempfile::TempDir,
    /// Shared by every client of the test, so every process they spawned is known.
    starter: faustian_hub_client::Starter,
}

impl Scratch {
    fn new() -> Scratch {
        let base = if cfg!(unix) {
            PathBuf::from("/tmp")
        } else {
            std::env::temp_dir()
        };
        let dir = tempfile::Builder::new()
            .prefix("fhc")
            .tempdir_in(base)
            .unwrap();
        let starter = faustian_hub_client::Starter::new(Root::new(dir.path()));
        Scratch { dir, starter }
    }

    fn root(&self) -> Root {
        Root::new(self.dir.path())
    }

    fn hub_pid(&self) -> Option<u32> {
        hub_json::read(&self.root().hub_json())
            .ok()
            .flatten()
            .map(|j| j.pid)
    }

    fn hub_state(&self) -> Option<HubState> {
        hub_json::read(&self.root().hub_json())
            .ok()
            .flatten()
            .map(|j| j.state)
    }

    fn opts(&self, may_start: bool) -> HubOpts {
        self.opts_with(may_start, hub_under_test())
    }

    fn opts_with(&self, may_start: bool, program: HubProgram) -> HubOpts {
        let mut o = HubOpts::new(self.root(), "hub-client-test").may_start(may_start);
        o.starter = self.starter.clone();
        o.starter.program = Some(program);
        o.link.timeout = Duration::from_secs(10);
        o.link.reconnect = Some(Backoff {
            first: Duration::from_millis(100),
            max: Duration::from_millis(400),
            give_up_after: Some(Duration::from_secs(20)),
        });
        o
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Some(pid) = self.hub_pid()
            && self.hub_state() != Some(HubState::Stopping)
        {
            kill(pid);
        }
        // Anything spawned that still runs (a late starter that became the next hub as the
        // test's hub stopped) is killed, and reaped before the folder goes.
        for (pid, status) in self.starter.spawned() {
            if status.is_none() {
                kill(pid);
            }
        }
        assert!(
            self.starter.wait_spawned(Duration::from_secs(10)),
            "spawned hubs did not end: {:?}",
            self.starter.spawned()
        );
    }
}

/// The hub the tests run against: `FAUSTIAN_TEST_HUBD`, else the stand-in, which exits by itself
/// after 20 s without a connection (a test that fails half-way leaves nothing running for long).
fn hub_under_test() -> HubProgram {
    match std::env::var_os("FAUSTIAN_TEST_HUBD").filter(|p| !p.is_empty()) {
        Some(real) => HubProgram::new(real).env("FAUSTIAN_TEST_OPS", "1"),
        None => HubProgram::new(STUB).arg("--idle-ms").arg("20000"),
    }
}

fn kill(pid: u32) {
    #[cfg(unix)]
    // SAFETY: kill has no memory preconditions; the pid is the test's own hub.
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGKILL);
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .output();
    }
}

fn fails(r: Result<faustian_link::Link, ConnectError>) -> ConnectError {
    match r {
        Ok(_) => panic!("connected, but an error was expected"),
        Err(e) => e,
    }
}

/// Waits until `f` holds, checking every 20 ms (the hub is another process: there is no event to
/// wait on), and fails the test after `limit`.
async fn wait_until(what: &str, limit: Duration, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + limit;
    let mut check = tokio::time::interval(Duration::from_millis(20));
    while !f() {
        assert!(Instant::now() < end, "timed out waiting: {what}");
        check.tick().await;
    }
}

/// The next stream item, within 10 s.
async fn next(s: &mut faustian_link::EventStream) -> StreamItem {
    timeout(Duration::from_secs(10), s.next())
        .await
        .expect("a stream item within 10 s")
        .expect("the stream has not ended")
}

/// A delta's seq and its text.
fn seq_text(item: &StreamItem) -> (u64, String) {
    match item {
        StreamItem::Event(e) => {
            assert_eq!(e.event, "chat.delta");
            (
                e.seq.expect("a delta has a seq"),
                e.data["ops"][0]["add"].as_str().unwrap().to_string(),
            )
        }
        other => panic!("expected a delta, got {other:?}"),
    }
}

async fn stop_hub(c: &HubClient, scratch: &Scratch) {
    let pid = scratch.hub_pid().unwrap();
    c.call_raw("hub.stop", json!({})).await.unwrap();
    wait_until("the hub ends cleanly", Duration::from_secs(10), || {
        !pid_alive(pid)
    })
    .await;
    assert_eq!(scratch.hub_state(), Some(HubState::Stopping));
}

/// The acceptance box: start on demand, call, subscribe, drop the socket, resume with no lost
/// delta (and none twice).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn starts_on_demand_calls_subscribes_and_resumes_after_a_drop() {
    let scratch = Scratch::new();
    assert_eq!(scratch.hub_pid(), None, "no hub before the first client");

    // Start on demand.
    let a = HubClient::connect(scratch.opts(true))
        .await
        .expect("started");
    let pid = scratch.hub_pid().expect("hub.json written");
    assert_eq!(scratch.hub_state(), Some(HubState::Ready));
    assert!(pid_alive(pid));

    // Call.
    let status: Value = a.call_raw("hub.status", json!({})).await.unwrap();
    assert_eq!(
        status["pid"], pid,
        "the call reached the hub that was started"
    );
    assert_eq!(status["protocol"], faustian_proto::PROTOCOL);

    // A second client finds the running hub: no second start.
    let b = HubClient::connect(scratch.opts(true)).await.unwrap();
    let st_b: Value = b.call_raw("hub.status", json!({})).await.unwrap();
    assert_eq!(st_b["pid"], pid);

    // Subscribe.
    let (page, mut stream) = a.subscribe_chat("c1").await.unwrap();
    assert_eq!(page["seq"].as_u64(), Some(0));
    let epoch = page["epoch"].as_u64().expect("the page has an epoch");

    let emit = |n: u64| {
        let b = b.clone();
        async move {
            b.call_raw("test.emit", json!({"chat": "c1", "n": n, "text": "d"}))
                .await
                .unwrap()
        }
    };
    let r = emit(20).await;
    assert_eq!(
        (r["seq"].as_u64(), r["live"].as_u64()),
        (Some(20), Some(20))
    );
    let mut seen = Vec::new();
    for _ in 0..20 {
        seen.push(seq_text(&next(&mut stream).await));
    }

    // Drop the socket (the hub closes A's connection), then 30 deltas while A is away.
    let dropped = b
        .call_raw("test.drop", json!({"client": a.welcome().client}))
        .await
        .unwrap();
    assert_eq!(dropped["dropped"], true);
    let r = emit(30).await;
    assert_eq!(
        (r["seq"].as_u64(), r["live"].as_u64()),
        (Some(50), Some(0)),
        "the 30 deltas were made while A had no connection, so none reached it live"
    );

    // A notices, reconnects and resumes exactly.
    match next(&mut stream).await {
        StreamItem::Disconnected(_) => {}
        other => panic!("expected Disconnected, got {other:?}"),
    }
    match next(&mut stream).await {
        StreamItem::Resumed { exact: true, data } => {
            assert_eq!(data["epoch"].as_u64(), Some(epoch));
            assert!(data.get("reset").is_none(), "{data}");
        }
        other => panic!("expected an exact resume, got {other:?}"),
    }
    for _ in 0..30 {
        seen.push(seq_text(&next(&mut stream).await));
    }
    // And live again.
    let r = emit(5).await;
    assert_eq!(r["live"].as_u64(), Some(5));
    for _ in 0..5 {
        seen.push(seq_text(&next(&mut stream).await));
    }

    let want: Vec<(u64, String)> = (1..=55).map(|n| (n, format!("d {n}"))).collect();
    assert_eq!(seen, want, "every delta once, in order");
    assert!(
        stream.try_next().is_none(),
        "nothing after the last delta (no duplicate)"
    );
    assert_eq!(a.link().stats().connections, 2, "one reconnect");
    let st: Value = b.call_raw("hub.status", json!({})).await.unwrap();
    // The stand-in counts resumes; a hub without the counters is judged by the stream alone.
    if st.get("resumes").is_some() {
        assert_eq!(
            (st["resumes"].as_u64(), st["resets"].as_u64()),
            (Some(1), Some(0)),
            "the hub replayed from the client's seq; it did not reset"
        );
    }
    assert_eq!(st["pid"], pid, "the same hub throughout");

    stop_hub(&b, &scratch).await;
}

/// No hub and no permission to start one: `not-running` (exit 3), and nothing is spawned.
#[tokio::test]
async fn without_may_start_nothing_is_started() {
    let scratch = Scratch::new();
    let err = fails(ensure_running(&scratch.opts(false)).await);
    assert!(matches!(err, ConnectError::NotRunning(_)), "{err:?}");
    assert_eq!((err.word().as_str(), err.exit()), ("not-running", 3));
    assert!(scratch.starter.spawned().is_empty(), "nothing was spawned");
    assert!(!scratch.root().hub_json().exists(), "no hub was started");
}

/// plan/05 §11: two `ensure_running` at once → one hub.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn starters_at_once_reach_one_hub() {
    let scratch = Scratch::new();
    let mut tasks = Vec::new();
    for _ in 0..6 {
        let o = scratch.opts(true);
        tasks.push(tokio::spawn(async move { HubClient::connect(o).await }));
    }
    let mut pids = Vec::new();
    let mut clients = Vec::new();
    for t in tasks {
        let c = t.await.unwrap().expect("every starter connects");
        let st: Value = c.call_raw("hub.status", json!({})).await.unwrap();
        pids.push(st["pid"].as_u64().unwrap());
        clients.push(c);
    }
    pids.sort_unstable();
    pids.dedup();
    assert_eq!(pids.len(), 1, "one hub for all starters: {pids:?}");
    assert_eq!(Some(pids[0] as u32), scratch.hub_pid());
    stop_hub(&clients[0], &scratch).await;

    // A hub stopped on purpose is not started again by the clients that stay connected: each
    // dials three more times (back-off rounds) and finds nothing, and nothing is spawned.
    let spawned = scratch.starter.spawned().len();
    let before: Vec<u64> = clients.iter().map(HubClient::dials).collect();
    wait_until(
        "three reconnect rounds of every client",
        Duration::from_secs(10),
        || clients.iter().zip(&before).all(|(c, b)| c.dials() >= b + 3),
    )
    .await;
    assert_eq!(
        scratch.starter.spawned().len(),
        spawned,
        "no restart after a clean stop"
    );
    assert_eq!(scratch.hub_state(), Some(HubState::Stopping));
    assert!(
        clients[1].link().stats().connections == 1,
        "still dialling, not reconnected"
    );
}

/// The hub dies (`kill -9`): the client's next dial finds nothing, starts a new hub, and the
/// subscription comes back as `reset` (new epoch: nothing to replay from).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_killed_hub_is_started_again_and_the_stream_resets() {
    let scratch = Scratch::new();
    let a = HubClient::connect(scratch.opts(true)).await.unwrap();
    let first = scratch.hub_pid().unwrap();
    let (page, mut stream) = a.subscribe_chat("c1").await.unwrap();
    let old_epoch = page["epoch"].as_u64().unwrap();
    a.call_raw("test.emit", json!({"chat": "c1", "n": 3}))
        .await
        .unwrap();
    for _ in 0..3 {
        seq_text(&next(&mut stream).await);
    }

    kill(first);
    match next(&mut stream).await {
        StreamItem::Disconnected(_) => {}
        other => panic!("expected Disconnected, got {other:?}"),
    }
    match next(&mut stream).await {
        StreamItem::Reset(data) => {
            assert_eq!(data["reset"], true);
            assert_ne!(
                data["epoch"].as_u64(),
                Some(old_epoch),
                "a new hub, a new epoch"
            );
            assert_eq!(data["seq"].as_u64(), Some(0));
        }
        other => panic!("expected Reset, got {other:?}"),
    }
    let second = scratch.hub_pid().unwrap();
    assert_ne!(second, first, "a new hub process");
    assert!(!pid_alive(first));
    let j = hub_json::read(&scratch.root().hub_json()).unwrap().unwrap();
    assert_eq!(j.crashes.len(), 1, "the killed hub is in the crash journal");

    // The stream goes on from the new hub.
    a.call_raw("test.emit", json!({"chat": "c1", "n": 2, "text": "new"}))
        .await
        .unwrap();
    assert_eq!(seq_text(&next(&mut stream).await), (1, "new 1".into()));
    assert_eq!(seq_text(&next(&mut stream).await), (2, "new 2".into()));
    stop_hub(&a, &scratch).await;
}

/// A hub that ended `failed` (#155: it let go before it was ever ready) is treated like one that
/// stopped: the clients still connected do not start another, and it is no crash; an explicit
/// `ensure_running` starts the next one.
#[tokio::test]
async fn a_failed_hub_is_not_restarted_by_reconnects_and_is_no_crash() {
    let scratch = Scratch::new();
    let a = HubClient::connect(scratch.opts(true)).await.unwrap();
    let first = scratch.hub_pid().unwrap();
    let path = scratch.root().hub_json();
    let mut j = hub_json::read(&path).unwrap().unwrap();
    j.state = HubState::Failed;
    hub_json::write(&path, &j).unwrap();
    let spawned = scratch.starter.spawned().len();
    kill(first);
    let before = a.dials();
    wait_until("three reconnect rounds", Duration::from_secs(10), || {
        a.dials() >= before + 3
    })
    .await;
    assert_eq!(scratch.starter.spawned().len(), spawned, "no restart");
    assert_eq!(scratch.hub_state(), Some(HubState::Failed));

    let b = HubClient::connect(scratch.opts(true)).await.unwrap();
    let second = scratch.hub_pid().unwrap();
    assert_ne!(second, first, "a new hub process");
    let j = hub_json::read(&path).unwrap().unwrap();
    assert!(j.crashes.is_empty(), "failed is no crash: {:?}", j.crashes);
    stop_hub(&b, &scratch).await;
}

/// A start that fails says so at once, with what the hub printed.
#[tokio::test]
async fn a_failed_start_carries_the_log_tail() {
    let scratch = Scratch::new();
    let mut o = scratch.opts_with(true, HubProgram::new(STUB).arg("--fail-start"));
    o.starter.timeout = Duration::from_secs(10);
    let began = Instant::now();
    let err = fails(ensure_running(&o).await);
    match &err {
        ConnectError::Start(StartError::Failed { log_tail, .. }) => {
            assert!(log_tail.contains("planted start failure"), "{log_tail}");
        }
        other => panic!("expected a failed start, got {other:?}"),
    }
    assert!(
        began.elapsed() < Duration::from_secs(5),
        "reported when the process exits, not at the deadline"
    );
    assert_eq!(err.exit(), 3);
}

/// A program that is not there.
#[tokio::test]
async fn a_missing_program_is_a_spawn_error() {
    let scratch = Scratch::new();
    let o = scratch.opts_with(
        true,
        HubProgram::new(scratch.dir.path().join("no-such-faustiand")),
    );
    let err = fails(ensure_running(&o).await);
    assert!(
        matches!(err, ConnectError::Start(StartError::Spawn { .. })),
        "{err:?}"
    );
}

/// A hub that comes up but never says `ready`: the start times out, and says what the log says.
#[tokio::test]
async fn a_hub_that_is_never_ready_times_out() {
    let scratch = Scratch::new();
    let mut o = scratch.opts_with(
        true,
        HubProgram::new(STUB)
            .arg("--never-ready")
            .arg("--idle-ms")
            .arg("3000"),
    );
    o.starter.timeout = Duration::from_millis(1500);
    let err = fails(ensure_running(&o).await);
    match &err {
        ConnectError::Start(StartError::Timeout { waited, log_tail }) => {
            assert!(*waited >= Duration::from_millis(1500));
            assert!(
                log_tail.contains("ready"),
                "the hub's log is quoted: {log_tail}"
            );
        }
        other => panic!("expected a start timeout, got {other:?}"),
    }
    assert_eq!(scratch.hub_state(), Some(HubState::Starting));
}

// ---------------------------------------------------------------- what else answers there

/// Something at the address that accepts and stays silent: a hung hub, reported (never killed).
#[tokio::test]
async fn a_hub_that_never_welcomes_is_not_answering() {
    let scratch = Scratch::new();
    let _silent = Fake::listen(&scratch.root(), None).await;
    let mut o = scratch.opts(true);
    o.welcome_timeout = Duration::from_millis(500);
    let began = Instant::now();
    let err = fails(ensure_running(&o).await);
    assert!(matches!(err, ConnectError::NotAnswering { .. }), "{err:?}");
    assert_eq!((err.word().as_str(), err.exit()), ("timeout", 124));
    assert!(began.elapsed() < Duration::from_secs(5));
    assert!(!scratch.root().hub_json().exists(), "no start was tried");
}

/// v2's hub (protocol 3) at the address: reported, not used.
#[tokio::test]
async fn a_v2_hub_is_reported() {
    let scratch = Scratch::new();
    let _v2 = Fake::listen(
        &scratch.root(),
        Some(r#"{"t":"welcome","protocol":3,"features":[],"client":"w1"}"#),
    )
    .await;
    let err = fails(ensure_running(&scratch.opts(true)).await);
    assert!(
        matches!(err, ConnectError::V2HubRunning { protocol: 3 }),
        "{err:?}"
    );
    assert_eq!(err.exit(), 10);
}

/// A listener at the root's address that answers every connection with `welcome` (one NDJSON
/// line) or, without one, reads and says nothing.
struct Fake {
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Fake {
    async fn listen(root: &Root, welcome: Option<&'static str>) -> Fake {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        async fn serve<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(
            mut s: S,
            welcome: Option<&'static str>,
        ) {
            if let Some(w) = welcome {
                let _ = s.write_all(format!("{w}\n").as_bytes()).await;
            }
            let mut b = [0u8; 4096];
            while matches!(s.read(&mut b).await, Ok(n) if n > 0) {}
        }
        let address = root.address();
        #[cfg(unix)]
        let task = {
            let faustian_link::discover::Address::Socket(path) = address else {
                unreachable!()
            };
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let l = tokio::net::UnixListener::bind(&path).unwrap();
            tokio::spawn(async move {
                while let Ok((s, _)) = l.accept().await {
                    tokio::spawn(serve(s, welcome));
                }
            })
        };
        #[cfg(windows)]
        let task = {
            use tokio::net::windows::named_pipe::ServerOptions;
            let faustian_link::discover::Address::Pipe(name) = address else {
                unreachable!()
            };
            let mut server = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&name)
                .unwrap();
            tokio::spawn(async move {
                loop {
                    if server.connect().await.is_err() {
                        return;
                    }
                    let conn =
                        std::mem::replace(&mut server, ServerOptions::new().create(&name).unwrap());
                    tokio::spawn(serve(conn, welcome));
                }
            })
        };
        Fake { task }
    }
}
