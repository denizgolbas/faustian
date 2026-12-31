//! Idle chats go to sleep (v2's `sleep` test, against faustiand): after the limit registry's
//! `chats.sleepAfterMinutes` (15 by default; 0: never) a chat with nothing going on has its
//! agent stopped, shows `sleeping`, and its next message wakes it with its session taken up
//! (`session/load`). A chat at work, asking, with a process of its agent's still running, with a
//! timer inside its agent, or whose agent keeps a core busy does not sleep, nor one the rule
//! cannot check; the limit changes at once. Its CPU is watched over a window before it sleeps. Woken, a chat's record, settings and automatic approval are as they were. Only the stand-in
//! agent, in scratch folders; a minute is made short (`FAUSTIAN_SLEEP_MINUTE_MS`).

mod guard;
mod window;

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
        .prefix("fz")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// `minute_ms` a minute; `tick_ms` how often the rule looks by itself (`None`: once a minute).
fn opts(root: &Root, minute_ms: u64, tick_ms: Option<u64>) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1")
            .env("FAUSTIAN_SLEEP_MINUTE_MS", minute_ms.to_string())
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    if let Some(tick) = tick_ms
        && let Some(p) = o.starter.program.take()
    {
        o.starter.program = Some(p.env("FAUSTIAN_SLEEP_TICK_MS", tick.to_string()));
    }
    o
}

async fn sleep_after(c: &HubClient, minutes: i64) {
    c.call_raw(
        "test.limit",
        json!({"key": "chats.sleepAfterMinutes", "value": minutes}),
    )
    .await
    .unwrap();
}

async fn page(c: &HubClient, chat: &str) -> Value {
    c.call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap()
}

/// Waits until `chat` is idle with the stand-in's echo of `text`.
async fn answered(c: &HubClient, chat: &str, text: &str) {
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
                    .any(|i| i["text"].as_str().is_some_and(|t| t.starts_with(&echo)))
            {
                return;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no answer to {text}"));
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
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(c, &chat, prompt).await;
    chat
}

async fn row(c: &HubClient, chat: &str) -> Value {
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    list.as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == chat)
        .cloned()
        .unwrap_or_else(|| panic!("no {chat}: {list}"))
}

/// A round of the sleep rule now: what it found of each chat.
async fn round(c: &HubClient) -> Value {
    c.call_raw("test.sleepRound", json!({})).await.unwrap()["chats"].clone()
}

fn pid_in(folder: &Path, file: &str) -> u32 {
    std::fs::read_to_string(folder.join(file))
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

async fn until(what: &str, done: impl AsyncFn() -> bool) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            if done().await {
                return;
            }
        }
    })
    .await;
    assert!(got.is_ok(), "not in time: {what}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_idle_chat_sleeps_and_its_next_message_wakes_it_with_its_session() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // A minute is 100 ms: the default 15 minutes are 1.5 s.
    let c = HubClient::connect(opts(&root, 100, None)).await.unwrap();
    let work = dir.path().join("a");
    let chat = start(&c, &work, "hello").await;
    let agent = pid_in(&work, "stub.pid");
    assert_eq!(row(&c, &chat).await["sleeping"], false);

    // By itself, once idle long enough: its agent ends, the chat stays.
    until("it sleeps", async || {
        row(&c, &chat).await["sleeping"] == true
    })
    .await;
    until("its agent ends", async || !pid_alive(agent)).await;
    assert_eq!(row(&c, &chat).await["state"], "idle");
    // Its page says so too (v2's "☾ Uyuyor" mark in the chat's header).
    assert_eq!(page(&c, &chat).await["meta"]["sleeping"], true);

    // Its next message wakes it: a new agent takes its session up.
    c.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    answered(&c, &chat, "again").await;
    assert!(
        work.join("loaded").exists(),
        "session/load took the session up"
    );
    assert_eq!(row(&c, &chat).await["sleeping"], false);
    assert!(page(&c, &chat).await["meta"].get("sleeping").is_none());
    let _ = c.call_raw("hub.stop", json!({})).await;
}

/// Each setting's id and current value, from a page's meta.
fn settings(p: &Value) -> Vec<(String, String)> {
    p["meta"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["id"].as_str().unwrap().into(),
                o["current"].as_str().unwrap().into(),
            )
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_wakes_as_it_slept_its_record_settings_and_automatic_approval_the_same() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // The app's connection, the proven window (only it turns automatic approval on); every
    // round is the test's.
    let o = window::proven(opts(&root, 1, Some(3_600_000)));
    let c = HubClient::connect(o).await.unwrap();
    sleep_after(&c, 1).await;
    let work = dir.path().join("with-effort");
    let chat = start(&c, &work, "hello").await;
    for (option, value) in [("mode", "plan"), ("model", "opus"), ("effort", "high")] {
        c.call_raw(
            "chat.option",
            json!({"chat": chat, "option": option, "value": value}),
        )
        .await
        .unwrap();
    }
    c.call_raw(
        "chat.autoApprove",
        json!({"chat": chat, "on": true, "confirmed": "yes"}),
    )
    .await
    .unwrap();
    let before = page(&c, &chat).await;
    let chosen = vec![
        ("mode".to_string(), "plan".to_string()),
        ("model".into(), "opus".into()),
        ("effort".into(), "high".into()),
    ];
    assert_eq!(settings(&before), chosen, "{}", before["meta"]);

    // The first round opens its CPU window; the next (a minute of 1 ms later) puts it to sleep.
    assert_eq!(round(&c).await[&chat], "measuring");
    until("a moment passes", async || {
        round(&c).await[&chat] == "slept"
    })
    .await;
    let asleep = row(&c, &chat).await;
    assert_eq!(
        (&asleep["sleeping"], &asleep["autoApprove"]),
        (&json!(true), &json!(true)),
        "asleep, still approving by itself: {asleep}"
    );

    // Woken: the agent the settings were set on is gone; the new one is set the same.
    c.call_raw("chat.send", json!({"chat": chat, "text": "options?"}))
        .await
        .unwrap();
    answered(&c, &chat, "options?").await;
    let after = page(&c, &chat).await;
    let items = after["items"].as_array().unwrap();
    let echo = items.iter().rev().find(|i| i["kind"] == "agent").unwrap();
    assert_eq!(echo["text"], "echo: options? [mode=plan model=opus]");
    assert_eq!(settings(&after), chosen, "{}", after["meta"]);
    assert_eq!(after["meta"]["autoApprove"], true, "{}", after["meta"]);
    // The record as it was, the new turn after it: nothing twice, no replayed history.
    let had = before["items"].as_array().unwrap();
    assert_eq!(&items[..had.len()], &had[..], "the record before the sleep");
    let new: Vec<&Value> = items[had.len()..].iter().map(|i| &i["kind"]).collect();
    assert_eq!(
        new,
        [&json!("user"), &json!("agent")],
        "{:?}",
        &items[had.len()..]
    );
    assert!(
        !items.iter().any(|i| i["text"] == "replayed"),
        "the history session/load replays is not added again"
    );
    assert_eq!(row(&c, &chat).await["autoApprove"], true);

    // A mode that acts without asking, chosen by the user (confirming): in this hub it comes
    // back after a sleep too.
    c.call_raw(
        "chat.option",
        json!({"chat": chat, "option": "mode", "value": "bypassPermissions", "confirmed": "yes"}),
    )
    .await
    .unwrap();
    assert_eq!(round(&c).await[&chat], "measuring");
    until("a moment passes", async || {
        round(&c).await[&chat] == "slept"
    })
    .await;
    c.call_raw("chat.send", json!({"chat": chat, "text": "options? again"}))
        .await
        .unwrap();
    answered(&c, &chat, "options? again").await;
    let p = page(&c, &chat).await;
    let echo = p["items"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|i| i["kind"] == "agent")
        .unwrap();
    assert_eq!(
        echo["text"],
        "echo: options? again [mode=bypassPermissions model=opus]"
    );
    let _ = c.call_raw("hub.stop", json!({})).await;
}

/// Stops the hub and waits for its process to end.
async fn stop_hub(c: HubClient, root: &Root) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    drop(c);
    until("the hub ends", async || !pid_alive(pid)).await;
}

/// The stand-in's settings, as it says them now ("options?"): its next answer's echo.
async fn told(c: &HubClient, chat: &str) -> String {
    c.call_raw("chat.send", json!({"chat": chat, "text": "options?"}))
        .await
        .unwrap();
    answered(c, chat, "options?").await;
    let p = page(c, chat).await;
    let echo = p["items"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|i| i["kind"] == "agent")
        .unwrap();
    echo["text"].as_str().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_opened_again_or_taken_up_by_a_new_hub_has_its_settings_but_no_automatic_mode() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = || {
        let mut o = opts(&root, 60_000, None);
        o.link.role = faustian_proto::Role::Ui;
        o
    };
    let c = HubClient::connect(app()).await.unwrap();
    let work = dir.path().join("with-effort");
    let chat = start(&c, &work, "hello").await;
    let set = async |c: &HubClient, option: &str, value: &str| {
        c.call_raw(
            "chat.option",
            json!({"chat": chat, "option": option, "value": value, "confirmed": "yes"}),
        )
        .await
        .unwrap();
    };
    set(&c, "mode", "plan").await;
    set(&c, "model", "opus").await;
    set(&c, "effort", "high").await;

    // Closed and opened again: its next agent is set as it was.
    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    c.call_raw("chat.resume", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(
        told(&c, &chat).await,
        "echo: options? [mode=plan model=opus]"
    );
    let chosen = |mode: &str| {
        vec![
            ("mode".to_string(), mode.to_string()),
            ("model".into(), "opus".into()),
            ("effort".into(), "high".into()),
        ]
    };
    assert_eq!(settings(&page(&c, &chat).await), chosen("plan"));

    // A mode that acts without asking, chosen by the user (confirming): closed and opened
    // again in this hub, it comes back.
    set(&c, "mode", "bypassPermissions").await;
    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    c.call_raw("chat.resume", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(
        told(&c, &chat).await,
        "echo: options? [mode=bypassPermissions model=opus]"
    );
    // The hub ends and starts again: not that mode (as automatic approval is off then).
    stop_hub(c, &root).await;
    let c = HubClient::connect(app()).await.unwrap();
    // Its model and effort again; not that mode: only the user, confirming, chooses one.
    assert_eq!(
        told(&c, &chat).await,
        "echo: options? [mode=default model=opus]"
    );
    assert_eq!(settings(&page(&c, &chat).await), chosen("default"));
    let _ = c.call_raw("hub.stop", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_with_work_left_does_not_sleep_and_0_keeps_every_chat_awake() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // A minute is 1 ms, the limit one of them; the rule looks by itself only once an hour, so
    // every round here is the test's own.
    let c = HubClient::connect(opts(&root, 1, Some(3_600_000)))
        .await
        .unwrap();
    sleep_after(&c, 1).await;

    // A process its agent left running (a background shell, a dev server).
    let bg = dir.path().join("bg");
    let busy = start(&c, &bg, "spawn-child").await;
    // A timer inside the agent (ScheduleWakeup).
    let timer = start(&c, &dir.path().join("timer"), "schedule-wakeup").await;
    // A permission question waiting for the user.
    let asks = dir.path().join("asks");
    std::fs::create_dir_all(&asks).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": asks.to_string_lossy(), "prompt": "permission"}),
        )
        .await
        .unwrap();
    let asking = r["chat"].as_str().unwrap().to_string();
    until("it asks", async || {
        row(&c, &asking).await["state"] == "permission"
    })
    .await;
    // 0: none sleeps.
    sleep_after(&c, 0).await;
    let quiet = start(&c, &dir.path().join("quiet"), "hello").await;
    assert_eq!(round(&c).await, json!({}), "0: the rule is off");

    sleep_after(&c, 1).await;
    // Unsure, awake: a process tree that cannot be read lets none sleep.
    let blind = c
        .call_raw("test.sleepRound", json!({"noTree": true}))
        .await
        .unwrap()["chats"]
        .clone();
    assert_eq!(blind[&quiet], "noCheck", "{blind}");
    assert_eq!(row(&c, &quiet).await["sleeping"], false);
    let seen = round(&c).await;
    assert_eq!(
        seen[&busy],
        json!({"why": "background", "what": "faustian-acp-stub"}),
        "{seen}"
    );
    assert_eq!(seen[&timer], "scheduled", "{seen}");
    assert_eq!(seen[&asking], "state", "{seen}");
    // Its CPU window opens; the next round lets it sleep.
    assert_eq!(seen[&quiet], "measuring", "{seen}");
    assert_eq!(row(&c, &quiet).await["sleeping"], false);
    until("the quiet one sleeps", async || {
        round(&c).await[&quiet] == "slept"
    })
    .await;
    assert_eq!(row(&c, &quiet).await["sleeping"], true);
    for chat in [&busy, &timer, &asking] {
        assert_eq!(row(&c, chat).await["sleeping"], false, "{chat}");
    }

    // The process gone, it sleeps.
    let child = pid_in(&bg, "child.pid");
    #[cfg(unix)]
    unsafe {
        libc::kill(child as i32, libc::SIGKILL);
    }
    #[cfg(windows)]
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/PID", &child.to_string()])
        .status();
    until("the child ends", async || !pid_alive(child)).await;
    until("it sleeps once its child is gone", async || {
        round(&c).await[&busy] == "slept"
    })
    .await;
    let _ = c.call_raw("hub.stop", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_whose_agent_keeps_a_core_busy_stays_awake_until_it_is_quiet() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // A minute is 1 ms, the limit one of them; every round here is the test's own.
    let c = HubClient::connect(opts(&root, 1, Some(3_600_000)))
        .await
        .unwrap();
    sleep_after(&c, 1).await;
    let work = dir.path().join("hot");
    let chat = start(&c, &work, "burn-cpu").await;

    // Idle, nothing said, no process under it: only its CPU keeps it awake, saying how much.
    assert_eq!(round(&c).await[&chat], "measuring");
    let hot = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let seen = round(&c).await[&chat].clone();
            if seen["why"] == "cpu" {
                return seen;
            }
            assert_eq!(seen, "measuring", "only its CPU keeps it awake");
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("its CPU is seen");
    let percent: u64 = hot["percent"].as_str().unwrap().parse().unwrap();
    assert!(percent > 2, "{hot}");
    assert_eq!(row(&c, &chat).await["sleeping"], false);

    // Quiet again: its next window lets it sleep.
    std::fs::write(work.join("cool"), "").unwrap();
    until("it sleeps once quiet", async || {
        round(&c).await[&chat] == "slept"
    })
    .await;
    assert_eq!(row(&c, &chat).await["sleeping"], true);
    let _ = c.call_raw("hub.stop", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_a_sleeping_chats_agent_left_behind_is_ended_and_nothing_else() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // A minute is 1 ms; every round here is the test's own.
    let c = HubClient::connect(opts(&root, 1, Some(3_600_000)))
        .await
        .unwrap();
    sleep_after(&c, 1).await;
    // The agent starts a server in a process group of its own: stopping the agent leaves it
    // running (on Unix; on Windows the agent's job goes with it, the server too).
    let work = dir.path().join("left");
    let chat = start(&c, &work, "leave-server").await;
    // It is the account's own MCP server, as Claude Code would start it (the stand-in,
    // lingering); the rule reads the account's list each round.
    let stub = env!("CARGO_BIN_EXE_faustian-acp-stub");
    let account = root.path().join("accounts").join("claude");
    std::fs::create_dir_all(&account).unwrap();
    std::fs::write(
        account.join(".claude.json"),
        json!({"mcpServers": {"linger": {"command": stub, "args": ["--linger"]}}}).to_string(),
    )
    .unwrap();
    let server = pid_in(&work, "server.pid");
    // The same program, the same arguments, the same folder, but not the agent's: never touched.
    let mut unrelated = std::process::Command::new(stub)
        .arg("--linger")
        .current_dir(&work)
        .stdin(std::process::Stdio::null())
        .spawn()
        .unwrap();

    // The server is one the agent was given, so the chat sleeps.
    assert_eq!(round(&c).await[&chat], "measuring");
    until("it sleeps", async || round(&c).await[&chat] == "slept").await;
    // What it left is ended, well before it would end by itself (20 s).
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let ended = tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(server) {
            check.tick().await;
        }
    })
    .await;
    assert!(ended.is_ok(), "the server it left behind still runs");
    assert!(
        unrelated.try_wait().unwrap().is_none(),
        "a process outside the agent's tree runs on"
    );
    let other = unrelated.id();
    let _ = unrelated.kill();
    let _ = unrelated.wait();
    stop_hub(c, &root).await;

    // Said by its id and why; never its command line, nor anything of the other process.
    let log = std::fs::read_to_string(root.log_file()).unwrap();
    let said: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("sleep.leftover"))
        .collect();
    if cfg!(windows) {
        // On Windows the agent's stop ends its job, and what it left with it (o29j8t): nothing
        // is left for the sleeping chat's look to end or say.
        assert!(said.is_empty(), "{said:?}");
    } else {
        assert!(
            said.iter().any(|l| l.contains(&format!("\"pid\":{server}"))
                && l.contains("left behind by a sleeping chat's agent")),
            "{said:?}"
        );
    }
    for l in &said {
        assert!(!l.contains("--linger") && !l.contains(stub), "{l}");
        assert!(!l.contains(&format!("\"pid\":{other}")), "{l}");
    }
}
