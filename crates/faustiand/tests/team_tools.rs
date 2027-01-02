//! "Ekip"'s `wait_reply` and `stop` ([`faustiand::team`]): an agent waits, in a later call, for
//! the answer to a team message it sent without waiting; another agent stops the turn the
//! receiving chat is running (its chat says who did), and the answer comes to the waiting call
//! (and not again as a message). Refused with a code: a message that is not the caller's or not waiting, a stop of
//! one's own chat, of a chat outside the team, of a closed one.

mod guard;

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

fn opts(root: &Root) -> HubOpts {
    opts_with(root, &[])
}

fn opts_with(root: &Root, env: &[(&str, &str)]) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    let mut p = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
        // A card nobody answers here is refused at once.
        .env("FAUSTIAN_REACH_ASK_SECONDS", "1");
    for (k, v) in env {
        p = p.env(k, v);
    }
    o.starter.program = Some(p);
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

/// A prompt that has the stand-in call `tool` with `args`.
fn call(tool: &str, args: Value) -> String {
    format!("team-call {tool} {args}")
}

/// The result the stand-in's echo carries for `tool` (refusals are not results).
fn result(echo: &str, tool: &str) -> Value {
    let at = echo
        .find(&format!("[team {tool}: "))
        .unwrap_or_else(|| panic!("no {tool} result: {echo}"));
    let text = &echo[at + tool.len() + 8..];
    serde_json::Deserializer::from_str(text)
        .into_iter::<Value>()
        .next()
        .unwrap()
        .unwrap()
}

/// How many wait_reply calls of chat `from` the hub has taken (its log says each as it takes
/// it, its wait then set).
fn waits_of(root: &Root, from: &str) -> usize {
    let from = format!("\"from\":{}", json!(from));
    std::fs::read_to_string(root.log_file())
        .unwrap_or_default()
        .lines()
        .filter(|l| {
            l.contains(" team.call ") && l.contains("\"op\":\"team.wait\"") && l.contains(&from)
        })
        .count()
}

fn refused(echo: &str, tool: &str, code: &str) -> bool {
    echo.contains(&format!("[team {tool} refused: {code}: "))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_waits_for_an_answer_later_and_another_stops_the_turn_before_it() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b"), "hello b", true).await;
    let third = start(&c, &dir.path().join("c"), "hello c", true).await;
    let outside = start(&c, &dir.path().join("o"), "hello o", false).await;

    // b is busy: a's message waits there; a does not wait for it now.
    c.call_raw("chat.send", json!({"chat": b, "text": "slow"}))
        .await
        .unwrap();
    page_until(&c, &b, |p| p["meta"]["state"] == "running").await;
    let sent = said(
        &c,
        &a,
        &call("send_message", json!({"chat": b, "text": "ping"})),
    )
    .await;
    let sent = result(&sent, "send_message");
    assert_eq!(sent["status"], "queued", "{sent}");
    assert!(
        sent["note"].as_str().unwrap().contains("wait_reply"),
        "{sent}"
    );
    let id = sent["messageId"]
        .as_str()
        .expect("a string, as v2's")
        .to_string();

    // Only its sender waits for its answer; an id that waits for nothing is refused the same.
    let r = said(&c, &third, &call("wait_reply", json!({"messageId": id}))).await;
    assert!(refused(&r, "wait_reply", "team_unknown_message"), "{r}");
    let r = said(&c, &a, &call("wait_reply", json!({"messageId": "999"}))).await;
    assert!(refused(&r, "wait_reply", "team_unknown_message"), "{r}");

    // Stopping: never one's own chat, a chat outside the team or a closed one.
    let closed = start(&c, &dir.path().join("d"), "hello d", true).await;
    c.call_raw("chat.close", json!({"chat": closed}))
        .await
        .unwrap();
    for (to, code) in [
        (third.as_str(), "team_own_chat"),
        (outside.as_str(), "reach_no_answer"),
        (closed.as_str(), "team_closed"),
    ] {
        let r = said(&c, &third, &call("stop", json!({"chat": to}))).await;
        assert!(refused(&r, "stop", code), "{to}: {r}");
    }
    let p = page_until(&c, &b, |_| true).await;
    assert_eq!(p["meta"]["state"], "running", "b runs on: {p}");
    let stopped_by = |p: &Value| {
        items(p)
            .iter()
            .filter(|i| i["kind"] == "notice" && i["code"] == "stopped_by")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(
        stopped_by(&p).is_empty(),
        "a refused stop says nothing: {p}"
    );

    // a waits in a later call; the third agent stops b's turn; b then takes a's message, and
    // its answer comes to a's waiting call.
    let waiting = call("wait_reply", json!({"messageId": id, "timeoutSeconds": 60}));
    let before = waits_of(&root, &a);
    c.call_raw("chat.send", json!({"chat": a, "text": waiting}))
        .await
        .unwrap();
    // Its call waits at the hub before b is stopped: else b may answer first, and the answer
    // comes to a's chat as a message, with nothing left to wait for (as on a slow machine).
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        while waits_of(&root, &a) == before {
            check.tick().await;
        }
    })
    .await
    .expect("a's wait_reply reaches the hub within 20 s");
    let r = said(&c, &third, &call("stop", json!({"chat": b}))).await;
    assert_eq!(result(&r, "stop")["chat"], json!(b), "{r}");
    let got = answered(&c, &a, &format!("echo: {waiting}")).await;
    let got = result(&got, "wait_reply");
    assert_eq!(
        (&got["status"], &got["chat"], &got["messageId"]),
        (&json!("answered"), &json!(b), &json!(id)),
        "{got}"
    );
    assert!(got["answer"].as_str().unwrap().ends_with("\nping"), "{got}");

    // b's turn was stopped, not its chat: it stays open, its agent took the next message, and
    // its user sees who stopped the turn.
    let p = page_until(&c, &b, |p| p["meta"]["state"] == "idle").await;
    assert_ne!(p["meta"]["closed"], true, "{p}");
    let notes = stopped_by(&p);
    assert_eq!(notes.len(), 1, "{p}");
    assert_eq!(
        (&notes[0]["args"], &notes[0]["text"]),
        (
            &json!({"name": "Chat 3", "chat": third}),
            &json!("Chat 3 stopped this turn: an agent of the team.")
        )
    );
    serde_json::from_value::<faustian_proto::generated::types::NoticeItem>(notes[0].clone())
        .unwrap();
    let p = page_until(&c, &a, |p| p["meta"]["state"] == "idle").await;
    assert!(
        !items(&p).iter().any(|i| i["from"] == json!(b)),
        "the answer did not come again as a message: {p}"
    );

    // Answered: nothing waits for it any more.
    let r = said(&c, &a, &call("wait_reply", json!({"messageId": id}))).await;
    assert!(refused(&r, "wait_reply", "team_unknown_message"), "{r}");
    stop(c, &root).await;
}

/// The user's chat list row of `chat` (`chats.list`).
async fn row(c: &HubClient, chat: &str) -> Value {
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    rows.as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == json!(chat))
        .cloned()
        .unwrap_or_else(|| panic!("no row {chat}: {rows}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_agent_marks_team_chats_for_the_user_and_no_others() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b"), "hello b", true).await;
    let outside = start(&c, &dir.path().join("o"), "hello o", false).await;

    // Another team chat starred, its own marked important: the user's list says so, and so
    // does the team's.
    let r = said(
        &c,
        &a,
        &call(
            "set_chat_flag",
            json!({"chat": b, "flag": "starred", "on": true}),
        ),
    )
    .await;
    assert_eq!(
        result(&r, "set_chat_flag"),
        json!({"chat": b, "flag": "starred", "on": true})
    );
    let r = said(
        &c,
        &a,
        &call(
            "set_chat_flag",
            json!({"chat": a, "flag": "important", "on": true}),
        ),
    )
    .await;
    assert_eq!(result(&r, "set_chat_flag")["on"], true, "{r}");
    let (rb, ra) = (row(&c, &b).await, row(&c, &a).await);
    assert_eq!(
        (&rb["starred"], &rb["important"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(
        (&ra["starred"], &ra["important"]),
        (&json!(false), &json!(true))
    );
    let listed = said(&c, &a, &call("list_chats", json!({}))).await;
    let listed = result(&listed, "list_chats");
    let mark = |key: &str| {
        let r = listed["chats"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["chat"] == json!(key))
            .unwrap();
        (r["starred"].clone(), r["important"].clone())
    };
    assert_eq!(mark(&b), (json!(true), json!(false)), "{listed}");
    assert_eq!(mark(&a), (json!(false), json!(true)), "{listed}");

    // Cleared the same way.
    let r = said(
        &c,
        &a,
        &call(
            "set_chat_flag",
            json!({"chat": b, "flag": "starred", "on": false}),
        ),
    )
    .await;
    assert_eq!(result(&r, "set_chat_flag")["on"], false, "{r}");
    assert_eq!(row(&c, &b).await["starred"], false);

    // Refused: a chat outside the team (the user is asked; nobody answers here), a closed one, a mark that
    // is not one; nothing changes.
    let closed = start(&c, &dir.path().join("d"), "hello d", true).await;
    c.call_raw("chat.close", json!({"chat": closed}))
        .await
        .unwrap();
    for (args, code) in [
        (
            json!({"chat": outside, "flag": "starred", "on": true}),
            "reach_no_answer",
        ),
        (
            json!({"chat": closed, "flag": "starred", "on": true}),
            "team_closed",
        ),
        (
            json!({"chat": b, "flag": "pinned", "on": true}),
            "team_bad_args",
        ),
        (
            json!({"chat": b, "flag": "starred", "on": "yes"}),
            "team_bad_args",
        ),
    ] {
        let r = said(&c, &a, &call("set_chat_flag", args.clone())).await;
        assert!(refused(&r, "set_chat_flag", code), "{args}: {r}");
    }
    assert_eq!(row(&c, &outside).await["starred"], false);
    assert_eq!(row(&c, &b).await["starred"], false);
    stop(c, &root).await;
}

/// The user's own `accounts.list` row of `id`.
fn account_row<'a>(rows: &'a Value, id: &str) -> &'a Value {
    rows["accounts"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["id"] == id))
        .unwrap_or_else(|| panic!("no {id}: {rows}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_agent_lists_the_accounts_with_their_limits_and_nothing_private() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let accounts = dir.path().join("h").join("accounts");
    // Signed in, with an email and a token where Claude Code keeps them; a second account not
    // signed in (its sign-in command names its folder); Faustian 2's card naming the first.
    let email = "someone@example.test";
    let token = "sk-ant-oat01-secret-token-value";
    std::fs::write(
        accounts.join("claude").join(".claude.json"),
        json!({"oauthAccount": {"accountUuid": "uuid-1", "emailAddress": email,
            "planDisplayName": "Claude Max"}, "primaryApiKey": token})
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        accounts.join("claude").join(".credentials.json"),
        json!({"claudeAiOauth": {"accessToken": token}}).to_string(),
    )
    .unwrap();
    std::fs::create_dir_all(accounts.join("spare")).unwrap();
    std::fs::write(
        dir.path().join("h").join("accounts.json"),
        json!([{"id": "claude", "tool": "claude", "label": "Work", "color": "#3366cc",
            "group": "team", "directory": accounts.join("claude").to_string_lossy(),
            "defaultModel": "opus"}])
        .to_string(),
    )
    .unwrap();
    // Its agent said how near its limit it is.
    said(&c, &a, "rate-warning").await;
    let hub_rows = c.call_raw("accounts.list", json!({})).await.unwrap();
    let spare_row = hub_rows["accounts"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["id"] == "spare"))
        .expect("{hub_rows}");
    assert!(
        spare_row["signIn"]["command"]
            .as_str()
            .is_some_and(|c| c.contains(&*accounts.to_string_lossy())),
        "the user's own list has the sign-in command, which names the folder: {hub_rows}"
    );

    let echo = said(&c, &a, &call("list_accounts", json!({}))).await;
    let got = result(&echo, "list_accounts");
    let rows = got["accounts"].as_array().unwrap();
    let work = rows.iter().find(|r| r["id"] == "claude").expect("{got}");
    assert_eq!(
        (
            &work["label"],
            &work["color"],
            &work["group"],
            &work["plan"]
        ),
        (
            &json!("Work"),
            &json!("#3366cc"),
            &json!("team"),
            &json!("Claude Max")
        )
    );
    assert_eq!(work["defaultModel"], "opus");
    assert_eq!(
        (
            &work["rateLimit"]["utilization"],
            &work["rateLimit"]["resetsAt"]
        ),
        (&json!(0.8), &json!(1_830_297_600_000_i64)),
        "how much is used, and when it resets: {work}"
    );
    assert_eq!(
        work["usage"],
        json!([{"name": "win5h", "percent": 80.0, "resetsAt": 1_830_297_600_000_i64}]),
        "as v2's usage bars: {work}"
    );
    // Past the first share of its limit: warned, as the user's own list says it.
    let warned = &account_row(&hub_rows, "claude")["quotaWarn"];
    assert!(warned.is_object(), "{hub_rows}");
    assert_eq!(&work["quotaWarn"], warned, "{work}");
    let spare = rows.iter().find(|r| r["id"] == "spare").expect("{got}");
    assert!(
        spare.get("quotaWarn").is_none(),
        "no use said, no warning: {spare}"
    );
    assert_eq!(spare["signedIn"], false);
    assert!(
        spare["signInNote"]
            .as_str()
            .unwrap()
            .contains("Not signed in")
    );

    // Nothing private anywhere in what the agent got: no folder, email, token, sign-in
    // command, or what its sign-in says. A folder is looked for also as JSON writes it, so a
    // Windows path's `\` is not missed.
    let all = echo.clone();
    let folders = [dir.path(), accounts.as_path()].map(|p| p.to_string_lossy().into_owned());
    let in_json = folders
        .clone()
        .map(|f| json!(f).to_string().trim_matches('"').to_owned());
    for private in [
        email,
        token,
        "uuid-1",
        &folders[0],
        &folders[1],
        &in_json[0],
        &in_json[1],
        "CLAUDE_CONFIG_DIR",
        "\"signIn\"",
        "\"auth\"",
        "\"setup\"",
    ] {
        assert!(!all.contains(private), "{private:?} is in {all}");
    }
    stop(c, &root).await;
}

/// Faustian 2's `list_projects`: the known projects (the folders the hub's chats work in), the
/// open chats' first and marked open, then a closed chat's; only those its agent may start
/// agents in: a folder no longer there and Faustian's own data are left out. Each is v2's row,
/// a folder and nothing else: no account, email or token.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_agent_lists_the_known_projects_it_may_start_agents_in() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    start(&c, &dir.path().join("b"), "hello b", false).await;
    let old = start(&c, &dir.path().join("old"), "hello old", false).await;
    c.call_raw("chat.close", json!({"chat": old, "stop": true}))
        .await
        .unwrap();
    // A folder no longer there. Its chat's agent works in it, and Windows cannot remove a folder
    // a live process works in: the chat is closed (its agent ends) and the folder removed once
    // it is let go.
    let gone = start(&c, &dir.path().join("gone"), "hello gone", false).await;
    c.call_raw("chat.close", json!({"chat": gone, "stop": true}))
        .await
        .unwrap();
    let folder = dir.path().join("gone");
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while folder.exists() {
            let _ = std::fs::remove_dir_all(&folder);
            tick.tick().await;
        }
    })
    .await
    .expect("the folder is let go within 10 s");
    // A chat working in Faustian's own data (the test hub's home is there).
    start(
        &c,
        &root.path().join("home").join("inner"),
        "hello data",
        false,
    )
    .await;

    // The account signed in, with an email and a token where Claude Code keeps them.
    let accounts = root.path().join("accounts");
    let (email, token) = ("someone@example.test", "sk-ant-oat01-secret-token-value");
    std::fs::write(
        accounts.join("claude").join(".claude.json"),
        json!({"oauthAccount": {"emailAddress": email}, "primaryApiKey": token}).to_string(),
    )
    .unwrap();

    let echo = said(&c, &a, &call("list_projects", json!({}))).await;
    for private in [email, token, &*accounts.to_string_lossy()] {
        assert!(!echo.contains(private), "{private} in {echo}");
    }
    let got = result(&echo, "list_projects");
    let rows = got["projects"].as_array().expect("{got}");
    let names: Vec<&str> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["a", "b", "old"], "{got}");
    for r in rows {
        // A folder and nothing else: no account, email or token.
        let mut keys: Vec<&str> = r.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        keys.retain(|k| *k != "open");
        assert_eq!(keys, ["display", "name", "path"], "{r}");
        let path = r["path"].as_str().unwrap();
        assert!(Path::new(path).is_absolute(), "{r}");
        assert!(path.ends_with(r["name"].as_str().unwrap()), "{r}");
        assert_eq!(r["display"], r["path"], "outside the home: {r}");
    }
    assert_eq!(
        rows.iter()
            .map(|r| r.get("open").cloned())
            .collect::<Vec<_>>(),
        [Some(json!(true)), Some(json!(true)), None],
        "a closed chat's folder is known, not open: {got}"
    );
    // What it lists, its agent starts agents in.
    let old_folder = rows[2]["path"].as_str().unwrap();
    let echo = said(
        &c,
        &a,
        &call(
            "start_agent",
            json!({"account": "claude", "prompt": "hello there", "folder": old_folder}),
        ),
    )
    .await;
    let started = result(&echo, "start_agent");
    assert!(started["chat"].is_string(), "{echo}");
    stop(c, &root).await;
}

/// A chat's option row `id` in a `list_chats` or page answer's options.
fn current(options: &Value, id: &str) -> Value {
    options
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["id"] == id)
        .map_or(Value::Null, |o| o["current"].clone())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_agent_sets_another_chats_model_and_mode_but_never_one_that_acts_without_asking() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b-with-effort"), "hello b", true).await;
    let outside = start(&c, &dir.path().join("o"), "hello o", false).await;

    // The team's list gives each chat's settings and their choices.
    let listed = said(&c, &a, &call("list_chats", json!({}))).await;
    let listed = result(&listed, "list_chats");
    let row = listed["chats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["chat"] == json!(b))
        .cloned()
        .unwrap();
    assert_eq!(current(&row["options"], "mode"), "default", "{row}");
    assert_eq!(current(&row["options"], "model"), "default", "{row}");

    // Set: b's next turns run on them.
    let r = said(
        &c,
        &a,
        &call(
            "set_chat_option",
            json!({"chat": b, "model": "opus", "effort": "high", "mode": "plan"}),
        ),
    )
    .await;
    let got = result(&r, "set_chat_option");
    assert_eq!(got["chat"], json!(b), "{got}");
    assert_eq!(
        (
            current(&got["options"], "model"),
            current(&got["options"], "effort"),
            current(&got["options"], "mode")
        ),
        (json!("opus"), json!("high"), json!("plan")),
        "{got}"
    );
    let echo = said(&c, &b, "options?").await;
    assert!(echo.ends_with(" [mode=plan model=opus]"), "{echo}");

    // Never a mode that lets the agent act without asking, however it is asked; nothing of
    // the call is set then, not even what came with it.
    for mode in ["bypassPermissions", "acceptEdits"] {
        let r = said(
            &c,
            &a,
            &call(
                "set_chat_option",
                json!({"chat": b, "model": "haiku", "mode": mode}),
            ),
        )
        .await;
        assert!(
            refused(&r, "set_chat_option", "team_auto_mode"),
            "{mode}: {r}"
        );
    }
    let echo = said(&c, &b, "options?").await;
    assert!(echo.ends_with(" [mode=plan model=opus]"), "{echo}");

    // Refused, saying why: a choice it does not offer (with the ones it does), a setting it has
    // not, none given, a chat outside the team, a closed one.
    let r = said(
        &c,
        &a,
        &call("set_chat_option", json!({"chat": b, "model": "gpt-9"})),
    )
    .await;
    assert!(refused(&r, "set_chat_option", "setting_not_offered"), "{r}");
    assert!(r.contains("default, opus, haiku"), "{r}");
    let closed = start(&c, &dir.path().join("d"), "hello d", true).await;
    c.call_raw("chat.close", json!({"chat": closed}))
        .await
        .unwrap();
    let plain = start(&c, &dir.path().join("p"), "hello p", true).await;
    for (args, code) in [
        (json!({"chat": plain, "effort": "high"}), "setting_missing"),
        (json!({"chat": b}), "team_bad_args"),
        (json!({"chat": outside, "model": "opus"}), "reach_no_answer"),
        (json!({"chat": closed, "model": "opus"}), "team_closed"),
    ] {
        let r = said(&c, &a, &call("set_chat_option", args.clone())).await;
        assert!(refused(&r, "set_chat_option", code), "{args}: {r}");
    }
    let echo = said(&c, &outside, "options?").await;
    assert!(echo.ends_with(" [mode=default model=default]"), "{echo}");
    stop(c, &root).await;
}

/// v2's start-options 25 ("set_chat_option: an agent changes its own model"): an agent's own
/// MCP server, with its chat's token, sets its own chat's model, as it sets another's; its
/// next turn runs on it. Called between its turns (the stand-in answers no request while its
/// own tool call runs, a real agent does), by the server its session was given.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_agent_sets_its_own_chats_model_with_its_own_token() {
    use std::io::{BufRead, BufReader, Write};
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let work = dir.path().join("a");
    let a = start(&c, &work, "hello a", true).await;
    // The server its agent was given, as its session gave it (the stand-in wrote it down).
    let given: Value =
        serde_json::from_str(&std::fs::read_to_string(work.join("mcp.json")).unwrap()).unwrap();
    let s = &given[0];
    let mut cmd = std::process::Command::new(s["command"].as_str().unwrap());
    cmd.args(
        s["args"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str),
    );
    for e in s["env"].as_array().unwrap() {
        cmd.env(e["name"].as_str().unwrap(), e["value"].as_str().unwrap());
    }
    let mut server = cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut to = server.stdin.take().unwrap();
    let mut from = BufReader::new(server.stdout.take().unwrap());
    let mut ask = |id: u64, method: &str, params: Value| -> Value {
        let m = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(to, "{m}").unwrap();
        let mut line = String::new();
        from.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    };
    ask(
        1,
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {}}),
    );
    let set = ask(
        2,
        "tools/call",
        json!({"name": "set_chat_option", "arguments": {"chat": a, "model": "opus"}}),
    );
    assert_ne!(set["result"]["isError"], true, "{set}");
    let got = &set["result"]["structuredContent"];
    assert_eq!(got["chat"], json!(a), "{got}");
    assert_eq!(current(&got["options"], "model"), "opus", "{got}");
    drop(to);
    server.wait().unwrap();
    let echo = said(&c, &a, "options?").await;
    assert!(echo.ends_with(" [mode=default model=opus]"), "{echo}");
    stop(c, &root).await;
}

/// `start_agent` gives no mode, and a chat it starts whose agent opens in a mode that acts
/// without asking is set back to one that asks, as every chat the hub starts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_a_team_agent_starts_never_works_in_a_mode_that_acts_without_asking() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    std::fs::create_dir_all(dir.path().join("a").join("auto-mode")).unwrap();
    // Asked for an automatic mode, in a folder where the stand-in opens in one: the mode is
    // not the agent's to give, and the hub sets the new chat back to one that asks.
    let r = said(
        &c,
        &a,
        &call(
            "start_agent",
            json!({"account": "claude", "prompt": "hi", "folder": "auto-mode",
                "mode": "bypassPermissions"}),
        ),
    )
    .await;
    let child = result(&r, "start_agent")["chat"]
        .as_str()
        .unwrap()
        .to_string();
    answered(&c, &child, "echo: [A message from").await;
    let echo = said(&c, &child, "options?").await;
    assert!(echo.ends_with(" [mode=default model=default]"), "{echo}");
    let p = page_until(&c, &child, |_| true).await;
    assert!(
        items(&p)
            .iter()
            .any(|i| i["kind"] == "notice" && i["code"] == "auto_mode_set_back"),
        "{p}"
    );
    assert_eq!(current(&p["meta"]["options"], "mode"), "default", "{p}");
    stop(c, &root).await;
}

/// An agent that never answers a setting holds no call: it is refused once the time a setting
/// may take is over.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_setting_its_agent_never_answers_is_refused_in_time() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts_with(&root, &[("FAUSTIAN_AGENT_START_MS", "3000")]))
        .await
        .unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b-deaf-settings"), "hello b", true).await;
    let r = said(
        &c,
        &a,
        &call("set_chat_option", json!({"chat": b, "model": "opus"})),
    )
    .await;
    assert!(
        refused(&r, "set_chat_option", "team_option_failed")
            && r.contains("the agent did not answer in time"),
        "{r}"
    );
    // The team's next call goes as before.
    let listed = said(&c, &a, &call("list_chats", json!({}))).await;
    assert!(
        result(&listed, "list_chats")["chats"].is_array(),
        "{listed}"
    );
    stop(c, &root).await;
}

/// `list_chats` gives every open chat of this computer, each saying whether the caller may
/// reach it (`canMessage`) and why it is on the same work (`sameWork`); of a chat it may not
/// reach freely nothing written in it comes (no message, no permission question), only its
/// name, folder, account, state and marks. One on the same work is reached, on the team or not;
/// one the user would be asked about is refused for now.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_team_sees_every_open_chat_and_whom_it_may_reach_but_nothing_written_in_the_others() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &dir.path().join("a"), "hello a", true).await;
    let b = start(&c, &dir.path().join("b"), "hello b", true).await;
    let near = start(&c, &dir.path().join("a").join("sub"), "near words", false).await;
    let gone = start(&c, &dir.path().join("g"), "hello g", false).await;
    c.call_raw("chat.close", json!({"chat": gone}))
        .await
        .unwrap();
    // Far: another folder, outside the team, with words and an open permission question.
    let far_folder = dir.path().join("o");
    std::fs::create_dir_all(&far_folder).unwrap();
    let far = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": far_folder.to_string_lossy(),
                "prompt": "secret-words-42 permission"}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    page_until(&c, &far, |p| p["meta"]["state"] == "permission").await;

    let echo = said(&c, &a, &call("list_chats", json!({}))).await;
    let listed = result(&echo, "list_chats");
    let rows = listed["chats"].as_array().unwrap();
    let row = |key: &str| rows.iter().find(|r| r["chat"] == json!(key)).cloned();
    assert!(
        row(&gone).is_none(),
        "a closed chat outside the team is not listed: {listed}"
    );
    let mine = row(&a).unwrap();
    assert_eq!(
        (&mine["you"], &mine["canMessage"]),
        (&json!(true), &json!(false))
    );
    let rb = row(&b).unwrap();
    assert_eq!(
        (&rb["canMessage"], &rb["sameWork"]),
        (&json!(true), &json!("team"))
    );
    let rn = row(&near).unwrap();
    assert_eq!(
        (&rn["canMessage"], &rn["sameWork"], &rn["team"]),
        (&json!(true), &json!("folder"), &json!(false)),
        "{rn}"
    );
    let rf = row(&far).unwrap();
    assert_eq!(
        (&rf["canMessage"], &rf["state"], &rf["team"]),
        (&json!("ask"), &json!("permission"), &json!(false)),
        "{rf}"
    );
    assert!(rf.get("sameWork").is_none(), "{rf}");
    // Only these fields, for a chat outside the team.
    let mut keys: Vec<&str> = rf.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "account",
            "canMessage",
            "chat",
            "closed",
            "folder",
            "important",
            "nickname",
            "starred",
            "state",
            "team",
            "you"
        ]
    );
    // Nothing written in the chats outside the team, anywhere in the answer.
    for words in [
        "secret-words-42",
        "near words",
        "touch a file",
        "make it",
        "stub-file",
    ] {
        assert!(!echo.contains(words), "{words:?} is in {echo}");
    }

    // One on the same work is read, outside the team too; one that would be asked about is not.
    let r = said(&c, &a, &call("read_chat", json!({"chat": near}))).await;
    assert!(
        result(&r, "read_chat")["items"][0]["text"] == "near words",
        "{r}"
    );
    let r = said(&c, &a, &call("read_chat", json!({"chat": far}))).await;
    assert!(refused(&r, "read_chat", "reach_no_answer"), "{r}");
    assert!(!r.contains("secret-words-42"), "{r}");
    c.call_raw("chat.stop", json!({"chat": far})).await.unwrap();
    stop(c, &root).await;
}

/// Faustian 2's `read_chat` and `list_chats` arguments: a page of a chat ends before `before`,
/// holds `limit` positions, cuts each text at `maxChars` as v2 does, and says each item's
/// position (`at`), how many the chat has (`total`) and where the page before it ends
/// (`nextBefore`, null at the start); the chats are listed by `state` and `window`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_agent_reads_a_chat_page_by_page_and_lists_chats_by_state_as_in_v2() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let work = dir.path().join("w");
    let a = start(&c, &work, "hello a", true).await;
    let b = start(&c, &work, "hello b", true).await;
    said(&c, &b, "one").await;
    said(&c, &b, "two").await;
    let long = "x".repeat(3000);
    said(&c, &b, &long).await;

    let read = |args: Value| {
        let (c, a) = (&c, &a);
        async move {
            let r = said(c, a, &call("read_chat", args)).await;
            result(&r, "read_chat")
        }
    };
    let texts = |p: &Value| -> Vec<String> {
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["text"].as_str().unwrap_or("").to_string())
            .collect()
    };
    // The last two positions: the long message and its echo, each cut at 2000 characters.
    let last = read(json!({"chat": b, "limit": 2})).await;
    let total = last["total"].as_u64().unwrap();
    let at: Vec<u64> = last["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["at"].as_u64().unwrap())
        .collect();
    assert_eq!(at, [total - 2, total - 1], "{last}");
    assert_eq!(last["nextBefore"], json!(total - 2));
    assert_eq!(last["more"], true);
    assert_eq!(
        texts(&last),
        [
            format!("{}… [1000 more characters]", "x".repeat(2000)),
            format!("echo: {}… [1006 more characters]", "x".repeat(1994)),
        ]
    );
    // The page before it, where nextBefore said.
    let before = read(json!({"chat": b, "before": last["nextBefore"], "limit": 2})).await;
    assert_eq!(texts(&before), ["two", "echo: two"], "{before}");
    assert!(before["items"][1]["at"].as_u64().unwrap() < total - 2);
    // Shorter texts when asked.
    let short = read(json!({"chat": b, "limit": 1, "maxChars": 100})).await;
    assert_eq!(
        texts(&short),
        [format!("echo: {}… [2906 more characters]", "x".repeat(94))]
    );
    // From the start: nothing before it.
    let first = read(json!({"chat": b, "before": 2, "limit": 100})).await;
    assert_eq!(texts(&first)[0], "hello b", "{first}");
    assert_eq!(first["items"][0]["at"], 0);
    assert_eq!(
        (&first["nextBefore"], &first["more"]),
        (&Value::Null, &json!(false))
    );

    // By state and window.
    let list = |args: Value| {
        let (c, a) = (&c, &a);
        async move {
            let r = said(c, a, &call("list_chats", args)).await;
            let got = result(&r, "list_chats");
            let mut keys: Vec<String> = got["chats"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r["chat"].as_str().unwrap().to_string())
                .collect();
            keys.sort();
            keys
        }
    };
    let mut both = vec![a.clone(), b.clone()];
    both.sort();
    let window = a.split(':').next().unwrap().to_string();
    assert_eq!(list(json!({})).await, both);
    assert_eq!(list(json!({"window": window})).await, both);
    assert!(list(json!({"window": "nowhere"})).await.is_empty());
    // a runs the turn that asks; b is idle.
    assert_eq!(list(json!({"state": "idle"})).await, [b.as_str()]);
    assert!(list(json!({"state": "failed"})).await.is_empty());
    stop(c, &root).await;
}

/// The same folder reached through a link is one work: the folders are compared as the system
/// has them.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_reached_through_a_link_is_the_same_work() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let real = dir.path().join("real");
    std::fs::create_dir_all(real.join("sub")).unwrap();
    std::os::unix::fs::symlink(&real, dir.path().join("link")).unwrap();
    let a = start(&c, &dir.path().join("link"), "hello a", true).await;
    let near = start(&c, &real.join("sub"), "hello near", false).await;
    let far = start(&c, &dir.path().join("far"), "hello far", false).await;
    let echo = said(&c, &a, &call("list_chats", json!({}))).await;
    let listed = result(&echo, "list_chats");
    let row = |key: &str| {
        listed["chats"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["chat"] == json!(key))
            .cloned()
            .unwrap_or_else(|| panic!("no {key}: {listed}"))
    };
    let rn = row(&near);
    assert_eq!(
        (&rn["canMessage"], &rn["sameWork"]),
        (&json!(true), &json!("folder")),
        "{listed}"
    );
    assert_eq!(row(&far)["canMessage"], "ask", "{listed}");
    stop(c, &root).await;
}

/// A chat in the home folder is not on the work of every chat under it (v2's
/// `sameWorkFolder`): the home and a disk's root are too wide to say two chats work on one
/// thing. A chat in a folder inside the home still is on the work of one inside its folder.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_in_the_home_folder_is_not_on_the_work_of_every_chat_under_it() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    // The hub's home (HubProgram::own_home).
    let home = root.path().join("home");
    let at_home = start(&c, &home, "hello home", true).await;
    let w = start(&c, &home.join("w"), "hello w", true).await;
    let under = start(&c, &home.join("w").join("sub"), "hello under", false).await;
    let row = |listed: &Value, key: &str| {
        listed["chats"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["chat"] == json!(key))
            .cloned()
            .unwrap_or_else(|| panic!("no {key}: {listed}"))
    };
    let echo = said(&c, &at_home, &call("list_chats", json!({}))).await;
    let listed = result(&echo, "list_chats");
    let ru = row(&listed, &under);
    assert_eq!(ru["canMessage"], "ask", "{listed}");
    assert!(ru.get("sameWork").is_none(), "{ru}");
    let echo = said(&c, &w, &call("list_chats", json!({}))).await;
    let listed = result(&echo, "list_chats");
    let ru = row(&listed, &under);
    assert_eq!(
        (&ru["canMessage"], &ru["sameWork"]),
        (&json!(true), &json!("folder")),
        "{listed}"
    );
    stop(c, &root).await;
}
