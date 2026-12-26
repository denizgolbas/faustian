//! HUB-12 acceptance: `faustian hub status --json` shows the hub's state.
//! Runs the built `faustian` stand-in against a temp data root (`--home`), never the real one.

use faustian_hub_life::{Begin, Hub, HubInfo, HubState, Root, SystemClock, hub_json};
use serde_json::Value;
use std::process::Command;

fn status(root: &Root, extra: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_faustian"))
        .args(["hub", "status", "--home"])
        .arg(root.path())
        .args(extra)
        .env_remove("FAUSTIAN_HOME")
        // (A home of the test's own: nothing of who runs it is looked at.)
        .env("HOME", root.path())
        .env("USERPROFILE", root.path())
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

fn json(root: &Root) -> (i32, Value) {
    let (code, out) = status(root, &["--json"]);
    (code, serde_json::from_str(out.trim()).unwrap())
}

fn info() -> HubInfo {
    HubInfo {
        version: "3.0.0-test".into(),
        build: "hub-life-test".into(),
    }
}

#[test]
fn not_running_exits_3_with_a_stopped_document() {
    let dir = tempfile::tempdir().unwrap();
    let root = Root::new(dir.path().join("R"));
    let (code, v) = json(&root);
    assert_eq!(code, 3);
    assert_eq!(v["v"], 1);
    assert_eq!(v["type"], "hub.status");
    assert_eq!(v["ok"], true);
    assert_eq!(v["running"], false);
    assert_eq!(v["state"], "stopped");
    assert_eq!(v["stale"], false);
    assert_eq!(v["pid"], Value::Null);
    assert_eq!(v["root"], root.path().display().to_string());
    assert!(!root.path().exists(), "status creates nothing");
}

#[test]
fn shows_each_state_of_a_running_hub() {
    let dir = tempfile::tempdir().unwrap();
    let root = Root::new(dir.path().join("R"));
    let Begin::Owner(mut hub) = Hub::begin(&root, &info(), &SystemClock).unwrap() else {
        panic!("fresh root must be ours");
    };

    let (code, v) = json(&root);
    assert_eq!(
        (code, v["running"].clone(), v["state"].clone()),
        (0, true.into(), "starting".into())
    );

    hub.set_ports(Some(47322), None).unwrap();
    hub.ready().unwrap();
    let (code, v) = json(&root);
    assert_eq!(code, 0);
    assert_eq!(v["state"], "ready");
    assert_eq!(v["pid"], std::process::id());
    assert_eq!(v["protocol"], 4);
    assert_eq!(v["version"], "3.0.0-test");
    assert_eq!(v["build"], "hub-life-test");
    assert_eq!(v["httpPort"], 47322);
    assert_eq!(v["mcpPort"], Value::Null);
    assert_eq!(v["socket"], hub.json().socket);
    assert!(v["uptimeMs"].is_u64());
    assert_eq!(v["crashes"], serde_json::json!([]));

    hub.set_state(HubState::Draining).unwrap();
    let (code, v) = json(&root);
    assert_eq!((code, v["state"].clone()), (0, "draining".into()));

    hub.stop().unwrap();
    let (code, v) = json(&root);
    assert_eq!(code, 3, "a stopping hub takes no new work");
    assert_eq!(v["running"], false);
    // This test process (the hub's pid) is still alive, so it reads as stopping, not stopped.
    assert_eq!(v["state"], "stopping");
    assert_eq!(v["stale"], false);
}

#[test]
fn status_does_not_take_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let root = Root::new(dir.path().join("R"));
    let Begin::Owner(hub) = Hub::begin(&root, &info(), &SystemClock).unwrap() else {
        panic!();
    };
    let before = std::fs::read(root.hub_json()).unwrap();
    for _ in 0..5 {
        assert_eq!(json(&root).0, 0);
    }
    assert_eq!(std::fs::read(root.hub_json()).unwrap(), before, "read only");
    hub.stop().unwrap();
    // It never reached `ready`: a failed start, not a clean stop.
    assert_eq!(
        hub_json::read(&root.hub_json()).unwrap().unwrap().state,
        HubState::Failed
    );
    let (code, v) = json(&root);
    assert_eq!((code, v["running"].clone()), (3, false.into()));
    assert_eq!(
        (v["state"].clone(), v["stale"].clone()),
        ("failed".into(), false.into())
    );
}

/// A probe that took the lock would create `faustiand.lock` (or find it free and hold it): here
/// there is a live hub's `hub.json` but no lock file, and status must leave it that way.
#[test]
fn status_never_creates_or_takes_the_lock_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = Root::new(dir.path().join("R"));
    faustian_hub_life::paths::ensure_private_dir(&root.run_dir()).unwrap();
    let me = std::process::id();
    hub_json::write(
        &root.hub_json(),
        &faustian_hub_life::HubJson {
            v: 1,
            pid: me,
            pid_start: faustian_hub_life::liveness::process_start(me),
            version: "3.0.0-test".into(),
            build: "hub-life-test".into(),
            protocol: 4,
            socket: root.address_text(),
            http_port: None,
            mcp_port: None,
            started: 1,
            state: HubState::Ready,
            crashes: vec![],
        },
    )
    .unwrap();
    let (code, v) = json(&root);
    assert_eq!((code, v["state"].clone()), (0, "ready".into()));
    assert!(!root.lock_file().exists(), "status created the lock file");
    let names: Vec<_> = std::fs::read_dir(root.run_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, ["hub.json"]);
}

#[test]
fn text_form_and_usage() {
    let dir = tempfile::tempdir().unwrap();
    let root = Root::new(dir.path().join("R"));
    let (code, out) = status(&root, &[]);
    assert_eq!(code, 3);
    assert!(out.starts_with("Faustian's hub is not running."), "{out}");

    let bad = Command::new(env!("CARGO_BIN_EXE_faustian"))
        .args(["hub", "nope"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}
