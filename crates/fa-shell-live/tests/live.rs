//! End to end, headless: the shell pane (through [`fa_shell_live::run`]) against a real
//! `faustiand` with a stand-in ACP agent. The page side is played by this test, as v2's shell
//! page (through the host's compat script) would: it says `sys.ready`, opens the new agent
//! dialog, starts an agent with a first message, and reads the `shell.state`s the island would
//! get: the chat shows up in the list, shown, and its turn ends there. Then the list's calls on
//! it: renamed and starred (each several times one right after another: the hub keeps the last),
//! closed at work (refused, then with stop), found in the history, opened again, deleted. Then the settings, which follow the hub's reach setting and its MCP servers, and an owner card a terminal opened, answered from the page (98k3ly).
//!
//! One binary, three parts (no harness): run by cargo it is the test; with
//! `FA_SHELL_LIVE_ROLE=hub` (the hub client starts it so) it is the hub, `faustiand::daemon`;
//! started by that hub as the agent (`FAUSTIAN_TEST_ACP`, which clears the environment and sets
//! `CLAUDE_CONFIG_DIR` inside this test's folder) it is the stand-in agent.

use std::io::{BufRead, Write};
use std::time::Duration;

use fa_island_proto::check_host;
use fa_shell_live::{ShellIn, ToWindow, run};
use fa_shell_pane::App;
use faustian_hub_client::{AppHub, HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use s1_bridge::envelope::Envelope;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::timeout;

/// In the test folder's name: tells the stand-in agent from the test.
const MARK: &str = "fashelllive";
const ROLE: &str = "FA_SHELL_LIVE_ROLE";

fn main() {
    if std::env::var(ROLE).as_deref() == Ok("hub") {
        let root = Root::from_env().expect("the client gives the hub its root");
        let opts = faustiand::daemon::Opts {
            idle: Duration::from_secs(30),
        };
        // The window's key, on stdin as the app's starter gives it (`--ui-key-stdin`).
        let ui_key = std::env::args()
            .any(|a| a == faustian_hub_client::start::UI_KEY_STDIN_ARG)
            .then(|| faustiand::daemon::read_ui_key(std::io::stdin()).expect("the window's key"));
        std::process::exit(faustiand::daemon::run_keyed(&root, &opts, ui_key));
    }
    if std::env::var("CLAUDE_CONFIG_DIR").is_ok_and(|d| d.contains(MARK)) {
        agent();
        return;
    }
    // A test runner asks for the list first (`--list`, as cargo-nextest does; `--ignored`
    // for the ignored ones): the one test, named as libtest names it, and nothing is run.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--list") {
        if !args.iter().any(|a| a == "--ignored") {
            println!("a_new_agent_from_the_dialog_shows_up_in_the_list_and_is_shown: test");
        }
        return;
    }
    a_new_agent_from_the_dialog_shows_up_in_the_list_and_is_shown();
    println!("test a_new_agent_from_the_dialog_shows_up_in_the_list_and_is_shown ... ok");
}

fn say(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

/// The stand-in agent: ACP over stdio; a prompt is answered "echo: <text>" in four pieces, but
/// "slow" not at all.
fn agent() {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(m) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let (Some(method), Some(id)) = (m["method"].as_str(), m.get("id").cloned()) else {
            continue;
        };
        let result = match method {
            "initialize" => json!({ "protocolVersion": 1, "agentCapabilities": {} }),
            "session/new" => json!({ "sessionId": "shell-1" }),
            "session/prompt" => {
                let sid = m["params"]["sessionId"].clone();
                let text: String = m["params"]["prompt"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p["text"].as_str())
                    .collect();
                // "slow" is never answered: the turn runs until the chat is closed.
                if text == "slow" {
                    continue;
                }
                let answer: Vec<char> = format!("echo: {text}").chars().collect();
                for piece in answer.chunks(answer.len().div_ceil(4).max(1)) {
                    let s: String = piece.iter().collect();
                    say(
                        &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
                            "sessionId": sid,
                            "update": { "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": s } }
                        }}),
                    );
                }
                json!({ "stopReason": "end_turn" })
            }
            _ => {
                say(
                    &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "no" } }),
                );
                continue;
            }
        };
        say(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    }
}

fn scratch() -> tempfile::TempDir {
    // Short: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix(MARK)
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::Builder::new().prefix(MARK).tempdir().unwrap();
}

/// The next thing for the window; a post is checked as the host's debug check would.
async fn next(rx: &mut mpsc::UnboundedReceiver<ToWindow>) -> ToWindow {
    let to = timeout(Duration::from_secs(60), rx.recv())
        .await
        .expect("the pane answered in time")
        .expect("the pane runs");
    if let ToWindow::Post(env) = &to {
        assert!(check_host(env).is_ok(), "{} {:?}", env.t, check_host(env));
    }
    to
}

/// Waits for a `shell.state` whose data `ok` accepts; that data. What comes before it is
/// given to `seen`.
async fn state_until(
    rx: &mut mpsc::UnboundedReceiver<ToWindow>,
    seen: &mut Vec<ToWindow>,
    ok: impl Fn(&Value) -> bool,
) -> Value {
    loop {
        let to = next(rx).await;
        if let ToWindow::Post(env) = &to
            && env.t == "shell.state"
        {
            let data = env.b.as_ref().unwrap()["data"].clone();
            if ok(&data) {
                return data;
            }
        }
        seen.push(to);
    }
}

/// Waits until the pane said `n` answers to `method` (`App::Called`), none a failure.
async fn answered(rx: &mut mpsc::UnboundedReceiver<ToWindow>, method: &str, n: usize) {
    let mut got = 0;
    while got < n {
        if let ToWindow::App(App::Called {
            method: m, error, ..
        }) = next(rx).await
            && m == method
        {
            assert!(error.is_none(), "{method}: {error:?}");
            got += 1;
        }
    }
}

/// A v2 message from the page (`shell.pageMsg {page: "v2", msg}`) for the agents area.
fn area(msg: Value) -> ShellIn {
    ShellIn::App(Envelope::event(
        "shell.pageMsg",
        Some(json!({"page": "v2", "msg": {"type": "areaMsg", "area": "ajanlar", "msg": msg}})),
    ))
}

/// Stops the test's hub when the test ends before it does (a step that failed): its hub, and
/// the agent it started, would run on after the test, with its folder gone. Dropped before the
/// folder is.
struct StopHub(std::path::PathBuf);

impl Drop for StopHub {
    fn drop(&mut self) {
        let root = Root::from_flag(&self.0);
        let Some(pid) = faustian_hub_life::hub_json::read(&root.hub_json())
            .ok()
            .flatten()
            .map(|j| j.pid)
            .filter(|pid| faustian_hub_life::liveness::pid_alive(*pid))
        else {
            return;
        };
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        rt.block_on(async {
            if let Ok(c) = HubClient::connect(HubOpts::new(root, "fa-shell-live-test")).await {
                let _ = c.call_raw("hub.stop", json!({})).await;
            }
            let mut tick = tokio::time::interval(Duration::from_millis(50));
            let _ = timeout(Duration::from_secs(10), async {
                while faustian_hub_life::liveness::pid_alive(pid) {
                    tick.tick().await;
                }
            })
            .await;
        });
        if faustian_hub_life::liveness::pid_alive(pid) {
            eprintln!("the test's hub {pid} still runs");
        }
    }
}

fn a_new_agent_from_the_dialog_shows_up_in_the_list_and_is_shown() {
    let dir = scratch();
    // The user's home is the test folder (the hub, its agents and the pane read it): the sign-in
    // command says it as $HOME. Set while this harness has one thread.
    // SAFETY: no other thread runs yet, so none reads the environment meanwhile.
    unsafe {
        std::env::set_var(
            if cfg!(windows) { "USERPROFILE" } else { "HOME" },
            dir.path(),
        )
    };
    let home = dir.path().join("h");
    let _stop = StopHub(home.clone());
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let folder = folder.display().to_string();
    let me = std::env::current_exe().unwrap();
    // As the app connects (role `ui`, with the window's key the hub it starts gets): the hub's
    // proven window, the only one that may change the reach setting (plan/19).
    let mut opts = HubOpts::new(Root::from_flag(&home), "fa-shell-live-test").may_start(true);
    let as_app = AppHub::opts_for(Root::from_flag(&home));
    opts.link.role = as_app.link.role;
    opts.link.ui_key = as_app.link.ui_key;
    opts.starter.ui_key = as_app.starter.ui_key;
    opts.starter.program = Some(
        HubProgram::new(&me)
            .own_home()
            .env(ROLE, "hub")
            .env("FAUSTIAN_TEST_ACP", &me),
    );
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async move {
        let app = AppHub::open_with(opts).await.expect("the hub starts");
        let (to_shell, shell_rx) = mpsc::unbounded_channel();
        let (out_tx, mut out_rx) = mpsc::unbounded_channel();
        let pane = tokio::spawn(run(
            app.clone(),
            folder.clone(),
            "/v2/tools/".into(),
            shell_rx,
            out_tx,
        ));
        let mut seen = Vec::new();

        // The page is ready: it is drawn, with no chat yet.
        to_shell.send(ShellIn::Ready).unwrap();
        let s = state_until(&mut out_rx, &mut seen, |_| true).await;
        assert_eq!(s["area"], "ajanlar");
        assert!(s["chats"].as_array().unwrap().is_empty(), "{s}");

        // "+ New agent": the dialog gets the accounts and the app's folder.
        to_shell
            .send(ShellIn::App(Envelope::event("shell.newChat", Some(json!({})))))
            .unwrap();
        let dialog = loop {
            match next(&mut out_rx).await {
                ToWindow::Post(env) if env.t == "shell.pageMsg" => break env.b.unwrap(),
                other => seen.push(other),
            }
        };
        assert_eq!(dialog["msg"]["msg"]["op"], "newAgent");
        assert_eq!(dialog["msg"]["msg"]["data"]["places"][0]["path"], folder.as_str());
        // "Klasör seç…": the window is asked for its picker; what it gives goes to the dialog.
        to_shell.send(area(json!({"op": "newFolder"}))).unwrap();
        loop {
            match next(&mut out_rx).await {
                ToWindow::App(App::PickFolder) => break,
                other => seen.push(other),
            }
        }
        to_shell.send(ShellIn::Folder(Some(folder.clone()))).unwrap();
        // The place, which may come after another of the dialog's messages (the accounts' list
        // is read at the same time).
        let place = loop {
            match next(&mut out_rx).await {
                ToWindow::Post(env)
                    if env.t == "shell.pageMsg"
                        && env.b.as_ref().is_some_and(|b| b["msg"]["msg"]["op"] == "newPlace") =>
                {
                    break env.b.unwrap();
                }
                other => seen.push(other),
            }
        };
        assert_eq!(place["msg"]["msg"]["op"], "newPlace");
        assert_eq!(place["msg"]["msg"]["place"]["path"], folder.as_str());

        // "+ Dosya ya da görsel ekle": the window is asked for its file picker; a file picked
        // is one of the dialog's files (v2's `newFiles`).
        to_shell.send(area(json!({"op": "newAttach"}))).unwrap();
        loop {
            match next(&mut out_rx).await {
                ToWindow::App(App::PickFiles) => break,
                other => seen.push(other),
            }
        }
        let picked = format!("{folder}/notes.pdf");
        to_shell.send(ShellIn::Files(vec![(picked, Ok(7))])).unwrap();
        let files = loop {
            match next(&mut out_rx).await {
                ToWindow::Post(env)
                    if env.t == "shell.pageMsg"
                        && env.b.as_ref().is_some_and(|b| b["msg"]["msg"]["op"] == "newFiles") =>
                {
                    break env.b.unwrap();
                }
                other => seen.push(other),
            }
        };
        assert_eq!(files["msg"]["msg"]["files"][0]["name"], "notes.pdf");

        // Started with a first message: the dialog is told, the window shows the chat.
        to_shell
            .send(area(json!({"op": "newStart", "account": "claude", "task": "hello shell", "nickname": "Ada"})))
            .unwrap();
        let mut done = None;
        let mut started = None;
        let chat = loop {
            match next(&mut out_rx).await {
                ToWindow::Post(env) if env.t == "shell.pageMsg" => done = env.b,
                ToWindow::App(App::Started { chat, .. }) => started = Some(chat),
                ToWindow::App(App::Show(chat)) => break chat,
                other => seen.push(other),
            }
        };
        assert_eq!(done.expect("newDone")["msg"]["msg"]["ok"], true);
        assert_eq!(started.as_deref(), Some(chat.as_str()));

        // The list (events.subscribe) has it, shown, named, and its turn ends: done.
        let s = state_until(&mut out_rx, &mut seen, |s| {
            s["chats"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["id"] == chat.as_str() && c["outcome"] == "done")
        })
        .await;
        assert_eq!(s["areaData"]["chat"], chat.as_str());
        let row = s["chats"].as_array().unwrap().iter().find(|c| c["id"] == chat.as_str()).unwrap().clone();
        assert_eq!(row["name"], "Ada");
        assert_eq!(row["state"], "idle");

        // agent.start made the account's folder, with no sign-in in it: read again (as after a
        // sign-in), the hub says it is signed out.
        to_shell.send(ShellIn::Accounts).unwrap();
        let s = state_until(&mut out_rx, &mut seen, |s| s["accounts"][0]["signedIn"] == false).await;
        assert_eq!(s["accounts"][0]["id"], "claude");
        // "Giriş yap": the dialog's line has the hub's command with the home said as $HOME.
        to_shell.send(area(json!({"op": "newSignIn", "account": "claude"}))).unwrap();
        let said = loop {
            match next(&mut out_rx).await {
                ToWindow::Post(env) if env.t == "shell.pageMsg" => {
                    let m = env.b.unwrap()["msg"]["msg"].clone();
                    if m["op"] == "newDone" {
                        break m["error"].as_str().unwrap_or("").to_string();
                    }
                }
                other => seen.push(other),
            }
        };
        let tail = if cfg!(windows) { r#"$HOME\h\accounts\claude"; claude"# } else { r#"$HOME/h/accounts/claude" claude"# };
        assert!(said.ends_with(tail), "{said}");
        assert!(!said.contains(&*dir.path().to_string_lossy()), "{said}");

        // The island made again: the new page is drawn as it was.
        to_shell.send(ShellIn::Gone).unwrap();
        to_shell.send(ShellIn::Ready).unwrap();
        let again = state_until(&mut out_rx, &mut seen, |_| true).await;
        assert_eq!(again["areaData"]["chat"], chat.as_str());
        assert_eq!(again["chats"].as_array().unwrap().len(), 1);

        // Then the list's calls on it: renamed, closed, found in the history, opened again,
        // deleted.
        let rows = |s: &Value, k: &str| s[k].as_array().cloned().unwrap_or_default();
        // Done one right after another, they reach the hub in that order (each call was its
        // own task, and two could reach it the other way round): renamed six times, the hub
        // keeps the last name; then marked and unmarked four times, the last mark.
        let names = ["B1", "B2", "B3", "B4", "B5", "Bea"];
        for name in names {
            to_shell
                .send(ShellIn::Rename { chat: chat.clone(), nickname: name.into() })
                .unwrap();
        }
        answered(&mut out_rx, "chat.rename", names.len()).await;
        let hub_row = |list: Value| {
            let list = list.get("chats").cloned().unwrap_or(list);
            list.as_array().unwrap().iter().find(|c| c["key"] == chat.as_str()).unwrap().clone()
        };
        let row = hub_row(app.hub().call_raw("chats.list", json!({})).await.unwrap());
        assert_eq!(row["nickname"], "Bea", "the last name, in the hub: {row}");
        state_until(&mut out_rx, &mut seen, |s| rows(s, "chats").iter().any(|c| c["name"] == "Bea")).await;
        for on in [true, false, true, false] {
            to_shell
                .send(area(json!({"op": "flag", "chat": chat, "flag": "starred", "on": on})))
                .unwrap();
        }
        answered(&mut out_rx, "chat.flag", 4).await;
        let row = hub_row(app.hub().call_raw("chats.list", json!({})).await.unwrap());
        assert_ne!(row["starred"], true, "the last mark, in the hub: {row}");

        // Starred from the row: the list has it so, titled with the first message.
        to_shell
            .send(area(json!({"op": "flag", "chat": chat, "flag": "starred", "on": true})))
            .unwrap();
        let st = state_until(&mut out_rx, &mut seen, |s| {
            rows(s, "chats").iter().any(|c| c["starred"] == true)
        })
        .await;
        assert_eq!(rows(&st, "chats")[0]["title"], "hello shell", "{st}");

        // At work (a turn that does not end): v2's X sends close without stop, the hub wants it
        // confirmed (NEEDS_CONFIRM), the page is asked ("Durdur ve kapat", `shell.pageMsg {page:
        // "close"}`), not a failure told, and the chat stays; after "Durdur ve kapat" it is
        // closed.
        app.hub()
            .call_raw("chat.send", json!({"chat": chat, "text": "slow"}))
            .await
            .unwrap();
        state_until(&mut out_rx, &mut seen, |s| rows(s, "chats").iter().any(|c| c["state"] == "running")).await;
        to_shell.send(area(json!({"op": "close", "chat": chat}))).unwrap();
        let asked = loop {
            match next(&mut out_rx).await {
                ToWindow::Post(env)
                    if env.t == "shell.pageMsg"
                        && env.b.as_ref().is_some_and(|b| b["page"] == "close") =>
                {
                    break env.b.unwrap()["msg"].clone();
                }
                ToWindow::App(App::Called { method: "chat.close", error, .. }) => {
                    panic!("told the window instead of asking: {error:?}")
                }
                ToWindow::App(App::Hide(_)) => panic!("a chat at work closed without stop"),
                other => seen.push(other),
            }
        };
        assert_eq!(asked["op"], "confirm", "{asked}");
        assert_eq!(asked["chat"], json!(chat), "{asked}");
        let still = app.hub().call_raw("chats.list", json!({})).await.unwrap();
        assert_eq!(still[0]["state"], "running", "{still}");

        to_shell.send(area(json!({"op": "close", "chat": chat, "stop": true}))).unwrap();
        let hidden = loop {
            match next(&mut out_rx).await {
                ToWindow::App(App::Hide(c)) => break c,
                ToWindow::App(App::Called { error: Some(e), .. }) => panic!("close failed: {e}"),
                other => seen.push(other),
            }
        };
        assert_eq!(hidden, chat);
        state_until(&mut out_rx, &mut seen, |s| rows(s, "chats").is_empty() && s["areaData"]["chat"].is_null()).await;

        to_shell.send(area(json!({"op": "route", "route": "history"}))).unwrap();
        let h = state_until(&mut out_rx, &mut seen, |s| {
            s["areaData"]["route"] == "history" && !rows(&s["areaData"]["history"], "chats").is_empty()
        })
        .await;
        let old = rows(&h["areaData"]["history"], "chats")[0].clone();
        assert_eq!(old["id"], chat.as_str());
        assert_eq!(old["name"], "Bea");
        assert_eq!(old["title"], "hello shell");

        to_shell.send(area(json!({"op": "historyPick", "id": chat}))).unwrap();
        let p = state_until(&mut out_rx, &mut seen, |s| !s["areaData"]["history"]["pick"].is_null()).await;
        assert_eq!(p["areaData"]["history"]["pick"]["cwd"], folder.as_str());
        assert_eq!(p["areaData"]["history"]["pick"]["stop"], "end_turn");

        // Opened again: shown, back in the list (its list event and the answer come in either
        // order), the view back on the chats.
        to_shell.send(area(json!({"op": "resume", "id": chat}))).unwrap();
        let (mut shown, mut listed) = (false, false);
        while !(shown && listed) {
            match next(&mut out_rx).await {
                ToWindow::App(App::Show(c)) => {
                    assert_eq!(c, chat);
                    shown = true;
                }
                ToWindow::App(App::Called { error: Some(e), .. }) => panic!("resume failed: {e}"),
                ToWindow::Post(env) if env.t == "shell.state" => {
                    let s = &env.b.as_ref().unwrap()["data"];
                    listed = rows(s, "chats").iter().any(|c| c["id"] == chat.as_str())
                        && s["areaData"]["route"] == "chat"
                        && s["areaData"]["chat"] == chat.as_str();
                }
                other => seen.push(other),
            }
        }

        to_shell.send(ShellIn::Forget(chat.clone())).unwrap();
        let hidden = loop {
            match next(&mut out_rx).await {
                ToWindow::App(App::Hide(c)) => break c,
                ToWindow::App(App::Called { error: Some(e), .. }) => panic!("forget failed: {e}"),
                other => seen.push(other),
            }
        };
        assert_eq!(hidden, chat);
        state_until(&mut out_rx, &mut seen, |s| rows(s, "chats").is_empty()).await;
        let history = app.hub().call_raw("chats.history", json!({})).await.unwrap();
        assert_eq!(history, json!([]), "a deleted chat is not in the history");
        // Asked to open again once deleted (a handed-over chat's "Sohbeti aç"): the hub's
        // NOT_FOUND reaches the pane by its code, which says why in the page's words.
        to_shell.send(ShellIn::Resume(chat.clone())).unwrap();
        let why = loop {
            match next(&mut out_rx).await {
                ToWindow::App(App::Called { method: "chat.resume", error, .. }) => break error,
                ToWindow::App(App::Show(c)) => panic!("a deleted chat was shown: {c}"),
                other => seen.push(other),
            }
        };
        assert!(
            matches!(why.as_deref(), Some("o sohbet silinmiş." | "it was deleted.")),
            "{why:?}"
        );

        // The settings (⌘,): they read the reach setting; changed elsewhere (`reach.changed`),
        // they read it again.
        to_shell.send(area(json!({"op": "route", "route": "settings"}))).unwrap();
        let v = state_until(&mut out_rx, &mut seen, |s| {
            s["areaData"]["settings"]["reach"].is_object()
        })
        .await;
        let was = v["areaData"]["settings"]["reach"]["reach"].clone();
        assert_eq!(v["areaData"]["settings"]["reach"]["always"], json!([]), "{v}");
        let to = if was == "all" { "ask" } else { "all" };
        // The window changes it, not through the pane: the pane hears `reach.changed`.
        app.hub()
            .call_raw("reach.set", json!({"reach": to}))
            .await
            .unwrap();
        let v = state_until(&mut out_rx, &mut seen, |s| {
            s["areaData"]["settings"]["reach"]["reach"] == to
        })
        .await;
        // "MCP sunucuları" too: a server added by the window, not through the pane
        // (`mcpServers.changed`), is in the list read again; its header's name, never its value.
        let has = |s: &Value, name: &str| {
            s["areaData"]["settings"]["servers"]["servers"]
                .as_array()
                .is_some_and(|l| l.iter().any(|r| r["name"] == name))
        };
        // Read as the settings opened: in that state already, or in one to come.
        let v = if has(&v, "faustian") {
            v
        } else {
            state_until(&mut out_rx, &mut seen, |s| has(s, "faustian")).await
        };
        assert!(!has(&v, "takvim"), "{v}");
        app.hub()
            .call_raw(
                "mcpServers.add",
                json!({"name": "takvim", "type": "http", "url": "https://takvim.example/mcp",
                    "headers": [{"name": "Authorization", "value": "value-of-the-live-test"}]}),
            )
            .await
            .unwrap();
        let v = state_until(&mut out_rx, &mut seen, |s| has(s, "takvim")).await;
        let servers = v["areaData"]["settings"]["servers"].to_string();
        assert!(
            servers.contains("Authorization") && !servers.contains("value-of-the-live-test"),
            "{servers}"
        );

        // The user's terminal asks for a server (98k3ly): the hub opens an owner card, which
        // reaches the page's owner layer (`shell.pageMsg {page: "owner"}`); once armed, the
        // page's "Onayla" (`ownerAnswer`) answers it and the terminal's call is done.
        let cli_home = home.clone();
        let terminal = tokio::spawn(async move {
            let mut o = HubOpts::new(Root::from_flag(&cli_home), "faustian-cli");
            o.link.role = faustian_proto::Role::Cli;
            let cli = HubClient::connect(o).await.expect("the terminal connects");
            let got = cli
                .call_raw(
                    "mcpServers.add",
                    json!({"name": "notlar", "command": "notlar-mcp"}),
                )
                .await
                .map_err(|e| e.to_string());
            cli.close().await;
            got
        });
        let owner = |to: &ToWindow| match to {
            ToWindow::Post(env) if env.t == "shell.pageMsg" => env
                .b
                .as_ref()
                .filter(|b| b["page"] == "owner")
                .map(|b| b["msg"].clone()),
            _ => None,
        };
        let card = loop {
            let to = next(&mut out_rx).await;
            match owner(&to) {
                Some(m) if m["op"] == "card" && m["card"]["state"] == "armed" => {
                    break m["card"].clone();
                }
                Some(m) => assert_eq!(m["op"], "card", "{m}"),
                None => seen.push(to),
            }
        };
        assert_eq!(card["op"], "mcpServers.add", "{card}");
        assert_eq!(card["by"]["kind"], "terminal", "{card}");
        assert_eq!(card["what"]["name"], "notlar", "{card}");
        let id = card["card"].as_str().unwrap().to_string();
        to_shell
            .send(area(json!({"op": "ownerAnswer", "card": id, "allow": true})))
            .unwrap();
        let (mut answered, mut ended) = (false, false);
        while !(answered && ended) {
            let to = next(&mut out_rx).await;
            match owner(&to) {
                Some(m) if m["op"] == "answered" => {
                    assert_eq!(m, json!({"op": "answered", "card": id, "allowed": true}));
                    answered = true;
                }
                Some(m) if m["op"] == "card" && m["card"]["card"] == id.as_str() => {
                    ended = m["card"]["state"] == "allowed";
                }
                Some(m) => panic!("the owner layer got {m}"),
                None => seen.push(to),
            }
        }
        let got = timeout(Duration::from_secs(30), terminal)
            .await
            .expect("the terminal is answered")
            .unwrap();
        assert!(got.is_ok(), "{got:?}");
        state_until(&mut out_rx, &mut seen, |s| has(s, "notlar")).await;

        drop(to_shell);
        let _ = timeout(Duration::from_secs(10), pane).await;
        let hub = faustian_hub_life::hub_json::read(&Root::from_flag(&home).hub_json())
            .ok()
            .flatten()
            .map(|j| j.pid);
        let stop = app.hub().call_raw("hub.stop", json!({})).await.unwrap();
        assert_eq!(stop["stopping"], true);
        app.close().await;
        // The hub saves its chats as it stops: it is gone before the folder is.
        if let Some(pid) = hub {
            let mut tick = tokio::time::interval(Duration::from_millis(50));
            let gone = timeout(Duration::from_secs(10), async {
                while faustian_hub_life::liveness::pid_alive(pid) {
                    tick.tick().await;
                }
            })
            .await;
            assert!(gone.is_ok(), "the hub {pid} did not end");
        }
    });
}
