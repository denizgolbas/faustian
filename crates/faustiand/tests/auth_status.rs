//! Who an account is signed in as, as its agents say it (Claude's adapter's
//! `_auth/status_update`, from Claude Code's own `claude auth status`; Faustian reads no
//! keychain): `accounts.list` and `accounts.changed` say it over what the account's folder
//! says, while that folder's `.claude.json` is as it was then. Signed out in a way the folder
//! does not show (an ended sign-in), the account says so and how to sign in; signed in with an
//! API key, which the folder does not show either, it is signed in. What an agent said never
//! keeps a chat from starting. (The stand-in agent says it on cue: "auth-…".)

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, StreamItem, Subscription};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fa")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// A hub with the stand-in agent; `sign_in`: the sign-in is looked at all the same.
fn opts(root: &Root, sign_in: bool) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    let mut program = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"));
    if sign_in {
        program = program.env(faustiand::hub::TEST_SIGN_IN_ENV, "1");
    }
    o.starter.program = Some(program);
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

/// The next `accounts.changed` event's first account.
async fn changed(events: &mut EventStream) -> Value {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on")
                && ev.event == "accounts.changed"
            {
                return ev.data["accounts"][0].clone();
            }
        }
    })
    .await
    .expect("accounts.changed in time")
}

async fn account(c: &HubClient) -> Value {
    c.call_raw("accounts.list", json!({})).await.unwrap()["accounts"][0].clone()
}

/// What an account row says of the sign-in: whether it is signed in, as what, and how to sign
/// in. Not how many of its chats are at work (`running`): a row that says only that may go at
/// any time (a turn's rate news, a chat that started or ended).
fn sign_in_of(row: &Value) -> (Value, Value, Value) {
    (
        row["signedIn"].clone(),
        row["auth"].clone(),
        row["signIn"].clone(),
    )
}

/// The next `accounts.changed` row that says something else of the sign-in than `before`:
/// rows that say only how many chats are at work are passed over.
async fn sign_in_news(events: &mut EventStream, before: &Value) -> Value {
    loop {
        let row = changed(events).await;
        if sign_in_of(&row) != sign_in_of(before) {
            return row;
        }
    }
}

/// `accounts.list`'s first account once `done` holds for it (within 20 s). It polls: the same
/// word kept anew leaves the row as it was, and the hub tells `accounts.changed` only of a
/// changed row (`accounts_told`), so no event says it.
async fn account_until(c: &HubClient, done: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let row = account(c).await;
            if done(&row) {
                return row;
            }
            last = row;
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("not in time: {last}"))
}

/// The chat's page once its agent has answered `n` times and the chat is idle.
async fn answered(c: &HubClient, chat: &str, n: usize) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let page = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            let answers = page["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["kind"] == "agent")
                .count();
            if answers >= n && page["meta"]["state"] == "idle" {
                return page;
            }
            last = page;
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("not in time: {last}"))
}

async fn start(c: &HubClient, folder: &Path, prompt: &str) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": prompt}),
        )
        .await
        .unwrap();
    r["chat"].as_str().unwrap().to_string()
}

async fn send(c: &HubClient, chat: &str, text: &str) {
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
}

/// What Claude Code's `/login` leaves, written as it writes it: a temporary file, renamed.
fn sign_in(account: &Path) {
    let tmp = account.join(".claude.json.tmp.1.2");
    std::fs::write(&tmp, r#"{"oauthAccount": {"accountUuid": "test"}}"#).unwrap();
    std::fs::rename(&tmp, account.join(".claude.json")).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ended_sign_in_the_agent_says_is_shown_and_does_not_hold_back_a_start() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root, true)).await.unwrap();
    let (_, mut events) = c.subscribe(Subscription::events(Map::new())).await.unwrap();
    let folder = root.path().join("accounts").join("claude");
    std::fs::create_dir_all(&folder).unwrap();
    sign_in(&folder);
    // As the folder says it, no agent having said anything yet.
    let folder_says = changed(&mut events).await;
    assert_eq!(folder_says["signedIn"], true, "{folder_says}");
    let chat = start(&c, &dir.path().join("work"), "hello").await;
    answered(&c, &chat, 1).await;
    assert!(account(&c).await.get("auth").is_none(), "nothing said yet");

    // The agent says it is signed out though the folder still says signed in: the account is
    // signed out, how to sign in again with it.
    send(&c, &chat, "auth-none").await;
    let row = sign_in_news(&mut events, &folder_says).await;
    assert_eq!(row["signedIn"], false, "{row}");
    assert_eq!(
        row["auth"],
        json!({"kind": "none", "label": "Not logged in"}),
        "{row}"
    );
    let command = row["signIn"]["command"].as_str().unwrap();
    assert!(command.contains("CLAUDE_CONFIG_DIR"), "{row}");
    assert_eq!(
        row["signIn"]["then"], "/login",
        "Claude Code has run with it"
    );
    let listed = account(&c).await;
    assert_eq!(
        (&listed["signedIn"], &listed["auth"], &listed["signIn"]),
        (&row["signedIn"], &row["auth"], &row["signIn"]),
        "accounts.list says the same"
    );

    // It does not keep a chat from starting: the folder says signed in, the start goes on
    // (an ended sign-in would fail its turn, saying how to sign in again).
    let other = start(&c, &dir.path().join("other"), "hi").await;
    let page = answered(&c, &other, 1).await;
    assert!(
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["code"] != "sign_in_needed"),
        "{page}"
    );

    // Signed in again, as the agent says: said at once, with what it is signed in as.
    send(&c, &chat, "auth-account").await;
    let row = sign_in_news(&mut events, &row).await;
    let signed_in = row.clone();
    assert_eq!(row["signedIn"], true, "{row}");
    assert_eq!(
        row["auth"],
        json!({"kind": "account", "label": "Claude Max"})
    );
    assert!(row.get("signIn").is_none(), "{row}");
    // The same again is no news, even with the folder written again meanwhile as it was: what
    // the agent says is kept anew, and who the account is signed in as reads the same. Until
    // its word of the folder as it is now is taken in, the folder alone says it (signed in, as
    // nothing said yet): each word may be taken in while its turn runs or after it ended, and a
    // row may go meanwhile (one that says how many chats are at work). No row says anything
    // else of the sign-in.
    sign_in(&folder);
    send(&c, &chat, "auth-account").await;
    answered(&c, &chat, 4).await;
    let listed = account_until(&c, |r| r["auth"] == signed_in["auth"]).await;
    assert_eq!(sign_in_of(&listed), sign_in_of(&signed_in), "{listed}");

    // Signed out in the terminal (the folder changes): the folder says again.
    std::fs::remove_file(folder.join(".claude.json")).unwrap();
    let row = loop {
        let row = changed(&mut events).await;
        if row["signedIn"] == false {
            break row;
        }
        assert!(
            [sign_in_of(&signed_in), sign_in_of(&folder_says)].contains(&sign_in_of(&row)),
            "no news of the sign-in: {row}"
        );
    };
    assert!(
        row.get("auth").is_none(),
        "what the agent said is past: {row}"
    );
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_account_signed_in_with_an_api_key_is_signed_in() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root, true)).await.unwrap();
    let (_, mut events) = c.subscribe(Subscription::events(Map::new())).await.unwrap();
    // Claude Code has run with its folder, which says no sign-in (an API key leaves none
    // there; the stand-in finds one in its settings, as Claude Code does an `apiKeyHelper`).
    let folder = root.path().join("accounts").join("claude");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(".claude.json"),
        r#"{"hasCompletedOnboarding": true}"#,
    )
    .unwrap();
    std::fs::write(
        folder.join("settings.json"),
        r#"{"apiKeyHelper": "echo test"}"#,
    )
    .unwrap();
    let row = account(&c).await;
    assert_eq!(row["signedIn"], false, "{row}");
    // Its first start, before any agent said who it is signed in as, is not held back: the
    // agent is asked, and the message goes.
    let chat = start(&c, &dir.path().join("work"), "hello").await;
    let page = answered(&c, &chat, 1).await;
    assert!(
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["code"] != "sign_in_needed"),
        "{page}"
    );

    let row = changed(&mut events).await;
    assert_eq!(row["signedIn"], true, "{row}");
    assert_eq!(
        row["auth"],
        json!({"kind": "api_key", "label": "Anthropic API key"})
    );
    assert!(row.get("signIn").is_none(), "{row}");
    let listed = account(&c).await;
    assert_eq!(
        (&listed["signedIn"], &listed["auth"]),
        (&row["signedIn"], &row["auth"])
    );
    stop(c, &root).await;
}
