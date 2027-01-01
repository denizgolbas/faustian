//! An agent whose process dies, and how a turn's end is counted, as v2's `session-crash` and
//! `session-exit` tests have it (testing/oracle/units.json; there they drive v2's
//! `AgentSession` with a stub agent, here the hub with `faustian-acp-stub`). An agent that dies
//! in a turn, by itself or killed, leaves its chat failed with its session kept and one notice
//! that says so, and no subagent running; the turn was cut short ("interrupted"). A turn ends
//! done, interrupted by an error, or at the account's limit with when it opens; a new turn
//! counts as working until it ends.
//!
//! Where v3 differs: none in these checks. (A failed chat whose turn had ended is another case,
//! listed in testing/oracle/golden/units/chat-outcome.json.)

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fd")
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

/// A new chat in `folder`, once it is idle: its key and page.
async fn start(c: &HubClient, folder: &Path) -> (String, Value) {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let page = page_until(c, &chat, |p| p["meta"]["state"] == "idle").await;
    (chat, page)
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

fn items<'a>(page: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(move |i| i["kind"] == kind)
}

fn notices(page: &Value) -> Vec<String> {
    items(page, "notice")
        .map(|i| i["text"].as_str().unwrap_or("").to_string())
        .collect()
}

/// The chat's outcome and when its limit opens, the same in its row and on its page.
async fn outcome(c: &HubClient, chat: &str) -> (Value, Value) {
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == chat)
        .cloned()
        .expect("the chat's row");
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let meta = &page["meta"];
    let got = (
        row["outcome"].clone(),
        row.get("resetsAt").cloned().unwrap_or(Value::Null),
    );
    assert_eq!(
        (
            meta["outcome"].clone(),
            meta.get("resetsAt").cloned().unwrap_or(Value::Null)
        ),
        got,
        "the row and the page say the same"
    );
    got
}

/// `chat.restart`, then the session the stand-in took up with `session/load` (`loaded` in its
/// folder; not there when it opened a new one).
async fn taken_up(c: &HubClient, chat: &str, folder: &Path) -> String {
    let _ = std::fs::remove_file(folder.join("loaded"));
    c.call_raw("chat.restart", json!({"chat": chat}))
        .await
        .unwrap();
    page_until(c, chat, |p| p["meta"]["state"] == "idle").await;
    std::fs::read_to_string(folder.join("loaded"))
        .expect("the session taken up")
        .trim()
        .to_string()
}

/// Kills process `pid` at once, from outside (SIGKILL; on Windows TerminateProcess).
fn kill(pid: u32) {
    #[cfg(unix)]
    let status = std::process::Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status();
    #[cfg(windows)]
    let status = std::process::Command::new("taskkill")
        .args(["/F", "/PID", &pid.to_string()])
        .status();
    assert!(status.unwrap().success(), "the agent {pid} killed");
}

/// v2's session-crash: an agent whose process ends by itself in the middle of a turn leaves its
/// chat failed, not idle as if the turn had ended, with its session kept, and says so.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_that_exits_mid_turn_leaves_its_chat_failed_with_its_session_kept() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let folder = dir.path().join("work");
    // "the chat opens"
    let (chat, _) = start(&c, &folder).await;

    c.call_raw("chat.send", json!({"chat": chat, "text": "exit now"}))
        .await
        .unwrap();
    let page = page_until(&c, &chat, |p| {
        p["meta"]["state"] == "failed" && !notices(p).is_empty()
    })
    .await;
    // "the agent dying mid-turn leaves the chat failed" ("and says so":)
    let said = notices(&page);
    assert!(said[0].contains("exited (code 3)"), "{said:?}");
    assert_eq!(
        outcome(&c, &chat).await,
        (json!("interrupted"), Value::Null),
        "a turn the agent died in was cut short"
    );
    // "... with its id kept": started again, the agent takes up its session (`session/load`).
    assert!(!taken_up(&c, &chat, &folder).await.is_empty());
    stop(c, &root).await;
}

/// v2's session-exit, first part: an agent killed in the middle of a turn in which a subagent
/// runs leaves its chat failed, its subagent failed (not left running), one notice for it (not
/// also the dead connection's own error), and the turn cut short ("interrupted").
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_killed_mid_turn_leaves_no_subagent_running_and_one_notice() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let folder = dir.path().join("work");
    // "the stub chat opens idle"
    let (chat, _) = start(&c, &folder).await;
    let pid: u32 = std::fs::read_to_string(folder.join("stub.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();

    // A turn that runs a subagent and never ends (v2's `subagent_update` and `HANG`).
    c.call_raw(
        "chat.send",
        json!({"chat": chat, "text": "run-subagent leave-running hang-turn"}),
    )
    .await
    .unwrap();
    // "the turn runs", "its subagent runs"
    page_until(&c, &chat, |p| {
        p["meta"]["state"] == "running"
            && items(p, "subagent").any(|s| s["state"] == "running")
            && items(p, "agent").any(|a| a["text"].as_str().unwrap_or("").contains("hanging"))
    })
    .await;
    assert_eq!(outcome(&c, &chat).await.0, "working");

    kill(pid);
    ends(pid).await;
    let page = page_until(&c, &chat, |p| p["meta"]["state"] == "failed").await;
    // "a subagent that ran when the process died is not left running"
    let sub = items(&page, "subagent").last().unwrap();
    assert_eq!(
        (&sub["state"], &sub["stopReason"]),
        (&json!("failed"), &json!("exited")),
        "{sub}"
    );
    // "the turn's end is kept: the agent exited", "...which is 'Yarım kaldı'"
    assert_eq!(
        outcome(&c, &chat).await,
        (json!("interrupted"), Value::Null)
    );
    // Started again (the stand-in takes up the session): whatever the dead connection had left
    // to say has been said by now.
    assert!(
        !taken_up(&c, &chat, &folder).await.is_empty(),
        "its session kept"
    );
    let page = page_until(&c, &chat, |p| p["meta"]["state"] == "idle").await;
    // "the raw English error of the dead connection is not shown as well": one notice, the
    // hub's own, which says how to go on.
    let said = notices(&page);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("the agent process exited")
            && said[0].ends_with("Send your message again to start it anew."),
        "{said:?}"
    );
    stop(c, &root).await;
}

/// v2's session-exit, second part: how a turn's end is counted (chatoutcome.js `outcomeOf`). No
/// turn yet: ready; an ordinary end: done; an error: interrupted; the account's limit in the
/// error's words: limit, with when it opens; a new turn is working while it runs, and its end
/// counts again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_turns_end_is_counted_done_interrupted_or_limit() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (chat, _) = start(&c, &dir.path().join("work")).await;
    let turn = |text: &'static str| {
        let c = &c;
        let chat = chat.clone();
        async move {
            let before = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
                .await
                .unwrap()["items"]
                .as_array()
                .unwrap()
                .len();
            c.call_raw("chat.send", json!({"chat": chat, "text": text}))
                .await
                .unwrap();
            // Idle again, with the turn's own items (its user item and what ended it) in.
            page_until(c, &chat, |p| {
                p["meta"]["state"] == "idle" && p["items"].as_array().unwrap().len() >= before + 2
            })
            .await;
        }
    };
    // "no turn yet: ready"
    assert_eq!(outcome(&c, &chat).await, (json!("ready"), Value::Null));
    // "a turn that ended normally: done"
    turn("hello").await;
    assert_eq!(outcome(&c, &chat).await, (json!("done"), Value::Null));
    // "an error ends it half way" (v2's stub: "ERROR: socket hang up")
    turn("fail-midway").await;
    assert_eq!(
        outcome(&c, &chat).await,
        (json!("interrupted"), Value::Null)
    );
    // "the account's limit: limit, with when it opens" (v2's "Claude AI usage limit reached")
    turn("quota-error").await;
    assert_eq!(
        outcome(&c, &chat).await,
        (json!("limit"), json!(1_767_225_600_000i64))
    );
    // "a new turn clears it while it runs"
    c.call_raw("chat.send", json!({"chat": chat, "text": "slow 2s"}))
        .await
        .unwrap();
    page_until(&c, &chat, |p| p["meta"]["state"] == "running").await;
    assert_eq!(outcome(&c, &chat).await, (json!("working"), Value::Null));
    // "...and it ends done again"
    page_until(&c, &chat, |p| p["meta"]["state"] == "idle").await;
    assert_eq!(outcome(&c, &chat).await, (json!("done"), Value::Null));
    stop(c, &root).await;
}
