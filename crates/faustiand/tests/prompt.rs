//! `agent.start {prompt}`: the first message is on the chat like one sent later, a `user` item
//! before the agent's answer, and it is the chat's title.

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
        .prefix("fp")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_first_message_given_at_start_is_on_the_chat_and_its_title() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let c = HubClient::connect(o).await.unwrap();
    let started = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hello shell"}),
        )
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(list[0]["title"], "hello shell", "the title at once");

    let mut check = tokio::time::interval(Duration::from_millis(50));
    let page: Value = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let page = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if page["meta"]["state"] == "idle"
                && page["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i["kind"] == "agent")
            {
                return page;
            }
        }
    })
    .await
    .expect("answered in time");
    let items: Vec<(&str, &str)> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["kind"].as_str().unwrap(),
                i["text"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        items,
        [("user", "hello shell"), ("agent", "echo: hello shell")],
        "sent once, shown once"
    );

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
