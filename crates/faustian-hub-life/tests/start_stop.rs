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
    let mut out = std::io::stdout();
    match Hub::begin(&root, &info(), &SystemClock).unwrap() {
        Begin::Owner(mut hub) => {
            hub.ready().unwrap();
            writeln!(out, "CHILD READY {}", std::process::id()).unwrap();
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
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "child_hub", "--nocapture", "--test-threads=1"])
            .env(CHILD_ROOT, root.path())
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
        let l = self.next();
        l.strip_prefix("READY ")
            .unwrap_or_else(|| panic!("expected READY, got {l}"))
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

#[test]
fn a_starter_waits_for_a_stopping_hub_to_let_go() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_000);
    let mut old = owner(begin(&root, &clock));
    // The old hub has written `stopping` but still holds the lock (it is closing down).
    old.set_state(HubState::Stopping).unwrap();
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
        },
    )
    .unwrap();
    let new = owner(b);
    assert!(new.json().crashes.is_empty(), "stopping counts as clean");
    assert_eq!(pauses, 2);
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

    #[cfg(unix)]
    let sock = {
        // Stand in for the socket the child would listen on; Rust's listener leaves the file.
        let p = std::path::PathBuf::from(root.address_text());
        drop(std::os::unix::net::UnixListener::bind(&p).unwrap());
        p
    };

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

/// A hub that never came up (its caller dropped it while `starting`) leaves `stopping`, and
/// three such failures count no crash.
#[test]
fn a_hub_dropped_while_starting_is_no_crash() {
    let (_d, root) = temp_root();
    let clock = FakeClock::new(1_798_000_000_000);
    for _ in 0..3 {
        let h = owner(begin(&root, &clock));
        drop(h); // e.g. listening failed
        assert_eq!(
            hub_json::read(&root.hub_json()).unwrap().unwrap().state,
            HubState::Stopping
        );
        let s = HubStatus::read(&root, &clock).unwrap();
        assert!(!s.running);
        clock.advance(std::time::Duration::from_secs(10));
    }
    assert!(owner(begin(&root, &clock)).json().crashes.is_empty());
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
