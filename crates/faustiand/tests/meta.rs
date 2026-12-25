//! The chat's meta says what waits and how full the context is: `queued`, the user's messages
//! waiting for the running turn (oldest first; emptied by chat.stop), and `usage {used, size}`
//! from the agent's `usage_update`; and `commands`, the agent's slash commands from its
//! `available_commands_update`, without the sign-in ones.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_proto::generated::types::ChatMeta;
use serde_json::{Value, json};
use std::time::Duration;

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fm")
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

/// Reads the chat's meta until `want` holds for it; that meta.
async fn meta_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if want(&p["meta"]) {
                return p["meta"].clone();
            }
        }
    })
    .await
    .expect("in time")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_meta_says_what_waits_and_how_full_the_context_is() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "usage?"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let meta = meta_until(&c, &chat, |m| {
        m["state"] == "idle" && m.get("usage").is_some()
    })
    .await;
    assert_eq!(meta["usage"], json!({"used": 52000, "size": 200000}));
    assert_eq!(meta["queued"], json!([]));
    serde_json::from_value::<ChatMeta>(meta).expect("a ChatMeta");

    // While a turn runs, the next messages wait, and the meta lists them.
    let send = |text: &str| c.call_raw("chat.send", json!({"chat": chat, "text": text}));
    send("slow").await.unwrap();
    meta_until(&c, &chat, |m| m["state"] == "running").await;
    send("second").await.unwrap();
    send("third").await.unwrap();
    let meta = meta_until(&c, &chat, |m| {
        m["queued"].as_array().is_some_and(|q| q.len() == 2)
    })
    .await;
    assert_eq!(meta["queued"], json!(["second", "third"]));
    assert_eq!(
        meta["usage"],
        json!({"used": 52000, "size": 200000}),
        "kept"
    );

    // chat.stop drops them.
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    let meta = meta_until(&c, &chat, |m| m["state"] == "idle").await;
    assert_eq!(meta["queued"], json!([]));

    // One waits for a turn held by a permission question, then goes: the list empties.
    send("permission").await.unwrap();
    meta_until(&c, &chat, |m| m["state"] == "permission").await;
    send("after").await.unwrap();
    meta_until(&c, &chat, |m| m["queued"] == json!(["after"])).await;
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let card = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "permission" && i["state"] == "open")
        .expect("the open card")["id"]
        .clone();
    c.call_raw(
        "permission.answer",
        json!({"chat": chat, "item": card, "option": "allow"}),
    )
    .await
    .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            let answered = p["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["text"] == "echo: after");
            if answered && p["meta"]["state"] == "idle" {
                assert_eq!(p["meta"]["queued"], json!([]));
                break;
            }
        }
    })
    .await
    .expect("the waiting message goes");
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_meta_lists_the_agents_commands_without_the_sign_in_ones() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let meta = meta_until(&c, &chat, |m| m["state"] == "idle").await;
    assert_eq!(meta["commands"], json!([]), "none before the agent says");

    c.call_raw("chat.send", json!({"chat": chat, "text": "commands?"}))
        .await
        .unwrap();
    let meta = meta_until(&c, &chat, |m| {
        m["commands"].as_array().is_some_and(|l| !l.is_empty())
    })
    .await;
    assert_eq!(
        meta["commands"],
        json!([
            {"name": "review", "description": "Review the changes"},
            {"name": "compact", "description": ""}
        ]),
        "login and Logout are left out; a missing description is empty"
    );
    serde_json::from_value::<ChatMeta>(meta).expect("a ChatMeta");

    // The commands are the agent's: when its process ends, they go.
    c.call_raw("chat.send", json!({"chat": chat, "text": "exit"}))
        .await
        .unwrap();
    let meta = meta_until(&c, &chat, |m| m["state"] == "failed").await;
    assert_eq!(meta["commands"], json!([]));
    stop(c, &root).await;
}
