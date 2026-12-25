//! The app's hub connection without a window (`--hub-check`), on every OS: the app starts the
//! real hub from its own executable (`faustian-app --hubd`, faustiand), connects and lists the
//! accounts; a second run finds the same hub; v2's `~/.faustian` is never a root.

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
        serde_json::json!([]),
        "a new root has no accounts"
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
