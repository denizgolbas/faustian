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
//! - Ü0's ops (`AppHub`): `accounts.list`, `agent.start {account, folder}` → `{chat}`,
//!   `chat.send {chat, text}` (the answer streams as `chat.delta`s), `chat.stop {chat}`. Against
//!   the real hub, `FAUSTIAN_TEST_ACCOUNT` names the account (else the first one) and the test
//!   waits up to 3 min for a real agent's answer;
//! - test ops: `test.emit {chat, n, text}` → `{seq, live}` (deltas whose text op adds
//!   `"<text> <seq>"`), `test.drop {client}` (closes that connection at once).
//!
//! The tests of the client's own start errors and races (a failed start, a hub never ready, a hung
//! hub, a start that meets a stop, a crash storm, a lost lock) use the stand-in always: they need a
//! hub that misbehaves on purpose (its flags).
//!
//! Every test uses its own scratch data root, and kills every hub process it spawned (the
//! `Starter` records them), never by name.

use faustian_hub_client::client::MAX_RESTARTS;
use faustian_hub_client::{
    AppHub, ConnectError, HubClient, HubOpts, HubProgram, StartError, ensure_running,
};
use faustian_hub_life::Root;
use faustian_hub_life::hub_json::{self, HubJson, HubState};
use faustian_hub_life::liveness::{pid_alive, same_process};
use faustian_link::LinkError;
use faustian_link::{Backoff, StreamItem};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::{Instant, timeout};

const STUB: &str = env!("CARGO_BIN_EXE_faustian-hubd-stub");

/// Runs the stand-in once (it refuses an unknown flag and exits at once), so a test that times
/// the start does not also time the system's check of a newly built binary's first run (more
/// than a second on macOS).
fn warm_stub() {
    static WARM: std::sync::Once = std::sync::Once::new();
    WARM.call_once(|| {
        let _ = std::process::Command::new(STUB).arg("--warm").output();
    });
}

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
        // No start from now on: a client's reconnect can still be starting a hub while a failed
        // test unwinds, and would spawn after the sweep below, into a folder about to go (which
        // it makes again). Seen on Windows, where that hub then holds the stand-in's exe.
        self.starter.close();
        // The hub hub.json names, if it is that very process (a test may plant a stale file).
        if let Ok(Some(j)) = hub_json::read(&self.root().hub_json())
            && j.state != HubState::Stopping
            && same_process(j.pid, j.pid_start)
        {
            kill(j.pid);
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
        // Nothing the test ran outlives it: every hub this root's log says started (by any
        // starter, a helper process's too) has ended. One still running is killed, and the test
        // fails (unless it already does).
        let left = hubs_running(&self.root());
        if !left.is_empty() {
            left.iter().for_each(|&pid| kill(pid));
            assert!(
                std::thread::panicking(),
                "the test left hub process(es) running: {left:?}"
            );
        }
    }
}

/// The hubs `hub.log` says started at `root` (`start {pid, pid_start}`) that still run, after
/// waiting up to 5 s for those on their way out. Only a process with the logged start time
/// counts, never a later one that got its pid.
fn hubs_running(root: &Root) -> Vec<u32> {
    let started: Vec<(u32, u64)> = std::fs::read_to_string(root.log_file())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut words = l.splitn(3, ' ');
            let (_, what, data) = (words.next()?, words.next()?, words.next()?);
            let v: Value = serde_json::from_str(data)
                .ok()
                .filter(|_| what == "start")?;
            Some((v["pid"].as_u64()? as u32, v["pid_start"].as_u64()?))
        })
        .collect();
    let running = || -> Vec<u32> {
        started
            .iter()
            .filter(|&&(pid, start)| same_process(pid, Some(start)))
            .map(|&(pid, _)| pid)
            .collect()
    };
    let end = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let left = running();
        if left.is_empty() || std::time::Instant::now() >= end {
            return left;
        }
        // sleep-ok: another process's end gives no event to wait on here (not our child)
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The hub the tests run against: `FAUSTIAN_TEST_HUBD`, else the stand-in, which exits by itself
/// after 20 s without a connection (a test that fails half-way leaves nothing running for long).
fn hub_under_test() -> HubProgram {
    match std::env::var_os("FAUSTIAN_TEST_HUBD").filter(|p| !p.is_empty()) {
        Some(real) => HubProgram::new(real)
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1"),
        None => HubProgram::new(STUB)
            .own_home()
            .arg("--idle-ms")
            .arg("20000"),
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

/// How many `hub.log` lines are the event `what`.
fn log_events(scratch: &Scratch, what: &str) -> usize {
    std::fs::read_to_string(scratch.root().log_file())
        .unwrap_or_default()
        .lines()
        .filter(|l| l.split_whitespace().nth(1) == Some(what))
        .count()
}

fn stub(flags: &[&str]) -> HubProgram {
    flags.iter().fold(
        HubProgram::new(STUB)
            .own_home()
            .arg("--idle-ms")
            .arg("20000"),
        |p, f| p.arg(*f),
    )
}

/// A call made while no hub is there fails at once with `not-running`, not at its timeout.
async fn fails_at_once(c: &HubClient) -> String {
    let began = Instant::now();
    let e = c.call_raw("hub.status", json!({})).await.unwrap_err();
    assert!(matches!(e, LinkError::NotRunning(_)), "{e:?}");
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "not-running after {:?}, not at once",
        began.elapsed()
    );
    e.to_string()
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
    #[cfg(unix)]
    assert_eq!(
        // SAFETY: getsid only reads.
        unsafe { libc::getsid(pid as libc::pid_t) },
        pid as libc::pid_t,
        "the hub leads its own session (setsid): a closed terminal does not reach it"
    );

    // Call.
    let status: Value = a.call_raw("hub.status", json!({})).await.unwrap();
    assert_eq!(
        status["pid"], pid,
        "the call reached the hub that was started"
    );
    assert_eq!(status["protocol"], faustian_proto::PROTOCOL);
    assert_eq!(
        status["headless"], false,
        "the stand-in answers as a hub with a window does (rfmv8x)"
    );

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
    assert_eq!(
        scratch.starter.spawned().len(),
        1,
        "start.lock: one starter spawned, the others waited for its hub"
    );
    stop_hub(&clients[0], &scratch).await;

    // A hub stopped on purpose is not started again by the clients that stay connected: each
    // dials three more times (back-off rounds) and finds nothing, and nothing is spawned.
    let spawned = scratch.starter.spawned().len();
    let before: Vec<u64> = clients.iter().map(HubClient::dials).collect();
    let end = Instant::now() + Duration::from_secs(10);
    let mut check = tokio::time::interval(Duration::from_millis(20));
    while !clients.iter().zip(&before).all(|(c, b)| c.dials() >= b + 3) {
        if Instant::now() >= end {
            let mut said = Vec::new();
            for (i, (c, b)) in clients.iter().zip(&before).enumerate() {
                let call = timeout(
                    Duration::from_millis(200),
                    c.call_raw("hub.status", json!({})),
                )
                .await
                .map_or_else(|_| "call pending".to_string(), |r| format!("{r:?}"));
                said.push(format!(
                    "client {i}: dials {b} -> {}, connections {}, no_hub {:?}, call {call}",
                    c.dials(),
                    c.link().stats().connections,
                    c.no_hub(),
                ));
            }
            panic!(
                "timed out waiting: three reconnect rounds of every client\n{}",
                said.join("\n")
            );
        }
        check.tick().await;
    }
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
    // A client that stayed connected gets `not-running` at once (plan/05 §2.3 step 2).
    fails_at_once(&clients[1]).await;
}

/// A client that keeps its hub (the app, its window open) is not left without one when the hub
/// stops on purpose under it (another app's window closed as this one opened, say, and the hub
/// it reached was stopping): its next dial starts the next hub, in a bounded time. Closing its
/// starter (the app closing) ends that: the hub stopped then stays stopped.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_that_keeps_its_hub_starts_the_next_one_after_a_stop_on_purpose() {
    let scratch = Scratch::new();
    let app = HubClient::connect(scratch.opts(true).keep_hub(true))
        .await
        .unwrap();
    let old = scratch.hub_pid().unwrap();
    let other = HubClient::connect(scratch.opts(false)).await.unwrap();
    stop_hub(&other, &scratch).await;
    other.close().await;

    let end = Instant::now() + Duration::from_secs(20);
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let now = loop {
        if let Ok(st) = timeout(
            Duration::from_secs(2),
            app.call_raw("hub.status", json!({})),
        )
        .await
        .unwrap_or(Err(LinkError::Timeout("hub.status".into())))
            && let Some(pid) = st["pid"].as_u64()
        {
            break pid as u32;
        }
        assert!(
            Instant::now() < end,
            "no hub again within 20 s: no_hub {:?}, dials {}",
            app.no_hub(),
            app.dials()
        );
        check.tick().await;
    };
    assert_ne!(now, old, "the next hub");
    assert_eq!(scratch.hub_pid(), Some(now));

    // The app closes: its starter first, so the hub it stops is not started again.
    scratch.starter.close();
    let spawned = scratch.starter.spawned().len();
    stop_hub(&app, &scratch).await;
    app.close().await;
    assert_eq!(
        scratch.starter.spawned().len(),
        spawned,
        "no start after the close"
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
    fails_at_once(&a).await;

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
    let mut o = scratch.opts_with(true, HubProgram::new(STUB).own_home().arg("--fail-start"));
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
        HubProgram::new(scratch.dir.path().join("no-such-faustiand")).own_home(),
    );
    let err = fails(ensure_running(&o).await);
    assert!(
        matches!(err, ConnectError::Start(StartError::Spawn { .. })),
        "{err:?}"
    );
}

/// A closed starter (and every clone, a client's reconnect's too) spawns nothing: the start
/// ends with `Closed` at once, and no hub was started.
#[tokio::test]
async fn a_closed_starter_starts_no_hub() {
    let scratch = Scratch::new();
    let o = scratch.opts(true);
    scratch.starter.close();
    let began = Instant::now();
    let err = fails(ensure_running(&o).await);
    assert!(
        matches!(err, ConnectError::Start(StartError::Closed)),
        "{err:?}"
    );
    assert!(began.elapsed() < Duration::from_secs(5), "at once");
    assert!(scratch.starter.spawned().is_empty(), "nothing was spawned");
    assert_eq!(scratch.hub_pid(), None, "no hub was started");
}

/// A hub that comes up but never says `ready`: the start times out, and says what the log says.
#[tokio::test]
async fn a_hub_that_is_never_ready_times_out() {
    let scratch = Scratch::new();
    warm_stub();
    let mut o = scratch.opts_with(
        true,
        HubProgram::new(STUB)
            .own_home()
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
                log_tail.contains("start"),
                "the hub's log is quoted: {log_tail}"
            );
        }
        other => panic!("expected a start timeout, got {other:?}"),
    }
    assert_eq!(scratch.hub_state(), Some(HubState::Starting));
}

/// A hub that is slow to come up (the system checks a new binary before its first start) has
/// written nothing when the start times out: the starter reads its log once more, a moment later,
/// and the error quotes that, not nothing. It does not wait for readiness any longer.
#[tokio::test]
async fn a_start_that_times_out_before_the_hub_wrote_anything_quotes_its_first_line() {
    let scratch = Scratch::new();
    warm_stub();
    let mut o = scratch.opts_with(
        true,
        HubProgram::new(STUB)
            .own_home()
            .arg("--slow-ms")
            .arg("500")
            .arg("--never-ready")
            .arg("--idle-ms")
            .arg("3000"),
    );
    o.starter.timeout = Duration::from_millis(200);
    let err = fails(ensure_running(&o).await);
    match &err {
        ConnectError::Start(StartError::Timeout { waited, log_tail }) => {
            // Measured before the last read: at least the timeout. No upper bound: under load
            // spawning the process alone can take most of a second.
            assert!(*waited >= Duration::from_millis(200), "{waited:?}");
            assert!(
                log_tail.contains("start"),
                "the first line is quoted: {log_tail:?}"
            );
        }
        other => panic!("expected a start timeout, got {other:?}"),
    }
    assert!(err.to_string().contains("last log lines"), "{err}");
}

/// A hub slow to come up (a loaded machine, the system checking a new binary) is waited for
/// past [`Starter::late`] while its process lives: the start gives the hub, it does not fail at
/// the late mark. (Here the late mark is 300 ms and the hub sits 1500 ms before it starts.)
#[tokio::test]
async fn a_hub_slow_to_come_up_is_waited_for_while_its_process_lives() {
    let scratch = Scratch::new();
    warm_stub();
    let mut o = scratch.opts_with(
        true,
        HubProgram::new(STUB)
            .own_home()
            .arg("--slow-ms")
            .arg("1500")
            .arg("--idle-ms")
            .arg("3000"),
    );
    o.starter.late = Duration::from_millis(300);
    let began = Instant::now();
    let link = ensure_running(&o).await;
    assert!(link.is_ok(), "the slow hub is waited for: {:?}", link.err());
    assert!(
        began.elapsed() >= Duration::from_millis(1500),
        "it did come late: {:?}",
        began.elapsed()
    );
    assert_eq!(scratch.hub_state(), Some(HubState::Ready));
}

/// A hub process that ends with an error after the late mark fails the start at once: the wait
/// past [`Starter::late`] is only while the process lives, never up to the limit for nothing.
#[tokio::test]
async fn a_hub_that_fails_after_the_late_mark_fails_the_start_at_once() {
    let scratch = Scratch::new();
    warm_stub();
    let mut o = scratch.opts_with(
        true,
        HubProgram::new(STUB)
            .own_home()
            .arg("--slow-ms")
            .arg("800")
            .arg("--fail-start"),
    );
    o.starter.late = Duration::from_millis(200);
    let began = Instant::now();
    let err = fails(ensure_running(&o).await);
    assert!(
        matches!(&err, ConnectError::Start(StartError::Failed { .. })),
        "{err:?}"
    );
    assert!(
        began.elapsed() < Duration::from_secs(20),
        "at once, not at the limit: {:?}",
        began.elapsed()
    );
}

/// A start error with nothing in the logs says so, instead of ending as if there were no log.
#[test]
fn a_start_error_with_empty_logs_says_the_hub_wrote_nothing() {
    let e = StartError::Timeout {
        waited: Duration::from_millis(1500),
        log_tail: String::new(),
    };
    assert_eq!(
        e.to_string(),
        "Faustian's service was not ready after 1500 ms; it wrote nothing to its log"
    );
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

/// A hub older than any protocol the link speaks (the link refuses its welcome): reported the
/// same way, with its number.
#[tokio::test]
async fn a_hub_older_than_the_link_speaks_is_reported() {
    let scratch = Scratch::new();
    let _old = Fake::listen(
        &scratch.root(),
        Some(r#"{"t":"welcome","protocol":2,"features":[],"client":"w1"}"#),
    )
    .await;
    let err = fails(ensure_running(&scratch.opts(true)).await);
    assert!(
        matches!(err, ConnectError::V2HubRunning { protocol: 2 }),
        "{err:?}"
    );
    assert!(scratch.starter.spawned().is_empty());
}

/// A hub that closes the first connections at once (one stopping as it is reached; seen on
/// Windows as "the pipe is being closed", os error 232): the first connection is tried again,
/// a few times, and the next answer is taken; one that only ever closes is given up on soon,
/// the error saying how often and what `hub.json` says. Nothing is started meanwhile.
#[tokio::test]
async fn a_hub_that_closes_the_first_connections_is_tried_again_a_few_times() {
    let welcome = format!(
        r#"{{"t":"welcome","protocol":{},"features":[],"client":"w1"}}"#,
        faustian_proto::PROTOCOL
    );
    let scratch = Scratch::new();
    let (fake, seen) = Fake::closing(&scratch.root(), 2, welcome.clone()).await;
    let link = ensure_running(&scratch.opts(false))
        .await
        .expect("the third answers");
    assert_eq!(seen.load(std::sync::atomic::Ordering::Relaxed), 3);
    link.close().await;
    drop(fake);

    let scratch = Scratch::new();
    let (_fake, seen) = Fake::closing(&scratch.root(), usize::MAX, welcome).await;
    let began = Instant::now();
    let err = fails(ensure_running(&scratch.opts(false)).await);
    let tries = faustian_hub_client::client::CLOSED_WAITS_MS.len() + 1;
    assert_eq!(seen.load(std::sync::atomic::Ordering::Relaxed), tries);
    assert!(
        began.elapsed() < Duration::from_secs(4),
        "{:?}",
        began.elapsed()
    );
    let said = err.to_string();
    assert!(
        said.contains(&format!(
            "closed before its welcome {tries} times while connecting"
        )) && said.contains("no hub.json"),
        "{err:?}"
    );
    assert!(scratch.starter.spawned().is_empty(), "nothing started");
}

/// A hub that answers `bye V3_OWNS` (what v3's hub tells a v2 window, HUB-15): the client is
/// told so and stops there. It does not dial again and starts no hub, neither on its first
/// connection nor when it redials after its hub went (as the app's redial must not either:
/// `an_app_closing_while_it_redials_starts_no_hub_behind_it`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hub_that_says_v3_owns_is_not_dialled_again_and_none_is_started() {
    use std::sync::atomic::Ordering;
    let bye = r#"{"t":"bye","code":"V3_OWNS","error":"This data is now managed by Faustian 3"}"#;
    let owns = |e: &LinkError| {
        matches!(
            e,
            LinkError::Hub {
                code: Some(faustian_proto::ErrorCode::V3Owns),
                ..
            }
        )
    };

    // The first connection.
    let scratch = Scratch::new();
    let (fake, seen) = Fake::closing(&scratch.root(), 0, bye.into()).await;
    let err = fails(ensure_running(&scratch.opts(true)).await);
    assert!(matches!(&err, ConnectError::Link(e) if owns(e)), "{err:?}");
    assert_eq!((err.word().as_str(), err.exit()), ("v3-owns", 10));
    // sleep-ok: nothing happens on purpose; longer than the reconnect wait (100–400 ms)
    tokio::time::sleep(Duration::from_millis(1000)).await;
    assert_eq!(seen.load(Ordering::Relaxed), 1, "dialled once");
    assert!(scratch.starter.spawned().is_empty(), "nothing started");
    drop(fake);

    // A redial: the hub's address is taken over by one that says V3_OWNS, then the hub goes.
    #[cfg(unix)]
    {
        let scratch = Scratch::new();
        let a = HubClient::connect(scratch.opts(true)).await.unwrap();
        let first = scratch.hub_pid().unwrap();
        let spawned = scratch.starter.spawned().len();
        let faustian_link::discover::Address::Socket(path) = scratch.root().address() else {
            unreachable!()
        };
        std::fs::remove_file(&path).unwrap();
        let (_fake, seen) = Fake::closing(&scratch.root(), 0, bye.into()).await;
        kill(first);
        wait_until("the redial meets it", Duration::from_secs(10), || {
            seen.load(Ordering::Relaxed) >= 1
        })
        .await;
        // sleep-ok: nothing happens on purpose; longer than the reconnect wait (100–400 ms)
        tokio::time::sleep(Duration::from_millis(1000)).await;
        assert_eq!(seen.load(Ordering::Relaxed), 1, "no dial after the bye");
        assert_eq!(scratch.starter.spawned().len(), spawned, "nothing started");
        assert!(!pid_alive(first));
        // A call says why, at once.
        let r = timeout(Duration::from_secs(3), a.call_raw("hub.status", json!({})))
            .await
            .expect("the call fails at once");
        assert!(matches!(&r, Err(e) if owns(e)), "{r:?}");
    }
}

/// A stale `hub.json` naming another process (pid 1) beside a silent listener: the report names
/// no pid, so `faustian hub stop --kill` is never offered for a process that is not the hub.
#[tokio::test]
async fn a_hung_address_with_a_stale_hub_json_names_no_pid() {
    let scratch = Scratch::new();
    let _silent = Fake::listen(&scratch.root(), None).await;
    let root = scratch.root();
    faustian_hub_life::paths::ensure_private_dir(&root.run_dir()).unwrap();
    hub_json::write(
        &root.hub_json(),
        &HubJson {
            v: 1,
            pid: 1,
            version: "0.0.0".into(),
            build: "stale".into(),
            protocol: 4,
            socket: "stale".into(),
            pid_start: Some(1),
            http_port: None,
            mcp_port: None,
            started: 0,
            state: HubState::Ready,
            crashes: Vec::new(),
        },
    )
    .unwrap();
    let mut o = scratch.opts(true);
    o.welcome_timeout = Duration::from_millis(500);
    let err = fails(ensure_running(&o).await);
    assert!(
        matches!(err, ConnectError::NotAnswering { pid: None, .. }),
        "{err:?}"
    );
    assert!(!err.to_string().contains("pid 1"), "{err}");
    assert!(scratch.starter.spawned().is_empty(), "no start was tried");
}

/// A real hub process that is hung (accepts, never welcomes): reported with its pid, and left
/// running (plan/05 §9: never killed automatically); no second hub is started.
#[tokio::test]
async fn a_hung_hub_is_reported_with_its_pid_and_left_alone() {
    let scratch = Scratch::new();
    let mut starter = scratch.starter.clone();
    starter.program = Some(stub(&["--mute"]));
    let target = faustian_link::transport::Target::from(scratch.root().address());
    // The muted hub is ready and accepts (a plain dial works); it just never says welcome.
    drop(starter.start(|| target.dial()).await.unwrap().unwrap());
    let hub = scratch.hub_pid().unwrap();
    let spawned = scratch.starter.spawned().len();

    let mut o = scratch.opts(true);
    o.welcome_timeout = Duration::from_millis(500);
    let err = fails(ensure_running(&o).await);
    match &err {
        ConnectError::NotAnswering { pid, .. } => assert_eq!(*pid, Some(hub), "{err}"),
        other => panic!("expected NotAnswering, got {other:?}"),
    }
    assert!(err.to_string().contains(&format!("pid {hub}")), "{err}");
    assert_eq!((err.word().as_str(), err.exit()), ("timeout", 124));
    // Never killed: asked again (a whole welcome timeout later, long after a killed process is
    // gone), the same hung hub is reported, and nothing new was started in its place.
    match fails(ensure_running(&o).await) {
        ConnectError::NotAnswering { pid, .. } => assert_eq!(pid, Some(hub)),
        other => panic!("a hung hub is never killed; got {other:?}"),
    }
    assert!(
        target.dial().await.is_ok() && pid_alive(hub),
        "it still accepts"
    );
    assert_eq!(scratch.starter.spawned().len(), spawned, "no start tried");
}

/// The cookie on disk is not the hub's: refused (`unauthenticated`), and no hub is started for it.
#[tokio::test]
async fn a_wrong_cookie_is_refused() {
    let scratch = Scratch::new();
    let a = HubClient::connect(scratch.opts(true)).await.unwrap();
    // A fresh cookie in the file: the running hub knows only its own.
    faustian_link::auth::write_cookie(&scratch.root().data_root().cookie()).unwrap();
    // The hub answers a wrong MAC with `bye UNAUTHENTICATED`; the protocol has no auth
    // acknowledgement, so the bye may come after the connect, on the first call.
    let word = match ensure_running(&scratch.opts(true)).await {
        Err(e) => e.word(),
        Ok(link) => link
            .call_raw("hub.status", json!({}), None)
            .await
            .expect_err("a wrong cookie is refused")
            .word(),
    };
    assert_eq!(word, "unauthenticated");
    assert_eq!(
        scratch.starter.spawned().len(),
        1,
        "nothing more was started"
    );
    stop_hub(&a, &scratch).await;
}

/// A data folder that cannot be used says which folder and why, with or without `may_start`
/// (review of #177, finding 6).
#[tokio::test]
async fn a_refused_data_folder_names_its_path_and_reason() {
    let scratch = Scratch::new();
    let file = scratch.dir.path().join("root-is-a-file");
    std::fs::write(&file, b"x").unwrap();
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut cases = vec![(file.clone(), "not a folder")];
    #[cfg(unix)]
    let locked = {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch.dir.path().join("locked");
        std::fs::create_dir(&d).unwrap();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o000)).unwrap();
        // SAFETY: geteuid only reads. Root reads any folder, so the case means nothing there.
        if unsafe { libc::geteuid() } != 0 {
            cases.push((d.clone(), "denied"));
        }
        d
    };
    for (path, why) in &cases {
        for may_start in [false, true] {
            let mut o = HubOpts::new(Root::new(path), "hub-client-test").may_start(may_start);
            o.starter.program = Some(stub(&[]));
            let err = fails(ensure_running(&o).await);
            match &err {
                ConnectError::Folder { path: p, why: w } => {
                    assert!(p.ends_with(path.file_name().unwrap()), "{err}");
                    assert!(w.to_lowercase().contains(why), "{err}");
                }
                other => panic!("{}: expected a folder error, got {other:?}", path.display()),
            }
            assert!(
                err.to_string().contains(&path.display().to_string()),
                "{err}"
            );
            assert_eq!((err.word().as_str(), err.exit()), ("failed", 1));
            assert!(o.starter.spawned().is_empty(), "nothing was spawned");
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
}

/// A start that meets a hub on its way out (listener closed, `hub.json` still `ready`, the lock
/// still held: the window a real hub spends flushing) waits for it to leave and then starts the
/// next hub, at once and not at its deadline (review of #177, finding 1). The stand-in's
/// `--linger-ms` holds that window open for 0–196 ms; 50 rounds. The deadline here is 30 s and
/// a round may take 15: starting a process alone can take seconds when the system stalls every
/// start at once (seen: 5–8.8 s inside the spawn, in six test runs together), which is not the
/// wait for the deadline this test is about.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_start_that_meets_a_stopping_hub_starts_the_next_one() {
    let scratch = Scratch::new();
    let program = |round: u64| {
        let linger = (round * 4 % 200).to_string();
        stub(&["--linger-ms", linger.as_str()])
    };
    let mut c = HubClient::connect(scratch.opts_with(true, program(0)))
        .await
        .unwrap();
    for round in 1..=50u64 {
        let old = scratch.hub_pid().unwrap();
        let closed = log_events(&scratch, "closed");
        c.call_raw("hub.stop", json!({})).await.unwrap();
        wait_until(
            "the old hub closed its listener",
            Duration::from_secs(10),
            || log_events(&scratch, "closed") > closed,
        )
        .await;
        let began = Instant::now();
        let mut o = scratch.opts_with(true, program(round));
        o.starter.timeout = Duration::from_secs(30);
        let next = HubClient::connect(o)
            .await
            .unwrap_or_else(|e| panic!("round {round}: {e}"));
        assert!(
            began.elapsed() < Duration::from_secs(15),
            "round {round}: the next hub took {:?}",
            began.elapsed()
        );
        let pid = scratch.hub_pid().unwrap();
        assert_ne!(pid, old, "round {round}: a new hub");
        let st: Value = next.call_raw("hub.status", json!({})).await.unwrap();
        assert_eq!(st["pid"], pid, "round {round}");
        c = next;
    }
    stop_hub(&c, &scratch).await;
}

/// A spawned process that exits 0 found the lock held ("already running"). When no live hub is
/// named, the start spawns again and goes on, inside the same deadline.
#[tokio::test]
async fn a_process_that_lost_the_lock_is_followed_by_another() {
    let scratch = Scratch::new();
    let marker = scratch.dir.path().join("exit-0-once");
    let marker_arg = marker.to_str().unwrap();
    let o = scratch.opts_with(true, stub(&["--exit-0-once", marker_arg]));
    let a = HubClient::connect(o)
        .await
        .expect("the second process is the hub");
    let spawned = scratch.starter.spawned();
    assert_eq!(spawned.len(), 2, "{spawned:?}");
    assert!(
        spawned[0].1.is_some_and(|s| s.success()),
        "the first said already running: {spawned:?}"
    );
    assert_eq!(Some(spawned[1].0), scratch.hub_pid());
    stop_hub(&a, &scratch).await;
}

/// After a crash, clients whose restarts keep failing stop starting after `MAX_RESTARTS` each
/// (start.lock lets one spawn at a time), calls fail at once meanwhile, and once a start works
/// again (someone runs `ensure_running`) every client is back and its stream resets.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn after_a_crash_failing_restarts_are_bounded_and_clients_come_back() {
    let scratch = Scratch::new();
    let fail = scratch.dir.path().join("fail-start");
    let fail_arg = fail.to_str().unwrap().to_string();
    let program = || stub(&["--fail-start-file", fail_arg.as_str()]);
    let mut clients = Vec::new();
    for _ in 0..4 {
        clients.push(
            HubClient::connect(scratch.opts_with(true, program()))
                .await
                .unwrap(),
        );
    }
    let (_, mut stream) = clients[0].subscribe_chat("c1").await.unwrap();
    assert_eq!(scratch.starter.spawned().len(), 1);

    std::fs::write(&fail, b"").unwrap();
    kill(scratch.hub_pid().unwrap());
    match next(&mut stream).await {
        StreamItem::Disconnected(_) => {}
        other => panic!("expected Disconnected, got {other:?}"),
    }
    wait_until(
        "every client stopped starting",
        Duration::from_secs(15),
        || {
            clients
                .iter()
                .all(|c| c.no_hub().is_some_and(|w| w.contains("starts no more")))
        },
    )
    .await;
    let spawned = scratch.starter.spawned().len();
    assert!(
        spawned <= 1 + clients.len() * MAX_RESTARTS as usize,
        "{spawned} processes"
    );
    let before: Vec<u64> = clients.iter().map(HubClient::dials).collect();
    wait_until("three more dial rounds", Duration::from_secs(10), || {
        clients.iter().zip(&before).all(|(c, b)| c.dials() >= b + 3)
    })
    .await;
    assert_eq!(scratch.starter.spawned().len(), spawned, "no more starts");
    let why = fails_at_once(&clients[1]).await;
    assert!(why.contains("starts no more"), "{why}");
    // It says how long it tried and why the last start failed.
    assert!(
        why.contains(&format!("{MAX_RESTARTS} starts failed in "))
            && why.contains(" s (the last: "),
        "{why}"
    );
    let last = why.split(" s (the last: ").nth(1).unwrap_or("");
    assert!(!last.starts_with(')'), "a reason: {why}");

    std::fs::remove_file(&fail).unwrap();
    let fresh = HubClient::connect(scratch.opts_with(true, program()))
        .await
        .expect("an explicit start works again");
    match next(&mut stream).await {
        StreamItem::Reset(data) => assert_eq!(data["seq"].as_u64(), Some(0)),
        other => panic!("expected Reset, got {other:?}"),
    }
    // Each client finds the new hub on its next reconnect dial.
    wait_until("every client is back", Duration::from_secs(10), || {
        clients.iter().all(|c| c.no_hub().is_none())
    })
    .await;
    for c in &clients {
        let st: Value = c.call_raw("hub.status", json!({})).await.unwrap();
        assert_eq!(st["pid"].as_u64(), scratch.hub_pid().map(u64::from));
        assert!(c.no_hub().is_none());
    }
    stop_hub(&fresh, &scratch).await;
}

const HELPER_ROOT: &str = "FHC_HELPER_ROOT";

/// The hub holds none of its starter's output: a process that starts a hub and leaves closes its
/// stdout and stderr for real (review of #177: a pipe on stdout must reach EOF).
#[tokio::test]
async fn the_hub_holds_none_of_the_callers_output() {
    use std::io::Read;
    let scratch = Scratch::new();
    let mut helper = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "start_a_hub_and_leave",
            "--exact",
            "--include-ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(HELPER_ROOT, scratch.dir.path())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let pipes: [Box<dyn Read + Send>; 2] = [
        Box::new(helper.stdout.take().unwrap()),
        Box::new(helper.stderr.take().unwrap()),
    ];
    for mut pipe in pipes {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = pipe.read_to_end(&mut b);
            let _ = tx.send(String::from_utf8_lossy(&b).into_owned());
        });
    }
    let mut out = String::new();
    for _ in 0..2 {
        out += &rx
            .recv_timeout(Duration::from_secs(20))
            .expect("the helper's output ended: the hub holds no copy of it");
    }
    assert!(helper.wait().unwrap().success(), "{out}");
    let hub = scratch.hub_pid().expect("the helper started a hub");
    assert!(pid_alive(hub), "and the hub still runs");
    kill(hub);
    wait_until("the helper's hub ended", Duration::from_secs(10), || {
        !pid_alive(hub)
    })
    .await;
}

#[tokio::test]
#[ignore = "run by the_hub_holds_none_of_the_callers_output, in a child process"]
async fn start_a_hub_and_leave() {
    let Some(root) = std::env::var_os(HELPER_ROOT) else {
        return;
    };
    let mut o = HubOpts::new(Root::new(root), "hub-client-helper").may_start(true);
    o.starter.program = Some(
        HubProgram::new(STUB)
            .own_home()
            .arg("--idle-ms")
            .arg("60000"),
    );
    let c = HubClient::connect(o).await.unwrap();
    c.close().await;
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
    /// A listener at the root's address that closes the first `close` connections as soon as
    /// it has them, then answers each with `welcome`; and how many it has had.
    async fn closing(
        root: &Root,
        close: usize,
        welcome: String,
    ) -> (Fake, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let seen = Arc::new(AtomicUsize::new(0));
        let count = seen.clone();
        let welcome: &'static str = Box::leak(welcome.into_boxed_str());
        // Closed at once, or welcomed and read until the other side goes.
        async fn serve<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(
            mut s: S,
            close: bool,
            welcome: &'static str,
        ) {
            if close {
                return;
            }
            let _ = s.write_all(format!("{welcome}\n").as_bytes()).await;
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
                    let n = count.fetch_add(1, Ordering::Relaxed);
                    tokio::spawn(serve(s, n < close, welcome));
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
                    let n = count.fetch_add(1, Ordering::Relaxed);
                    tokio::spawn(serve(conn, n < close, welcome));
                }
            })
        };
        (Fake { task }, seen)
    }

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

/// Text an answer adds in a delta: its text ops' `add`, and the `text` of items it upserts.
fn answer_text(item: &StreamItem) -> String {
    let StreamItem::Event(e) = item else {
        panic!("expected a delta, got {item:?}")
    };
    assert_eq!(e.event, "chat.delta");
    let mut out = String::new();
    for op in e
        .data
        .get("ops")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match op["op"].as_str() {
            Some("text") => out.push_str(op["add"].as_str().unwrap_or_default()),
            Some("upsert") => out.push_str(op["item"]["text"].as_str().unwrap_or_default()),
            _ => {}
        }
    }
    out
}

/// Ü0 through the app's API: start the hub, pick an account, start a chat, open it, send, and
/// read the answer as it streams (more than one delta), then stop the turn.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_starts_a_chat_and_reads_the_answer_as_it_streams() {
    let scratch = Scratch::new();
    let real = std::env::var_os("FAUSTIAN_TEST_HUBD").is_some_and(|p| !p.is_empty());
    let app = AppHub::open_with(scratch.opts(true)).await.unwrap();
    assert!(app.no_hub().is_none());

    let accounts = app.accounts().await.unwrap();
    let account = match std::env::var("FAUSTIAN_TEST_ACCOUNT") {
        Ok(a) if real => a,
        _ => accounts.first().expect("at least one account").id.clone(),
    };
    let chat = app
        .start_chat(&account, scratch.dir.path(), None)
        .await
        .unwrap()
        .chat;
    let mut open = app.open_chat(&chat).await.unwrap();
    assert_eq!(open.page.chat, chat);
    assert!(
        open.page.sub.is_some(),
        "chat.subscribe gives its subscription"
    );

    let sent = app
        .send(&chat, "Merhaba, tek kelimeyle cevap ver.")
        .await
        .unwrap();
    assert!(sent.pending != Some(true) || sent.message_id.is_some());

    let limit = if real { 180 } else { 10 };
    let want = "echo: Merhaba, tek kelimeyle cevap ver.";
    let (mut text, mut deltas) = (String::new(), 0);
    let done = timeout(Duration::from_secs(limit), async {
        loop {
            let item = open.events.next().await.expect("the stream has not ended");
            text.push_str(&answer_text(&item));
            deltas += 1;
            let idle = matches!(&item, StreamItem::Event(e)
                if e.data.get("meta").and_then(|m| m.get("state")).and_then(Value::as_str)
                    == Some("idle"));
            if (!real && text == want) || (real && idle && !text.is_empty()) {
                break;
            }
        }
    })
    .await;
    assert!(
        done.is_ok(),
        "no whole answer in {limit} s; so far {deltas} deltas: {text:?}"
    );
    assert!(deltas > 1, "the answer came in one piece, not streamed");
    if !real {
        assert_eq!(text, want);
    }

    let stopped = app.stop(&chat).await.unwrap();
    assert_eq!(stopped.chat, chat);
    stop_hub(app.hub(), &scratch).await;
}

/// `open_chat_with`: the page is in the form asked for, and so is the page of the re-open after
/// a drop (the link sends the same arguments again, with `since`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_form_asked_for_is_kept_across_a_reconnect() {
    use faustian_proto::generated::ops::ChatSubscribeArgsForm;
    use faustian_proto::generated::types::ChatPageForm;
    let scratch = Scratch::new();
    let app = AppHub::open_with(scratch.opts(true)).await.unwrap();
    let other = HubClient::connect(scratch.opts(false)).await.unwrap();
    let mut open = app
        .open_chat_with("form-chat", Some(5), Some(ChatSubscribeArgsForm::Full))
        .await
        .unwrap();
    assert_eq!(open.page.form, Some(ChatPageForm::Full));

    let dropped = other
        .call_raw("test.drop", json!({"client": app.hub().welcome().client}))
        .await
        .unwrap();
    assert_eq!(dropped["dropped"], true);
    match next(&mut open.events).await {
        StreamItem::Disconnected(_) => {}
        other => panic!("expected Disconnected, got {other:?}"),
    }
    match next(&mut open.events).await {
        StreamItem::Resumed { data, .. } | StreamItem::Reset(data) => {
            assert_eq!(
                data["form"], "full",
                "the re-open asked for another form: {data}"
            );
        }
        other => panic!("expected the re-open's page, got {other:?}"),
    }
    stop_hub(&other, &scratch).await;
}
