//! `chat.close`, as a tab's close button: the chat's agent ends and the chat leaves the open list
//! (`chat.gone`) for the history (`chats.history`), saved so, also across a restart. A chat at
//! work closes only with `stop: true`. `chat.resume`, or a message, opens it again: the agent
//! that starts takes up the session (ACP `session/load`), and nothing the closed agent still said
//! reaches the chat. A history row carries the chat's first message (`first`), for its card.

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

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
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

/// Reads hub-wide events until `want` holds for one; that one.
async fn hub_event(
    events: &mut EventStream,
    want: impl Fn(&str, &Value) -> bool,
) -> (String, Value) {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on") {
                let data = Value::Object(ev.data);
                if want(&ev.event, &data) {
                    return (ev.event, data);
                }
            }
        }
    })
    .await
    .expect("an event in time")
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
    let (chat, events, folder) = a_chat(&c, dir.path()).await;
    let agent = stub_pid(&folder);
    let (_, mut list) = c.subscribe(Subscription::events(Map::new())).await.unwrap();

    let closed = c
        .call_raw("chat.close", json!({"chat": "Chat 1"}))
        .await
        .unwrap();
    assert_eq!(
        closed,
        json!({"chat": chat, "closed": true}),
        "by nickname too"
    );
    // Events subscribers: chat.gone, then the open list without it.
    let (event, data) = hub_event(&mut list, |e, _| e == "chat.gone").await;
    assert_eq!((event.as_str(), &data["chat"]), ("chat.gone", &json!(chat)));
    let (_, data) = hub_event(&mut list, |e, _| e == "chat.list").await;
    assert_eq!(data["list"], json!([]));
    ends(agent).await;
    assert_eq!(
        c.call_raw("chats.list", json!({})).await.unwrap(),
        json!([])
    );
    let history = c.call_raw("chats.history", json!({})).await.unwrap();
    assert_eq!(
        (&history[0]["key"], &history[0]["sleeping"]),
        (&json!(chat), &json!(true)),
        "in the history, asleep"
    );
    let again = c
        .call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(again["closed"], true, "closing a closed chat is no error");

    // chat.resume: back in the open list, still asleep.
    let resumed = c
        .call_raw("chat.resume", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(
        resumed,
        json!({"chat": chat, "state": "idle", "sleeping": true})
    );
    let (_, data) = hub_event(&mut list, |e, d| {
        e == "chat.list" && d["list"].as_array().is_some_and(|l| !l.is_empty())
    })
    .await;
    assert_eq!(data["list"][0]["key"], json!(chat));
    assert_eq!(
        c.call_raw("chats.history", json!({})).await.unwrap(),
        json!([])
    );

    // Closed again, it stays closed across a restart.
    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    drop((events, list));
    stop(c, &root).await;
    let c = HubClient::connect(opts(&root)).await.unwrap();
    assert_eq!(
        c.call_raw("chats.list", json!({})).await.unwrap(),
        json!([])
    );
    let history = c
        .call_raw("chats.history", json!({"limit": 5}))
        .await
        .unwrap();
    assert_eq!(history[0]["key"], json!(chat), "saved as closed");

    // A message to it opens it again; its agent takes up the session.
    let (_, mut events) = c.subscribe_chat(&chat).await.unwrap();
    c.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    until(&mut events, |s, t| s == "idle" && t == "echo: again").await;
    assert_eq!(
        std::fs::read_to_string(folder.join("loaded")).unwrap(),
        "stub-1",
        "the new agent took up the closed one's session"
    );
    let open = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(
        (&open[0]["key"], &open[0]["sleeping"]),
        (&json!(chat), &json!(false)),
        "open and awake again"
    );

    let gone = c.call_raw("chat.close", json!({"chat": "hub:9"})).await;
    assert!(gone.is_err(), "no such chat");
    drop(events);
    stop(c, &root).await;
}

/// A chat waiting on the user's answer to a permission question is at work too (v2: its X asks
/// first, as for a running turn): `chat.close` needs `stop: true`, and the question still open
/// is then answered "cancelled".
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closing_a_chat_waiting_on_a_permission_asks_first() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (chat, mut events, _) = a_chat(&c, dir.path()).await;
    c.call_raw(
        "chat.send",
        json!({"chat": chat, "text": "permission please"}),
    )
    .await
    .unwrap();
    until(&mut events, |s, _| s == "permission").await;
    let refused = c.call_raw("chat.close", json!({"chat": chat})).await;
    assert!(
        matches!(
            refused,
            Err(LinkError::Hub {
                code: Some(ErrorCode::NeedsConfirm),
                ..
            })
        ),
        "{refused:?}"
    );
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(page["meta"]["state"], "permission", "still asking");
    let closed = c
        .call_raw("chat.close", json!({"chat": chat, "stop": true}))
        .await
        .unwrap();
    assert_eq!(closed["closed"], true);
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let asked: Vec<&Value> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "permission")
        .collect();
    assert_eq!(asked.len(), 1, "{page}");
    assert_eq!(asked[0]["state"], "cancelled");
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
    // At work: closing it needs stop: true.
    let refused = c.call_raw("chat.close", json!({"chat": chat})).await;
    assert!(
        matches!(
            refused,
            Err(LinkError::Hub {
                code: Some(ErrorCode::NeedsConfirm),
                ..
            })
        ),
        "{refused:?}"
    );
    assert!(pid_alive(agent), "still at work");
    let closed = c
        .call_raw("chat.close", json!({"chat": chat, "stop": true}))
        .await
        .unwrap();
    assert_eq!(closed["closed"], true);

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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_history_row_carries_the_first_message_cut_when_long() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (chat, _events, _) = a_chat(&c, dir.path()).await;
    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    let history = c.call_raw("chats.history", json!({})).await.unwrap();
    assert_eq!(history[0]["first"], "hello");
    assert!(
        c.call_raw("chats.list", json!({})).await.unwrap()[0]
            .get("first")
            .is_none(),
        "open rows have none"
    );

    // A long first message, on several lines: whole up to 2000 characters, then "…".
    let folder = dir.path().join("other");
    std::fs::create_dir_all(&folder).unwrap();
    let long = format!("  Plan the move:\n{}\nthen ship it", "x".repeat(2500));
    let started = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let other = started["chat"].as_str().unwrap().to_string();
    let (_, mut events) = c.subscribe_chat(&other).await.unwrap();
    c.call_raw("chat.send", json!({"chat": other, "text": long}))
        .await
        .unwrap();
    until(&mut events, |s, t| s == "idle" && t.starts_with("echo:")).await;
    c.call_raw("chat.close", json!({"chat": other}))
        .await
        .unwrap();
    let history = c.call_raw("chats.history", json!({})).await.unwrap();
    let row = history
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == other.as_str())
        .unwrap();
    let first = row["first"].as_str().unwrap();
    assert!(
        first.starts_with("Plan the move:\nxxx"),
        "trimmed, its lines kept"
    );
    assert_eq!(first.chars().count(), 2000);
    assert!(first.ends_with("x…"), "cut");
    assert_eq!(
        row["title"], "Plan the move:",
        "the title is its first line"
    );
    serde_json::from_value::<faustian_proto::generated::types::ChatSummary>(row.clone())
        .expect("a ChatSummary");
    stop(c, &root).await;
}
