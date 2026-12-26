//! `chat.restart`: a failed chat's agent starts again at once, with no message, and takes up the
//! same session (ACP `session/load`), as v2's "Start again"; a chat that has not failed is
//! refused.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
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
            .own_home()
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

/// Reads the chat's page until `want` holds for it; that page.
async fn page_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
                .await
                .unwrap();
            if want(&p) {
                return p;
            }
        }
    })
    .await
    .expect("in time")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_chat_starts_again_and_takes_up_its_session() {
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
    let answered = |p: &Value, t: &str| {
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["kind"] == "agent" && i["text"] == t)
    };
    page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && answered(p, "echo: hello")
    })
    .await;

    // Not failed: nothing to start again.
    let refused = c.call_raw("chat.restart", json!({"chat": chat})).await;
    assert!(
        matches!(
            refused,
            Err(faustian_link::LinkError::Hub {
                code: Some(faustian_proto::ErrorCode::BadArgs),
                ..
            })
        ),
        "{refused:?}"
    );

    // The agent dies: the chat failed. Started again, with no message, it takes up the session.
    c.call_raw("chat.send", json!({"chat": chat, "text": "exit"}))
        .await
        .unwrap();
    page_until(&c, &chat, |p| p["meta"]["state"] == "failed").await;
    assert!(!folder.join("loaded").exists());
    let r = c
        .call_raw("chat.restart", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(r, json!({"chat": chat, "state": "starting"}));
    serde_json::from_value::<faustian_proto::generated::ops::ChatRestartData>(r).unwrap();
    page_until(&c, &chat, |p| p["meta"]["state"] == "idle").await;
    let loaded = std::fs::read_to_string(folder.join("loaded")).expect("the session taken up");
    assert!(!loaded.trim().is_empty());

    // And it works on.
    c.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && answered(p, "echo: again")
    })
    .await;
    stop(c, &root).await;
}
