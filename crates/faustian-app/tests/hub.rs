//! The app's hub connection without a window (`--hub-check`), on every OS: the app starts the
//! real hub from its own executable (`faustian-app --hubd`, faustiand), connects and lists the
//! accounts; a second run finds the same hub; v2's `~/.faustian` is never a root.
//!
//! The way in holds up: a hub killed outright (its lock file, `hub.json` and socket left
//! behind) is followed by a new one; a broken chat file does not keep the hub from starting; a
//! hub process that is stuck is named, with how to end it, in the words the window shows.

mod common;

use common::{Scratch, events};

#[test]
fn the_app_starts_its_own_hub_and_lists_the_accounts() {
    let s = Scratch::new();
    let out = s.app(&["--hub-check"]);
    let ev = events(&out);
    assert!(
        out.status.success(),
        "{ev:?} stderr {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(ev[0]["event"], "hub_ready", "{ev:?}");
    assert_eq!(
        ev[0]["provenUi"], true,
        "the app that started the hub is its proven window: {ev:?}"
    );
    assert_eq!(
        ev[0]["accounts"],
        serde_json::json!(["claude"]),
        "a new root has the default account (not signed in yet)"
    );

    let pid = s.hub_pid().expect("the hub runs after the app exits");
    #[cfg(unix)]
    {
        let cmd = std::process::Command::new("ps")
            .args(["-o", "command=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        let cmd = String::from_utf8_lossy(&cmd.stdout);
        assert!(
            cmd.contains("faustian-app") && cmd.contains("--hubd"),
            "the hub is {cmd:?}"
        );
        // Given the window's key on its stdin, not on its command line.
        assert!(cmd.contains("--ui-key-stdin"), "the hub is {cmd:?}");
    }
    // `--hubd` takes no other argument.
    let odd = s.app(&["--hubd", "--nope"]);
    assert_eq!(odd.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&odd.stderr).contains("unknown argument --nope"));

    let again = s.app(&["--hub-check"]);
    assert!(again.status.success());
    assert_eq!(s.hub_pid(), Some(pid), "a second run uses the running hub");
    // It did not start that hub, so it has not its key; and a build from here is not an
    // install the hub's verifier takes (plan/19-pencere-kaniti-tr.md §2): not proven.
    let ev = events(&again);
    assert_eq!(ev[0]["provenUi"], false, "{ev:?}");
}

/// A hub that takes more than 10 s to start (the machine loaded, the system checking a new
/// binary) is waited for while its process lives: the app gets the hub, and does not give up at
/// 10 s with "Faustian's service did not start" (the limit is 60 s). The hub here is the app's
/// own, run by a script (`FAUSTIAN_HUBD`) that first waits 11 s.
#[cfg(unix)]
#[test]
fn a_hub_that_starts_after_ten_seconds_is_waited_for() {
    use std::os::unix::fs::PermissionsExt;
    let s = Scratch::new();
    let script = s.dir.path().join("late-hubd");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n# sleep-ok: a hub that is slow to start is what this test is about\nsleep 11\nexec '{}' --hubd \"$@\"\n",
            env!("CARGO_BIN_EXE_faustian-app")
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let began = std::time::Instant::now();
    let out = s.app_with(
        &["--hub-check"],
        &[("FAUSTIAN_HUBD", script.to_str().unwrap())],
    );
    let ev = events(&out);
    assert!(
        out.status.success(),
        "{ev:?} stderr {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(ev[0]["event"], "hub_ready", "{ev:?}");
    assert!(
        began.elapsed() >= std::time::Duration::from_secs(11),
        "the hub did come late: {:?}",
        began.elapsed()
    );
}

#[test]
fn v2s_folder_is_refused_as_the_root() {
    let s = Scratch::new();
    let home = s.dir.path().join("home");
    std::fs::create_dir_all(home.join(".faustian")).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_faustian-app"))
        .arg("--hub-check")
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("FAUSTIAN_HOME", home.join(".faustian"))
        .output()
        .unwrap();
    let ev = events(&out);
    assert_eq!(out.status.code(), Some(1), "{ev:?}");
    assert_eq!(ev[0]["event"], "hub_failed");
    assert_eq!(ev[0]["word"], "failed");
    assert!(
        std::fs::read_dir(home.join(".faustian"))
            .unwrap()
            .next()
            .is_none(),
        "nothing was written into ~/.faustian"
    );
}

/// Sends `sig` ("KILL", "STOP", "CONT") to `pid`.
#[cfg(unix)]
fn signal(sig: &str, pid: u32) {
    let ok = std::process::Command::new("kill")
        .args([format!("-{sig}"), pid.to_string()])
        .status()
        .unwrap()
        .success();
    assert!(ok, "kill -{sig} {pid}");
}

fn first_event(out: &std::process::Output) -> serde_json::Value {
    let ev = events(out);
    ev.first()
        .cloned()
        .unwrap_or_else(|| panic!("no event; stderr {}", String::from_utf8_lossy(&out.stderr)))
}

#[cfg(unix)]
#[test]
fn a_killed_hub_leaves_its_files_and_the_next_start_goes_on() {
    let s = Scratch::new();
    assert!(s.app(&["--hub-check"]).status.success());
    let old = s.hub_pid().expect("a hub runs");
    signal("KILL", old);
    let mut waited = std::time::Duration::ZERO;
    while faustian_hub_life::liveness::pid_alive(old) {
        assert!(waited < std::time::Duration::from_secs(10), "the hub ends");
        std::thread::sleep(std::time::Duration::from_millis(20)); // sleep-ok: polls a killed process with a deadline
        waited += std::time::Duration::from_millis(20);
    }
    let run = s.home().join("run");
    assert!(
        std::fs::read_dir(&run).unwrap().next().is_some(),
        "the killed hub left its files in run/"
    );

    let out = s.app(&["--hub-check"]);
    let ev = first_event(&out);
    assert!(out.status.success(), "{ev}");
    assert_eq!(ev["event"], "hub_ready");
    let new = s.hub_pid().expect("a new hub runs");
    assert_ne!(new, old);
}

#[test]
fn a_broken_chat_file_does_not_keep_the_hub_from_starting() {
    let s = Scratch::new();
    let chats = s.home().join("chats");
    std::fs::create_dir_all(&chats).unwrap();
    std::fs::write(
        chats.join("1.json"),
        b"{\"v\": 1, \"key\": \"hub:1\", \"nick",
    )
    .unwrap();
    let out = s.app(&["--hub-check"]);
    let ev = first_event(&out);
    assert!(out.status.success(), "{ev}");
    assert_eq!(ev["event"], "hub_ready");
    assert_eq!(
        std::fs::read(chats.join("1.json")).unwrap(),
        b"{\"v\": 1, \"key\": \"hub:1\", \"nick",
        "left as it was"
    );
}

#[cfg(unix)]
#[test]
fn a_stuck_hub_process_is_named_with_how_to_end_it() {
    let s = Scratch::new();
    assert!(s.app(&["--hub-check"]).status.success());
    let pid = s.hub_pid().expect("a hub runs");
    // Stopped, it still holds the lock and its socket accepts, but it never answers.
    signal("STOP", pid);
    let out = s.app(&["--hub-check"]);
    signal("CONT", pid);
    let ev = first_event(&out);
    assert_eq!(out.status.code(), Some(1), "{ev}");
    assert_eq!(
        (&ev["event"], &ev["word"]),
        (
            &serde_json::json!("hub_failed"),
            &serde_json::json!("timeout")
        )
    );
    let why = ev["why"].as_str().unwrap();
    let said = why.lines().next().unwrap();
    assert!(
        said.contains(&format!("pid {pid}")) && said.contains(&format!("kill {pid}")),
        "the window's line names it and how to end it: {why}"
    );
    assert_eq!(s.hub_pid(), Some(pid), "it is left alone");
}

/// A hub thread for `s`'s root that starts the app's own hub (`--hubd`) with the test's
/// environment.
fn hub_thread(s: &Scratch) -> faustian_app::hub::HubThread {
    let root = faustian_hub_life::Root::new(s.home());
    let o = faustian_hub_client::HubOpts::new(root, "faustian-app").may_start(true);
    hub_thread_with(s, o)
}

/// [`hub_thread`] with these options (their program is the app's own hub).
fn hub_thread_with(
    s: &Scratch,
    mut o: faustian_hub_client::HubOpts,
) -> faustian_app::hub::HubThread {
    let mut program = faustian_hub_client::HubProgram::new(env!("CARGO_BIN_EXE_faustian-app"))
        .arg(faustian_app::hub::HUBD_ARG)
        .own_home();
    for (k, v) in s.own_env() {
        program = program.env(k, v);
    }
    o.starter.program = Some(program);
    faustian_app::hub::spawn(Ok(o))
}

/// "Ajanları durdurup hub'ı yeniden başlat" (plan/19-pencere-kaniti-tr.md §2c), asked by a
/// window the hub does not take as its proven one: another program (this test) started the hub
/// with a key of its own. `hub.stop` (no `ifIdle`) on the app's connection, which stays open,
/// ends that hub; the connection starts a new one, which gets the app's key on its stdin, and
/// the app is its proven window when it is back.
#[test]
fn an_unproven_window_restarts_the_hub_and_is_its_proven_window_then() {
    use faustian_app::hub::{FromHub, ToHub};
    use std::time::Duration;

    let s = Scratch::new();
    let exe = std::path::Path::new(env!("CARGO_BIN_EXE_faustian-app"));
    let key = faustian_link::auth::UiKey::new().unwrap();
    let mut other = s
        .program(exe, &["--hubd", "--ui-key-stdin"], &[])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let mut stdin = other.stdin.take().expect("the hub's stdin");
        stdin.write_all(key.to_line().as_bytes()).unwrap();
    }
    let old = s.hub_ready(Duration::from_secs(30));

    let root = faustian_hub_life::Root::new(s.home());
    let t = hub_thread_with(&s, faustian_hub_client::app::AppHub::opts_for(root));
    let next = |what: &str| {
        t.recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|| panic!("the hub thread said nothing; waited for {what}"))
    };
    let ready = next("ready");
    assert!(
        matches!(
            ready,
            FromHub::Ready {
                proven_ui: false,
                ..
            }
        ),
        "the app did not start this hub, so it is not its proven window: {ready:?}"
    );

    t.ask(ToHub::Restart);
    let mut stopping = None;
    let mut lost = false;
    let back = loop {
        match next("back") {
            FromHub::Restarting(answer) => stopping = Some(answer),
            FromHub::Lost { .. } => lost = true,
            FromHub::Back { proven_ui, .. } => break proven_ui,
            other => panic!("{other:?} while restarting"),
        }
    };
    assert_eq!(
        stopping,
        Some(Some(serde_json::json!({"stopping": true}))),
        "the hub was asked to stop and said so"
    );
    assert!(lost, "the connection dropped before it was back");
    assert!(
        back,
        "the hub the app started again takes it as its proven window"
    );
    let status = other.wait().unwrap();
    assert!(
        status.success(),
        "the other program's hub ended with {status}"
    );
    let new = s.hub_pid().expect("a hub runs again");
    assert_ne!(new, old, "the hub was started again");

    t.ask(ToHub::Close);
    loop {
        if let FromHub::Closed(_) = next("closed") {
            break;
        }
    }
}

/// `start.lock` held, as another starter holds it while it spawns: a start waits for it.
fn hold_start_lock(s: &Scratch) -> std::fs::File {
    let run = faustian_hub_life::Root::new(s.home()).run_dir();
    std::fs::create_dir_all(&run).unwrap();
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(run.join("start.lock"))
        .unwrap();
    lock.lock().unwrap();
    lock
}

/// Fails if a hub other than `old` comes up for `s`'s root within `wait` (a hub spawned is
/// ready, `hub.json` naming a live process, well within it); such a hub is ended.
fn no_hub_comes(s: &Scratch, old: Option<u32>, wait: std::time::Duration) {
    let until = std::time::Instant::now() + wait;
    while std::time::Instant::now() < until {
        if let Some(pid) = s.hub_pid().filter(|&p| Some(p) != old) {
            Scratch::kill(pid);
            panic!("the closing app started hub {pid} behind it");
        }
        std::thread::sleep(std::time::Duration::from_millis(50)); // sleep-ok: a hub that must not start gives no event to wait on
    }
}

/// The window closing while the app is still starting its first hub (the start waits for
/// `start.lock`, another starter's): the hub thread reads the close only once connected, but
/// asking it closed the starter, so when the lock goes no hub is spawned and the start ends.
/// Before, the hub was spawned once the lock went, and stayed after a window that had
/// stopped waiting.
#[test]
fn an_app_closing_during_its_first_start_starts_no_hub() {
    use faustian_app::hub::{FromHub, ToHub};
    use std::time::Duration;

    let s = Scratch::new();
    let lock = hold_start_lock(&s);
    let t = hub_thread(&s);
    // The start is on its way: it waits for the lock (nothing comes from the thread yet).
    assert!(t.recv_timeout(Duration::from_millis(500)).is_none());
    t.ask(ToHub::Close);
    drop(lock);
    let said = t
        .recv_timeout(Duration::from_secs(30))
        .expect("the start ends");
    assert!(
        matches!(&said, FromHub::Failed { why, .. } if why.contains("closing")),
        "{said:?}"
    );
    no_hub_comes(&s, None, Duration::from_secs(3));
}

/// The app closing while its connection redials a crashed hub starts no hub behind it. The
/// redial waits for `start.lock` (another starter's, held here); the window asks the hub thread
/// to close, and the lock goes meanwhile. The starter is closed first, so the redial spawns
/// nothing; before, it spawned a hub that stayed after the app. `hub.stop` is asked on the
/// app's own connection, which has no hub now: the close dials nothing more, so it does not
/// hang on the socket in the hub's place that never answers (5 s, the welcome's time).
#[cfg(unix)]
#[test]
fn an_app_closing_while_it_redials_starts_no_hub_behind_it() {
    use faustian_app::hub::{FromHub, ToHub};
    use faustian_link::discover::Address;
    use std::time::{Duration, Instant};

    let s = Scratch::new();
    let t = hub_thread(&s);
    let next = |what: &str| {
        t.recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|| panic!("the hub thread said nothing; waited for {what}"))
    };
    let ready = next("ready");
    assert!(matches!(ready, FromHub::Ready { .. }), "{ready:?}");
    let old = s.hub_pid().expect("a hub runs");

    let lock = hold_start_lock(&s);
    assert!(Scratch::kill(old), "the hub is killed");
    loop {
        match next("the link lost") {
            FromHub::Lost { .. } => break,
            FromHub::Back { .. } => panic!("back before the lock went"),
            _ => {}
        }
    }
    // The redial's first look (after up to 300 ms) is over; it waits for the lock now.
    std::thread::sleep(Duration::from_secs(1)); // sleep-ok: the redial's wait for the lock gives no event
    // A socket in the hub's place that takes connections and never answers.
    let Address::Socket(path) = faustian_hub_life::Root::new(s.home()).address() else {
        panic!("a socket on Unix")
    };
    let _ = std::fs::remove_file(&path);
    let silent = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let asked = Instant::now();
    t.ask(ToHub::Close);
    std::thread::sleep(Duration::from_millis(300)); // sleep-ok: the close is under way by then, the redial still waiting for the lock
    drop(lock);
    loop {
        if let FromHub::Closed(_) = next("closed") {
            break;
        }
    }
    assert!(
        asked.elapsed() < Duration::from_secs(5),
        "the close waited on the silent socket: {:?}",
        asked.elapsed()
    );
    drop(silent);
    no_hub_comes(&s, Some(old), Duration::from_secs(3));
}

/// A team chat's MCP server is this executable with `mcp` (the hub runs from it and gives it
/// as itself), and so is an outside MCP client's (`R/bin/faustian-mcp`: `mcp --home R`). Nothing
/// else of the app runs there: stdout carries the protocol's answers only (no window waits for
/// a close). Without a team token it is an outside client's: with no client token it says how
/// to connect; `--home` with no folder says so on stderr and exits 2 at once.
#[test]
fn the_apps_mcp_is_the_team_server_and_nothing_else() {
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    let s = Scratch::new();
    let app = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_faustian-app"));
        c.arg("mcp")
            .env("HOME", s.dir.path())
            .env("USERPROFILE", s.dir.path())
            .env("FAUSTIAN_HOME", s.dir.path().join("root"))
            .env_remove("FAUSTIAN_TEAM_ADDRESS")
            .env_remove("FAUSTIAN_MCP_TOKEN")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    };
    let out = app()
        .arg("--home")
        .env_remove("FAUSTIAN_TEAM_TOKEN")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("--home needs a folder"),
        "{out:?}"
    );

    let mut child = app()
        .arg("--home")
        .arg(s.dir.path().join("root"))
        .env_remove("FAUSTIAN_TEAM_TOKEN")
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-06-18"}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"list_chats","arguments":{{}}}}}}"#
        )
        .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let lines: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("not the protocol: {l:?} {e}")))
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(
        lines[1]["result"]["content"][0]["text"],
        faustiand::mcp::OUTSIDE_NOT_CONNECTED,
        "{lines:?}"
    );

    let mut child = app().env("FAUSTIAN_TEAM_TOKEN", "t").spawn().unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-06-18"}}}}"#
        )
        .unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let lines: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("not the protocol: {l:?} {e}")))
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(
        lines[0]["result"]["serverInfo"]["name"], "faustian",
        "{lines:?}"
    );
    let tools: Vec<&str> = lines[1]["result"]["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["name"].as_str())
        .collect();
    // The team server's own tools (faustiand's), the first four always among them; with no
    // hub to say the user lets agents use one (its op's `agentsIf`: create_project, the
    // browser's, running jobs), not that one (v2's server).
    let team: Vec<String> = faustiand::mcp::tools()
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str().map(str::to_string))
        .filter(|t| {
            faustian_proto::OPS
                .iter()
                .find(|o| o.tool == Some(t.as_str()))
                .is_none_or(|o| o.agents_if.is_none())
        })
        .collect();
    assert_eq!(tools, team, "{lines:?}");
    assert!(!tools.contains(&"create_project"), "{tools:?}");
    assert_eq!(
        tools[..4],
        ["list_chats", "read_chat", "send_message", "start_agent"],
        "{lines:?}"
    );
}

/// A build as shipped (no TEST ONLY feature of faustiand) gives no window's key, whatever
/// `FAUSTIAN_TEST_GENUINE` says: its hub, told this test's process is the app, does not take a
/// `ui` of it as the proven window, and the variable's name is nowhere in its executable (the
/// test verifiers' code, `verify::Fixed`'s and `verify::SameExe`'s choice, is not built in). A
/// step of `faustian-app.yml` runs it on the app `cargo build` made (FAUSTIAN_SHIPPED_APP); with
/// faustiand's `test-verifier` on, it fails.
#[test]
#[ignore = "runs on the app as built for shipping (FAUSTIAN_SHIPPED_APP), a step of faustian-app.yml"]
fn a_shipped_hub_gives_no_key_whatever_faustian_test_genuine_says() {
    let exe = std::path::PathBuf::from(
        std::env::var_os("FAUSTIAN_SHIPPED_APP").expect("FAUSTIAN_SHIPPED_APP names the app"),
    );
    let bytes = std::fs::read(&exe).unwrap();
    assert!(
        !bytes
            .windows(b"FAUSTIAN_TEST_GENUINE".len())
            .any(|w| w == b"FAUSTIAN_TEST_GENUINE"),
        "the shipped app has FAUSTIAN_TEST_GENUINE in it: {}",
        exe.display()
    );
    let s = Scratch::new();
    let me = std::process::id().to_string();
    let mut hub = s.program_child(&exe, &["--hubd"], &[("FAUSTIAN_TEST_GENUINE", &me)]);
    s.hub_ready(std::time::Duration::from_secs(30));
    let proven = s.proven_ui_with(None);
    // The hub is this test's child: ended and reaped here, not left to the root's drop.
    let _ = hub.kill();
    let _ = hub.wait();
    assert!(
        !proven,
        "the shipped hub took a ui of this test's process as the app"
    );
}

/// A signed hub (plan/19-pencere-kaniti-tr.md §2): on Linux the app installed where only root
/// can write (as a package puts it), on Windows the app signed with Authenticode, on macOS the
/// app signed with the hardened runtime. The app that starts it is still its proven window by
/// the pipe: the hub keeps the piped key, as the process that started it is that app. Started
/// by another program with a key of its own (or, on Linux, by the app with `LD_PRELOAD` in its
/// environment), it keeps no key and has no proven window. A step of `faustian-app.yml`
/// installs (Linux, `sudo install`) or signs (Windows, with a throwaway certificate of that run;
/// macOS, with a throwaway identity in a keychain of that run) the build and names it in
/// FAUSTIAN_INSTALLED_APP.
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
#[test]
#[ignore = "needs the app installed as signed (FAUSTIAN_INSTALLED_APP), a step of faustian-app.yml"]
fn a_signed_hub_takes_the_piped_key_only_from_the_app_that_started_it() {
    let exe = std::path::PathBuf::from(
        std::env::var_os("FAUSTIAN_INSTALLED_APP").expect("FAUSTIAN_INSTALLED_APP names the app"),
    );
    // First, the hub's own word on that install: signed, or why not (on Linux, which folder and
    // mode).
    #[cfg(target_os = "linux")]
    let signed = faustian_hub_wire::verify::linux::Installed { exe: exe.clone() }.signed();
    #[cfg(windows)]
    let signed = faustian_hub_wire::verify::authenticode::Signed::of(&exe).map(|_| ());
    #[cfg(target_os = "macos")]
    let signed = faustian_hub_wire::verify::codesign::Identity::of_path(&exe).map(|_| ());
    assert_eq!(
        signed,
        Ok(()),
        "the hub of {} does not count itself signed",
        exe.display()
    );
    // The app, with a clean loader environment (cargo gives a test LD_LIBRARY_PATH).
    let run = |s: &Scratch, env: &[(&str, &str)]| {
        let out = s
            .program(&exe, &["--hub-check"], &[])
            .env_remove("LD_LIBRARY_PATH")
            .env_remove("LD_PRELOAD")
            .envs(env.iter().copied())
            .output()
            .unwrap();
        let ev = events(&out);
        assert!(
            out.status.success() && ev.first().is_some_and(|e| e["event"] == "hub_ready"),
            "{ev:?} stderr {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let hub = s.hub_pid().expect("the hub runs");
        #[cfg(target_os = "linux")]
        {
            let cmd = std::fs::read_link(format!("/proc/{hub}/exe")).unwrap();
            assert_eq!(cmd, exe, "the hub runs from the install");
        }
        #[cfg(windows)]
        {
            let same = faustian_hub_wire::verify::authenticode::Signed::of(&exe)
                .and_then(|signed| signed.genuine(hub));
            assert_eq!(same, Ok(()), "the hub runs the signed file");
        }
        #[cfg(target_os = "macos")]
        {
            use faustian_hub_wire::verify::{Peer, codesign::Identity};
            let same = Identity::of_path(&exe).and_then(|id| id.genuine(&Peer::pid(hub)));
            assert_eq!(same, Ok(()), "the hub runs signed as the app");
        }
        ev[0]["provenUi"].clone()
    };
    let s = Scratch::new();
    assert_eq!(
        run(&s, &[]),
        true,
        "the app that started a signed hub is its proven window"
    );
    #[cfg(target_os = "linux")]
    {
        let s = Scratch::new();
        assert_eq!(
            run(&s, &[("LD_PRELOAD", "")]),
            false,
            "an app with LD_PRELOAD set is not taken as the app"
        );
    }

    // Another program (this test) starts the hub with a key of its own: kept by no one.
    let s = Scratch::new();
    let key = faustian_link::auth::UiKey::new().unwrap();
    let mut hub = s
        .program(&exe, &["--hubd", "--ui-key-stdin"], &[])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let mut stdin = hub.stdin.take().expect("the hub's stdin");
        stdin.write_all(key.to_line().as_bytes()).unwrap();
    }
    s.hub_ready(std::time::Duration::from_secs(30));
    let proven = s.proven_ui_with(Some(key));
    let _ = hub.kill();
    let _ = hub.wait();
    assert!(
        !proven,
        "a signed hub kept a key from a program that is not the app"
    );
}
