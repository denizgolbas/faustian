//! Signed in while the hub runs (Claude Code's `/login` in a terminal, with the account's
//! folder): the hub sees it as it happens, from the file events of its own `accounts` folder.
//! Events subscribers get `accounts.changed` with the accounts as `accounts.list` gives them,
//! and a chat that did not start for want of the sign-in starts once more by itself, its first
//! message going once. Signed out: said too. (The stand-in agent, with the sign-in looked at all
//! the same: `FAUSTIAN_TEST_SIGN_IN`.)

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
        .prefix("fg")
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
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
            .env(faustiand::hub::TEST_SIGN_IN_ENV, "1"),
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

/// The next `accounts.changed` event's accounts.
async fn changed(events: &mut EventStream) -> Vec<Value> {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on")
                && ev.event == "accounts.changed"
            {
                return ev.data["accounts"].as_array().unwrap().clone();
            }
        }
    })
    .await
    .expect("accounts.changed in time")
}

/// The chat's page once `done` holds for it.
async fn page_until(c: &HubClient, chat: &str, done: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let page = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if done(&page) {
                return page;
            }
            last = page;
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("not in time: {last}"))
}

fn of_kind<'a>(page: &'a Value, kind: &str) -> Vec<&'a Value> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == kind)
        .collect()
}

fn codes(page: &Value) -> Vec<&str> {
    of_kind(page, "notice")
        .iter()
        .filter_map(|i| i["code"].as_str())
        .collect()
}

/// What Claude Code's `/login` leaves, written as it writes it: a temporary file, renamed.
fn sign_in(account: &Path) {
    let tmp = account.join(".claude.json.tmp.1.2");
    std::fs::write(&tmp, r#"{"oauthAccount": {"accountUuid": "test"}}"#).unwrap();
    std::fs::rename(&tmp, account.join(".claude.json")).unwrap();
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sign_in_in_a_terminal_is_seen_and_the_waiting_chat_starts_by_itself() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (_, mut events) = c.subscribe(Subscription::events(Map::new())).await.unwrap();

    // Not signed in: one chat waits for it; another would fail at start for another reason.
    let waiting = start(&c, &dir.path().join("work"), "hello").await;
    let broken = dir.path().join("broken");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("exit-at-start"), "").unwrap();
    let other = start(&c, &broken, "hi").await;
    for chat in [&waiting, &other] {
        let page = page_until(&c, chat, |p| p["meta"]["state"] == "failed").await;
        assert_eq!(codes(&page), ["sign_in_needed"], "{page}");
    }

    // Signed in: said at once, and the waiting chat's first message goes, once, unasked.
    let account = root.path().join("accounts").join("claude");
    sign_in(&account);
    let accounts = changed(&mut events).await;
    assert_eq!(
        (&accounts[0]["id"], &accounts[0]["signedIn"]),
        (&json!("claude"), &json!(true)),
        "{accounts:?}"
    );
    let page = page_until(&c, &waiting, |p| {
        p["meta"]["state"] == "idle" && !of_kind(p, "agent").is_empty()
    })
    .await;
    let answers: Vec<&Value> = of_kind(&page, "agent").iter().map(|i| &i["text"]).collect();
    assert_eq!(answers, [&json!("echo: hello")]);
    // The other one tried once more and says why it failed this time; no more tries.
    let page = page_until(&c, &other, |p| codes(p).len() == 2).await;
    assert_eq!(codes(&page), ["sign_in_needed", "agent_did_not_start"]);
    sign_in(&account);

    // Signed out: said too.
    std::fs::remove_file(account.join(".claude.json")).unwrap();
    let accounts = changed(&mut events).await;
    assert_eq!(accounts[0]["signedIn"], json!(false), "{accounts:?}");
    let page = c
        .call_raw("chat.page", json!({"chat": other}))
        .await
        .unwrap();
    assert_eq!(codes(&page).len(), 2, "tried once only: {page}");
    stop(c, &root).await;
}
