//! "Ekip"'s `start_agent` and the user's hold on a team ([`faustiand::team`]): a team chat's
//! agent starts a new team chat with its own account, in its folder or one inside it, or in a
//! known project itself (never one outside, a link leading out neither, never Faustian's data, nor
//! the home unless it works there); the new chat says who started it and its first message
//! is the starter's. A chat starts only a few, a chain is short, the hub keeps only so many
//! open, and a chat whose starter is closed starts none. The user turns a chat's team off, and
//! stops a team down its chain; with agents starting agents off in the settings, none starts.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fs")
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
            .env("FAUSTIAN_TEAM_BUSY", "4")
            .env("FAUSTIAN_TEST_OPS", "1"),
    );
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

async fn start(c: &HubClient, folder: &Path, prompt: &str) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": prompt,
                "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(c, &chat, &format!("echo: {prompt}")).await;
    chat
}

/// A prompt that has the stand-in call `start_agent` with `args`: with its own account and
/// folder (`claude`, `.`: the caller's) when they do not name others, as v2's tool needs both.
fn start_agent(mut args: Value) -> String {
    for (k, v) in [("account", "claude"), ("folder", ".")] {
        if args.get(k).is_none() {
            args[k] = json!(v);
        }
    }
    format!("team-call start_agent {args}")
}

/// The chat a `start_agent` the stand-in called started (its result's `chat`).
fn started(said: &str) -> String {
    let at = said
        .find("[team start_agent: ")
        .unwrap_or_else(|| panic!("started none: {said}"));
    let rest = &said[at..];
    let key = rest.find("\"chat\":\"").expect("its chat") + "\"chat\":\"".len();
    rest[key..].split('"').next().unwrap().to_string()
}

/// The folder a chat's meta gives (`cwd`) as a real path, however it is written (on Windows
/// `canonicalize` puts `\\?\` before a drive's path; the hub gives folders without it).
fn folder(m: &Value) -> PathBuf {
    let cwd = m["cwd"].as_str().unwrap_or_else(|| panic!("no cwd: {m}"));
    assert!(
        !cwd.starts_with(r"\\?\"),
        "a folder as it is written: {cwd}"
    );
    std::fs::canonicalize(cwd).unwrap_or_else(|e| panic!("{cwd}: {e}"))
}

fn refused(said: &str, code: &str) -> bool {
    said.contains(&format!("[team start_agent refused: {code}"))
}

async fn meta(c: &HubClient, chat: &str) -> Value {
    page_until(c, chat, |_| true).await["meta"].clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_agent_starts_agents_in_its_folder_and_no_further() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("w");
    let elsewhere = dir.path().join("elsewhere");
    for d in [work.join("sub"), elsewhere.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    let real = std::fs::canonicalize(&work).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &work, "hello a").await;

    // Started: a team chat with the starter's account and folder, saying who started it; its
    // first message is the starter's, and the answer goes back.
    let r = said(&c, &a, &start_agent(json!({"prompt": "hello child"}))).await;
    let child = started(&r);
    let m = meta(&c, &child).await;
    assert_eq!(
        (&m["startedBy"], &m["team"], &m["account"]),
        (
            &json!({"chat": a, "name": "Chat 1"}),
            &json!(true),
            &json!("claude")
        ),
        "{m}"
    );
    assert_eq!(folder(&m), real, "the starter's folder: {m}");
    serde_json::from_value::<faustian_proto::generated::types::ChatMeta>(m).unwrap();
    let p = page_until(&c, &child, |p| {
        items(p).iter().any(|i| {
            i["kind"] == "agent" && i["text"].as_str().unwrap_or("").contains("hello child")
        })
    })
    .await;
    let notice = items(&p)
        .iter()
        .find(|i| i["kind"] == "notice" && i["code"] == "started_by")
        .expect("a started_by notice");
    assert_eq!(notice["args"], json!({"name": "Chat 1", "chat": a}));
    let first = items(&p)
        .iter()
        .find(|i| i["kind"] == "user")
        .expect("its first message");
    assert_eq!(
        (&first["text"], &first["from"]),
        (&json!("hello child"), &json!(a))
    );
    answered(&c, &a, "echo: [The answer from Chat 2").await;
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == json!(child))
        .unwrap();
    assert_eq!(row["startedBy"], json!({"chat": a, "name": "Chat 1"}));
    let listed = said(&c, &a, "team-call list_chats {}").await;
    assert!(listed.contains("\"startedBy\""), "{listed}");

    // A folder inside its own: taken; one outside, by a full path, by "..", or by a link
    // inside that leads out: refused.
    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "hello sub", "folder": "sub"})),
    )
    .await;
    let sub = started(&r);
    assert_eq!(folder(&meta(&c, &sub).await), real.join("sub"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(&elsewhere, work.join("out")).unwrap();
    let mut outside = vec![
        elsewhere.to_string_lossy().into_owned(),
        "../elsewhere".to_string(),
    ];
    if cfg!(unix) {
        outside.push("out".to_string());
    }
    for folder in outside {
        let r = said(
            &c,
            &a,
            &start_agent(json!({"prompt": "x", "folder": folder})),
        )
        .await;
        assert!(refused(&r, "team_folder_outside"), "{folder}: {r}");
    }
    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "x", "folder": "gone"})),
    )
    .await;
    assert!(refused(&r, "folder_missing"), "{r}");

    // A known project (a folder the user's chats work in) itself: taken, not one inside it.
    // Never the home or Faustian's data, even where a chat works.
    let known = dir.path().join("known");
    std::fs::create_dir_all(known.join("inner")).unwrap();
    let home = root.path().join("home");
    start(&c, &known, "hello k").await;
    start(&c, &home, "hello h").await;
    let r = said(
        &c,
        &a,
        &start_agent(
            json!({"prompt": "hello known", "folder": known.to_string_lossy(), "wait": true}),
        ),
    )
    .await;
    let in_known = started(&r);
    assert_eq!(
        folder(&meta(&c, &in_known).await),
        std::fs::canonicalize(&known).unwrap()
    );
    c.call_raw("chat.close", json!({"chat": in_known, "stop": true}))
        .await
        .unwrap();
    for f in [known.join("inner"), home, root.path().to_path_buf()] {
        let f = f.to_string_lossy().into_owned();
        let r = said(&c, &a, &start_agent(json!({"prompt": "x", "folder": f}))).await;
        assert!(refused(&r, "team_folder_outside"), "{f}: {r}");
    }

    // At most 3 open chats a chat started; a chain at most 2 deep; at most 4 (this hub's
    // setting) open started chats in all.
    let r = said(&c, &a, &start_agent(json!({"prompt": "hello third"}))).await;
    started(&r);
    let r = said(&c, &a, &start_agent(json!({"prompt": "x"}))).await;
    assert!(refused(&r, "team_children"), "{r}");
    let r = said(
        &c,
        &child,
        &start_agent(json!({"prompt": "hello grandchild"})),
    )
    .await;
    let grandchild = started(&r);
    assert_eq!(
        meta(&c, &grandchild).await["startedBy"]["chat"],
        json!(child)
    );
    // Past it, with the user's plan/18 `agents.nestedStart` at "no" (the question is
    // `an_agent_past_the_deepest_chain_is_let_on_by_the_users_card`).
    c.call_raw(
        "limits.set",
        json!({"key": "agents.nestedStart", "choice": "no"}),
    )
    .await
    .unwrap();
    let r = said(&c, &grandchild, &start_agent(json!({"prompt": "x"}))).await;
    assert!(refused(&r, "team_depth"), "{r}");
    let r = said(&c, &sub, &start_agent(json!({"prompt": "x"}))).await;
    assert!(refused(&r, "team_busy"), "{r}");

    // Its starter closed: the chat stays open, says so, and starts none; open again, it may.
    c.call_raw("chat.close", json!({"chat": grandchild, "stop": true}))
        .await
        .unwrap();
    c.call_raw("chat.close", json!({"chat": a, "stop": true}))
        .await
        .unwrap();
    let m = meta(&c, &child).await;
    assert_eq!(
        m["startedBy"],
        json!({"chat": a, "name": "Chat 1", "closed": true}),
        "{m}"
    );
    let r = said(&c, &child, &start_agent(json!({"prompt": "x"}))).await;
    assert!(refused(&r, "team_starter_closed"), "{r}");
    c.call_raw("chat.resume", json!({"chat": a})).await.unwrap();
    assert_eq!(
        meta(&c, &child).await["startedBy"],
        json!({"chat": a, "name": "Chat 1"})
    );
    let r = said(&c, &child, &start_agent(json!({"prompt": "hello again"}))).await;
    started(&r);

    // Saved with the chat: a later hub knows who started it.
    stop(c, &root).await;
    let c = HubClient::connect(opts(&root)).await.unwrap();
    assert_eq!(
        meta(&c, &child).await["startedBy"],
        json!({"chat": a, "name": "Chat 1"})
    );
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_user_turns_a_team_off_and_stops_a_team_down_its_chain() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("w");
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &work, "hello a").await;
    let child = started(&said(&c, &a, &start_agent(json!({"prompt": "hello child"}))).await);
    let grandchild = started(
        &said(
            &c,
            &child,
            &start_agent(json!({"prompt": "hello grandchild"})),
        )
        .await,
    );
    answered(&c, &child, "echo: [The answer from").await;

    // Off: its agent's tools open nothing at once, and the others see it outside the team.
    let r = c
        .call_raw("chat.team", json!({"chat": child, "on": false}))
        .await
        .unwrap();
    assert_eq!(r, json!({"chat": child, "team": false}));
    assert!(meta(&c, &child).await.get("team").is_none());
    let r = said(&c, &child, "team-call list_chats {}").await;
    assert!(r.contains("[team list_chats refused: team_off"), "{r}");
    let listed = said(&c, &a, "team-call list_chats {}").await;
    let at = listed
        .find(&format!("{{\"chat\":\"{child}\",\"nickname\""))
        .unwrap_or_else(|| panic!("{listed}"));
    let its_row = &listed[at..at + listed[at..].find('}').unwrap()];
    assert!(its_row.contains("\"team\":false"), "{listed}");
    // On again: from its next session.
    let r = c
        .call_raw("chat.team", json!({"chat": child, "on": true}))
        .await
        .unwrap();
    assert_eq!((&r["team"], r["note"].is_string()), (&json!(true), true));
    assert_eq!(meta(&c, &child).await["team"], json!(true));

    // Stopped as a team: the chat and the chats started down its chain; a running turn ends,
    // and none of them has the team any more.
    c.call_raw("chat.send", json!({"chat": grandchild, "text": "slow"}))
        .await
        .unwrap();
    page_until(&c, &grandchild, |p| p["meta"]["state"] == "running").await;
    let r = c.call_raw("team.stop", json!({"chat": a})).await.unwrap();
    assert_eq!(r, json!({"chat": a, "stopped": [a, child, grandchild]}));
    page_until(&c, &grandchild, |p| p["meta"]["state"] == "idle").await;
    for chat in [&a, &child, &grandchild] {
        let m = meta(&c, chat).await;
        assert!(m.get("team").is_none(), "{chat}: {m}");
    }
    // Every tool, with the token it had: none opens anything in this session.
    for (tool, args) in [
        ("list_chats", json!({})),
        ("read_chat", json!({"chat": child})),
        ("send_message", json!({"chat": child, "text": "x"})),
        ("start_agent", json!({"prompt": "x"})),
        ("wait_reply", json!({"messageId": "1"})),
        ("stop", json!({"chat": child})),
        (
            "set_chat_flag",
            json!({"chat": child, "flag": "starred", "on": true}),
        ),
        ("list_accounts", json!({})),
        ("list_projects", json!({})),
        ("set_chat_option", json!({"chat": child, "model": "opus"})),
    ] {
        let r = said(&c, &a, &format!("team-call {tool} {args}")).await;
        assert!(
            r.contains(&format!("[team {tool} refused: team_off")),
            "{r}"
        );
    }
    stop(c, &root).await;
}

/// Faustian 2's account groups (`mcp-agents.test.js`, "an agent starts agents only with
/// accounts of its own group"): `start_agent`'s `account` (an id or a name) is taken only when
/// it is of the starter's own group, the groups' names compared as v2 does (no case, no outer
/// spaces, Turkish letters); the refusal names both groups and the accounts it may use. With
/// no groups set, any account. The groups are read when it asks, as the user changes them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_agent_starts_agents_only_with_accounts_of_its_own_group() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("w");
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &work, "hello a").await;
    std::fs::create_dir_all(root.path().join("accounts").join("claude-home")).unwrap();
    let cards = |mine: Option<&str>, home: Option<&str>| {
        let card = |id: &str, label: &str, group: Option<&str>| {
            let mut c = json!({"id": id, "tool": "claude", "label": label});
            if let Some(g) = group {
                c["group"] = json!(g);
            }
            c
        };
        std::fs::write(
            root.path().join("accounts.json"),
            json!([
                card("claude", "Work", mine),
                card("claude-home", "Home", home)
            ])
            .to_string(),
        )
        .unwrap();
    };
    cards(Some("İş"), Some("Şahsi"));

    // The agent sees each account's group.
    let r = said(&c, &a, "team-call list_accounts {}").await;
    assert!(
        r.contains(r#""group":"İş""#) && r.contains(r#""group":"Şahsi""#),
        "{r}"
    );

    // Another group's account: refused, in v2's words.
    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "x", "account": "claude-home"})),
    )
    .await;
    assert!(refused(&r, "team_account_group"), "{r}");
    assert!(
        r.contains(r#"Home is in the group "Şahsi" and your account is in the group "İş""#)
            && r.contains("you can still message agents of other groups")
            && r.contains("Accounts you may use: Work."),
        "{r}"
    );
    // One not there.
    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "x", "account": "nobody"})),
    )
    .await;
    assert!(refused(&r, "team_no_account"), "{r}");

    // Its own group's account, by its name in any case: started with it.
    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "hello own", "account": "work"})),
    )
    .await;
    assert_eq!(meta(&c, &started(&r)).await["account"], json!("claude"));
    // The same group written with other spaces and case ("İş" and " iş "): its account.
    cards(Some("İş"), Some(" iş "));
    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "hello home", "account": "Home"})),
    )
    .await;
    assert_eq!(
        meta(&c, &started(&r)).await["account"],
        json!("claude-home")
    );

    // A starter in no group is in a group of its own.
    cards(None, Some("Şahsi"));
    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "x", "account": "claude-home"})),
    )
    .await;
    assert!(
        refused(&r, "team_account_group")
            && r.contains(r#"Home is in the group "Şahsi" and your account is in no group"#),
        "{r}"
    );

    // No groups at all: any account.
    cards(None, None);
    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "hello any", "account": "claude-home"})),
    )
    .await;
    assert_eq!(
        meta(&c, &started(&r)).await["account"],
        json!("claude-home")
    );

    // Groups keep starts apart, never messages: an agent of another group is still written to
    // and answers (v2's mcp-agents: "agents of different groups still message each other").
    let home = started(&r);
    cards(Some("İş"), Some("Şahsi"));
    let across = json!({"chat": home, "text": "across groups", "wait": true});
    let r = said(&c, &a, &format!("team-call send_message {across}")).await;
    assert!(
        r.contains(r#""status":"answered""#) && r.contains("across groups"),
        "{r}"
    );
    stop(c, &root).await;
}

/// v2's `start_agent` arguments: `nickname`, `model`, `effort` and `mode` are the new chat's
/// before its first message, so its first turn already runs on them. A mode that acts without
/// asking is never set (the new chat says so and starts in its own); a name another chat has is
/// refused before anything is made.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_starts_one_with_its_name_and_settings_never_a_mode_that_acts_without_asking() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("w-with-effort");
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &work, "hello a").await;
    // The child's first message asks the stand-in for its settings ("options?"); the starter's
    // own prompt says it escaped, so its answer is the call's.
    let asking = |args: Value| start_agent(args).replace("options?", "options\\u003f");
    let agent_text = |p: &Value| {
        items(p)
            .iter()
            .filter(|i| i["kind"] == "agent")
            .filter_map(|i| i["text"].as_str())
            .map(str::to_string)
            .collect::<Vec<_>>()
    };

    let r = said(
        &c,
        &a,
        &asking(
            json!({"prompt": "options?", "nickname": "Helper", "model": "opus",
            "effort": "high", "mode": "plan", "wait": true}),
        ),
    )
    .await;
    let helper = started(&r);
    let p = page_until(&c, &helper, |p| !agent_text(p).is_empty()).await;
    assert_eq!(p["meta"]["nickname"], "Helper");
    let first = agent_text(&p).remove(0);
    assert!(first.ends_with("[mode=plan model=opus]"), "{first}");
    let effort = p["meta"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["id"] == "effort")
        .map(|o| o["current"].clone());
    assert_eq!(effort, Some(json!("high")), "{}", p["meta"]["options"]);

    let r = said(
        &c,
        &a,
        &asking(json!({"prompt": "options?", "mode": "bypassPermissions", "wait": true})),
    )
    .await;
    let other = started(&r);
    let p = page_until(&c, &other, |p| !agent_text(p).is_empty()).await;
    let first = agent_text(&p).remove(0);
    assert!(first.ends_with("[mode=default model=default]"), "{first}");
    let said_so = items(&p)
        .iter()
        .any(|i| i["kind"] == "notice" && i["code"] == "setting_auto_mode");
    assert!(said_so, "{p}");

    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "x", "nickname": "Helper"})),
    )
    .await;
    assert!(refused(&r, "nickname_taken"), "{r}");
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 3, "nothing made: {rows}");
    stop(c, &root).await;
}

/// Settings' "Ajanlar ajan başlatabilsin" off (`reach.set {mayStart: false}`, the proven window
/// only): an agent's start_agent is refused `team_start_off`, and nothing starts;
/// on again, it starts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_agent_starts_an_agent_while_the_user_has_it_off() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("w");
    let mut first = opts(&root);
    let key = window::key_for(&mut first);
    let c = HubClient::connect(first).await.unwrap();
    let a = start(&c, &work, "hello a").await;
    let app = HubClient::connect(window::window(opts(&root), &key))
        .await
        .unwrap();
    // Only the app turns it off: this connection is not the app.
    assert!(
        c.call_raw("reach.set", json!({"mayStart": false}))
            .await
            .is_err()
    );
    app.call_raw("reach.set", json!({"mayStart": false}))
        .await
        .unwrap();
    let open = || async {
        c.call_raw("chats.list", json!({}))
            .await
            .unwrap()
            .as_array()
            .map_or(0, Vec::len)
    };
    // An agent cannot turn it on again for itself: no connection but the app's may, an agent's
    // own MCP connection neither, and it stays off.
    for role in [
        faustian_proto::Role::Mcp,
        faustian_proto::Role::Client,
        faustian_proto::Role::Cli,
        faustian_proto::Role::Ui,
    ] {
        let mut o = opts(&root);
        o.link.role = role;
        let agent = HubClient::connect(o).await.unwrap();
        let r = agent.call_raw("reach.set", json!({"mayStart": true})).await;
        match r {
            Err(faustian_link::LinkError::Hub {
                detail: Some(d), ..
            }) => assert_eq!(d["code"], "proven_window_only", "{role:?}"),
            other => panic!("{role:?} turned it on: {other:?}"),
        }
        let now = agent.call_raw("reach.get", json!({})).await.unwrap();
        assert_eq!(now["mayStart"], false, "{role:?}");
        agent.close().await;
    }
    let before = open().await;
    let r = said(&c, &a, &start_agent(json!({"prompt": "hello child"}))).await;
    assert!(refused(&r, "team_start_off"), "{r}");
    // It says why, where the user turns it on, and what the agent does meanwhile.
    assert!(
        r.contains("(Settings › Agents and accounts). Do the work in this chat, or ask the user to turn it on."),
        "{r}"
    );
    assert_eq!(open().await, before, "nothing started");

    app.call_raw("reach.set", json!({"mayStart": true}))
        .await
        .unwrap();
    let r = said(&c, &a, &start_agent(json!({"prompt": "hello again"}))).await;
    started(&r);
    app.close().await;
    stop(c, &root).await;
}

/// A team agent is told, with the code and the limit, when its start would be one more of an
/// account's agents at work than `accounts.parallelPerAccount` allows (the starter, in its
/// turn, is one of them); another account of its group is not held by it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_agent_is_told_when_an_account_has_as_many_agents_at_work_as_it_may() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("w");
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &work, "hello a").await;
    std::fs::create_dir_all(root.path().join("accounts").join("claude-home")).unwrap();
    c.call_raw(
        "test.limit",
        json!({"key": "accounts.parallelPerAccount", "value": 1}),
    )
    .await
    .unwrap();

    let r = said(&c, &a, &start_agent(json!({"prompt": "x"}))).await;
    assert!(refused(&r, "account_parallel_full"), "{r}");
    assert!(
        r.contains(
            "claude has as many agents at work as its limit allows (1, \
                    accounts.parallelPerAccount)"
        ),
        "the account and its limit: {r}"
    );
    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "hello home", "account": "claude-home"})),
    )
    .await;
    assert_eq!(
        meta(&c, &started(&r)).await["account"],
        json!("claude-home")
    );
    stop(c, &root).await;
}

/// `start_agent` takes what v2's took: the account and the folder named (each refused in v2's
/// words when it is not), and the first message only when there is one: without it (or with an
/// empty one) the chat starts and waits, its agent told nothing; one of spaces only goes, as
/// v2's did.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_start_names_its_account_and_folder_and_may_leave_out_its_first_message() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("w");
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let a = start(&c, &work, "hello a").await;

    for (args, why) in [
        (
            json!({"folder": ".", "prompt": "x"}),
            "agent.start: account is required",
        ),
        (
            json!({"account": "claude", "prompt": "x"}),
            "agent.start: folder is required",
        ),
    ] {
        let r = said(&c, &a, &format!("team-call start_agent {args}")).await;
        assert!(
            r.contains(&format!("[team start_agent refused: team_bad_args: {why}]")),
            "{args}: {r}"
        );
    }

    let r = said(
        &c,
        &a,
        &format!(
            "team-call start_agent {}",
            json!({"account": "claude", "folder": ".", "nickname": "Quiet"})
        ),
    )
    .await;
    let child = started(&r);
    assert!(r.contains("\"nickname\":\"Quiet\""), "{r}");
    assert!(!r.contains("messageId"), "no message went: {r}");
    let p = page_until(&c, &child, |p| p["meta"]["state"] == "idle").await;
    assert!(
        !items(&p)
            .iter()
            .any(|i| matches!(i["kind"].as_str(), Some("user" | "agent"))),
        "nothing said in it: {p}"
    );
    let r = said(
        &c,
        &a,
        &format!(
            "team-call start_agent {}",
            json!({"account": "claude", "folder": ".", "prompt": ""})
        ),
    )
    .await;
    assert!(!r.contains("messageId"), "an empty one is none: {r}");

    // Spaces only: a first message, sent (v2: `if (m.prompt)`).
    let r = said(
        &c,
        &a,
        &format!(
            "team-call start_agent {}",
            json!({"account": "claude", "folder": ".", "prompt": "   "})
        ),
    )
    .await;
    let spaced = started(&r);
    assert!(r.contains("messageId"), "{r}");
    let p = page_until(&c, &spaced, |p| {
        p["meta"]["state"] == "idle" && items(p).iter().any(|i| i["kind"] == "agent")
    })
    .await;
    assert!(
        items(&p).iter().any(|i| i["kind"] == "agent"),
        "its agent answered it: {p}"
    );
    stop(c, &root).await;
}

/// A start without a first message is no message: it does not count in the rate of messages a
/// chat sends (v2 charged a start's first message only), so that many messages still go after
/// it. A start with one counts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_start_without_a_first_message_is_not_counted_as_a_message() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("w");
    let c = HubClient::connect(window::proven(opts(&root)))
        .await
        .unwrap();
    caps_for_all(&c).await;
    let a = start(&c, &work, "hello a").await;
    let r = said(
        &c,
        &a,
        &format!(
            "team-call start_agent {}",
            json!({"account": "claude", "folder": "."})
        ),
    )
    .await;
    let child = started(&r);
    let send = |n: usize| {
        format!(
            "team-call send_message {}",
            json!({"chat": child, "text": format!("job {n}")})
        )
    };
    for n in 0..faustiand::team::limits::RATE {
        let r = said(&c, &a, &send(n)).await;
        assert!(r.contains("[team send_message: "), "message {n}: {r}");
    }
    let r = said(&c, &a, &send(99)).await;
    assert!(
        r.contains("[team send_message refused: team_rate"),
        "past the rate: {r}"
    );
    stop(c, &root).await;
}

/// An agent started on the starter's work (in its folder) counts in the same-work start guard
/// (plan/18 `agents.sameWorkStarts`, v2's `SAME_WORK_STARTS`), not in the chain or the rate:
/// past it in an hour the start is refused as a loop, until the user writes to the chat.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn starts_on_the_starters_work_are_held_past_the_hourly_guard() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("w");
    let c = HubClient::connect(opts(&root)).await.unwrap();
    c.call_raw(
        "limits.set",
        json!({"key": "agents.sameWorkStarts", "value": 1}),
    )
    .await
    .unwrap();
    let a = start(&c, &work, "hello a").await;
    let go = format!(
        "team-repeat 2 start_agent {}",
        json!({"account": "claude", "folder": "."})
    );
    let r = said(&c, &a, &go).await;
    assert_eq!(r.matches("[team start_agent: ").count(), 1, "{r}");
    assert!(
        r.contains("[team start_agent refused: team_same_work_starts: "),
        "{r}"
    );
    // The user writes to it: one more goes.
    let r = said(
        &c,
        &a,
        &format!(
            "team-call start_agent {}",
            json!({"account": "claude", "folder": "."})
        ),
    )
    .await;
    assert!(r.contains("[team start_agent: "), "{r}");
    stop(c, &root).await;
}

/// A start past the deepest chain (2) with plan/18's `agents.nestedStart` "ask" (its default)
/// is no silent refusal: a card in the caller's chat asks the user (v2's `mcpMoreNested`), and
/// the start waits for it. Denied, it is refused `team_depth`; allowed, it goes, and the chat's
/// agent is not asked again (v2 asked once for the chat).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_past_the_deepest_chain_is_let_on_by_the_users_card() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(window::proven(opts(&root)))
        .await
        .unwrap();
    let a = start(&c, &dir.path().join("w"), "hello a").await;
    let r = said(&c, &a, &start_agent(json!({"prompt": "hello child"}))).await;
    let child = started(&r);
    let r = said(
        &c,
        &child,
        &start_agent(json!({"prompt": "hello grandchild"})),
    )
    .await;
    let grandchild = started(&r);

    // The grandchild's start waits on a card in its own chat.
    let card = |p: &Value| {
        items(p)
            .iter()
            .rfind(|i| i["kind"] == "permission" && i["state"] == "open")
            .cloned()
    };
    let ask_once = |answer: &'static str| {
        let (c, grandchild) = (&c, grandchild.clone());
        async move {
            let page = page_until(c, &grandchild, |p| card(p).is_some()).await;
            let it = card(&page).unwrap();
            assert_eq!(it["code"], json!("more_items"), "{it}");
            assert_eq!(
                it["args"],
                json!({"what": "nested", "count": 3, "most": 2, "fromName": "Chat 3"}),
                "{it}"
            );
            assert_eq!(page["meta"]["state"], json!("permission"));
            c.call_raw(
                "permission.answer",
                json!({"chat": grandchild, "item": it["id"], "option": answer}),
            )
            .await
            .unwrap();
        }
    };
    let deeper = |prompt: &str| {
        c.call_raw(
            "chat.send",
            json!({"chat": grandchild, "text": start_agent(json!({"prompt": prompt}))}),
        )
    };
    let denied = format!("echo: {}", start_agent(json!({"prompt": "not yet"})));
    deeper("not yet").await.unwrap();
    ask_once("reject").await;
    let r = answered(&c, &grandchild, &denied).await;
    assert!(refused(&r, "team_depth"), "{r}");
    assert!(r.contains("the user did not allow more"), "{r}");

    deeper("hello great-grandchild").await.unwrap();
    ask_once("allow").await;
    let r = answered(
        &c,
        &grandchild,
        &format!(
            "echo: {}",
            start_agent(json!({"prompt": "hello great-grandchild"}))
        ),
    )
    .await;
    let great = started(&r);
    assert_eq!(
        meta(&c, &great).await["startedBy"]["chat"],
        json!(grandchild)
    );

    // Once let on, the chat is not asked again.
    let r = said(
        &c,
        &grandchild,
        &start_agent(json!({"prompt": "hello again"})),
    )
    .await;
    started(&r);
    let page = page_until(&c, &grandchild, |_| true).await;
    let cards = items(&page)
        .iter()
        .filter(|i| i["kind"] == "permission")
        .count();
    assert_eq!(cards, 2, "one card each time the user was asked");
    stop(c, &root).await;
}

/// plan/18's `agents.groupRunning` (v2's `GROUP_RUNNING`, 12): while that many agents are at
/// work on the work a start goes into (the folder's tree here), the start is refused
/// `team_group_running`, from any of its chats; into another work it goes, and into this one
/// again once one is done.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn starts_into_a_work_with_as_many_agents_at_work_as_the_registry_lets_are_refused() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    c.call_raw(
        "limits.set",
        json!({"key": "agents.groupRunning", "value": 2}),
    )
    .await
    .unwrap();
    let a = start(&c, &dir.path().join("w"), "hello a").await;
    let other = dir.path().join("other");
    start(&c, &other, "hello other").await;

    // One agent at work in w (a child whose turn never ends; the cue as a JSON escape, so
    // that a's own prompt does not hang a), and a itself in its turn: two.
    let r = said(
        &c,
        &a,
        r#"team-call start_agent {"account":"claude","folder":".","prompt":"hang\u002dturn"}"#,
    )
    .await;
    let busy = started(&r);
    page_until(&c, &busy, |p| p["meta"]["state"] == "running").await;
    let r = said(&c, &a, &start_agent(json!({"prompt": "one more"}))).await;
    assert!(refused(&r, "team_group_running: 2 agents"), "{r}");

    // From another chat of the same work too (its own turn and the busy child: two).
    let w2 = start(&c, &dir.path().join("w"), "hello w2").await;
    let r = said(&c, &w2, &start_agent(json!({"prompt": "from w2"}))).await;
    assert!(refused(&r, "team_group_running: 2 agents"), "{r}");

    // Once the busy one is done, starts go again.
    c.call_raw("chat.stop", json!({"chat": busy}))
        .await
        .unwrap();
    page_until(&c, &busy, |p| p["meta"]["state"] == "idle").await;
    let r = said(&c, &w2, &start_agent(json!({"prompt": "now"}))).await;
    started(&r);

    // Another work has room.
    let r = said(
        &c,
        &a,
        &start_agent(json!({"prompt": "hello there", "folder": other.to_string_lossy()})),
    )
    .await;
    started(&r);
    stop(c, &root).await;
}
