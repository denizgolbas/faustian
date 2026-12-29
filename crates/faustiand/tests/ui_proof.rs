//! The window's key end to end: the app's starter (`AppHub::opts_for`) starts this faustiand and
//! gives it the key on stdin; the app's own connection is then the proven window, and a `ui`
//! that only read the cookie (an agent with a shell can) is not. The key itself is in no file of
//! the data root, the hub's log included, and not on the hub's command line.

use faustian_hub_client::{AppHub, HubProgram};
use faustian_hub_life::Root;
use faustian_link::{ConnectOpts, Link};
use faustian_proto::Role;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

/// Kills the hub `hub.json` names when the test ends early (a panic).
struct KillOnDrop(Root);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if let Ok(Some(j)) = faustian_hub_life::hub_json::read(&self.0.hub_json())
            && faustian_hub_life::liveness::same_process(j.pid, j.pid_start)
        {
            #[cfg(unix)]
            let _ = std::process::Command::new("kill")
                .args(["-9", &j.pid.to_string()])
                .status();
            #[cfg(windows)]
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/PID", &j.pid.to_string()])
                .status();
        }
    }
}

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fa")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// Whether `id`'s row in `hub.metrics` says it is the proven window.
fn proven(metrics: &Value, id: &str) -> bool {
    let row = metrics["clients"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("{id} not in {metrics}"));
    row["provenUi"].as_bool().expect("provenUi")
}

/// Every file under `dir` whose bytes hold one of `needles`.
fn holding(dir: &Path, needles: &[Vec<u8>]) -> Vec<String> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                todo.push(p);
            } else if t.is_file()
                && let Ok(bytes) = std::fs::read(&p)
                && needles
                    .iter()
                    .any(|n| bytes.windows(n.len()).any(|w| w == &n[..]))
            {
                found.push(p.display().to_string());
            }
        }
    }
    found
}

/// What process `pid`'s descriptor 0 is open on (Linux: `/proc`; macOS: `lsof`).
#[cfg(unix)]
fn stdin_of(pid: u32) -> Option<String> {
    #[cfg(target_os = "linux")]
    return std::fs::read_link(format!("/proc/{pid}/fd/0"))
        .ok()
        .map(|p| p.display().to_string());
    #[cfg(not(target_os = "linux"))]
    {
        let out = std::process::Command::new("lsof")
            .args(["-a", "-p", &pid.to_string(), "-d", "0", "-Fn"])
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .find_map(|l| l.strip_prefix('n').map(str::to_string))
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_that_starts_the_hub_is_its_proven_window_and_its_key_is_written_nowhere() {
    let dir = scratch();
    let home = dir.path().join("h");
    let root = Root::new(&home);
    let _guard = KillOnDrop(Root::new(&home));

    let mut opts = AppHub::opts_for(Root::new(&home));
    opts.starter.program = Some(HubProgram::new(env!("CARGO_BIN_EXE_faustiand")).own_home());
    let key = opts
        .link
        .ui_key
        .clone()
        .expect("the app has a window's key");
    let app = AppHub::open_with(opts).await.expect("faustiand starts");
    let me = app.hub().welcome().client;
    let metrics = app.hub().call_raw("hub.metrics", json!({})).await.unwrap();
    assert!(
        proven(&metrics, &me),
        "the app that started the hub is not its proven window: {metrics}"
    );

    // What an agent can do with the cookie alone: connect as ui, with no key or a made-up one.
    let mut claim = ConnectOpts::local(root.data_root(), faustian_hub_client::app::APP_NAME);
    claim.role = Role::Ui;
    claim.timeout = Duration::from_secs(10);
    for made_up in [None, Some(faustian_link::auth::UiKey::new().unwrap())] {
        claim.ui_key = made_up.clone();
        let l = Link::connect(claim.clone()).await.unwrap();
        let metrics = l.call_raw("hub.metrics", json!({}), None).await.unwrap();
        assert!(
            !proven(&metrics, &l.hub().client),
            "a ui with the cookie and {} is the proven window",
            if made_up.is_some() {
                "a made-up key"
            } else {
                "no key"
            }
        );
        l.close().await;
    }
    // Even with the key itself, a second window does not take the app's place.
    claim.ui_key = Some(key.clone());
    let second = Link::connect(claim).await.unwrap();
    let metrics = second
        .call_raw("hub.metrics", json!({}), None)
        .await
        .unwrap();
    assert!(!proven(&metrics, &second.hub().client));
    assert!(proven(&metrics, &me), "the app lost its place: {metrics}");
    second.close().await;

    // The key is in no file: not as its bytes, nor as the hex line the hub read.
    let line = key.to_line();
    let hex = line.trim_end().as_bytes().to_vec();
    let needles = vec![key.bytes().to_vec(), hex.clone(), hex.to_ascii_uppercase()];
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("a running hub has hub.json")
        .pid;
    let files = holding(&home, &needles);
    assert!(files.is_empty(), "the window's key is in {files:?}");
    // Nor on the hub's command line: only the argument that says it comes on stdin.
    #[cfg(unix)]
    {
        let ps = std::process::Command::new("ps")
            .args(["-o", "command=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        let command = String::from_utf8_lossy(&ps.stdout);
        assert!(
            command.contains(faustian_hub_client::start::UI_KEY_STDIN_ARG),
            "the hub was not told to read the key"
        );
        assert!(
            !command.contains(line.trim_end()),
            "the key is on the command line"
        );
    }
    // The pipe the key came on is closed in the hub: its stdin is the null device, so nothing
    // the hub starts (a terminal, an agent) can inherit that pipe.
    #[cfg(unix)]
    assert_eq!(
        stdin_of(pid).as_deref(),
        Some("/dev/null"),
        "the hub's stdin is still the key's pipe"
    );

    let bye = app.hub().call_raw("hub.stop", json!({})).await.unwrap();
    assert_eq!(bye["stopping"], true);
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let gone = tokio::time::timeout(Duration::from_secs(10), async {
        while faustian_hub_life::liveness::pid_alive(pid) {
            check.tick().await;
        }
    })
    .await;
    assert!(
        gone.is_ok(),
        "faustiand {pid} still runs 10 s after hub.stop"
    );
    // Stopped, the hub wrote its last lines: still no key in any file.
    let files = holding(&home, &needles);
    assert!(files.is_empty(), "the window's key is in {files:?}");
}

/// `--ui-key-stdin` with anything but the one key line on stdin: the hub does not start.
#[test]
fn a_hub_told_to_read_a_key_that_gets_none_does_not_start() {
    for given in ["", "not a key\n", &format!("{}\n", "AB".repeat(32))] {
        let dir = scratch();
        let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_faustiand"))
            .args(["--ui-key-stdin", "--home"])
            .arg(dir.path().join("h"))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        {
            use std::io::Write;
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(given.as_bytes()).unwrap();
        }
        let out = child.wait_with_output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{given:?}: {err}");
        assert!(err.contains("did not carry a key"), "{given:?}: {err}");
        assert!(
            !Root::new(dir.path().join("h")).hub_json().exists(),
            "{given:?}: the hub began"
        );
    }
}

/// A hub the app did not start (no key piped), with the test-only verifier taking this test as
/// the app: the test's ui connection is given a fresh key on its own connection and is the proven
/// window. The key is in no file of the data root (the log included) before and after the stop,
/// and not in what a cli connection gets from `hub.metrics`.
#[cfg(feature = "test-verifier")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_verified_window_is_given_a_key_that_is_written_nowhere() {
    use faustian_hub_client::{HubClient, HubOpts};
    let dir = scratch();
    let home = dir.path().join("h");
    let root = Root::new(&home);
    let _guard = KillOnDrop(Root::new(&home));
    // Started as the CLI would: no window's key on its stdin.
    let mut opts = HubOpts::new(Root::new(&home), "faustian-cli").may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_GENUINE", std::process::id().to_string()),
    );
    let cli = HubClient::connect(opts).await.expect("faustiand starts");

    let mut ui = ConnectOpts::local(root.data_root(), faustian_hub_client::app::APP_NAME);
    ui.role = Role::Ui;
    ui.timeout = Duration::from_secs(10);
    let mine = faustian_link::auth::UiKey::new().unwrap();
    let before = mine.bytes();
    ui.ui_key = Some(mine.clone());
    let l = Link::connect(ui).await.unwrap();
    let metrics = l.call_raw("hub.metrics", json!({}), None).await.unwrap();
    assert!(proven(&metrics, &l.hub().client), "not proven: {metrics}");
    assert_ne!(mine.bytes(), before, "no key was given");
    let line = mine.to_line();
    let hex = line.trim_end().to_string();
    let needles = vec![
        mine.bytes().to_vec(),
        hex.as_bytes().to_vec(),
        hex.to_ascii_uppercase().into_bytes(),
    ];
    assert!(
        !metrics.to_string().contains(&hex),
        "the key in hub.metrics"
    );
    let seen = cli.call_raw("hub.metrics", json!({})).await.unwrap();
    assert!(
        !seen.to_string().contains(&hex),
        "the key in another connection's answer"
    );
    let files = holding(&home, &needles);
    assert!(files.is_empty(), "the given key is in {files:?}");

    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("a running hub has hub.json")
        .pid;
    let bye = cli.call_raw("hub.stop", json!({})).await.unwrap();
    assert_eq!(bye["stopping"], true);
    l.close().await;
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let gone = tokio::time::timeout(Duration::from_secs(10), async {
        while faustian_hub_life::liveness::pid_alive(pid) {
            check.tick().await;
        }
    })
    .await;
    assert!(
        gone.is_ok(),
        "faustiand {pid} still runs 10 s after hub.stop"
    );
    let files = holding(&home, &needles);
    assert!(files.is_empty(), "the given key is in {files:?}");
}
