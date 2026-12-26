//! `chat.rename`: a chat gets another nickname (trimmed), the chat list says so at once, it is
//! saved with the chat, and it is no activity. A nickname or key another chat has is refused,
//! in `agent.start` too, so a nickname names one chat.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, LinkError, StreamItem, Subscription};
use faustian_proto::ErrorCode;
use serde_json::{Map, Value, json};
use std::time::Duration;

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fn")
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

    // Saved with the chat: a new hub has the new name.
    drop(events);
    stop(c, &root).await;
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(list[0]["nickname"], "Notes");
    stop(c, &root).await;
}
