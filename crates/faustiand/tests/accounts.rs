//! `accounts.list` for the new agent dialog: each account's plan (from its sign-in), how many of
//! its chats are at work, and the model and effort choices a new agent of it can start on, from
//! the settings its agents offered last (kept when they end; another account's when it has none);
//! and the name, colour and group Faustian 2's card of it gives it.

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

async fn account(c: &HubClient, id: &str) -> Value {
    let r = c.call_raw("accounts.list", json!({})).await.unwrap();
    r["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == id)
        .unwrap_or_else(|| panic!("account {id} in {r}"))
        .clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_account_says_its_plan_its_agents_at_work_and_what_a_new_one_can_run_on() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("with-effort");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "slow"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    meta_until(&c, &chat, |m| m["state"] == "running").await;

    let a = account(&c, "claude").await;
    assert_eq!(a["running"], 1, "its chat is in a turn");
    assert_eq!(
        a["models"],
        json!([{"value": "default", "name": "Default (recommended)"},
            {"value": "opus", "name": "Opus"}, {"value": "haiku", "name": "Haiku"}])
    );
    assert_eq!(a["model"], "default");
    assert_eq!(
        a["levels"],
        json!([{"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"},
            {"value": "high", "name": "High"}])
    );
    assert_eq!(a["level"], "medium");
    assert!(a.get("plan").is_none(), "no plan said");

    // The plan its sign-in names.
    std::fs::write(
        root.path().join("accounts/claude/.claude.json"),
        r#"{"oauthAccount": {"accountUuid": "0", "planDisplayName": "Claude Max"}}"#,
    )
    .unwrap();
    assert_eq!(account(&c, "claude").await["plan"], "Claude Max");

    // Stopped, then closed: none at work, the choices kept.
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    meta_until(&c, &chat, |m| m["state"] == "idle").await;
    assert_eq!(account(&c, "claude").await["running"], 0);
    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    let a = account(&c, "claude").await;
    assert_eq!(a["running"], 0);
    assert_eq!(
        a["models"].as_array().unwrap().len(),
        3,
        "kept after the agent ended"
    );
    assert_eq!(a["level"], "medium");

    // An account with no chat yet offers another account's choices.
    std::fs::create_dir_all(root.path().join("accounts/work")).unwrap();
    let w = account(&c, "work").await;
    assert_eq!(w["running"], 0);
    assert_eq!(w["models"], a["models"]);
    assert_eq!(w["levels"], a["levels"]);
    stop(c, &root).await;
}

#[tokio::test]
async fn an_account_whose_last_turn_hit_its_limit_says_so_until_a_turn_ends_well() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(root.path().join("accounts/other")).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hit-limit"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let meta = meta_until(&c, &chat, |m| m["outcome"] == "limit").await;
    let a = account(&c, "claude").await;
    assert_eq!(a["limit"], true);
    assert_eq!(
        a["resetsAt"], meta["resetsAt"],
        "when the agent said it opens"
    );
    assert!(a["resetsAt"].as_i64().unwrap() > 0);
    let o = account(&c, "other").await;
    assert!(
        o.get("limit").is_none(),
        "another account is not at its limit"
    );

    // A later turn of the account that ends well: no longer at its limit.
    c.call_raw("chat.send", json!({"chat": chat, "text": "hello"}))
        .await
        .unwrap();
    meta_until(&c, &chat, |m| m["outcome"] == "done").await;
    let a = account(&c, "claude").await;
    assert!(a.get("limit").is_none(), "{a}");
    assert!(a.get("resetsAt").is_none(), "{a}");

    // A limit that has already opened again (the agent said a time now past) is none.
    c.call_raw("chat.send", json!({"chat": chat, "text": "quota-error"}))
        .await
        .unwrap();
    meta_until(&c, &chat, |m| m["outcome"] == "limit").await;
    assert!(account(&c, "claude").await.get("limit").is_none());
    stop(c, &root).await;
}

/// Faustian 2's account cards (`accounts.json` in the data root, as v2 writes it): an account's
/// row says its card's name, colour, group and default model; its card's `directory` is not
/// followed; another tool's card and a folder with no card are as they were.
#[tokio::test]
async fn v2s_account_cards_name_and_colour_the_accounts() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    for id in ["claude-work", "claude-plain"] {
        std::fs::create_dir_all(root.path().join("accounts").join(id)).unwrap();
    }
    std::fs::write(
        root.path().join("accounts.json"),
        serde_json::to_vec_pretty(&json!([
            {"id": "claude-work", "tool": "claude", "label": "Work",
                "directory": "~/.faustian/accounts/claude-work", "isDefault": false,
                "color": "#c96442", "group": "Client A", "defaultModel": "opus"},
            {"id": "codex-default", "tool": "codex", "label": "Codex",
                "directory": "~/.codex", "isDefault": true},
        ]))
        .unwrap(),
    )
    .unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let w = account(&c, "claude-work").await;
    assert_eq!(
        (&w["label"], &w["color"], &w["group"], &w["defaultModel"]),
        (
            &json!("Work"),
            &json!("#c96442"),
            &json!("Client A"),
            &json!("opus")
        )
    );
    assert!(w.get("directory").is_none(), "its folder is the root's");
    let p = account(&c, "claude-plain").await;
    assert_eq!(p["label"], "claude-plain", "no card: its folder's name");
    assert!(p.get("color").is_none() && p.get("group").is_none());
    let r = c.call_raw("accounts.list", json!({})).await.unwrap();
    assert_eq!(
        r["accounts"].as_array().unwrap().len(),
        2,
        "the Codex card has no folder: {r}"
    );
    stop(c, &root).await;
}
