//! `chat.close`, as a tab's close button: the chat's agent ends (a running turn with it) and the
//! chat stays in the list, asleep. Its next message starts an agent that takes up the session
//! again (ACP `session/load`), and nothing the closed agent still said reaches the chat.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, StreamItem};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fc")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

/// Reads deltas until `done` holds for the chat's state and the agent text so far.
async fn until(events: &mut EventStream, done: impl Fn(&str, &str) -> bool) -> String {
    let (mut state, mut text) = (String::new(), String::new());
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let StreamItem::Event(ev) = events.next().await.expect("the stream goes on") else {
                continue;
            };
            for op in ev
                .data
                .get("ops")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                match op["op"].as_str() {
                    Some("upsert") if op["item"]["kind"] == "agent" => {
                        text = op["item"]["text"].as_str().unwrap_or("").to_string()
                    }
                    Some("text") => text.push_str(op["add"].as_str().unwrap_or("")),
                    _ => {}
                }
            }
            if let Some(s) = ev.data.get("meta").and_then(|m| m["state"].as_str()) {
                state = s.to_string();
            }
            if done(&state, &text) {
                break;
            }
        }
    })
    .await
    .expect("in time");
    text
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

fn stub_pid(folder: &Path) -> u32 {
    std::fs::read_to_string(folder.join("stub.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap()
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

/// A chat with an agent that answered "hello"; its key, its deltas and its folder.
async fn a_chat(c: &HubClient, dir: &Path) -> (String, EventStream, std::path::PathBuf) {
    let folder = dir.join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let started = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (_, mut events) = c.subscribe_chat(&chat).await.unwrap();
    c.call_raw("chat.send", json!({"chat": chat, "text": "hello"}))
        .await
        .unwrap();
    until(&mut events, |s, t| s == "idle" && t == "echo: hello").await;
    (chat, events, folder)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_closed_chat_sleeps_and_its_next_message_takes_up_the_session() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (chat, mut events, folder) = a_chat(&c, dir.path()).await;
    let agent = stub_pid(&folder);

    let closed = c
        .call_raw("chat.close", json!({"chat": "Chat 1"}))
        .await
        .unwrap();
    assert_eq!(
        closed,
        json!({"chat": chat, "state": "idle", "sleeping": true}),
        "by nickname too"
    );
    ends(agent).await;
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(
        (&list[0]["key"], &list[0]["sleeping"]),
        (&json!(chat), &json!(true)),
        "it stays in the list, asleep"
    );

    c.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    until(&mut events, |s, t| s == "idle" && t == "echo: again").await;
    assert_eq!(
        std::fs::read_to_string(folder.join("loaded")).unwrap(),
        "stub-1",
        "the new agent took up the closed one's session"
    );
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(list[0]["sleeping"], false, "awake again");

    let gone = c.call_raw("chat.close", json!({"chat": "hub:9"})).await;
    assert!(gone.is_err(), "no such chat");
    drop(events);
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closing_a_running_turn_ends_it_with_nothing_after() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (chat, mut events, folder) = a_chat(&c, dir.path()).await;
    let agent = stub_pid(&folder);

    c.call_raw("chat.send", json!({"chat": chat, "text": "slow please"}))
        .await
        .unwrap();
    until(&mut events, |s, t| {
        s == "running" && t.contains("slow line")
    })
    .await;
    let closed = c
        .call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(closed["state"], "idle");

    // At once the next message: a new agent works while the closed one is still ending (it
    // streams on until it is stopped), and what that one says last (its exit) must not reach
    // the chat, which would fail it.
    c.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    until(&mut events, |s, t| s == "idle" && t == "echo: again").await;
    ends(agent).await;
    c.call_raw("chat.send", json!({"chat": chat, "text": "third"}))
        .await
        .unwrap();
    until(&mut events, |s, t| s == "idle" && t == "echo: third").await;
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(page["meta"]["state"], "idle");
    let kinds: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        [
            "user", "agent", "user", "agent", "user", "agent", "user", "agent"
        ],
        "no notice from the closed agent's end"
    );
    drop(events);
    stop(c, &root).await;
}
