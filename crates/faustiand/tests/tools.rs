//! A tool call is one chat item (`kind: "tool"`, the schema's `ToolItem`): made by the agent's
//! `tool_call`, changed in place by each `tool_call_update` (same item, its `rev` up), with what
//! it works on, its note, where, its diffs and its output (the console fence taken off).

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_proto::generated::types::ToolItem;
use serde_json::json;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("ft")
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tool_call_is_one_item_changed_in_place() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "run-tools"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let page = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "form": "full"}))
                .await
                .unwrap();
            let done = p["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["kind"] == "agent");
            if done && p["meta"]["state"] == "idle" {
                return p;
            }
        }
    })
    .await
    .expect("the turn ends");
    let items = page["items"].as_array().unwrap();
    let kinds: Vec<&str> = items.iter().map(|i| i["kind"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        ["user", "tool", "tool", "agent"],
        "one item per tool call, no notices"
    );

    let ls = &items[1];
    assert_eq!(ls["rev"], 2, "two updates, in place: {ls}");
    assert_eq!(
        (&ls["toolId"], &ls["toolKind"], &ls["status"], &ls["name"]),
        (
            &json!("toolu_ls"),
            &json!("execute"),
            &json!("completed"),
            &json!("Bash")
        )
    );
    assert_eq!(
        (&ls["input"], &ls["note"], &ls["output"]),
        (
            &json!("ls -la"),
            &json!("List the files"),
            &json!("file-a\nfile-b")
        )
    );
    assert_eq!(ls["title"], "`ls -la`");
    // When it ended, after it began: how long it took.
    let (began, ended) = (ls["time"].as_u64().unwrap(), ls["endedAt"].as_u64());
    assert!(ended.is_some_and(|e| e >= began), "{ls}");

    let edit = &items[2];
    assert_eq!(
        (&edit["toolKind"], &edit["status"], &edit["input"]),
        (
            &json!("edit"),
            &json!("completed"),
            &json!("/work/notes.md")
        )
    );
    assert_eq!(
        edit["locations"],
        json!([{"path": "/work/notes.md", "line": 2}])
    );
    assert_eq!(
        edit["diffs"],
        json!([{"path": "/work/notes.md", "oldText": "old", "newText": "new"}])
    );
    for item in [ls, edit] {
        serde_json::from_value::<ToolItem>(item.clone())
            .unwrap_or_else(|e| panic!("a ToolItem: {e}: {item}"));
    }
    assert_eq!(items[3]["text"], "echo: run-tools");
    stop(c, &root).await;
}
