//! An account's agents at work at once are as many as the limit registry's
//! `accounts.parallelPerAccount` allows (plan/18; no limit by default, so a hub where it was
//! never set starts agents as it did before the limit): a start past it is
//! refused, saying the account and its limit, and nothing is made; another account's start is
//! not; one of its agents that finishes its turn, or is closed, frees its place; the limit
//! changes at once. Only the stand-in agent, in a scratch data root: no real `claude`.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_proto::{ErrorCode, Role};
use serde_json::{Value, json};
use std::path::Path;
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

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-app").may_start(true);
    o.link.role = Role::Ui;
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1")
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

async fn limit(c: &HubClient, value: Value) -> Value {
    c.call_raw(
        "test.limit",
        json!({"key": "accounts.parallelPerAccount", "value": value}),
    )
    .await
    .unwrap()
}

async fn start(c: &HubClient, account: &str, folder: &Path) -> Result<String, (String, Value)> {
    std::fs::create_dir_all(folder).unwrap();
    match c
        .call_raw(
            "agent.start",
            json!({"account": account, "folder": folder.to_string_lossy(), "prompt": "hello"}),
        )
        .await
    {
        Ok(r) => Ok(r["chat"].as_str().unwrap().to_string()),
        Err(faustian_link::LinkError::Hub {
            code: Some(ErrorCode::Refused),
            message,
            detail,
            ..
        }) => Err((message, Value::Object(detail.expect("a detail")))),
        Err(other) => panic!("started or refused, not {other:?}"),
    }
}

async fn chats(c: &HubClient) -> Vec<Value> {
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    list.as_array().unwrap().clone()
}

/// Once `chat`'s state is `state`.
async fn until_state(c: &HubClient, chat: &str, state: &str) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let seen = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            if chats(c)
                .await
                .iter()
                .any(|r| r["key"] == chat && r["state"] == state)
            {
                return;
            }
        }
    })
    .await;
    assert!(seen.is_ok(), "{chat} is not {state}: {:?}", chats(c).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_accounts_agents_at_work_at_once_are_as_many_as_its_limit_allows() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();

    // Never set (plan/18: no limit), starts are as they were before the limit: an account's
    // agents start however many of them are at work.
    let mut held = Vec::new();
    for folder in ["no-answer-1", "no-answer-2"] {
        held.push(start(&c, "claude", &dir.path().join(folder)).await.unwrap());
    }
    let free = start(&c, "claude", &dir.path().join("a"))
        .await
        .expect("no limit when none is set");
    until_state(&c, &free, "idle").await;
    for chat in held {
        c.call_raw("chat.close", json!({"chat": chat, "stop": true}))
            .await
            .unwrap();
    }

    // Out of its range: refused, with the range; never clipped.
    let e = c
        .call_raw(
            "test.limit",
            json!({"key": "accounts.parallelPerAccount", "value": 33}),
        )
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("1–32"), "{e}");
    assert_eq!(limit(&c, json!(1)).await["value"], 1);

    // Its stand-in agent never answers a session in this folder: the chat stays starting.
    let held = start(&c, "claude", &dir.path().join("no-answer"))
        .await
        .unwrap();
    let before = chats(&c).await.len();
    let (message, detail) = start(&c, "claude", &dir.path().join("a"))
        .await
        .expect_err("past the limit");
    assert_eq!(
        detail,
        json!({"code": "account_parallel_full", "args": {"account": "claude", "most": 1}})
    );
    assert!(
        message.contains("accounts.parallelPerAccount") && message.contains("claude"),
        "{message}"
    );
    assert_eq!(
        chats(&c).await.len(),
        before,
        "nothing made: {:?}",
        chats(&c).await
    );

    // Another account's agents are not this one's.
    let other = start(&c, "claude-other", &dir.path().join("a"))
        .await
        .unwrap();
    until_state(&c, &other, "idle").await;

    // Raised, at once: a second one starts; its turn ended, it is not at work.
    limit(&c, json!(2)).await;
    let done = start(&c, "claude", &dir.path().join("a")).await.unwrap();
    until_state(&c, &done, "idle").await;
    limit(&c, json!(1)).await;
    let (_, detail) = start(&c, "claude", &dir.path().join("b"))
        .await
        .expect_err("the held one is still at work");
    assert_eq!(detail["code"], "account_parallel_full");

    // The held one closed, its place is free.
    c.call_raw("chat.close", json!({"chat": held, "stop": true}))
        .await
        .unwrap();
    let next = start(&c, "claude", &dir.path().join("b")).await.unwrap();
    until_state(&c, &next, "idle").await;

    // Back to the default: no limit.
    assert_eq!(limit(&c, Value::Null).await["value"], Value::Null);
    let held_again = start(&c, "claude", &dir.path().join("no-answer"))
        .await
        .unwrap();
    start(&c, "claude", &dir.path().join("c"))
        .await
        .expect("no limit by default");
    c.call_raw("chat.close", json!({"chat": held_again, "stop": true}))
        .await
        .unwrap();
    let _ = c.call_raw("hub.stop", json!({})).await;
}
