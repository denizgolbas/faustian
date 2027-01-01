//! An agent that starts but cannot open a session: the chat fails with a notice, and the agent
//! process is ended at once (it must not run until the hub stops), with no "exited" notice of its
//! own (the hub ended it).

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
        .prefix("fs")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_whose_session_does_not_open_is_ended() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // The stand-in agent refuses session/new in such a folder (and writes its pid there).
    let folder = dir.path().join("no-session");
    std::fs::create_dir_all(&folder).unwrap();
    let mut opts = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let a = HubClient::connect(opts).await.unwrap();
    let started = a
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (page, mut events) = a.subscribe_chat(&chat).await.unwrap();
    let mut state = page["meta"]["state"].as_str().unwrap_or("").to_string();
    tokio::time::timeout(Duration::from_secs(20), async {
        while state != "failed" {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on")
                && let Some(s) = ev.data.get("meta").and_then(|m| m["state"].as_str())
            {
                state = s.to_string();
            }
        }
    })
    .await
    .expect("the chat fails within 20 s");

    let pid: u32 = std::fs::read_to_string(folder.join("stub.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let gone = tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await;
    assert!(
        gone.is_ok(),
        "the agent {pid} still runs 10 s after its session failed"
    );

    let page = a
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let notices: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "notice")
        .filter_map(|i| i["text"].as_str())
        .collect();
    assert!(
        notices
            .iter()
            .any(|t| t.contains("could not open a session")),
        "{notices:?}"
    );
    assert!(
        !notices.iter().any(|t| t.contains("exited")),
        "the hub ended it; no exit notice: {notices:?}"
    );

    // `a`'s link would start a new hub once this one stops; it goes first.
    drop(events);
    drop(a);
    let b = HubClient::connect(HubOpts::new(root, "faustian-cli"))
        .await
        .unwrap();
    b.call_raw("hub.stop", json!({})).await.unwrap();
}
