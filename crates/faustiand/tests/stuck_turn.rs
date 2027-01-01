//! A stopped turn its agent does not end (it ignores ACP's `session/cancel`, the stand-in's
//! "hang-turn"): after the hub's `STOP_GRACE` the hub gives the turn up, as v2 does. Its open
//! tool call fails, a notice says so (`stop_forced`), the chat is idle again and the message
//! that waited goes and is answered; the next one is too. The stand-in took the stop once
//! (its `stub.cancels`).

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fk")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// The chat's page once `ok` holds for it (up to `secs` seconds).
async fn page_when(c: &HubClient, chat: &str, secs: u64, ok: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let found = tokio::time::timeout(Duration::from_secs(secs), async {
        loop {
            check.tick().await;
            last = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if ok(&last) {
                return last.clone();
            }
        }
    })
    .await;
    found.unwrap_or_else(|_| panic!("not within {secs} s: {last}"))
}

fn said(page: &Value, text: &str) -> bool {
    page["items"]
        .as_array()
        .is_some_and(|a| a.iter().any(|i| i["kind"] == "agent" && i["text"] == text))
}

fn idle(page: &Value) -> bool {
    page["meta"]["state"] == "idle"
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stop_the_agent_does_not_answer_frees_the_chat_after_the_grace() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let mut opts = HubOpts::new(root, "faustian-cli").may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let c = HubClient::connect(opts).await.unwrap();
    let chat = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": work.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    page_when(&c, &chat, 20, |p| said(p, "echo: hello") && idle(p)).await;

    // A turn that will not end, with a command running in it, and a message waiting after it.
    c.call_raw("chat.send", json!({"chat": chat, "text": "hang-turn"}))
        .await
        .unwrap();
    page_when(&c, &chat, 20, |p| said(p, "hanging")).await;
    c.call_raw(
        "chat.send",
        json!({"chat": chat, "text": "sonra", "queue": true}),
    )
    .await
    .unwrap();
    let stopped_at = Instant::now();
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    let freed = page_when(&c, &chat, 20, |p| {
        p["items"]
            .as_array()
            .is_some_and(|a| a.iter().any(|i| i["code"] == "stop_forced"))
    })
    .await;
    let waited = stopped_at.elapsed();
    assert!(
        waited >= Duration::from_millis(4500),
        "given up before its grace: {waited:?}"
    );
    let items = freed["items"].as_array().unwrap();
    let notice = items.iter().find(|i| i["code"] == "stop_forced").unwrap();
    assert_eq!(
        notice["text"], "The agent did not answer the stop; the chat is free again.",
        "{notice}"
    );
    let tool = items
        .iter()
        .find(|i| i["kind"] == "tool")
        .expect("the turn's command");
    assert_eq!(tool["status"], "failed", "{tool}");
    // The stand-in took the stop once and did not answer it (its count, kept in its folder).
    assert_eq!(
        std::fs::read_to_string(work.join("stub.cancels"))
            .ok()
            .as_deref(),
        Some("1"),
        "the stand-in's cancels"
    );

    // The message that waited goes, and the one after it.
    page_when(&c, &chat, 20, |p| said(p, "echo: sonra") && idle(p)).await;
    c.call_raw("chat.send", json!({"chat": chat, "text": "bir daha"}))
        .await
        .unwrap();
    let last = page_when(&c, &chat, 20, |p| said(p, "echo: bir daha") && idle(p)).await;
    let forced = last["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["code"] == "stop_forced")
        .count();
    assert_eq!(forced, 1, "said once: {last}");
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
}
