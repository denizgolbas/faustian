//! A chat's outcome after its turn: `limit` when the account's usage limit stopped it (said as
//! an ordinary answer, or in the turn's error), with `resetsAt` when the agent said when it
//! opens again; `interrupted` when the turn was stopped; `done` when it finished. The chat's
//! meta (what its page reads) says the same. What an agent says of its account's rate limit is
//! told to the page as it is said (`accounts.changed`).

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fl")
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

/// Reads the chat's row until `want` holds for it (and the chat is idle); that row.
async fn row_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let rows = c.call_raw("chats.list", json!({})).await.unwrap();
            let row = rows
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["key"] == chat)
                .cloned()
                .unwrap_or(Value::Null);
            if row["state"] == "idle" && want(&row) {
                return row;
            }
        }
    })
    .await
    .expect("in time")
}

/// The chat page's meta says the same as its row: the outcome, and resetsAt with a limit.
async fn meta_agrees(c: &HubClient, chat: &str, row: &Value) {
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let meta = &page["meta"];
    assert_eq!(meta["outcome"], row["outcome"], "{meta}");
    assert_eq!(meta.get("resetsAt"), row.get("resetsAt"), "{meta}");
}

async fn send(c: &HubClient, chat: &str, text: &str) {
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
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
async fn a_turn_stopped_by_the_usage_limit_says_so_and_when_it_opens() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hit-limit"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();

    // "You've hit your limit · resets 7pm (Europe/Istanbul)": the next 7pm there.
    let row = row_until(&c, &chat, |r| r["outcome"] == "limit").await;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let at = row["resetsAt"].as_i64().expect("resetsAt");
    assert!(at > now && at <= now + 24 * 3_600_000, "{at} after {now}");
    assert_eq!(at % 3_600_000, 0, "on the hour (Istanbul is UTC+3)");
    meta_agrees(&c, &chat, &row).await;

    send(&c, &chat, "hello").await;
    let row = row_until(&c, &chat, |r| r["outcome"] == "done").await;
    assert!(row.get("resetsAt").is_none(), "{row}");
    meta_agrees(&c, &chat, &row).await;

    // In the turn's error, with the time as seconds. The notice is the limit's own, with its
    // time and the agent's words, for the window to put in the user's words; its English text
    // has no raw "|1767225600".
    send(&c, &chat, "quota-error").await;
    let row = row_until(&c, &chat, |r| r["outcome"] == "limit").await;
    assert_eq!(row["resetsAt"], 1_767_225_600_000i64);
    meta_agrees(&c, &chat, &row).await;
    let last = last_notice(&c, &chat).await;
    assert_eq!(
        (&last["code"], &last["args"]),
        (
            &json!("usage_limit"),
            &json!({"error": "the agent answered with error -32000: Claude AI usage limit reached|1767225600",
                "resetsAt": 1_767_225_600_000i64})
        ),
        "{last}"
    );
    let text = last["text"].as_str().unwrap();
    assert!(
        text.starts_with("The account's usage limit is reached; it opens again at ")
            && !text.contains('|'),
        "{text}"
    );

    // Stopped: cut off.
    send(&c, &chat, "slow").await;
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if p["meta"]["state"] == "running" {
                break;
            }
        }
    })
    .await
    .expect("the slow turn runs");
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    let row = row_until(&c, &chat, |r| r["outcome"] == "interrupted").await;
    assert!(row.get("resetsAt").is_none());
    meta_agrees(&c, &chat, &row).await;

    // A refusal is the agent's finished answer.
    send(&c, &chat, "refuse").await;
    row_until(&c, &chat, |r| r["outcome"] == "done").await;
    let last = last_notice(&c, &chat).await;
    assert_eq!(
        (&last["code"], &last["args"]),
        (&json!("turn_ended"), &json!({"reason": "refusal"})),
        "not at the limit: the refusal's own notice"
    );

    // Refused at the limit: said as the limit, with when it opens and the agent's answer.
    send(&c, &chat, "hit-limit refuse").await;
    let row = row_until(&c, &chat, |r| r["outcome"] == "limit").await;
    let last = last_notice(&c, &chat).await;
    assert_eq!(last["code"], "usage_limit", "{last}");
    assert_eq!(last["args"]["resetsAt"], row["resetsAt"], "{last}");
    assert!(
        last["args"]["error"]
            .as_str()
            .is_some_and(|e| e.contains("hit your limit")),
        "{last}"
    );
    stop(c, &root).await;
}

/// The chat's last notice.
async fn last_notice(c: &HubClient, chat: &str) -> Value {
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|i| i["kind"] == "notice")
        .cloned()
        .expect("a notice")
}

/// The account's row in `accounts.list`.
async fn account(c: &HubClient, id: &str) -> Value {
    let r = c.call_raw("accounts.list", json!({})).await.unwrap();
    r["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("no account {id}: {r}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_account_says_what_its_agent_last_said_of_its_rate_limit() {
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
    row_until(&c, &chat, |r| r["outcome"] == "done").await;
    let row = account(&c, "claude").await;
    assert!(
        row.get("rateLimit").is_none() && row.get("usage").is_none(),
        "nothing said yet: its use is unknown, none guessed: {row}"
    );

    // A warning in a usage update: kept as it said, its reset in ms; no limit yet.
    send(&c, &chat, "rate-warning").await;
    row_until(&c, &chat, |r| r["outcome"] == "done").await;
    let row = account(&c, "claude").await;
    let rl = &row["rateLimit"];
    assert_eq!(
        (
            &rl["status"],
            &rl["type"],
            &rl["utilization"],
            &rl["resetsAt"]
        ),
        (
            &json!("allowed_warning"),
            &json!("five_hour"),
            &json!(0.8),
            &json!(1_830_297_600_000i64)
        ),
        "{row}"
    );
    assert!(rl["seenAt"].as_i64().is_some_and(|t| t > 0), "{row}");
    assert!(row.get("limit").is_none(), "{row}");
    // As v2's usage bars list it.
    assert_eq!(
        row["usage"],
        json!([{"name": "win5h", "percent": 80.0, "resetsAt": 1_830_297_600_000i64}]),
        "{row}"
    );

    // Refused by the limit, said only in the error's data: the turn stopped at the limit, with
    // the reset Claude Code gave; the account says both.
    send(&c, &chat, "rate-rejected").await;
    let summary = row_until(&c, &chat, |r| r["outcome"] == "limit").await;
    assert_eq!(summary["resetsAt"], 1_830_297_600_000i64);
    let row = account(&c, "claude").await;
    assert_eq!(
        (
            &row["limit"],
            &row["resetsAt"],
            &row["rateLimit"]["status"],
            &row["rateLimit"]["type"]
        ),
        (
            &json!(true),
            &json!(1_830_297_600_000i64),
            &json!("rejected"),
            &json!("seven_day")
        ),
        "{row}"
    );

    // Said rejected with a reset that has passed: allowed again, without the old use; when it
    // was said and its reset still there, for the page to tell.
    send(&c, &chat, "rate-passed").await;
    row_until(&c, &chat, |r| r["outcome"] == "done").await;
    let row = account(&c, "claude").await;
    let rl = &row["rateLimit"];
    assert_eq!(
        (&rl["status"], &rl["type"], &rl["resetsAt"]),
        (
            &json!("allowed"),
            &json!("seven_day"),
            &json!(1_767_225_600_000i64)
        ),
        "{row}"
    );
    assert!(rl.get("utilization").is_none(), "{row}");
    assert!(rl["seenAt"].as_i64().is_some_and(|t| t > 0), "{row}");
    assert!(row.get("limit").is_none(), "{row}");
    assert!(
        row.get("usage").is_none(),
        "no use said since the reset: {row}"
    );

    // As Claude Code 2 says it, the use only in its windows: the type's window's is the use, and
    // each window is there for both bars.
    send(&c, &chat, "rate-windows").await;
    row_until(&c, &chat, |r| r["outcome"] == "done").await;
    let row = account(&c, "claude").await;
    let rl = &row["rateLimit"];
    assert_eq!(
        (&rl["status"], &rl["type"], &rl["utilization"]),
        (&json!("allowed"), &json!("seven_day"), &json!(0.23)),
        "{row}"
    );
    assert_eq!(rl["windows"]["five_hour"]["utilization"], 0.5, "{row}");
    assert_eq!(
        rl["windows"]["seven_day"]["resetsAt"], 1_830_297_600_000i64,
        "{row}"
    );
    assert_eq!(
        row["usage"],
        json!([
            {"name": "win5h", "percent": 50.0, "resetsAt": 1_830_297_600_000i64},
            {"name": "winWeek", "percent": 23.0, "resetsAt": 1_830_297_600_000i64}
        ]),
        "{row}"
    );
    stop(c, &root).await;
}

/// What its agent says of an account's rate limit goes to the page as it is said
/// (`accounts.changed`, its rows' `rateLimit`), not at the next `accounts.list`: once for each
/// new thing said, and not again for the same said again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_accounts_new_rate_limit_is_told_without_asking() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (_, mut events) = c
        .subscribe(faustian_link::Subscription::events(serde_json::Map::new()))
        .await
        .unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "rate-warning"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    row_until(&c, &chat, |r| r["outcome"] == "done").await;
    // The same said again, then something new.
    send(&c, &chat, "rate-warning").await;
    row_until(&c, &chat, |r| r["outcome"] == "done").await;
    send(&c, &chat, "rate-windows").await;

    let mut told: Vec<Value> = Vec::new();
    tokio::time::timeout(std::time::Duration::from_secs(20), async {
        loop {
            if let faustian_link::StreamItem::Event(ev) =
                events.next().await.expect("the stream goes on")
                && ev.event == "accounts.changed"
            {
                let rl = ev.data["accounts"][0]["rateLimit"].clone();
                let windows = rl["type"] == "seven_day";
                if !rl.is_null() {
                    told.push(rl);
                }
                if windows {
                    return;
                }
            }
        }
    })
    .await
    .expect("the new rate limit told in time");
    let warnings = told
        .iter()
        .filter(|rl| rl["status"] == "allowed_warning")
        .count();
    assert_eq!(
        warnings, 1,
        "the same said again is not told again: {told:?}"
    );
    assert_eq!(
        (&told[0]["type"], &told[0]["utilization"]),
        (&json!("five_hour"), &json!(0.8)),
        "{told:?}"
    );
    let last = told.last().unwrap();
    assert_eq!(last["windows"]["five_hour"]["utilization"], 0.5, "{told:?}");
    stop(c, &root).await;
}
