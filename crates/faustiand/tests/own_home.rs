//! A guard for the tests themselves (h5mf9j): a hub started with a home of its own
//! ([`HubProgram::own_home`], what every test's hub is started with) shows nothing of the home
//! of who runs the test. The hub here is the real agent's (no stand-in), with nothing found on
//! the program search and no adapters folder named: all it could find it would find in the
//! user's home, where v2 installs the adapter (`~/.faustian/adapters`) and where the folders
//! the new agent dialog offers are. So on a machine that has all of that, it must still say that
//! the adapter is missing, and list no folder.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fd")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

#[tokio::test]
async fn a_hub_with_its_own_home_shows_nothing_of_the_users() {
    let dir = scratch();
    let root = dir.path().join("root");
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&bin).unwrap();
    let program = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        // The real agent's path (no stand-in), so the hub looks for what an agent runs on; none
        // of it is on the program search, and no adapters folder is named.
        .env("FAUSTIAN_TEST_ACP", "")
        .env("FAUSTIAN_TEST_PROGRAM_DIRS", &bin)
        .env("FAUSTIAN_ACP_ADAPTERS", "")
        // No folder is named for the dialog's places either: the home alone would be looked at.
        .env("FAUSTIAN_PLACES_HOME", "");
    let root = Root::new(&root);
    let mut opts = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    opts.starter.program = Some(program);
    let c = HubClient::connect(opts).await.unwrap();

    let accounts = c.call_raw("accounts.list", json!({})).await.unwrap();
    let lacks: Vec<&str> = accounts["setup"]
        .as_array()
        .map(|a| a.iter().filter_map(|n| n["what"].as_str()).collect())
        .unwrap_or_default();
    assert_eq!(
        lacks,
        ["node", "adapter", "claude"],
        "the hub found something outside its own home: {accounts}"
    );

    let places = c.call_raw("places.list", json!({})).await.unwrap();
    assert_eq!(
        places["places"],
        Value::Array(vec![]),
        "the hub listed folders of a home that is not its own: {places}"
    );

    // Its home is the one in its data root.
    assert!(root.path().join("home").is_dir());

    // The hub is stopped, and its process has ended.
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    drop(c);
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}
