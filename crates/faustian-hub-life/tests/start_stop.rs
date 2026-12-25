//! The start and stop sequence: one hub per data root, hub.json, crash journal, stale socket.
//!
//! Some tests run a second process: this test binary again, filtered to `child_hub`, which
//! becomes the hub of the given root and reports on stdout. The parent waits for its lines
//! (blocking reads, no sleeps). Every root is a fresh temp folder.

use faustian_hub_life::{
    Begin, FakeClock, Hub, HubInfo, HubJson, HubLock, HubState, HubStatus, LockAttempt, Root,
    StartOpts, SystemClock, hub_json, liveness,
};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Barrier};

const CHILD_ROOT: &str = "FAUSTIAN_HUB_LIFE_TEST_CHILD_ROOT";
/// `ready` (default) or `starting`: the child stays in that state until told to stop.
const CHILD_MODE: &str = "FAUSTIAN_HUB_LIFE_TEST_CHILD_MODE";

fn info() -> HubInfo {
    HubInfo {
        version: "3.0.0-test".into(),
        build: "hub-life-test".into(),
    }
}

fn temp_root() -> (tempfile::TempDir, Root) {
    let dir = tempfile::tempdir().unwrap();
    let root = Root::new(dir.path().join("R"));
    (dir, root)
}

fn begin(root: &Root, clock: &FakeClock) -> Begin {
    let mut pause = || panic!("no pause expected");
    Hub::begin_with(
        root,
        &info(),
        StartOpts {
            clock,
            busy_tries: 0,
            pause: &mut pause,
            dial_pause: &mut || {},
        },
    )
    .unwrap()
}

fn owner(b: Begin) -> Hub {
    match b {
        Begin::Owner(h) => h,
        Begin::AlreadyRunning { pid, state } => {
            panic!("expected to own the lock; already running: {pid:?} {state:?}")
        }
    }
}

// ------------------------------------------------------------------ the child hub process

/// Not a test of its own: does nothing unless started by `spawn_child`.
#[test]
fn child_hub() {
    let Some(root) = std::env::var_os(CHILD_ROOT) else {
        return;
    };
    let root = Root::new(root);
    let starting = std::env::var(CHILD_MODE).is_ok_and(|m| m == "starting");
    let mut out = std::io::stdout();
    match Hub::begin(&root, &info(), &SystemClock).unwrap() {
        Begin::Owner(mut hub) => {
            // Listen where hub.json says, as a real hub does (the socket file stays after a kill).
            #[cfg(unix)]
            let _listener = std::os::unix::net::UnixListener::bind(root.address_text()).unwrap();
            if starting {
                writeln!(out, "CHILD STARTING {}", std::process::id()).unwrap();
            } else {
                hub.ready().unwrap();
                writeln!(out, "CHILD READY {}", std::process::id()).unwrap();
            }
            out.flush().unwrap();
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).unwrap();
            if line.trim() == "stop" {
                hub.stop().unwrap();
                writeln!(out, "CHILD STOPPED").unwrap();
            }
        }
        Begin::AlreadyRunning { .. } => writeln!(out, "CHILD BUSY").unwrap(),
    }
    out.flush().unwrap();
}

struct ChildHub {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl ChildHub {
    fn spawn(root: &Root) -> Self {
        Self::spawn_in(root, "ready")
    }

    fn spawn_in(root: &Root, mode: &str) -> Self {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "child_hub", "--nocapture", "--test-threads=1"])
            .env(CHILD_ROOT, root.path())
            .env(CHILD_MODE, mode)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            stdin,
            stdout,
        }
    }

    /// The next line that starts with `CHILD `.
    fn next(&mut self) -> String {
        loop {
            let mut line = String::new();
            let n = self.stdout.read_line(&mut line).unwrap();
            assert!(n > 0, "child ended without reporting");
            // The harness may print `test child_hub ... ` in front, on the same line.
            if let Some(at) = line.find("CHILD ") {
                return line[at + "CHILD ".len()..].trim().to_string();
            }
        }
    }

    fn ready_pid(&mut self) -> u32 {
        self.pid_after("READY ")
    }

    fn starting_pid(&mut self) -> u32 {
        self.pid_after("STARTING ")
    }

    fn pid_after(&mut self, word: &str) -> u32 {
        let l = self.next();
        l.strip_prefix(word)
            .unwrap_or_else(|| panic!("expected {word}, got {l}"))
            .parse()
            .unwrap()
    }

    fn kill(mut self, root: &Root) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
        // Windows releases a dead process's file locks "depending on available system
        // resources", not necessarily before `wait` returns. A blocking lock waits for exactly
        // that, without guessing a time.
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(root.lock_file())
            .unwrap();
        f.lock().unwrap();
        f.unlock().unwrap();
    }

    fn stop(mut self) {
        let mut stdin = self.stdin.take().unwrap();
        stdin.write_all(b"stop\n").unwrap();
        drop(stdin);
        assert_eq!(self.next(), "STOPPED");
        assert!(self.child.wait().unwrap().success());
    }
}

// ------------------------------------------------------------------ tests

#[test]
fn first_start_writes_hub_json_starting_then_ready() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_798_000_000_000);
    let mut hub = owner(begin(&root, &clock));
    let j = hub_json::read(&root.hub_json()).unwrap().unwrap();
    assert_eq!(j.state, HubState::Starting);
    assert_eq!(j.pid, std::process::id());
    assert_eq!(j.pid_start, liveness::process_start(std::process::id()));
    if cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        assert!(j.pid_start.is_some(), "begin records the start time");
    }
    assert_eq!(j.started, 1_798_000_000_000);
    assert_eq!(j.protocol, 4);
    assert_eq!(j.version, "3.0.0-test");
    assert!(j.crashes.is_empty());
    assert!(root.lock_file().exists());

    hub.set_ports(Some(47322), Some(50001)).unwrap();
    hub.ready().unwrap();
    let j = hub_json::read(&root.hub_json()).unwrap().unwrap();
    assert_eq!(j.state, HubState::Ready);
    assert_eq!((j.http_port, j.mcp_port), (Some(47322), Some(50001)));
    hub.stop().unwrap();
    assert_eq!(
        hub_json::read(&root.hub_json()).unwrap().unwrap().state,
        HubState::Stopping
    );
}

#[test]
fn a_second_starter_finds_the_hub_running() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_000);
    let mut hub = owner(begin(&root, &clock));
    hub.ready().unwrap();
    match begin(&root, &clock) {
        Begin::AlreadyRunning { pid, state } => {
            assert_eq!(pid, Some(std::process::id()));
            assert_eq!(state, Some(HubState::Ready));
        }
        Begin::Owner(_) => panic!("two hubs"),
    }
    // The loser did not touch hub.json.
    assert_eq!(
        hub_json::read(&root.hub_json()).unwrap().unwrap().state,
        HubState::Ready
    );
    hub.stop().unwrap();
    // After a clean stop the next starter owns it, with no crash counted.
    let next = owner(begin(&root, &clock));
    assert!(next.json().crashes.is_empty());
}

#[test]
fn ten_parallel_starters_make_exactly_one_hub() {
    let (_d, root) = temp_root();
    let gate = Arc::new(Barrier::new(10));
    let threads: Vec<_> = (0..10)
        .map(|_| {
            let root = root.clone();
            let gate = gate.clone();
            std::thread::spawn(move || {
                let clock = FakeClock::new(1_000);
                gate.wait();
                begin(&root, &clock)
            })
        })
        .collect();
    // Join all before dropping any result, so the winner holds the lock throughout.
    let results: Vec<Begin> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    let owners = results
        .iter()
        .filter(|b| matches!(b, Begin::Owner(_)))
        .count();
    assert_eq!(owners, 1, "{results:?}");
}

/// A hub that wrote `stopping` (or `failed`) but still holds the lock is closing down: a starter
/// waits for it instead of reporting it as running.
#[test]
fn a_starter_waits_for_a_stopping_hub_to_let_go() {
    for end in [HubState::Stopping, HubState::Failed] {
        let (_d, root) = temp_root();
        let clock = FakeClock::new(1_000);
        let mut old = owner(begin(&root, &clock));
        old.set_state(end).unwrap();
        let mut old = Some(old);
        let mut pauses = 0;
        let mut pause = || {
            pauses += 1;
            if pauses == 2 {
                old.take(); // its process ends: the lock goes
            }
        };
        let b = Hub::begin_with(
            &root,
            &info(),
            StartOpts {
                clock: &clock,
                busy_tries: 10,
                pause: &mut pause,
                dial_pause: &mut || {},
            },
        )
        .unwrap();
        let new = owner(b);
        assert!(new.json().crashes.is_empty(), "{end:?} counts as clean");
        assert_eq!(pauses, 2, "{end:?}");
    }
}

#[test]
fn a_starter_gives_up_on_a_hub_that_stays_stopping() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_000);
    let mut old = owner(begin(&root, &clock));
    old.set_state(HubState::Stopping).unwrap();
    let mut pauses = 0;
    let mut pause = || pauses += 1;
    let b = Hub::begin_with(
        &root,
        &info(),
        StartOpts {
            clock: &clock,
            busy_tries: 3,
            pause: &mut pause,
            dial_pause: &mut || {},
        },
    )
    .unwrap();
    assert!(matches!(
        b,
        Begin::AlreadyRunning {
            state: Some(HubState::Stopping),
            ..
        }
    ));
    assert_eq!(pauses, 3);
    drop(old);
}

#[test]
fn an_unclean_end_is_journaled_and_three_show_in_status() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_798_000_000_000);
    let t0 = 1_798_000_000_000;
    // Three hubs end without `stopping`, a minute apart.
    for _ in 0..3 {
        let mut h = owner(begin(&root, &clock));
        h.ready().unwrap();
        drop(h);
        clock.advance(std::time::Duration::from_secs(60));
    }
    let h = owner(begin(&root, &clock));
    assert_eq!(h.json().crashes, [t0, t0 + 60_000, t0 + 120_000]);
    assert_eq!(h.recent_crashes(), 3);
    let s = HubStatus::read(&root, &clock).unwrap();
    assert_eq!(s.crashes.len(), 3);
    // Past the 5-minute window they fall out.
    drop(h);
    clock.advance(std::time::Duration::from_secs(10 * 60));
    let h = owner(begin(&root, &clock));
    assert!(h.json().crashes.is_empty(), "all four are older than 5 min");
}

/// The OS releases the lock of a killed hub. The new hub counts the crash and clears the stale
/// socket; while the old one lived, a starter left that socket alone.
#[test]
fn a_killed_hub_process_releases_the_lock() {
    let (_d, root) = temp_root();
    let mut child = ChildHub::spawn(&root);
    let pid = child.ready_pid();
    assert_ne!(pid, std::process::id());

    // The child listens there; its socket file stays after it is killed.
    #[cfg(unix)]
    let sock = std::path::PathBuf::from(root.address_text());
    #[cfg(unix)]
    assert!(sock.exists());

    let clock = FakeClock::new(u64::MAX / 2);
    match begin(&root, &clock) {
        Begin::AlreadyRunning { pid: p, state } => {
            assert_eq!(p, Some(pid));
            assert_eq!(state, Some(HubState::Ready));
        }
        Begin::Owner(_) => panic!("lock taken from a live hub"),
    }
    #[cfg(unix)]
    assert!(
        sock.exists(),
        "a starter that lost must not touch the socket"
    );

    let status = HubStatus::read(&root, &SystemClock).unwrap();
    assert!(status.running);
    assert_eq!(status.pid, Some(pid));
    assert_eq!(status.state, "ready");

    let started = hub_json::read(&root.hub_json()).unwrap().unwrap().started;
    child.kill(&root);

    let status = HubStatus::read(&root, &SystemClock).unwrap();
    assert!(!status.running);
    assert!(status.stale);
    assert_eq!(status.state, "stopped");

    let clock = FakeClock::new(started + 1_000);
    let hub = owner(begin(&root, &clock));
    assert_eq!(hub.json().crashes, [started]);
    #[cfg(unix)]
    assert!(
        !sock.exists(),
        "the new lock holder clears the stale socket"
    );
}

#[test]
fn a_hub_process_that_stops_cleanly_leaves_no_crash() {
    let (_d, root) = temp_root();
    let mut child = ChildHub::spawn(&root);
    let pid = child.ready_pid();
    assert_ne!(pid, std::process::id());
    child.stop();
    let status = HubStatus::read(&root, &SystemClock).unwrap();
    assert!(!status.running);
    assert!(!status.stale);
    assert_eq!(status.state, "stopped");
    let clock = FakeClock::new(u64::MAX / 2);
    let hub = owner(begin(&root, &clock));
    assert!(hub.json().crashes.is_empty());
}

#[cfg(unix)]
#[test]
fn something_else_at_the_socket_path_is_not_removed() {
    let (_d, root) = temp_root();
    let p = std::path::PathBuf::from(root.address_text());
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, b"not a socket").unwrap();
    let mut pause = || {};
    let clock = FakeClock::new(1_000);
    let err = Hub::begin_with(
        &root,
        &info(),
        StartOpts {
            clock: &clock,
            busy_tries: 0,
            pause: &mut pause,
            dial_pause: &mut || {},
        },
    )
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&p).unwrap(), b"not a socket");
    assert_eq!(
        hub_json::read(&root.hub_json()).unwrap(),
        None,
        "nothing written"
    );
}

// ------------------------------------------------------------------ review of #155

fn dead_pid() -> u32 {
    let mut c = if cfg!(windows) {
        Command::new("cmd").args(["/C", "exit 0"]).spawn()
    } else {
        Command::new("true").spawn()
    }
    .unwrap();
    let pid = c.id();
    c.wait().unwrap();
    pid
}

fn foreign_json(root: &Root, pid: u32, pid_start: Option<u64>, state: HubState) -> HubJson {
    HubJson {
        v: 1,
        pid,
        pid_start,
        version: "other".into(),
        build: "other".into(),
        protocol: 4,
        socket: root.address_text(),
        http_port: Some(1234),
        mcp_port: None,
        started: 1_000,
        state,
        crashes: vec![],
    }
}

fn hold_lock(root: &Root) -> HubLock {
    match HubLock::try_acquire(root).unwrap() {
        LockAttempt::Acquired(l) => l,
        LockAttempt::Busy => panic!("busy"),
    }
}

/// The review's Hub-level loop: dropping a hub while another thread spawns children must free
/// the lock every time (an inherited descriptor copy kept it held before `Drop` unlocked).
#[cfg(unix)]
#[test]
fn a_dropped_hub_frees_the_lock_while_children_spawn() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_000);
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let spawner = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = Command::new("true").status();
            }
        })
    };
    let mut lost = 0;
    for _ in 0..300 {
        match begin(&root, &clock) {
            Begin::Owner(h) => drop(h),
            Begin::AlreadyRunning { .. } => lost += 1,
        }
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    spawner.join().unwrap();
    assert_eq!(lost, 0, "starts that found the lock still held");
}

/// Stop order: `stopping` is on disk while the lock is still held, and only then is the lock
/// released.
#[test]
fn stop_writes_stopping_before_it_releases_the_lock() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_000);
    let mut hub = owner(begin(&root, &clock));
    hub.ready().unwrap();
    let mut seen = false;
    hub.stop_with(|_| {
        assert_eq!(
            hub_json::read(&root.hub_json()).unwrap().unwrap().state,
            HubState::Stopping
        );
        assert!(
            matches!(HubLock::try_acquire(&root).unwrap(), LockAttempt::Busy),
            "the lock is still held while stopping is written"
        );
        seen = true;
    })
    .unwrap();
    assert!(seen);
    assert!(matches!(
        HubLock::try_acquire(&root).unwrap(),
        LockAttempt::Acquired(_)
    ));
}

/// A hub that never came up (its caller dropped it, or stopped it, while `starting`: a handled
/// error) leaves `failed`, and three such failures count no crash.
#[test]
fn a_hub_dropped_while_starting_is_no_crash() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_798_000_000_000);
    for i in 0..3 {
        let h = owner(begin(&root, &clock));
        if i == 1 {
            h.stop().unwrap();
        } else {
            drop(h); // e.g. listening failed
        }
        assert_eq!(
            hub_json::read(&root.hub_json()).unwrap().unwrap().state,
            HubState::Failed
        );
        let s = HubStatus::read(&root, &clock).unwrap();
        assert!(!s.running);
        assert!(!s.stale);
        assert!(s.crashes.is_empty());
        clock.advance(std::time::Duration::from_secs(10));
    }
    let h = owner(begin(&root, &clock));
    assert!(h.json().crashes.is_empty());
    assert!(!h.crash_loop());
}

/// Review 2, C1: a hub process killed while `starting` died without saying so. That is a crash;
/// three make a crash loop (safe mode), and status shows it before the next start.
#[test]
fn three_kills_while_starting_are_three_crashes_and_a_crash_loop() {
    let (_d, root) = temp_root();
    let mut started = Vec::new();
    for n in 1..=3 {
        let mut child = ChildHub::spawn_in(&root, "starting");
        let pid = child.starting_pid();
        let j = hub_json::read(&root.hub_json()).unwrap().unwrap();
        assert_eq!((j.pid, j.state), (pid, HubState::Starting));
        started.push(j.started);
        child.kill(&root);
        let s = HubStatus::read(&root, &SystemClock).unwrap();
        assert!(s.stale && !s.running);
        assert_eq!(s.crashes, started, "status counts the dead one");
        assert_eq!(s.crash_loop, n == 3);
    }
    let clock = FakeClock::new(started[2] + 1_000);
    let h = owner(begin(&root, &clock));
    assert_eq!(h.json().crashes, started);
    assert!(h.crash_loop());
}

/// Review 2, C2: a failed start (handled, while `starting`) carries the crashes before it; only
/// a hub that came up and stopped cleanly clears them.
#[test]
fn a_failed_start_keeps_the_crashes_before_it() {
    let (_d, root) = temp_root();
    let t0 = 1_798_000_000_000;
    let clock = FakeClock::new(t0);
    for _ in 0..3 {
        let mut h = owner(begin(&root, &clock));
        h.ready().unwrap();
        drop(h); // ended without `stopping`: a crash
        clock.advance(std::time::Duration::from_secs(10));
    }
    let three = [t0, t0 + 10_000, t0 + 20_000];
    // Two failed starts in a row: dropped, then stopped, both before `ready`.
    let h = owner(begin(&root, &clock));
    assert_eq!(h.json().crashes, three);
    drop(h);
    clock.advance(std::time::Duration::from_secs(1));
    let h = owner(begin(&root, &clock));
    assert_eq!(h.json().crashes, three, "kept across a failed start");
    h.stop().unwrap();
    let s = HubStatus::read(&root, &clock).unwrap();
    assert_eq!(
        (s.crashes.as_slice(), s.crash_loop),
        (three.as_slice(), true)
    );
    // One that comes up and stops cleanly clears them.
    let mut h = owner(begin(&root, &clock));
    assert_eq!(h.json().crashes, three);
    h.ready().unwrap();
    h.stop().unwrap();
    assert!(owner(begin(&root, &clock)).json().crashes.is_empty());
}

/// Review 2, C3: hub.json naming a live hub (same pid and start time) that is starting or ready
/// refuses the start, even when its lock file was deleted; nothing of it is touched. Once that
/// hub is gone, its unclean end counts as a crash.
#[cfg(unix)]
#[test]
fn a_live_hub_whose_lock_file_was_deleted_refuses_the_start() {
    for mode in ["starting", "ready"] {
        let (_d, root) = temp_root();
        let mut child = ChildHub::spawn_in(&root, mode);
        let pid = child.pid_after(if mode == "ready" {
            "READY "
        } else {
            "STARTING "
        });
        let before = hub_json::read(&root.hub_json()).unwrap().unwrap();
        std::fs::remove_file(root.lock_file()).unwrap();
        let clock = FakeClock::new(before.started + 1_000);
        let mut pause = || {};
        let mut dials = 0;
        let mut dial_pause = || dials += 1;
        let e = Hub::begin_with(
            &root,
            &info(),
            StartOpts {
                clock: &clock,
                busy_tries: 0,
                pause: &mut pause,
                dial_pause: &mut dial_pause,
            },
        )
        .unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::ResourceBusy, "{mode}: {e}");
        assert!(e.to_string().contains(&pid.to_string()), "{e}");
        assert_eq!(dials, 0, "refused before dialling");
        assert_eq!(hub_json::read(&root.hub_json()).unwrap().unwrap(), before);
        assert!(std::path::Path::new(&root.address_text()).exists());
        child.kill(&root);
        let h = owner(begin(&root, &clock));
        assert_eq!(h.json().crashes, [before.started], "{mode}");
    }
}

/// Three starts refused by a stray file at the socket path write nothing and count no crash.
#[cfg(unix)]
#[test]
fn three_refused_starts_count_no_crash() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_798_000_000_000);
    // A hub that crashed once before, so there is a journal to keep.
    let mut h = owner(begin(&root, &clock));
    h.ready().unwrap();
    drop(h);
    let before = hub_json::read(&root.hub_json()).unwrap().unwrap();

    let p = std::path::PathBuf::from(root.address_text());
    std::fs::write(&p, b"stray").unwrap();
    for _ in 0..3 {
        clock.advance(std::time::Duration::from_secs(5));
        let mut pause = || {};
        let e = Hub::begin_with(
            &root,
            &info(),
            StartOpts {
                clock: &clock,
                busy_tries: 0,
                pause: &mut pause,
                dial_pause: &mut || {},
            },
        )
        .unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(
            hub_json::read(&root.hub_json()).unwrap().unwrap(),
            before,
            "untouched"
        );
    }
    std::fs::remove_file(&p).unwrap();
    let h = owner(begin(&root, &clock));
    assert_eq!(
        h.json().crashes,
        [before.started],
        "only the one real crash"
    );
}

/// The busy branch trusts only a live process that is the one in hub.json: a dead pid, or our
/// own pid with another start time (pid reuse), is not a running hub; the starter waits and
/// then reports no pid.
#[test]
fn a_busy_lock_with_a_dead_or_reused_pid_is_not_a_running_hub() {
    let me = std::process::id();
    let my_start = liveness::process_start(me);
    let mut cases = vec![(dead_pid(), None)];
    if let Some(s) = my_start {
        cases.push((me, Some(s ^ 1)));
    }
    for (pid, start) in cases {
        let (_d, root) = temp_root();
        let _held = hold_lock(&root);
        hub_json::write(
            &root.hub_json(),
            &foreign_json(&root, pid, start, HubState::Ready),
        )
        .unwrap();
        let clock = FakeClock::new(1_000);
        let mut pauses = 0;
        let mut pause = || pauses += 1;
        let b = Hub::begin_with(
            &root,
            &info(),
            StartOpts {
                clock: &clock,
                busy_tries: 3,
                pause: &mut pause,
                dial_pause: &mut || {},
            },
        )
        .unwrap();
        assert!(
            matches!(
                b,
                Begin::AlreadyRunning {
                    pid: None,
                    state: None
                }
            ),
            "{pid}: {b:?}"
        );
        assert_eq!(pauses, 3, "{pid}: waited for the holder to settle");

        let s = HubStatus::read(&root, &clock).unwrap();
        assert!(!s.running, "{pid}");
        assert!(s.stale, "{pid}");
        assert_eq!(s.pid, None);
        assert_eq!(s.http_port, None);
        assert_eq!(s.uptime_ms, None);
    }
}

/// With the same live process in hub.json, a busy lock is answered at once.
#[test]
fn a_busy_lock_with_the_live_hub_answers_without_waiting() {
    let (_d, root) = temp_root();
    let _held = hold_lock(&root);
    let me = std::process::id();
    hub_json::write(
        &root.hub_json(),
        &foreign_json(&root, me, liveness::process_start(me), HubState::Ready),
    )
    .unwrap();
    let clock = FakeClock::new(1_000);
    let mut pause = || panic!("must not wait");
    let b = Hub::begin_with(
        &root,
        &info(),
        StartOpts {
            clock: &clock,
            busy_tries: 3,
            pause: &mut pause,
            dial_pause: &mut || {},
        },
    )
    .unwrap();
    assert!(matches!(
        b,
        Begin::AlreadyRunning {
            pid: Some(p),
            state: Some(HubState::Ready)
        } if p == me
    ));
}

#[test]
fn status_fields_of_a_live_hub() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_798_000_000_000);
    let mut hub = owner(begin(&root, &clock));
    hub.set_ports(Some(4000), Some(4001)).unwrap();
    hub.ready().unwrap();
    clock.advance(std::time::Duration::from_millis(61_500));
    let s = HubStatus::read(&root, &clock).unwrap();
    assert!(s.running);
    assert_eq!(s.pid, Some(std::process::id()));
    assert_eq!(s.uptime_ms, Some(61_500));
    assert_eq!(s.started, Some(1_798_000_000_000));
    assert_eq!((s.http_port, s.mcp_port), (Some(4000), Some(4001)));
    hub.stop().unwrap();
}

#[test]
fn a_leftover_temp_file_is_gone_after_a_start() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_000);
    owner(begin(&root, &clock)).stop().unwrap();
    let orphan = root.run_dir().join("hub.json.999999.tmp");
    std::fs::write(&orphan, b"{").unwrap();
    owner(begin(&root, &clock)).stop().unwrap();
    assert!(!orphan.exists());
}

#[cfg(unix)]
#[test]
fn folders_others_can_write_refuse_the_start() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_000);
    owner(begin(&root, &clock)).stop().unwrap();
    for dir in [root.path().to_path_buf(), root.remote_dir()] {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        let mut pause = || {};
        let e = Hub::begin_with(
            &root,
            &info(),
            StartOpts {
                clock: &clock,
                busy_tries: 0,
                pause: &mut pause,
                dial_pause: &mut || {},
            },
        )
        .unwrap_err();
        assert!(e.to_string().contains("chmod go-w"), "{e}");
        assert_eq!(
            std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o777,
            "not changed silently"
        );
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let hub = owner(begin(&root, &clock));
    assert_eq!(mode(&root.remote_dir()), 0o700);
    assert_eq!(mode(&root.lock_file()), 0o600);
    assert_eq!(mode(&root.hub_json()), 0o600);
    hub.stop().unwrap();
}

#[cfg(unix)]
#[test]
fn a_symlinked_hub_json_refuses_the_start() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_000);
    owner(begin(&root, &clock)).stop().unwrap();
    let elsewhere = root.path().join("elsewhere.json");
    std::fs::rename(root.hub_json(), &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, root.hub_json()).unwrap();
    let mut pause = || {};
    let e = Hub::begin_with(
        &root,
        &info(),
        StartOpts {
            clock: &clock,
            busy_tries: 0,
            pause: &mut pause,
            dial_pause: &mut || {},
        },
    )
    .unwrap_err();
    assert!(e.to_string().contains("symbolic link"), "{e}");
    assert!(
        std::fs::symlink_metadata(root.hub_json())
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

// ------------------------------------------------------------------ review 2: a dead socket that still accepts

/// A dead hub's listening socket whose descriptor a child still holds (the child was being
/// spawned when the hub died: it has a copy until its exec, or here for as long as it runs).
#[cfg(unix)]
struct InheritedListener {
    holder: Child,
    path: std::path::PathBuf,
}

#[cfg(unix)]
impl InheritedListener {
    fn new(root: &Root) -> Self {
        let path = std::path::PathBuf::from(root.address_text());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        // The copy becomes the child's stdin: inherited, as an exec'ing child's would be.
        let copy = std::os::fd::OwnedFd::from(listener.try_clone().unwrap());
        let holder = Command::new("sleep")
            .arg("600")
            .stdin(Stdio::from(copy))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        drop(listener); // the hub is gone; only the child's copy keeps the socket listening
        assert!(
            std::os::unix::net::UnixStream::connect(&path).is_ok(),
            "still accepts"
        );
        Self { holder, path }
    }

    fn end(&mut self) {
        let _ = self.holder.kill();
        let _ = self.holder.wait();
    }
}

#[cfg(unix)]
impl Drop for InheritedListener {
    fn drop(&mut self) {
        self.end();
    }
}

/// The copy goes away within the dial window: the start dials again, sees "refused", removes
/// the dead socket and starts.
#[cfg(unix)]
#[test]
fn a_dead_socket_held_open_by_a_child_for_a_moment_is_cleared() {
    let (_d, root) = temp_root();
    std::fs::create_dir_all(root.path()).unwrap();
    let mut held = InheritedListener::new(&root);
    let clock = FakeClock::new(1_000);
    let mut pause = || panic!("no lock wait");
    let mut dials = 0;
    let mut dial_pause = || {
        dials += 1;
        held.end(); // the child execs (or ends): its copy closes
        // Real time too, as in a real start: other tests in this binary spawn children, and
        // each holds a copy of every descriptor for a moment (the very case being handled).
        std::thread::sleep(faustian_hub_life::start::DIAL_STEP); // sleep-ok: other children's inherited copies close in real time; one dial step, as a real start waits
        clock.advance(faustian_hub_life::start::DIAL_STEP);
    };
    let b = Hub::begin_with(
        &root,
        &info(),
        StartOpts {
            clock: &clock,
            busy_tries: 0,
            pause: &mut pause,
            dial_pause: &mut dial_pause,
        },
    )
    .unwrap();
    let hub = owner(b);
    assert!(
        (1..40).contains(&dials),
        "{dials}: cleared within the window"
    );
    assert!(
        !std::path::Path::new(&root.address_text()).exists(),
        "dead socket removed"
    );
    hub.stop().unwrap();
}

/// The copy stays for the whole window: the start refuses (it cannot tell this from a live
/// hub) and touches nothing.
#[cfg(unix)]
#[test]
fn a_socket_that_accepts_for_the_whole_window_refuses_the_start() {
    let (_d, root) = temp_root();
    std::fs::create_dir_all(root.path()).unwrap();
    let held = InheritedListener::new(&root);
    let clock = FakeClock::new(1_000);
    let mut pause = || panic!("no lock wait");
    let mut dials = 0;
    let mut dial_pause = || {
        dials += 1;
        clock.advance(std::time::Duration::from_millis(5));
    };
    let e = Hub::begin_with(
        &root,
        &info(),
        StartOpts {
            clock: &clock,
            busy_tries: 0,
            pause: &mut pause,
            dial_pause: &mut dial_pause,
        },
    )
    .unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::AddrInUse, "{e}");
    assert_eq!(dials, 40, "200 ms in 5 ms steps");
    assert!(held.path.exists(), "not removed");
    assert_eq!(
        hub_json::read(&root.hub_json()).unwrap(),
        None,
        "nothing written"
    );
    drop(held);
}

/// The review's loop: a socket bound and dropped right before a start, while another thread
/// spawns children (each holds a copy of every descriptor until its exec). Real clock, real
/// dial pause: the start must always win.
#[cfg(unix)]
#[test]
fn a_just_dropped_listener_never_refuses_a_start_while_children_spawn() {
    let (_d, root) = temp_root();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let spawner = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = Command::new("true").status();
            }
        })
    };
    let path = std::path::PathBuf::from(root.address_text());
    owner(begin(&root, &FakeClock::new(1_000))).stop().unwrap(); // makes the folders
    let mut refused = Vec::new();
    for _ in 0..300 {
        drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
        match Hub::begin(&root, &info(), &SystemClock) {
            Ok(Begin::Owner(h)) => h.stop().unwrap(),
            other => refused.push(format!("{other:?}")),
        }
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    spawner.join().unwrap();
    assert!(refused.is_empty(), "{refused:?}");
}

// ------------------------------------------------------------------ review 2: the folders above the root

#[cfg(unix)]
fn try_start(root: &Root) -> std::io::Result<Begin> {
    let clock = FakeClock::new(1_000);
    let mut pause = || {};
    Hub::begin_with(
        root,
        &info(),
        StartOpts {
            clock: &clock,
            busy_tries: 0,
            pause: &mut pause,
            dial_pause: &mut || {},
        },
    )
}

/// A folder above the root that others can write, without the sticky bit, refuses the start; with
/// the sticky bit (like /tmp) it is fine. Nothing is changed.
#[cfg(unix)]
#[test]
fn a_folder_above_the_root_that_others_can_write_refuses_the_start() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let above = d.path().join("above");
    std::fs::create_dir(&above).unwrap();
    let root = Root::new(above.join("R"));
    std::fs::set_permissions(&above, std::fs::Permissions::from_mode(0o777)).unwrap();
    let e = try_start(&root).unwrap_err();
    assert!(e.to_string().contains("chmod go-w"), "{e}");
    assert!(e.to_string().contains("above"), "{e}");
    assert_eq!(
        std::fs::metadata(&above).unwrap().permissions().mode() & 0o7777,
        0o777,
        "not changed"
    );
    std::fs::set_permissions(&above, std::fs::Permissions::from_mode(0o1777)).unwrap();
    match try_start(&root).unwrap() {
        Begin::Owner(h) => h.stop().unwrap(),
        b => panic!("{b:?}"),
    }
}

/// A root that is a symbolic link is checked where it points: fine to a private folder, refused
/// to one others can write.
#[cfg(unix)]
#[test]
fn a_symlinked_root_is_checked_at_its_target() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let good = d.path().join("good");
    let bad = d.path().join("bad");
    for dir in [&good, &bad] {
        std::fs::create_dir(dir).unwrap();
    }
    std::fs::set_permissions(&good, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o777)).unwrap();
    std::os::unix::fs::symlink(&good, d.path().join("to-good")).unwrap();
    std::os::unix::fs::symlink(&bad, d.path().join("to-bad")).unwrap();

    match try_start(&Root::new(d.path().join("to-good"))).unwrap() {
        Begin::Owner(h) => h.stop().unwrap(),
        b => panic!("{b:?}"),
    }
    let e = try_start(&Root::new(d.path().join("to-bad"))).unwrap_err();
    assert!(e.to_string().contains("chmod go-w"), "{e}");
    assert_eq!(
        std::fs::metadata(&bad).unwrap().permissions().mode() & 0o7777,
        0o777
    );
    // A private target inside a folder others can write: the folders checked are the target's.
    let inner = bad.join("inner");
    std::fs::create_dir(&inner).unwrap();
    std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(&inner, d.path().join("to-inner")).unwrap();
    let e = try_start(&Root::new(d.path().join("to-inner"))).unwrap_err();
    assert!(
        e.to_string().contains("chmod go-w") && e.to_string().contains("bad"),
        "{e}"
    );
}
