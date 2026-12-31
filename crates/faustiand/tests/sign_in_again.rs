//! A chat whose account's sign-in ended while it works (expired, or signed out in a terminal):
//! Claude's adapter fails the turn with ACP's `authRequired`. The chat says how to sign in
//! again (`sign_in_again`, the account's sign-in command), not the agent's bare words, and the
//! next message goes to the same agent as ever. An error of the same JSON-RPC code that is not
//! `authRequired` (the usage limit's) is not taken for one. (The stand-in agent.)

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

/// The chat's page once `done` holds for it.
async fn page_until(c: &HubClient, chat: &str, done: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let page = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if done(&page) {
                return page;
            }
            last = page;
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("not in time: {last}"))
}

fn notices(page: &Value) -> Vec<&Value> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "notice")
        .collect()
}

fn answered(page: &Value, text: &str) -> bool {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["kind"] == "agent" && i["text"] == text)
        && page["meta"]["state"] == "idle"
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_turn_failed_for_an_ended_sign_in_says_how_to_sign_in_again() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let c = HubClient::connect(o).await.unwrap();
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
    page_until(&c, &chat, |p| answered(p, "echo: hello")).await;
    let pid = std::fs::read_to_string(folder.join("stub.pid")).unwrap();

    // The sign-in ended: how to sign in again, with the account's command. Claude Code has run
    // with the account's folder (it was signed in), so `/login` is typed in it.
    std::fs::write(
        root.path().join("accounts/claude/.claude.json"),
        r#"{"hasCompletedOnboarding": true}"#,
    )
    .unwrap();
    c.call_raw("chat.send", json!({"chat": chat, "text": "auth-required"}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| {
        notices(p).len() == 1 && p["meta"]["state"] == "idle"
    })
    .await;
    let n = notices(&page)[0];
    assert_eq!(n["code"], "sign_in_again", "{n}");
    assert_eq!(n["args"]["account"], "claude", "{n}");
    let command = n["args"]["command"].as_str().unwrap();
    assert!(
        command.contains("CLAUDE_CONFIG_DIR") && command.ends_with("claude"),
        "{n}"
    );
    assert_eq!(n["args"]["then"], "/login", "{n}");
    let text = n["text"].as_str().unwrap();
    assert!(
        text.contains("no longer signed in")
            && text.contains(command)
            && text.contains("/login")
            && text.ends_with("Then send your message again."),
        "{n}"
    );
    assert_eq!(
        n["args"]["error"],
        "the agent answered with error -32000: Authentication required"
    );

    // Signed in again: the next message goes to the same agent.
    c.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| answered(p, "echo: again")).await;
    assert_eq!(notices(&page).len(), 1, "{page}");
    assert_eq!(
        std::fs::read_to_string(folder.join("stub.pid")).unwrap(),
        pid,
        "the same agent"
    );

    // The same code for the usage limit is not a sign-in.
    c.call_raw("chat.send", json!({"chat": chat, "text": "quota-error"}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| {
        notices(p).len() == 2 && p["meta"]["state"] == "idle"
    })
    .await;
    assert_ne!(notices(&page)[1]["code"], "sign_in_again", "{page}");

    let hub = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    drop(c);
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(hub) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}
