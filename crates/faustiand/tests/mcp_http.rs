//! HUB-31: a team chat's agent that takes MCP servers over HTTP (`mcpCapabilities.http`) is
//! given the hub's one endpoint in its own `session/new` (and in the `session/load` that takes
//! its chat up again), its token in its own `Authorization` header; any other agent keeps its own `faustiand mcp` over stdio, as before. The token is
//! nowhere else: not in the hub's log, its events, a chat's page (items, tool cards, meta),
//! what another chat reads of it, an error, or a file of the data root. The endpoint started
//! again keeps its port, so the agents keep reaching it; when it cannot, the chats whose agents
//! had the old address say so. A token is made for each session and dropped when its chat
//! sleeps or closes (HUB-32).

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, Subscription};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fh")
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
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

/// [`opts`] with a minute of 100 ms, so an idle chat sleeps after 1.5 s.
fn quick_sleep(root: &Root) -> HubOpts {
    let mut o = opts(root);
    o.starter.program = o
        .starter
        .program
        .take()
        .map(|p| p.env("FAUSTIAN_SLEEP_MINUTE_MS", "100"));
    o
}

/// The status of `tools/list` posted to the endpoint at `port` with `token`, as an agent does.
fn list_status(port: u16, token: &str) -> u16 {
    use std::io::{Read, Write};
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let head = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n\
         Authorization: Bearer {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).unwrap();
    s.write_all(body.as_bytes()).unwrap();
    let mut got = String::new();
    let _ = s.read_to_string(&mut got);
    got.split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0)
}

/// The token of the HTTP server the chat's agent was given.
fn http_token(folder: &Path) -> String {
    given(folder)[0]["headers"][0]["value"]
        .as_str()
        .unwrap()
        .strip_prefix("Bearer ")
        .unwrap()
        .to_string()
}

async fn sleeping(c: &HubClient, chat: &str) -> bool {
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    list.as_array()
        .unwrap()
        .iter()
        .any(|r| r["key"] == chat && r["sleeping"] == true)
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

async fn page(c: &HubClient, chat: &str) -> Value {
    c.call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap()
}

fn items(p: &Value) -> Vec<Value> {
    p["items"].as_array().cloned().unwrap_or_default()
}

/// Reads the chat's page until `want` holds for it; that page.
async fn page_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            last = page(c, chat).await;
            if want(&last) {
                return last.clone();
            }
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("not in time: {last}"))
}

/// Sends `text` and waits for the agent's answer to it (its echo), once the chat is idle.
async fn said(c: &HubClient, chat: &str, text: &str) -> String {
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
    let start = format!("echo: {text}");
    let is =
        |i: &Value| i["kind"] == "agent" && i["text"].as_str().unwrap_or("").starts_with(&start);
    let p = page_until(c, chat, |p| {
        p["meta"]["state"] == "idle" && items(p).iter().any(is)
    })
    .await;
    items(&p).iter().rev().find(|i| is(i)).unwrap()["text"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Starts a team chat in `folder` and waits for its first answer.
async fn start(c: &HubClient, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hello",
                "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    page_until(c, &chat, |p| {
        p["meta"]["state"] == "idle" && items(p).iter().any(|i| i["kind"] == "agent")
    })
    .await;
    chat
}

/// The MCP servers the chat's agent was given, as the stand-in wrote them (its `mcp.json`, in
/// its scratch folder).
fn given(folder: &Path) -> Vec<Value> {
    let text = std::fs::read_to_string(folder.join("mcp.json")).unwrap();
    serde_json::from_str::<Value>(&text)
        .unwrap()
        .as_array()
        .cloned()
        .unwrap()
}

/// The endpoint the hub keeps, once the hub gives it to agents: the port `hub.status` says
/// (the hub's own word, set when its endpoint said its port; an agent that starts before gets
/// its own `faustiand mcp`), with the process `run/mcp.json` names there, other than `not`.
async fn kept(c: &HubClient, root: &Root, not: Option<u64>) -> (u64, u16) {
    let file = root.path().join("run").join("mcp.json");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let status = c.call_raw("hub.status", json!({})).await.unwrap();
            let Some(port) = status["mcpPort"].as_u64() else {
                continue;
            };
            let info = std::fs::read_to_string(&file)
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok());
            if let Some(i) = info {
                let pid = i["pid"].as_u64().unwrap_or(0);
                if i["port"] == port && Some(pid) != not && pid_alive(pid as u32) {
                    return (pid, u16::try_from(port).unwrap());
                }
            }
        }
    })
    .await
    .expect("the hub's endpoint within 20 s")
}

fn kill(pid: u64) {
    #[cfg(unix)]
    let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
    #[cfg(windows)]
    let _ = Command::new("taskkill")
        .args(["/F", "/PID", &pid.to_string()])
        .status();
}

/// All that came on `stream` so far, as text.
fn drained(stream: &mut EventStream) -> String {
    let mut all = String::new();
    while let Some(item) = stream.try_next() {
        all.push_str(&format!("{item:?}\n"));
    }
    all
}

/// The text of every file under `dir`.
fn files(dir: &Path, out: &mut Vec<(String, String)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else if let Ok(bytes) = std::fs::read(&p) {
            out.push((
                p.display().to_string(),
                String::from_utf8_lossy(&bytes).to_string(),
            ));
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_that_takes_http_reaches_the_hubs_endpoint_and_its_token_is_nowhere_else() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (first, port) = kept(&c, &root, None).await;
    let (_, mut events) = c.subscribe(Subscription::events(Map::new())).await.unwrap();

    // One that takes HTTP, one that does not.
    let web = dir.path().join("w-mcp-http");
    let plain = dir.path().join("w-plain");
    let a = start(&c, &web).await;
    let b = start(&c, &plain).await;
    let (_, mut follow_a) = c.subscribe_chat(&a).await.unwrap();
    let (_, mut follow_b) = c.subscribe_chat(&b).await.unwrap();

    // The HTTP one: the hub's endpoint, its token in its own header, nothing to start.
    let servers = given(&web);
    assert_eq!(servers.len(), 1, "{servers:?}");
    let s = &servers[0];
    let mut keys: Vec<&String> = s.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["headers", "name", "type", "url"], "{s}");
    assert_eq!(
        (&s["type"], &s["name"], &s["url"]),
        (
            &json!("http"),
            &json!("faustian"),
            &json!(format!("http://127.0.0.1:{port}/mcp"))
        )
    );
    let auth = s["headers"][0]["value"].as_str().unwrap();
    assert_eq!(s["headers"][0]["name"], "Authorization");
    let token_a = auth.strip_prefix("Bearer ").unwrap().to_string();
    assert!(token_a.len() >= 32, "{token_a}");
    // The other: its own `faustiand mcp`, the token in its environment, as before.
    let servers = given(&plain);
    assert_eq!(servers.len(), 1, "{servers:?}");
    let s = &servers[0];
    assert!(s.get("url").is_none() && s.get("type").is_none(), "{s}");
    assert_eq!(s["args"], json!(["mcp"]));
    let token_b = s["env"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "FAUSTIAN_TEAM_TOKEN")
        .and_then(|e| e["value"].as_str())
        .unwrap()
        .to_string();
    assert_ne!(token_a, token_b);

    // Both reach the tools, each as itself.
    for (chat, other) in [(&a, &b), (&b, &a)] {
        let r = said(&c, chat, "team-call list_chats").await;
        assert!(r.contains("[team list_chats: "), "{r}");
        let own = format!("team-call stop {}", json!({"chat": chat}));
        let r = said(&c, chat, &own).await;
        assert!(
            r.contains("[team stop refused: ") && r.contains("team_own_chat"),
            "{r}"
        );
        let read = format!("team-call read_chat {}", json!({"chat": other}));
        let r = said(&c, chat, &read).await;
        assert!(r.contains("[team read_chat: "), "{r}");
    }
    let r = said(&c, &a, "team-tools").await;
    assert!(r.contains("send_message"), "{r}");

    // Nowhere else.
    let mut seen = vec![
        ("events".to_string(), drained(&mut events)),
        ("chat a".to_string(), drained(&mut follow_a)),
        ("chat b".to_string(), drained(&mut follow_b)),
        ("page a".to_string(), page(&c, &a).await.to_string()),
        ("page b".to_string(), page(&c, &b).await.to_string()),
        (
            "chats.list".to_string(),
            c.call_raw("chats.list", json!({}))
                .await
                .unwrap()
                .to_string(),
        ),
    ];
    stop(c, &root).await;

    // Taken up again by the next hub (`session/load`): the HTTP one is given the endpoint
    // there too, with a new token.
    let c = HubClient::connect(opts(&root)).await.unwrap();
    // The new hub's endpoint, not the last one's (it may take a moment to end).
    let (_, port) = kept(&c, &root, Some(first)).await;
    let (_, mut follow_a) = c.subscribe_chat(&a).await.unwrap();
    let r = said(&c, &a, "team-call list_chats {}").await;
    assert!(r.contains("[team list_chats: "), "{r}");
    assert_eq!(
        std::fs::read_to_string(web.join("loaded")).unwrap(),
        "stub-1",
        "its session taken up"
    );
    let servers = given(&web);
    let s = &servers[0];
    assert_eq!(
        (&s["type"], &s["url"]),
        (
            &json!("http"),
            &json!(format!("http://127.0.0.1:{port}/mcp"))
        )
    );
    let token_c = s["headers"][0]["value"]
        .as_str()
        .unwrap()
        .strip_prefix("Bearer ")
        .unwrap()
        .to_string();
    assert_ne!(token_c, token_a, "a new token for the new session");
    seen.push(("chat a again".to_string(), drained(&mut follow_a)));
    seen.push(("page a again".to_string(), page(&c, &a).await.to_string()));
    stop(c, &root).await;

    files(root.path(), &mut seen);
    assert!(
        seen.iter().any(|(w, _)| w.ends_with("hub.log")),
        "the hub's log is searched"
    );
    for (what, text) in &seen {
        for token in [&token_a, &token_b, &token_c] {
            assert!(!text.contains(token.as_str()), "a token in {what}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_endpoint_started_again_keeps_its_port_else_the_chat_says_its_tools_moved() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (pid, port) = kept(&c, &root, None).await;
    let web = dir.path().join("w-mcp-http");
    let a = start(&c, &web).await;
    let r = said(&c, &a, "team-call list_chats").await;
    assert!(r.contains("[team list_chats: "), "{r}");

    // Ended, and started again at the same port: the agent reaches it as it did.
    kill(pid);
    let (pid, again) = kept(&c, &root, Some(pid)).await;
    assert_eq!(again, port, "the same port");
    let r = said(&c, &a, "team-call list_chats").await;
    assert!(r.contains("[team list_chats: "), "{r}");
    let moved = |p: &Value| {
        items(p)
            .iter()
            .any(|i| i["kind"] == "notice" && i["code"] == "team_mcp_moved")
    };
    assert!(!moved(&page(&c, &a).await), "nothing moved");

    // Ended while something else holds its port: the next one listens elsewhere, and the
    // chat says its agent lost the tools.
    kill(pid);
    let mut check = tokio::time::interval(Duration::from_millis(20));
    let held = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            check.tick().await;
            if let Ok(l) = std::net::TcpListener::bind(("127.0.0.1", port)) {
                return l;
            }
        }
    })
    .await
    .expect("the port is free once it ended");
    // While the hub has no endpoint, an agent that starts gets its own stdio server, never the
    // old address (once the next one is up, it gets that one's).
    let late = dir.path().join("w2-mcp-http");
    start(&c, &late).await;
    let s = &given(&late)[0];
    if s["type"] == "http" {
        assert_ne!(
            s["url"],
            json!(format!("http://127.0.0.1:{port}/mcp")),
            "the old address"
        );
    } else {
        assert_eq!(s["args"], json!(["mcp"]), "{s}");
    }
    let (_, elsewhere) = kept(&c, &root, Some(pid)).await;
    assert_ne!(elsewhere, port);
    let p = page_until(&c, &a, moved).await;
    let notice = items(&p)
        .into_iter()
        .find(|i| i["code"] == "team_mcp_moved")
        .unwrap();
    assert!(
        notice["text"].as_str().unwrap().contains("next session"),
        "{notice}"
    );
    // Nothing at the old address: its calls fail until its next session.
    drop(held);
    let r = said(&c, &a, "team-call list_chats").await;
    assert!(r.contains("[team server did not answer]"), "{r}");
    stop(c, &root).await;
}

/// HUB-32: a token for each session of a chat's agent, dropped when the chat sleeps or closes;
/// one dropped, or one never made, opens nothing (401).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chats_token_is_made_for_each_session_and_dropped_when_it_sleeps_or_closes() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(quick_sleep(&root)).await.unwrap();
    let (_, port) = kept(&c, &root, None).await;
    let web = dir.path().join("w-mcp-http");
    let a = start(&c, &web).await;
    let first = http_token(&web);
    assert_eq!(list_status(port, &first), 200, "its own token opens it");
    assert_eq!(list_status(port, &"0".repeat(64)), 401, "one never made");

    // Asleep: its agent is gone, and its token with it.
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        while !sleeping(&c, &a).await {
            check.tick().await;
        }
    })
    .await
    .expect("it sleeps");
    assert_eq!(list_status(port, &first), 401, "dropped when it sleeps");

    // Woken: a new session, a new token; the old one still opens nothing.
    let r = said(&c, &a, "team-call list_chats {}").await;
    assert!(r.contains("[team list_chats: "), "{r}");
    let second = http_token(&web);
    assert_ne!(second, first, "a new token for the new session");
    assert_eq!(list_status(port, &first), 401);

    // Closed: dropped too.
    c.call_raw("chat.close", json!({"chat": a, "stop": true}))
        .await
        .unwrap();
    assert_eq!(list_status(port, &second), 401, "dropped when it closes");
    stop(c, &root).await;
}

/// The processes under `top` (its children, theirs, and so on): pid, and the command line.
fn under(top: u32) -> Vec<(u32, Vec<String>)> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    // Linux lists a process's threads as processes under it: they are the process itself.
    let all: Vec<(u32, u32, Vec<String>)> = sys
        .processes()
        .values()
        .filter(|p| p.thread_kind().is_none())
        .map(|p| {
            let cmd = p
                .cmd()
                .iter()
                .map(|a| a.to_string_lossy().to_string())
                .collect();
            (
                p.pid().as_u32(),
                p.parent().map_or(0, |pp| pp.as_u32()),
                cmd,
            )
        })
        .collect();
    let mut found = vec![top];
    let mut out = Vec::new();
    while let Some(parent) = found.pop() {
        for (pid, ppid, cmd) in &all {
            if *ppid == parent && *pid != parent {
                found.push(*pid);
                out.push((*pid, cmd.clone()));
            }
        }
    }
    out
}

/// HUB-31: 20 team chats whose agents take HTTP cost one `faustiand mcp serve`: each agent is
/// given the same address, reaches it, and no chat has a `faustiand mcp` of its own (v2 kept
/// a Node server for each chat).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn twenty_chats_that_take_http_cost_one_endpoint_process() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (serve, port) = kept(&c, &root, None).await;
    let url = json!(format!("http://127.0.0.1:{port}/mcp"));
    let mut chats = Vec::new();
    for n in 0..20 {
        let web = dir.path().join(format!("w{n}-mcp-http"));
        let chat = start(&c, &web).await;
        let r = said(&c, &chat, "team-call list_chats {}").await;
        assert!(r.contains("[team list_chats: "), "{n}: {r}");
        let s = &given(&web)[0];
        // Not the whole entry: a stdio one carries its token.
        assert_eq!(s["type"], "http", "{n}: given {}", s["args"]);
        assert_eq!(s["url"], url, "{n}: the one endpoint");
        chats.push(chat);
    }

    let hub = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    let tree = under(hub);
    let mcp: Vec<&(u32, Vec<String>)> = tree
        .iter()
        .filter(|(_, cmd)| cmd.get(1).map(String::as_str) == Some("mcp"))
        .collect();
    assert_eq!(mcp.len(), 1, "one MCP process for 20 chats: {mcp:?}");
    assert_eq!(
        u64::from(mcp[0].0),
        serve,
        "the hub's endpoint, the same all along"
    );
    assert_eq!(
        mcp[0].1.get(2).map(String::as_str),
        Some("serve"),
        "{mcp:?}"
    );
    let agents = tree
        .iter()
        .filter(|(_, cmd)| cmd.first().is_some_and(|a| a.contains("faustian-acp-stub")))
        .count();
    assert_eq!(agents, 20, "the 20 agents are up meanwhile: {tree:?}");
    stop(c, &root).await;
}
