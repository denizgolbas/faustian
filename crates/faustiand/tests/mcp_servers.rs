//! 98k3ly: `mcpServers.list`, the MCP servers the agents may be given, as v2's MCP panel lists
//! them. The hub's home is the test's own ([`HubProgram::own_home`]): every settings file is
//! written there, beside sign-in files that must never be read, and nothing of the home of who
//! runs the test is looked at.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, StreamItem, Subscription};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Duration;

/// Values that stand for keys in the settings below (made up, for this test only).
const KEYS: [&str; 5] = [
    "env-value-7f3a",
    "header-value-91c2",
    "bearer-value-55e0",
    "codex-env-2b8d",
    "query-value-c4e1",
];

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fm")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root, role: faustian_proto::Role) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.link.role = role;
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
            .env("MCP_TEST_BEARER", KEYS[2]),
    );
    o
}

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_servers_on_this_computer_are_listed_in_v2s_order_with_no_key_shown() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // The home the hub is started with (own_home).
    let home = root.path().join("home");
    let work = dir.path().join("w");
    write(
        &root.path().join("mcp.json"),
        &json!({"servers": [{"name": "own", "type": "http", "url": "https://own.example/mcp",
            "headers": {"Authorization": KEYS[1]}}],
            "choices": {"claude::cl": {"accounts": ["claude-b"]}}})
        .to_string(),
    );
    write(
        &work.join(".mcp.json"),
        &json!({"mcpServers": {"proj": {"command": "proj-mcp", "args": ["--token", KEYS[0]],
            "env": {"PROJ_KEY": KEYS[0]}}}})
        .to_string(),
    );
    write(
        &home.join(".claude.json"),
        &json!({"oauthAccount": {"emailAddress": "someone@example.com"},
            "mcpServers": {"cl": {"type": "http",
                "url": format!("https://cl.example/mcp?key={}", KEYS[4])}}})
        .to_string(),
    );
    write(
        &home.join(".codex").join("config.toml"),
        &format!(
            "[mcp_servers.cx]\nurl = \"https://cx.example/mcp\"\nbearer_token_env_var = \"MCP_TEST_BEARER\"\n\
             [mcp_servers.cxs]\ncommand = \"cx-mcp\"\nenv = {{ CX_KEY = \"{}\" }}\nenabled = false\n",
            KEYS[3]
        ),
    );
    write(
        &home.join(".gemini").join("settings.json"),
        r#"{"mcpServers": {"gm": {"url": "https://gm.example/sse"}}}"#,
    );
    // Sign-in files beside them: never read, so nothing of them can show.
    for f in [
        home.join(".claude").join(".credentials.json"),
        home.join(".codex").join("auth.json"),
        home.join(".gemini").join("oauth_creds.json"),
        root.path()
            .join("accounts")
            .join("claude-a")
            .join(".credentials.json"),
    ] {
        write(&f, r#"{"token": "sign-in-value-0d9f"}"#);
    }
    std::fs::create_dir_all(root.path().join("accounts").join("claude-b")).unwrap();

    let app = HubClient::connect(opts(&root, faustian_proto::Role::Ui))
        .await
        .unwrap();
    let r = app
        .call_raw(
            "mcpServers.list",
            json!({"folders": [work.to_string_lossy()]}),
        )
        .await
        .unwrap();
    let text = r.to_string();
    for k in KEYS
        .iter()
        .chain(&["sign-in-value-0d9f", "someone@example.com"])
    {
        assert!(!text.contains(k), "{k} in {text}");
    }
    let servers = r["servers"].as_array().unwrap();
    let keys: Vec<&str> = servers.iter().map(|s| s["key"].as_str().unwrap()).collect();
    let proj = format!("mcpjson:{}:proj", work.to_string_lossy());
    assert_eq!(
        keys,
        [
            "builtin::faustian",
            "faustian::own",
            proj.as_str(),
            "claude::cl",
            "codex::cx",
            "codex::cxs",
            "gemini::gm",
        ]
    );
    let by = |k: &str| servers.iter().find(|s| s["key"] == k).unwrap();
    let own = by("faustian::own");
    assert_eq!(own["target"], "https://own.example/mcp");
    assert_eq!(own["headerKeys"], json!(["Authorization"]));
    assert_eq!(own["allowed"], json!(["claude-a", "claude-b"]));
    let p = by(&proj);
    assert_eq!(p["target"], "proj-mcp --token ••••");
    assert_eq!(p["envKeys"], json!(["PROJ_KEY"]));
    assert_eq!(p["missing"], true);
    let cl = by("claude::cl");
    assert_eq!(cl["target"], "https://cl.example/mcp");
    assert_eq!(cl["accounts"], json!(["claude-b"]));
    assert_eq!(cl["allowed"], json!(["claude-b"]));
    assert_eq!(cl["native"], json!([]));
    assert_eq!(
        cl["file"],
        format!(
            "~{}",
            std::path::MAIN_SEPARATOR_STR.to_owned() + ".claude.json"
        )
    );
    // Codex's servers go to Codex accounts only, and none is here; one is off in its file.
    let cx = by("codex::cx");
    assert_eq!(cx["headerKeys"], json!(["Authorization"]));
    assert_eq!(cx["allowed"], json!([]));
    assert_eq!(by("codex::cxs")["enabled"], false);
    assert_eq!(by("codex::cxs")["envKeys"], json!(["CX_KEY"]));
    assert_eq!(by("gemini::gm")["type"], "sse");

    // The user's terminal reads them too; nothing was written.
    let cli = HubClient::connect(opts(&root, faustian_proto::Role::Cli))
        .await
        .unwrap();
    let again = cli.call_raw("mcpServers.list", json!({})).await.unwrap();
    assert_eq!(again["servers"].as_array().unwrap().len(), keys.len() - 1);
    assert!(!home.join(".faustian").exists());

    cli.close().await;
    stop(app, &root).await;
}

/// A chat's first turn is over: its session is open and the stand-in agent wrote what
/// `session/new` gave it (`mcp.json` in its folder).
async fn started(c: &HubClient, account: &str, folder: &Path) -> (String, serde_json::Value) {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": account, "folder": folder.to_string_lossy(),
                "prompt": "hello", "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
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
    let given = std::fs::read_to_string(folder.join("mcp.json")).unwrap();
    (chat, serde_json::from_str(&given).unwrap())
}

/// The names of what a chat was given, in order.
fn names(given: &serde_json::Value) -> Vec<&str> {
    given
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect()
}

/// A `{name, value}` list's value for `name` (ACP's `env` and `headers`).
fn value_of<'a>(list: &'a serde_json::Value, name: &str) -> &'a str {
    list.as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == name)
        .and_then(|p| p["value"].as_str())
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_chat_is_given_its_servers_with_their_keys_and_the_log_says_only_names() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let home = root.path().join("home");
    // The stand-in agent takes servers over HTTP in a folder named so.
    let work = dir.path().join("w-mcp-http");
    let stub = env!("CARGO_BIN_EXE_faustian-acp-stub");
    write(
        &root.path().join("mcp.json"),
        &json!({"servers": [{"name": "own", "type": "http", "url": "https://own.example/mcp",
            "headers": {"Authorization": KEYS[1]}}],
            "choices": {"codex::cx": {"accounts": ["claude-b"]}}})
        .to_string(),
    );
    write(
        &work.join(".mcp.json"),
        &json!({"mcpServers": {
            "proj": {"command": stub, "args": ["--token", KEYS[0]], "env": {"PROJ_KEY": KEYS[0]}},
            "gone": {"command": "no-such-mcp-98k3ly", "env": {"GONE_KEY": KEYS[0]}}}})
        .to_string(),
    );
    write(
        &home.join(".claude.json"),
        &json!({"oauthAccount": {"emailAddress": "someone@example.com"},
            "mcpServers": {"cl": {"type": "http",
            "url": format!("https://cl.example/mcp?key={}", KEYS[4])}}})
        .to_string(),
    );
    // Codex's server goes to Codex accounts, and to claude-b as chosen; its key is read from the
    // hub's environment.
    write(
        &home.join(".codex").join("config.toml"),
        "[mcp_servers.cx]\nurl = \"https://cx.example/mcp\"\nbearer_token_env_var = \"MCP_TEST_BEARER\"\n",
    );
    std::fs::create_dir_all(root.path().join("accounts").join("claude-b")).unwrap();

    let app = HubClient::connect(opts(&root, faustian_proto::Role::Ui))
        .await
        .unwrap();
    let (chat, given) = started(&app, "claude-b", &work).await;
    // v2's order, the first of a name, and a server whose command is not found left out.
    assert_eq!(names(&given), ["faustian", "own", "proj", "cl", "cx"]);
    let by = |n: &str| {
        given
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == n)
            .unwrap()
            .clone()
    };
    // The agent, and only the agent, gets the keys.
    assert_eq!(value_of(&by("own")["headers"], "Authorization"), KEYS[1]);
    assert_eq!(by("proj")["command"], stub);
    assert_eq!(by("proj")["args"], json!(["--token", KEYS[0]]));
    assert_eq!(value_of(&by("proj")["env"], "PROJ_KEY"), KEYS[0]);
    assert_eq!(
        by("cl")["url"],
        format!("https://cl.example/mcp?key={}", KEYS[4])
    );
    assert_eq!(
        value_of(&by("cx")["headers"], "Authorization"),
        format!("Bearer {}", KEYS[2])
    );

    // An account whose tool reads the home's Claude settings by itself is not given them again.
    #[cfg(unix)]
    {
        let a = root.path().join("accounts").join("claude-a");
        std::fs::create_dir_all(&a).unwrap();
        std::os::unix::fs::symlink(home.join(".claude.json"), a.join(".claude.json")).unwrap();
        let (_, given) = started(&app, "claude-a", &dir.path().join("v-mcp-http")).await;
        assert_eq!(names(&given), ["faustian", "own"]);
    }

    // The hub's log (its stderr) has the names, and of the one left out its name; no value.
    let line =
        format!("faustiand: mcp given {chat}: faustian, own, proj, cl, cx; missing command: gone");
    log_has_only_names(&root, &line);

    // Taken up by the next hub (`session/load`): the same servers, with their keys, and the
    // same line in that hub's log.
    stop(app, &root).await;
    std::fs::remove_file(work.join("mcp.json")).unwrap();
    let app = HubClient::connect(opts(&root, faustian_proto::Role::Ui))
        .await
        .unwrap();
    app.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            let p = app
                .call_raw("chat.page", json!({"chat": chat, "tail": 1}))
                .await
                .unwrap();
            if p["meta"]["state"] == "idle" && work.join("loaded").exists() {
                return;
            }
        }
    })
    .await
    .expect("the chat's session is taken up and its turn ends");
    let again: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(work.join("mcp.json")).unwrap()).unwrap();
    assert_eq!(names(&again), ["faustian", "own", "proj", "cl", "cx"]);
    let first = given.as_array().unwrap();
    // All but Faustian's own (a new token for the new session) as they were.
    assert_eq!(&again.as_array().unwrap()[1..], &first[1..]);
    log_has_only_names(&root, &line);
    stop(app, &root).await;
}

/// The hub's log (`run/start.err`, its stderr) has `line`, and none of [`KEYS`].
fn log_has_only_names(root: &Root, line: &str) {
    let log = std::fs::read_to_string(root.path().join("run").join("start.err")).unwrap();
    assert!(log.lines().any(|l| l == line), "{line:?} not in {log}");
    for k in KEYS {
        assert!(!log.contains(k), "{k} in {log}");
    }
}

/// Stops the hub and waits for its process to end.
async fn stop(app: HubClient, root: &Root) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    app.call_raw("hub.stop", json!({})).await.unwrap();
    app.close().await;
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}

/// The next `mcpServers.changed`'s data.
async fn changed(events: &mut EventStream) -> Value {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on")
                && ev.event == "mcpServers.changed"
            {
                return Value::Object(ev.data);
            }
        }
    })
    .await
    .expect("mcpServers.changed in time")
}

/// The refusal's code a call gets.
async fn refusal(c: &HubClient, op: &str, args: Value) -> String {
    match c.call_raw(op, args).await {
        Err(faustian_link::LinkError::Hub {
            detail: Some(d), ..
        }) => d["code"].as_str().unwrap_or_default().to_string(),
        other => panic!("{op}: {other:?}"),
    }
}

/// The next `owner.card` in `state`: its data.
async fn card(events: &mut EventStream, state: &str) -> Value {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on")
                && ev.event == "owner.card"
                && ev.data["state"] == state
            {
                return Value::Object(ev.data);
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("owner.card {state} in time"))
}

/// What the user's terminal asks for it asks the owner on an owner card (98k3ly): the card
/// comes to the window (`events`, the window's), which rejects it; the terminal's refusal.
async fn rejected_on_card(
    cli: &HubClient,
    app: &HubClient,
    events: &mut EventStream,
    op: &str,
    args: Value,
) -> String {
    let answered = async {
        let open = card(events, "open").await;
        assert_eq!(open["op"], op);
        assert_eq!(open["by"], json!({"kind": "terminal"}));
        app.call_raw(
            "owner.answer",
            json!({"card": open["card"], "allow": false}),
        )
        .await
        .unwrap();
    };
    tokio::join!(refusal(cli, op, args), answered).0
}

/// The servers mcpServers.list gives, by key.
async fn listed(c: &HubClient) -> Value {
    c.call_raw("mcpServers.list", json!({})).await.unwrap()
}

fn row<'a>(list: &'a Value, key: &str) -> Option<&'a Value> {
    list["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == key)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_window_alone_turns_adds_and_removes_servers_and_no_key_comes_back() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let home = root.path().join("home");
    let work = dir.path().join("w");
    std::fs::create_dir_all(&work).unwrap();
    // v2's file, read while the root has none of its own, never written (R1).
    let v2 = home.join(".faustian").join("mcp.json");
    write(
        &v2,
        &json!({"servers": [{"name": "old", "type": "http", "scope": null, "command": "",
            "args": [], "env": {}, "url": "https://old.example/mcp",
            "headers": {"Authorization": KEYS[1]}}],
            "choices": {"claude::cl": {"enabled": false}}})
        .to_string(),
    );
    let v2_was = std::fs::read(&v2).unwrap();
    write(
        &home.join(".claude.json"),
        &json!({"mcpServers": {"cl": {"command": "cl-mcp"}}}).to_string(),
    );
    let mut first = opts(&root, faustian_proto::Role::Cli);
    let key = window::key_for(&mut first);
    let cli = HubClient::connect(first).await.unwrap();
    let app = HubClient::connect(window::window(opts(&root, faustian_proto::Role::Ui), &key))
        .await
        .unwrap();
    let unproven = HubClient::connect(opts(&root, faustian_proto::Role::Ui))
        .await
        .unwrap();
    let (_, mut events) = app
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();
    let mine = json!({"name": "mine", "type": "http", "url": "https://mine.example/mcp",
        "headers": [{"name": "Authorization", "value": KEYS[0]}]});

    // Not a window's that did not start the hub: the proven window's only. The CLI asks the
    // owner on a card, and the window rejects it here.
    for (op, args) in [
        (
            "mcpServers.set",
            json!({"key": "claude::cl", "enabled": true}),
        ),
        ("mcpServers.add", mine.clone()),
        ("mcpServers.remove", json!({"key": "faustian::old"})),
    ] {
        assert_eq!(
            refusal(&unproven, op, args.clone()).await,
            "proven_window_only",
            "{op}, a ui with no window key"
        );
        assert_eq!(
            rejected_on_card(&cli, &app, &mut events, op, args).await,
            "owner_card_rejected",
            "{op}, the CLI"
        );
    }
    let own = root.path().join("mcp.json");
    assert!(!own.exists(), "nothing written for a refused change");

    // Added: its key back, and the event; the key's value only in the file.
    let mut said = Vec::new();
    let r = app.call_raw("mcpServers.add", mine).await.unwrap();
    assert_eq!(r, json!({"key": "faustian::mine"}));
    said.push(r.to_string());
    let ev = changed(&mut events).await;
    assert_eq!(ev, json!({"key": "faustian::mine"}));
    said.push(ev.to_string());
    let tool = json!({"name": "tool", "command": "tool-mcp", "args": ["--token", KEYS[2]],
        "env": [{"name": "TOOL_KEY", "value": KEYS[3]}], "scope": work.to_string_lossy()});
    let r = app.call_raw("mcpServers.add", tool).await.unwrap();
    let tool_key = format!("faustian:{}:tool", work.to_string_lossy());
    assert_eq!(r["key"], tool_key);
    said.push(changed(&mut events).await.to_string());

    // The root's file: v2's servers and choices copied, the new ones added; for the user only.
    let file: Value = serde_json::from_slice(&std::fs::read(&own).unwrap()).unwrap();
    let names: Vec<&str> = file["servers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["old", "mine", "tool"]);
    assert_eq!(file["choices"]["claude::cl"]["enabled"], false);
    assert_eq!(file["servers"][1]["headers"]["Authorization"], KEYS[0]);
    assert_eq!(file["servers"][2]["env"]["TOOL_KEY"], KEYS[3]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&own).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    assert_eq!(
        std::fs::read(&v2).unwrap(),
        v2_was,
        "v2's file is never written"
    );

    // Turned off, given to one account, then back to its source's accounts.
    for (args, enabled, accounts) in [
        (
            json!({"key": "faustian::mine", "enabled": false}),
            false,
            Value::Null,
        ),
        (
            json!({"key": "faustian::mine", "accounts": ["claude-b"]}),
            false,
            json!(["claude-b"]),
        ),
        (
            json!({"key": "faustian::mine", "sourceAccounts": true, "enabled": true}),
            true,
            Value::Null,
        ),
    ] {
        let r = app.call_raw("mcpServers.set", args).await.unwrap();
        said.push(r.to_string());
        said.push(changed(&mut events).await.to_string());
        let list = listed(&app).await;
        let m = row(&list, "faustian::mine").unwrap();
        assert_eq!(
            (&m["enabled"], m.get("accounts").unwrap_or(&Value::Null)),
            (&json!(enabled), &accounts)
        );
    }
    assert_eq!(
        refusal(&app, "mcpServers.set", json!({"key": "faustian::mine"})).await,
        "mcp_nothing_set"
    );
    assert_eq!(
        refusal(
            &app,
            "mcpServers.set",
            json!({"key": "nowhere", "enabled": true})
        )
        .await,
        "mcp_unknown_key"
    );
    for (args, code) in [
        (json!({"name": "a b", "command": "x"}), "mcp_bad_name"),
        (json!({"name": "c"}), "mcp_no_command"),
        (
            json!({"name": "c", "type": "http", "url": "ftp://c.example"}),
            "mcp_bad_url",
        ),
        (
            json!({"name": "c", "command": "x", "scope": "relative/dir"}),
            "mcp_bad_scope",
        ),
    ] {
        assert_eq!(refusal(&app, "mcpServers.add", args).await, code);
    }

    // Only one added in Faustian is taken away, its choices with it.
    assert_eq!(
        refusal(&app, "mcpServers.remove", json!({"key": "claude::cl"})).await,
        "mcp_not_own"
    );
    let r = app
        .call_raw("mcpServers.remove", json!({"key": "faustian::mine"}))
        .await
        .unwrap();
    said.push(r.to_string());
    assert_eq!(changed(&mut events).await, json!({"key": "faustian::mine"}));
    let list = listed(&app).await;
    assert!(row(&list, "faustian::mine").is_none());
    assert_eq!(
        row(&list, &tool_key).unwrap()["envKeys"],
        json!(["TOOL_KEY"])
    );
    assert_eq!(
        row(&list, &tool_key).unwrap()["target"],
        "tool-mcp --token ••••"
    );
    said.push(list.to_string());
    let file: Value = serde_json::from_slice(&std::fs::read(&own).unwrap()).unwrap();
    assert!(file["choices"].get("faustian::mine").is_none());

    // No key's value in any answer, event or list, nor in the hub's log, which has the keys.
    let log = std::fs::read_to_string(root.path().join("run").join("start.err")).unwrap();
    for line in [
        "faustiand: mcp server added: faustian::mine",
        "faustiand: mcp server changed: faustian::mine",
        "faustiand: mcp server removed: faustian::mine",
    ] {
        assert!(log.lines().any(|l| l == line), "{line:?} not in {log}");
    }
    said.push(log);
    for text in &said {
        for k in KEYS {
            assert!(!text.contains(k), "{k} in {text}");
        }
    }

    // A file that is not settings is not written over.
    std::fs::write(&own, "not json").unwrap();
    assert_eq!(
        refusal(
            &app,
            "mcpServers.set",
            json!({"key": "claude::cl", "enabled": true})
        )
        .await,
        "mcp_file_unreadable"
    );
    assert_eq!(std::fs::read_to_string(&own).unwrap(), "not json");

    cli.close().await;
    unproven.close().await;
    stop(app, &root).await;
}

/// The chat's state as its deltas say it, read until it is `want`; with `restarted`, only after
/// it was `starting` first (its agent took up its session again).
async fn until_state(deltas: &mut EventStream, want: &str, restarted: bool) {
    let mut started = !restarted;
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if let StreamItem::Event(ev) = deltas.next().await.expect("the stream goes on")
                && ev.event == "chat.delta"
            {
                match ev.data.get("meta").and_then(|m| m["state"].as_str()) {
                    Some("starting") => started = true,
                    Some(s) if s == want && started => return,
                    _ => {}
                }
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the chat is {want} in time"));
}

/// The next `chat.mcpChanged`'s data.
async fn mcp_changed(events: &mut EventStream) -> Value {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let StreamItem::Event(ev) = events.next().await.expect("the stream goes on")
                && ev.event == "chat.mcpChanged"
            {
                return Value::Object(ev.data);
            }
        }
    })
    .await
    .expect("chat.mcpChanged in time")
}

/// What the stand-in agent's last session was given (`mcp.json` in its folder).
fn given_in(folder: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join("mcp.json")).unwrap()).unwrap()
}

/// `chat.mcp`'s row of server `key`.
fn seen_row(seen: &Value, key: &str) -> Value {
    seen["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == key)
        .cloned()
        .unwrap_or_else(|| panic!("{key} not in {seen}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_turns_a_server_off_for_itself_or_is_given_one_kept_for_the_chats_given_it() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // The stand-in agent takes servers over HTTP in a folder named so.
    let work = dir.path().join("w-mcp-http");
    write(
        &root.path().join("mcp.json"),
        &json!({"servers": [
            {"name": "own", "type": "http", "url": "https://own.example/mcp",
             "headers": {"Authorization": KEYS[1]}},
            {"name": "solo", "type": "http", "url": "https://solo.example/mcp",
             "headers": {"Authorization": KEYS[0]}}]})
        .to_string(),
    );
    let app = HubClient::connect(window::proven(opts(&root, faustian_proto::Role::Ui)))
        .await
        .unwrap();
    let cli = HubClient::connect(opts(&root, faustian_proto::Role::Cli))
        .await
        .unwrap();
    let (_, mut events) = app
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();
    let mut said = Vec::new();

    // "solo" goes only to the chats it is given to: given to none by itself.
    let only = json!({"key": "faustian::solo", "onlyChats": true});
    assert_eq!(
        rejected_on_card(&cli, &app, &mut events, "mcpServers.set", only.clone()).await,
        "owner_card_rejected"
    );
    app.call_raw("mcpServers.set", only).await.unwrap();
    assert_eq!(changed(&mut events).await, json!({"key": "faustian::solo"}));
    let list = listed(&app).await;
    assert_eq!(row(&list, "faustian::solo").unwrap()["onlyChats"], true);
    assert_eq!(row(&list, "faustian::own").unwrap()["onlyChats"], false);
    let (chat, given) = started(&app, "claude", &work).await;
    assert_eq!(names(&given), ["faustian", "own"]);
    let (_, mut deltas) = app.subscribe_chat(&chat).await.unwrap();
    // From here on: its choices' events.
    let (_, mut events) = app
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();

    // As the chat sees them: own runs; solo waits to be given to it.
    let seen = app
        .call_raw("chat.mcp", json!({"chat": chat}))
        .await
        .unwrap();
    said.push(seen.to_string());
    assert_eq!(
        (&seen["agent"], &seen["reloads"], &seen["pending"]),
        (&json!(true), &json!(true), &json!(false))
    );
    let own = seen_row(&seen, "faustian::own");
    assert_eq!(
        (&own["status"], &own["on"], &own["running"], &own["failed"]),
        (&json!("given"), &json!(true), &json!(true), &json!(false))
    );
    assert_eq!(own["target"], "https://own.example/mcp");
    let solo = seen_row(&seen, "faustian::solo");
    assert_eq!(
        (
            &solo["status"],
            &solo["on"],
            &solo["onlyChats"],
            &solo["running"]
        ),
        (&json!("chat"), &json!(false), &json!(true), &json!(false))
    );
    assert_eq!(seen_row(&seen, "builtin::faustian")["running"], true);

    // The proven window's, or the owner's on a card; a key that is not a server's is refused.
    let off = json!({"chat": chat, "key": "faustian::own", "on": false});
    assert_eq!(
        rejected_on_card(&cli, &app, &mut events, "chat.mcpSet", off.clone()).await,
        "owner_card_rejected"
    );
    assert_eq!(
        refusal(
            &app,
            "chat.mcpSet",
            json!({"chat": chat, "key": "nowhere", "on": false})
        )
        .await,
        "mcp_unknown_key"
    );

    // Off for this chat: its agent, at rest, takes up its session at once without it.
    std::fs::remove_file(work.join("mcp.json")).unwrap();
    let r = app.call_raw("chat.mcpSet", off).await.unwrap();
    assert_eq!(
        r,
        json!({"chat": chat, "key": "faustian::own", "on": false, "applies": "now"})
    );
    said.push(r.to_string());
    let ev = mcp_changed(&mut events).await;
    assert_eq!(ev, json!({"chat": chat}));
    said.push(ev.to_string());
    until_state(&mut deltas, "idle", true).await;
    assert!(work.join("loaded").exists(), "its session, not a new one");
    assert_eq!(names(&given_in(&work)), ["faustian"]);

    // Given to this chat: solo, with its key for the agent only.
    std::fs::remove_file(work.join("loaded")).unwrap();
    let r = app
        .call_raw(
            "chat.mcpSet",
            json!({"chat": chat, "key": "faustian::solo", "on": true}),
        )
        .await
        .unwrap();
    assert_eq!(r["applies"], "now");
    said.push(r.to_string());
    until_state(&mut deltas, "idle", true).await;
    assert!(work.join("loaded").exists());
    let given = given_in(&work);
    assert_eq!(names(&given), ["faustian", "solo"]);
    assert_eq!(value_of(&given[1]["headers"], "Authorization"), KEYS[0]);
    // So already: nothing to take up.
    let r = app
        .call_raw(
            "chat.mcpSet",
            json!({"chat": chat, "key": "faustian::solo", "on": true}),
        )
        .await
        .unwrap();
    assert_eq!(r["applies"], "same");
    // Another chat is not given it by itself, and has own.
    let (_, other) = started(&app, "claude", &dir.path().join("v-mcp-http")).await;
    assert_eq!(names(&other), ["faustian", "own"]);

    // During a turn the choice waits; it is saved with the chat at once, so a hub that ends
    // meanwhile keeps it and the next session takes it.
    app.call_raw("chat.send", json!({"chat": chat, "text": "slow 30s"}))
        .await
        .unwrap();
    until_state(&mut deltas, "running", false).await;
    let r = app
        .call_raw(
            "chat.mcpSet",
            json!({"chat": chat, "key": "faustian::own", "on": true}),
        )
        .await
        .unwrap();
    assert_eq!(r["applies"], "waits");
    let seen = app
        .call_raw("chat.mcp", json!({"chat": chat}))
        .await
        .unwrap();
    said.push(seen.to_string());
    assert_eq!(
        (&seen["pending"], &seen["waitsFor"]),
        (&json!(true), &json!("running"))
    );
    let own = seen_row(&seen, "faustian::own");
    assert_eq!((&own["on"], &own["running"]), (&json!(true), &json!(false)));

    // The log has the keys and names, never a value.
    let log = std::fs::read_to_string(root.path().join("run").join("start.err")).unwrap();
    for line in [
        format!("faustiand: mcp chat {chat}: faustian::own off"),
        format!("faustiand: mcp chat {chat}: faustian::solo on"),
        format!("faustiand: mcp chat {chat}: faustian::own on"),
        format!("faustiand: mcp chat {chat}: its agent takes up its session again"),
        format!("faustiand: mcp given {chat}: faustian, solo"),
    ] {
        assert!(log.lines().any(|l| l == line), "{line:?} not in {log}");
    }
    said.push(log);
    for text in &said {
        for k in KEYS {
            assert!(!text.contains(k), "{k} in {text}");
        }
    }
    cli.close().await;
    stop(app, &root).await;
    let n = chat.strip_prefix("hub:").unwrap();
    let saved: Value = serde_json::from_slice(
        &std::fs::read(root.path().join("chats").join(format!("{n}.json"))).unwrap(),
    )
    .unwrap();
    assert_eq!(saved["mcpOn"], json!(["faustian::solo"]));
    assert!(saved.get("mcpOff").is_none(), "own back on: {saved}");

    let app = HubClient::connect(window::proven(opts(&root, faustian_proto::Role::Ui)))
        .await
        .unwrap();
    // No agent yet: what its next start gets.
    let seen = app
        .call_raw("chat.mcp", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(
        (&seen["agent"], &seen["pending"]),
        (&json!(false), &json!(false))
    );
    for key in ["faustian::own", "faustian::solo"] {
        let r = seen_row(&seen, key);
        assert_eq!(
            (&r["status"], &r["running"]),
            (&json!("given"), &json!(false))
        );
    }
    std::fs::remove_file(work.join("loaded")).unwrap();
    let (_, mut deltas) = app.subscribe_chat(&chat).await.unwrap();
    app.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    until_state(&mut deltas, "idle", true).await;
    assert!(work.join("loaded").exists());
    assert_eq!(names(&given_in(&work)), ["faustian", "own", "solo"]);
    stop(app, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chats_server_choice_waits_for_its_turn_or_its_question_and_the_last_one_goes() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("w-mcp-http");
    write(
        &root.path().join("mcp.json"),
        &json!({"servers": [{"name": "own", "type": "http", "url": "https://own.example/mcp"}]})
            .to_string(),
    );
    let app = HubClient::connect(window::proven(opts(&root, faustian_proto::Role::Ui)))
        .await
        .unwrap();
    let (chat, given) = started(&app, "claude", &work).await;
    assert_eq!(names(&given), ["faustian", "own"]);
    let (_, mut deltas) = app.subscribe_chat(&chat).await.unwrap();
    let set = |on: bool| json!({"chat": chat, "key": "faustian::own", "on": on});

    // A turn runs: the choice waits; turned back, nothing waits; the last one goes.
    app.call_raw("chat.send", json!({"chat": chat, "text": "slow 30s"}))
        .await
        .unwrap();
    until_state(&mut deltas, "running", false).await;
    let r = app.call_raw("chat.mcpSet", set(false)).await.unwrap();
    assert_eq!(r["applies"], "waits");
    let r = app.call_raw("chat.mcpSet", set(true)).await.unwrap();
    assert_eq!(r["applies"], "same");
    let seen = app
        .call_raw("chat.mcp", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(seen["pending"], false);
    let r = app.call_raw("chat.mcpSet", set(false)).await.unwrap();
    assert_eq!(r["applies"], "waits");
    std::fs::remove_file(work.join("mcp.json")).unwrap();
    app.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    until_state(&mut deltas, "idle", true).await;
    assert!(work.join("loaded").exists(), "its session, not a new one");
    assert_eq!(names(&given_in(&work)), ["faustian"]);

    // A question for the user: the chat is not at rest, and its agent is not stopped under it.
    std::fs::remove_file(work.join("loaded")).unwrap();
    app.call_raw(
        "chat.send",
        json!({"chat": chat, "text": "permission please"}),
    )
    .await
    .unwrap();
    until_state(&mut deltas, "permission", false).await;
    let r = app.call_raw("chat.mcpSet", set(true)).await.unwrap();
    assert_eq!(r["applies"], "waits");
    let seen = app
        .call_raw("chat.mcp", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(
        (&seen["pending"], &seen["waitsFor"]),
        (&json!(true), &json!("permission"))
    );
    let rows = app.call_raw("chats.list", json!({})).await.unwrap();
    let asked = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == chat)
        .unwrap();
    assert_eq!(asked["state"], "permission", "still asking: {asked}");
    assert!(!work.join("loaded").exists(), "not started again");
    let item = asked["permission"]["item"].as_str().unwrap();
    app.call_raw(
        "permission.answer",
        json!({"chat": chat, "item": item, "option": "allow"}),
    )
    .await
    .unwrap();
    until_state(&mut deltas, "idle", true).await;
    assert!(work.join("loaded").exists());
    assert_eq!(names(&given_in(&work)), ["faustian", "own"]);
    stop(app, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_that_cannot_take_up_its_session_keeps_its_servers_and_says_why() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // The stand-in agent says it does not load sessions in a folder named so.
    let work = dir.path().join("w-mcp-http-cannot-load");
    write(
        &root.path().join("mcp.json"),
        &json!({"servers": [{"name": "own", "type": "http", "url": "https://own.example/mcp"}]})
            .to_string(),
    );
    let app = HubClient::connect(window::proven(opts(&root, faustian_proto::Role::Ui)))
        .await
        .unwrap();
    let (chat, given) = started(&app, "claude", &work).await;
    assert_eq!(names(&given), ["faustian", "own"]);
    let seen = app
        .call_raw("chat.mcp", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(seen["reloads"], false);
    // No restart that loses the conversation: refused, and nothing kept.
    assert_eq!(
        refusal(
            &app,
            "chat.mcpSet",
            json!({"chat": chat, "key": "faustian::own", "on": false})
        )
        .await,
        "mcp_no_reload"
    );
    let seen = app
        .call_raw("chat.mcp", json!({"chat": chat}))
        .await
        .unwrap();
    let own = seen_row(&seen, "faustian::own");
    assert_eq!((&own["on"], &own["running"]), (&json!(true), &json!(true)));
    assert_eq!(seen["pending"], false);
    stop(app, &root).await;
}

/// 98k3ly box 5: what only the owner allows, asked for from the user's terminal, waits for the
/// owner on an owner card in the window that started the hub (plan/19 §3 "Sahip kartı"). The card
/// says who asked and what it would do, never a key's value; only that window answers it, an
/// allow once it is armed; one asker has one card open; with the window gone there is none.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_users_terminal_asks_the_owner_on_a_card_that_only_the_window_answers() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let mut first = opts(&root, faustian_proto::Role::Cli);
    let key = window::key_for(&mut first);
    let cli = HubClient::connect(first).await.unwrap();
    let app = HubClient::connect(window::window(opts(&root, faustian_proto::Role::Ui), &key))
        .await
        .unwrap();
    let cli2 = HubClient::connect(opts(&root, faustian_proto::Role::Cli))
        .await
        .unwrap();
    let unproven = HubClient::connect(opts(&root, faustian_proto::Role::Ui))
        .await
        .unwrap();
    let (_, mut events) = app
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();
    let mut said = Vec::new();
    let mine = json!({"name": "mine", "command": "mine-mcp", "args": ["--api-key", KEYS[4]],
        "env": [{"name": "TOKEN", "value": KEYS[0]}]});

    let window = async {
        let open = card(&mut events, "open").await;
        let id = open["card"].clone();
        // Neither the CLI nor a window that did not start the hub sees or answers it.
        for c in [&cli2, &unproven] {
            assert_eq!(
                refusal(c, "owner.cards", json!({})).await,
                "proven_window_only"
            );
            assert_eq!(
                refusal(c, "owner.answer", json!({"card": id, "allow": true})).await,
                "proven_window_only"
            );
        }
        // The card: who asked, and what it would add with its key's value hidden.
        said.push(open.to_string());
        assert_eq!(open["op"], "mcpServers.add");
        assert_eq!(open["by"], json!({"kind": "terminal"}));
        assert_eq!(open["what"]["name"], "mine");
        assert_eq!(open["what"]["envKeys"], json!(["TOKEN"]));
        assert_eq!(open["what"]["target"], "mine-mcp --api-key ••••");
        // One card at a time for the terminal: its other connection is told one waits.
        assert_eq!(
            refusal(
                &cli2,
                "mcpServers.set",
                json!({"key": "faustian::mine", "enabled": false})
            )
            .await,
            "owner_card_pending"
        );
        let cards = app.call_raw("owner.cards", json!({})).await.unwrap();
        said.push(cards.to_string());
        assert_eq!(cards["cards"][0]["card"], id);
        // Allowed once it may be.
        card(&mut events, "armed").await;
        assert_eq!(
            app.call_raw("owner.answer", json!({"card": id, "allow": true}))
                .await
                .unwrap(),
            json!({"card": id, "allowed": true})
        );
        said.push(card(&mut events, "allowed").await.to_string());
    };
    let (asked, ()) = tokio::join!(cli.call_raw("mcpServers.add", mine), window);
    assert_eq!(asked.unwrap(), json!({"key": "faustian::mine"}));
    assert_eq!(changed(&mut events).await, json!({"key": "faustian::mine"}));
    let list = listed(&app).await;
    said.push(list.to_string());
    assert_eq!(
        row(&list, "faustian::mine").unwrap()["envKeys"],
        json!(["TOKEN"])
    );
    let file = std::fs::read_to_string(root.path().join("mcp.json")).unwrap();
    assert!(file.contains(KEYS[0]), "the value in the file alone");

    // Changed in place: a variable named is set, the others keep their values, one is taken
    // away by name.
    app.call_raw(
        "mcpServers.edit",
        json!({"key": "faustian::mine", "env": [{"name": "MODE", "value": "fast"}]}),
    )
    .await
    .unwrap();
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(root.path().join("mcp.json")).unwrap())
            .unwrap();
    assert_eq!(
        file["servers"][0]["env"],
        json!({"MODE": "fast", "TOKEN": KEYS[0]})
    );
    app.call_raw(
        "mcpServers.edit",
        json!({"key": "faustian::mine", "unsetEnv": ["TOKEN"]}),
    )
    .await
    .unwrap();
    let file = std::fs::read_to_string(root.path().join("mcp.json")).unwrap();
    assert!(!file.contains(KEYS[0]), "taken away");

    // The window goes while a card waits: the terminal is told, and no card opens after it.
    let window_goes = async {
        card(&mut events, "open").await;
        app.close().await;
    };
    let remove = json!({"key": "faustian::mine"});
    let (gone, ()) = tokio::join!(
        refusal(&cli, "mcpServers.remove", remove.clone()),
        window_goes
    );
    assert_eq!(gone, "owner_card_no_window");
    assert_eq!(
        refusal(&cli, "mcpServers.remove", remove).await,
        "owner_card_no_window"
    );
    for s in &said {
        for k in KEYS {
            assert!(!s.contains(k), "{k} in {s}");
        }
    }
    log_has_only_names(&root, "faustiand: mcp server added: faustian::mine");
}
