//! The chat's meta says what waits and how full the context is: `queued`, the user's messages
//! waiting for the running turn (oldest first; they go after a chat.stop, and chat.unqueue takes
//! one back), and `usage {used, size}`
//! from the agent's `usage_update`; and `commands`, the agent's slash commands from its
//! `available_commands_update`, without the sign-in ones.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_proto::generated::types::ChatMeta;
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

/// Reads the chat's meta until `want` holds for it; that meta.
async fn meta_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if want(&p["meta"]) {
                return p["meta"].clone();
            }
        }
    })
    .await
    .expect("in time")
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

/// The agent's answers on a page.
/// The user items' texts.
fn users(p: &Value) -> Vec<String> {
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "user")
        .filter_map(|i| i["text"].as_str().map(str::to_string))
        .collect()
}

fn texts(p: &Value) -> Vec<String> {
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "agent")
        .filter_map(|i| i["text"].as_str().map(str::to_string))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_meta_says_what_waits_and_how_full_the_context_is() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    // The proven window: it answers the card.
    let c = HubClient::connect(window::proven(opts(&root)))
        .await
        .unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "usage?"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let meta = meta_until(&c, &chat, |m| {
        m["state"] == "idle" && m.get("usage").is_some()
    })
    .await;
    assert_eq!(
        meta["usage"],
        json!({"used": 52000, "size": 200000, "model": "claude-opus-5-5"})
    );
    assert_eq!(meta["queued"], json!([]));
    serde_json::from_value::<ChatMeta>(meta).expect("a ChatMeta");

    // While a turn runs, the next messages wait, and the meta lists them.
    let send = |text: &str| c.call_raw("chat.send", json!({"chat": chat, "text": text}));
    send("slow").await.unwrap();
    meta_until(&c, &chat, |m| m["state"] == "running").await;
    send("second").await.unwrap();
    send("third").await.unwrap();
    let meta = meta_until(&c, &chat, |m| {
        m["queued"].as_array().is_some_and(|q| q.len() == 2)
    })
    .await;
    assert_eq!(meta["queued"], json!(["second", "third"]));
    assert_eq!(
        meta["usage"],
        json!({"used": 52000, "size": 200000, "model": "claude-opus-5-5"}),
        "kept"
    );

    // chat.stop ends the turn; what waits goes after it, in order (as v2 sends it).
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && texts(p).contains(&"echo: third".to_string())
    })
    .await;
    assert_eq!(page["meta"]["queued"], json!([]));
    let said = texts(&page);
    let at = |t: &str| {
        said.iter()
            .position(|x| x == t)
            .unwrap_or_else(|| panic!("{t} in {said:?}"))
    };
    assert!(at("echo: second") < at("echo: third"), "in order: {said:?}");

    // One waits for a turn held by a permission question, then goes: the list empties.
    send("permission").await.unwrap();
    meta_until(&c, &chat, |m| m["state"] == "permission").await;
    send("after").await.unwrap();
    meta_until(&c, &chat, |m| m["queued"] == json!(["after"])).await;
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let card = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "permission" && i["state"] == "open")
        .expect("the open card")["id"]
        .clone();
    c.call_raw(
        "permission.answer",
        json!({"chat": chat, "item": card, "option": "allow"}),
    )
    .await
    .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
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
                .any(|i| i["text"] == "echo: after");
            if answered && p["meta"]["state"] == "idle" {
                assert_eq!(p["meta"]["queued"], json!([]));
                break;
            }
        }
    })
    .await
    .expect("the waiting message goes");
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_meta_lists_the_agents_commands_without_the_sign_in_ones() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let meta = meta_until(&c, &chat, |m| m["state"] == "idle").await;
    assert_eq!(meta["commands"], json!([]), "none before the agent says");

    c.call_raw("chat.send", json!({"chat": chat, "text": "commands?"}))
        .await
        .unwrap();
    let meta = meta_until(&c, &chat, |m| {
        m["commands"].as_array().is_some_and(|l| !l.is_empty())
    })
    .await;
    assert_eq!(
        meta["commands"],
        json!([
            {"name": "review", "description": "Review the changes"},
            {"name": "compact", "description": ""}
        ]),
        "login and Logout are left out; a missing description is empty"
    );
    serde_json::from_value::<ChatMeta>(meta).expect("a ChatMeta");

    // The commands are the agent's: when its process ends, they go.
    c.call_raw("chat.send", json!({"chat": chat, "text": "exit"}))
        .await
        .unwrap();
    let meta = meta_until(&c, &chat, |m| m["state"] == "failed").await;
    assert_eq!(meta["commands"], json!([]));
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_message_can_be_taken_back() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "slow"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    meta_until(&c, &chat, |m| m["state"] == "running").await;
    for t in ["second", "third", "fourth"] {
        c.call_raw("chat.send", json!({"chat": chat, "text": t}))
            .await
            .unwrap();
    }
    let page = page_until(&c, &chat, |p| {
        p["meta"]["queued"] == json!(["second", "third", "fourth"])
    })
    .await;
    // Waiting, they are no user items yet: the agent has not seen them.
    assert_eq!(users(&page), ["slow"]);

    // Taken back: its text comes back (for the message box), and the chat keeps nothing of it.
    let r = c
        .call_raw(
            "chat.unqueue",
            json!({"chat": chat, "index": 0, "text": "second"}),
        )
        .await
        .unwrap();
    assert_eq!(
        r,
        json!({"chat": chat, "text": "second", "queued": ["third", "fourth"]})
    );
    serde_json::from_value::<faustian_proto::generated::ops::ChatUnqueueData>(r).unwrap();
    let meta = meta_until(&c, &chat, |m| m["queued"] == json!(["third", "fourth"])).await;
    assert_eq!(meta["state"], "running", "the turn goes on");

    // Not there any more, or another message at that place: refused, nothing taken.
    let not_found = |r: Result<Value, faustian_link::LinkError>| {
        matches!(
            r,
            Err(faustian_link::LinkError::Hub {
                code: Some(faustian_proto::ErrorCode::NotFound),
                ..
            })
        )
    };
    let r = c
        .call_raw(
            "chat.unqueue",
            json!({"chat": chat, "index": 0, "text": "second"}),
        )
        .await;
    assert!(not_found(r), "second is no longer there");
    let r = c
        .call_raw("chat.unqueue", json!({"chat": chat, "index": 5}))
        .await;
    assert!(not_found(r), "no message 5");
    let r = c
        .call_raw("chat.unqueue", json!({"chat": chat, "index": 1}))
        .await
        .unwrap();
    assert_eq!(
        r["queued"],
        json!(["third"]),
        "without text: the one at that place"
    );

    // The turn stopped, what is left goes; what was taken back never does.
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && texts(p).contains(&"echo: third".to_string())
    })
    .await;
    let said = texts(&page);
    assert!(
        !said
            .iter()
            .any(|t| t == "echo: second" || t == "echo: fourth"),
        "{said:?}"
    );
    assert_eq!(
        users(&page),
        ["slow", "third"],
        "a user item for what went, none for what was taken back"
    );
    stop(c, &root).await;
}

#[tokio::test]
async fn a_waiting_message_can_go_into_the_running_turn() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work-can-steer");
    let plain = dir.path().join("plain");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&plain).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let start = |folder: &std::path::Path| {
        c.call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "slow"}),
        )
    };
    let chat = start(&folder).await.unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    // The meta says the agent takes a message into its turn, so the window can offer it.
    meta_until(&c, &chat, |m| {
        m["state"] == "running" && m["canSteer"] == true
    })
    .await;
    // Asked to wait (`queue`): they wait, though the agent could take them in.
    for t in ["steer me", "decline this", "later"] {
        c.call_raw("chat.send", json!({"chat": chat, "text": t, "queue": true}))
            .await
            .unwrap();
    }
    meta_until(&c, &chat, |m| {
        m["queued"] == json!(["steer me", "decline this", "later"])
    })
    .await;

    // Taken in: it leaves the queue and the agent works with it in the same turn.
    let r = c
        .call_raw(
            "chat.steer",
            json!({"chat": chat, "index": 0, "text": "steer me"}),
        )
        .await
        .unwrap();
    assert_eq!(
        r,
        json!({"chat": chat, "outcome": "injected", "queued": ["decline this", "later"]})
    );
    serde_json::from_value::<faustian_proto::generated::ops::ChatSteerData>(r).unwrap();
    let page = page_until(&c, &chat, |p| {
        texts(p).iter().any(|t| t.contains("steered: steer me"))
    })
    .await;
    assert_eq!(page["meta"]["state"], "running", "the same turn goes on");
    assert_eq!(page["meta"]["queued"], json!(["decline this", "later"]));

    // Not taken in: it waits again, in its place.
    let r = c
        .call_raw("chat.steer", json!({"chat": chat, "index": 0}))
        .await
        .unwrap();
    assert_eq!(r["outcome"], "queued");
    assert_eq!(r["queued"], json!(["decline this", "later"]));

    // A message that is not waiting there: refused.
    let r = c
        .call_raw(
            "chat.steer",
            json!({"chat": chat, "index": 1, "text": "steer me"}),
        )
        .await;
    assert!(
        matches!(
            r,
            Err(faustian_link::LinkError::Hub {
                code: Some(faustian_proto::ErrorCode::NotFound),
                ..
            })
        ),
        "{r:?}"
    );

    // An agent that cannot take a message into its turn: refused, the message still waits.
    let other = start(&plain).await.unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    let m = meta_until(&c, &other, |m| m["state"] == "running").await;
    assert_eq!(m["canSteer"], false, "{m}");
    c.call_raw("chat.send", json!({"chat": other, "text": "waits"}))
        .await
        .unwrap();
    meta_until(&c, &other, |m| m["queued"] == json!(["waits"])).await;
    let r = c
        .call_raw("chat.steer", json!({"chat": other, "index": 0}))
        .await;
    assert!(
        matches!(
            r,
            Err(faustian_link::LinkError::Hub {
                code: Some(faustian_proto::ErrorCode::Refused),
                ..
            })
        ),
        "{r:?}"
    );
    meta_until(&c, &other, |m| m["queued"] == json!(["waits"])).await;

    // The turn stopped, what still waits goes; what was taken in is not sent again. With no
    // turn running there is nothing to steer into.
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && texts(p).contains(&"echo: later".to_string())
    })
    .await;
    let said = texts(&page);
    assert!(said.contains(&"echo: decline this".to_string()), "{said:?}");
    assert!(!said.iter().any(|t| t == "echo: steer me"), "{said:?}");
    let r = c
        .call_raw("chat.steer", json!({"chat": chat, "index": 0}))
        .await;
    assert!(
        matches!(
            r,
            Err(faustian_link::LinkError::Hub {
                code: Some(faustian_proto::ErrorCode::BadArgs),
                ..
            })
        ),
        "{r:?}"
    );
    c.call_raw("chat.stop", json!({"chat": other}))
        .await
        .unwrap();
    stop(c, &root).await;
}

/// The user's own message, sent while a turn runs, joins that turn when the agent can take it in
/// (v2's `send`): it never waits, and the agent answers it in the same turn. One the agent does
/// not take waits for the turn and goes after it; to an agent that cannot take one, it waits.
#[tokio::test]
async fn the_users_message_joins_the_running_turn() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work-can-steer");
    let plain = dir.path().join("plain");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&plain).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let start = |folder: &std::path::Path| {
        c.call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "slow"}),
        )
    };
    let chat = start(&folder).await.unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    meta_until(&c, &chat, |m| {
        m["state"] == "running" && m["canSteer"] == true
    })
    .await;
    let r = c
        .call_raw("chat.send", json!({"chat": chat, "text": "join me"}))
        .await
        .unwrap();
    assert_eq!(r["queued"], false, "{r}");
    // Its line, then the agent's answer to it, right after: in that order however busy the
    // machine is (the agent's answer to the steering comes before what it says after taking the
    // message, and the hub shows the message while it holds the chat once: on Linux CI the
    // agent's next words came between, run 52236976903).
    let at =
        |p: &Value, kind: &str, has: &str| {
            p["items"].as_array().unwrap().iter().position(|i| {
                i["kind"] == kind && i["text"].as_str().is_some_and(|t| t.contains(has))
            })
        };
    let page = page_until(&c, &chat, |p| {
        at(p, "agent", "steered: join me").is_some() && at(p, "user", "join me").is_some()
    })
    .await;
    assert_eq!(
        at(&page, "user", "join me").map(|n| n + 1),
        at(&page, "agent", "steered: join me"),
        "{:?}",
        page["items"]
    );
    assert_eq!(page["meta"]["state"], "running", "the same turn goes on");
    assert_eq!(page["meta"]["queued"], json!([]));
    assert_eq!(users(&page).iter().filter(|u| *u == "join me").count(), 1);

    // Not taken in: it waits for the turn.
    c.call_raw("chat.send", json!({"chat": chat, "text": "decline this"}))
        .await
        .unwrap();
    meta_until(&c, &chat, |m| m["queued"] == json!(["decline this"])).await;

    // An agent that cannot take one in: it waits.
    let other = start(&plain).await.unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    let m = meta_until(&c, &other, |m| m["state"] == "running").await;
    assert_eq!(m["canSteer"], false, "{m}");
    let r = c
        .call_raw("chat.send", json!({"chat": other, "text": "waits"}))
        .await
        .unwrap();
    assert_eq!(r["queued"], true, "{r}");
    meta_until(&c, &other, |m| m["queued"] == json!(["waits"])).await;

    // The turn stopped: what waited goes in its own; what joined is not sent again.
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && texts(p).contains(&"echo: decline this".to_string())
    })
    .await;
    assert!(
        !texts(&page).iter().any(|t| t == "echo: join me"),
        "{:?}",
        texts(&page)
    );
    c.call_raw("chat.stop", json!({"chat": other}))
        .await
        .unwrap();
    stop(c, &root).await;
}

/// The composer's ↻ (`chat.mcpRefresh`, v2's `mcpRefresh`): Claude Code's agent is sent
/// `/mcp reconnect all`, a message of Faustian's own with its label. While a turn runs it waits,
/// though the agent could take a message in: it goes as its own turn (no ↑, `chat.steer`
/// refuses it), after the running one; with no turn running it goes at once.
#[tokio::test]
async fn the_mcp_refresh_waits_for_the_running_turn_and_goes_with_its_label() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work-can-steer");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let chat = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "slow"}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    meta_until(&c, &chat, |m| {
        m["state"] == "running" && m["canSteer"] == true
    })
    .await;
    let r = c
        .call_raw("chat.mcpRefresh", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(
        r,
        json!({"chat": chat, "status": "sent", "queued": true, "text": "/mcp reconnect all"})
    );
    serde_json::from_value::<faustian_proto::generated::ops::ChatMcpRefreshData>(r).unwrap();
    let m = meta_until(&c, &chat, |m| m["queued"] == json!(["/mcp reconnect all"])).await;
    assert_eq!(m["queuedSteerable"], json!([false]), "{m}");
    let r = c
        .call_raw("chat.steer", json!({"chat": chat, "index": 0}))
        .await;
    assert!(
        matches!(
            r,
            Err(faustian_link::LinkError::Hub {
                code: Some(faustian_proto::ErrorCode::Refused),
                ..
            })
        ),
        "{r:?}"
    );

    // The turn over, it goes in its own, saying whose it is.
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && texts(p).contains(&"echo: /mcp reconnect all".to_string())
    })
    .await;
    let sent: Vec<&Value> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "user" && i["text"] == "/mcp reconnect all")
        .collect();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0]["label"], "MCP Refresh", "{:?}", sent[0]);

    // No turn running: at once.
    let r = c
        .call_raw("chat.mcpRefresh", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(r["queued"], false, "{r}");
    page_until(&c, &chat, |p| {
        texts(p)
            .iter()
            .filter(|t| *t == "echo: /mcp reconnect all")
            .count()
            == 2
    })
    .await;
    stop(c, &root).await;
}

/// A message that waits for the running turn to end does not cut what the agent is writing
/// (5w8m3j): its user item comes when it goes, as v2's `send` queues it without touching the
/// transcript. The turn's words are one agent item, so an item's `ITEM:` line at their end is
/// read whole.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_message_does_not_cut_the_agents_words() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let plain = dir.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let chat = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": plain.to_string_lossy(), "prompt": "slow 100 lines"}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    page_until(&c, &chat, |p| {
        texts(p).iter().any(|t| t.contains("slow line 2\n"))
    })
    .await;
    let sent = c
        .call_raw("chat.send", json!({"chat": chat, "text": "waits"}))
        .await
        .unwrap();
    assert_eq!(sent["queued"], true, "sent while the turn runs: {sent}");
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && texts(p).iter().any(|t| t.starts_with("echo: waits"))
    })
    .await;
    assert_eq!(users(&page), ["slow 100 lines", "waits"]);
    let kinds: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["kind"].as_str())
        .filter(|k| matches!(*k, "user" | "agent"))
        .collect();
    assert_eq!(
        kinds,
        ["user", "agent", "user", "agent"],
        "one agent item for the first turn: {:?}",
        texts(&page)
    );
    let first = &texts(&page)[0];
    assert!(
        first.starts_with("slow line 1\n") && first.ends_with("slow line 100\n"),
        "{first}"
    );
    stop(c, &root).await;
}
