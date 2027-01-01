//! An agent makes a work-item project (`create_project`, v2's `createForAgent`): only while the
//! user lets agents make projects (`mayCreateProjects`, off until the app turns it on; the CLI
//! never does; till then its tools/list does not list the tool), and only in its own folder, one inside it, or the folder of an open chat it may
//! reach (`crate::reach`; not that of one it may not, nor of a closed one), as `start_agent`'s
//! rule has it; never the home itself, Faustian's own data, or a folder that is not there. What
//! it makes names it as v2 names it: `createdBy` in `project.json` and on the goal, the agent
//! and its chat in the goal's log. The app hears of it (`projects.created`, v2's `projectByAgent`);
//! no agent does, and a project the user makes says nothing.
mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, LinkError, StreamItem, Subscription};
use faustian_proto::Role;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fp")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root, home: &Path, role: Role) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
            .env("HOME", home)
            .env("USERPROFILE", home),
    );
    o.link.role = role;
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

/// The chat's latest agent text starting with `start`, once the chat is idle.
async fn answered(c: &HubClient, chat: &str, start: &str) -> String {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
                .await
                .unwrap();
            let found = p["items"].as_array().unwrap().iter().rev().find_map(|i| {
                i["text"]
                    .as_str()
                    .filter(|t| i["kind"] == "agent" && t.starts_with(start))
                    .map(str::to_string)
            });
            if let (true, Some(text)) = (p["meta"]["state"] == "idle", found) {
                return text;
            }
            last = p;
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("not in time; the page: {last}"))
}

/// A new team chat in `folder` with `prompt`: its key and nickname.
async fn start(c: &HubClient, folder: &Path, prompt: &str) -> (String, String) {
    start_on(c, folder, prompt, true).await
}

/// A new chat in `folder` with `prompt`, on the team or not: its key and nickname.
async fn start_on(c: &HubClient, folder: &Path, prompt: &str, team: bool) -> (String, String) {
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
    (chat, r["nickname"].as_str().unwrap().to_string())
}

/// The agent of `chat` calls `create_project` with `args`: what its echo says of it.
async fn create(c: &HubClient, chat: &str, args: Value) -> String {
    let text = format!("team-call create_project {args}");
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
    answered(c, chat, &format!("echo: {text}")).await
}

/// The tools the agent of `chat` lists when it is sent `cue` (one with "team-tools" in it).
async fn tools(c: &HubClient, chat: &str, cue: &str) -> String {
    c.call_raw("chat.send", json!({"chat": chat, "text": cue}))
        .await
        .unwrap();
    answered(c, chat, &format!("echo: {cue} [tools ")).await
}

/// The project the echo carries.
fn made(echo: &str) -> Value {
    let key = "[team create_project: ";
    let at = echo
        .find(key)
        .unwrap_or_else(|| panic!("no project made: {echo}"));
    serde_json::Deserializer::from_str(&echo[at + key.len()..])
        .into_iter::<Value>()
        .next()
        .unwrap()
        .unwrap()
}

fn refused(echo: &str, code: &str) -> bool {
    echo.contains(&format!("[team create_project refused: {code}: "))
}

/// The events on `events` up to the next `reach.changed` (the mark the test sets), as (name,
/// fields).
async fn events_up_to_mark(events: &mut EventStream) -> Vec<(String, Value)> {
    let mut seen = Vec::new();
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on") {
                if ev.event == "reach.changed" {
                    return;
                }
                seen.push((ev.event.clone(), Value::Object(ev.data.clone())));
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no mark in time; seen: {seen:?}"));
    seen
}

/// Every events subscriber gets a `reach.changed`: whether agents may start agents is turned
/// over and back, so nothing else changes.
async fn mark(app: &HubClient) {
    let start = app.call_raw("reach.get", json!({})).await.unwrap()["mayStart"].clone();
    let other = !start.as_bool().unwrap();
    for v in [json!(other), start] {
        app.call_raw("reach.set", json!({"mayStart": v}))
            .await
            .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_makes_a_project_only_where_and_when_the_user_lets_it() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let home = base.join("home");
    let proj = home.join("work/proj");
    for d in ["work/proj/sub", "other", "known", "apart"] {
        std::fs::create_dir_all(home.join(d)).unwrap();
    }
    let root = Root::from_flag(base.join("data"));
    let app = HubClient::connect(window::proven(opts(&root, &home, Role::Ui)))
        .await
        .unwrap();
    let (a, nickname) = start(&app, &proj, "hello").await;
    // The folder of a chat it may reach (on its team): a known project. One off the team, which
    // the user lets agents reach only when asked, is not.
    start(&app, &home.join("known"), "hello known").await;
    start_on(&app, &home.join("apart"), "hello apart", false).await;
    let proj_text = proj.to_string_lossy().into_owned();

    // Off until the user turns it on: nothing is made.
    assert_eq!(
        app.call_raw("reach.get", json!({})).await.unwrap()["mayCreateProjects"],
        false
    );
    // Nor is the tool listed (v2's server: an op's `agentsIf` the user has not turned on).
    let listed = tools(&app, &a, "team-tools off").await;
    assert!(listed.contains("list_projects"), "{listed}");
    assert!(!listed.contains("create_project"), "{listed}");
    let echo = create(&app, &a, json!({"folder": proj_text, "title": "Shop"})).await;
    assert!(refused(&echo, "project_create_off"), "{echo}");
    assert!(
        echo.contains("agents may not create projects (faustian.projects.agentsMayCreate is off)"),
        "v2's words: {echo}"
    );
    assert!(!proj.join(".faustian").exists(), "nothing made");

    // Only the app turns it on: the CLI, and a window that did not start the hub, are refused,
    // and it stays off.
    for role in [Role::Cli, Role::Ui] {
        let other = HubClient::connect(opts(&root, &home, role)).await.unwrap();
        match other
            .call_raw("reach.set", json!({"mayCreateProjects": true}))
            .await
        {
            Err(LinkError::Hub { detail, .. }) => {
                assert_eq!(detail.unwrap()["code"], "proven_window_only", "{role:?}");
            }
            other => panic!("{role:?} let agents make projects: {other:?}"),
        }
        other.close().await;
    }
    let echo = create(&app, &a, json!({"folder": proj_text, "title": "Shop"})).await;
    assert!(refused(&echo, "project_create_off"), "{echo}");
    let on = app
        .call_raw("reach.set", json!({"mayCreateProjects": true}))
        .await
        .unwrap();
    assert_eq!(on["mayCreateProjects"], true);
    let listed = tools(&app, &a, "team-tools on").await;
    assert!(
        listed.contains(",create_project,"),
        "listed once on: {listed}"
    );
    let kept: Value =
        serde_json::from_slice(&std::fs::read(base.join("data/reach.json")).unwrap()).unwrap();
    assert_eq!(kept["mayCreateProjects"], true, "kept in reach.json");
    // Subscribed to every event: the app, and an agent's own connection (faustian-mcp's).
    let kinds = || Subscription::events(serde_json::Map::new());
    let (_, mut app_events) = app.subscribe(kinds()).await.unwrap();
    let agent_side = HubClient::connect(opts(&root, &home, Role::Mcp))
        .await
        .unwrap();
    let (_, mut agent_events) = agent_side.subscribe(kinds()).await.unwrap();

    // In its own folder: made, and named as its maker.
    let echo = create(
        &app,
        &a,
        json!({"folder": proj_text, "title": "Shop", "goal": "Sell shoes."}),
    )
    .await;
    let snap = made(&echo);
    assert_eq!(snap["title"], "Shop");
    assert_eq!(snap["personal"], false);
    let goal = snap["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == snap["rootId"])
        .unwrap();
    assert_eq!(goal["createdBy"], json!(nickname));
    assert_eq!(goal["description"], "Sell shoes.");
    let dir_made = proj.join(".faustian/project");
    let config: Value =
        serde_json::from_slice(&std::fs::read(dir_made.join("project.json")).unwrap()).unwrap();
    assert_eq!(
        config["createdBy"],
        json!({"agent": nickname, "chat": a}),
        "project.json names the agent and its chat"
    );
    let keys: Vec<&str> = config
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys.last(), Some(&"createdBy"), "after v2's keys");
    // The app hears of it (v2's projectByAgent), once; a project the user makes says nothing;
    // the agent's side hears of neither.
    let mine = home.join("mine");
    std::fs::create_dir_all(&mine).unwrap();
    app.call_raw(
        "project.create",
        json!({"folder": mine.to_string_lossy(), "title": "Mine"}),
    )
    .await
    .unwrap();
    mark(&app).await;
    let created = |seen: &[(String, Value)]| -> Vec<Value> {
        seen.iter()
            .filter(|(e, _)| e == "projects.created")
            .map(|(_, d)| d.clone())
            .collect()
    };
    let to_app = created(&events_up_to_mark(&mut app_events).await);
    assert_eq!(
        to_app,
        vec![json!({"project": snap["id"], "title": "Shop",
            "folder": faustiand::places::plain(proj.clone()).to_string_lossy(),
            "personal": false, "by": {"chat": a, "nickname": nickname}})],
        "one, the agent's"
    );
    let to_agent = events_up_to_mark(&mut agent_events).await;
    assert_eq!(created(&to_agent), Vec::<Value>::new(), "{to_agent:?}");
    drop(app_events);
    drop(agent_events);
    agent_side.close().await;
    let root_id = snap["rootId"].as_str().unwrap();
    let log = std::fs::read_to_string(dir_made.join(format!("items/{root_id}.log.jsonl"))).unwrap();
    let line: Value = serde_json::from_str(log.lines().next().unwrap()).unwrap();
    assert_eq!(
        (&line["by"], &line["kind"], &line["chat"]),
        (
            &json!(format!("agent {nickname}")),
            &json!("created"),
            &json!(a)
        )
    );

    // Inside its folder, and in a known project: made too.
    for folder in [proj.join("sub"), home.join("known")] {
        let echo = create(
            &app,
            &a,
            json!({"folder": folder.to_string_lossy(), "title": "More"}),
        )
        .await;
        assert_eq!(made(&echo)["title"], "More", "{folder:?}: {echo}");
    }

    // Elsewhere: refused, in v2's words, and nothing made.
    let other = home.join("other");
    let echo = create(
        &app,
        &a,
        json!({"folder": other.to_string_lossy(), "title": "No"}),
    )
    .await;
    assert!(refused(&echo, "project_create_outside"), "{echo}");
    assert!(
        echo.contains(&format!(
            "not allowed: an agent creates a project only in its own folder ({proj_text}) or a folder inside it, or in a folder open in Faustian (list_projects)"
        )),
        "{echo}"
    );
    assert!(!other.join(".faustian").exists());
    let apart = home.join("apart");
    let echo = create(
        &app,
        &a,
        json!({"folder": apart.to_string_lossy(), "title": "No"}),
    )
    .await;
    assert!(refused(&echo, "project_create_outside"), "{echo}");
    assert!(!apart.join(".faustian").exists(), "a chat it may not reach");
    // Named another way, it is the same folder: a link inside its own folder, a way through
    // `..`, the home as `~`, a relative path (from the hub's own folder, as v2's `path.resolve`
    // takes it from its own; the hub started here, so it shares this test's). Each is followed
    // to where it is, and refused there.
    #[cfg(unix)]
    std::os::unix::fs::symlink(&apart, proj.join("to-apart")).unwrap();
    let here = std::env::current_dir().unwrap();
    let mut relative = std::path::PathBuf::new();
    let names = |p: &Path| {
        p.components()
            .filter(|c| matches!(c, std::path::Component::Normal(_)))
            .map(|c| c.as_os_str().to_owned())
            .collect::<Vec<_>>()
    };
    for _ in names(&here) {
        relative.push("..");
    }
    for part in names(&apart) {
        relative.push(part);
    }
    assert!(relative.is_relative(), "{}", relative.display());
    let mut other_names = vec![
        proj.join("sub/../../../apart")
            .to_string_lossy()
            .into_owned(),
        "~/apart".to_string(),
    ];
    // On Windows a relative path stays on the hub's drive: the runner's work is on D:, its
    // temporary folders on C:, where no relative path from D: goes.
    let drive = |p: &Path| {
        let first = p
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase());
        first.map(|d| d.trim_start_matches(r"\\?\").to_string())
    };
    if drive(&here) == drive(&apart) {
        other_names.push(relative.to_string_lossy().into_owned());
    }
    if cfg!(unix) {
        other_names.push(proj.join("to-apart").to_string_lossy().into_owned());
    }
    for name in other_names {
        let echo = create(&app, &a, json!({"folder": name, "title": "No"})).await;
        assert!(refused(&echo, "project_create_outside"), "{name}: {echo}");
        assert!(!apart.join(".faustian").exists(), "{name}");
    }
    // A chat of its team, closed: its folder is no longer open in Faustian.
    let gone = home.join("gone");
    let (g, _) = start(&app, &gone, "hello gone").await;
    app.call_raw("chat.close", json!({"chat": g}))
        .await
        .unwrap();
    let echo = create(
        &app,
        &a,
        json!({"folder": gone.to_string_lossy(), "title": "No"}),
    )
    .await;
    assert!(refused(&echo, "project_create_outside"), "{echo}");
    assert!(!gone.join(".faustian").exists(), "a closed chat's folder");
    let echo = create(&app, &a, json!({"folder": "~", "title": "No"})).await;
    assert!(refused(&echo, "project_create_home"), "{echo}");
    let echo = create(
        &app,
        &a,
        json!({"folder": base.join("data").to_string_lossy(), "title": "No"}),
    )
    .await;
    assert!(refused(&echo, "project_create_data"), "{echo}");
    // start_agent's rule, the same one: the home's `.faustian*` folders are Faustian's too, even
    // where a chat of its team works; a worktree the hub made for a chat is a work folder.
    let dot = home.join(".faustian-preview/notes");
    start(&app, &dot, "hello dot").await;
    let echo = create(
        &app,
        &a,
        json!({"folder": dot.to_string_lossy(), "title": "No"}),
    )
    .await;
    assert!(refused(&echo, "project_create_data"), "{echo}");
    assert!(!dot.join(".faustian").exists());
    let tree = base.join("data/worktrees/w-1");
    let (t, _) = start(&app, &tree, "hello tree").await;
    let echo = create(
        &app,
        &t,
        json!({"folder": tree.to_string_lossy(), "title": "In its worktree"}),
    )
    .await;
    assert_eq!(made(&echo)["title"], "In its worktree", "{echo}");
    let echo = create(
        &app,
        &a,
        json!({"folder": proj.join("nope").to_string_lossy(), "title": "No"}),
    )
    .await;
    assert!(refused(&echo, "project_create_refused"), "{echo}");
    assert!(
        echo.contains("an agent cannot create folders for a project, so pick one that exists"),
        "{echo}"
    );

    // A project the user took off the list (`project.forget`): only the user brings it back, so
    // an agent making one in its folder is refused, in v2's words, and it stays off the list
    // (v2's shell-leftovers test).
    let shop = snap["id"].as_str().unwrap().to_string();
    app.call_raw("project.forget", json!({"project": shop}))
        .await
        .unwrap();
    let echo = create(
        &app,
        &a,
        json!({"folder": proj_text, "title": "Shop again"}),
    )
    .await;
    assert!(refused(&echo, "project_create_removed"), "{echo}");
    assert!(
        echo.contains(
            "this folder has a project the user removed from the list; only the user brings it back"
        ),
        "{echo}"
    );
    let list = app
        .call_raw("project.list", json!({"folders": [proj_text]}))
        .await
        .unwrap();
    assert!(
        !list.to_string().contains(&shop),
        "still off the list: {list}"
    );

    // Off again: refused again.
    app.call_raw("reach.set", json!({"mayCreateProjects": false}))
        .await
        .unwrap();
    let echo = create(
        &app,
        &a,
        json!({"folder": other.to_string_lossy(), "title": "No"}),
    )
    .await;
    assert!(refused(&echo, "project_create_off"), "{echo}");
    stop(app, &root).await;
}
