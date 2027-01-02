//! An agent changes a limit (MCP `set_limit`, item 0zx3k0; plan/18 §2), here with the tool
//! itself, as `faustiand mcp` with its chat's token: a neutral limit, or any made tighter, at once; a
//! protective or security one made looser only after the owner allows it on a card in the agent's own chat, whose title is the
//! warning line. Denied, or not answered in time, nothing is written. Only the app answers the
//! card. Each change is a line of the limit history with who, from where and how it was
//! approved. Only a scratch data root.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_proto::Role;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("flc")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root, ask_seconds: u64) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1")
            .env("FAUSTIAN_REACH_ASK_SECONDS", ask_seconds.to_string())
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

/// As the Faustian app connects, the hub's proven window: the only connection that answers a
/// card.
fn ui(o: HubOpts) -> HubOpts {
    window::proven(o)
}

/// A team agent's chat and what its MCP server is given: the data root, its token and address.
#[derive(Clone)]
struct Agent {
    chat: String,
    root: Root,
    token: String,
    address: String,
}

async fn start(c: &HubClient, root: &Root, folder: &Path) -> Agent {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(),
                "prompt": "hello", "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    // Its session is up (and its MCP server written) once its first turn is over.
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 1}))
                .await
                .unwrap();
            if p["meta"]["state"] == "idle" {
                return;
            }
        }
    })
    .await
    .expect("the agent's first turn ends");
    let given: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap()).unwrap();
    let env_of = |name: &str| {
        given[0]["env"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == name)
            .and_then(|e| e["value"].as_str())
            .unwrap()
            .to_string()
    };
    Agent {
        chat,
        root: root.clone(),
        token: env_of("FAUSTIAN_TEAM_TOKEN"),
        address: env_of("FAUSTIAN_TEAM_ADDRESS"),
    }
}

/// The agent calls `set_limit` with `args` (`faustiand mcp` with its chat's token): what the
/// tool gives it, once it does; an error as its text.
fn agent_sets(
    agent: &Agent,
    args: Value,
) -> impl std::future::Future<Output = Result<Value, String>> + use<> {
    let agent = agent.clone();
    async move {
        tokio::task::spawn_blocking(move || {
            let mut child = Command::new(env!("CARGO_BIN_EXE_faustiand"))
                .args(["mcp", "--home"])
                .arg(agent.root.path())
                .env_remove("FAUSTIAN_MCP_TOKEN")
                .env("HOME", agent.root.path().join("home"))
                .env("FAUSTIAN_TEAM_TOKEN", &agent.token)
                .env("FAUSTIAN_TEAM_ADDRESS", &agent.address)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let mut input = child.stdin.take().unwrap();
            for l in [
                json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
                    "protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": {"name": "agent", "version": "1"}}}),
                json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": "set_limit", "arguments": args}}),
            ] {
                writeln!(input, "{l}").unwrap();
            }
            drop(input);
            let out = std::io::BufReader::new(child.stdout.take().unwrap());
            let answer = out
                .lines()
                .map_while(Result::ok)
                .filter_map(|l| serde_json::from_str::<Value>(&l).ok())
                .find(|a| a["id"] == 1)
                .expect("an answer to set_limit");
            child.wait().unwrap();
            let r = &answer["result"];
            if r["isError"] == true {
                Err(r["content"][0]["text"].as_str().unwrap().to_string())
            } else {
                Ok(r["structuredContent"].clone())
            }
        })
        .await
        .unwrap()
    }
}

async fn value(c: &HubClient, key: &str) -> Value {
    c.call_raw("limits.list", json!({"key": key}))
        .await
        .unwrap()["limits"][0]["parts"][0]["value"]
        .clone()
}

async fn lines(c: &HubClient) -> Vec<Value> {
    c.call_raw("limits.history", json!({})).await.unwrap()["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let mut l = l.clone();
            l.as_object_mut().unwrap().remove("at");
            l
        })
        .collect()
}

/// The open `set_limit` card in `chat`, once it is there, and the chat's state then.
async fn card(c: &HubClient, chat: &str) -> (Value, Value) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
                .await
                .unwrap();
            let card = p["items"].as_array().unwrap().iter().rev().find(|i| {
                i["kind"] == "permission" && i["code"] == "set_limit" && i["state"] == "open"
            });
            if let Some(card) = card {
                return (card.clone(), p["meta"]["state"].clone());
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no set_limit card in {chat}"))
}

/// The `limit_set_by_agent` lines of `chat`: its args, oldest first.
async fn changed_lines(c: &HubClient, chat: &str) -> Vec<Value> {
    let p = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "notice" && i["code"] == "limit_set_by_agent")
        .map(|i| {
            assert!(
                i["text"]
                    .as_str()
                    .unwrap()
                    .starts_with("This chat's agent changed "),
                "{i}"
            );
            i["args"].clone()
        })
        .collect()
}

/// The `limit_refused_for_agent` lines of `chat`: its text and args, oldest first.
async fn refused_lines(c: &HubClient, chat: &str) -> Vec<(String, Value)> {
    let p = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "notice" && i["code"] == "limit_refused_for_agent")
        .map(|i| (i["text"].as_str().unwrap().to_string(), i["args"].clone()))
        .collect()
}

/// The last `set_limit` card's item in `chat`, whatever its state.
async fn last_card(c: &HubClient, chat: &str) -> Value {
    let p = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|i| i["kind"] == "permission" && i["code"] == "set_limit")
        .cloned()
        .expect("a set_limit card")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_changes_a_neutral_limit_at_once_and_another_only_on_the_owners_card() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(ui(opts(&root, 60))).await.unwrap();
    let agent = start(&c, &root, &dir.path().join("w")).await;
    let chat = agent.chat.clone();
    let nickname = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 1}))
        .await
        .unwrap()["meta"]["nickname"]
        .as_str()
        .unwrap()
        .to_string();

    // Neutral: at once, no card.
    let r = agent_sets(&agent, json!({"key": "ui.fontSize", "value": 15}))
        .await
        .unwrap();
    assert_eq!(r["limit"]["parts"][0]["value"], 15, "{r}");
    // Refused as the owner's change is: out of its range, or no such limit; nothing asked.
    let err = agent_sets(&agent, json!({"key": "ui.fontSize", "value": 99}))
        .await
        .unwrap_err();
    assert!(err.contains("outside 9–32 px"), "{err}");
    let err = agent_sets(&agent, json!({"key": "nope.nothing", "value": 1}))
        .await
        .unwrap_err();
    assert!(err.contains("There is no limit"), "{err}");

    // Protective, made tighter (fewer waiting replies): at once, no card.
    let r = agent_sets(&agent, json!({"key": "agents.waitingReplies", "value": 2}))
        .await
        .unwrap();
    assert_eq!(r["limit"]["parts"][0]["value"], 2, "{r}");

    // Protective, made looser: a card with its warning line; nothing changes until it is
    // answered.
    let asked = tokio::spawn(agent_sets(
        &agent,
        json!({"key": "agents.messagesPerHour", "value": 100}),
    ));
    let (k, state) = card(&c, &chat).await;
    assert_eq!(state, "permission");
    assert_eq!(
        k["title"],
        format!(
            "{nickname} wants to change a protective limit: agents.messagesPerHour from 30 \
             messages/h to 100 messages/h. Allow?"
        )
    );
    assert_eq!(
        k["args"],
        json!({"key": "agents.messagesPerHour", "class": "protective",
            "old": "30 messages/h", "new": "100 messages/h",
            "oldParts": [{"n": 30, "unit": "messages_per_hour"}],
            "newParts": [{"n": 100, "unit": "messages_per_hour"}], "fromName": nickname})
    );
    assert_eq!(value(&c, "agents.messagesPerHour").await, 30);
    let answer =
        |card: &Value, option: &str| json!({"chat": chat, "item": card["id"], "option": option});
    // Only the proven window answers it: not the CLI, nor a `ui` that only read the cookie.
    for role in [Role::Cli, Role::Ui] {
        let mut o = opts(&root, 60);
        o.link.role = role;
        let other = HubClient::connect(o).await.unwrap();
        let not_app = other
            .call_raw("permission.answer", answer(&k, "allow"))
            .await
            .unwrap_err();
        other.close().await;
        assert!(
            matches!(&not_app, faustian_link::LinkError::Hub { detail: Some(d), .. }
                if d["code"] == "proven_window_only"),
            "{role:?}: {not_app:?}"
        );
    }
    assert_eq!(value(&c, "agents.messagesPerHour").await, 30);
    c.call_raw("permission.answer", answer(&k, "allow"))
        .await
        .unwrap();
    let r = asked.await.unwrap().unwrap();
    assert_eq!(r["limit"]["parts"][0]["value"], 100, "{r}");
    assert_eq!(value(&c, "agents.messagesPerHour").await, 100);

    // Security, denied: refused, and nothing is written.
    let asked = tokio::spawn(agent_sets(
        &agent,
        json!({"key": "crash.send", "choice": "always"}),
    ));
    let (g, _) = card(&c, &chat).await;
    let title = g["title"].as_str().unwrap();
    assert!(
        title.contains("a security limit: crash.send from ask to always")
            && title.contains("Only you can allow it."),
        "{title}"
    );
    c.call_raw("permission.answer", answer(&g, "reject"))
        .await
        .unwrap();
    let err = asked.await.unwrap().unwrap_err();
    assert!(err.contains("did not let you change crash.send"), "{err}");
    assert_eq!(value(&c, "crash.send").await, 0);
    let state = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 1}))
        .await
        .unwrap()["meta"]["state"]
        .clone();
    assert_ne!(state, "permission", "the card closed");

    // Each change the agent made is a line in its chat; the denied one is its card alone.
    assert_eq!(
        changed_lines(&c, &chat).await,
        [
            json!({"key": "ui.fontSize", "class": "neutral", "old": "13 px", "new": "15 px",
                "oldParts": [{"n": 13, "unit": "px"}], "newParts": [{"n": 15, "unit": "px"}],
                "approval": "none"}),
            json!({"key": "agents.waitingReplies", "class": "protective",
                "old": "4 messages", "new": "2 messages",
                "oldParts": [{"n": 4, "unit": "messages"}],
                "newParts": [{"n": 2, "unit": "messages"}], "approval": "none"}),
            json!({"key": "agents.messagesPerHour", "class": "protective",
                "old": "30 messages/h", "new": "100 messages/h",
                "oldParts": [{"n": 30, "unit": "messages_per_hour"}],
                "newParts": [{"n": 100, "unit": "messages_per_hour"}], "approval": "card"}),
        ]
    );
    assert_eq!(
        (&last_card(&c, &chat).await["decision"], &g["args"]["key"]),
        (&json!("reject_once"), &json!("crash.send"))
    );

    // The history: who, from where, how approved; the denied change is no line.
    let line = |id: u64, key: &str, approval: &str, old: Value, new: Value| {
        json!({"id": id, "key": key, "who": "agent", "from": "mcp", "approval": approval,
            "old": old, "new": new})
    };
    assert_eq!(
        lines(&c).await,
        [
            line(1, "ui.fontSize", "none", json!([]), json!([15])),
            line(2, "agents.waitingReplies", "none", json!([]), json!([2])),
            line(3, "agents.messagesPerHour", "card", json!([]), json!([100])),
        ]
    );
    let _ = c.call_raw("hub.stop", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agents_change_no_one_answers_in_time_is_refused_and_writes_nothing() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(ui(opts(&root, 1))).await.unwrap();
    let agent = start(&c, &root, &dir.path().join("w")).await;
    let chat = agent.chat.clone();
    let asked = tokio::spawn(agent_sets(
        &agent,
        json!({"key": "jobs.dailyTokens", "value": 40_000_000}),
    ));
    card(&c, &chat).await;
    let err = tokio::time::timeout(Duration::from_secs(30), asked)
        .await
        .expect("refused in its time")
        .unwrap()
        .unwrap_err();
    assert!(
        err.contains("did not let you change jobs.dailyTokens"),
        "{err}"
    );
    let k = last_card(&c, &chat).await;
    assert_eq!(
        (&k["state"], &k["decidedBy"]),
        (&json!("expired"), &json!("timeout"))
    );
    assert_eq!(value(&c, "jobs.dailyTokens").await, 20_000_000);
    assert_eq!(lines(&c).await, Vec::<Value>::new());
    assert_eq!(changed_lines(&c, &chat).await, Vec::<Value>::new());
    let _ = c.call_raw("hub.stop", json!({})).await;
}

/// Plan/18 §2 "ajan için kapatılamaz": an agent that would turn off git.pushNeedsApproval or
/// docker.destroyNeedsApproval is refused at once, with the reason, and the owner is not asked
/// but sees it, a line in the agent's chat; turning it on again (tighter) it may.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_cannot_turn_off_what_only_the_owner_does_and_may_turn_it_on() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(ui(opts(&root, 60))).await.unwrap();
    let agent = start(&c, &root, &dir.path().join("w")).await;
    let chat = agent.chat.clone();
    for key in ["git.pushNeedsApproval", "docker.destroyNeedsApproval"] {
        let err = tokio::time::timeout(
            Duration::from_secs(10),
            agent_sets(&agent, json!({"key": key, "choice": "off"})),
        )
        .await
        .expect("refused at once, no card")
        .unwrap_err();
        assert!(
            err.contains(&format!("An agent cannot loosen {key}: only the user does")),
            "{err}"
        );
        assert_eq!(value(&c, key).await, 1, "{key}: as it was");
    }
    assert!(
        !c.call_raw("chat.page", json!({"chat": chat, "tail": 50}))
            .await
            .unwrap()["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["code"] == "set_limit"),
        "no card"
    );
    assert_eq!(lines(&c).await, Vec::<Value>::new());
    assert_eq!(changed_lines(&c, &chat).await, Vec::<Value>::new());
    // The user sees each refusal: a line in the agent's chat.
    let refused = |key: &str| {
        (
            format!(
                "This chat's agent wanted to change {key} from on to off: refused, an agent \
                 cannot loosen it; only you do, in the settings or the CLI."
            ),
            json!({"key": key, "class": "security", "old": "on", "wanted": "off",
                "oldParts": [{"unit": "on"}], "wantedParts": [{"unit": "off"}],
                "reason": "agent_cannot_loosen"}),
        )
    };
    assert_eq!(
        refused_lines(&c, &chat).await,
        [
            refused("git.pushNeedsApproval"),
            refused("docker.destroyNeedsApproval")
        ]
    );

    // The owner turns it off; the agent turns it on again, at once.
    c.call_raw(
        "limits.set",
        json!({"key": "git.pushNeedsApproval", "choice": "off"}),
    )
    .await
    .unwrap();
    let r = agent_sets(
        &agent,
        json!({"key": "git.pushNeedsApproval", "choice": "on"}),
    )
    .await
    .unwrap();
    assert_eq!(r["limit"]["parts"][0]["value"], 1, "{r}");
    assert_eq!(
        changed_lines(&c, &chat).await,
        [
            json!({"key": "git.pushNeedsApproval", "class": "security", "old": "off", "new": "on",
            "oldParts": [{"unit": "off"}], "newParts": [{"unit": "on"}], "approval": "none"})
        ]
    );
    let _ = c.call_raw("hub.stop", json!({})).await;
}

/// v2's stdio server handled each message as it came. A `set_limit` waiting for the user's card
/// holds no other call of the same agent up: its `list_chats` is answered while the card is
/// open, and the `set_limit` once the owner allows it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn over_stdio_a_call_waiting_for_the_users_card_holds_no_other_call_up() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(ui(opts(&root, 60))).await.unwrap();
    let agent = start(&c, &root, &dir.path().join("w")).await;
    let chat = agent.chat.clone();
    // The agent's server, its stdin kept open; each answer sent on as it comes.
    let (answers, mut heard) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let (more, asked) = std::sync::mpsc::channel::<Value>();
    let talk = {
        let agent = agent.clone();
        tokio::task::spawn_blocking(move || {
            let mut child = Command::new(env!("CARGO_BIN_EXE_faustiand"))
                .args(["mcp", "--home"])
                .arg(agent.root.path())
                .env_remove("FAUSTIAN_MCP_TOKEN")
                .env("HOME", agent.root.path().join("home"))
                .env("FAUSTIAN_TEAM_TOKEN", &agent.token)
                .env("FAUSTIAN_TEAM_ADDRESS", &agent.address)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let mut input = child.stdin.take().unwrap();
            let out = std::io::BufReader::new(child.stdout.take().unwrap());
            let reader = std::thread::spawn(move || {
                for l in out.lines().map_while(Result::ok) {
                    if let Ok(a) = serde_json::from_str::<Value>(&l)
                        && answers.send(a).is_err()
                    {
                        return;
                    }
                }
            });
            while let Ok(l) = asked.recv() {
                writeln!(input, "{l}").unwrap();
            }
            drop(input);
            reader.join().unwrap();
            child.wait().unwrap();
        })
    };
    let send = |l: Value| more.send(l).unwrap();
    send(
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "agent", "version": "1"}}}),
    );
    assert_eq!(next_answer(&mut heard).await.expect("initialize")["id"], 0);
    send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
        "name": "set_limit", "arguments": {"key": "agents.messagesPerHour", "value": 100}}}),
    );
    let (k, _) = card(&c, &chat).await;
    // While the card waits, the agent's other calls are answered.
    for id in 2..5 {
        send(json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": "list_chats", "arguments": {}}}));
        let a = next_answer(&mut heard)
            .await
            .unwrap_or_else(|| panic!("list_chats {id} answered while the card waits"));
        assert_eq!(a["id"], id, "{a}");
        assert_ne!(a["result"]["isError"], true, "{a}");
    }
    assert_eq!(last_card(&c, &chat).await["state"], "open");
    assert_eq!(value(&c, "agents.messagesPerHour").await, 30);
    c.call_raw(
        "permission.answer",
        json!({"chat": chat, "item": k["id"], "option": "allow"}),
    )
    .await
    .unwrap();
    let a = next_answer(&mut heard)
        .await
        .expect("set_limit answered once allowed");
    assert_eq!(a["id"], 1, "{a}");
    assert_eq!(
        a["result"]["structuredContent"]["limit"]["parts"][0]["value"], 100,
        "{a}"
    );
    drop(more);
    talk.await.unwrap();
    c.call_raw("hub.stop", json!({})).await.ok();
}

/// The next answer heard, within 20 s.
async fn next_answer(heard: &mut tokio::sync::mpsc::UnboundedReceiver<Value>) -> Option<Value> {
    tokio::time::timeout(Duration::from_secs(20), heard.recv())
        .await
        .ok()
        .flatten()
}
