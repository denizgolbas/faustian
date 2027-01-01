//! Whose process a connection is (o29j8t, plan/13 decision 3), with the real hub and the
//! stand-in agent: a CLI started under a chat's agent is that agent's, also when its parent left
//! it (a double fork); the test's own CLI, outside every agent, is the user's. Said in
//! `hub.metrics` (`tree`, and each client's `origin` and `agentOf`) and in `whoami`. A CLI in the
//! hub's own terminal and the hub's MCP endpoint are the user's. What an agent's process may do
//! on the hub's socket (only read; a project as its own tool makes one) and the switch that
//! turns that off (`agents.treeCheck`, the proven window's only) are the last two tests.
//! On Windows the agent's job lets nothing break away, also when the hub itself runs in a job
//! that would (a console's, a CI runner's: the agents' jobs are nested in it). On macOS (by the
//! chain of parents) one that starts a session of its own under the agent is still the agent's;
//! one that does so and is then left by its parent is the user's: the chain's known limit
//! (plan/19 §4), shown here as it is.

mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use serde_json::{Value, json};
use std::time::Duration;

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("ft")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.link.role = faustian_proto::Role::Cli;
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1")
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

/// Waits until `chat` is idle with the stand-in's echo of `text`.
async fn answered(c: &HubClient, chat: &str, text: &str) {
    let echo = format!("echo: {text}");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
                .await
                .unwrap();
            if p["meta"]["state"] == "idle"
                && p["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i["text"].as_str().is_some_and(|t| t.starts_with(&echo)))
            {
                return;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no answer to {text}"));
}

/// `hub.metrics` once every client named in `names` is in it and let in. A connection is in
/// the metrics from its hello, but its origin is said only once its cookie answer is taken
/// (`Handler::opened`): when the hub tells origins at all, wait for each one's.
async fn metrics_with(c: &HubClient, names: &[&str]) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let found = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            last = c.call_raw("hub.metrics", json!({})).await.unwrap();
            let tells = last["tree"].is_string();
            let has = |n: &str| {
                last["clients"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["name"] == n && (!tells || !r["origin"].is_null()))
            };
            if names.iter().all(|n| has(n)) {
                return last.clone();
            }
        }
    })
    .await;
    found.unwrap_or_else(|_| panic!("not all of {names:?} dialed the hub and were let in: {last}"))
}

fn row<'a>(m: &'a Value, name: &str) -> &'a Value {
    m["clients"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {m}"))
}

fn origin(m: &Value, name: &str) -> (Value, Value) {
    let r = row(m, name);
    (r["origin"].clone(), r["agentOf"].clone())
}

/// Ends the hub when the test fails before its `hub.stop`, so neither it nor what dialed it is
/// left running (they end once their connection does).
struct StopOnPanic(Option<u64>);

impl Drop for StopOnPanic {
    fn drop(&mut self) {
        let Some(pid) = self.0.filter(|_| std::thread::panicking()) else {
            return;
        };
        #[cfg(unix)]
        // SAFETY: kill has no memory preconditions; the pid is the test's own hub's.
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGKILL);
        }
        #[cfg(windows)]
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .status();
    }
}

/// `test.origin` of a process that does not dial the hub's socket.
async fn origin_of(c: &HubClient, pid: u64) -> (Value, Value) {
    let o = c
        .call_raw("test.origin", json!({"pid": pid}))
        .await
        .unwrap();
    (o["origin"].clone(), o["agentOf"].clone())
}

/// The hub's MCP endpoint's pid (`R/run/mcp.json`), once it wrote it.
async fn mcp_serve_pid(root: &Root) -> u64 {
    let file = root.path().join("run").join("mcp.json");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            if let Ok(t) = std::fs::read_to_string(&file)
                && let Ok(v) = serde_json::from_str::<Value>(&t)
                && let Some(pid) = v["pid"].as_u64()
            {
                return pid;
            }
        }
    })
    .await
    .expect("the hub's MCP endpoint wrote no mcp.json")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cli_under_a_chats_agent_is_that_agents_and_one_outside_is_the_users() {
    whose_process(false).await;
}

/// Windows: the hub started inside a job of its own (as under a console or a CI runner's), one
/// that lets its processes break away. Each agent's job is nested in it; what an agent starts is
/// still the agent's, and cannot break away from it.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_hub_inside_a_job_still_keeps_each_agent_in_its_own() {
    inside_a_job_that_lets_go();
    whose_process(true).await;
}

/// This test's process (and so the hub it starts) in a new job with
/// `JOB_OBJECT_LIMIT_BREAKAWAY_OK`. For good: a process leaves no job.
#[cfg(windows)]
fn inside_a_job_that_lets_go() {
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: a new job, its limits set from a zeroed struct of the size given, this process put
    // in it; the job handle is kept open (leaked) for as long as the process runs.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        assert!(!job.is_null(), "{}", std::io::Error::last_os_error());
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_BREAKAWAY_OK;
        let set = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        assert_ne!(set, 0, "{}", std::io::Error::last_os_error());
        let put = AssignProcessToJobObject(job, GetCurrentProcess());
        assert_ne!(put, 0, "{}", std::io::Error::last_os_error());
    }
}

/// The hub, an agent that leaves three processes dialing it, a terminal's CLI, the test's own:
/// whose each is. `in_job`: the test's process is in a job already (Windows).
async fn whose_process(in_job: bool) {
    let dir = scratch();
    let root = Root::new(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let home = root.path().to_string_lossy().into_owned();
    // Where the stand-in's processes dial ("dial-hub").
    std::fs::write(folder.join("hub-home"), &home).unwrap();
    // The hub this CLI starts takes the window below as its proven one (only it opens a
    // terminal, plan/19 3d).
    let mut first = opts(&root);
    let key = window::key_for(&mut first);
    let c = HubClient::connect(first).await.unwrap();
    let _stop = StopOnPanic(c.link().hub().hub.and_then(|h| h.pid));

    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "dial-hub"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(&c, &chat, "dial-hub").await;
    // A CLI in a terminal of the hub's own (the app's): opened by a window.
    let mut w = window::window(opts(&root), &key);
    w.link.name = "window".into();
    let window = HubClient::connect(w).await.unwrap();
    window
        .call_raw(
            "term.open",
            json!({"cmd": env!("CARGO_BIN_EXE_faustian-acp-stub"),
                "args": ["--dial", home, "tree-term", "stay"],
                "cwd": folder.to_string_lossy(), "cols": 80, "rows": 24}),
        )
        .await
        .unwrap();
    let m = metrics_with(
        &c,
        &[
            "tree-direct",
            "tree-orphan",
            "tree-setsid",
            "tree-session",
            "tree-term",
        ],
    )
    .await;
    let me = c.call_raw("whoami", json!({})).await.unwrap();
    let serve = mcp_serve_pid(&root).await;
    let agent_pid: u64 = std::fs::read_to_string(folder.join("agent.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();

    let agents = (json!("agent"), json!(chat));
    let user = (json!("user"), Value::Null);
    let tree = m["tree"].as_str();
    // On CI the user's systemd is there (the workflow keeps it, linger): the cgroup way must be
    // the one taken, not the chain it falls back to.
    if cfg!(target_os = "linux") && std::env::var_os("CI").is_some() {
        assert_eq!(tree, Some("cgroup"), "treeReason {}", m["treeReason"]);
    }
    // On macOS the chain is the way, not a fall-back: no reason is said.
    if cfg!(target_os = "macos") {
        assert_eq!(tree, Some("chain"));
        assert_eq!(m["treeReason"], Value::Null);
    }
    // On Windows the job way is always there (jobs nest since Windows 8).
    if cfg!(windows) {
        assert_eq!(
            tree,
            Some("job"),
            "treeReason {} (in a job: {in_job})",
            m["treeReason"]
        );
    }
    match tree {
        Some("cgroup") => {
            assert_eq!(m["treeReason"], Value::Null);
            for n in ["tree-direct", "tree-orphan", "tree-setsid", "tree-session"] {
                assert_eq!(origin(&m, n), agents, "{n}: born in the agent's cgroup");
            }
        }
        Some("job") => {
            assert_eq!(m["treeReason"], Value::Null);
            for n in ["tree-direct", "tree-orphan", "tree-setsid", "tree-session"] {
                assert_eq!(origin(&m, n), agents, "{n}: started in the agent's job");
            }
            assert_eq!(
                std::fs::read_to_string(folder.join("breakaway")).unwrap(),
                "refused",
                "the agent's job lets nothing break away (in a job that would: {in_job})"
            );
        }
        Some("chain") => {
            if !cfg!(target_os = "macos") {
                assert!(
                    m["treeReason"].is_string(),
                    "why not the cgroup or job way: {m}"
                );
            }
            assert_eq!(origin(&m, "tree-direct"), agents, "right under the agent");
            // A session of its own alone does not get out: its parent is still there.
            assert_eq!(
                origin(&m, "tree-session"),
                agents,
                "a session of its own, under the agent"
            );
            // Unix: left by its parent, in its group. Windows has no such groups.
            let left = if cfg!(windows) { &user } else { &agents };
            assert_eq!(&origin(&m, "tree-orphan"), left, "left by its parent");
            // The known limit of the chain (plan/19 §4): a session of its own, then left.
            assert_eq!(
                origin(&m, "tree-setsid"),
                user,
                "setsid and left: the known limit"
            );
        }
        None => {
            // No way on this system: nothing is said.
            for n in [
                "tree-direct",
                "tree-orphan",
                "tree-setsid",
                "tree-session",
                "tree-term",
                "faustian-cli",
            ] {
                assert_eq!(origin(&m, n), (Value::Null, Value::Null), "{n}");
            }
            assert_eq!(
                (me["origin"].clone(), me["agentOf"].clone()),
                (Value::Null, Value::Null)
            );
            assert_eq!(origin_of(&c, serve).await, (Value::Null, Value::Null));
            c.call_raw("hub.stop", json!({})).await.ok();
            return;
        }
        other => panic!("tree {other:?}"),
    }
    // A CLI in the hub's own terminal is the user's, and so is the test's own.
    assert_eq!(origin(&m, "tree-term"), user, "the hub's terminal");
    assert_eq!(origin(&m, "faustian-cli"), user);
    assert_eq!((me["origin"].clone(), me["agentOf"].clone()), user);
    // The hub's own helper (its MCP endpoint, `faustiand mcp serve`) is not an agent's.
    assert_eq!(origin_of(&c, serve).await, user, "the hub's MCP endpoint");
    // The agent itself is its chat's.
    assert_eq!(origin_of(&c, agent_pid).await, agents, "the agent");
    c.call_raw("hub.stop", json!({})).await.ok();
}

/// The answers a process "dial-hub" left made (`answers-<name>.json` in `folder`), once it
/// wrote them all.
async fn answers_of(folder: &std::path::Path, name: &str) -> Vec<Value> {
    let file = folder.join(format!("answers-{name}.json"));
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            if let Ok(t) = std::fs::read_to_string(&file) {
                return serde_json::from_str::<Vec<Value>>(&t).unwrap();
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{name} made no calls"))
}

/// The calls a process "dial-hub" leaves makes once it dialed (`calls-<name>.json`), as
/// `role` (`cli`, or `ui` with only the cookie).
fn ask(folder: &std::path::Path, name: &str, role: &str, calls: Value) {
    std::fs::write(
        folder.join(format!("calls-{name}.json")),
        json!({"role": role, "calls": calls}).to_string(),
    )
    .unwrap();
}

/// A refusal's code, or `ok`.
fn said(a: &Value) -> String {
    if a["ok"] == true {
        return "ok".into();
    }
    a["code"].as_str().unwrap_or("(none)").to_string()
}

/// An agent's commands always follow the agent's rules (plan/13 decision 3, o29j8t): on the
/// hub's own socket, where the caller is the owner, a process in an agent's tree only reads.
/// What else an agent does goes through its team tools, where its rules are; refused here
/// `agent_tree`, as a CLI and as a window that only read the cookie, whatever the role would
/// let it. The proven window's ops keep their own refusal (`proven_window_only`); what the
/// user's terminal asks the owner for on an owner card (98k3ly) an agent gets `agent_tree` for,
/// and no card opens. A project it
/// makes goes as its `create_project` makes one: never the home or Faustian's data, its own
/// folder yes, made by it (v2's workitems-agents).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_an_agent_starts_only_reads_on_the_hubs_socket_and_makes_a_project_as_its_tool_does() {
    let dir = scratch();
    let root = Root::new(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(folder.join("sub")).unwrap();
    let home = root.path().to_string_lossy().into_owned();
    std::fs::write(folder.join("hub-home"), &home).unwrap();
    let mut first = opts(&root);
    let key = window::key_for(&mut first);
    let c = HubClient::connect(first).await.unwrap();
    let _stop = StopOnPanic(c.link().hub().hub.and_then(|h| h.pid));
    let mut w = window::window(opts(&root), &key);
    w.link.name = "window".into();
    let window = HubClient::connect(w).await.unwrap();
    window
        .call_raw("reach.set", json!({"mayCreateProjects": true}))
        .await
        .unwrap();
    let start = json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hi"});
    ask(
        &folder,
        "tree-direct",
        "cli",
        json!([
            {"op": "whoami", "args": {}},
            {"op": "chat.rename", "args": {"chat": "nope", "nickname": "x"}},
            {"op": "agent.start", "args": start},
            {"op": "limits.set", "args": {"key": "agents.nestedStart", "choice": "no"}},
            {"op": "reach.set", "args": {"mayCreateProjects": false}},
            {"op": "item.accept", "args": {"item": "nope"}},
            {"op": "project.create", "args": {"folder": "~", "title": "No"}},
            {"op": "project.create", "args": {"folder": home, "title": "No"}},
            {"op": "project.create",
                "args": {"folder": folder.join("sub").to_string_lossy(), "title": "Ours"}},
            {"op": "mcpServers.add", "args": {"name": "x", "command": "x-mcp"}},
            {"op": "mcpServers.list", "args": {}},
            {"op": "chat.mcpSet", "args": {"chat": "nope", "key": "faustian::x", "on": false}},
        ]),
    );
    ask(
        &folder,
        "tree-session",
        "ui",
        json!([
            {"op": "item.set", "args": {}},
            {"op": "item.start", "args": {}},
            {"op": "project.create",
                "args": {"folder": dir.path().to_string_lossy(), "title": "No"}},
        ]),
    );
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "dial-hub"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(&c, &chat, "dial-hub").await;

    let cli = answers_of(&folder, "tree-direct").await;
    let whoami = &cli[0]["data"];
    assert_eq!(
        (&whoami["origin"], &whoami["agentOf"], &whoami["checked"]),
        (&json!("agent"), &json!(chat), &json!(true)),
        "it reads: {}",
        cli[0]
    );
    let codes: Vec<String> = cli.iter().map(said).collect();
    assert_eq!(
        codes[1..],
        [
            "agent_tree",
            "agent_tree",
            "agent_tree",
            // The proven window's: its own refusal, not the agent's.
            "proven_window_only",
            "proven_window_only",
            "project_create_home",
            "project_create_data",
            "ok",
            // What the user's terminal asks the owner for on a card (98k3ly): no card for an
            // agent, the agent's refusal.
            "agent_tree",
            "agent_tree",
            "agent_tree",
        ],
        "{cli:?}"
    );
    assert_eq!(
        window.call_raw("owner.cards", json!({})).await.unwrap(),
        json!({"cards": []}),
        "an agent opens no owner card"
    );
    assert_eq!(cli[1]["code"], "agent_tree");
    let ours = &cli[8]["data"];
    assert_ne!(
        ours["items"][0]["createdBy"], "user",
        "made by the agent: {ours}"
    );
    assert!(
        ours["items"][0]["createdBy"]
            .as_str()
            .is_some_and(|b| !b.is_empty()),
        "{ours}"
    );
    // A window that only read the cookie: the role lets it, its process does not.
    let ui = answers_of(&folder, "tree-session").await;
    let codes: Vec<String> = ui.iter().map(said).collect();
    assert_eq!(
        codes,
        ["agent_tree", "agent_tree", "project_create_outside"],
        "{ui:?}"
    );
    assert!(!dir.path().join(".faustian").exists());
    // The user's own, the same calls: not the agent's refusal.
    for (op, args) in [
        ("chat.rename", json!({"chat": "nope", "nickname": "x"})),
        ("item.set", json!({})),
    ] {
        if let Err(faustian_link::LinkError::Hub { detail, .. }) = c.call_raw(op, args).await {
            let code = detail.and_then(|d| d.get("code").cloned());
            assert_ne!(code, Some(json!("agent_tree")), "{op}");
        }
    }
    c.call_raw("hub.stop", json!({})).await.ok();
}

/// `agents.treeCheck` (plan/18, G): on unless the proven window turns it off; the CLI's turning
/// it off is a loosening, refused `proven_window_only`. Off, whose process a connection is
/// decides nothing, as before the check: what an agent starts is the terminal it was, the
/// terminal makes no project. `hub.metrics` and `whoami` say which.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_the_proven_window_turns_the_tree_check_off_and_then_whose_process_decides_nothing() {
    let dir = scratch();
    let root = Root::new(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(folder.join("sub")).unwrap();
    let home = root.path().to_string_lossy().into_owned();
    std::fs::write(folder.join("hub-home"), &home).unwrap();
    let mut first = opts(&root);
    let key = window::key_for(&mut first);
    let c = HubClient::connect(first).await.unwrap();
    let _stop = StopOnPanic(c.link().hub().hub.and_then(|h| h.pid));
    let mut w = window::window(opts(&root), &key);
    w.link.name = "window".into();
    let window = HubClient::connect(w).await.unwrap();

    let row = c
        .call_raw("limits.list", json!({"key": "agents.treeCheck"}))
        .await
        .unwrap()["limits"][0]
        .clone();
    assert_eq!(row["class"], "security", "{row}");
    assert_eq!(row["parts"][0]["default"], 1, "on: {row}");
    let m = c.call_raw("hub.metrics", json!({})).await.unwrap();
    assert_eq!(m["treeCheck"], true);
    let off = json!({"key": "agents.treeCheck", "choice": "off"});
    match c.call_raw("limits.set", off.clone()).await {
        Err(faustian_link::LinkError::Hub { detail, .. }) => {
            assert_eq!(detail.unwrap()["code"], "proven_window_only")
        }
        other => panic!("the CLI turned the check off: {other:?}"),
    }
    window.call_raw("limits.set", off).await.unwrap();
    let m = c.call_raw("hub.metrics", json!({})).await.unwrap();
    assert_eq!(m["treeCheck"], false);
    assert_eq!(
        c.call_raw("whoami", json!({})).await.unwrap()["checked"],
        false
    );

    ask(
        &folder,
        "tree-direct",
        "cli",
        json!([
            {"op": "whoami", "args": {}},
            {"op": "chat.rename", "args": {"chat": "nope", "nickname": "x"}},
            {"op": "project.create",
                "args": {"folder": folder.join("sub").to_string_lossy(), "title": "No"}},
            {"op": "mcpServers.add", "args": {"name": "x", "command": "x-mcp"}},
        ]),
    );
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "dial-hub"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(&c, &chat, "dial-hub").await;
    let cli = answers_of(&folder, "tree-direct").await;
    // Still said, deciding nothing.
    let whoami = &cli[0]["data"];
    assert_eq!(
        (&whoami["origin"], &whoami["checked"]),
        (&json!("agent"), &json!(false)),
        "{}",
        cli[0]
    );
    assert_ne!(said(&cli[1]), "agent_tree", "{cli:?}");
    assert_eq!(said(&cli[2]), "project_create_ui_only", "{cli:?}");
    // Nor does the CLI ask the owner on a card then (98k3ly): unchecked, it may be an agent's.
    assert_eq!(said(&cli[3]), "proven_window_only", "{cli:?}");
    // The user's terminal too, as before the check.
    match c
        .call_raw(
            "project.create",
            json!({"folder": folder.join("sub").to_string_lossy(), "title": "No"}),
        )
        .await
    {
        Err(faustian_link::LinkError::Hub { detail, .. }) => {
            assert_eq!(detail.unwrap()["code"], "project_create_ui_only")
        }
        other => panic!("the terminal made a project unchecked: {other:?}"),
    }
    assert!(!folder.join("sub/.faustian").exists());
    window
        .call_raw("limits.reset", json!({"key": "agents.treeCheck"}))
        .await
        .unwrap();
    let m = c.call_raw("hub.metrics", json!({})).await.unwrap();
    assert_eq!(m["treeCheck"], true);
    c.call_raw("hub.stop", json!({})).await.ok();
}

/// Every op of the table, called by a process an agent left (as the CLI, with no arguments),
/// meets what the gate says of it (`faustiand::tree::gate`): a read goes on (as the
/// connection's own calls do: `whoami`, `hub.metrics`, the subscriptions), the proven window's
/// meets `proven_window_only`, `project.create` goes the agent's tool's way, and every other
/// gets `agent_tree`. An op added to the table is in here by itself. Those the table lets
/// agents call with neither a tool nor an `ITEM:` line of theirs are answered by no socket of
/// the hub yet: the user is told so too.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_op_of_the_table_from_an_agents_process_meets_the_gate() {
    use faustiand::tree::{Gate, Rules, agents_with_no_way, gate};
    let dir = scratch();
    let root = Root::new(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let home = root.path().to_string_lossy().into_owned();
    std::fs::write(folder.join("hub-home"), &home).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let _stop = StopOnPanic(c.link().hub().hub.and_then(|h| h.pid));
    let calls: Vec<Value> = faustian_proto::OPS
        .iter()
        .map(|o| json!({"op": o.name, "args": {}}))
        .collect();
    ask(&folder, "tree-direct", "cli", Value::Array(calls));
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "dial-hub"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(&c, &chat, "dial-hub").await;
    let answers = answers_of(&folder, "tree-direct").await;
    assert_eq!(answers.len(), faustian_proto::OPS.len());
    let none = serde_json::Map::new();
    let mut wrong = Vec::new();
    for (op, a) in faustian_proto::OPS.iter().zip(&answers) {
        assert_eq!(a["op"], op.name);
        let code = said(a);
        let fits = match gate(Rules::Agent(Some(&chat)), op.name, &none) {
            Gate::Pass => code != "agent_tree" && code != "origin_unknown",
            Gate::Window => code == "proven_window_only",
            Gate::OwnWay(_) => code.starts_with("project_create"),
            Gate::Refuse => code == "agent_tree",
        };
        if !fits {
            wrong.push(format!("{}: {a}", op.name));
        }
    }
    assert!(
        wrong.is_empty(),
        "not as the gate says:\n{}",
        wrong.join("\n")
    );
    for op in faustian_proto::OPS.iter().filter(|o| agents_with_no_way(o)) {
        match c.call_raw(op.name, json!({})).await {
            Err(faustian_link::LinkError::Hub { code, .. }) => assert_eq!(
                code,
                Some(faustian_proto::ErrorCode::UnknownOp),
                "{} is answered: which way is the agent's?",
                op.name
            ),
            Ok(v) => panic!("{} is answered: {v}", op.name),
            Err(e) => panic!("{}: {e}", op.name),
        }
    }
    c.call_raw("hub.stop", json!({})).await.ok();
}
