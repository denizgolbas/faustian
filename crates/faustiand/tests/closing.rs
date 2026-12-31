//! The window closes: once no client is connected and no agent is at work, the hub ends after
//! its idle time, and the agents of its idle chats end with it.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::StreamItem;
use serde_json::json;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fc")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// Waits (up to 10 s) for `pid` to end.
async fn gone(pid: u32) -> bool {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .is_ok()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hub_with_only_idle_chats_ends_when_its_last_client_leaves() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let mut opts = HubOpts::new(root.clone(), "faustian-app").may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .arg("--idle-ms")
            .arg("300")
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let app = HubClient::connect(opts).await.unwrap();
    let hub_pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    let started = app
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (_, mut events) = app.subscribe_chat(&chat).await.unwrap();
    app.call_raw("chat.send", json!({"chat": chat, "text": "hello"}))
        .await
        .unwrap();
    // One whole turn: running, then idle again.
    let mut ran = false;
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let StreamItem::Event(ev) = events.next().await.expect("the stream goes on") else {
                continue;
            };
            match ev.data.get("meta").and_then(|m| m["state"].as_str()) {
                Some("running") => ran = true,
                Some("idle") if ran => break,
                _ => {}
            }
        }
    })
    .await
    .expect("a turn within 20 s");
    let agent_pid: u32 = std::fs::read_to_string(folder.join("stub.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(
        pid_alive(agent_pid),
        "the idle chat's agent runs while the app is there"
    );

    // The window closes. (A closed link does not start the hub again.)
    drop(events);
    app.close().await;
    drop(app);
    assert!(
        gone(hub_pid).await,
        "the hub {hub_pid} still runs 10 s after its last client left"
    );
    assert!(
        gone(agent_pid).await,
        "the agent {agent_pid} outlived the hub"
    );
}

/// The window closes and asks the hub to stop if nothing is at work (`hub.stop {ifIdle}`): it
/// refuses while another client is connected or an agent is at work, and stops at once (with
/// its agents) when neither.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_if_idle_waits_for_other_clients_and_working_agents() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let mut opts = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let starter = HubClient::connect(opts).await.unwrap();
    // The app: a client that does not start a hub again once this one stops.
    let app = HubClient::connect(HubOpts::new(root.clone(), "faustian-app"))
        .await
        .unwrap();
    let hub_pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    let stop_if_idle = || app.call_raw("hub.stop", json!({"ifIdle": true}));

    let r = stop_if_idle().await.unwrap();
    assert_eq!(
        r,
        json!({"stopping": false, "clients": 1, "working": 0}),
        "another client"
    );
    starter.close().await;
    drop(starter);
    let mut check = tokio::time::interval(Duration::from_millis(20));
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let st = app.call_raw("hub.status", json!({})).await.unwrap();
            if st["clients"] == 1 {
                break;
            }
            check.tick().await;
        }
    })
    .await
    .expect("the other client's connection is gone within 10 s");

    // An agent at work: its turn waits for an answer to a permission question.
    let started = app
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (_, mut events) = app.subscribe_chat(&chat).await.unwrap();
    app.call_raw("chat.send", json!({"chat": chat, "text": "permission"}))
        .await
        .unwrap();
    let question = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let StreamItem::Event(ev) = events.next().await.expect("the stream goes on") else {
                continue;
            };
            let ops = ev.data.get("ops").and_then(|o| o.as_array()).cloned();
            if let Some(op) = ops
                .into_iter()
                .flatten()
                .find(|op| op["item"]["kind"] == "permission" && op["item"]["state"] == "open")
            {
                break op["item"]["id"].clone();
            }
        }
    })
    .await
    .expect("the question within 20 s");
    let r = stop_if_idle().await.unwrap();
    assert_eq!(
        r,
        json!({"stopping": false, "clients": 0, "working": 1}),
        "a turn runs"
    );

    // The turn ends; nothing is at work and no one else is here: it stops, with its agent.
    app.call_raw(
        "permission.answer",
        json!({"chat": chat, "item": question, "option": "reject"}),
    )
    .await
    .unwrap();
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let StreamItem::Event(ev) = events.next().await.expect("the stream goes on") else {
                continue;
            };
            if ev.data.get("meta").and_then(|m| m["state"].as_str()) == Some("idle") {
                break;
            }
        }
    })
    .await
    .expect("the turn ends within 20 s");
    let agent_pid: u32 = std::fs::read_to_string(folder.join("stub.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let r = stop_if_idle().await.unwrap();
    assert_eq!(r, json!({"stopping": true}));
    drop(events);
    drop(app);
    assert!(
        gone(hub_pid).await,
        "the hub {hub_pid} still runs 10 s after hub.stop"
    );
    assert!(
        gone(agent_pid).await,
        "the agent {agent_pid} outlived the hub"
    );
}
