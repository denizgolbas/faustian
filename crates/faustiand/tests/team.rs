//! "Ekip" ([`faustiand::team`]): every agent chat gets the hub's MCP server (`faustiand mcp`),
//! as in v2; through it its agent lists the chats and reads those on its work (the team's among
//! them), and of the others sees only their names. The server reaches the hub over the team
//! socket with a token of the chat's session, which opens nothing once the session or the hub is
//! gone, and is written nowhere.

mod guard;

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

/// Sends `text` (none: the chat's first message is on its way) and waits for the agent's answer
/// to it, once the chat is idle.
async fn said(c: &HubClient, chat: &str, text: Option<&str>, start: &str) -> String {
    if let Some(t) = text {
        c.call_raw("chat.send", json!({"chat": chat, "text": t}))
            .await
            .unwrap();
    }
    let want = format!("echo: {start}");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
                .await
                .unwrap();
            let said = p["items"].as_array().unwrap().iter().rev().find_map(|i| {
                i["text"]
                    .as_str()
                    .filter(|t| i["kind"] == "agent" && t.starts_with(&want))
                    .map(str::to_string)
            });
            if let Some(s) = said.filter(|_| p["meta"]["state"] == "idle") {
                return s;
            }
        }
    })
    .await;
    match got {
        Ok(s) => s,
        Err(_) => {
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 6}))
                .await
                .unwrap();
            panic!("not answered in time: {p}")
        }
    }
}

async fn start(c: &HubClient, folder: &Path, prompt: &str, team: bool) -> String {
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": prompt,
                "team": team}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    said(c, &chat, None, prompt).await;
    chat
}

/// The MCP servers the stand-in's session was given (its `mcp.json`).
fn servers(folder: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap()).unwrap()
}

/// The token in the "faustian" server the stand-in was given.
fn token_of(folder: &Path) -> String {
    let s = servers(folder);
    let env = s[0]["env"].as_array().unwrap();
    let token = env
        .iter()
        .find(|e| e["name"] == "FAUSTIAN_TEAM_TOKEN")
        .and_then(|e| e["value"].as_str())
        .unwrap()
        .to_string();
    assert_eq!(token.len(), 64, "256 bits");
    token
}

/// The team socket's first answer to `token`, said straight to it (as `faustiand mcp` does).
#[cfg(unix)]
fn hello(root: &Root, token: &str) -> Value {
    use std::io::{BufRead, Write};
    let s = std::os::unix::net::UnixStream::connect(root.path().join("remote/team.sock")).unwrap();
    let mut w = s.try_clone().unwrap();
    writeln!(w, "{}", json!({"token": token})).unwrap();
    let mut line = String::new();
    std::io::BufReader::new(s).read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

/// Every file under `dir`, read whole.
fn files(dir: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if e.file_type().unwrap().is_dir() {
            out.extend(files(&p));
        } else if let Ok(b) = std::fs::read(&p) {
            out.push((p, b));
        }
    }
    out
}

/// Each agent chat gets the server and a token of its own, a chat outside the team too. The
/// team lists that chat (with nothing written in it) but every op on it is refused
/// `reach_no_answer` (the user is asked, and here nobody answers), apart from a chat that does not exist
/// (`team_unknown_chat`); it lists the team's chats the same way. Only the right token opens the
/// team socket, and a later hub's session gets a new one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_chat_sees_the_team_and_no_more_and_its_token_goes_nowhere() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let [a, b, other] = ["a", "b", "other"].map(|n| dir.path().join(n));
    for d in [&a, &b, &other] {
        std::fs::create_dir_all(d).unwrap();
    }
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let mine = start(&c, &a, "hello a", true).await;
    let peer = start(&c, &b, "notes from b", true).await;
    let outside = start(&c, &other, "private words", false).await;

    // Each chat's session gets the server: faustiand itself, with the token and the team socket
    // in its environment.
    let s = servers(&a);
    assert_eq!(
        (&s[0]["name"], &s[0]["args"], &s[0]["command"]),
        (
            &json!("faustian"),
            &json!(["mcp"]),
            &json!(env!("CARGO_BIN_EXE_faustiand"))
        )
    );
    let token = token_of(&a);
    assert_ne!(token, token_of(&b), "a token per chat");
    assert_eq!(
        servers(&other)[0]["name"],
        "faustian",
        "outside the team too"
    );
    assert_ne!(token_of(&other), token, "its own token");
    let page = c
        .call_raw("chat.page", json!({"chat": mine, "tail": 1}))
        .await
        .unwrap();
    assert_eq!(page["meta"]["team"], true);
    let page = c
        .call_raw("chat.page", json!({"chat": outside, "tail": 1}))
        .await
        .unwrap();
    assert!(page["meta"].get("team").is_none());

    // The tools; the team lists itself, and the chat outside it with nothing written in it and
    // whether it may be reached (not yet: the user is not asked yet).
    let tools = said(&c, &mine, Some("team-tools"), "team-tools").await;
    assert!(
        tools.ends_with(
            " [tools list_chats,read_chat,send_message,start_agent,wait_reply,stop,set_chat_flag,list_accounts,list_projects,set_chat_option,create_items,update_items,get_limits,set_limit,list_machines,list_jobs,job_history,get_run,open_browser_page,list_browser_pages,navigate_page,read_page,screenshot_page,click_element,type_in_page,close_browser_page]"
        ),
        "{tools}"
    );
    let listed = said(
        &c,
        &mine,
        Some("team-call list_chats"),
        "team-call list_chats",
    )
    .await;
    for key in [&mine, &peer, &outside] {
        assert!(
            listed.contains(&format!("\"chat\":\"{key}\"")),
            "{key}: {listed}"
        );
    }
    assert!(listed.contains("\"you\":true"), "{listed}");
    assert!(
        listed.contains("\"canMessage\":\"ask\"") && listed.contains("\"sameWork\":\"team\""),
        "{listed}"
    );
    assert!(!listed.contains("private words"), "{listed}");

    // Another team chat is read: its messages; the chat outside is refused, saying nothing of it.
    let ask = format!("team-call read_chat {}", json!({"chat": peer}));
    let read = said(&c, &mine, Some(&ask), &ask).await;
    assert!(
        read.contains("\"text\":\"notes from b\"")
            && read.contains("\"text\":\"echo: notes from b\""),
        "{read}"
    );
    let refused = |key: &str| {
        let c = &c;
        let mine = mine.clone();
        let ask = format!("team-call read_chat {}", json!({"chat": key}));
        async move { said(c, &mine, Some(&ask), &ask).await }
    };
    let not_team = refused(&outside).await;
    let nowhere = refused("hub:99").await;
    assert!(
        not_team.contains(&format!(
            "[team read_chat refused: reach_no_answer: The user did not answer whether you may reach {outside}"
        )),
        "{not_team}"
    );
    assert!(
        nowhere.contains("[team read_chat refused: team_unknown_chat: There is no chat \"hub:99\""),
        "{nowhere}"
    );
    assert!(!not_team.contains("private words"));
    // The chat outside the team has the tools: it lists the team's chats as names it would ask
    // to reach, and cannot read them.
    let theirs = said(
        &c,
        &outside,
        Some("team-call list_chats"),
        "team-call list_chats",
    )
    .await;
    assert!(
        theirs.contains(&format!("\"chat\":\"{mine}\""))
            && theirs.contains("\"canMessage\":\"ask\""),
        "{theirs}"
    );
    assert!(
        !theirs.contains("notes from b") && !theirs.contains("hello a"),
        "{theirs}"
    );
    let ask = format!("team-call read_chat {}", json!({"chat": peer}));
    let read = said(&c, &outside, Some(&ask), &ask).await;
    assert!(read.contains("refused: reach_no_answer"), "{read}");
    assert!(!read.contains("notes from b"), "{read}");

    // Only the right token opens the team socket.
    #[cfg(unix)]
    {
        assert_eq!(hello(&root, &token)["ok"], true);
        // Its last digit changed (to another one: never the token itself).
        let last = if token.ends_with('0') { '1' } else { '0' };
        let forged = format!("{}{last}", &token[..63]);
        assert_ne!(forged, token);
        for t in [forged.as_str(), ""] {
            let h = hello(&root, t);
            assert_eq!(h["error"]["code"], "team_off", "{h}");
            assert!(!h.to_string().contains(&token));
        }
    }

    // A later hub: the old token opens nothing; the chat's next session gets a new one
    // (`session/load`), and its tools work again.
    stop(c, &root).await;
    let c = HubClient::connect(opts(&root)).await.unwrap();
    #[cfg(unix)]
    assert_eq!(hello(&root, &token)["error"]["code"], "team_off");
    let again = said(
        &c,
        &mine,
        Some("team-call list_chats"),
        "team-call list_chats",
    )
    .await;
    assert!(again.contains(&format!("\"chat\":\"{peer}\"")), "{again}");
    let later = token_of(&a);
    assert_ne!(later, token);
    std::fs::read_to_string(a.join("loaded")).expect("its session was taken up");

    // Closed: its token opens nothing.
    c.call_raw("chat.close", json!({"chat": mine}))
        .await
        .unwrap();
    #[cfg(unix)]
    assert_eq!(hello(&root, &later)["error"]["code"], "team_off");
    stop(c, &root).await;

    // Neither token is in anything the hub wrote: the chats' files, their items, the log.
    let all = files(root.path());
    assert!(
        all.iter().any(|(p, _)| p.ends_with("hub.log")),
        "the log is read"
    );
    for (p, bytes) in all {
        let text = String::from_utf8_lossy(&bytes);
        for t in [&token, &later] {
            assert!(!text.contains(t.as_str()), "a token in {}", p.display());
        }
    }
}

/// The memory a process has to itself (its pages no other process shares: the system's
/// libraries are not counted, each chat's server costs this much more).
#[cfg(target_os = "macos")]
fn private_bytes(pid: u32) -> u64 {
    let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    let buffer = (&raw mut info).cast::<libc::rusage_info_t>();
    // SAFETY: `buffer` points at a `rusage_info_v2`, the flavor asked for.
    let r = unsafe { libc::proc_pid_rusage(pid.cast_signed(), libc::RUSAGE_INFO_V2, buffer) };
    assert_eq!(r, 0, "proc_pid_rusage");
    info.ri_phys_footprint
}

#[cfg(target_os = "linux")]
fn private_bytes(pid: u32) -> u64 {
    let rollup = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).unwrap();
    rollup
        .lines()
        .filter(|l| l.starts_with("Private_Clean:") || l.starts_with("Private_Dirty:"))
        .filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
        .sum::<u64>()
        * 1024
}

/// A chat's MCP server (`faustiand mcp`, one for each agent chat) costs at most half of what
/// Faustian 2's Node server did (17 MB of its own, measured on macOS): at most 8 MB of memory
/// of its own once it listed its tools and answered a call from the hub (g19yb1, CLI-1.13).
/// A measurement, run by hand: `cargo test -p faustiand --test team -- --ignored
/// a_chats_mcp_server_costs_at_most_half_of_v2s`. What the normal run checks is the cause, in
/// `mcp::tests::the_tools_keep_only_their_ops_of_the_table`.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a memory measurement, run by hand (--ignored)"]
async fn a_chats_mcp_server_costs_at_most_half_of_v2s() {
    use std::io::{BufRead, BufReader, Write};
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let work = dir.path().join("w");
    std::fs::create_dir_all(&work).unwrap();
    start(&c, &work, "hello", true).await;
    // The server as the chat's agent starts it, with what its session gave.
    let s = servers(&work)[0].clone();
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
        json!({"protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "test", "version": "1"}}),
    );
    let tools = ask(2, "tools/list", json!({}));
    assert!(tools["result"]["tools"].as_array().unwrap().len() >= 10);
    let listed = ask(
        3,
        "tools/call",
        json!({"name": "list_chats", "arguments": {}}),
    );
    assert_eq!(listed["result"]["isError"], json!(null), "{listed}");
    assert_eq!(
        listed["result"]["structuredContent"]["chats"][0]["you"], true,
        "the hub answered: {listed}"
    );

    let own = private_bytes(server.id());
    assert!(
        own <= 8 * 1024 * 1024,
        "{} KB of its own, more than half of v2's 17 MB",
        own / 1024
    );
    drop(to);
    server.wait().unwrap();
    stop(c, &root).await;
}

/// A message as long as v2's took (100000 characters, each of three bytes: a line of more than
/// 256 KiB) goes from an agent's `faustiand mcp` through the team socket to the other chat; one
/// character more is refused in v2's words.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_message_as_long_as_v2s_goes_and_one_character_more_is_refused() {
    use std::io::{BufRead, BufReader, Write};
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let [a, b] = ["a", "b"].map(|n| dir.path().join(n));
    for d in [&a, &b] {
        std::fs::create_dir_all(d).unwrap();
    }
    start(&c, &a, "hello a", true).await;
    let other = start(&c, &b, "hello b", true).await;
    let s = servers(&a)[0].clone();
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
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("not JSON: {line:.300}"))
    };
    ask(
        1,
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {}}),
    );
    let long = "字".repeat(100_000);
    assert!(long.len() > 256 * 1024);
    let sent = ask(
        2,
        "tools/call",
        json!({"name": "send_message", "arguments": {"chat": other, "text": long}}),
    );
    let short = |v: &Value| v.to_string().chars().take(300).collect::<String>();
    assert_ne!(sent["result"]["isError"], true, "{}", short(&sent));
    assert!(
        sent["result"]["structuredContent"]["messageId"].is_string(),
        "{}",
        short(&sent)
    );
    let longer = format!("{long}字");
    let refused = ask(
        3,
        "tools/call",
        json!({"name": "send_message", "arguments": {"chat": other, "text": longer}}),
    );
    assert_eq!(refused["result"]["isError"], true, "{}", short(&refused));
    assert_eq!(
        refused["result"]["content"][0]["text"],
        "team_bad_args: chat.send: text is too long"
    );
    // The long one came, whole.
    let page = c
        .call_raw("chat.page", json!({"chat": other, "tail": 10}))
        .await
        .unwrap();
    assert!(
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["kind"] == "user" && i["text"].as_str().is_some_and(|t| t.contains(&long))),
        "{}",
        short(&page)
    );
    drop(to);
    server.wait().unwrap();
    stop(c, &root).await;
}

/// A team chat waiting on its permission question: the app's list says the question (Bekleyenler,
/// `chats.list`), but another agent's `list_chats` and `read_chat` say nothing of it, neither the
/// command or file it is about (`detail`) nor its options (its state, "permission", is listed as
/// every chat's is).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_sees_no_permission_question_of_another_chat() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let [a, b] = ["a", "b"].map(|n| dir.path().join(n));
    for d in [&a, &b] {
        std::fs::create_dir_all(d).unwrap();
    }
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let mine = start(&c, &a, "hello a", true).await;
    let peer = start(&c, &b, "notes from b", true).await;

    // The peer's agent asks to touch a file and waits: the app's row has the question.
    c.call_raw(
        "chat.send",
        json!({"chat": peer, "text": "permission please"}),
    )
    .await
    .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let asked = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let l = c.call_raw("chats.list", json!({})).await.unwrap();
            let row = l
                .as_array()
                .into_iter()
                .flatten()
                .find(|r| r["key"] == peer.as_str())
                .cloned();
            if let Some(p) = row.and_then(|r| r.get("permission").cloned()) {
                return p;
            }
        }
    })
    .await
    .expect("the peer's row says its question");
    assert_eq!(asked["detail"], "/tmp/stub-file", "{asked}");

    let listed = said(
        &c,
        &mine,
        Some("team-call list_chats"),
        "team-call list_chats",
    )
    .await;
    assert!(listed.contains(&format!("\"chat\":\"{peer}\"")), "{listed}");
    let ask = format!("team-call read_chat {}", json!({"chat": peer}));
    let read = said(&c, &mine, Some(&ask), &ask).await;
    assert!(read.contains("\"text\":\"notes from b\""), "{read}");
    for (what, got) in [("list_chats", &listed), ("read_chat", &read)] {
        for word in [
            "/tmp/stub-file",
            "askedAt",
            "toolKind",
            "allow_once",
            "reject_once",
        ] {
            assert!(!got.contains(word), "{what} says {word:?}: {got}");
        }
    }

    let item = asked["item"].clone();
    c.call_raw(
        "permission.answer",
        json!({"chat": peer, "item": item, "option": "reject"}),
    )
    .await
    .unwrap();
    stop(c, &root).await;
}

/// v2's tools whose ops v3 does not have yet (g19yb1): a chat's agent lists them with v2's names
/// and arguments, as v2's server listed them to it (the agent browser's on by default, running
/// and cancelling jobs only once the user lets agents run them), and a call says they are not
/// here yet and which work item brings them, after its arguments are checked as any call's are.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn v2s_tools_not_here_yet_are_listed_and_say_which_item_brings_them() {
    use std::io::{BufRead, BufReader, Write};
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let work = dir.path().join("w");
    std::fs::create_dir_all(&work).unwrap();
    start(&c, &work, "hello", true).await;
    let s = servers(&work)[0].clone();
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
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("not JSON: {line:.300}"))
    };
    ask(
        1,
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {}}),
    );
    let listed = ask(2, "tools/list", json!({}));
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    // v2's mcp-server.test.js: an agent's tools and the browser's (WITH_BROWSER).
    for tool in [
        "get_run",
        "job_history",
        "list_accounts",
        "list_chats",
        "list_jobs",
        "list_machines",
        "list_projects",
        "read_chat",
        "send_message",
        "set_chat_option",
        "start_agent",
        "stop",
        "wait_reply",
        "click_element",
        "close_browser_page",
        "list_browser_pages",
        "navigate_page",
        "open_browser_page",
        "read_page",
        "screenshot_page",
        "type_in_page",
    ] {
        assert!(names.contains(&tool), "{tool} is not listed: {names:?}");
    }
    for tool in [
        "run_job",
        "cancel_run",
        "create_job",
        "update_job",
        "answer_permission",
    ] {
        assert!(!names.contains(&tool), "{tool} is listed: {names:?}");
    }
    let text = |v: &Value| {
        v["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .to_string()
    };
    let run = ask(
        3,
        "tools/call",
        json!({"name": "get_run", "arguments": {"run": "r1"}}),
    );
    assert_eq!(run["result"]["isError"], true, "{run}");
    assert_eq!(
        text(&run),
        "not_yet: get_run is not in this Faustian yet: jobs come with work item ffpya0. Nothing \
         was done; trying again will not help until then. Tell the user if the task needs it."
    );
    let page = ask(
        4,
        "tools/call",
        json!({"name": "open_browser_page", "arguments": {"url": "https://example.com"}}),
    );
    assert!(
        text(&page).starts_with("not_yet: open_browser_page is not in this Faustian yet")
            && text(&page).contains("work item n7aczp"),
        "{page}"
    );
    let machines = ask(
        5,
        "tools/call",
        json!({"name": "list_machines", "arguments": {}}),
    );
    assert!(text(&machines).contains("work item 53q4cd"), "{machines}");
    // Its arguments first, as v2's hub checked them.
    let bad = ask(
        6,
        "tools/call",
        json!({"name": "get_run", "arguments": {"limit": 1000}}),
    );
    assert_eq!(
        text(&bad),
        "team_bad_args: runs.get: run is required",
        "{bad}"
    );
    // A browser tool's argument it does not take (v2's agent-browser: refused, as the op table
    // says, before anything else).
    let odd = ask(
        8,
        "tools/call",
        json!({"name": "read_page", "arguments": {"page": "p1", "nope": 1}}),
    );
    assert_eq!(odd["result"]["isError"], true, "{odd}");
    assert_eq!(
        text(&odd),
        "team_bad_args: browser.read: unknown argument nope",
        "{odd}"
    );
    // A job is the user's to make (v2: agents: false), whatever comes later.
    let made = ask(
        7,
        "tools/call",
        json!({"name": "create_job", "arguments": {"job": {}}}),
    );
    assert_eq!(
        text(&made),
        "team_not_allowed: jobs.create: agents cannot do this; only the user can (in the chat \
         tab or on the phone)",
        "{made}"
    );
    drop(to);
    server.wait().unwrap();
    stop(c, &root).await;
}
