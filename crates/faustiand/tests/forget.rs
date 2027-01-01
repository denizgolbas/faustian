//! `chat.forget`: a chat is deleted. Its agent ends, events subscribers get `chat.gone` and then
//! the list without it, its file goes, and its key is not given to another chat, also by a
//! later hub (here the deleted chat had the highest number).

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, LinkError, StreamItem, Subscription};
use faustian_proto::ErrorCode;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("ff")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

/// The next event of the stream, in time.
async fn next_event(events: &mut EventStream) -> (String, Value) {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on") {
                return (ev.event, Value::Object(ev.data));
            }
        }
    })
    .await
    .expect("an event in time")
}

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

async fn stop(c: HubClient, root: &Root) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    drop(c);
    ends(pid).await;
}

async fn start(c: &HubClient, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    r["chat"].as_str().unwrap().to_string()
}

fn keys(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_forgotten_chat_is_gone_for_good_and_its_key_is_not_given_again() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (_, mut events) = c.subscribe(Subscription::events(Map::new())).await.unwrap();
    assert_eq!(start(&c, &dir.path().join("a")).await, "hub:1");
    let b = dir.path().join("b");
    assert_eq!(start(&c, &b).await, "hub:2");
    // Both idle (so both saved and hub:2's agent is up).
    loop {
        let (event, data) = next_event(&mut events).await;
        if event == "chat.list"
            && data["list"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["state"] == "idle")
            && keys(&data["list"]).len() == 2
        {
            break;
        }
    }
    let agent: u32 = std::fs::read_to_string(b.join("stub.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let file = root.path().join("chats").join("2.json");
    let mut saved = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while !file.is_file() {
            saved.tick().await;
        }
    })
    .await
    .expect("saved within 10 s");

    let r = c
        .call_raw("chat.forget", json!({"chat": "Chat 2"}))
        .await
        .unwrap();
    assert_eq!(r, json!({"chat": "hub:2"}));
    let (event, data) = next_event(&mut events).await;
    assert_eq!(
        (event.as_str(), &data["chat"]),
        ("chat.gone", &json!("hub:2"))
    );
    let (event, data) = next_event(&mut events).await;
    assert_eq!(event, "chat.list");
    assert_eq!(keys(&data["list"]), ["hub:1"], "the list without it");
    ends(agent).await;
    assert!(!file.exists(), "its file went");
    let gone = c.call_raw("chat.forget", json!({"chat": "hub:2"})).await;
    assert!(
        matches!(
            gone,
            Err(LinkError::Hub {
                code: Some(ErrorCode::NotFound),
                ..
            })
        ),
        "{gone:?}"
    );

    // A later hub: only hub:1 comes back, and the next chat is hub:3, not hub:2 again.
    drop(events);
    stop(c, &root).await;
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(keys(&list), ["hub:1"]);
    assert_eq!(start(&c, &dir.path().join("c")).await, "hub:3");
    stop(c, &root).await;
}
