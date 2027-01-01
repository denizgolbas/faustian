//! `faustiand mcp serve` (HUB-31): one local HTTP MCP endpoint for every team chat of a data
//! root. Each chat calls it with its own team token and is answered as itself; what is not a
//! team chat on this machine is refused (no or an unknown token 401, an `Origin` or another
//! `Host` 403, a body over the limit 413). One runs per data root; its `run/mcp.json` says
//! where, with no token, and one a dead process left is replaced. The hub keeps one while it
//! runs, and it ends with the hub.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fv")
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

/// Starts a team chat in `folder` and waits for the answer to its first message.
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
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 20}))
                .await
                .unwrap();
            let answered = p["items"].as_array().unwrap().iter().any(|i| {
                i["kind"] == "agent" && i["text"].as_str().is_some_and(|t| t.starts_with("echo:"))
            });
            if answered && p["meta"]["state"] == "idle" {
                return;
            }
        }
    })
    .await
    .expect("answered in time");
    chat
}

/// The chat's team token, as the stand-in wrote the MCP servers it was given (its `mcp.json`,
/// in its scratch folder).
fn token_of(folder: &Path) -> String {
    let s: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap()).unwrap();
    s[0]["env"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "FAUSTIAN_TEAM_TOKEN")
        .and_then(|e| e["value"].as_str())
        .unwrap()
        .to_string()
}

/// A `faustiand mcp serve` process, ended when dropped (a failed test leaves none behind).
struct Serve(Child);

impl Serve {
    fn id(&self) -> u32 {
        self.0.id()
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `faustiand mcp serve` for `root`, its standard error into `err`.
fn serve(root: &Root, err: &Path) -> Serve {
    Serve(
        Command::new(env!("CARGO_BIN_EXE_faustiand"))
            .args(["mcp", "serve", "--home"])
            .arg(root.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(err).unwrap())
            .spawn()
            .unwrap(),
    )
}

/// `run/mcp.json` once it names the process `pid`.
async fn info_of(root: &Root, pid: u32) -> Value {
    let file = root.path().join("run").join("mcp.json");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            check.tick().await;
            let info = std::fs::read_to_string(&file)
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok());
            if let Some(i) = info.filter(|i| i["pid"] == pid) {
                return i;
            }
        }
    })
    .await
    .expect("mcp.json names the endpoint within 10 s")
}

fn end(child: Serve) {
    drop(child);
}

/// The endpoint the hub keeps: `run/mcp.json` once it names a live process other than `not`.
async fn kept(root: &Root, not: Option<u64>) -> Value {
    let file = root.path().join("run").join("mcp.json");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let info = std::fs::read_to_string(&file)
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok());
            if let Some(i) = info.filter(|i| {
                let pid = i["pid"].as_u64().unwrap_or(0);
                Some(pid) != not && pid_alive(pid as u32)
            }) {
                return i;
            }
        }
    })
    .await
    .expect("the hub's endpoint within 20 s")
}

fn port_of(info: &Value) -> u16 {
    u16::try_from(info["port"].as_u64().unwrap()).unwrap()
}

fn kill(pid: u64) {
    #[cfg(unix)]
    let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
    #[cfg(windows)]
    let _ = Command::new("taskkill")
        .args(["/F", "/PID", &pid.to_string()])
        .status();
}

async fn ends(pid: u64, what: &str) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid as u32) {
            check.tick().await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{what} ends within 10 s"));
}

/// One HTTP request to the endpoint, as it is written (`head`: the lines after the request
/// line); its status and body.
fn request(port: u16, line: &str, head: &[String], body: &[u8]) -> (u16, String) {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let mut out = format!("{line} HTTP/1.1\r\n");
    for h in head {
        out.push_str(h);
        out.push_str("\r\n");
    }
    out.push_str("Connection: close\r\n\r\n");
    s.write_all(out.as_bytes()).unwrap();
    let _ = s.write_all(body);
    let mut got = Vec::new();
    let _ = s.read_to_end(&mut got);
    let text = String::from_utf8_lossy(&got).to_string();
    let status = text
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or_else(|| panic!("no status in {text:?}"));
    let body = text
        .split_once("\r\n\r\n")
        .map_or("", |(_, b)| b)
        .to_string();
    (status, body)
}

/// A JSON-RPC message posted as a chat's agent would: to `/mcp`, with `token`.
fn post(port: u16, token: Option<&str>, m: &Value) -> (u16, String) {
    let body = m.to_string();
    let mut head = vec![
        format!("Host: 127.0.0.1:{port}"),
        "Content-Type: application/json".into(),
        "Accept: application/json, text/event-stream".into(),
        format!("Content-Length: {}", body.len()),
    ];
    if let Some(t) = token {
        head.push(format!("Authorization: Bearer {t}"));
    }
    request(port, "POST /mcp", &head, body.as_bytes())
}

fn tool(port: u16, token: &str, name: &str, args: Value) -> (u16, Value) {
    let (status, body) = post(
        port,
        Some(token),
        &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": name, "arguments": args}}),
    );
    (status, serde_json::from_str(&body).unwrap_or(Value::Null))
}

/// The start of an answer, for a failure message.
fn short(v: &Value) -> String {
    v.to_string().chars().take(300).collect()
}

/// The text of a tool call's answer.
fn text(answer: &Value) -> &str {
    answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_serve_process_answers_twenty_team_chats_each_as_itself() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let mut chats = Vec::new();
    for n in 0..20 {
        let folder = dir.path().join(format!("w{n}"));
        let key = start(&c, &folder).await;
        chats.push((key, token_of(&folder)));
    }
    // The one the hub keeps.
    let info = kept(&root, None).await;
    let (pid, port) = (info["pid"].as_u64().unwrap(), port_of(&info));
    // Where it listens, and nothing else: no token.
    let mut keys: Vec<&String> = info.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["pid", "port"], "{info}");

    for (n, (key, token)) in chats.iter().enumerate() {
        // Each session keeps the version its initialize agreed on: the first chat's, an older
        // one, has no structured results.
        let version = if n == 0 { "2024-11-05" } else { "2025-06-18" };
        let (status, body) = post(
            port,
            Some(token),
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocolVersion": version, "capabilities": {},
                    "clientInfo": {"name": "stand-in", "version": "1"}}}),
        );
        assert_eq!(status, 200, "{body}");
        assert!(
            body.contains(&format!("\"protocolVersion\":\"{version}\"")),
            "{body}"
        );
        let (status, _) = post(
            port,
            Some(token),
            &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        );
        assert_eq!(status, 202, "a notification has no answer");
        let (status, listed) = tool(port, token, "list_chats", json!({}));
        assert_eq!(status, 200, "{listed}");
        let shown: Value = serde_json::from_str(text(&listed)).unwrap_or_default();
        let rows = if n == 0 {
            assert!(
                listed["result"].get("structuredContent").is_none(),
                "{}",
                short(&listed)
            );
            &shown["chats"]
        } else {
            &listed["result"]["structuredContent"]["chats"]
        };
        let rows = rows
            .as_array()
            .unwrap_or_else(|| panic!("{}", short(&listed)));
        assert_eq!(rows.len(), 20, "{}", short(&listed));
        // Each as itself: its own chat is the one it may not stop.
        let (_, own) = tool(port, token, "stop", json!({"chat": key}));
        assert!(text(&own).starts_with("team_own_chat"), "{key}: {own}");
    }
    // Another chat's token is that chat, not this one: chat 1 stops chat 0's turn as another.
    let (_, other) = tool(port, &chats[1].1, "stop", json!({"chat": chats[0].0}));
    assert!(!text(&other).contains("team_own_chat"), "{other}");

    // A second one for the same data root ends at once and leaves the first's file as it is.
    let err2 = dir.path().join("serve2.err");
    let mut second = serve(&root, &err2);
    let status = second.0.wait().unwrap();
    assert!(status.success(), "{status:?}");
    assert!(
        std::fs::read_to_string(&err2)
            .unwrap()
            .contains("already running"),
    );
    assert_eq!(info_of(&root, pid as u32).await["port"], port);

    stop(c, &root).await;
    // What it said is in the hub's log, with no token.
    let said = std::fs::read_to_string(root.log_file()).unwrap();
    for (_, token) in &chats {
        assert!(
            !said.contains(token.as_str()),
            "a token in what it said: {said}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_endpoint_refuses_what_is_not_a_team_chat_on_this_machine() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let folder = dir.path().join("w");
    let chat = start(&c, &folder).await;
    let token = token_of(&folder);
    let port = port_of(&kept(&root, None).await);
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});

    let (status, _) = post(port, Some(&token), &list);
    assert_eq!(status, 200, "the chat's own token opens it");
    // No token, or one the hub does not know.
    assert_eq!(post(port, None, &list).0, 401);
    let unknown = "0".repeat(64);
    assert_eq!(post(port, Some(&unknown), &list).0, 401);

    let body = list.to_string();
    let head = |extra: &[&str]| -> Vec<String> {
        let mut h = vec![
            format!("Content-Length: {}", body.len()),
            format!("Authorization: Bearer {token}"),
        ];
        h.extend(extra.iter().map(|s| s.to_string()));
        h
    };
    // A web page (an Origin), a DNS rebinding (another Host), or no Host at all.
    let host = format!("Host: 127.0.0.1:{port}");
    for (extra, why) in [
        (
            vec![host.as_str(), "Origin: http://example.test"],
            "an Origin",
        ),
        (vec!["Host: example.test"], "another Host"),
        (vec![], "no Host"),
    ] {
        let (status, _) = request(port, "POST /mcp", &head(&extra), body.as_bytes());
        assert_eq!(status, 403, "{why}");
    }
    let localhost = format!("Host: localhost:{port}");
    let (status, _) = request(port, "POST /mcp", &head(&[&localhost]), body.as_bytes());
    assert_eq!(status, 200, "localhost is this machine too");
    assert_eq!(
        request(port, "POST /other", &head(&[&host]), body.as_bytes()).0,
        404
    );
    assert_eq!(request(port, "GET /mcp", &head(&[&host]), b"").0, 405);
    // A body over the limit.
    let over = faustiand::mcp::serve::BODY_MAX + 1;
    let big = [
        host.clone(),
        format!("Authorization: Bearer {token}"),
        format!("Content-Length: {over}"),
    ];
    assert_eq!(request(port, "POST /mcp", &big, b"").0, 413);

    // A closed chat's token no longer opens anything.
    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    let (status, _) = tool(port, &token, "list_chats", json!({}));
    assert_eq!(status, 401, "closed");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&root.path().join("run").join("mcp.json")), 0o600);
        assert_eq!(mode(&root.path().join("run")), 0o700);
    }
    stop(c, &root).await;
    let said = std::fs::read_to_string(root.log_file()).unwrap();
    assert!(!said.contains(&token), "a token in what it said: {said}");
}

/// A `run/mcp.json` a dead process left is replaced, and the lock is taken again after one ends.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stale_mcp_json_is_replaced_and_the_lock_taken_again() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let run = root.path().join("run");
    std::fs::create_dir_all(&run).unwrap();
    std::fs::write(
        run.join("mcp.json"),
        json!({"port": 1, "pid": 1}).to_string(),
    )
    .unwrap();
    let err = dir.path().join("serve.err");
    let first = serve(&root, &err);
    let info = info_of(&root, first.id()).await;
    assert_ne!(info["port"], 1, "{info}");
    end(first);
    let second = serve(&root, &err);
    let info = info_of(&root, second.id()).await;
    assert_ne!(info["port"], 1, "{info}");
    end(second);
}

/// The hub keeps one endpoint: started with it (its port in the hub's log), started again when
/// it ends, and ended with the hub, even one that was killed (its input closes then).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_hub_keeps_one_endpoint_and_it_ends_with_the_hub() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let first = kept(&root, None).await;
    let pid = first["pid"].as_u64().unwrap();
    assert_eq!(post(port_of(&first), None, &list).0, 401, "it answers");
    let log = std::fs::read_to_string(root.log_file()).unwrap();
    assert!(
        log.lines()
            .any(|l| l.contains(" mcp.serve {")
                && l.contains(&format!("\"port\":{}", first["port"]))),
        "{log}"
    );

    // Ended: another comes.
    kill(pid);
    let again = kept(&root, Some(pid)).await;
    let pid = again["pid"].as_u64().unwrap();
    assert_eq!(post(port_of(&again), None, &list).0, 401, "it answers");

    // The hub ends: so does it.
    let hub = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    stop(c, &root).await;
    ends(pid, "the endpoint of a hub that stopped").await;

    // A hub killed: its endpoint ends too.
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let next = kept(&root, Some(pid)).await;
    let pid = next["pid"].as_u64().unwrap();
    let hub2 = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    assert_ne!(hub, hub2);
    kill(u64::from(hub2));
    ends(pid, "the endpoint of a hub that was killed").await;
    drop(c);
}

/// A call whose caller hung up (an HTTP request cut while it waits for another chat's answer)
/// holds nothing: the chat's next call is answered at once, as itself, and the answer it waited
/// for may be waited for again (nbhdjh: a request after a lost one stayed unanswered).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_whose_caller_hung_up_holds_nothing_up() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (fa, fb) = (dir.path().join("wa"), dir.path().join("wb"));
    let _a = start(&c, &fa).await;
    let b = start(&c, &fb).await;
    let token = token_of(&fa);
    let port = port_of(&kept(&root, None).await);

    // A slow answer: B streams for a while.
    let (status, sent) = tool(
        port,
        &token,
        "send_message",
        json!({"chat": b, "text": "slow, please"}),
    );
    assert_eq!(status, 200, "{sent}");
    let id = sent["result"]["structuredContent"]["messageId"]
        .as_str()
        .unwrap_or_else(|| panic!("{sent}"))
        .to_string();

    // A waits for it, and hangs up while it waits.
    let body = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
        "params": {"name": "wait_reply", "arguments": {"messageId": id, "timeoutSeconds": 60}}})
    .to_string();
    let mut cut = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        cut,
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    // sleep-ok: the request must reach the hub before it is cut; nothing outside says it has.
    tokio::time::sleep(Duration::from_millis(500)).await;
    drop(cut);

    // Its next call is answered now, with its own answer.
    let started = std::time::Instant::now();
    let (status, listed) = tool(port, &token, "list_chats", json!({}));
    assert_eq!(status, 200, "{listed}");
    assert!(
        listed["result"]["structuredContent"]["chats"].is_array(),
        "the answer to list_chats: {}",
        short(&listed)
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "list_chats waited {:?} behind the call that was cut",
        started.elapsed()
    );
    // And no call waits for the answer any more: it may be waited for again.
    let (_, again) = tool(
        port,
        &token,
        "wait_reply",
        json!({"messageId": id, "timeoutSeconds": 1}),
    );
    assert!(
        !text(&again).contains("team_already_waiting"),
        "the cut call still waits: {}",
        short(&again)
    );
    stop(c, &root).await;
}
