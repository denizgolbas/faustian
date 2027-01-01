//! A saved chat that cannot be read (half written, not JSON, missing fields, under another
//! number) does not keep the hub from starting or the other chats from coming back. It is left
//! as it is on disk, and its number is not given to a new chat, so nothing is written over it.
//! A chat whose items are odd but readable comes back and takes messages.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fb")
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

async fn stop(c: HubClient, root: &Root) {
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

fn saved(n: u64, nickname: &str, folder: &str, items: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "v": 1, "key": format!("hub:{n}"), "nickname": nickname, "account": "claude",
        "folder": folder, "lastActivity": 1_700_000_000_000u64 + n, "items": items,
    }))
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_broken_chat_file_keeps_neither_the_hub_nor_the_others_from_coming_back() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let work = folder.to_string_lossy().to_string();
    let chats = dir.path().join("h").join("chats");
    std::fs::create_dir_all(&chats).unwrap();
    let user = json!([{"kind": "user", "id": "u1", "n": 0, "text": "Keep me"}]);
    let odd = json!([7, "text", {"no": "kind"}, {"kind": "agent", "text": 5}, null]);
    let broken: Vec<(u64, Vec<u8>)> = vec![
        (2, b"{\"v\": 1, \"key\": \"hub:2\", \"nick".to_vec()), // half written
        (3, br#"{"v": 1, "key": "hub:3"}"#.to_vec()),           // fields missing
        (4, saved(9, "Elsewhere", &work, json!([]))),           // another chat's number
        (6, Vec::new()),                                        // empty
        (8, b"\xff\xfe not json".to_vec()),
    ];
    std::fs::write(chats.join("1.json"), saved(1, "Kept", &work, user)).unwrap();
    std::fs::write(chats.join("5.json"), saved(5, "Odd", &work, odd)).unwrap();
    for (n, body) in &broken {
        std::fs::write(chats.join(format!("{n}.json")), body).unwrap();
    }

    let c = HubClient::connect(opts(&root)).await.unwrap();
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    let keys: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["hub:1", "hub:5"], "{rows}");
    assert_eq!(rows[0]["title"], "Keep me");

    // The odd chat reads and takes a message.
    let page = c
        .call_raw("chat.page", json!({"chat": "hub:5"}))
        .await
        .unwrap();
    assert_eq!(page["items"].as_array().unwrap().len(), 5);
    c.call_raw("chat.send", json!({"chat": "Odd", "text": "hello"}))
        .await
        .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": "hub:5"}))
                .await
                .unwrap();
            let answered = p["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["kind"] == "agent" && i["text"] == "echo: hello");
            if answered && p["meta"]["state"] == "idle" {
                break;
            }
        }
    })
    .await
    .expect("the odd chat answers");

    // A new chat is numbered past the broken files; they are as they were.
    let r = c
        .call_raw("agent.start", json!({"account": "claude", "folder": work}))
        .await
        .unwrap();
    assert_eq!(r["chat"], "hub:9");
    stop(c, &root).await;
    for (n, body) in &broken {
        assert_eq!(
            &std::fs::read(chats.join(format!("{n}.json"))).unwrap(),
            body,
            "{n}.json is left as it was"
        );
    }
}
