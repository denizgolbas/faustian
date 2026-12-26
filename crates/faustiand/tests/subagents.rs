//! A subagent is one chat item (`kind: "subagent"`), changed in place: its title and type, the
//! task handed to it and its report, its state, and its own tool calls inside it; its session's
//! text and usage are not the chat's. The chat's row counts its running subagents, and an agent
//! whose process ends leaves none running.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_proto::generated::types::{ChatSummary, SubagentItem};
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

/// The chat's row in chats.list.
async fn row(c: &HubClient, chat: &str) -> Value {
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    list.as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == chat)
        .expect("its row")
        .clone()
}

fn items<'a>(p: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(move |i| i["kind"] == kind)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_subagent_is_one_item_with_its_tool_calls_inside() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "run-subagent"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let p = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && items(p, "subagent").count() == 1
    })
    .await;

    let subs: Vec<&Value> = items(&p, "subagent").collect();
    assert_eq!(subs.len(), 1, "one item for the subagent");
    let s = subs[0];
    assert_eq!(s["subId"], "sub-1");
    assert_eq!(s["title"], "Find the start");
    assert_eq!(s["agentType"], "Explore");
    assert_eq!(s["state"], "completed");
    assert_eq!(s["stopReason"], "end_turn");
    assert_eq!(s["prompt"], "Find where the hub starts");
    assert_eq!(s["report"], "It starts in main.rs");
    let tools = s["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 1, "its tool call, once, inside it");
    assert_eq!(tools[0]["toolId"], "toolu_sub_read");
    assert_eq!(tools[0]["status"], "completed", "its update found it");
    assert_eq!(tools[0]["name"], "Read");
    assert_eq!(tools[0]["input"], "src/main.rs");
    serde_json::from_value::<SubagentItem>(s.clone()).expect("a SubagentItem");

    // The Task tool call stays the chat's; the subagent's own does not show beside it.
    let top: Vec<&Value> = items(&p, "tool").map(|t| &t["toolId"]).collect();
    assert_eq!(top, [&json!("toolu_task")]);
    // The subagent's text and usage are its own.
    assert!(
        !p["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["text"].as_str().is_some_and(|t| t.contains("own words"))),
        "{p}"
    );
    assert!(p["meta"].get("usage").is_none(), "{}", p["meta"]);
    let r = row(&c, &chat).await;
    assert_eq!(r["subagents"], 0, "none runs");
    serde_json::from_value::<ChatSummary>(r).expect("a ChatSummary");

    // One left running is counted in the row, and the agent's end ends it.
    c.call_raw(
        "chat.send",
        json!({"chat": chat, "text": "run-subagent leave-running"}),
    )
    .await
    .unwrap();
    let p = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && items(p, "subagent").count() == 2
    })
    .await;
    let s = items(&p, "subagent").last().unwrap();
    assert_eq!(s["subId"], "sub-2");
    assert_eq!(s["state"], "running");
    assert_eq!(s["tools"][0]["status"], "pending");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(5), async {
        while row(&c, &chat).await["subagents"] != 1 {
            check.tick().await;
        }
    })
    .await
    .expect("the row counts the running one");

    c.call_raw("chat.send", json!({"chat": chat, "text": "exit"}))
        .await
        .unwrap();
    let p = page_until(&c, &chat, |p| p["meta"]["state"] == "failed").await;
    let s = items(&p, "subagent").last().unwrap();
    assert_eq!(s["state"], "failed");
    assert_eq!(s["stopReason"], "exited");
    let first = items(&p, "subagent").next().unwrap();
    assert_eq!(
        first["state"], "completed",
        "an ended one stays as it ended"
    );
    assert_eq!(row(&c, &chat).await["subagents"], 0);
    stop(c, &root).await;
}
