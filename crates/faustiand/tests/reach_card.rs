//! The card that asks the user whether an agent may reach a chat outside its work (the reach
//! setting `ask`, [`faustiand::reach`]): it is a permission item in that chat (`code:
//! "reach_ask"`, `args: {from, fromName, op, …}`), the chat's state is `permission` while it is
//! open, and only the app's own connection (role `ui`) answers it. "Allow for an hour" lets the
//! op go and the next ones without a card; "Deny" refuses this one and the next ones for a while;
//! "Always allow" is kept in the reach file and holds after the hub starts again. A card left
//! unanswered is refused (`decidedBy: "timeout"`, a `reach_timeout` notice), and one open when
//! the hub ended is refused when it starts again (`decidedBy: "restart"`). The pairs allowed for
//! good are said (`reach.changed`), and only the app takes one away (`reach.unlink`).

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, LinkError, StreamItem, Subscription};
use faustian_proto::{ErrorCode, Role};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fc")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root, role: Role, ask_seconds: &str) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-app").may_start(true);
    o.link.role = role;
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
            .env("FAUSTIAN_REACH_ASK_SECONDS", ask_seconds),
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

/// The chat's cards, oldest first.
fn cards(p: &Value) -> Vec<Value> {
    items(p)
        .into_iter()
        .filter(|i| i["kind"] == "permission" && i["code"] == "reach_ask")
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

async fn start(c: &HubClient, folder: &Path, prompt: &str, team: bool) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": prompt,
                "team": team}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(c, &chat, &format!("echo: {prompt}")).await;
    chat
}

/// The prompt that has the stand-in call `tool` with `args`.
fn call(tool: &str, args: Value) -> String {
    format!("team-call {tool} {args}")
}

/// Sends `text` to `chat` without waiting.
async fn send(c: &HubClient, chat: &str, text: &str) {
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
}

/// `chat`'s open card, once there is one (its page with it).
async fn open_card(c: &HubClient, chat: &str) -> (Value, Value) {
    let p = page_until(c, chat, |p| cards(p).iter().any(|i| i["state"] == "open")).await;
    let card = cards(&p)
        .into_iter()
        .find(|i| i["state"] == "open")
        .unwrap();
    (card, p)
}

fn answer(chat: &str, card: &Value, option: &str) -> Value {
    json!({"chat": chat, "item": card["id"], "option": option})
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

/// The next `reach.changed`'s data.
async fn reach_changed(events: &mut EventStream) -> Value {
    let got = tokio::time::timeout(Duration::from_secs(20), events.next())
        .await
        .expect("reach.changed in time")
        .expect("the stream goes on");
    match got {
        StreamItem::Event(ev) => {
            assert_eq!(ev.event, "reach.changed");
            Value::Object(ev.data)
        }
        other => panic!("expected reach.changed, got {other:?}"),
    }
}

/// The reach file's pairs, once the hub wrote `want` there.
async fn saved_until(root: &Root, want: Value) {
    let path = root.path().join("reach.json");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            check.tick().await;
            if let Ok(b) = std::fs::read(&path) {
                last = serde_json::from_slice::<Value>(&b).unwrap()["always"].clone();
                if last == want {
                    return;
                }
            }
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("the file's pairs are {last}, not {want}"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_user_is_asked_and_only_the_app_answers_for_an_hour_never_or_for_good() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui, "60")))
        .await
        .unwrap();
    let a = start(&app, &dir.path().join("a"), "hello a", true).await;
    let far = start(&app, &dir.path().join("o"), "hello o", false).await;

    // a reads far: a card in far, saying who and what; far is waiting for the user.
    let read = call("read_chat", json!({"chat": far}));
    send(&app, &a, &read).await;
    let (card, p) = open_card(&app, &far).await;
    assert_eq!(
        card["args"],
        json!({"from": a, "fromName": "Chat 1", "op": "read"})
    );
    assert_eq!(card["title"], "Chat 1 wants to read this chat's messages.");
    let options: Vec<(&str, &str)> = card["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| (o["id"].as_str().unwrap(), o["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        options,
        [
            ("allow_hour", "allow_once"),
            ("allow_always", "allow_always"),
            ("reject", "reject_once")
        ]
    );
    assert!(card.get("toolKind").is_none() && card.get("detail").is_none());
    assert_eq!(p["meta"]["state"], "permission", "its agent is idle");

    // Only the app answers it, the hub's proven window: not the CLI, a client, an MCP
    // connection, nor a `ui` that only read the cookie.
    for role in [Role::Cli, Role::Client, Role::Mcp, Role::Ui] {
        let c = HubClient::connect(opts(&root, role, "60")).await.unwrap();
        let r = c
            .call_raw("permission.answer", answer(&far, &card, "allow_hour"))
            .await;
        assert_eq!(
            refusal(r),
            (Some(ErrorCode::Refused), json!("proven_window_only")),
            "{role:?}"
        );
        c.close().await;
    }
    let r = app
        .call_raw("permission.answer", answer(&far, &card, "allow_hour"))
        .await
        .unwrap();
    assert_eq!(
        r,
        json!({"chat": far, "decision": "allow_once", "decidedBy": "you"})
    );
    let echo = answered(&app, &a, &format!("echo: {read}")).await;
    assert!(echo.contains("\"text\":\"hello o\""), "{echo}");
    let p = page_until(&app, &far, |p| p["meta"]["state"] == "idle").await;
    assert_eq!(cards(&p)[0]["state"], "decided");
    assert_eq!(cards(&p)[0]["decidedBy"], "you");
    // For the hour: no card again.
    send(&app, &a, &read).await;
    let echo = answered(&app, &a, &format!("echo: {read}")).await;
    assert!(echo.contains("\"text\":\"hello o\""), "{echo}");
    let p = page_until(&app, &far, |_| true).await;
    assert_eq!(cards(&p).len(), 1, "one card");

    // Deny: refused, and the next call too, with no card.
    let other = start(&app, &dir.path().join("p"), "hello p", false).await;
    let long = "x".repeat(400);
    let message = call("send_message", json!({"chat": other, "text": long}));
    send(&app, &a, &message).await;
    let (card, _) = open_card(&app, &other).await;
    assert_eq!(card["args"]["op"], "message");
    assert_eq!(
        card["args"]["text"],
        format!("{}…", "x".repeat(300)),
        "its first 300 characters"
    );
    app.call_raw("permission.answer", answer(&other, &card, "reject"))
        .await
        .unwrap();
    let echo = answered(&app, &a, &format!("echo: {message}")).await;
    assert!(echo.contains("refused: reach_denied: "), "{echo}");
    let again = call("read_chat", json!({"chat": other}));
    send(&app, &a, &again).await;
    let echo = answered(&app, &a, &format!("echo: {again}")).await;
    assert!(echo.contains("refused: reach_denied: "), "{echo}");
    let p = page_until(&app, &other, |_| true).await;
    assert_eq!(cards(&p).len(), 1, "no second card");
    assert!(
        !items(&p).iter().any(|i| i["text"].as_str() == Some(&long)),
        "nothing was sent"
    );

    // Always: kept in the reach file, and so after the hub starts again.
    let kept = start(&app, &dir.path().join("k"), "hello k", false).await;
    let flag = call(
        "set_chat_flag",
        json!({"chat": kept, "flag": "starred", "on": true}),
    );
    send(&app, &a, &flag).await;
    let (card, _) = open_card(&app, &kept).await;
    assert_eq!(
        (
            &card["args"]["op"],
            &card["args"]["flag"],
            &card["args"]["on"]
        ),
        (&json!("flag"), &json!("starred"), &json!(true))
    );
    assert_eq!(card["title"], "Chat 1 wants to follow this chat.");
    app.call_raw("permission.answer", answer(&kept, &card, "allow_always"))
        .await
        .unwrap();
    let echo = answered(&app, &a, &format!("echo: {flag}")).await;
    assert!(echo.contains("[team set_chat_flag: "), "{echo}");
    let got = app.call_raw("reach.get", json!({})).await.unwrap();
    assert_eq!(got["always"], json!([[a, kept]]));

    // A card open when the hub ends is refused when it starts again.
    let last = start(&app, &dir.path().join("l"), "hello l", false).await;
    send(&app, &a, &call("read_chat", json!({"chat": last}))).await;
    open_card(&app, &last).await;
    stop(app, &root).await;
    let saved: Value =
        serde_json::from_slice(&std::fs::read(root.path().join("reach.json")).unwrap()).unwrap();
    assert_eq!(saved["always"], json!([[a, kept]]));

    let app = HubClient::connect(window::proven(opts(&root, Role::Ui, "60")))
        .await
        .unwrap();
    let p = page_until(&app, &last, |_| true).await;
    let card = cards(&p).pop().unwrap();
    assert_eq!(
        (&card["state"], &card["decision"], &card["decidedBy"]),
        (&json!("expired"), &json!("reject_once"), &json!("restart"))
    );
    assert_ne!(p["meta"]["state"], "permission", "{p}");
    let read_kept = call("read_chat", json!({"chat": kept}));
    send(&app, &a, &read_kept).await;
    let echo = answered(&app, &a, &format!("echo: {read_kept}")).await;
    assert!(echo.contains("\"text\":\"hello k\""), "{echo}");
    let p = page_until(&app, &kept, |_| true).await;
    assert_eq!(cards(&p).len(), 1, "no card: allowed for good");
    stop(app, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_card_left_unanswered_is_a_no_and_its_chat_says_so() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui, "1")))
        .await
        .unwrap();
    let a = start(&app, &dir.path().join("a"), "hello a", true).await;
    let far = start(&app, &dir.path().join("o"), "hello o", false).await;
    let stop_it = call("stop", json!({"chat": far}));
    send(&app, &a, &stop_it).await;
    let echo = answered(&app, &a, &format!("echo: {stop_it}")).await;
    assert!(echo.contains("refused: reach_no_answer: "), "{echo}");
    let p = page_until(&app, &far, |p| p["meta"]["state"] == "idle").await;
    let card = cards(&p).pop().unwrap();
    assert_eq!(card["args"]["op"], "stop");
    assert_eq!(
        (&card["state"], &card["decision"], &card["decidedBy"]),
        (&json!("expired"), &json!("reject_once"), &json!("timeout"))
    );
    let notice = items(&p)
        .into_iter()
        .find(|i| i["kind"] == "notice" && i["code"] == "reach_timeout")
        .expect("the chat says so");
    assert_eq!(notice["args"], json!({"from": a, "fromName": "Chat 1"}));
    // Too late: the card is answered no more.
    let r = app
        .call_raw("permission.answer", answer(&far, &card, "allow_hour"))
        .await;
    assert_eq!(refusal(r).0, Some(ErrorCode::NotFound));
    // A no for a while: no card again.
    send(&app, &a, &stop_it).await;
    let echo = answered(&app, &a, &format!("echo: {stop_it}")).await;
    assert!(echo.contains("refused: reach_denied: "), "{echo}");
    assert_eq!(cards(&page_until(&app, &far, |_| true).await).len(), 1);
    stop(app, &root).await;
}

/// A chat only a card keeps in `permission` is not at work: it closes without `stop`, it is not
/// counted as running, and closing it takes its card away (the waiting call is refused at once).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_only_a_card_holds_is_not_at_work_and_closing_it_takes_the_card_away() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui, "60")))
        .await
        .unwrap();
    let a = start(&app, &dir.path().join("a"), "hello a", true).await;
    let far = start(&app, &dir.path().join("o"), "hello o", false).await;
    let read = call("read_chat", json!({"chat": far}));
    send(&app, &a, &read).await;
    let (card, p) = open_card(&app, &far).await;
    assert_eq!(p["meta"]["state"], "permission");

    // Only a's turn (waiting for the answer) runs on the account.
    let accounts = app.call_raw("accounts.list", json!({})).await.unwrap();
    let row = accounts["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "claude")
        .cloned()
        .unwrap();
    assert_eq!(row["running"], 1, "{row}");

    let r = app.call_raw("chat.close", json!({"chat": far})).await;
    assert_eq!(r.unwrap()["closed"], true, "no stop needed");
    let echo = answered(&app, &a, &format!("echo: {read}")).await;
    assert!(echo.contains("refused: team_closed: "), "{echo}");
    let p = page_until(&app, &far, |_| true).await;
    let gone = cards(&p).pop().unwrap();
    assert_eq!(
        (&gone["id"], &gone["state"]),
        (&card["id"], &json!("cancelled"))
    );
    stop(app, &root).await;
}

/// A card that comes while the chat's own turn runs: the chat says `running`, then `permission`
/// once its turn ends with the card still open, then `idle` once the card is answered.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_card_that_outlives_its_chats_turn_keeps_the_chat_waiting_until_it_is_answered() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui, "60")))
        .await
        .unwrap();
    let a = start(&app, &dir.path().join("a"), "hello a", true).await;
    let far = start(&app, &dir.path().join("o"), "hello o", false).await;
    send(&app, &far, "slow").await;
    page_until(&app, &far, |p| p["meta"]["state"] == "running").await;
    let read = call("read_chat", json!({"chat": far}));
    send(&app, &a, &read).await;
    let (card, p) = open_card(&app, &far).await;
    assert_eq!(p["meta"]["state"], "running", "its own turn goes on");
    app.call_raw("chat.stop", json!({"chat": far}))
        .await
        .unwrap();
    let p = page_until(&app, &far, |p| p["meta"]["state"] != "running").await;
    assert_eq!(p["meta"]["state"], "permission", "the card is still open");
    app.call_raw("permission.answer", answer(&far, &card, "allow_hour"))
        .await
        .unwrap();
    let echo = answered(&app, &a, &format!("echo: {read}")).await;
    assert!(echo.contains("\"text\":\"hello o\""), "{echo}");
    page_until(&app, &far, |p| p["meta"]["state"] == "idle").await;
    stop(app, &root).await;
}

/// The pairs the user let reach each other for good are seen (`reach.get`, `reach.changed`) and
/// only the app takes one away (`reach.unlink`): then the user is asked again. A deleted chat's
/// pairs go with it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_user_sees_the_pairs_allowed_for_good_and_only_the_app_takes_one_away() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui, "60")))
        .await
        .unwrap();
    let mut kinds = Map::new();
    kinds.insert("kinds".into(), json!(["reach.changed"]));
    let (_, mut events) = app.subscribe(Subscription::events(kinds)).await.unwrap();
    let a = start(&app, &dir.path().join("a"), "hello a", true).await;
    let far = start(&app, &dir.path().join("o"), "hello o", false).await;
    let read = call("read_chat", json!({"chat": far}));

    // "Always allow": the pair is said at once.
    send(&app, &a, &read).await;
    let (card, _) = open_card(&app, &far).await;
    app.call_raw("permission.answer", answer(&far, &card, "allow_always"))
        .await
        .unwrap();
    let pair = if a < far {
        json!([[a, far]])
    } else {
        json!([[far, a]])
    };
    assert_eq!(
        reach_changed(&mut events).await,
        json!({"reach": "ask", "always": pair, "mayStart": true,
            "mayCreateProjects": false})
    );
    answered(&app, &a, &format!("echo: {read}")).await;
    saved_until(&root, pair.clone()).await;

    // Only the app takes it away: a window that did not start the hub (`Role::Ui` with no window
    // key) neither (plan/19-pencere-kaniti-tr.md §3).
    for role in [Role::Cli, Role::Client, Role::Mcp, Role::Ui] {
        let c = HubClient::connect(opts(&root, role, "60")).await.unwrap();
        let r = c.call_raw("reach.unlink", json!({"chats": [a, far]})).await;
        assert_eq!(
            refusal(r),
            (Some(ErrorCode::Refused), json!("proven_window_only")),
            "{role:?}"
        );
        c.close().await;
    }
    for chats in [json!([a]), json!([a, a]), json!([a, far, a])] {
        let r = app.call_raw("reach.unlink", json!({"chats": chats})).await;
        assert_eq!(refusal(r).0, Some(ErrorCode::BadArgs), "{chats}");
    }
    let got = app.call_raw("reach.get", json!({})).await.unwrap();
    assert_eq!(got["always"], pair, "still there");
    // Named, so the settings can say whom.
    let named = |got: &Value| {
        let mut rows: Vec<(String, String, bool)> = got["chats"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c["chat"].as_str().unwrap().to_string(),
                    c["nickname"].as_str().unwrap().to_string(),
                    c["closed"].as_bool().unwrap(),
                )
            })
            .collect();
        rows.sort();
        rows
    };
    let mut want = vec![
        (a.clone(), "Chat 1".to_string(), false),
        (far.clone(), "Chat 2".to_string(), false),
    ];
    want.sort();
    assert_eq!(named(&got), want);

    // Either order; the file and reach.changed say it, and the next read asks again.
    let left = app
        .call_raw("reach.unlink", json!({"chats": [far, a]}))
        .await
        .unwrap();
    assert_eq!(
        left,
        json!({"reach": "ask", "always": [], "mayStart": true,
            "mayCreateProjects": false})
    );
    assert_eq!(reach_changed(&mut events).await, left);
    saved_until(&root, json!([])).await;
    let again = app
        .call_raw("reach.unlink", json!({"chats": [a, far]}))
        .await
        .unwrap();
    assert_eq!(again, left, "a pair that is not there is no change");
    send(&app, &a, &read).await;
    let (card, _) = open_card(&app, &far).await;

    // A deleted chat's pairs go with it.
    app.call_raw("permission.answer", answer(&far, &card, "allow_always"))
        .await
        .unwrap();
    assert_eq!(reach_changed(&mut events).await["always"], pair);
    answered(&app, &a, &format!("echo: {read}")).await;
    // A closed chat is still named, and said closed.
    app.call_raw("chat.close", json!({"chat": far, "stop": true}))
        .await
        .unwrap();
    let got = app.call_raw("reach.get", json!({})).await.unwrap();
    let closed: Vec<bool> = named(&got)
        .into_iter()
        .filter(|(k, ..)| *k == far)
        .map(|(.., c)| c)
        .collect();
    assert_eq!(closed, [true], "{got}");
    app.call_raw("chat.forget", json!({"chat": far}))
        .await
        .unwrap();
    assert_eq!(
        reach_changed(&mut events).await,
        json!({"reach": "ask", "always": [], "mayStart": true,
            "mayCreateProjects": false})
    );
    saved_until(&root, json!([])).await;

    // The setting itself is said too.
    app.call_raw("reach.set", json!({"reach": "linked"}))
        .await
        .unwrap();
    assert_eq!(
        reach_changed(&mut events).await,
        json!({"reach": "linked", "always": [], "mayStart": true,
            "mayCreateProjects": false})
    );
    stop(app, &root).await;
}
