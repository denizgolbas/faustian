//! A compaction of the agent's context is one chat item (`kind: "compaction"`), changed in place
//! by its updates: in progress, then completed with the agent's summary, or failed with an error.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_proto::generated::types::Item;
use serde_json::json;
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_compaction_is_one_item_with_its_summary_or_its_error() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let prompt = "compact-now compact-fail";
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": prompt}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let page = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            let answered = p["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["kind"] == "agent");
            if answered && p["meta"]["state"] == "idle" {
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
        ["user", "compaction", "compaction", "agent"],
        "one item each"
    );

    let done = &items[1];
    assert_eq!(done["compactionId"], "cmp-1");
    assert_eq!(done["status"], "completed", "changed in place");
    assert_eq!(
        done["summary"],
        "The user asked for a plan.\nTwo steps are done."
    );
    assert_eq!(done["error"], "");
    let failed = &items[2];
    assert_eq!(failed["compactionId"], "cmp-2");
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["error"], "The context could not be summarized");
    assert_eq!(failed["summary"], "");
    for i in items {
        serde_json::from_value::<Item>(i.clone()).unwrap_or_else(|e| panic!("{e}: {i}"));
    }
    stop(c, &root).await;
}
