//! Whose process a connection is (o29j8t, plan/13 decision 3), with the real hub and the
//! stand-in agent: a CLI started under a chat's agent is that agent's, also when its parent left
//! it (a double fork); the test's own CLI, outside every agent, is the user's. Said in
//! `hub.metrics` (`tree`, and each client's `origin` and `agentOf`) and in `whoami`; nothing is
//! refused by it yet.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use serde_json::{Value, json};
use std::time::Duration;

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("ft")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.link.role = faustian_proto::Role::Cli;
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

/// Waits until `chat` is idle with the stand-in's echo of `text`.
async fn answered(c: &HubClient, chat: &str, text: &str) {
    let echo = format!("echo: {text}");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
                .await
                .unwrap();
            if p["meta"]["state"] == "idle"
                && p["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i["text"].as_str().is_some_and(|t| t.starts_with(&echo)))
            {
                return;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no answer to {text}"));
}

/// `hub.metrics` once every client named in `names` is in it.
async fn metrics_with(c: &HubClient, names: &[&str]) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let found = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            last = c.call_raw("hub.metrics", json!({})).await.unwrap();
            let has = |n: &str| {
                last["clients"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["name"] == n)
            };
            if names.iter().all(|n| has(n)) {
                return last.clone();
            }
        }
    })
    .await;
    found.unwrap_or_else(|_| panic!("not all of {names:?} dialed the hub: {last}"))
}

fn row<'a>(m: &'a Value, name: &str) -> &'a Value {
    m["clients"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {m}"))
}

fn origin(m: &Value, name: &str) -> (Value, Value) {
    let r = row(m, name);
    (r["origin"].clone(), r["agentOf"].clone())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cli_under_a_chats_agent_is_that_agents_and_one_outside_is_the_users() {
    let dir = scratch();
    let root = Root::new(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    // Where the stand-in's processes dial ("dial-hub").
    std::fs::write(
        folder.join("hub-home"),
        root.path().to_string_lossy().as_bytes(),
    )
    .unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();

    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "dial-hub"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(&c, &chat, "dial-hub").await;
    let m = metrics_with(&c, &["tree-direct", "tree-orphan", "tree-setsid"]).await;
    let me = c.call_raw("whoami", json!({})).await.unwrap();

    let agents = (json!("agent"), json!(chat));
    let user = (json!("user"), Value::Null);
    match m["tree"].as_str() {
        Some("chain") => {
            assert_eq!(origin(&m, "tree-direct"), agents, "right under the agent");
            assert_eq!(
                origin(&m, "tree-orphan"),
                agents,
                "left by its parent, in its group"
            );
            // The known limit of the chain (plan/19 §4): a session of its own, then left.
            assert_eq!(
                origin(&m, "tree-setsid"),
                user,
                "setsid and left: the known limit"
            );
        }
        None => {
            // No way on this system yet (o29j8t's next PRs): nothing is said.
            for n in ["tree-direct", "tree-orphan", "tree-setsid", "faustian-cli"] {
                assert_eq!(origin(&m, n), (Value::Null, Value::Null), "{n}");
            }
            assert_eq!(
                (me["origin"].clone(), me["agentOf"].clone()),
                (Value::Null, Value::Null)
            );
            c.call_raw("hub.stop", json!({})).await.ok();
            return;
        }
        other => panic!("tree {other:?}"),
    }
    // The test's own CLI is outside every agent.
    assert_eq!(origin(&m, "faustian-cli"), user);
    assert_eq!((me["origin"].clone(), me["agentOf"].clone()), user);
    // The hub's own helpers that dial it (its MCP endpoint, `faustiand mcp serve`) are not an
    // agent's.
    for r in m["clients"].as_array().unwrap() {
        if r["role"] == "mcp" {
            assert_eq!(r["origin"], "user", "{r}");
        }
    }
    c.call_raw("hub.stop", json!({})).await.ok();
}
