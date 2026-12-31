//! A chat's settings (model, mode) as its agent offers them (ACP `configOptions`): they are in
//! the chat's row and meta while its agent runs, `chat.option` sets one on the agent, and the
//! agent's own changes show (a subagent's do not). A mode that lets the agent act without
//! asking is set only when confirmed, and a chat whose agent starts in one is set back to a
//! mode that asks before its first message goes (an agent that cannot be set back is stopped).

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::LinkError;
use faustian_proto::ErrorCode;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fo")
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

fn code(r: Result<Value, LinkError>) -> Option<ErrorCode> {
    match r {
        Err(LinkError::Hub { code, .. }) => code,
        other => panic!("expected the hub's error, got {other:?}"),
    }
}

/// Reads the chat's page until `want` holds for it; that page.
async fn page_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let page = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if want(&page) {
                return page;
            }
        }
    })
    .await
    .expect("in time")
}

fn texts(page: &Value, kind: &str) -> Vec<String> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == kind)
        .map(|i| i["text"].as_str().unwrap_or("").to_string())
        .collect()
}

/// The current value of the option `id` in a list of option rows.
fn current<'a>(options: &'a Value, id: &str) -> &'a Value {
    options
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["id"] == id)
        .map(|o| &o["current"])
        .unwrap_or(&Value::Null)
}

async fn ends(pid: u32) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the process ends within 10 s");
}

async fn stop(c: HubClient, root: &Root) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    drop(c);
    ends(pid).await;
}

async fn start(c: &HubClient, folder: &Path, prompt: Option<&str>) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let mut args = json!({"account": "claude", "folder": folder.to_string_lossy()});
    if let Some(p) = prompt {
        args["prompt"] = json!(p);
    }
    let r = c.call_raw("agent.start", args).await.unwrap();
    r["chat"].as_str().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_lists_its_agents_settings_and_sets_them() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let chat = start(&c, &dir.path().join("work"), None).await;
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle"
            && p["meta"]["options"]
                .as_array()
                .is_some_and(|o| !o.is_empty())
    })
    .await;
    let options = &page["meta"]["options"];
    assert_eq!(current(options, "mode"), "default");
    assert_eq!(options[1]["choices"].as_array().unwrap().len(), 3);
    assert_eq!(options[0]["currentName"], "Default");
    // The row marks the choices that act without asking (the page offers them with a confirm).
    let mode_choices = options[0]["choices"].as_array().unwrap();
    let automatic: Vec<&Value> = mode_choices
        .iter()
        .filter(|c| c["automatic"] == true)
        .map(|c| &c["value"])
        .collect();
    assert_eq!(
        automatic,
        [&json!("acceptEdits"), &json!("bypassPermissions")]
    );
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(&rows[0]["options"], options, "the row has them too");

    let set = |option: &str, value: &str, confirmed: Option<&str>| {
        let mut args = json!({"chat": chat, "option": option, "value": value});
        if let Some(y) = confirmed {
            args["confirmed"] = json!(y);
        }
        c.call_raw("chat.option", args)
    };
    let r = set("model", "opus", None).await.unwrap();
    assert_eq!(current(&r["options"], "model"), "opus");
    let r = set("mode", "plan", None).await.unwrap();
    assert_eq!(current(&r["options"], "mode"), "plan");

    // Acting without asking: only when confirmed.
    for (value, confirmed) in [
        ("bypassPermissions", None),
        ("acceptEdits", None),
        ("bypassPermissions", Some("no")),
    ] {
        assert_eq!(
            code(set("mode", value, confirmed).await),
            Some(ErrorCode::NeedsConfirm),
            "{value} with {confirmed:?}"
        );
    }
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(
        current(&page["meta"]["options"], "mode"),
        "plan",
        "unchanged"
    );
    assert_eq!(
        code(set("mode", "nope", None).await),
        Some(ErrorCode::BadArgs)
    );
    assert_eq!(
        code(set("effort", "high", None).await),
        Some(ErrorCode::NotFound)
    );
    let r = set("mode", "bypassPermissions", Some("yes")).await.unwrap();
    assert_eq!(current(&r["options"], "mode"), "bypassPermissions");
    let r = set("mode", "acceptEdits", Some("acceptEdits"))
        .await
        .unwrap();
    assert_eq!(
        current(&r["options"], "mode"),
        "acceptEdits",
        "or its value typed"
    );

    // The agent has them: its echo says so.
    c.call_raw("chat.send", json!({"chat": chat, "text": "options?"}))
        .await
        .unwrap();
    page_until(&c, &chat, |p| {
        texts(p, "agent")
            .iter()
            .any(|t| t.contains("[mode=acceptEdits model=opus]"))
    })
    .await;

    // The agent's own change shows; a subagent's (sent after it) does not.
    c.call_raw("chat.send", json!({"chat": chat, "text": "switch"}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && texts(p, "agent").iter().any(|t| t == "echo: switch")
    })
    .await;
    assert_eq!(current(&page["meta"]["options"], "mode"), "plan");
    // The mode Claude Code goes to by itself (said only as the current mode) shows too.
    c.call_raw("chat.send", json!({"chat": chat, "text": "mode-self"}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && texts(p, "agent").iter().any(|t| t == "echo: mode-self")
    })
    .await;
    assert_eq!(current(&page["meta"]["options"], "mode"), "default");

    // No agent, no settings.
    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    let history = c.call_raw("chats.history", json!({})).await.unwrap();
    assert_eq!(history[0]["options"], json!([]));
    assert_eq!(
        code(set("model", "haiku", None).await),
        Some(ErrorCode::NotFound)
    );
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_that_starts_acting_without_asking_is_set_to_a_mode_that_asks() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();

    let chat = start(&c, &dir.path().join("auto-mode"), Some("options?")).await;
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle" && texts(p, "agent").iter().any(|t| t.starts_with("echo:"))
    })
    .await;
    assert_eq!(
        texts(&page, "agent"),
        ["echo: options? [mode=default model=default]"]
    );
    let notices = texts(&page, "notice");
    assert!(
        notices
            .iter()
            .any(|n| n.contains("Bypass Permissions") && n.contains("set to Default")),
        "{notices:?}"
    );
    assert_eq!(current(&page["meta"]["options"], "mode"), "default");

    // One that cannot be set back is stopped before the message goes.
    let folder = dir.path().join("stuck-mode");
    let chat = start(&c, &folder, Some("options?")).await;
    let page = page_until(&c, &chat, |p| p["meta"]["state"] == "failed").await;
    assert!(texts(&page, "agent").is_empty(), "the message did not go");
    let notices = texts(&page, "notice");
    assert!(
        notices
            .iter()
            .any(|n| n.contains("could not be set to Default")),
        "{notices:?}"
    );
    assert_eq!(page["meta"]["options"], json!([]));
    let pid: u32 = std::fs::read_to_string(folder.join("stub.pid"))
        .unwrap()
        .parse()
        .unwrap();
    ends(pid).await;
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_chat_starts_on_the_model_effort_and_mode_asked_for() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("with-effort");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let start = |args: Value| c.call_raw("agent.start", args);
    let base =
        json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "options?"});
    let with = |more: Value| {
        let mut a = base.clone();
        a.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        a
    };

    // Set before the first message goes: it is answered on them.
    let chat = start(with(
        json!({"model": "opus", "effort": "high", "mode": "plan"}),
    ))
    .await
    .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    let page = page_until(&c, &chat, |p| !texts(p, "agent").is_empty()).await;
    assert_eq!(
        texts(&page, "agent"),
        ["echo: options? [mode=plan model=opus]"]
    );
    assert_eq!(current(&page["meta"]["options"], "effort"), "high");
    assert!(
        texts(&page, "notice").is_empty(),
        "{:?}",
        texts(&page, "notice")
    );

    // One the agent does not offer, and a mode that acts without asking: said, not set.
    let chat = start(with(json!({"model": "gpt-9", "mode": "bypassPermissions"})))
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    let page = page_until(&c, &chat, |p| !texts(p, "agent").is_empty()).await;
    assert_eq!(
        texts(&page, "agent"),
        ["echo: options? [mode=default model=default]"]
    );
    assert_eq!(
        texts(&page, "notice"),
        [
            "\"gpt-9\" is not a model the agent offers; the chat starts on Default (recommended).",
            "The mode \"bypassPermissions\" acts without asking, so the chat starts in Default; \
             choose it in the chat's settings."
        ]
    );
    let coded: Vec<(Value, Value)> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "notice")
        .map(|i| (i["code"].clone(), i["args"].clone()))
        .collect();
    assert_eq!(
        coded,
        [
            (
                json!("setting_not_offered"),
                json!({"kind": "model", "value": "gpt-9", "current": "Default (recommended)"})
            ),
            (
                json!("setting_auto_mode"),
                json!({"value": "bypassPermissions", "current": "Default"})
            )
        ]
    );
    stop(c, &root).await;
}

/// Ayarlar' "Hesap başına varsayılan model": a new chat that asks for no model starts on its
/// account card's `defaultModel` (and `defaultEffort`), as written with `accounts.update`; one
/// that asks for its own starts on that.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_chat_starts_on_its_accounts_default_model_unless_it_asks_for_one() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("with-effort");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let start = |more: Value| {
        let mut a =
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "options?"});
        a.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        c.call_raw("agent.start", a)
    };
    let c = &c;
    let answered = |chat: Value| async move {
        let chat = chat["chat"].as_str().unwrap().to_string();
        page_until(c, &chat, |p| !texts(p, "agent").is_empty()).await
    };

    // No card yet: the tool's own.
    let page = answered(start(json!({})).await.unwrap()).await;
    assert_eq!(
        texts(&page, "agent"),
        ["echo: options? [mode=default model=default]"]
    );

    // The card says haiku: a chat that asks for none starts on it, with its effort.
    c.call_raw(
        "accounts.update",
        json!({"id": "claude", "defaultModel": "haiku"}),
    )
    .await
    .unwrap();
    let card = root.path().join("accounts.json");
    let mut entries: Value = serde_json::from_slice(&std::fs::read(&card).unwrap()).unwrap();
    entries[0]["defaultEffort"] = json!("low");
    std::fs::write(&card, serde_json::to_vec(&entries).unwrap()).unwrap();
    let page = answered(start(json!({})).await.unwrap()).await;
    assert_eq!(
        texts(&page, "agent"),
        ["echo: options? [mode=default model=haiku]"]
    );
    assert_eq!(current(&page["meta"]["options"], "effort"), "low");
    assert!(
        texts(&page, "notice").is_empty(),
        "{:?}",
        texts(&page, "notice")
    );

    // One that asks for its own model and effort starts on them.
    let page = answered(
        start(json!({"model": "opus", "effort": "high"}))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        texts(&page, "agent"),
        ["echo: options? [mode=default model=opus]"]
    );
    assert_eq!(current(&page["meta"]["options"], "effort"), "high");

    // Taken away (empty): the tool's own again.
    c.call_raw(
        "accounts.update",
        json!({"id": "claude", "defaultModel": ""}),
    )
    .await
    .unwrap();
    let page = answered(start(json!({})).await.unwrap()).await;
    assert_eq!(
        texts(&page, "agent"),
        ["echo: options? [mode=default model=default]"]
    );
    stop(c.clone(), &root).await;
}

/// v2's `chat.setOption` on the hub's own socket: a chat's model, effort or mode by its key or
/// nickname, each a choice its agent offers, all at once. Never a mode that acts without asking
/// (that is `chat.option`, confirmed); nothing asked, a value not offered, an argument the
/// table lacks and a closed chat are refused, and nothing is set.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_users_own_client_sets_a_chats_model_or_mode_as_v2s_set_option() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let chat = start(&c, &dir.path().join("work"), None).await;
    page_until(&c, &chat, |p| {
        p["meta"]["state"] == "idle"
            && p["meta"]["options"]
                .as_array()
                .is_some_and(|o| !o.is_empty())
    })
    .await;
    c.call_raw(
        "chat.rename",
        json!({"chat": chat, "nickname": "Deli Recep"}),
    )
    .await
    .unwrap();
    let set = |args: Value| c.call_raw("chat.setOption", args);
    let refused = |r: Result<Value, LinkError>| match r {
        Err(LinkError::Hub { code, message, .. }) => (code, message),
        other => panic!("refused, not {other:?}"),
    };

    let r = set(json!({"chat": "Recep", "model": "opus", "mode": "plan"}))
        .await
        .unwrap();
    assert_eq!(r["chat"], chat.as_str());
    assert_eq!(
        (
            current(&r["options"], "model"),
            current(&r["options"], "mode")
        ),
        (&json!("opus"), &json!("plan"))
    );
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(
        current(&rows[0]["options"], "model"),
        "opus",
        "the row says so"
    );

    let (code, message) = refused(set(json!({"chat": chat, "model": "gpt-9"})).await);
    assert_eq!(code, Some(ErrorCode::BadArgs));
    assert!(
        message.contains("its choices:") && message.contains("opus"),
        "{message}"
    );
    let (code, message) =
        refused(set(json!({"chat": chat, "model": "haiku", "mode": "bypassPermissions"})).await);
    assert_eq!(code, Some(ErrorCode::Refused));
    assert!(message.contains("without asking"), "{message}");
    let (code, message) = refused(set(json!({"chat": chat})).await);
    assert_eq!(code, Some(ErrorCode::BadArgs));
    assert!(message.contains("model, effort or mode"), "{message}");
    let (code, message) = refused(set(json!({"chat": chat, "model": "haiku", "nope": 1})).await);
    assert_eq!(code, Some(ErrorCode::BadArgs));
    assert!(message.contains("unknown argument nope"), "{message}");
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(
        (
            current(&rows[0]["options"], "model"),
            current(&rows[0]["options"], "mode")
        ),
        (&json!("opus"), &json!("plan")),
        "nothing refused was set"
    );

    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    let (code, message) = refused(set(json!({"chat": chat, "model": "haiku"})).await);
    assert_eq!(code, Some(ErrorCode::Failed));
    assert!(message.contains("closed"), "{message}");
    stop(c, &root).await;
}
