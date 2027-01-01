//! An account is warned when a usage window its agent said passes a share of the limit
//! registry's `accounts.quotaWarn` (plan/18: 80% and 95%): its `accounts.list` row has
//! `quotaWarn` (the window, past the highest share, a whole percent), and each open chat of
//! the account has one notice `quota_warn` per share in a window's period; a higher share is said again, a new
//! period starts over, and a use not said is no warning. Only the stand-in agent, in a scratch
//! data root.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use serde_json::{Value, json};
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

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1")
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

async fn page(c: &HubClient, chat: &str) -> Value {
    c.call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap()
}

/// Sends `text` and waits until its turn has ended (the stand-in's echo of it).
async fn said(c: &HubClient, chat: &str, text: &str) {
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
    let echo = format!("echo: {text}");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = page(c, chat).await;
            if p["meta"]["state"] == "idle"
                && p["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i["text"] == echo)
            {
                return;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no answer to {text}"));
}

/// The chat's `quota_warn` notices, oldest first.
async fn warnings(c: &HubClient, chat: &str) -> Vec<Value> {
    page(c, chat).await["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "notice" && i["code"] == "quota_warn")
        .cloned()
        .collect()
}

async fn row(c: &HubClient, id: &str) -> Value {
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
async fn an_account_is_warned_once_at_80_and_once_at_95_percent_of_a_window() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let work = dir.path().join("a");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(
        root.path().join("accounts.json"),
        json!([{"id": "claude", "tool": "claude", "label": "Work"}]).to_string(),
    )
    .unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": work.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    // Two more chats of the account: one open, one closed.
    let mut more = Vec::new();
    for name in ["b", "c"] {
        let folder = dir.path().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        let r = c
            .call_raw(
                "agent.start",
                json!({"account": "claude", "folder": folder.to_string_lossy()}),
            )
            .await
            .unwrap();
        more.push(r["chat"].as_str().unwrap().to_string());
    }
    let (open, closed) = (more[0].clone(), more[1].clone());
    c.call_raw("chat.close", json!({"chat": closed, "stop": true}))
        .await
        .unwrap();

    // No use said: no warning, none in the row.
    said(&c, &chat, "hello").await;
    assert!(row(&c, "claude").await.get("quotaWarn").is_none());
    // Below 80%: none.
    said(&c, &chat, "rate-use:five_hour:0.5").await;
    assert!(row(&c, "claude").await.get("quotaWarn").is_none());
    assert!(warnings(&c, &chat).await.is_empty());

    // Past 80%: said once, in the row and in the chat.
    said(&c, &chat, "rate-use:five_hour:0.82").await;
    let warned = json!({"name": "win5h", "percent": 82, "resetsAt": 1_830_297_600_000_i64,
        "at": 80});
    assert_eq!(row(&c, "claude").await["quotaWarn"], warned);
    let w = warnings(&c, &chat).await;
    assert_eq!(w.len(), 1, "{w:?}");
    let mut args = warned.clone();
    args["account"] = json!("claude");
    // Its card's name for the pane to say, and whether it is the last share (near the limit).
    args["label"] = json!("Work");
    args["last"] = json!(false);
    assert_eq!(w[0]["args"], args);
    assert_eq!(
        w[0]["text"],
        "The \"Work\" account, usage is high: 82% of the 5-hour limit is used. Resets 2028-01-01 00:00 UTC."
    );
    // The account's other open chat has it too, once; a closed one does not.
    let other = warnings(&c, &open).await;
    assert_eq!(other.len(), 1, "{other:?}");
    assert_eq!(other[0]["args"], args);
    assert!(
        warnings(&c, &closed).await.is_empty(),
        "not in a closed chat"
    );
    // More of it, still under 95%: not again.
    said(&c, &chat, "rate-use:five_hour:0.9").await;
    assert_eq!(row(&c, "claude").await["quotaWarn"]["percent"], 90);
    assert_eq!(warnings(&c, &chat).await.len(), 1, "once at 80%");

    // Past 95%: said again, once.
    said(&c, &chat, "rate-use:five_hour:0.96").await;
    assert_eq!(row(&c, "claude").await["quotaWarn"]["at"], 95);
    said(&c, &chat, "rate-use:five_hour:0.98").await;
    let w = warnings(&c, &chat).await;
    assert_eq!(w.len(), 2, "once at 95%: {w:?}");
    assert_eq!(
        (&w[1]["args"]["at"], &w[1]["args"]["last"]),
        (&json!(95), &json!(true))
    );
    assert_eq!(
        w[1]["text"],
        "The \"Work\" account, near the limit: 96% of the 5-hour limit is used. Resets 2028-01-01 00:00 UTC."
    );
    assert_eq!(warnings(&c, &open).await.len(), 2, "the other chat too");

    // A new period (another reset): 80% is said again.
    said(&c, &chat, "rate-use:five_hour:0.81:1830301200").await;
    let w = warnings(&c, &chat).await;
    assert_eq!(w.len(), 3, "{w:?}");
    assert_eq!(
        (&w[2]["args"]["at"], &w[2]["args"]["resetsAt"]),
        (&json!(80), &json!(1_830_301_200_000_i64))
    );

    // A window whose reset has passed: no warning, though no lower use was said.
    said(&c, &chat, "rate-use:five_hour:0.99:1000000000").await;
    assert!(row(&c, "claude").await.get("quotaWarn").is_none());
    assert_eq!(warnings(&c, &chat).await.len(), 3, "nothing said of it");

    // Other shares, as the registry sets them: at once.
    c.call_raw(
        "test.limit",
        json!({"key": "accounts.quotaWarn", "value": [50]}),
    )
    .await
    .unwrap();
    said(&c, &chat, "rate-use:seven_day:0.6").await;
    let w = warnings(&c, &chat).await;
    assert_eq!(w.len(), 4, "{w:?}");
    assert_eq!(
        (&w[3]["args"]["name"], &w[3]["args"]["at"]),
        (&json!("winWeek"), &json!(50))
    );
    assert_eq!(
        w[3]["args"]["last"], false,
        "one share alone is not the last"
    );
    // One share alone is the lower one: high use, not near the limit.
    assert!(
        w[3]["text"]
            .as_str()
            .unwrap()
            .starts_with("The \"Work\" account, usage is high: 60% of the weekly limit is used."),
        "{}",
        w[3]
    );
    assert!(
        c.call_raw(
            "test.limit",
            json!({"key": "accounts.quotaWarn", "value": [40]}),
        )
        .await
        .is_err(),
        "out of its range"
    );
    let _ = c.call_raw("hub.stop", json!({})).await;
}
