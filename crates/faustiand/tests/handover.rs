//! `chat.handover`: a chat's work goes on in a new chat with another account, started from the
//! old chat's transcript; the two link to each other, and the links are saved.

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

fn bad_args(r: &Result<Value, faustian_link::LinkError>) -> bool {
    matches!(
        r,
        Err(faustian_link::LinkError::Hub {
            code: Some(faustian_proto::ErrorCode::BadArgs),
            ..
        })
    )
}

#[tokio::test]
async fn a_chat_handed_over_goes_on_with_another_account_from_its_transcript() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "fix the login page"}),
        )
        .await
        .unwrap();
    let old = r["chat"].as_str().unwrap().to_string();
    let old_name = r["nickname"].as_str().unwrap().to_string();
    page_until(&c, &old, |p| {
        p["meta"]["state"] == "idle"
            && p["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["text"] == "echo: fix the login page")
    })
    .await;

    // Not to its own account; not a chat with nothing in it.
    let r = c
        .call_raw("chat.handover", json!({"chat": old, "account": "claude"}))
        .await;
    assert!(bad_args(&r), "{r:?}");
    let empty = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    let r = c
        .call_raw("chat.handover", json!({"chat": empty, "account": "other"}))
        .await;
    assert!(bad_args(&r), "{r:?}");

    let r = c
        .call_raw("chat.handover", json!({"chat": old, "account": "other"}))
        .await
        .unwrap();
    serde_json::from_value::<faustian_proto::generated::ops::ChatHandoverData>(r.clone()).unwrap();
    assert_eq!((&r["state"], &r["from"]), (&json!("starting"), &json!(old)));
    let new = r["chat"].as_str().unwrap().to_string();
    let new_name = r["nickname"].as_str().unwrap().to_string();

    // The new chat: a notice of where it came from, then the transcript as its first message,
    // which its agent works on.
    let page = page_until(&c, &new, |p| {
        p["meta"]["state"] == "idle"
            && p["items"].as_array().unwrap().iter().any(|i| {
                i["kind"] == "agent"
                    && i["text"]
                        .as_str()
                        .unwrap()
                        .starts_with("echo: You are taking over work")
            })
    })
    .await;
    let items = page["items"].as_array().unwrap();
    assert_eq!(items[0]["kind"], "notice");
    assert_eq!(
        items[0]["text"],
        format!("Taken over from {old_name} (claude): fix the login page")
    );
    assert_eq!(
        (&items[0]["code"], &items[0]["args"]),
        (
            &json!("handed_from"),
            &json!({"name": old_name, "account": "claude", "title": "fix the login page"})
        )
    );
    let prompt = items[1]["text"].as_str().unwrap();
    assert_eq!(items[1]["kind"], "user");
    assert!(
        prompt.ends_with("USER: fix the login page\n\nAGENT: echo: fix the login page"),
        "{prompt}"
    );
    let meta = &page["meta"];
    assert_eq!(meta["account"], "other");
    assert_eq!(meta["cwd"], folder.to_string_lossy().as_ref());
    assert_eq!(
        meta["handedFrom"],
        json!({"chat": old, "name": old_name, "title": "fix the login page", "account": "claude"})
    );
    serde_json::from_value::<faustian_proto::generated::types::ChatMeta>(meta.clone()).unwrap();
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    let row = list
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == new)
        .cloned()
        .expect("the new chat is listed");
    assert_eq!(row["title"], "fix the login page", "the work's title");

    // The old chat says where its work went.
    let to = json!({"chat": new, "name": new_name, "account": "other"});
    let page = page_until(&c, &old, |p| p["meta"]["handedTo"] == to).await;
    let last = page["items"].as_array().unwrap().last().cloned().unwrap();
    assert_eq!(
        (&last["kind"], &last["text"]),
        (
            &json!("notice"),
            &json!(format!(
                "Handed over to other ({new_name}). This chat closes once {new_name} is at \
                 work; it stays in the history."
            ))
        )
    );
    assert_eq!(
        (&last["code"], &last["args"]),
        (
            &json!("handed_to"),
            &json!({"account": "other", "name": new_name})
        )
    );
    assert_eq!(page["meta"]["state"], "idle");

    // The new chat's first turn ended well: the old one closes, to the history.
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let history = c.call_raw("chats.history", json!({})).await.unwrap();
            if history.as_array().unwrap().iter().any(|r| r["key"] == old) {
                return;
            }
        }
    })
    .await
    .expect("the old chat closes");
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    let open: Vec<&Value> = list.as_array().unwrap().iter().map(|r| &r["key"]).collect();
    assert!(!open.contains(&&json!(old)), "{open:?}");
    assert!(open.contains(&&json!(new)), "{open:?}");

    // Both links are saved: a later hub has them.
    stop(c, &root).await;
    let c = HubClient::connect(opts(&root)).await.unwrap();
    page_until(&c, &new, |p| p["meta"]["handedFrom"]["chat"] == old).await;
    page_until(&c, &old, |p| p["meta"]["handedTo"] == to).await;
    stop(c, &root).await;
}

#[tokio::test]
async fn a_chat_whose_new_chat_did_not_get_going_stays_open_and_says_so() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // The stand-in fails session/new here: the old chat failed too, its message kept.
    let folder = dir.path().join("no-session");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "go on"}),
        )
        .await
        .unwrap();
    let old = r["chat"].as_str().unwrap().to_string();
    page_until(&c, &old, |p| p["meta"]["state"] == "failed").await;
    let r = c
        .call_raw("chat.handover", json!({"chat": old, "account": "other"}))
        .await
        .unwrap();
    let new_name = r["nickname"].as_str().unwrap().to_string();
    let want = format!("{new_name} did not get going, so this chat stays open.");
    page_until(&c, &old, |p| {
        p["items"].as_array().unwrap().iter().any(|i| {
            i["kind"] == "notice"
                && i["text"] == want
                && i["code"] == "handover_failed"
                && i["args"] == json!({"name": new_name})
        })
    })
    .await;
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    assert!(
        list.as_array().unwrap().iter().any(|r| r["key"] == old),
        "the old chat is still open"
    );
    stop(c, &root).await;
}
