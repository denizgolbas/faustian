//! A hub that is stopping (`hub.stop`, its idle time, a signal) takes no new connection from the
//! moment it decides to, and its `hub.json` says `stopping` then: `hub.stop` is answered only
//! after that. A client that comes after the answer finds no hub, and one that may start it
//! reaches the next hub in a bounded time, not the one on its way out (which it would lose at
//! once). Seen on Windows, where the hub took ~200 ms to end: an app opened again right after
//! its window closed got the old hub's welcome, lost it 50 ms later and never found another.

mod guard;

use faustian_hub_client::{ConnectError, HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::hub_json::{self, HubState};
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fp")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root, may_start: bool) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(may_start);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

fn pid(root: &Root) -> u32 {
    hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid
}

/// Waits (up to 10 s) for `pid` to end.
async fn ends(pid: u32) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the process ends within 10 s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopping_hub_takes_no_new_connection_and_the_next_client_reaches_a_new_hub() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let a = HubClient::connect(opts(&root, true)).await.unwrap();
    let old = pid(&root);

    let stopped = a.call_raw("hub.stop", json!({})).await.unwrap();
    assert_eq!(stopped["stopping"], true);
    // Answered: the hub takes no new connection, and says it is stopping.
    let state = hub_json::read(&root.hub_json()).unwrap().unwrap().state;
    assert_eq!(
        state,
        HubState::Stopping,
        "hub.json once hub.stop is answered"
    );
    let mut no_start = opts(&root, false);
    no_start.link.reconnect = None;
    match HubClient::connect(no_start).await {
        Err(ConnectError::NotRunning(_)) => {}
        Ok(c) => {
            let st: Value = c
                .call_raw("hub.status", json!({}))
                .await
                .unwrap_or_default();
            panic!("a stopping hub took a new connection: {st}");
        }
        Err(e) => panic!("{e:?}"),
    }

    // One that may start the hub reaches the next one, which outlives the old.
    let began = std::time::Instant::now();
    let next = HubClient::connect(opts(&root, true)).await.unwrap();
    assert!(
        began.elapsed() < Duration::from_secs(15),
        "the next hub took {:?}",
        began.elapsed()
    );
    let st: Value = next.call_raw("hub.status", json!({})).await.unwrap();
    let now = st["pid"].as_u64().unwrap() as u32;
    assert_ne!(now, old, "a new hub, not the stopping one");
    ends(old).await;
    let st: Value = next.call_raw("hub.status", json!({})).await.unwrap();
    assert_eq!(st["pid"], now, "still there once the old one ended");

    a.close().await;
    next.call_raw("hub.stop", json!({})).await.unwrap();
    next.close().await;
    ends(now).await;
}
