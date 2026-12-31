//! `chat.flag`: a chat's marks, starred and important, are set and cleared; the live list says so
//! at once, a closed chat keeps them in the history, and they are saved with the chat.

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
        .prefix("fg")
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

/// Reads `chat.list` events until its first row satisfies `want`; that row.
async fn row_until(events: &mut EventStream, want: impl Fn(&Value) -> bool) -> Value {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on")
                && ev.event == "chat.list"
                && let Some(row) = ev.data["list"].get(0)
                && want(row)
            {
                return row.clone();
            }
        }
    })
    .await
    .expect("in time")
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chats_marks_are_set_cleared_and_kept() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (_, mut events) = c.subscribe(Subscription::events(Map::new())).await.unwrap();
    c.call_raw(
        "agent.start",
        json!({"account": "claude", "folder": folder.to_string_lossy()}),
    )
    .await
    .unwrap();
    let row = row_until(&mut events, |r| r["state"] == "idle").await;
    assert_eq!(
        (&row["starred"], &row["important"]),
        (&json!(false), &json!(false))
    );

    let r = c
        .call_raw(
            "chat.flag",
            json!({"chat": "Chat 1", "flag": "starred", "on": true}),
        )
        .await
        .unwrap();
    assert_eq!(r, json!({"chat": "hub:1", "flag": "starred", "on": true}));
    row_until(&mut events, |r| r["starred"] == true).await;
    c.call_raw(
        "chat.flag",
        json!({"chat": "hub:1", "flag": "important", "on": true}),
    )
    .await
    .unwrap();
    c.call_raw(
        "chat.flag",
        json!({"chat": "hub:1", "flag": "starred", "on": false}),
    )
    .await
    .unwrap();
    row_until(&mut events, |r| {
        r["starred"] == false && r["important"] == true
    })
    .await;
    let bad = c
        .call_raw(
            "chat.flag",
            json!({"chat": "hub:1", "flag": "pinned", "on": true}),
        )
        .await;
    assert!(bad.is_err(), "starred or important only");

    // Closed, the chat keeps its marks in the history; and after a restart.
    c.call_raw("chat.close", json!({"chat": "hub:1"}))
        .await
        .unwrap();
    let history = c.call_raw("chats.history", json!({})).await.unwrap();
    assert_eq!(history[0]["important"], true);
    drop(events);
    stop(c, &root).await;
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let history = c.call_raw("chats.history", json!({})).await.unwrap();
    assert_eq!(
        (&history[0]["starred"], &history[0]["important"]),
        (&json!(false), &json!(true)),
        "saved with the chat"
    );
    stop(c, &root).await;
}
