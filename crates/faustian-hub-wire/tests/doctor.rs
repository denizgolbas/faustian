//! HUB-39: `hub doctor` finds a stale lock, a wrong schema hash, a missing sidecar and a running v2
//! hub; and says nothing is wrong when nothing is.

#[path = "../../faustian-link/tests/support/nodehub.rs"]
mod nodehub;
mod support;

use faustian_hub_life::hub_json::{self, HubJson};
use faustian_hub_life::{Begin, Hub, HubLock, LockAttempt, Root, SystemClock};
use faustian_hub_wire::doctor::{DoctorOpts, Report, SIDECARS, Status, run};
use faustian_hub_wire::{NoOps, ServeOpts};
use faustian_link::discover;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use support::*;

/// A folder with both sidecars in it (empty programs: the doctor only looks).
fn sidecar_dir(base: &Path, names: &[&str]) -> PathBuf {
    let d = base.join("bin");
    std::fs::create_dir_all(&d).unwrap();
    for n in names {
        let p = d.join(format!("{n}{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&p, b"#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    d
}

fn opts(root: &Root, home: &Path, sidecars: PathBuf) -> DoctorOpts {
    let mut o = DoctorOpts::new(root.clone());
    o.home = Some(home.to_path_buf());
    o.sidecar_dirs = vec![sidecar_dir_or(sidecars)];
    o.timeout = Duration::from_secs(5);
    o
}

fn sidecar_dir_or(p: PathBuf) -> PathBuf {
    p
}

fn status(r: &Report, id: &str) -> Status {
    r.check(id)
        .unwrap_or_else(|| panic!("no {id} check"))
        .status
}

fn text(r: &Report, id: &str) -> String {
    r.check(id).unwrap().text.clone()
}

/// A pid that was a process a moment ago and is not any more.
fn dead_pid() -> u32 {
    let mut child = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/C", "exit 0"])
            .spawn()
    } else {
        std::process::Command::new("true").spawn()
    }
    .unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

/// `hub.json` as a hub that reached `ready` and was then killed leaves it.
fn write_hub_json(root: &Root, pid: u32, state: &str) {
    let j: HubJson = serde_json::from_value(json!({
        "v": 1, "pid": pid, "version": "3.0.0-test", "build": "test", "protocol": 4,
        "socket": root.address_text(), "pidStart": 12345, "httpPort": null, "mcpPort": null,
        "started": 1_798_000_000_000u64, "state": state, "crashes": []
    }))
    .unwrap();
    hub_json::write(&root.hub_json(), &j).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_killed_hub_leaves_a_stale_lock_the_doctor_finds() {
    let dir = scratch();
    let root = root_in(dir.path());
    let sc = sidecar_dir(dir.path(), SIDECARS);
    // The lock file exists (every hub made it) and nobody holds it.
    let LockAttempt::Acquired(l) = HubLock::try_acquire(&root).unwrap() else {
        panic!()
    };
    l.release();
    write_hub_json(&root, dead_pid(), "ready");
    // Unix: the dead hub's socket file is still there.
    #[cfg(unix)]
    {
        let discover::Address::Socket(p) = root.address() else {
            panic!()
        };
        drop(std::os::unix::net::UnixListener::bind(&p).unwrap());
        assert!(p.exists());
        // Dead once a connect is refused: a process another test spawns at that moment holds a
        // copy of the listener until its exec (Linux's posix_spawn), and a dial meanwhile is
        // queued on it, as if a hub answered. Once refused, no copy is left to answer.
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while std::os::unix::net::UnixStream::connect(&p).is_ok() {
            assert!(
                std::time::Instant::now() < deadline,
                "the socket still answers"
            );
            std::thread::sleep(Duration::from_millis(20)); // sleep-ok: another process's exec closes its copy; no event says so
        }
    }

    let r = run(&opts(&root, dir.path(), sc.clone())).await;
    assert_eq!(status(&r, "lock"), Status::Fail, "{}", r.text());
    assert!(text(&r, "lock").starts_with("stale lock"), "{}", r.text());
    assert!(!r.ok);
    #[cfg(unix)]
    {
        assert_eq!(status(&r, "socket"), Status::Warn, "{}", r.text());
        assert!(text(&r, "socket").contains("stale socket"), "{}", r.text());
    }
    assert!(root.lock_file().exists(), "the doctor removed nothing");
    assert!(root.hub_json().exists());

    // A hub that stopped cleanly is not stale.
    write_hub_json(&root, dead_pid(), "stopping");
    let r = run(&opts(&root, dir.path(), sc)).await;
    assert_eq!(status(&r, "lock"), Status::Ok, "{}", r.text());
}

/// The control: a running hub, its lock, its socket, its schema, both sidecars, no v2 hub.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_healthy_hub_passes_every_check() {
    let dir = scratch();
    let root = root_in(dir.path());
    let info = faustian_hub_life::HubInfo {
        version: "3.0.0-test".into(),
        build: "test".into(),
    };
    let Begin::Owner(mut life) = Hub::begin(&root, &info, &SystemClock).unwrap() else {
        panic!("not the owner")
    };
    // The hub asks for the cookie: the doctor answers like any local client.
    let cookie = faustian_link::auth::write_cookie(&root.data_root().cookie()).unwrap();
    let mut o = ServeOpts::new(hub_info());
    o.cookie = Some(cookie);
    let hub = TestHub::start(&root, o).await;
    life.ready().unwrap();

    let r = run(&opts(&root, dir.path(), sidecar_dir(dir.path(), SIDECARS))).await;
    for c in &r.checks {
        assert_eq!(c.status, Status::Ok, "{}", r.text());
    }
    assert!(r.ok);
    hub.stop();
    life.stop().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hub_from_another_build_has_a_wrong_schema_hash() {
    let dir = scratch();
    let root = root_in(dir.path());
    let mut o = ServeOpts::new(hub_info());
    let theirs = "0".repeat(64);
    o.schema = Some(theirs.clone());
    let hub = TestHub::start(&root, o).await;
    let r = run(&opts(&root, dir.path(), sidecar_dir(dir.path(), SIDECARS))).await;
    let c = r.check("schema").unwrap();
    assert_eq!(c.status, Status::Warn, "{}", r.text());
    assert!(c.text.starts_with("wrong schema hash"), "{}", c.text);
    assert_eq!(c.detail.as_ref().unwrap()["hub"], theirs);
    assert_eq!(
        c.detail.as_ref().unwrap()["ours"],
        faustian_proto::SCHEMA_HASH
    );
    hub.stop();
}

#[tokio::test]
async fn a_missing_sidecar_fails() {
    let dir = scratch();
    let root = root_in(dir.path());
    let only_mcp = sidecar_dir(dir.path(), &["faustian-mcp"]);
    let r = run(&opts(&root, dir.path(), only_mcp.clone())).await;
    let c = r.check("sidecars").unwrap();
    assert_eq!(c.status, Status::Fail, "{}", r.text());
    assert!(
        c.text.contains("missing sidecar: faustian-term"),
        "{}",
        c.text
    );
    assert!(!r.ok);

    // A file that is not a program does not count (Unix: no exec bit).
    #[cfg(unix)]
    {
        let p = only_mcp.join("faustian-term");
        std::fs::write(&p, b"").unwrap();
        let r = run(&opts(&root, dir.path(), only_mcp.clone())).await;
        assert_eq!(status(&r, "sidecars"), Status::Fail);
    }
    let r = run(&opts(&root, dir.path(), sidecar_dir(dir.path(), SIDECARS))).await;
    assert_eq!(status(&r, "sidecars"), Status::Ok, "{}", r.text());
}

/// A v2 hub at v2's address under the home (here a stand-in on this crate's server, speaking
/// protocol 3 with a v2 welcome), and v2's real Node hub when `FAUSTIAN_V2` is set.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_running_v2_hub_is_found() {
    let home = scratch();
    let root = root_in(home.path());
    let sc = sidecar_dir(home.path(), SIDECARS);
    let r = run(&opts(&root, home.path(), sc.clone())).await;
    assert_eq!(status(&r, "v2-hub"), Status::Ok, "{}", r.text());

    let v2 = discover::v2_address(home.path());
    if let discover::Address::Socket(p) = &v2 {
        faustian_hub_life::paths::ensure_private_dir(p.parent().unwrap()).unwrap();
    }
    let mut o = ServeOpts::new(hub_info());
    o.protocol = 3;
    o.schema = None;
    o.window = Some("w1".into());
    let fake = TestHub::start_at(v2, o, Arc::new(NoOps)).await;
    let r = run(&opts(&root, home.path(), sc)).await;
    let c = r.check("v2-hub").unwrap();
    assert_eq!(c.status, Status::Info, "{}", r.text());
    assert!(c.text.starts_with("a v2 hub is running"), "{}", c.text);
    assert_eq!(c.detail.as_ref().unwrap()["protocol"], 3);
    fake.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn v2s_own_node_hub_is_found() {
    let Some(ext) = nodehub::v2_extension() else {
        return;
    };
    let home = nodehub::scratch_home();
    let root = root_in(home.path());
    let mut node = nodehub::NodeHub::start(&ext, home.path()).await;
    let r = run(&opts(
        &root,
        home.path(),
        sidecar_dir(home.path(), SIDECARS),
    ))
    .await;
    let c = r.check("v2-hub").unwrap();
    assert_eq!(c.status, Status::Info, "{}", r.text());
    assert!(c.text.starts_with("a v2 hub is running"), "{}", c.text);
    node.kill().await;
}

/// The stand-in command: JSON, exit 1 on a failure, nothing written.
#[tokio::test]
async fn the_command_prints_json_and_exits_1_on_a_failure() {
    let dir = scratch();
    let root = root_in(dir.path());
    let LockAttempt::Acquired(l) = HubLock::try_acquire(&root).unwrap() else {
        panic!()
    };
    l.release();
    write_hub_json(&root, dead_pid(), "ready");
    let sc = sidecar_dir(dir.path(), SIDECARS);
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_faustian-hub-doctor"))
        .arg("--json")
        .arg("--home")
        .arg(root.path())
        .arg("--v2-home")
        .arg(dir.path())
        .arg("--sidecars")
        .arg(&sc)
        .env_remove("FAUSTIAN_HOME")
        // (A home of the test's own: nothing of who runs it is looked at.)
        .env("HOME", dir.path())
        .env("USERPROFILE", dir.path())
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["type"], "hub.doctor");
    assert_eq!(v["ok"], false);
    let lock = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "lock")
        .unwrap();
    assert_eq!(lock["status"], "fail");

    let usage = std::process::Command::new(env!("CARGO_BIN_EXE_faustian-hub-doctor"))
        .arg("--nope")
        .output()
        .unwrap();
    assert_eq!(usage.status.code(), Some(2));
}
