//! The start and stop sequence: one hub per data root, hub.json, crash journal, stale socket.
//!
//! Some tests run a second process: this test binary again, filtered to `child_hub`, which
//! becomes the hub of the given root and reports on stdout. The parent waits for its lines
//! (blocking reads, no sleeps). Every root is a fresh temp folder.

use faustian_hub_life::{
    Begin, FakeClock, Hub, HubInfo, HubState, HubStatus, Root, StartOpts, SystemClock, hub_json,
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
            stopping_tries: 0,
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
            stopping_tries: 10,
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
            stopping_tries: 3,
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
        let p = std::path::PathBuf::from(faustian_hub_life::standin::socket_address(&root));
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
    let p = std::path::PathBuf::from(faustian_hub_life::standin::socket_address(&root));
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, b"not a socket").unwrap();
    let mut pause = || {};
    let clock = FakeClock::new(1_000);
    let err = Hub::begin_with(
        &root,
        &info(),
        StartOpts {
            clock: &clock,
            stopping_tries: 0,
            pause: &mut pause,
        },
    )
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&p).unwrap(), b"not a socket");
}
