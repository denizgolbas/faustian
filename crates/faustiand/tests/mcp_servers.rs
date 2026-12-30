//! 98k3ly: `mcpServers.list`, the MCP servers the agents may be given, as v2's MCP panel lists
//! them. The hub's home is the test's own ([`HubProgram::own_home`]): every settings file is
//! written there, beside sign-in files that must never be read, and nothing of the home of who
//! runs the test is looked at.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::json;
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

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fm")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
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
