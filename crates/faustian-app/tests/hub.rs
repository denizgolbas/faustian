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
    }

    let again = s.app(&["--hub-check"]);
    assert!(again.status.success());
    assert_eq!(s.hub_pid(), Some(pid), "a second run uses the running hub");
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
