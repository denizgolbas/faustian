//! v2's `test/workitems-agents.test.js`, check by check, against v3's hub. The oracle counts that
//! file as not equivalent against the Rust hub (testing/oracle/manifest.json): its fake window
//! speaks v2's window protocol (role window, the chats it holds, its agents' chat tokens on the
//! hub's own link), which v3's hub does not serve: it keeps the chats itself, and an agent
//! reaches it only through its team tools. So each of its 34 checks is here as one of these:
//! - a v3 test that checks the same thing (its file and name, both checked to exist);
//! - a test in this file, for what no other test checked;
//! - on purpose different in v3: the decision, and the test that shows v3's way.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names.
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_proto::Role;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

/// Where one v2 check stands in v3.
enum Counterpart {
    /// A test elsewhere in the repository: its file (from the repository root) and its name.
    Test(&'static str, &'static str),
    /// A test in this file.
    Here(&'static str),
    /// In v3, on purpose stricter than v2: the decision, and the test (file, name) that shows
    /// v3's way.
    Differs(&'static str, &'static str, &'static str),
}
use Counterpart::*;

const AGENT_PROJECTS: &str = "crates/faustiand/tests/agent_projects.rs";
const WHERE_AND_WHEN: &str = "an_agent_makes_a_project_only_where_and_when_the_user_lets_it";
const PROJECTS: &str = "crates/faustiand/tests/projects.rs";
const DELETED: &str = "a_project_is_deleted_as_v2_deletes_it_its_own_files_only";
const DRIVE: &str = "crates/faustian-app/tests/drive.rs";
const MCP_CLIENTS: &str = "crates/faustiand/tests/mcp_clients.rs";
const HERE: &str = "an_agent_makes_as_many_projects_as_it_is_asked_and_changes_none_as_the_user";

/// workitems-agents' checks, numbered as they run (18 runs where links are made: not on
/// Windows).
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "with the setting on, an agent is offered create_project",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        2,
        "an agent creates a project in its own folder",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        3,
        "in the repository by default, not personal",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        4,
        "the goal is the root item, made by the agent",
        Here(HERE),
    ),
    (
        5,
        "the project's log says which agent and chat made it",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        6,
        "project.json records the agent too",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        7,
        "the window is sent the project at once (the Projects sidebar)",
        Test(
            "crates/fa-shell-pane/tests/pane.rs",
            "a_project_an_agent_made_is_told_until_opened_or_closed",
        ),
    ),
    (
        8,
        "the user is told: which agent, which project, where",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        9,
        "the notice reads \"<Agent> created the project <title> in <folder>.\"",
        Test(DRIVE, "a_project_an_agent_made_is_told_with_open_and_close"),
    ),
    // See vcr45a: the agent's own ways (team tools, ITEM: lines) never accept; the hub's
    // item.accept, item.reopen, item.setStatus and item.drop are not the proven window's only.
    (
        10,
        "the agent still never accepts, not even in its own project",
        Here(HERE),
    ),
    (
        11,
        "an agent cannot delete a project (no such Link operation)",
        Test(
            "crates/faustiand/src/mcp.rs",
            "an_agent_may_what_v2s_table_lets_it_and_nothing_else",
        ),
    ),
    (
        12,
        "an agent still cannot edit items as the user does",
        Here(HERE),
    ),
    (13, "one project per folder", Here(HERE)),
    (
        14,
        "a folder outside its own and not open in Faustian is refused, with the reason",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        15,
        "a folder that does not exist is refused; the agent cannot make folders",
        Here(HERE),
    ),
    (
        16,
        "the home folder is refused",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (17, "a folder above its own is refused", Here(HERE)),
    (
        18,
        "a link inside its folder that leads outside is refused",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        19,
        "a folder open in Faustian (list_projects) is allowed",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        20,
        "a folder inside its own, personal when the agent asks",
        Here(HERE),
    ),
    (
        21,
        "a fourth project in a day is created like the others",
        Here(HERE),
    ),
    (
        22,
        "another agent creates one too, and it records who made it",
        Here(HERE),
    ),
    (
        23,
        "with the setting off, create_project is not offered",
        Here(HERE),
    ),
    (
        24,
        "with the setting off, creating is refused",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        25,
        "an outside client is never offered create_project",
        Test(
            MCP_CLIENTS,
            "an_outside_client_with_every_grant_never_makes_a_project",
        ),
    ),
    (
        26,
        "an outside client calling it anyway is refused",
        Test(
            MCP_CLIENTS,
            "an_outside_client_with_every_grant_never_makes_a_project",
        ),
    ),
    (
        27,
        "the terminal still creates a project anywhere, as the user",
        Differs(
            "on purpose stricter (the coordinator's decision, 30 Dec 2026): only the app makes \
             a project, the terminal is refused (project_create_ui_only), as the hub cannot \
             tell an agent's own shell from the user's terminal: both connect with the cookie \
             (crates/faustiand/src/team.rs: not a sandbox)",
            PROJECTS,
            "projects_are_made_as_v2_makes_them",
        ),
    ),
    (
        28,
        "...and the user is not told of their own project",
        Test(AGENT_PROJECTS, WHERE_AND_WHEN),
    ),
    (
        29,
        "the window deletes an agent's project: its files go",
        Test(PROJECTS, DELETED),
    ),
    (
        30,
        "...and it leaves the Projects sidebar",
        Test(PROJECTS, DELETED),
    ),
    (31, "...and stays gone", Test(PROJECTS, DELETED)),
    (
        32,
        "a personal one is deleted from ~/.faustian/projects",
        Test(PROJECTS, DELETED),
    ),
    (33, "the folder itself stays", Test(PROJECTS, DELETED)),
    (
        34,
        "a window cannot delete a project as an agent",
        Test(PROJECTS, DELETED),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_workitems_agents_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=34).collect::<Vec<_>>());
    check_all(CHECKS, include_str!("workitems_agents.rs"));
}

fn check_all(checks: &[(u32, &str, Counterpart)], here: &str) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (n, name, counterpart) in checks {
        assert!(!name.trim().is_empty(), "check {n} has no name");
        match counterpart {
            Test(file, test) => {
                let text = std::fs::read_to_string(repo.join(file))
                    .unwrap_or_else(|e| panic!("check {n}: {file}: {e}"));
                assert!(
                    text.contains(&format!("fn {test}(")),
                    "check {n}: no test {test} in {file}"
                );
            }
            Here(test) => assert!(
                here.contains(&format!("fn {test}(")),
                "check {n}: no test {test} here"
            ),
            Differs(why, file, test) => {
                assert!(!why.trim().is_empty(), "check {n}: no reason");
                let text = std::fs::read_to_string(repo.join(file))
                    .unwrap_or_else(|e| panic!("check {n}: {file}: {e}"));
                assert!(
                    text.contains(&format!("fn {test}(")),
                    "check {n}: no test {test} in {file}"
                );
            }
        }
    }
}

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fw")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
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
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": prompt,
                "team": true}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    answered(c, &chat, &format!("echo: {prompt}")).await;
    (chat, r["nickname"].as_str().unwrap().to_string())
}

/// The agent of `chat` calls `tool` with `args`: what its echo says of it.
async fn call(c: &HubClient, chat: &str, tool: &str, args: Value) -> String {
    let text = format!("team-call {tool} {args}");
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

/// The project the echo of a `create_project` carries.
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

fn refused(echo: &str, tool: &str, code: &str) -> bool {
    echo.contains(&format!("[team {tool} refused: {code}: "))
}

/// 4, 10, 12, 13, 15, 17, 20–23: an agent's goal is a `todo` root item it made; it changes
/// none of its project's items as the user does (not its status to accepted, not its title);
/// a folder that has a project, its own folder's parent, and one that is not there are
/// refused, and nothing is made; it makes as many projects as it is asked (a fourth, a
/// personal one in a folder inside its own); another agent's names that agent; with the
/// setting off again, the tool is no longer listed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_makes_as_many_projects_as_it_is_asked_and_changes_none_as_the_user() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let home = base.join("home");
    let work = home.join("work");
    let proj = work.join("proj");
    for d in ["sub", "sub2", "sub3", "sub4"] {
        std::fs::create_dir_all(proj.join(d)).unwrap();
    }
    let root = Root::from_flag(base.join("data"));
    let app = HubClient::connect(window::proven(opts(&root, &home, Role::Ui)))
        .await
        .unwrap();
    let (recep, recep_name) = start(&app, &proj, "hello recep").await;
    let (temel, temel_name) = start(&app, &proj, "hello temel").await;
    app.call_raw("reach.set", json!({"mayCreateProjects": true}))
        .await
        .unwrap();
    let folder = |p: &Path| p.to_string_lossy().into_owned();

    // 4: the goal is the root item, made by the agent, to do.
    let echo = call(
        &app,
        &recep,
        "create_project",
        json!({"folder": folder(&proj), "title": "Shop", "goal": "Sell shoes."}),
    )
    .await;
    let shop = made(&echo);
    let root_id = shop["rootId"].as_str().unwrap().to_string();
    let goal = shop["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == json!(root_id))
        .unwrap()
        .clone();
    assert_eq!(
        (&goal["createdBy"], &goal["status"], &goal["description"]),
        (&json!(recep_name), &json!("todo"), &json!("Sell shoes.")),
        "{goal}"
    );
    let items = proj.join(".faustian/project/items");
    let goal_file = || std::fs::read_to_string(items.join(format!("{root_id}.md"))).unwrap();

    // 10, 12: in its own project too, it accepts nothing and edits nothing as the user does.
    let accept = call(
        &app,
        &recep,
        "update_items",
        json!({"project": shop["id"], "items": [{"item": root_id, "status": "accepted"}]}),
    )
    .await;
    // A status is no field of `update_items`: v2 writes the item as it was (its `rev` one
    // more, an `edit` log line), and so does v3; it stays to do.
    let result = accept.split("[team update_items").nth(1).unwrap_or("");
    assert!(!result.contains("\"accepted\""), "{accept}");
    assert!(goal_file().contains("\nstatus: todo\n"), "{}", goal_file());
    let before = goal_file();
    let edit = call(
        &app,
        &recep,
        "update_items",
        json!({"project": shop["id"], "items": [{"item": root_id, "title": "Mine"}]}),
    )
    .await;
    assert!(
        refused(&edit, "update_items", "items_not_allowed"),
        "{edit}"
    );
    assert_eq!(goal_file(), before, "the refused edit wrote nothing");

    // 13: one project per folder.
    let again = call(
        &app,
        &recep,
        "create_project",
        json!({"folder": folder(&proj), "title": "Shop again"}),
    )
    .await;
    assert!(
        again.contains("[team create_project refused: ") && again.contains("already has a project"),
        "{again}"
    );
    // 17: its folder's parent is not its folder.
    let up = call(
        &app,
        &recep,
        "create_project",
        json!({"folder": folder(&proj.join("..")), "title": "Up"}),
    )
    .await;
    assert!(
        refused(&up, "create_project", "project_create_outside"),
        "{up}"
    );
    assert!(!work.join(".faustian").exists(), "nothing made above it");
    // 15: an agent makes no folder.
    let nope = proj.join("nope");
    let missing = call(
        &app,
        &recep,
        "create_project",
        json!({"folder": folder(&nope), "title": "Nothing"}),
    )
    .await;
    assert!(
        refused(&missing, "create_project", "project_create_refused"),
        "{missing}"
    );
    assert!(!nope.exists(), "the folder was made");

    // 20, 21: a personal one in a folder inside its own, then two more: a fourth like the rest.
    let personal = made(
        &call(
            &app,
            &recep,
            "create_project",
            json!({"folder": folder(&proj.join("sub")), "title": "Personal", "personal": true}),
        )
        .await,
    );
    assert_eq!(personal["personal"], true, "{personal}");
    let pid = personal["id"].as_str().unwrap();
    assert!(
        home.join(".faustian/projects")
            .join(pid)
            .join("project.json")
            .is_file()
    );
    assert!(
        !proj.join("sub/.faustian").exists(),
        "nothing in the folder"
    );
    for (n, sub) in [(3, "sub2"), (4, "sub3")] {
        let echo = call(
            &app,
            &recep,
            "create_project",
            json!({"folder": folder(&proj.join(sub)), "title": format!("Number {n}")}),
        )
        .await;
        assert_eq!(made(&echo)["title"], format!("Number {n}"), "{echo}");
        assert!(
            proj.join(sub)
                .join(".faustian/project/project.json")
                .is_file(),
            "{sub}"
        );
    }

    // 22: another agent's project names that agent.
    let by_temel = made(
        &call(
            &app,
            &temel,
            "create_project",
            json!({"folder": folder(&proj.join("sub4")), "title": "By Temel"}),
        )
        .await,
    );
    assert_eq!(by_temel["items"][0]["createdBy"], json!(temel_name));

    // 23: off again, the tool is no longer listed.
    app.call_raw("reach.set", json!({"mayCreateProjects": false}))
        .await
        .unwrap();
    let listed = tools(&app, &temel, "team-tools off again").await;
    assert!(listed.contains("list_projects"), "{listed}");
    assert!(!listed.contains("create_project"), "{listed}");
    stop(app, &root).await;
}
