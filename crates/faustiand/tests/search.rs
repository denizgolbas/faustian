//! `chats.search`: the chats, open and closed, whose name or messages hold a text (case aside),
//! the most recently active first, each with where it matched and a quote around it.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, LinkError, StreamItem};
use faustian_proto::ErrorCode;
use serde_json::{Value, json};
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

/// A chat whose agent answered `text`; its key.
async fn a_chat(c: &HubClient, folder: &Path, text: &str) -> String {
    let started = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (_, mut events) = c.subscribe_chat(&chat).await.unwrap();
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
    let echo = format!("echo: {text}");
    until(&mut events, |s, t| s == "idle" && t == echo).await;
    chat
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_search_finds_open_and_closed_chats_by_name_or_message_with_a_quote() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let login = a_chat(&c, &folder, "Fix the LOGIN page").await;
    let notes = a_chat(&c, &folder, "hello").await;
    let (_, mut events) = c.subscribe_chat(&notes).await.unwrap();
    let long = format!(
        "{} notes about the Database schema {}",
        "a ".repeat(30),
        "b ".repeat(60)
    );
    c.call_raw("chat.send", json!({"chat": notes, "text": long}))
        .await
        .unwrap();
    until(&mut events, |s, t| {
        s == "idle" && t.starts_with("echo: a a")
    })
    .await;
    c.call_raw("chat.close", json!({"chat": notes}))
        .await
        .unwrap();

    // By its title (its first message's line), letters' case aside; open.
    let found = c
        .call_raw("chats.search", json!({"text": "login"}))
        .await
        .unwrap();
    let rows = found.as_array().unwrap();
    assert_eq!(rows.len(), 1, "{found}");
    assert_eq!(rows[0]["chat"]["key"], json!(login));
    assert_eq!(rows[0]["closed"], json!(false));
    assert_eq!(
        rows[0]["match"],
        json!({"where": "name", "snippet": "Fix the LOGIN page"})
    );

    // By its newest message holding it, closed, with a quote cut on both sides.
    let found = c
        .call_raw("chats.search", json!({"text": "  DATABASE "}))
        .await
        .unwrap();
    let rows = found.as_array().unwrap();
    assert_eq!(rows.len(), 1, "{found}");
    assert_eq!(rows[0]["chat"]["key"], json!(notes));
    assert_eq!(rows[0]["closed"], json!(true));
    let m = &rows[0]["match"];
    assert_eq!(
        m["where"],
        json!("agent"),
        "the agent's echo is the newest: {m}"
    );
    let item = m["item"].as_str().expect("the item's id");
    let (page, _) = c.subscribe_chat(&notes).await.unwrap();
    let last = page["items"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&last["id"], &last["kind"]),
        (&json!(item), &json!("agent"))
    );
    let snippet = m["snippet"].as_str().unwrap();
    assert!(
        snippet.starts_with("…a a")
            && snippet.contains("the Database schema b b")
            && snippet.ends_with('…'),
        "{snippet}"
    );

    // By its nickname; the most recently active first, as many as asked.
    let found = c
        .call_raw("chats.search", json!({"text": "chat "}))
        .await
        .unwrap();
    let keys: Vec<&Value> = found
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["chat"]["key"])
        .collect();
    assert_eq!(keys, [&json!(notes), &json!(login)], "{found}");
    assert_eq!(found[0]["match"]["where"], json!("name"));
    let one = c
        .call_raw("chats.search", json!({"text": "chat", "limit": 1}))
        .await
        .unwrap();
    assert_eq!(one.as_array().unwrap().len(), 1);

    assert_eq!(
        c.call_raw("chats.search", json!({"text": "nowhere"}))
            .await
            .unwrap(),
        json!([])
    );
    let blank = c.call_raw("chats.search", json!({"text": "   "})).await;
    assert!(
        matches!(
            blank,
            Err(LinkError::Hub {
                code: Some(ErrorCode::BadArgs),
                ..
            })
        ),
        "{blank:?}"
    );
    stop(c, &root).await;
}
