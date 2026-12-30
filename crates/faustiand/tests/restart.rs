//! `chat.restart`: a failed chat's agent starts again at once, with no message, and takes up the
//! same session (ACP `session/load`), as v2's "Start again"; a chat that has not failed is
//! refused.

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
        .prefix("fm")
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

/// A chat whose agent never started (no session to take up) and failed: unlike v2, which refused
/// it, it is started anew, but only when the user asks (`chat.restart`, or a message sent);
/// nothing starts it by itself. Failing again says so again, the same way, not hidden behind
/// another start.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_that_never_started_starts_anew_only_when_asked_and_says_a_new_failure() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    // The stub exits at start while this file is there (a broken install).
    std::fs::write(folder.join("exit-at-start"), "").unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let failures = |p: &Value| -> Vec<Value> {
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["kind"] == "notice" && i["code"] == "agent_did_not_start")
            .cloned()
            .collect()
    };
    let failed =
        |n: usize| move |p: &Value| p["meta"]["state"] == "failed" && failures(p).len() == n;
    let first = failures(&page_until(&c, &chat, failed(1)).await)[0].clone();

    // Nothing starts it again by itself.
    // sleep-ok: a "nothing happens meanwhile" check, no loop starts the agent again
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let page = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap();
    assert_eq!(page["meta"]["state"], "failed");
    assert_eq!(failures(&page).len(), 1, "no start but the user's");

    // "Başlat" (chat.restart): it starts anew and fails again, said again the same way.
    let r = c
        .call_raw("chat.restart", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(r, json!({"chat": chat, "state": "starting"}));
    let again = failures(&page_until(&c, &chat, failed(2)).await)[1].clone();
    assert_eq!(
        (&again["code"], &again["args"]["kind"]),
        (&first["code"], &first["args"]["kind"])
    );

    // Mended, a message sent starts it anew too: no session to take up, a new one.
    std::fs::remove_file(folder.join("exit-at-start")).unwrap();
    c.call_raw("chat.send", json!({"chat": chat, "text": "hello"}))
        .await
        .unwrap();
    page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle"
            && p["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["kind"] == "agent" && i["text"] == "echo: hello")
    })
    .await;
    assert!(!folder.join("loaded").exists(), "no session was taken up");
    stop(c, &root).await;
}
