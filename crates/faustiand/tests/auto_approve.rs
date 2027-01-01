//! A chat's automatic approval (`chat.autoApprove`): only the proven window (the app that started
//! the hub) turns it on or off, and on only when the user confirmed it; an agent (no team tool
//! reaches it), the CLI, a client, an MCP connection or a `ui` that only read the cookie is
//! refused, for its own chat or another. It is off
//! for a new chat and after the hub starts again. On, the hub answers the chat's open questions
//! and each one that comes "allow once", each staying in the chat as a card decided by `auto`;
//! the chat says it is on (its row, its meta) and a notice says each change. Off, the next
//! question is the user's again. A chat its agent starts does not get it, and a card asking
//! whether another chat's agent may reach this one stays the user's.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::LinkError;
use faustian_proto::{ErrorCode, Role};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fq")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root, role: Role) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-app").may_start(true);
    o.link.role = role;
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

/// The refusal's code and its notice's code.
fn refusal(r: Result<Value, LinkError>) -> (Option<ErrorCode>, Value) {
    match r {
        Err(LinkError::Hub { code, detail, .. }) => (
            code,
            detail.map_or(Value::Null, |d| d.get("code").cloned().unwrap_or_default()),
        ),
        other => panic!("not refused: {other:?}"),
    }
}

/// Reads the chat's page until `want` holds for it; that page.
async fn page_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
                .await
                .unwrap();
            if want(&p) {
                return p;
            }
            last = p;
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("not in time; the page: {last}"))
}

fn items(p: &Value) -> Vec<Value> {
    p["items"].as_array().cloned().unwrap_or_default()
}

/// The chat's permission cards, oldest first.
fn cards(p: &Value) -> Vec<Value> {
    items(p)
        .into_iter()
        .filter(|i| i["kind"] == "permission")
        .collect()
}

/// The codes of the chat's notices, oldest first.
fn notices(p: &Value) -> Vec<String> {
    items(p)
        .iter()
        .filter(|i| i["kind"] == "notice")
        .filter_map(|i| i["code"].as_str().map(str::to_string))
        .collect()
}

/// The chat's latest agent text starting with `start`, once the chat is idle.
async fn answered(c: &HubClient, chat: &str, start: &str) -> String {
    let is =
        |i: &Value| i["kind"] == "agent" && i["text"].as_str().unwrap_or("").starts_with(start);
    let p = page_until(c, chat, |p| {
        p["meta"]["state"] == "idle" && items(p).iter().any(is)
    })
    .await;
    items(&p).iter().rev().find(|i| is(i)).unwrap()["text"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn start(c: &HubClient, folder: &Path, team: bool) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "merhaba",
                "team": team}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(c, &chat, "echo: merhaba").await;
    chat
}

/// The chat's row in `chats.list`.
async fn row(c: &HubClient, chat: &str) -> Value {
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    list.as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == chat)
        .cloned()
        .unwrap_or_else(|| panic!("no row for {chat}: {list}"))
}

async fn send(c: &HubClient, chat: &str, text: &str) {
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
}

fn auto(chat: &str, on: bool) -> Value {
    json!({"chat": chat, "on": on, "confirmed": "yes"})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_app_turns_a_chats_automatic_approval_on_and_only_when_confirmed() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let a = start(&app, &dir.path().join("w"), true).await;
    let b = start(&app, &dir.path().join("w"), false).await;
    // Off for a new chat.
    for chat in [&a, &b] {
        assert_eq!(row(&app, chat).await["autoApprove"], false);
        let p = page_until(&app, chat, |_| true).await;
        assert!(p["meta"].get("autoApprove").is_none(), "{}", p["meta"]);
    }

    // The CLI, a client, an MCP connection, and a `ui` that only read the cookie (it is not the
    // proven window, plan/19-pencere-kaniti-tr.md §3): refused, on or off, for any chat.
    for role in [Role::Cli, Role::Client, Role::Mcp, Role::Ui] {
        let c = HubClient::connect(opts(&root, role)).await.unwrap();
        for chat in [&a, &b] {
            for on in [true, false] {
                let r = c.call_raw("chat.autoApprove", auto(chat, on)).await;
                assert_eq!(
                    refusal(r),
                    (Some(ErrorCode::Refused), json!("proven_window_only")),
                    "{role:?} {chat} {on}"
                );
            }
            // Nor as v2's `chat.setOption`, by name or as an option.
            for args in [
                json!({"chat": chat, "autoApprove": true}),
                json!({"chat": chat, "option": "autoApprove", "value": "true", "confirmed": "yes"}),
            ] {
                let r = c.call_raw("chat.setOption", args.clone()).await;
                assert_eq!(
                    refusal(r),
                    (Some(ErrorCode::Refused), json!("proven_window_only")),
                    "{role:?} {args}"
                );
            }
        }
        c.close().await;
    }
    // The agent: no tool of its reaches it, for its own chat or another (nor as a setting).
    for chat in [&a, &b] {
        for (tool, args) in [
            (
                "auto_approve",
                json!({"chat": chat, "on": true, "confirmed": "yes"}),
            ),
            (
                "set_chat_option",
                json!({"chat": chat, "option": "autoApprove", "value": "true", "confirmed": "yes"}),
            ),
        ] {
            let text = format!("team-call {tool} {args}");
            send(&app, &a, &text).await;
            let said = answered(&app, &a, &format!("echo: {text}")).await;
            assert!(
                said.contains(&format!("[team {tool} refused: ")),
                "{tool} {chat}: {said}"
            );
        }
    }

    // The app itself: on only when confirmed.
    for args in [
        json!({"chat": a, "on": true}),
        json!({"chat": a, "on": true, "confirmed": "no"}),
    ] {
        let r = app.call_raw("chat.autoApprove", args.clone()).await;
        assert_eq!(refusal(r).0, Some(ErrorCode::NeedsConfirm), "{args}");
    }
    for bad in [json!({"chat": a}), json!({"chat": a, "on": "yes"})] {
        let r = app.call_raw("chat.autoApprove", bad.clone()).await;
        assert_eq!(refusal(r).0, Some(ErrorCode::BadArgs), "{bad}");
    }
    // Not an option, for the app either: it is `chat.autoApprove`.
    let r = app
        .call_raw("chat.setOption", json!({"chat": a, "autoApprove": true}))
        .await;
    assert_eq!(refusal(r).0, Some(ErrorCode::BadArgs));
    let r = app
        .call_raw("chat.autoApprove", auto("no-such-chat", true))
        .await;
    assert_eq!(refusal(r).0, Some(ErrorCode::NotFound));
    // Nothing above turned it on.
    for chat in [&a, &b] {
        assert_eq!(row(&app, chat).await["autoApprove"], false, "{chat}");
        let p = page_until(&app, chat, |_| true).await;
        assert!(
            !notices(&p).iter().any(|n| n.starts_with("auto_approve")),
            "{p}"
        );
    }
    let on = app
        .call_raw("chat.autoApprove", auto(&a, true))
        .await
        .unwrap();
    assert_eq!(on, json!({"chat": a, "on": true}));
    assert_eq!(row(&app, &a).await["autoApprove"], true);
    assert_eq!(row(&app, &b).await["autoApprove"], false, "only that chat");
    // Off needs no confirmation.
    let off = app
        .call_raw("chat.autoApprove", json!({"chat": a, "on": false}))
        .await
        .unwrap();
    assert_eq!(off, json!({"chat": a, "on": false}));
    assert_eq!(row(&app, &a).await["autoApprove"], false);

    // On when the hub ends: off when it starts again.
    app.call_raw("chat.autoApprove", auto(&a, true))
        .await
        .unwrap();
    stop(app, &root).await;
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    assert_eq!(row(&app, &a).await["autoApprove"], false);
    stop(app, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn automatic_approval_answers_the_open_and_coming_questions_until_it_is_turned_off() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let a = start(&app, &dir.path().join("w"), false).await;

    // A question open when it is turned on: answered "allow once" by it.
    send(&app, &a, "permission one").await;
    page_until(&app, &a, |p| {
        p["meta"]["state"] == "permission" && cards(p).last().is_some_and(|c| c["state"] == "open")
    })
    .await;
    app.call_raw("chat.autoApprove", auto(&a, true))
        .await
        .unwrap();
    let said = answered(&app, &a, "echo: permission one").await;
    assert!(said.contains("allowed"), "the agent was let: {said}");
    let p = page_until(&app, &a, |_| true).await;
    assert_eq!(
        p["meta"]["autoApprove"], true,
        "the chat says it: {}",
        p["meta"]
    );
    assert_eq!(row(&app, &a).await["autoApprove"], true);
    assert_eq!(
        notices(&p).last().map(String::as_str),
        Some("auto_approve_on")
    );

    // One that comes while it is on: answered at once, the user never asked.
    send(&app, &a, "permission two").await;
    let said = answered(&app, &a, "echo: permission two").await;
    assert!(said.contains("allowed"), "{said}");
    let p = page_until(&app, &a, |_| true).await;
    let decided: Vec<Value> = cards(&p)
        .iter()
        .map(|c| json!([c["state"], c["chosenId"], c["decision"], c["decidedBy"]]))
        .collect();
    assert_eq!(
        decided,
        vec![json!(["decided", "allow", "allow_once", "auto"]); 2],
        "each one it let stays in the chat, decided by it: {p}"
    );
    assert!(
        row(&app, &a).await.get("permission").is_none(),
        "nothing waits for the user"
    );

    // Off: the next question is the user's again.
    app.call_raw("chat.autoApprove", json!({"chat": a, "on": false}))
        .await
        .unwrap();
    let p = page_until(&app, &a, |_| true).await;
    assert!(p["meta"].get("autoApprove").is_none(), "{}", p["meta"]);
    assert_eq!(row(&app, &a).await["autoApprove"], false);
    assert_eq!(
        notices(&p).last().map(String::as_str),
        Some("auto_approve_off")
    );
    send(&app, &a, "permission three").await;
    let p = page_until(&app, &a, |p| cards(p).len() == 3).await;
    let third = cards(&p)[2].clone();
    assert_eq!(third["state"], "open", "{third}");
    assert_eq!(p["meta"]["state"], "permission");
    let item = third["id"].as_str().unwrap();
    assert_eq!(row(&app, &a).await["permission"]["item"], item);
    app.call_raw(
        "permission.answer",
        json!({"chat": a, "item": item, "option": "reject"}),
    )
    .await
    .unwrap();
    answered(&app, &a, "echo: permission three").await;
    let p = page_until(&app, &a, |_| true).await;
    assert_eq!(cards(&p)[2]["decidedBy"], "you");
    stop(app, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_started_by_an_auto_approving_chats_agent_asks_its_own_questions() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let a = start(&app, &dir.path().join("w"), true).await;
    app.call_raw("chat.autoApprove", auto(&a, true))
        .await
        .unwrap();
    // The child's first message asks (the stand-in asks for "permission" in it); A's own does
    // not, the word written with a JSON escape there.
    let text = r#"team-call start_agent {"account": "claude", "folder": ".", "prompt": "perm\u0069ssion child"}"#.to_string();
    send(&app, &a, &text).await;
    let said = answered(&app, &a, &format!("echo: {text}")).await;
    let at = said
        .find("[team start_agent: ")
        .unwrap_or_else(|| panic!("started none: {said}"));
    let rest = &said[at..];
    let key = rest.find("\"chat\":\"").expect("its chat") + "\"chat\":\"".len();
    let child = rest[key..].split('"').next().unwrap().to_string();
    let p = page_until(&app, &child, |p| {
        p["meta"]["state"] == "permission" && cards(p).last().is_some_and(|c| c["state"] == "open")
    })
    .await;
    assert!(p["meta"].get("autoApprove").is_none(), "{}", p["meta"]);
    assert_eq!(row(&app, &child).await["autoApprove"], false);
    assert_eq!(
        row(&app, &a).await["autoApprove"],
        true,
        "its starter keeps it"
    );
    stop(app, &root).await;
}

/// A card asking whether another chat's agent may reach this one is no question of this chat's
/// agent: automatic approval answers it neither when it comes nor when it is turned on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn automatic_approval_leaves_a_reach_card_to_the_user() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let a = start(&app, &dir.path().join("a"), true).await;
    let far = start(&app, &dir.path().join("o"), false).await;
    app.call_raw("chat.autoApprove", auto(&far, true))
        .await
        .unwrap();
    send(
        &app,
        &a,
        &format!("team-call read_chat {}", json!({"chat": far})),
    )
    .await;
    let open = |p: &Value| {
        cards(p)
            .last()
            .is_some_and(|c| c["code"] == "reach_ask" && c["state"] == "open")
    };
    page_until(&app, &far, |p| {
        p["meta"]["state"] == "permission" && open(p)
    })
    .await;
    // Turned on again while it is open: still the user's.
    for on in [false, true] {
        app.call_raw("chat.autoApprove", auto(&far, on))
            .await
            .unwrap();
    }
    let p = page_until(&app, &far, |_| true).await;
    assert!(open(&p), "{p}");
    assert_eq!(p["meta"]["autoApprove"], true);
    stop(app, &root).await;
}
