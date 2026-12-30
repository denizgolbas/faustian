//! The token log and `usage.history`: each finished turn is one line under
//! `<root>/usage/<YYYY-MM>.jsonl` (the owner's alone), with its tokens and its own cost (the
//! session's after it less before it) and no words of the chat; months before the last three
//! go when a month's file is begun; `usage.history` sums it per day and account. (The
//! stand-in agent spends on cue: "spend".)

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use jiff::ToSpan;
use serde_json::{Value, json};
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

/// The chat's page once its agent has answered `n` times and the chat is idle.
async fn answered(c: &HubClient, chat: &str, n: usize) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            let answers = p["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["kind"] == "agent")
                .count();
            if answers >= n && p["meta"]["state"] == "idle" {
                return;
            }
            last = p;
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("not in time: {last}"))
}

fn month(d: jiff::civil::Date) -> String {
    format!("{:04}-{:02}.jsonl", d.year(), d.month())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_turn_is_logged_with_what_it_spent_and_summed_per_day() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // Files of the log already there: one of long ago, last month's, and one that is not the
    // log's.
    let log = root.path().join("usage");
    std::fs::create_dir_all(&log).unwrap();
    let today = jiff::Zoned::now().date();
    let last_month = month(today.first_of_month().checked_sub(1.month()).unwrap());
    std::fs::write(log.join("2000-01.jsonl"), "{}\n").unwrap();
    std::fs::write(log.join(&last_month), "").unwrap();
    std::fs::write(log.join("notes.txt"), "").unwrap();

    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let c = HubClient::connect(o).await.unwrap();
    let folder = dir.path().join("secret-folder");
    std::fs::create_dir_all(&folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "spend once"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(&c, &chat, 1).await;
    for (n, text) in [(2, "spend twice"), (3, "a plain question")] {
        c.call_raw("chat.send", json!({"chat": chat, "text": text}))
            .await
            .unwrap();
        answered(&c, &chat, n).await;
    }

    // One line per turn: its tokens, its own cost (0.25 each, though the session's grew to
    // 0.50), none for a turn that said none; no words of the chat, no folder.
    let file = log.join(month(today));
    let text = std::fs::read_to_string(&file).unwrap();
    let lines: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 3, "{text}");
    for l in &lines[..2] {
        assert_eq!(
            (&l["account"], &l["chat"], &l["tokens"]["total"], &l["cost"]),
            (
                &json!("claude"),
                &json!(chat),
                &json!(120),
                &json!({"amount": 0.25, "currency": "USD"})
            ),
            "{l}"
        );
    }
    assert_eq!(lines[0]["stop"], "end_turn");
    assert!(
        lines[2].get("tokens").is_none() && lines[2].get("cost").is_none(),
        "{}",
        lines[2]
    );
    for words in ["spend", "plain", "secret-folder", "echo"] {
        assert!(!text.contains(words), "{words} in the log: {text}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&file), 0o600);
    }
    // This month's file begun: the months before the last three are gone, nothing else.
    assert!(!log.join("2000-01.jsonl").exists());
    assert!(log.join(&last_month).exists());
    assert!(log.join("notes.txt").exists());

    // Summed per day and account: the last 7 days, today last.
    let h = c
        .call_raw("usage.history", json!({"days": 7}))
        .await
        .unwrap();
    assert_eq!(faustian_proto::check_data("usage.history", Some(&h)), "");
    assert_eq!(h["span"], 7);
    let days = h["days"].as_array().unwrap();
    assert_eq!(days.len(), 7);
    assert_eq!(days[6]["day"], today.to_string());
    assert_eq!(
        days[6]["accounts"],
        json!([{"account": "claude", "cost": 0.5, "tokens": 240, "turns": 3}])
    );
    assert!(days[..6].iter().all(|d| d["accounts"] == json!([])), "{h}");
    assert_eq!(
        h["total"],
        json!({"cost": 0.5, "tokens": 240, "turns": 3, "chats": 1})
    );
    assert_eq!(
        h["accounts"],
        json!([{"id": "claude", "name": "claude", "tool": "claude"}])
    );
    // A span it does not give is 7 days.
    let other = c
        .call_raw("usage.history", json!({"days": 3}))
        .await
        .unwrap();
    assert_eq!(other["span"], 7);
    c.call_raw("hub.stop", json!({})).await.unwrap();
}
