//! The most a message the user writes may have (plan/18's `chat.draftMax`, 100,000 characters
//! unless set, v2's `DRAFT_MAX`): `chat.send`'s text and `agent.start`'s prompt. The hub reads it
//! each time, so a `limits.set` applies at once; a longer message is refused, its words naming
//! the limit (`message_too_long {length, max, setting}`), and nothing of it is shown or cut
//! short. Only a scratch data root and the stand-in agent.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::time::Duration;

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
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends");
}

/// The chat's page once `want` holds of it.
async fn page_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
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

/// The lengths of the chat's user items, in characters.
fn users(p: &Value) -> Vec<usize> {
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "user")
        .map(|i| i["text"].as_str().unwrap_or("").chars().count())
        .collect()
}

/// How the hub refused a call: its BAD_ARGS detail and its words.
fn refusal(r: Result<Value, faustian_link::LinkError>) -> (Value, String) {
    match r {
        Err(e @ faustian_link::LinkError::Hub { .. }) => {
            let words = e.to_string();
            let faustian_link::LinkError::Hub { code, detail, .. } = e else {
                unreachable!()
            };
            assert_eq!(code, Some(faustian_proto::ErrorCode::BadArgs), "{words}");
            (Value::Object(detail.expect("a detail")), words)
        }
        other => panic!("refused as BAD_ARGS, not {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_message_longer_than_chat_draft_max_is_refused_naming_it_and_a_set_applies_at_once() {
    let dir = tempfile::Builder::new()
        .prefix("fdm")
        .tempdir_in(if cfg!(unix) {
            std::path::PathBuf::from("/tmp")
        } else {
            std::env::temp_dir()
        })
        .unwrap();
    let dir = guard::Scratch::new(dir);
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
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
    page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && users(p).len() == 1
    })
    .await;

    // The registry's least, set as the user sets it.
    c.call_raw(
        "limits.set",
        json!({"key": "chat.draftMax", "value": 10_000}),
    )
    .await
    .unwrap();
    let long = "ş".repeat(10_001);
    let want = json!({"code": "message_too_long",
        "args": {"length": 10_001, "max": 10_000, "setting": "chat.draftMax"}});
    let (detail, words) = refusal(
        c.call_raw("chat.send", json!({"chat": chat, "text": long}))
            .await,
    );
    assert_eq!(detail, want, "{words}");
    assert!(words.contains("chat.draftMax"), "{words}");
    let (detail, words) = refusal(
        c.call_raw(
            "agent.start",
            json!({"account": "claude", "folder": work.to_string_lossy(), "prompt": long}),
        )
        .await,
    );
    assert_eq!(detail, want, "{words}");
    // Nothing of it shown, and no chat started for it.
    let p = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(users(&p), vec![5], "{:?}", p["items"]);
    let chats = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(chats.as_array().map(Vec::len), Some(1), "{chats}");

    // A larger most, at once: the same message goes, whole.
    c.call_raw(
        "limits.set",
        json!({"key": "chat.draftMax", "value": 20_000}),
    )
    .await
    .unwrap();
    c.call_raw("chat.send", json!({"chat": chat, "text": long}))
        .await
        .unwrap();
    page_until(&c, &chat, |p| users(p) == vec![5, 10_001]).await;

    // Unless set: v2's 100,000.
    c.call_raw("limits.reset", json!({"key": "chat.draftMax"}))
        .await
        .unwrap();
    let (detail, words) = refusal(
        c.call_raw(
            "chat.send",
            json!({"chat": chat, "text": "a".repeat(100_001)}),
        )
        .await,
    );
    assert_eq!(
        detail,
        json!({"code": "message_too_long",
            "args": {"length": 100_001, "max": 100_000, "setting": "chat.draftMax"}}),
        "{words}"
    );
    stop(c, &root).await;
}
