//! `chat.handover`: a chat's work goes on in a new chat with another account, started from the
//! old chat's transcript, or from a summary (its own agent writes it; when its account is at
//! its limit, the new chat summarizes the transcript itself); the two link to each other, the
//! links are saved, and the new chat says which way it was handed over.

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
    // Which way it was handed over, for the user.
    assert_eq!(
        (&items[1]["code"], &items[1]["args"]),
        (
            &json!("handover_way"),
            &json!({"way": "transcript", "reason": "", "name": old_name})
        )
    );
    let prompt = items[2]["text"].as_str().unwrap();
    assert_eq!(items[2]["kind"], "user");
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

/// The chat's notice with `code`, once there.
async fn notice_of(c: &HubClient, chat: &str, code: &str) -> Value {
    let page = page_until(c, chat, |p| {
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["code"] == code)
    })
    .await;
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["code"] == code)
        .cloned()
        .unwrap()
}

/// The new chat's first message (the user item after its notices), once its agent answered it.
async fn first_message(c: &HubClient, chat: &str) -> String {
    let page = page_until(c, chat, |p| {
        p["meta"]["state"] == "idle"
            && p["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["kind"] == "agent")
    })
    .await;
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "user")
        .and_then(|i| i["text"].as_str())
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn a_chat_handed_over_with_a_summary_says_who_wrote_it() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let start = |prompt: &'static str| {
        let c = &c;
        let folder = folder.to_string_lossy().into_owned();
        async move {
            let r = c
                .call_raw(
                    "agent.start",
                    json!({"account": "claude", "folder": folder, "prompt": prompt}),
                )
                .await
                .unwrap();
            let key = r["chat"].as_str().unwrap().to_string();
            let name = r["nickname"].as_str().unwrap().to_string();
            page_until(c, &key, |p| {
                p["meta"]["state"] == "idle"
                    && p["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|i| i["kind"] == "agent")
            })
            .await;
            (key, name)
        }
    };
    let hand = |chat: &str, way: &str| {
        let c = &c;
        let args = json!({"chat": chat, "account": "other", "way": way});
        async move { c.call_raw("chat.handover", args).await }
    };

    // A way it does not know: refused.
    let (old, old_name) = start("fix the login page").await;
    assert!(bad_args(&hand(&old, "both").await));

    // Its own agent writes the summary, in a turn the old chat shows (not a message of the
    // user's: it is labeled, and the chat still closes); the new chat goes on from it.
    let r = hand(&old, "summary").await.unwrap();
    let new = r["chat"].as_str().unwrap().to_string();
    let way = notice_of(&c, &new, "handover_way").await;
    assert_eq!(
        way["args"],
        json!({"way": "summary", "reason": "", "name": old_name})
    );
    assert_eq!(
        way["text"],
        format!("The handover is a summary {old_name} wrote.")
    );
    let first = first_message(&c, &new).await;
    assert!(
        first.contains("It wrote this handover")
            && first.contains("echo: This chat is being handed over to another agent"),
        "{first}"
    );
    let page = page_until(&c, &old, |_| true).await;
    let asked = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "user" && i["label"] == "Handover")
        .cloned()
        .expect("the request, labeled");
    assert!(
        asked["text"]
            .as_str()
            .unwrap()
            .starts_with("This chat is being handed over")
    );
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
    .expect("the old chat closes once the new one is at work");

    // Its account at its limit: it cannot write one; the new chat summarizes the transcript,
    // and nothing is asked of the old chat.
    let (limited, limited_name) = start("hit-limit").await;
    let r = hand(&limited, "summary").await.unwrap();
    let new = r["chat"].as_str().unwrap().to_string();
    let way = notice_of(&c, &new, "handover_way").await;
    assert_eq!(
        way["args"],
        json!({"way": "summary_by_next", "reason": "limit", "name": limited_name})
    );
    let first = first_message(&c, &new).await;
    assert!(
        first.contains("could not write a handover")
            && first.contains("First write a short summary")
            && first.contains("USER: hit-limit"),
        "{first}"
    );
    let page = page_until(&c, &limited, |_| true).await;
    assert!(
        !page["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["label"] == "Handover"),
        "nothing asked of a chat at its limit"
    );

    // Its agent gone: the new chat summarizes the transcript, and the old chat's words in it
    // ("exit") are no cue for the stand-in: the new chat's agent answers and lives on.
    let (failed, failed_name) = start("hello").await;
    c.call_raw("chat.send", json!({"chat": failed, "text": "exit"}))
        .await
        .unwrap();
    page_until(&c, &failed, |p| p["meta"]["state"] == "failed").await;
    let r = hand(&failed, "summary").await.unwrap();
    let new = r["chat"].as_str().unwrap().to_string();
    let way = notice_of(&c, &new, "handover_way").await;
    assert_eq!(
        way["args"],
        json!({"way": "summary_by_next", "reason": "failed", "name": failed_name})
    );
    let first = first_message(&c, &new).await;
    assert!(first.contains("USER: exit"), "{first}");
    let page = page_until(&c, &new, |p| p["meta"]["state"] == "idle").await;
    assert!(
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["kind"] == "agent"
                && i["text"]
                    .as_str()
                    .is_some_and(|t| t.starts_with("echo: You are taking over"))),
        "{page}"
    );

    // At work: a summary waits for its turn to end; refused, saying so.
    let (busy, _) = start("hello").await;
    c.call_raw("chat.send", json!({"chat": busy, "text": "slow"}))
        .await
        .unwrap();
    page_until(&c, &busy, |p| p["meta"]["state"] == "running").await;
    match hand(&busy, "summary").await {
        Err(faustian_link::LinkError::Hub {
            code: Some(faustian_proto::ErrorCode::BadArgs),
            detail,
            ..
        }) => assert_eq!(
            Value::Object(detail.expect("a detail")),
            json!({"code": "handover_busy", "args": {}})
        ),
        other => panic!("refused as BAD_ARGS, not {other:?}"),
    }
    stop(c, &root).await;
}
