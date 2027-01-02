//! `hub.status`'s `windows` (rfmv8x, HUB-35): v2's field, which v2's CLI reads to tell whether
//! Faustian runs (no window: not running). One row per app connection (role `ui`) open now, the
//! proven window marked; the CLI, outside clients and agents are not windows. `phone` is null: v3
//! has no phone access yet. `headless`: started with `--headless`, when the CLI takes a hub with
//! no window as running.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_proto::Role;
use serde_json::{Value, json};
use std::time::Duration;

fn scratch() -> guard::Scratch {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    let dir = tempfile::Builder::new()
        .prefix("fs")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    let dir = tempfile::tempdir().unwrap();
    guard::Scratch::new(dir)
}

fn opts(root: &Root, name: &str, role: Role) -> HubOpts {
    opts_with(root, name, role, &[])
}

fn opts_with(root: &Root, name: &str, role: Role, args: &[&str]) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), name).may_start(true);
    o.link.role = role;
    let mut program = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"));
    for a in args {
        program = program.arg(*a);
    }
    o.starter.program = Some(program);
    o
}

/// Stops the hub `c` reached and waits for its process to end.
async fn stop(root: &Root, clients: Vec<HubClient>) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    clients[0].call_raw("hub.stop", json!({})).await.unwrap();
    for c in clients {
        c.close().await;
    }
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}

async fn status(c: &HubClient) -> Value {
    c.call_raw("hub.status", json!({})).await.unwrap()
}

/// `hub.status` once `done` holds of it; the hub drops a closed connection on its own time.
async fn status_when(c: &HubClient, done: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(20));
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let st = status(c).await;
            if done(&st) {
                return st;
            }
            check.tick().await;
        }
    })
    .await
    .expect("hub.status got there within 10 s")
}

#[tokio::test(flavor = "multi_thread")]
async fn windows_are_the_apps_connections_with_the_proven_one_marked() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let mut first = opts(&root, "faustian-cli", Role::Cli);
    let key = window::key_for(&mut first);
    let cli = HubClient::connect(first).await.unwrap();
    let _client = HubClient::connect(opts(&root, "script", Role::Client))
        .await
        .unwrap();

    // The CLI and an outside client: no window.
    let st = status(&cli).await;
    assert_eq!(st["windows"], json!([]), "{st}");
    assert_eq!(
        st.get("phone"),
        Some(&Value::Null),
        "no phone access in v3 yet: {st}"
    );
    assert_eq!(
        st["headless"], false,
        "started by the CLI, not --headless: {st}"
    );

    // The window the hub was started for: the proven one.
    let app = HubClient::connect(window::window(opts(&root, "faustian-app", Role::Ui), &key))
        .await
        .unwrap();
    // The hub reads a window's proof after its welcome: the window's own first answer says it
    // was read (one connection's messages are read in order).
    status(&app).await;
    let st = status(&cli).await;
    let ws = st["windows"].as_array().expect("windows").clone();
    assert_eq!(ws.len(), 1, "{st}");
    assert_eq!(ws[0]["label"], "faustian-app", "{st}");
    assert_eq!(ws[0]["proven"], true, "{st}");
    assert_eq!(
        ws[0]["chats"], st["chats"],
        "every window shows every chat: {st}"
    );
    let id = ws[0]["id"].as_str().expect("id");
    assert!(
        id.starts_with('c') && id[1..].parse::<u64>().is_ok(),
        "the connection's welcome.client: {st}"
    );

    // A second app connection (it read the cookie, it did not start the hub): a window, not
    // the proven one, after the first.
    let other = HubClient::connect(opts(&root, "second-window", Role::Ui))
        .await
        .unwrap();
    status(&other).await;
    let st = status(&cli).await;
    let labels: Vec<(&str, bool)> = st["windows"]
        .as_array()
        .expect("windows")
        .iter()
        .map(|w| (w["label"].as_str().unwrap(), w["proven"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        labels,
        [("faustian-app", true), ("second-window", false)],
        "{st}"
    );

    // Gone when it closes.
    other.close().await;
    drop(other);
    let st = status_when(&cli, |st| {
        st["windows"].as_array().is_some_and(|w| w.len() == 1)
    })
    .await;
    assert_eq!(st["windows"][0]["label"], "faustian-app", "{st}");

    stop(&root, vec![cli, app]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_headless_hub_says_so_with_no_window() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let cli = HubClient::connect(opts_with(&root, "faustian-cli", Role::Cli, &["--headless"]))
        .await
        .unwrap();
    let st = status(&cli).await;
    assert_eq!(st["headless"], true, "{st}");
    assert_eq!(st["windows"], json!([]), "{st}");
    stop(&root, vec![cli]).await;
}
