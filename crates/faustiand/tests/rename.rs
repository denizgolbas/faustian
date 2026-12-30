//! `chat.rename`: a chat gets another nickname (trimmed), the chat list says so at once, it is
//! saved with the chat, and it is no activity. A nickname or key another chat has is refused,
//! in `agent.start` too, so a nickname names one chat.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, LinkError, StreamItem, Subscription};
use faustian_proto::ErrorCode;
use serde_json::{Map, Value, json};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fn")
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

/// Reads `chat.list` events until `want` holds for the list; that list.
async fn list_until(events: &mut EventStream, want: impl Fn(&[Value]) -> bool) -> Vec<Value> {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on") {
                let list = ev.data["list"].as_array().cloned().unwrap_or_default();
                if want(&list) {
                    return list;
                }
            }
        }
    })
    .await
    .expect("in time")
}

fn code(r: Result<Value, LinkError>) -> Option<ErrorCode> {
    match r {
        Err(LinkError::Hub { code, .. }) => code,
        other => panic!("expected the hub's error, got {other:?}"),
    }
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_is_renamed_and_keeps_its_name() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (_, mut events) = c.subscribe(Subscription::events(Map::new())).await.unwrap();
    let start = |nickname: Option<&str>| {
        let mut args = json!({"account": "claude", "folder": folder.to_string_lossy()});
        if let Some(n) = nickname {
            args["nickname"] = json!(n);
        }
        c.call_raw("agent.start", args)
    };
    start(None).await.unwrap();
    start(Some("Docs")).await.unwrap();
    let idle = |l: &[Value]| l.len() == 2 && l.iter().all(|r| r["state"] == "idle");
    let before = list_until(&mut events, idle).await;

    let renamed = c
        .call_raw(
            "chat.rename",
            json!({"chat": "Chat 1", "nickname": "  Notes "}),
        )
        .await
        .unwrap();
    assert_eq!(renamed, json!({"chat": "hub:1", "nickname": "Notes"}));
    let after = list_until(&mut events, |l| {
        l.iter()
            .any(|r| r["key"] == "hub:1" && r["nickname"] == "Notes")
    })
    .await;
    assert_eq!(
        after[0]["lastActivity"], before[0]["lastActivity"],
        "a name is no activity"
    );
    let page = c
        .call_raw("chat.page", json!({"chat": "Notes"}))
        .await
        .unwrap();
    assert_eq!(page["meta"]["nickname"], "Notes", "found by its new name");
    // Its own name again is no conflict.
    c.call_raw("chat.rename", json!({"chat": "hub:1", "nickname": "Notes"}))
        .await
        .unwrap();

    for taken in ["Docs", "hub:2"] {
        assert_eq!(
            code(
                c.call_raw("chat.rename", json!({"chat": "hub:1", "nickname": taken}))
                    .await
            ),
            Some(ErrorCode::Conflict),
            "{taken} is another chat's"
        );
    }
    assert_eq!(code(start(Some("Notes")).await), Some(ErrorCode::Conflict));
    assert_eq!(
        code(
            c.call_raw("chat.rename", json!({"chat": "hub:1", "nickname": "  "}))
                .await
        ),
        Some(ErrorCode::BadArgs)
    );
    assert_eq!(
        code(
            c.call_raw("chat.rename", json!({"chat": "hub:9", "nickname": "X"}))
                .await
        ),
        Some(ErrorCode::NotFound)
    );

    // The title its agent gives it is said beside its name, which stays.
    c.call_raw("chat.send", json!({"chat": "hub:1", "text": "titled"}))
        .await
        .unwrap();
    let titled = list_until(&mut events, |l| {
        l.iter()
            .any(|r| r["key"] == "hub:1" && r["agentTitle"] == "Fix the login page")
    })
    .await;
    assert_eq!(titled[0]["nickname"], "Notes", "{titled:?}");
    let page = c
        .call_raw("chat.page", json!({"chat": "hub:1"}))
        .await
        .unwrap();
    assert_eq!(
        (&page["meta"]["nickname"], &page["meta"]["agentTitle"]),
        (&json!("Notes"), &json!("Fix the login page"))
    );

    // Saved with the chat: a new hub has the new name, and the agent's title.
    drop(events);
    stop(c, &root).await;
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(list[0]["nickname"], "Notes");
    assert_eq!(list[0]["agentTitle"], "Fix the login page");
    stop(c, &root).await;
}

async fn start_in(c: &HubClient, folder: &std::path::Path) -> Value {
    c.call_raw(
        "agent.start",
        json!({"account": "claude", "folder": folder.to_string_lossy()}),
    )
    .await
    .unwrap()
}

/// A new chat without a nickname is named in the language the app started the hub with
/// (`FAUSTIAN_LANG`): `Sohbet N` in Turkish, else `Chat N`; the name is kept as it is, so
/// another chat cannot take it and it is found by it. A chat named before keeps its name in a
/// hub started in another language.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_chat_is_named_in_the_language_the_hub_was_started_in() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let in_lang = |lang: Option<&str>| {
        let mut o = opts(&root);
        if let Some(l) = lang {
            o.starter.program = o.starter.program.take().map(|p| p.env("FAUSTIAN_LANG", l));
        }
        o
    };

    let c = HubClient::connect(in_lang(Some("tr"))).await.unwrap();
    let first = start_in(&c, &folder).await;
    let page = c
        .call_raw("chat.page", json!({"chat": "Sohbet 1"}))
        .await
        .unwrap();
    assert_eq!(page["meta"]["nickname"], "Sohbet 1", "{first}");
    let second = start_in(&c, &folder).await["chat"].clone();
    assert_eq!(
        code(
            c.call_raw(
                "chat.rename",
                json!({"chat": second, "nickname": "Sohbet 1"})
            )
            .await
        ),
        Some(ErrorCode::Conflict),
        "one name, one chat"
    );
    stop(c, &root).await;

    // Another language: the chats there keep their names, a new one is named in it.
    let c = HubClient::connect(in_lang(None)).await.unwrap();
    let third = start_in(&c, &folder).await["chat"].clone();
    let names: Vec<(String, String)> = c
        .call_raw("chats.list", json!({}))
        .await
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["key"].as_str().unwrap().to_string(),
                r["nickname"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        names,
        [
            ("hub:1".to_string(), "Sohbet 1".to_string()),
            ("hub:2".to_string(), "Sohbet 2".to_string()),
            (third.as_str().unwrap().to_string(), "Chat 3".to_string()),
        ]
    );
    stop(c, &root).await;
}

/// The hub's own socket finds a chat as v2 did: by its key, by its whole nickname in any case,
/// or by its nickname's last word. A word two chats share names both, with their keys, and finds
/// neither; a name no chat has is not found.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_is_found_by_its_nicknames_last_word_and_a_shared_word_names_both() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (_, mut events) = c.subscribe(Subscription::events(Map::new())).await.unwrap();
    for nickname in ["Deli Recep", "Uzun Recep", "Kara Temel"] {
        c.call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "nickname": nickname}),
        )
        .await
        .unwrap();
    }
    list_until(&mut events, |l| {
        l.len() == 3 && l.iter().all(|r| r["state"] == "idle")
    })
    .await;
    let nickname = |page: Value| page["meta"]["nickname"].clone();

    for (name, want) in [
        ("hub:2", "Uzun Recep"),
        ("  deli recep ", "Deli Recep"),
        ("temel", "Kara Temel"),
    ] {
        let page = c.call_raw("chat.page", json!({"chat": name})).await;
        assert_eq!(nickname(page.unwrap()), want, "{name:?}");
    }
    match c.call_raw("chat.page", json!({"chat": "Recep"})).await {
        Err(LinkError::Hub {
            code: Some(ErrorCode::Ambiguous),
            message,
            ..
        }) => {
            for named in ["Deli Recep (hub:1)", "Uzun Recep (hub:2)"] {
                assert!(message.contains(named), "{named} in {message:?}");
            }
        }
        other => panic!("ambiguous, not {other:?}"),
    }
    assert_eq!(
        code(
            c.call_raw("chat.send", json!({"chat": "Recep", "text": "hi"}))
                .await
        ),
        Some(ErrorCode::Ambiguous),
        "a send by a shared word goes to neither"
    );
    assert_eq!(
        code(c.call_raw("chat.page", json!({"chat": "Nobody"})).await),
        Some(ErrorCode::NotFound)
    );
    drop(events);
    stop(c, &root).await;
}
