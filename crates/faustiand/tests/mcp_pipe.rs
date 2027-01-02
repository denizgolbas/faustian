//! #103 (HUB-07): `faustiand mcp` is a thin pipe to the hub's team socket, and it never hangs
//! on a hub that does. A hub that takes the connection and says nothing is waited for at most
//! [`faustiand::mcp::HELLO_WAIT`] from then; the call is then answered here in v2's words for a
//! hub that does not answer ([`faustiand::mcp::NOT_ANSWERING`]), and what the server answers
//! itself (initialize, an agent's tools/list) does not wait at all. A hub that answers late,
//! within the wait, is used as ever. A call whose connection ends under it is answered so and
//! never sent again.

mod guard;

use faustian_hub_life::Root;
use faustian_hub_wire::Listener;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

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

/// A token made up for this test (no hub knows it).
const TOKEN: &str = "made-up-team-token-for-this-test-only";

/// `faustiand mcp` with `env` and `args`: initialize, then `lines` (method and params); the
/// answers by id, each with when it came (since the start).
fn run(args: &[&str], env: &[(&str, String)], lines: &[(&str, Value)]) -> Vec<(Value, Duration)> {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_faustiand"));
    cmd.arg("mcp")
        .args(args)
        .env_remove("FAUSTIAN_TEAM_TOKEN")
        .env_remove("FAUSTIAN_TEAM_ADDRESS")
        .env_remove("FAUSTIAN_MCP_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let started = Instant::now();
    let mut child = cmd.spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut all = vec![
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "stand-in", "version": "1"}}}),
    ];
    for (n, (method, params)) in lines.iter().enumerate() {
        all.push(json!({"jsonrpc": "2.0", "id": n + 1, "method": method, "params": params}));
    }
    for l in &all {
        writeln!(input, "{l}").unwrap();
    }
    drop(input);
    let out = std::io::BufReader::new(child.stdout.take().unwrap());
    let answers = out
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str(&l).ok())
        .map(|v| (v, started.elapsed()))
        .collect();
    child.wait().unwrap();
    answers
}

fn text(answer: &Value) -> &str {
    answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("")
}

fn list_chats() -> (&'static str, Value) {
    ("tools/call", json!({"name": "list_chats", "arguments": {}}))
}

/// A team socket that takes every connection and never says a word (a hung hub), kept open.
async fn hung(address: &faustian_link::discover::Address) {
    let mut listener = Listener::bind(address).unwrap();
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok(io) = listener.accept().await {
            held.push(io);
        }
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hub_that_takes_the_connection_and_says_nothing_is_not_waited_for() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path().join("remote")).unwrap();
    let address = faustiand::team::address(root.path(), &root.address());
    hung(&address).await;
    let wait = faustiand::mcp::HELLO_WAIT;

    // An agent: initialize at once; tools/list and each call within the wait, the calls in the
    // words for a hub that does not answer (it runs: not "not running").
    let agent = tokio::task::spawn_blocking({
        let env = vec![
            ("FAUSTIAN_TEAM_TOKEN", TOKEN.to_string()),
            (
                "FAUSTIAN_TEAM_ADDRESS",
                faustiand::team::address_text(&address),
            ),
        ];
        move || {
            run(
                &[],
                &env,
                &[("tools/list", json!({})), list_chats(), list_chats()],
            )
        }
    });
    // An outside client: its tools/list asks the hub for its grants, within the wait too.
    let outside = tokio::task::spawn_blocking({
        let home = root.path().to_string_lossy().into_owned();
        move || {
            run(
                &["--home", &home],
                &[("FAUSTIAN_MCP_TOKEN", TOKEN.to_string())],
                &[("tools/list", json!({})), list_chats()],
            )
        }
    });
    let limit = Duration::from_secs(30);
    let agent = tokio::time::timeout(limit, agent)
        .await
        .expect("the agent's server answers everything")
        .unwrap();
    let outside = tokio::time::timeout(limit, outside)
        .await
        .expect("the outside client's server answers everything")
        .unwrap();

    assert_eq!(agent.len(), 4, "{agent:?}");
    let (init, at) = &agent[0];
    assert!(init["result"]["protocolVersion"].is_string(), "{init}");
    assert!(*at < wait, "initialize waited for the hub: {at:?}");
    // Its tools/list asks the hub whether the user lets agents make projects, within the wait;
    // with no answer, create_project is not listed (v2's server).
    let names: Vec<&str> = agent[1].0["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(names.contains(&"list_chats"), "{names:?}");
    assert!(!names.contains(&"create_project"), "{names:?}");
    assert!(
        agent[1].1 < wait * 2,
        "tools/list waited past the wait: {:?}",
        agent[1].1
    );
    for (answer, at) in &agent[2..] {
        assert_eq!(answer["result"]["isError"], true, "{answer}");
        assert_eq!(text(answer), faustiand::mcp::NOT_ANSWERING, "{answer}");
        assert!(*at < wait * 4, "{at:?}");
    }

    assert_eq!(outside.len(), 3, "{outside:?}");
    assert!(
        outside[1].0["result"]["tools"].is_array(),
        "{}",
        outside[1].0
    );
    assert_eq!(
        text(&outside[2].0),
        faustiand::mcp::NOT_ANSWERING,
        "{}",
        outside[2].0
    );
    for (answer, at) in &outside {
        assert!(*at < wait * 3, "{answer}: {at:?}");
    }
}

/// A team socket that takes the token, reads one call and hangs up before it answers; every
/// later connection is taken too. What came on all of them.
async fn drops_the_call(address: &faustian_link::discover::Address) -> Arc<Mutex<Vec<String>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut listener = Listener::bind(address).unwrap();
    let kept = seen.clone();
    tokio::spawn(async move {
        let mut first = true;
        let mut held = Vec::new();
        while let Ok(io) = listener.accept().await {
            let (r, mut w) = tokio::io::split(io);
            let mut r = tokio::io::BufReader::new(r);
            let mut hello = String::new();
            if r.read_line(&mut hello).await.unwrap_or(0) == 0 {
                continue;
            }
            w.write_all(b"{\"ok\":true}\n").await.unwrap();
            if first {
                first = false;
                let mut call = String::new();
                r.read_line(&mut call).await.unwrap();
                kept.lock().unwrap().push(call);
                // Hung up under the call.
                continue;
            }
            let kept = kept.clone();
            held.push(tokio::spawn(async move {
                let mut line = String::new();
                while r.read_line(&mut line).await.unwrap_or(0) > 0 {
                    kept.lock().unwrap().push(std::mem::take(&mut line));
                }
                drop(w);
            }));
        }
    });
    seen
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_whose_connection_ends_under_it_is_never_sent_again() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path().join("remote")).unwrap();
    let address = faustiand::team::address(root.path(), &root.address());
    let seen = drops_the_call(&address).await;
    let sent = (
        "tools/call",
        json!({"name": "send_message", "arguments": {"chat": "b", "text": "only once"}}),
    );
    let answers = tokio::task::spawn_blocking({
        let env = vec![
            ("FAUSTIAN_TEAM_TOKEN", TOKEN.to_string()),
            (
                "FAUSTIAN_TEAM_ADDRESS",
                faustiand::team::address_text(&address),
            ),
        ];
        move || run(&[], &env, &[sent])
    });
    let answers = tokio::time::timeout(Duration::from_secs(30), answers)
        .await
        .expect("answered")
        .unwrap();
    assert_eq!(answers.len(), 2, "{answers:?}");
    let answer = &answers[1].0;
    assert_eq!(answer["result"]["isError"], true, "{answer}");
    assert!(text(answer) == faustiand::mcp::NOT_RUNNING, "{answer}");
    let calls: Vec<String> = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l.contains("team.send"))
        .cloned()
        .collect();
    assert_eq!(calls.len(), 1, "sent once: {calls:?}");
}

/// A team socket that answers each token a second late (a hub still busy starting), then each
/// call with no chats.
async fn late(address: &faustian_link::discover::Address) {
    let mut listener = Listener::bind(address).unwrap();
    tokio::spawn(async move {
        while let Ok(io) = listener.accept().await {
            tokio::spawn(async move {
                let (r, mut w) = tokio::io::split(io);
                let mut r = tokio::io::BufReader::new(r);
                let mut line = String::new();
                if r.read_line(&mut line).await.unwrap_or(0) == 0 {
                    return;
                }
                // sleep-ok: the hub answers late on purpose, within the wait.
                tokio::time::sleep(Duration::from_secs(1)).await;
                w.write_all(b"{\"ok\":true}\n").await.unwrap();
                line.clear();
                while r.read_line(&mut line).await.unwrap_or(0) > 0 {
                    let m: Value = serde_json::from_str(&line).unwrap();
                    let answer = json!({"id": m["id"], "result": {"chats": []}});
                    w.write_all(format!("{answer}\n").as_bytes()).await.unwrap();
                    line.clear();
                }
            });
        }
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hub_that_answers_late_within_the_wait_is_used() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path().join("remote")).unwrap();
    let address = faustiand::team::address(root.path(), &root.address());
    late(&address).await;
    let answers = tokio::task::spawn_blocking({
        let env = vec![
            ("FAUSTIAN_TEAM_TOKEN", TOKEN.to_string()),
            (
                "FAUSTIAN_TEAM_ADDRESS",
                faustiand::team::address_text(&address),
            ),
        ];
        move || run(&[], &env, &[list_chats()])
    });
    let answers = tokio::time::timeout(Duration::from_secs(30), answers)
        .await
        .expect("answered")
        .unwrap();
    assert_eq!(answers.len(), 2, "{answers:?}");
    let answer = &answers[1].0;
    assert_ne!(answer["result"]["isError"], true, "{answer}");
    assert_eq!(
        answer["result"]["structuredContent"],
        json!({"chats": []}),
        "{answer}"
    );
}

/// No hub at the address (nothing listens: Faustian is not running): the dial fails at once, so
/// the call is answered at once as the hub not running, never after the wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_hub_at_all_is_said_at_once_as_not_running() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path().join("remote")).unwrap();
    let address = faustiand::team::address(root.path(), &root.address());
    let wait = faustiand::mcp::HELLO_WAIT;
    let (agent, outside) = tokio::task::spawn_blocking({
        let env = vec![
            ("FAUSTIAN_TEAM_TOKEN", TOKEN.to_string()),
            (
                "FAUSTIAN_TEAM_ADDRESS",
                faustiand::team::address_text(&address),
            ),
        ];
        let home = root.path().to_string_lossy().into_owned();
        move || {
            (
                run(&[], &env, &[list_chats()]),
                run(
                    &["--home", &home],
                    &[("FAUSTIAN_MCP_TOKEN", TOKEN.to_string())],
                    &[list_chats()],
                ),
            )
        }
    })
    .await
    .unwrap();
    let (answer, at) = &agent[1];
    assert!(text(answer) == faustiand::mcp::NOT_RUNNING, "{answer}");
    assert!(*at < wait, "the agent's call waited: {at:?}");
    let (answer, at) = &outside[1];
    assert_eq!(text(answer), faustiand::mcp::NOT_RUNNING, "{answer}");
    assert!(*at < wait, "the outside client's call waited: {at:?}");
}

/// v2's mcp-server.test.js with Faustian closed (g19yb1): an agent is shown its tools without
/// the hub, v2's (`AGENT_TOOLS`) among them, and every one of v2's answers "Faustian is not
/// running", those whose ops are not in v3 yet too. "Bilerek farklı": the list also has v3's own
/// tools (set_chat_flag, create_items, update_items, get_limits, set_limit), so it is not v2's
/// list exactly, as v2's check wants it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_faustian_closed_an_agent_lists_v2s_tools_and_each_says_it_is_not_running() {
    const AGENT_TOOLS: [&str; 13] = [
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
    ];
    const V3_OWN: [&str; 5] = [
        "create_items",
        "get_limits",
        "set_chat_flag",
        "set_limit",
        "update_items",
    ];
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path().join("remote")).unwrap();
    let address = faustiand::team::address(root.path(), &root.address());
    let mut lines = vec![("tools/list", json!({}))];
    lines.extend(
        AGENT_TOOLS
            .iter()
            .map(|t| ("tools/call", json!({"name": t, "arguments": {}}))),
    );
    let answers = tokio::task::spawn_blocking({
        let env = vec![
            ("FAUSTIAN_TEAM_TOKEN", TOKEN.to_string()),
            (
                "FAUSTIAN_TEAM_ADDRESS",
                faustiand::team::address_text(&address),
            ),
        ];
        move || run(&[], &env, &lines)
    })
    .await
    .unwrap();
    let mut names: Vec<&str> = answers[1].0["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    names.sort_unstable();
    let mut wanted: Vec<&str> = AGENT_TOOLS.iter().chain(V3_OWN.iter()).copied().collect();
    wanted.sort_unstable();
    assert_eq!(names, wanted);
    for (tool, (answer, _)) in AGENT_TOOLS.iter().zip(&answers[2..]) {
        assert_eq!(answer["result"]["isError"], true, "{tool}: {answer}");
        assert_eq!(text(answer), faustiand::mcp::NOT_RUNNING, "{tool}");
    }
    assert_eq!(answers.len(), 2 + AGENT_TOOLS.len());
}

/// A team socket that takes every connection, says nothing, and counts how many are open at
/// once: each is open until the server closes it.
async fn counted(address: &faustian_link::discover::Address) -> Arc<Mutex<(usize, usize, usize)>> {
    let seen = Arc::new(Mutex::new((0, 0, 0)));
    let mut listener = Listener::bind(address).unwrap();
    let counts = seen.clone();
    tokio::spawn(async move {
        while let Ok(io) = listener.accept().await {
            {
                let mut c = counts.lock().unwrap();
                c.0 += 1;
                c.1 += 1;
                c.2 = c.2.max(c.1);
            }
            let counts = counts.clone();
            tokio::spawn(async move {
                let mut lines = tokio::io::BufReader::new(io).lines();
                while let Ok(Some(_)) = lines.next_line().await {}
                counts.lock().unwrap().1 -= 1;
            });
        }
    });
    seen
}

/// g19yb1: a client that sends many calls at once opens no more than
/// [`faustiand::mcp::CALLS_AT_ONCE`] hub connections (plan/18 `mcp.callsAtOnce`); the calls past
/// them wait for one to end and are answered too, none refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn many_calls_at_once_open_no_more_hub_connections_than_the_bound() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path().join("remote")).unwrap();
    let address = faustiand::team::address(root.path(), &root.address());
    let seen = counted(&address).await;
    let most = faustiand::mcp::CALLS_AT_ONCE;
    let calls = most + 8;
    let answers = tokio::task::spawn_blocking({
        let env = vec![
            ("FAUSTIAN_TEAM_TOKEN", TOKEN.to_string()),
            (
                "FAUSTIAN_TEAM_ADDRESS",
                faustiand::team::address_text(&address),
            ),
        ];
        move || run(&[], &env, &vec![list_chats(); calls])
    });
    let answers = tokio::time::timeout(Duration::from_secs(120), answers)
        .await
        .expect("every call is answered")
        .unwrap();
    assert_eq!(answers.len(), calls + 1, "initialize and each call");
    for (answer, _) in &answers[1..] {
        assert_eq!(text(answer), faustiand::mcp::NOT_ANSWERING, "{answer}");
    }
    let (opened, _, at_once) = *seen.lock().unwrap();
    assert_eq!(opened, calls, "one connection a call");
    assert!(
        at_once <= most,
        "{at_once} hub connections open at once, more than {most}"
    );
}
