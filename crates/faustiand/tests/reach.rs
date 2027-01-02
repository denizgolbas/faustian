//! The user's reach setting (`reach.get`, `reach.set`; [`faustiand::reach`]): whom an agent may
//! reach outside its work. Only the proven window (plan/19-pencere-kaniti-tr.md §3) changes it;
//! the CLI, a client, an MCP connection or a window that did not start the hub is refused
//! (`proven_window_only`), and no team tool reaches it. It is kept in the data
//! root and is there again after the hub starts again (a file that cannot be read is the default
//! and is left as it is), and the agents' `list_chats` says it.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::LinkError;
use faustian_proto::{ErrorCode, Role};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fr")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root, role: Role) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-app").may_start(true);
    o.link.role = role;
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
            // A card nobody answers here is refused at once.
            .env("FAUSTIAN_REACH_ASK_SECONDS", "1"),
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

/// The refusal's code and its notice's code.
fn refusal(r: Result<Value, LinkError>) -> (Option<ErrorCode>, Value) {
    match r {
        Err(LinkError::Hub { code, detail, .. }) => (
            code,
            detail.map_or(Value::Null, |d| d.get("code").cloned().unwrap_or_default()),
        ),
        other => panic!("not refused: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_app_changes_whom_agents_may_reach_and_it_stays_after_a_restart() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let got = app.call_raw("reach.get", json!({})).await.unwrap();
    assert_eq!(
        got,
        json!({"reach": "ask", "always": [], "chats": [], "mayStart": true,
            "mayCreateProjects": false}),
        "the default asks the user, agents may start agents, and none makes a project"
    );

    // A window that did not start the hub is not the app either (plan/19-pencere-kaniti-tr.md
    // §3): `Role::Ui` here has no window key.
    for role in [Role::Cli, Role::Client, Role::Mcp, Role::Ui] {
        let c = HubClient::connect(opts(&root, role)).await.unwrap();
        for args in [
            json!({"reach": "all"}),
            json!({"mayStart": false}),
            json!({"mayCreateProjects": true}),
        ] {
            let r = c.call_raw("reach.set", args.clone()).await;
            assert_eq!(
                refusal(r),
                (Some(ErrorCode::Refused), json!("proven_window_only")),
                "{role:?} {args}"
            );
        }
        // Reading it is not changing it.
        let got = c.call_raw("reach.get", json!({})).await.unwrap();
        assert_eq!(got["reach"], "ask", "{role:?}");
        c.close().await;
    }
    assert!(!root.path().join("reach.json").exists());

    let r = app
        .call_raw("reach.set", json!({"reach": "everything"}))
        .await;
    assert_eq!(refusal(r).0, Some(ErrorCode::BadArgs));
    for bad in [
        json!({}),
        json!({"mayStart": "no"}),
        json!({"mayCreateProjects": "yes"}),
    ] {
        let r = app.call_raw("reach.set", bad.clone()).await;
        assert_eq!(refusal(r).0, Some(ErrorCode::BadArgs), "{bad}");
    }
    let set = app
        .call_raw("reach.set", json!({"reach": "linked"}))
        .await
        .unwrap();
    assert_eq!(
        set,
        json!({"reach": "linked", "always": [], "mayStart": true, "mayCreateProjects": false})
    );
    // Agents starting agents, on its own: the reach setting stays.
    let set = app
        .call_raw("reach.set", json!({"mayStart": false}))
        .await
        .unwrap();
    assert_eq!(
        set,
        json!({"reach": "linked", "always": [], "mayStart": false, "mayCreateProjects": false})
    );
    // Agents making projects, on its own: the rest stays.
    let set = app
        .call_raw("reach.set", json!({"mayCreateProjects": true}))
        .await
        .unwrap();
    assert_eq!(
        set,
        json!({"reach": "linked", "always": [], "mayStart": false, "mayCreateProjects": true})
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(root.path().join("reach.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "the file is the user's only");
    }
    stop(app, &root).await;

    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let got = app.call_raw("reach.get", json!({})).await.unwrap();
    assert_eq!(
        got,
        json!({"reach": "linked", "always": [], "chats": [], "mayStart": false,
            "mayCreateProjects": true}),
        "kept when the hub starts again"
    );
    stop(app, &root).await;

    // A file that cannot be read is the default with no agent starting agents nor making a
    // project, and is not written over.
    std::fs::write(root.path().join("reach.json"), "{broken").unwrap();
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let got = app.call_raw("reach.get", json!({})).await.unwrap();
    assert_eq!(
        (&got["reach"], &got["mayStart"], &got["mayCreateProjects"]),
        (&json!("ask"), &json!(false), &json!(false))
    );
    let r = app.call_raw("reach.set", json!({"reach": "all"})).await;
    assert_eq!(
        refusal(r),
        (Some(ErrorCode::Failed), json!("reach_file_unreadable"))
    );
    assert_eq!(
        std::fs::read_to_string(root.path().join("reach.json")).unwrap(),
        "{broken"
    );
    stop(app, &root).await;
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

/// The chat's latest agent text starting with `start`, once the chat is idle.
async fn answered(c: &HubClient, chat: &str, start: &str) -> String {
    let is =
        |i: &Value| i["kind"] == "agent" && i["text"].as_str().unwrap_or("").starts_with(start);
    let p = page_until(c, chat, |p| {
        p["meta"]["state"] == "idle" && p["items"].as_array().unwrap().iter().any(is)
    })
    .await;
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|i| is(i))
        .unwrap()["text"]
        .as_str()
        .unwrap()
        .to_string()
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

/// The agent of `chat` lists the chats; whether it may reach `to` (`canMessage`).
async fn can_message(c: &HubClient, chat: &str, to: &str) -> Value {
    c.call_raw(
        "chat.send",
        json!({"chat": chat, "text": "team-call list_chats {}"}),
    )
    .await
    .unwrap();
    let echo = answered(c, chat, "echo: team-call list_chats").await;
    let at = echo.find("[team list_chats: ").expect("a list") + "[team list_chats: ".len();
    let listed: Value = serde_json::Deserializer::from_str(&echo[at..])
        .into_iter::<Value>()
        .next()
        .unwrap()
        .unwrap();
    listed["chats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["chat"] == json!(to))
        .unwrap_or_else(|| panic!("no {to}: {listed}"))["canMessage"]
        .clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_may_reach_a_chat_outside_its_work_as_the_users_setting_says() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let a = start(&app, &dir.path().join("a"), "hello a", true).await;
    let mate = start(&app, &dir.path().join("m"), "hello m", true).await;
    let far = start(&app, &dir.path().join("o"), "hello o", false).await;
    // A name only finds a chat: by its whole nickname or its last word the rules are the same.
    app.call_raw(
        "chat.rename",
        json!({"chat": far, "nickname": "Uzak Recep"}),
    )
    .await
    .unwrap();
    let tools = {
        app.call_raw("chat.send", json!({"chat": a, "text": "team-tools"}))
            .await
            .unwrap();
        answered(&app, &a, "echo: team-tools").await
    };
    assert!(!tools.contains("reach"), "no tool changes it: {tools}");

    for (setting, far_says) in [
        ("ask", json!("ask")),
        ("linked", json!(false)),
        ("all", json!(true)),
    ] {
        app.call_raw("reach.set", json!({"reach": setting}))
            .await
            .unwrap();
        assert_eq!(can_message(&app, &a, &far).await, far_says, "{setting}");
        assert_eq!(can_message(&app, &a, &mate).await, true, "{setting}");
        // And the ops do as the list says.
        for name in [far.as_str(), "uzak recep", "Recep"] {
            let read = tool(&app, &a, "read_chat", json!({"chat": name})).await;
            match setting {
                // Asked once, unanswered: the same chat is not asked about again for a while.
                "ask" => assert!(
                    read.contains("refused: reach_no_answer: ")
                        || read.contains(&format!(
                            "refused: reach_denied: The user did not let you reach {far} "
                        )),
                    "{name}: {read}"
                ),
                "linked" => assert!(read.contains("refused: reach_refused: "), "{name}: {read}"),
                _ => assert!(read.contains("\"text\":\"hello o\""), "{name}: {read}"),
            }
            if setting != "all" {
                assert!(!read.contains("hello o"), "{name}: {read}");
            }
        }
    }

    // Every chat may reach every other now: a message goes to the chat outside the team, and
    // its agent (outside the team too) answers it.
    let sent = tool(
        &app,
        &a,
        "send_message",
        json!({"chat": far, "text": "from a", "wait": true}),
    )
    .await;
    assert!(
        sent.contains("\"status\":\"answered\"") && sent.contains("another agent in Faustian"),
        "{sent}"
    );
    // What an agent outside the team starts is outside it too: it does not bring itself onto
    // the team's work that way.
    let started = tool(
        &app,
        &far,
        "start_agent",
        json!({"account": "claude", "folder": ".", "prompt": "child words"}),
    )
    .await;
    let at = started.find("\"chat\":\"").expect("a chat") + 8;
    let child = &started[at..at + started[at..].find('"').unwrap()];
    let page = app
        .call_raw("chat.page", json!({"chat": child, "tail": 1}))
        .await
        .unwrap();
    assert!(page["meta"].get("team").is_none(), "{page}");
    app.call_raw("reach.set", json!({"reach": "linked"}))
        .await
        .unwrap();
    assert_eq!(can_message(&app, child, &a).await, false);
    assert_eq!(can_message(&app, child, &far).await, true, "started by it");
    stop(app, &root).await;
}

/// The agent of `chat` calls `tool` with `args`; its echo.
async fn tool(c: &HubClient, chat: &str, tool: &str, args: Value) -> String {
    let text = format!("team-call {tool} {args}");
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
    answered(c, chat, &format!("echo: {text}")).await
}

/// A chat's `chats.list` row says whom its agent may write to (`peers`, `{nick, ask}` each: the
/// app's header, "Konuşabilir: N ajan"), as `list_chats`' `canMessage` says it (`true`, or
/// `"ask"`: the user is asked first), in the list's order; none said while there are none. It
/// follows each change: the user's setting, a name, a chat closed. An agent's own `list_chats`
/// never carries it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chats_peers_are_whom_its_agent_may_write_to_and_follow_each_change() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let a = start(&app, &dir.path().join("a"), "hello a", false).await;
    let near = start(&app, &dir.path().join("a").join("in"), "hello near", false).await;
    let far = start(&app, &dir.path().join("o"), "hello o", false).await;
    let rows = || async {
        app.call_raw("chats.list", json!({}))
            .await
            .unwrap()
            .as_array()
            .unwrap()
            .clone()
    };
    let nick = |rows: &[Value], key: &str| {
        rows.iter().find(|r| r["key"] == key).unwrap()["nickname"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let listed = rows().await;
    let (a_name, near_name, far_name) =
        (nick(&listed, &a), nick(&listed, &near), nick(&listed, &far));
    let peers_are = |chat: String, want: Value| async move {
        let mut check = tokio::time::interval(Duration::from_millis(50));
        let mut last = Value::Null;
        let got = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                check.tick().await;
                let rows = rows().await;
                last = rows.iter().find(|r| r["key"] == chat).unwrap()["peers"].clone();
                if last == want {
                    return;
                }
            }
        })
        .await;
        got.unwrap_or_else(|_| panic!("{chat}'s peers are {last}, not {want}"));
    };
    let p = |nick: &str, ask: bool| json!({"nick": nick, "ask": ask});

    // The user is asked about other work (the default): the chat in its folder without asking,
    // the other one after asking; each way.
    peers_are(a.clone(), json!([p(&near_name, false), p(&far_name, true)])).await;
    peers_are(far.clone(), json!([p(&a_name, true), p(&near_name, true)])).await;
    assert_eq!(can_message(&app, &a, &near).await, true);
    assert_eq!(can_message(&app, &a, &far).await, "ask");
    // An agent's own list never says another chat's peers.
    app.call_raw(
        "chat.send",
        json!({"chat": a, "text": "team-call list_chats {}"}),
    )
    .await
    .unwrap();
    let echo = answered(&app, &a, "echo: team-call list_chats").await;
    assert!(
        echo.contains(&far_name) && !echo.contains("peers"),
        "{echo}"
    );

    // Only its own work: the other one is no one's peer.
    app.call_raw("reach.set", json!({"reach": "linked"}))
        .await
        .unwrap();
    peers_are(a.clone(), json!([p(&near_name, false)])).await;
    peers_are(far.clone(), Value::Null).await;
    // Every chat without asking.
    app.call_raw("reach.set", json!({"reach": "all"}))
        .await
        .unwrap();
    peers_are(
        a.clone(),
        json!([p(&near_name, false), p(&far_name, false)]),
    )
    .await;

    // A new name is said, and a closed chat is no one's peer.
    app.call_raw(
        "chat.rename",
        json!({"chat": far, "nickname": "Uzak Recep"}),
    )
    .await
    .unwrap();
    peers_are(
        a.clone(),
        json!([p(&near_name, false), p("Uzak Recep", false)]),
    )
    .await;
    app.call_raw("chat.close", json!({"chat": near}))
        .await
        .unwrap();
    peers_are(a.clone(), json!([p("Uzak Recep", false)])).await;
    stop(app, &root).await;
}

/// Two chats on the same work but not on the team (one folder inside the other) reach each other
/// with no question: a message answered in the call, one waited for later with `wait_reply`, and
/// a stop (v2's mcp-same-work: "send_message with wait: the reply, no question", "wait_reply: no
/// question", "stop: no question").
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn chats_of_one_folder_message_wait_for_and_stop_each_other_without_a_question() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root, Role::Cli)).await.unwrap();
    let work = dir.path().join("w");
    let a = start(&c, &work, "hello a", false).await;
    let b = start(&c, &work.join("sub"), "hello b", false).await;
    assert_eq!(can_message(&c, &a, &b).await, json!(true));

    let r = tool(
        &c,
        &a,
        "send_message",
        json!({"chat": b, "text": "near one", "wait": true}),
    )
    .await;
    assert!(
        r.contains(r#""status":"answered""#) && r.contains("near one"),
        "{r}"
    );

    // b busy: the message waits its turn, and a waits for its answer in a later call.
    c.call_raw("chat.send", json!({"chat": b, "text": "slow 3s"}))
        .await
        .unwrap();
    page_until(&c, &b, |p| p["meta"]["state"] == "running").await;
    let r = tool(
        &c,
        &a,
        "send_message",
        json!({"chat": b, "text": "near two"}),
    )
    .await;
    assert!(r.contains(r#""status":"queued""#), "{r}");
    let id = r
        .split(r#""messageId":""#)
        .nth(1)
        .and_then(|t| t.split('"').next())
        .unwrap_or_else(|| panic!("{r}"))
        .to_string();
    let r = tool(
        &c,
        &a,
        "wait_reply",
        json!({"messageId": id, "timeoutSeconds": 60}),
    )
    .await;
    assert!(
        r.contains(r#""status":"answered""#) && r.contains("near two"),
        "{r}"
    );

    // b busy again: a stops its turn.
    c.call_raw("chat.send", json!({"chat": b, "text": "slow 30s"}))
        .await
        .unwrap();
    page_until(&c, &b, |p| p["meta"]["state"] == "running").await;
    let r = tool(&c, &a, "stop", json!({"chat": b})).await;
    assert!(!r.contains("refused"), "{r}");
    page_until(&c, &b, |p| p["meta"]["state"] == "idle").await;

    // No card in either chat: nobody was asked.
    for chat in [&a, &b] {
        let p = page_until(&c, chat, |_| true).await;
        assert!(
            !p["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["kind"] == "permission"),
            "{chat}: {p}"
        );
    }
    stop(c, &root).await;
}
