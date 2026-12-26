//! Chats outlive the hub: a chat and its items are saved under the data root, come back when
//! the hub is started again (idle), and the next message starts an agent that takes up the saved
//! session (its replayed history is not added again); when that fails, a new session and a
//! notice. A new chat is numbered after the saved ones.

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
        .prefix("fr")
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

/// Reads deltas until the turn that runs is over; the last agent text.
async fn turn(events: &mut EventStream) -> String {
    let (mut ran, mut text) = (false, String::new());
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
            match ev.data.get("meta").and_then(|m| m["state"].as_str()) {
                Some("running") => ran = true,
                Some("idle") if ran => break,
                _ => {}
            }
        }
    })
    .await
    .expect("a turn within 20 s");
    text
}

/// Stops the hub and waits for its process to end (the last client goes first, so no link starts
/// another).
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

fn texts(page: &Value) -> Vec<(String, String)> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["kind"].as_str().unwrap().to_string(),
                i["text"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_comes_back_when_the_hub_starts_again() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();

    let a = HubClient::connect(opts(&root)).await.unwrap();
    let started = a
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (_, mut events) = a.subscribe_chat(&chat).await.unwrap();
    a.call_raw("chat.send", json!({"chat": chat, "text": "hello"}))
        .await
        .unwrap();
    assert_eq!(turn(&mut events).await, "echo: hello");
    let before = a
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    drop(events);
    stop(a, &root).await;
    let file = root.path().join("chats").join("1.json");
    assert!(file.is_file(), "saved under the data root");
    assert!(
        !std::fs::read_to_string(root.log_file())
            .unwrap_or_default()
            .contains("echo: hello"),
        "no chat content in the log"
    );

    // A new hub: the chat is back, idle, with its items.
    let b = HubClient::connect(opts(&root)).await.unwrap();
    let list = b.call_raw("chats.list", json!({})).await.unwrap();
    let row = &list.as_array().unwrap()[0];
    assert_eq!(
        (row["key"].as_str(), row["state"].as_str()),
        (Some(chat.as_str()), Some("idle"))
    );
    assert_eq!(row["nickname"], before["meta"]["nickname"]);
    assert_eq!(
        row["sleeping"], true,
        "no agent behind it until the next message"
    );
    let (page, mut events) = b.subscribe_chat(&chat).await.unwrap();
    assert_eq!(
        texts(&page),
        vec![
            ("user".into(), "hello".into()),
            ("agent".into(), "echo: hello".into())
        ]
    );
    assert_eq!(
        page["items"], before["items"],
        "the items as they were (ids, revs, times)"
    );
    assert_ne!(page["epoch"], before["epoch"], "another hub, another epoch");

    // The next message starts an agent that takes up the saved session; the chat goes on.
    b.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    assert_eq!(turn(&mut events).await, "echo: again");
    let after = b
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(folder.join("loaded")).unwrap(),
        "stub-1",
        "session/load with the saved session"
    );
    assert_eq!(
        texts(&after),
        vec![
            ("user".into(), "hello".into()),
            ("agent".into(), "echo: hello".into()),
            ("user".into(), "again".into()),
            ("agent".into(), "echo: again".into()),
        ],
        "the replayed history is not added again"
    );

    // A new chat is numbered after the saved one.
    let next = b
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    assert_eq!(next["chat"], "hub:2");
    drop(events);
    stop(b, &root).await;
    assert!(Path::new(&root.path().join("chats").join("2.json")).is_file());
}

/// Kills the hub `hub.json` names at once (no saving on the way out); its agent ends with it
/// (its stdin closes).
async fn kill_hub(root: &Root) {
    let j = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json");
    #[cfg(unix)]
    let _ = std::process::Command::new("kill")
        .args(["-9", &j.pid.to_string()])
        .status();
    #[cfg(windows)]
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/PID", &j.pid.to_string()])
        .status();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(j.pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}

/// Waits (at most 10 s) until chat `n`'s file says what `want` wants; its JSON.
async fn file_until(root: &Root, n: u64, want: impl Fn(&Value) -> bool) -> Value {
    let file = root.path().join("chats").join(format!("{n}.json"));
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            check.tick().await;
            if let Some(v) = std::fs::read(&file)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .filter(|v| want(v))
            {
                return v;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{} as wanted within 10 s", file.display()))
}

/// What must not be lost is written at once, not at the hub's next save tick (made 10 minutes
/// here): a new chat, the user's message, the end of a turn, a close. A hub killed right after
/// loses none of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_must_be_kept_is_written_at_once_and_outlives_a_killed_hub() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let opts = |root: &Root| {
        let mut o = opts(root);
        o.starter.program = o
            .starter
            .program
            .take()
            .map(|p| p.env("FAUSTIAN_SAVE_TICK_MS", "600000"));
        o
    };
    let a = HubClient::connect(opts(&root)).await.unwrap();
    let chat = a
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    file_until(&root, 1, |v| v["key"] == chat.as_str()).await;
    let (_, mut events) = a.subscribe_chat(&chat).await.unwrap();
    a.call_raw("chat.send", json!({"chat": chat, "text": "hello"}))
        .await
        .unwrap();
    assert_eq!(turn(&mut events).await, "echo: hello");
    let saved = file_until(&root, 1, |v| {
        v["items"].as_array().is_some_and(|i| i.len() == 2)
    })
    .await;
    assert_eq!(saved["items"][1]["text"], "echo: hello", "the turn's end");
    drop(events);
    a.close().await;
    drop(a);
    kill_hub(&root).await;

    // A new hub has it all.
    let b = HubClient::connect(opts(&root)).await.unwrap();
    let page = b
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(
        texts(&page),
        vec![
            ("user".into(), "hello".into()),
            ("agent".into(), "echo: hello".into())
        ]
    );
    b.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    file_until(&root, 1, |v| v["closed"] == true).await;
    b.close().await;
    drop(b);
    kill_hub(&root).await;
}

/// A hub that dies during a turn: the next hub brings the chat back with that turn cut short
/// ("interrupted"), so the page can say it was left half done.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_turn_the_hub_died_in_comes_back_cut_short() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let opts = |root: &Root| {
        let mut o = opts(root);
        o.starter.program = o
            .starter
            .program
            .take()
            .map(|p| p.env("FAUSTIAN_SAVE_TICK_MS", "600000"));
        o
    };
    let a = HubClient::connect(opts(&root)).await.unwrap();
    let chat = a
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "slow"}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    file_until(&root, 1, |v| v["stop"] == "interrupted").await;
    a.close().await;
    drop(a);
    kill_hub(&root).await;

    let b = HubClient::connect(opts(&root)).await.unwrap();
    let list = b.call_raw("chats.list", json!({})).await.unwrap();
    let row = &list.as_array().unwrap()[0];
    assert_eq!(
        (
            row["key"].as_str(),
            row["state"].as_str(),
            row["outcome"].as_str()
        ),
        (Some(chat.as_str()), Some("idle"), Some("interrupted"))
    );
    let page = b
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(page["meta"]["outcome"], "interrupted");
    stop(b, &root).await;
}

/// The agent cannot take up the saved session: a new one, and a notice that says so.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_that_cannot_be_taken_up_gives_way_to_a_new_one() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // The stand-in agent's session/load fails in such a folder.
    let folder = dir.path().join("no-load");
    std::fs::create_dir_all(&folder).unwrap();
    let a = HubClient::connect(opts(&root)).await.unwrap();
    let started = a
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (_, mut events) = a.subscribe_chat(&chat).await.unwrap();
    a.call_raw("chat.send", json!({"chat": chat, "text": "hello"}))
        .await
        .unwrap();
    turn(&mut events).await;
    drop(events);
    stop(a, &root).await;

    let b = HubClient::connect(opts(&root)).await.unwrap();
    let (_, mut events) = b.subscribe_chat(&chat).await.unwrap();
    b.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    assert_eq!(turn(&mut events).await, "echo: again");
    let page = b
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    assert!(
        texts(&page)
            .iter()
            .any(|(k, t)| k == "notice" && t.contains("could not take up its earlier session")),
        "{:?}",
        texts(&page)
    );
    drop(events);
    stop(b, &root).await;
}
