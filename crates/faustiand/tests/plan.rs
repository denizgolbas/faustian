//! A turn's plan is one chat item (`kind: "plan"`, the schema's `PlanItem`): made by the agent's
//! first `plan` update in the turn, changed in place by the next ones; the next turn's plan is a
//! new item.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_proto::generated::types::PlanItem;
use serde_json::{Value, json};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fp")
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

/// Waits until the chat is idle with `agents` agent items; its items.
async fn items_after(c: &HubClient, chat: &str, agents: usize) -> Vec<Value> {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "form": "full"}))
                .await
                .unwrap();
            let items = p["items"].as_array().unwrap().clone();
            let n = items.iter().filter(|i| i["kind"] == "agent").count();
            if n == agents && p["meta"]["state"] == "idle" {
                return items;
            }
        }
    })
    .await
    .expect("the turn ends")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_turns_plan_is_one_item_changed_in_place() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "make-plan"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let items = items_after(&c, &chat, 1).await;
    let kinds: Vec<&str> = items.iter().map(|i| i["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["user", "plan", "agent"]);
    let plan = &items[1];
    assert_eq!(
        plan["rev"], 1,
        "the second plan update changed it in place: {plan}"
    );
    assert_eq!(
        plan["entries"],
        json!([
            {"text": "Read the code", "done": true},
            {"text": "Change it", "done": false},
            {"text": "Test it", "done": false}
        ])
    );
    serde_json::from_value::<PlanItem>(plan.clone()).expect("a PlanItem");

    // The next turn's plan is its own item; the first stays as it was.
    c.call_raw(
        "chat.send",
        json!({"chat": chat, "text": "make-plan again"}),
    )
    .await
    .unwrap();
    let items = items_after(&c, &chat, 2).await;
    let plans: Vec<&Value> = items.iter().filter(|i| i["kind"] == "plan").collect();
    assert_eq!(plans.len(), 2);
    assert_eq!(plans[0], plan);
    assert_eq!(plans[1]["n"], 4, "after the second message");
    stop(c, &root).await;
}
