//! The role the CLI says to the hub at its data root's address, chosen before it connects
//! (`ctx::local_role`, plan/19): `cli` to faustiand, which writes `hub.json`; `client` to v2's
//! hub, which writes none and takes any other role for a window. The v2 hub here is the fake
//! hub greeting as v2's does (`Script::v2`); faustiand is the real one, this test binary started
//! as the hub by faustian-hub-client's starter, in a home of its own.

use faustian_fakehub::{FakeHub, Script};
use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::{HubJson, HubState, Root, hub_json, liveness};
use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

/// Set for the copy of this binary that runs as faustiand (see [`faustiand_for_the_test`]).
const HUB_ROLE: &str = "FA_CLI_V2_ROLE_HUB";

/// v2's hub with a window open and no chats.
const V2_HUB: &str = r#"
{"call": {"op": "hub.status"}, "result": {"ok": true, "data": {"protocol": 3, "windows": [{"id": "0a1b2c3d", "label": "One", "chats": 0}], "phone": false}}}
{"call": {"op": "chats.list"}, "result": {"ok": true, "data": {"chats": []}}}
"#;

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    let dir = tempfile::Builder::new()
        .prefix("fv")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    let dir = tempfile::tempdir().unwrap();
    dir
}

/// The CLI against the hub of `root` (its own address: no `FAUSTIAN_SOCKET`), in a home of its own.
fn faustian(root: &Root, home: &Path, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_faustian"));
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("FAUSTIAN_") {
            c.env_remove(k);
        }
    }
    c.args(args)
        .env("FAUSTIAN_HOME", root.path())
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("NO_COLOR", "1")
        .output()
        .unwrap()
}

/// v2's hub at `root`'s address.
fn v2_hub(root: &Root) -> FakeHub {
    let address = root.address_text();
    if let Some(dir) = Path::new(&address).parent().filter(|_| cfg!(unix)) {
        std::fs::create_dir_all(dir).unwrap();
    }
    FakeHub::start(Script::parse(V2_HUB).unwrap().v2(), address).unwrap()
}

#[test]
fn v2s_hub_writes_no_hub_json_and_the_cli_says_client() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("R"));
    let hub = v2_hub(&root);
    let out = faustian(&root, dir.path(), &["status", "--json"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["running"], true, "{doc}");
    assert_eq!(doc["windows"][0]["label"], "One", "{doc}");
    let hellos = hub.hellos();
    assert_eq!(
        hellos
            .iter()
            .map(|h| (h["role"].clone(), h["client"]["name"].clone()))
            .collect::<Vec<_>>(),
        [(json!("client"), json!("faustian-cli"))],
        "one connection, as a client: v2's hub never takes it for a window"
    );
}

/// A `hub.json` an earlier faustiand left, while v2's hub runs at the address: not faustiand's,
/// so the CLI says `client`. Left by a faustiand that is gone (the file names a process that
/// is not the one that wrote it), or by one whose socket was another address (its process
/// alive: this test's own).
#[test]
fn an_earlier_faustiands_hub_json_does_not_make_the_cli_say_cli() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("R"));
    let hub = v2_hub(&root);
    let pid = std::process::id();
    let start = liveness::process_start(pid);
    let left = |pid_start: Option<u64>, socket: String| HubJson {
        v: hub_json::VERSION,
        pid,
        pid_start,
        version: "3.0.0".into(),
        build: "dev".into(),
        protocol: faustian_proto::PROTOCOL,
        socket,
        http_port: None,
        mcp_port: None,
        started: 1,
        state: HubState::Ready,
        crashes: Vec::new(),
    };
    let elsewhere = dir.path().join("other").join("hub.sock");
    for (why, file) in [
        (
            "its process is gone (a pid used again)",
            left(
                start.map(|s| s.wrapping_add(1)).or(Some(1)),
                root.address_text(),
            ),
        ),
        (
            "its socket was another address",
            left(start, elsewhere.display().to_string()),
        ),
    ] {
        std::fs::create_dir_all(root.hub_json().parent().unwrap()).unwrap();
        hub_json::write(&root.hub_json(), &file).unwrap();
        let out = faustian(&root, dir.path(), &["chats", "--json"]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{why}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let hellos = hub.hellos();
        assert_eq!(
            hellos.last().unwrap()["role"],
            "client",
            "{why}: {hellos:?}"
        );
    }
}

/// faustiand, as before: the CLI says `cli` (faustiand's `hub.metrics` keeps the role of a
/// connection that closed).
#[test]
fn faustiand_still_hears_cli() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("R"));
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let mut o = HubOpts::new(root.clone(), "v2-role-test").may_start(true);
    o.starter.program = Some(
        HubProgram::new(std::env::current_exe().unwrap())
            .own_home()
            .env(HUB_ROLE, "1")
            .arg("faustiand_for_the_test")
            .arg("--exact")
            .arg("--nocapture"),
    );
    let test = rt
        .block_on(HubClient::connect(o))
        .expect("faustiand started");
    let pid = hub_json::read(&root.hub_json())
        .unwrap()
        .expect("faustiand wrote hub.json")
        .pid;

    // No window: not running (exit 3), but the CLI connected and asked.
    let out = faustian(&root, dir.path(), &["status", "--json"]);
    assert_eq!(
        out.status.code(),
        Some(3),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let cli = rt.block_on(async {
        let mut check = tokio::time::interval(Duration::from_millis(20));
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let m = test.call_raw("hub.metrics", json!({})).await.unwrap();
                let closed = m["closed"].as_array().cloned().unwrap_or_default();
                if let Some(c) = closed.into_iter().find(|c| c["name"] == "faustian-cli") {
                    return c;
                }
                check.tick().await;
            }
        })
        .await
        .expect("the CLI's connection closed within 10 s")
    });
    assert_eq!(cli["role"], "cli", "{cli}");

    rt.block_on(async {
        test.call_raw("hub.stop", json!({})).await.unwrap();
        test.close().await;
        let mut check = tokio::time::interval(Duration::from_millis(50));
        tokio::time::timeout(Duration::from_secs(10), async {
            while liveness::pid_alive(pid) {
                check.tick().await;
            }
        })
        .await
        .expect("faustiand ends within 10 s");
    });
}

/// Not a test of its own: the copy of this binary that [`faustiand_still_hears_cli`] starts as
/// the hub runs faustiand here (in the home the starter gave it). Run as a test, it does nothing.
#[test]
fn faustiand_for_the_test() {
    if std::env::var_os(HUB_ROLE).is_none() {
        return;
    }
    let root = Root::from_env().expect("the starter gives the hub its root");
    let opts = faustiand::daemon::Opts {
        // Ends on its own soon after its last client, should the test fail before `hub.stop`.
        idle: Duration::from_secs(5),
    };
    std::process::exit(faustiand::daemon::run(&root, &opts));
}
