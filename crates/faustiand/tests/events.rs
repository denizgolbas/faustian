//! `events.subscribe`: the chat list comes as `chat.list` events when it changes (a new chat with
//! its nickname, its state as it goes), a reconnect to the same hub resumes exactly, and one to a
//! new hub (another epoch) resets with the list that hub has (the saved chat).

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, StreamItem, Subscription};
use serde_json::{Map, Value, json};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fe")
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
            .env("FAUSTIAN_TEST_OPS", "1")
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

async fn next(events: &mut EventStream) -> StreamItem {
    tokio::time::timeout(Duration::from_secs(20), events.next())
        .await
        .expect("an item in time")
        .expect("the stream goes on")
}

/// Reads `chat.list` events until one has a row for which `want` holds; that row.
async fn row_until(events: &mut EventStream, want: impl Fn(&Value) -> bool) -> Value {
    loop {
        match next(events).await {
            StreamItem::Event(ev) => {
                assert_eq!(ev.event, "chat.list");
                let list = ev.data["list"].as_array().expect("a list").clone();
                if let Some(row) = list.into_iter().find(&want) {
                    return row;
                }
            }
            other => panic!("expected a chat.list event, got {other:?}"),
        }
    }
}

fn pid(root: &Root) -> u32 {
    faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid
}

/// Waits for the process `pid` to end.
async fn ended(pid: u32) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_chat_list_comes_as_events_and_resumes() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();

    let a = HubClient::connect(opts(&root, true)).await.unwrap();
    let (first, mut events) = a.subscribe(Subscription::events(Map::new())).await.unwrap();
    assert_eq!(first["list"], json!([]), "no chats yet");
    assert!(first["sub"].is_string() && first["seq"].is_u64());
    assert!(first.get("reset").is_none());

    let started = a
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "nickname": "  Docs "}),
        )
        .await
        .unwrap();
    assert_eq!(started["nickname"], "Docs", "trimmed");
    let chat = started["chat"].as_str().unwrap().to_string();
    let row = row_until(&mut events, |r| {
        r["key"] == chat.as_str() && r["state"] == "idle"
    })
    .await;
    assert_eq!(
        (&row["nickname"], &row["outcome"]),
        (&json!("Docs"), &json!("ready"))
    );

    // Cut with no bye: the same hub resumes from the last seq.
    let b = HubClient::connect(opts(&root, false)).await.unwrap();
    let dropped = b
        .call_raw("test.drop", json!({"client": a.welcome().client}))
        .await
        .unwrap();
    assert_eq!(dropped["dropped"], true);
    assert!(matches!(
        next(&mut events).await,
        StreamItem::Disconnected(_)
    ));
    match next(&mut events).await {
        StreamItem::Resumed { exact, .. } => assert!(exact, "the hub kept what came after"),
        other => panic!("expected Resumed, got {other:?}"),
    }
    b.call_raw("chat.send", json!({"chat": chat, "text": "hello"}))
        .await
        .unwrap();
    let done = row_until(&mut events, |r| {
        r["key"] == chat.as_str() && r["outcome"] == "done"
    })
    .await;
    assert_eq!(done["title"], "hello", "its first message is its title");

    // A new hub (another client starts it; the link finds it): another epoch, so a reset with
    // the list that hub has.
    let old = pid(&root);
    b.call_raw("hub.stop", json!({})).await.unwrap();
    b.close().await;
    drop(b);
    ended(old).await;
    let c = HubClient::connect(opts(&root, true)).await.unwrap();
    assert!(matches!(
        next(&mut events).await,
        StreamItem::Disconnected(_)
    ));
    match next(&mut events).await {
        StreamItem::Reset(data) => {
            assert_eq!(data["reset"], true);
            let list = data["list"].as_array().unwrap();
            assert_eq!(list.len(), 1, "the saved chat is back");
            assert_eq!(
                (&list[0]["key"], &list[0]["nickname"]),
                (&json!(chat), &json!("Docs"))
            );
        }
        other => panic!("expected Reset, got {other:?}"),
    }

    // Too long a nickname is refused.
    let long = "x".repeat(201);
    assert!(
        a.call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "nickname": long}),
        )
        .await
        .is_err()
    );

    drop(events);
    let now = pid(&root);
    c.close().await;
    drop(c);
    a.call_raw("hub.stop", json!({})).await.unwrap();
    a.close().await;
    drop(a);
    ended(now).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unsubscribed_events_stream_is_answered() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let a = HubClient::connect(opts(&root, true)).await.unwrap();
    let r = a
        .call_raw("events.subscribe", json!({"kinds": ["chat.gone"]}))
        .await
        .unwrap();
    let sub = r["sub"].as_str().unwrap();
    let gone = a
        .call_raw("events.unsubscribe", json!({"sub": sub}))
        .await
        .unwrap();
    assert_eq!(gone, json!({"sub": sub}));
    let now = pid(&root);
    a.call_raw("hub.stop", json!({})).await.unwrap();
    a.close().await;
    drop(a);
    ended(now).await;
}

/// The list row says how full its chat's context is (`ctx`, the app's "Bağlam N%"): the number
/// the chat's bar shows from its meta's `usage`, rounded as v2's `chat.js` does, once its agent
/// said it (ACP `usage_update`). A chat whose agent said none has no `ctx`. When the agent says
/// another usage, the row comes again in a `chat.list` event with the new number.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_list_row_says_how_full_the_context_is_as_the_bar_does() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let a = HubClient::connect(opts(&root, true)).await.unwrap();
    let (_, mut events) = a.subscribe(Subscription::events(Map::new())).await.unwrap();
    let key = |v: Value| v["chat"].as_str().unwrap().to_string();

    // No usage said: no ctx.
    let plain = key(a
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap());
    let row = row_until(&mut events, |r| {
        r["key"] == plain.as_str() && r["outcome"] == "done"
    })
    .await;
    assert!(row.get("ctx").is_none(), "{row}");

    // 52 000 of 200 000: 26, as the chat's bar says it from its meta.
    let used = key(a
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "usage?"}),
        )
        .await
        .unwrap());
    let row = row_until(&mut events, |r| {
        r["key"] == used.as_str() && r.get("ctx").is_some()
    })
    .await;
    assert_eq!(row["ctx"], 26, "{row}");
    let meta = a
        .call_raw("chat.page", json!({"chat": used}))
        .await
        .unwrap()["meta"]
        .clone();
    let (u, s) = (
        meta["usage"]["used"].as_f64().unwrap(),
        meta["usage"]["size"].as_f64().unwrap(),
    );
    assert_eq!(row["ctx"], json!((u * 100.0 / s).round() as u64), "{meta}");
    let listed = a.call_raw("chats.list", json!({})).await.unwrap();
    let listed = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == used.as_str())
        .expect("listed")
        .clone();
    assert_eq!(listed["ctx"], 26, "chats.list says the same: {listed}");

    // Another usage (1 000 of 200 000, half a percent): the row comes again, at 1.
    a.call_raw("chat.send", json!({"chat": used, "text": "spend"}))
        .await
        .unwrap();
    let row = row_until(&mut events, |r| {
        r["key"] == used.as_str() && r["ctx"] != 26 && r.get("ctx").is_some()
    })
    .await;
    assert_eq!(row["ctx"], 1, "{row}");
}
