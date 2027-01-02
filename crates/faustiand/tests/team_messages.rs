//! "Ekip"'s `send_message` ([`faustiand::team`]): a team chat's agent writes to another team
//! chat; the message waits its turn there, its item says whose it is, and the turn's answer
//! comes back (as a message, or in the call with `wait`). Refused with a code: one's own chat,
//! a chat outside the team, a closed one, a circle of waiting calls, a chain too long. The
//! user's stop cuts the chain.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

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

fn opts(root: &Root, hops: Option<&str>) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    let mut p = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
        // A card nobody answers here is refused at once.
        .env("FAUSTIAN_REACH_ASK_SECONDS", "1");
    if let Some(h) = hops {
        p = p.env("FAUSTIAN_TEAM_HOPS", h);
    }
    o.starter.program = Some(p);
    o
}

/// Every message counted as v3 counts one outside the same work: the same work like any other
/// (plan/18 `mcp.sameWorkFree` off) and every chat reached without asking (the user's `all`). On
/// the same work, with it on, only the loop guards count (`agents_on_the_same_work_…`).
async fn caps_for_all(c: &HubClient) {
    c.call_raw("reach.set", json!({"reach": "all"}))
        .await
        .unwrap();
    c.call_raw(
        "limits.set",
        json!({"key": "mcp.sameWorkFree", "choice": "off"}),
    )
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

fn items(p: &Value) -> &Vec<Value> {
    p["items"].as_array().unwrap()
}

/// The chat's latest agent text starting with `start`, once the chat is idle.
async fn answered(c: &HubClient, chat: &str, start: &str) -> String {
    answered_past(c, chat, start, &HashSet::new()).await
}

/// The ids of the chat's agent texts starting with `start` now.
async fn texts_now(c: &HubClient, chat: &str, start: &str) -> HashSet<String> {
    let p = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap();
    items(&p)
        .iter()
        .filter(|i| i["kind"] == "agent" && i["text"].as_str().unwrap_or("").starts_with(start))
        .filter_map(|i| i["id"].as_str().map(str::to_string))
        .collect()
}

/// [`answered`], with a text not among `seen`: an answer of the same words given before (a
/// message sent again) is not this one, though the chat is idle before the new turn starts.
async fn answered_past(c: &HubClient, chat: &str, start: &str, seen: &HashSet<String>) -> String {
    let new = |i: &Value| {
        i["kind"] == "agent"
            && i["text"].as_str().unwrap_or("").starts_with(start)
            && !i["id"].as_str().is_some_and(|id| seen.contains(id))
    };
    let p = page_until(c, chat, |p| {
        p["meta"]["state"] == "idle" && items(p).iter().any(new)
    })
    .await;
    items(&p)
        .iter()
        .rev()
        .find(|i| new(i))
        .and_then(|i| i["text"].as_str())
        .unwrap()
        .to_string()
}

/// Sends `text` and waits for the echo of it.
async fn said(c: &HubClient, chat: &str, text: &str) -> String {
    let start = format!("echo: {text}");
    // What the same words got before is not this answer.
    let seen = texts_now(c, chat, &start).await;
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
    answered_past(c, chat, &start, &seen).await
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

/// A prompt that has the stand-in call `send_message` with `args`.
fn send(args: Value) -> String {
    format!("team-call send_message {args}")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_message_goes_its_way_and_its_answer_comes_back() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root, None)).await.unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b"), "hello b", true).await;
    let outside = start(&c, &dir.path().join("o"), "hello o", false).await;

    // Sent: it waits its turn in the other chat, saying whose it is; the agent there gets it
    // with who sent it; its answer comes back to the sender the same way.
    let sent = said(&c, &a, &send(json!({"chat": b, "text": "ping one"}))).await;
    assert!(sent.contains("\"status\":\"sent\""), "{sent}");
    let p = page_until(&c, &b, |p| {
        items(p)
            .iter()
            .any(|i| i["kind"] == "agent" && i["text"].as_str().unwrap_or("").contains("ping one"))
    })
    .await;
    let got = items(&p)
        .iter()
        .find(|i| i["kind"] == "user" && i["text"] == "ping one")
        .expect("the message, as a user item");
    assert_eq!((&got["label"], &got["from"]), (&json!("Chat 1"), &json!(a)));
    serde_json::from_value::<faustian_proto::generated::types::UserItem>(got.clone()).unwrap();
    let echo = format!(
        "echo: [A message from Chat 1 ({a}), another agent in Faustian; your answer goes back to it.]\nping one"
    );
    assert!(items(&p).iter().any(|i| i["text"] == json!(echo)), "{p}");
    let back = answered(&c, &a, "echo: [The answer from Chat 2").await;
    assert_eq!(
        back,
        format!("echo: [The answer from Chat 2 ({b}) to your message.]\n{echo}")
    );
    let p = page_until(&c, &a, |_| true).await;
    let answers: Vec<&Value> = items(&p)
        .iter()
        .filter(|i| i["kind"] == "user" && i["from"] == json!(b))
        .collect();
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["label"], "Chat 2");

    // With wait: the answer in the call, and not again as a message.
    let waited = said(
        &c,
        &a,
        &send(json!({"chat": b, "text": "ping two", "wait": true})),
    )
    .await;
    assert!(
        waited.contains("\"status\":\"answered\"") && waited.contains("ping two"),
        "{waited}"
    );
    let p = page_until(&c, &a, |p| p["meta"]["state"] == "idle").await;
    assert_eq!(
        items(&p)
            .iter()
            .filter(|i| i["kind"] == "user" && i["from"] == json!(b))
            .count(),
        1,
        "no second answer as a message"
    );

    // Refused, saying why.
    let closed = start(&c, &dir.path().join("d"), "hello d", true).await;
    c.call_raw("chat.close", json!({"chat": closed}))
        .await
        .unwrap();
    for (to, code) in [
        (a.as_str(), "team_own_chat"),
        (outside.as_str(), "reach_no_answer"),
        (closed.as_str(), "team_closed"),
    ] {
        let r = said(&c, &a, &send(json!({"chat": to, "text": "x"}))).await;
        assert!(
            r.contains(&format!("[team send_message refused: {code}")),
            "{to}: {r}"
        );
    }

    // A circle of waiting calls: b would wait for a, who waits for b.
    let back_to_a = send(json!({"chat": a, "text": "z", "wait": true}));
    let circle = said(
        &c,
        &a,
        &send(json!({"chat": b, "text": back_to_a, "wait": true})),
    )
    .await;
    assert!(
        circle.contains("\"status\":\"answered\"") && circle.contains("team_circle"),
        "{circle}"
    );

    // The user stops the sender: its waiting call ends at once, its message waiting in the
    // other chat is dropped.
    c.call_raw("chat.send", json!({"chat": b, "text": "slow"}))
        .await
        .unwrap();
    page_until(&c, &b, |p| p["meta"]["state"] == "running").await;
    let later = send(json!({"chat": b, "text": "later", "wait": true, "timeoutSeconds": 60}));
    c.call_raw("chat.send", json!({"chat": a, "text": later}))
        .await
        .unwrap();
    let p = page_until(&c, &b, |p| p["meta"]["queued"] == json!(["later"])).await;
    assert_eq!(
        (&p["meta"]["queuedSteerable"], &p["meta"]["queuedFrom"]),
        (&json!([false]), &json!([{"chat": a, "name": "Chat 1"}])),
        "another agent's message goes as its own turn, and says whose it is"
    );
    c.call_raw("chat.stop", json!({"chat": a})).await.unwrap();
    let cut = answered(&c, &a, &format!("echo: {later}")).await;
    assert!(
        cut.contains(&format!(
            "[team send_message refused: team_stopped: The user stopped {a}"
        )),
        "{cut}"
    );
    let p = page_until(&c, &b, |p| p["meta"]["queued"] == json!([])).await;
    assert!(!items(&p).iter().any(|i| i["text"] == "later"));
    c.call_raw("chat.stop", json!({"chat": b})).await.unwrap();
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chain_of_agents_messages_stops_at_the_most_allowed() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // One message in a row at most.
    let c = HubClient::connect(window::proven(opts(&root, Some("1"))))
        .await
        .unwrap();
    caps_for_all(&c).await;
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b"), "hello b", true).await;

    // a's message is the first of the chain; b's message in the turn it starts would be the
    // second: refused, and b says the chain stopped; b's answer would be the second too: it
    // does not go, and a says the chain stopped.
    let onward = send(json!({"chat": a, "text": "back"}));
    let sent = said(&c, &a, &send(json!({"chat": b, "text": onward}))).await;
    assert!(sent.contains("\"status\":\"sent\""), "{sent}");
    let echo = answered(&c, &b, "echo: [A message from Chat 1").await;
    assert!(
        echo.contains("[team send_message refused: team_hops: "),
        "{echo}"
    );
    let stopped = |p: &Value| {
        items(p).iter().any(|i| {
            i["kind"] == "notice" && i["code"] == "team_hops" && i["args"] == json!({"max": 1})
        })
    };
    page_until(&c, &b, stopped).await;
    let p = page_until(&c, &a, stopped).await;
    assert!(
        !items(&p).iter().any(|i| i["from"] == json!(b)),
        "the answer did not go"
    );

    // The user's next message starts a new chain.
    let again = said(&c, &a, &send(json!({"chat": b, "text": "again"}))).await;
    assert!(again.contains("\"status\":\"sent\""), "{again}");
    answered(&c, &b, "echo: [A message from Chat 1").await;
    stop(c, &root).await;
}

/// Agents on the same work (plan/18 `mcp.sameWorkFree` on, the default) are held by none of the
/// caps of other messages, as in v2's `sameWorkCharge`: no chain count (`team_hops`), no rate
/// (`team_rate`), only the loop guard `agents.sameWorkHourly`, whose count the user's next
/// message forgets. With it off, the same work is like any other chat: the user is asked.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn agents_on_the_same_work_pass_the_caps_but_the_hourly_loop_guard() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // One message in a row at most, for other work.
    let c = HubClient::connect(window::proven(opts(&root, Some("1"))))
        .await
        .unwrap();
    // A low guard, set as the user sets one (tighter than the default).
    c.call_raw(
        "limits.set",
        json!({"key": "agents.sameWorkHourly", "value": 12}),
    )
    .await
    .unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b"), "hello b", true).await;

    // a → b → a: two in a row, past the chain's most, and it goes (both on the team: one work).
    let onward = send(json!({"chat": a, "text": "back"}));
    let sent = said(&c, &a, &send(json!({"chat": b, "text": onward}))).await;
    assert!(sent.contains("\"status\":\"sent\""), "{sent}");
    let echo = answered(&c, &b, "echo: [A message from Chat 1").await;
    assert!(echo.contains("[team send_message: "), "{echo}");
    assert!(!echo.contains("team_hops"), "{echo}");

    // One turn sends past the rate (10 a minute) up to the guard (12 in an hour): the 13th is
    // refused as a loop.
    let many = format!(
        "team-repeat 13 send_message {}",
        json!({"chat": b, "text": "job"})
    );
    let r = said(&c, &a, &many).await;
    assert_eq!(r.matches("[team send_message: ").count(), 12, "{r}");
    assert_eq!(
        r.matches("[team send_message refused: team_same_work_hourly: ")
            .count(),
        1,
        "{r}"
    );
    assert!(!r.contains("team_rate"), "{r}");

    // The user writes to a: the guard's count starts again.
    let r = said(&c, &a, &send(json!({"chat": b, "text": "once more"}))).await;
    assert!(r.contains("[team send_message: "), "{r}");

    // Nor the waiting answers: six to a chat on the work whose turn never ends all go (the cue
    // as a JSON escape, so that a's own prompt does not hang a).
    let h = start(&c, &dir.path().join("h"), "hello h", true).await;
    let r = said(
        &c,
        &a,
        &format!(r#"team-repeat 6 send_message {{"chat":"{h}","text":"hang\u002dturn"}}"#),
    )
    .await;
    assert_eq!(r.matches("[team send_message: ").count(), 6, "{r}");
    assert!(!r.contains("team_pending"), "{r}");

    // Off: b is like any other chat, and the user is asked (a card nobody answers here).
    c.call_raw(
        "limits.set",
        json!({"key": "mcp.sameWorkFree", "choice": "off"}),
    )
    .await
    .unwrap();
    let r = said(&c, &a, &send(json!({"chat": b, "text": "asked"}))).await;
    assert!(r.contains("[team send_message refused: reach_"), "{r}");
    stop(c, &root).await;
}

/// Every file under `dir` whose name ends in `.log`: its path and text.
fn logs(dir: &Path) -> Vec<(std::path::PathBuf, String)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(logs(&p));
        } else if p.extension().is_some_and(|x| x == "log") {
            out.push((p.clone(), std::fs::read_to_string(&p).unwrap_or_default()));
        }
    }
    out
}

/// A call that waits for a chat's answer ends as soon as the user closes that chat, saying so
/// (v2's mcp-agents: "a chat closed while a message waits: the caller is told"); and no log
/// of the hub has a message's text ("no message text in any log").
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_message_waited_for_ends_when_its_chat_closes_and_no_log_has_its_text() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root, None)).await.unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b"), "hello b", true).await;

    // b is busy: a's message waits its turn there, and a waits for its answer.
    c.call_raw("chat.send", json!({"chat": b, "text": "slow 30s"}))
        .await
        .unwrap();
    page_until(&c, &b, |p| p["meta"]["state"] == "running").await;
    let secret = "SECRET-TEXT-7731 what is six times seven";
    let waiting = send(json!({"chat": b, "text": secret, "wait": true, "timeoutSeconds": 60}));
    c.call_raw("chat.send", json!({"chat": a, "text": waiting}))
        .await
        .unwrap();
    page_until(&c, &b, |p| p["meta"]["queued"] == json!([secret])).await;

    // The user closes b: a's call ends at once, saying why.
    c.call_raw("chat.close", json!({"chat": b, "stop": true}))
        .await
        .unwrap();
    let cut = answered(&c, &a, &format!("echo: {waiting}")).await;
    assert!(
        cut.contains("[team send_message refused: team_closed: "),
        "{cut}"
    );
    stop(c, &root).await;

    let all = logs(root.path());
    assert!(
        all.iter().any(|(p, _)| p.ends_with("hub.log")),
        "the log is read: {all:?}"
    );
    for (p, text) in all {
        assert!(
            !text.contains("SECRET-TEXT-7731"),
            "the text in {}",
            p.display()
        );
        assert!(
            !text.contains("six times seven"),
            "the text in {}",
            p.display()
        );
    }
}

/// A chat has a set number of its messages waiting for their answers at most; one more is
/// refused, saying how many (v2's mcp-agents: "past 4 messages waiting for a reply": v2 then
/// asked the user; v3 refuses, `team_pending`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_has_at_most_so_many_messages_waiting_for_their_answers() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(window::proven(opts(&root, None)))
        .await
        .unwrap();
    // Counted as another work's messages: on the same work no waiting cap holds (v2's
    // `sameWorkCharge`, `agents_on_the_same_work_pass_the_caps_but_the_hourly_loop_guard`).
    caps_for_all(&c).await;
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b"), "hello b", true).await;
    c.call_raw("chat.send", json!({"chat": b, "text": "slow 30s"}))
        .await
        .unwrap();
    page_until(&c, &b, |p| p["meta"]["state"] == "running").await;

    // Each goes and waits its turn in b, busy, until one is refused.
    let mut sent = 0;
    let refusal = loop {
        let r = said(
            &c,
            &a,
            &send(json!({"chat": b, "text": format!("m{sent}")})),
        )
        .await;
        if r.contains(r#""status":"queued""#) {
            sent += 1;
            assert!(sent <= 20, "never refused: {r}");
            continue;
        }
        break r;
    };
    let max: usize = refusal
        .split("[team send_message refused: team_pending: ")
        .nth(1)
        .and_then(|t| t.split(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{refusal}"));
    assert!(
        refusal.contains(&format!(
            "{max} of your messages wait for their answers already."
        )),
        "{refusal}"
    );
    assert_eq!(sent, max, "{refusal}");
    c.call_raw("chat.stop", json!({"chat": b})).await.unwrap();
    stop(c, &root).await;
}

/// A call that waits for an answer not given in its time: the message is `waiting`, with its
/// id, and `wait_reply` brings its answer once it comes (v2's mcp-agents: "a reply not ready in
/// time: pending with a messageId", "wait_reply brings the reply").
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_message_not_answered_in_its_time_is_waiting_and_wait_reply_brings_the_answer() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root, None)).await.unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b"), "hello b", true).await;
    c.call_raw("chat.send", json!({"chat": b, "text": "slow 3s"}))
        .await
        .unwrap();
    page_until(&c, &b, |p| p["meta"]["state"] == "running").await;

    let r = said(
        &c,
        &a,
        &send(json!({"chat": b, "text": "take your time", "wait": true, "timeoutSeconds": 1})),
    )
    .await;
    assert!(r.contains(r#""status":"waiting""#), "{r}");
    let id = r
        .split(r#""messageId":""#)
        .nth(1)
        .and_then(|t| t.split('"').next())
        .unwrap_or_else(|| panic!("{r}"))
        .to_string();
    let wait = format!(
        "team-call wait_reply {}",
        json!({"messageId": id, "timeoutSeconds": 60})
    );
    let got = said(&c, &a, &wait).await;
    assert!(
        got.contains(r#""status":"answered""#) && got.contains("take your time"),
        "{got}"
    );
    stop(c, &root).await;
}

/// A chat's messages waiting for their answers are at most plan/18's `agents.waitingReplies`
/// (v2's `WAITING`, 4): the next is refused `team_pending`, and a value the user sets applies
/// at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_waiting_for_their_answers_are_at_most_the_registrys() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(window::proven(opts(&root, None)))
        .await
        .unwrap();
    caps_for_all(&c).await;
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b"), "hello b", true).await;

    // b's turn never ends: every message to it waits (the cue written as a JSON escape, so
    // that a's own prompt does not hang a).
    let many = format!(r#"team-repeat 5 send_message {{"chat":"{b}","text":"hang\u002dturn"}}"#);
    let r = said(&c, &a, &many).await;
    assert_eq!(r.matches("[team send_message: ").count(), 4, "{r}");
    assert!(
        r.contains("[team send_message refused: team_pending: 4 of your messages"),
        "{r}"
    );

    // Tighter, as the user sets it: none more goes.
    c.call_raw(
        "limits.set",
        json!({"key": "agents.waitingReplies", "value": 2}),
    )
    .await
    .unwrap();
    let r = said(&c, &a, &send(json!({"chat": b, "text": "one more"}))).await;
    assert!(
        r.contains("[team send_message refused: team_pending: 2 of your messages"),
        "{r}"
    );
    stop(c, &root).await;
}

/// A message that waits for its answer (`wait`) to a chat whose agent cannot be started again
/// is answered at once, `status: "not_started"` with the start's notice code, not left to wait
/// its time out (v2 refused it: "closed or could not start"); the message stays in that chat.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_message_to_a_chat_that_cannot_start_is_answered_at_once() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(window::proven(opts(&root, None)))
        .await
        .unwrap();
    caps_for_all(&c).await;
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    // Its agent never opens a session: the chat fails, and fails again when woken.
    let gone = dir.path().join("no-session-b");
    std::fs::create_dir_all(&gone).unwrap();
    let b = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": gone.to_string_lossy(), "team": true}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    page_until(&c, &b, |p| p["meta"]["state"] == "failed").await;

    let asked = std::time::Instant::now();
    let r = said(
        &c,
        &a,
        &send(json!({"chat": b, "text": "are you there", "wait": true, "timeoutSeconds": 15})),
    )
    .await;
    assert!(r.contains("\"status\":\"not_started\""), "{r}");
    assert!(r.contains("\"why\":\""), "{r}");
    assert!(
        asked.elapsed() < Duration::from_secs(12),
        "answered before its wait ran out: {:?}",
        asked.elapsed()
    );
    let page = page_until(&c, &b, |p| p["meta"]["state"] == "failed").await;
    assert_eq!(
        page["meta"]["queued"].as_array().map(Vec::len),
        Some(1),
        "{page}"
    );
    stop(c, &root).await;
}
