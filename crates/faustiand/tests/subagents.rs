//! A subagent is one chat item (`kind: "subagent"`), changed in place: its title and type, the
//! task handed to it and its report, its state, and its own tool calls inside it; its session's
//! text and usage are not the chat's. The chat's row counts its running subagents, and an agent
//! whose process ends leaves none running.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_proto::generated::types::{ChatSummary, SubagentItem};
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

/// A recorded turn of Claude Code's adapter that runs a subagent
/// (`tests/fixtures/streams/subagent-turn.json`), played by the stand-in. The subagent is one item
/// with its whole title, its type and its two tool calls inside it, running until it reports;
/// its own session's settings (only Haiku, no plan mode), commands, words and usage leave the
/// chat's as they were.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_recorded_subagent_turn_is_one_box_and_leaves_the_chats_settings_as_they_were() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "commands?"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let before = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle"
            && p["meta"]["commands"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
    })
    .await["meta"]
        .clone();
    let choices = |meta: &Value, id: &str| -> Vec<String> {
        meta["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["id"] == id)
            .map(|o| {
                o["choices"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|c| c["value"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    assert!(
        choices(&before, "mode").contains(&"plan".to_string()),
        "{before}"
    );
    assert_eq!(choices(&before, "model"), ["default", "opus", "haiku"]);

    c.call_raw(
        "chat.send",
        json!({"chat": chat, "text": "play-subagent-start"}),
    )
    .await
    .unwrap();
    let title = "Map every caller of the hub's start path across all of the crates";
    let p = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle"
            && items(p, "subagent").any(|s| s["tools"].as_array().map(Vec::len) == Some(2))
    })
    .await;
    let s = items(&p, "subagent").next().unwrap();
    assert_eq!(s["title"], title, "its whole title");
    assert_eq!(s["agentType"], "general-purpose");
    assert_eq!(s["state"], "running");
    assert_eq!(
        s["prompt"],
        "Find every place that starts the hub, and say which crate each is in."
    );
    let tools: Vec<(&Value, &Value)> = s["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (&t["toolId"], &t["status"]))
        .collect();
    assert_eq!(
        tools,
        [
            (&json!("toolu_rec_grep"), &json!("completed")),
            (&json!("toolu_rec_read"), &json!("pending"))
        ]
    );
    // The chat's own: its settings, its commands, no usage, none of the subagent's words.
    for k in ["options", "commands"] {
        assert_eq!(p["meta"][k], before[k], "{k}: the subagent's are its own");
    }
    assert!(p["meta"].get("usage").is_none(), "{}", p["meta"]);
    assert!(
        !p["items"].as_array().unwrap().iter().any(|i| i["text"]
            .as_str()
            .is_some_and(|t| t.contains("Looking for"))),
        "{p}"
    );
    let top: Vec<&Value> = items(&p, "tool").map(|t| &t["toolId"]).collect();
    assert_eq!(
        top,
        [&json!("toolu_rec_task")],
        "the Task call is the chat's"
    );
    assert_eq!(row(&c, &chat).await["subagents"], 1);

    c.call_raw(
        "chat.send",
        json!({"chat": chat, "text": "play-subagent-end"}),
    )
    .await
    .unwrap();
    let p = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && items(p, "subagent").any(|s| s["state"] == "completed")
    })
    .await;
    let subs: Vec<&Value> = items(&p, "subagent").collect();
    assert_eq!(subs.len(), 1, "still one item");
    assert_eq!(subs[0]["title"], title);
    assert_eq!(
        subs[0]["report"],
        "Two callers: the app's hub start and the CLI's."
    );
    assert_eq!(subs[0]["stopReason"], "end_turn");
    assert!(
        subs[0]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["status"] == "completed"),
        "{}",
        subs[0]
    );
    serde_json::from_value::<SubagentItem>(subs[0].clone()).expect("a SubagentItem");
    for k in ["options", "commands"] {
        assert_eq!(p["meta"][k], before[k], "{k}");
    }
    assert_eq!(row(&c, &chat).await["subagents"], 0);
    stop(c, &root).await;
}
