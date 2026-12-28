//! An agent changes a limit (MCP `set_limit`, item 0zx3k0; plan/18 §2), here through the
//! hub's test op as its tool will call it: a neutral limit, or any made tighter, at once; a
//! protective or security one made looser only after the owner allows it on a card in the agent's own chat, whose title is the
//! warning line. Denied, or not answered in time, nothing is written. Only the app answers the
//! card. Each change is a line of the limit history with who, from where and how it was
//! approved. Only a scratch data root.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_proto::Role;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("flc")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

fn opts(root: &Root, ask_seconds: u64) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1")
            .env("FAUSTIAN_REACH_ASK_SECONDS", ask_seconds.to_string())
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

/// As the Faustian app connects: the only connection that answers a card.
fn ui(mut o: HubOpts) -> HubOpts {
    o.link.role = Role::Ui;
    o
}

async fn start(c: &HubClient, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    r["chat"].as_str().unwrap().to_string()
}

/// The agent of `chat` calls `set_limit` with `args`: what it hears, once it does.
fn agent_sets(
    c: &HubClient,
    chat: &str,
    mut args: Value,
) -> impl std::future::Future<Output = Result<Value, String>> + use<> {
    args["chat"] = json!(chat);
    let c = c.clone();
    async move {
        c.call_raw("test.agentLimit", args)
            .await
            .map_err(|e| e.to_string())
    }
}

async fn value(c: &HubClient, key: &str) -> Value {
    c.call_raw("limits.list", json!({"key": key}))
        .await
        .unwrap()["limits"][0]["parts"][0]["value"]
        .clone()
}

async fn lines(c: &HubClient) -> Vec<Value> {
    c.call_raw("limits.history", json!({})).await.unwrap()["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let mut l = l.clone();
            l.as_object_mut().unwrap().remove("at");
            l
        })
        .collect()
}

/// The open `set_limit` card in `chat`, once it is there, and the chat's state then.
async fn card(c: &HubClient, chat: &str) -> (Value, Value) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
                .await
                .unwrap();
            let card = p["items"].as_array().unwrap().iter().rev().find(|i| {
                i["kind"] == "permission" && i["code"] == "set_limit" && i["state"] == "open"
            });
            if let Some(card) = card {
                return (card.clone(), p["meta"]["state"].clone());
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no set_limit card in {chat}"))
}

/// The `limit_set_by_agent` lines of `chat`: its args, oldest first.
async fn changed_lines(c: &HubClient, chat: &str) -> Vec<Value> {
    let p = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "notice" && i["code"] == "limit_set_by_agent")
        .map(|i| {
            assert!(
                i["text"]
                    .as_str()
                    .unwrap()
                    .starts_with("This chat's agent changed "),
                "{i}"
            );
            i["args"].clone()
        })
        .collect()
}

/// The last `set_limit` card's item in `chat`, whatever its state.
async fn last_card(c: &HubClient, chat: &str) -> Value {
    let p = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|i| i["kind"] == "permission" && i["code"] == "set_limit")
        .cloned()
        .expect("a set_limit card")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_changes_a_neutral_limit_at_once_and_another_only_on_the_owners_card() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(ui(opts(&root, 60))).await.unwrap();
    let chat = start(&c, &dir.path().join("w")).await;
    let nickname = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 1}))
        .await
        .unwrap()["meta"]["nickname"]
        .as_str()
        .unwrap()
        .to_string();

    // Neutral: at once, no card.
    let r = agent_sets(&c, &chat, json!({"key": "ui.fontSize", "value": 15}))
        .await
        .unwrap();
    assert_eq!(r["limit"]["parts"][0]["value"], 15, "{r}");
    // Refused as the owner's change is: out of its range, or no such limit; nothing asked.
    let err = agent_sets(&c, &chat, json!({"key": "ui.fontSize", "value": 99}))
        .await
        .unwrap_err();
    assert!(err.contains("outside 9–32 pt"), "{err}");
    let err = agent_sets(&c, &chat, json!({"key": "nope.nothing", "value": 1}))
        .await
        .unwrap_err();
    assert!(err.contains("There is no limit"), "{err}");

    // Protective, made tighter (fewer waiting replies): at once, no card.
    let r = agent_sets(
        &c,
        &chat,
        json!({"key": "agents.waitingReplies", "value": 2}),
    )
    .await
    .unwrap();
    assert_eq!(r["limit"]["parts"][0]["value"], 2, "{r}");

    // Protective, made looser: a card with its warning line; nothing changes until it is
    // answered.
    let asked = tokio::spawn(agent_sets(
        &c,
        &chat,
        json!({"key": "agents.messagesPerHour", "value": 100}),
    ));
    let (k, state) = card(&c, &chat).await;
    assert_eq!(state, "permission");
    assert_eq!(
        k["title"],
        format!(
            "{nickname} wants to change a protective limit: agents.messagesPerHour from 30 \
             messages/h to 100 messages/h. Allow?"
        )
    );
    assert_eq!(
        k["args"],
        json!({"key": "agents.messagesPerHour", "class": "protective",
            "old": "30 messages/h", "new": "100 messages/h",
            "oldParts": [{"value": 30, "unit": "messages/h"}],
            "newParts": [{"value": 100, "unit": "messages/h"}], "fromName": nickname})
    );
    assert_eq!(value(&c, "agents.messagesPerHour").await, 30);
    let answer =
        |card: &Value, option: &str| json!({"chat": chat, "item": card["id"], "option": option});
    // Only the app answers it.
    let mut o = opts(&root, 60);
    o.link.role = Role::Cli;
    let cli = HubClient::connect(o).await.unwrap();
    let not_app = cli
        .call_raw("permission.answer", answer(&k, "allow"))
        .await
        .unwrap_err()
        .to_string();
    cli.close().await;
    assert!(not_app.contains("Only the user answers"), "{not_app}");
    assert_eq!(value(&c, "agents.messagesPerHour").await, 30);
    c.call_raw("permission.answer", answer(&k, "allow"))
        .await
        .unwrap();
    let r = asked.await.unwrap().unwrap();
    assert_eq!(r["limit"]["parts"][0]["value"], 100, "{r}");
    assert_eq!(value(&c, "agents.messagesPerHour").await, 100);

    // Security, denied: refused, and nothing is written.
    let asked = tokio::spawn(agent_sets(
        &c,
        &chat,
        json!({"key": "crash.send", "choice": "always"}),
    ));
    let (g, _) = card(&c, &chat).await;
    let title = g["title"].as_str().unwrap();
    assert!(
        title.contains("a security limit: crash.send from ask to always")
            && title.contains("Only you can allow it."),
        "{title}"
    );
    c.call_raw("permission.answer", answer(&g, "reject"))
        .await
        .unwrap();
    let err = asked.await.unwrap().unwrap_err();
    assert!(err.contains("did not let you change crash.send"), "{err}");
    assert_eq!(value(&c, "crash.send").await, 0);
    let state = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 1}))
        .await
        .unwrap()["meta"]["state"]
        .clone();
    assert_ne!(state, "permission", "the card closed");

    // Each change the agent made is a line in its chat; the denied one is its card alone.
    assert_eq!(
        changed_lines(&c, &chat).await,
        [
            json!({"key": "ui.fontSize", "class": "neutral", "old": "13 pt", "new": "15 pt",
                "oldParts": [{"value": 13, "unit": "pt"}], "newParts": [{"value": 15, "unit": "pt"}],
                "approval": "none"}),
            json!({"key": "agents.waitingReplies", "class": "protective",
                "old": "4 messages", "new": "2 messages",
                "oldParts": [{"value": 4, "unit": "messages"}],
                "newParts": [{"value": 2, "unit": "messages"}], "approval": "none"}),
            json!({"key": "agents.messagesPerHour", "class": "protective",
                "old": "30 messages/h", "new": "100 messages/h",
                "oldParts": [{"value": 30, "unit": "messages/h"}],
                "newParts": [{"value": 100, "unit": "messages/h"}], "approval": "card"}),
        ]
    );
    assert_eq!(
        (&last_card(&c, &chat).await["decision"], &g["args"]["key"]),
        (&json!("reject_once"), &json!("crash.send"))
    );

    // The history: who, from where, how approved; the denied change is no line.
    let line = |id: u64, key: &str, approval: &str, old: Value, new: Value| {
        json!({"id": id, "key": key, "who": "agent", "from": "mcp", "approval": approval,
            "old": old, "new": new})
    };
    assert_eq!(
        lines(&c).await,
        [
            line(1, "ui.fontSize", "none", json!([]), json!([15])),
            line(2, "agents.waitingReplies", "none", json!([]), json!([2])),
            line(3, "agents.messagesPerHour", "card", json!([]), json!([100])),
        ]
    );
    let _ = c.call_raw("hub.stop", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agents_change_no_one_answers_in_time_is_refused_and_writes_nothing() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(ui(opts(&root, 1))).await.unwrap();
    let chat = start(&c, &dir.path().join("w")).await;
    let asked = tokio::spawn(agent_sets(
        &c,
        &chat,
        json!({"key": "jobs.dailyTokens", "value": 40_000_000}),
    ));
    card(&c, &chat).await;
    let err = tokio::time::timeout(Duration::from_secs(30), asked)
        .await
        .expect("refused in its time")
        .unwrap()
        .unwrap_err();
    assert!(
        err.contains("did not let you change jobs.dailyTokens"),
        "{err}"
    );
    let k = last_card(&c, &chat).await;
    assert_eq!(
        (&k["state"], &k["decidedBy"]),
        (&json!("expired"), &json!("timeout"))
    );
    assert_eq!(value(&c, "jobs.dailyTokens").await, 20_000_000);
    assert_eq!(lines(&c).await, Vec::<Value>::new());
    assert_eq!(changed_lines(&c, &chat).await, Vec::<Value>::new());
    let _ = c.call_raw("hub.stop", json!({})).await;
}
