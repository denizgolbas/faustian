//! A turn that fails for want of balance or credit (HUB-15, v2's `balance` card and its
//! `balanceFree`): the chat shows a card with the agent's own words and the message to send
//! again, and the free model the agent itself lists when it offers one, never a guessed one.
//! `chat.balanceFree` puts that model on and sends the message again; a card with no free model
//! is refused. (Another account is `chat.handover`; the card's answer to it is `chats.rs`'s.)

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_link::LinkError;
use faustian_proto::ErrorCode;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fb")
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

async fn page(c: &HubClient, chat: &str) -> Value {
    c.call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap()
}

fn items(p: &Value) -> Vec<Value> {
    p["items"].as_array().unwrap().clone()
}

/// Waits until `f` holds of the chat's page; that page.
async fn page_until(c: &HubClient, chat: &str, what: &str, f: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = page(c, chat).await;
            if f(&p) {
                return p;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("not in time: {what}"))
}

fn echoed(p: &Value, text: &str) -> bool {
    let echo = format!("echo: {text}");
    p["meta"]["state"] == "idle"
        && items(p)
            .iter()
            .any(|i| i["text"].as_str().is_some_and(|t| t.starts_with(&echo)))
}

fn card(p: &Value) -> Option<Value> {
    items(p).into_iter().rfind(|i| i["kind"] == "balance")
}

async fn start(c: &HubClient, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    page_until(c, &chat, "the first answer", |p| echoed(p, "hello")).await;
    chat
}

/// The chat's model now, as its meta says.
fn model(p: &Value) -> String {
    p["meta"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["id"] == "model")
        .and_then(|o| o["current"].as_str())
        .unwrap_or("")
        .to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_turn_out_of_balance_shows_a_card_and_goes_on_with_the_free_model_the_agent_offers() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();

    // An agent that lists a free model.
    let chat = start(&c, &dir.path().join("with-free")).await;
    c.call_raw("chat.send", json!({"chat": chat, "text": "no-balance now"}))
        .await
        .unwrap();
    let p = page_until(&c, &chat, "a balance card", |p| card(p).is_some()).await;
    let k = card(&p).unwrap();
    assert_eq!(k["state"], "ask", "{k}");
    assert!(
        k["reason"]
            .as_str()
            .is_some_and(|r| r.contains("Insufficient Balance")),
        "the agent's own words: {k}"
    );
    assert_eq!(k["retry"], "no-balance now");
    assert_eq!(
        k["free"],
        json!({"id": "model", "value": "zen-free", "name": "Zen (free)"}),
        "the free model the agent lists"
    );
    assert!(
        !items(&p).iter().any(|i| i["code"] == "turn_failed"),
        "the card, not a bare failure"
    );

    let r = c
        .call_raw("chat.balanceFree", json!({"chat": chat, "item": k["id"]}))
        .await
        .unwrap();
    assert_eq!(r, json!({"chat": chat, "free": true}));
    // The message goes again, on the free model, and is answered.
    let p = page_until(&c, &chat, "the message again", |p| {
        echoed(p, "no-balance now")
    })
    .await;
    assert_eq!(card(&p).unwrap()["state"], "free");
    assert_eq!(model(&p), "zen-free");
    let on: Vec<Value> = items(&p)
        .into_iter()
        .filter(|i| i["code"] == "balance_free_on")
        .collect();
    assert_eq!(on.len(), 1, "{on:?}");
    assert_eq!(on[0]["args"]["name"], "Zen (free)");

    // Answered: not twice.
    let again = c
        .call_raw("chat.balanceFree", json!({"chat": chat, "item": k["id"]}))
        .await;
    assert!(
        matches!(
            &again,
            Err(LinkError::Hub {
                code: Some(ErrorCode::Conflict),
                ..
            })
        ),
        "{again:?}"
    );

    // An agent with no free model: a card without one, and no free model to put on.
    let plain = start(&c, &dir.path().join("plain")).await;
    c.call_raw(
        "chat.send",
        json!({"chat": plain, "text": "no-balance here"}),
    )
    .await
    .unwrap();
    let p = page_until(&c, &plain, "a balance card", |p| card(p).is_some()).await;
    let k = card(&p).unwrap();
    assert!(k.get("free").is_none(), "no free model guessed: {k}");
    let r = c
        .call_raw("chat.balanceFree", json!({"chat": plain, "item": k["id"]}))
        .await;
    assert!(
        matches!(
            &r,
            Err(LinkError::Hub {
                code: Some(ErrorCode::Refused),
                ..
            })
        ),
        "{r:?}"
    );
    assert_eq!(card(&page(&c, &plain).await).unwrap()["state"], "ask");

    let _ = c.call_raw("hub.stop", json!({})).await;
}
