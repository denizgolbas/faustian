//! An idle hub sleeps: with a client connected, a chat whose agent has answered and nothing
//! happening, the daemon's loop does not wake on a clock (it used to every 150 ms for the chat list,
//! every 500 ms to save and each second for chats waiting for an install). What changes still
//! goes out at once: the next change's `chat.list` comes as before.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_link::{StreamItem, Subscription};
use serde_json::{Map, Value, json};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fa")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

async fn wakes(c: &HubClient) -> u64 {
    c.call_raw("test.wakes", json!({})).await.unwrap()["wakes"]
        .as_u64()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_idle_hub_does_not_wake_and_says_the_next_change_at_once() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1")
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let c = HubClient::connect(o).await.unwrap();
    let (_, mut events) = c.subscribe(Subscription::events(Map::new())).await.unwrap();
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    // Its answer, and the chat idle.
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if p["meta"]["state"] == "idle"
                && p["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i["kind"] == "agent")
            {
                break;
            }
        }
    })
    .await
    .expect("answered in time");

    // Nothing happens for 3 s: the loop wakes only for what the two calls that read the count
    // leave to do (each: the call, the list, a save), not on a clock; it woke about 33 times
    // in 3 s before (the list each 150 ms, a save each 500 ms, the set-up look each second).
    let before = wakes(&c).await;
    tokio::time::sleep(Duration::from_secs(3)).await; // sleep-ok: negative check: nothing may wake while idle, which needs elapsed time
    let woke = wakes(&c).await - before;
    assert!(woke <= 8, "woke {woke} times in 3 s of nothing");

    // A change goes out at once all the same.
    let t = std::time::Instant::now();
    c.call_raw("chat.rename", json!({"chat": chat, "nickname": "Quiet"}))
        .await
        .unwrap();
    let row: Value = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on")
                && ev.event == "chat.list"
                && let Some(row) = ev.data["list"]
                    .as_array()
                    .and_then(|rows| rows.iter().find(|r| r["nickname"] == "Quiet"))
            {
                return row.clone();
            }
        }
    })
    .await
    .expect("chat.list with the new name");
    assert_eq!(row["key"], chat.as_str());
    assert!(
        t.elapsed() < Duration::from_secs(2),
        "said in {:?}",
        t.elapsed()
    );
    c.call_raw("hub.stop", json!({})).await.unwrap();
}
