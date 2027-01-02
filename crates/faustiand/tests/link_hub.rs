//! v2's `test/link-hub.test.js`, check by check, against v3's hub. The oracle counts that file as
//! not equivalent against the Rust hub (testing/oracle/manifest.json): its two fake windows speak
//! v2's window protocol, and v3's hub serves no windows; it keeps the chats itself. So each of its
//! 45 checks is here as one of these:
//! - a v3 test that checks the same thing (its file and name, both checked to exist);
//! - a test in this file, for what today's hub does and no other test checked;
//! - "not in v3": why;
//! - the work item it waits for.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

/// Where one v2 check stands in v3.
enum Counterpart {
    /// A test elsewhere in the repository: its file (from the repository root) and its name.
    Test(&'static str, &'static str),
    /// A test in this file.
    Here(&'static str),
    /// Not in v3, and why.
    NotInV3(&'static str),
    /// Waits for this work item (its id), and what is missing.
    Waits(&'static str, &'static str),
}
use Counterpart::*;

const TEAM_TOOLS: &str = "crates/faustiand/tests/team_tools.rs";
const PAGES: &str = "a_team_agent_reads_a_chat_page_by_page_and_lists_chats_by_state_as_in_v2";
const WIRE: &str = "crates/faustian-hub-wire/tests/wire.rs";
const PHONE: &str =
    "phone access (Same Wi-Fi port, on and off, its expiry) is not in faustiand yet";

/// link-hub's checks, numbered as they run (3 and 4 are the same check, made twice).
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "hub socket is up",
        Test(
            "crates/faustiand/tests/closing.rs",
            "a_hub_with_only_idle_chats_ends_when_its_last_client_leaves",
        ),
    ),
    (
        2,
        "whoami: a local client without a token or a chat is the user's terminal",
        Here("a_local_client_is_the_users_terminal_and_says_its_grants"),
    ),
    (
        3,
        "accounts with no window refused",
        NotInV3("the accounts are the hub's own: there is no window to be missing"),
    ),
    (
        4,
        "accounts with no window refused",
        NotInV3("the accounts are the hub's own: there is no window to be missing"),
    ),
    (
        5,
        "windows are told the hub protocol",
        Test(WIRE, "faustian_link_clients_talk_to_it_in_both_framings"),
    ),
    (
        6,
        "the hub has every feature a window needs",
        NotInV3("a window's NEEDS list: v3's hub serves no windows"),
    ),
    (7, "chats of both windows listed", Test(TEAM_TOOLS, PAGES)),
    (
        8,
        "a chat summary has key, nickname, state",
        Here("a_chats_row_has_its_key_nickname_and_state_and_is_read_by_its_nickname"),
    ),
    (
        9,
        "list_chats: a chat an agent started names its starter by key and nickname",
        Test(
            "crates/faustiand/tests/team_start.rs",
            "a_team_agent_starts_agents_in_its_folder_and_no_further",
        ),
    ),
    (
        10,
        "list_chats: an outside agent's start has its name and no key",
        Test(
            "crates/faustiand/tests/mcp_clients.rs",
            "an_outside_client_messages_starts_stops_marks_and_sets_as_its_grants_allow",
        ),
    ),
    (
        11,
        "list_chats: the owner's chat has no starter",
        Here("a_chats_row_has_its_key_nickname_and_state_and_is_read_by_its_nickname"),
    ),
    (12, "chats filtered by state", Test(TEAM_TOOLS, PAGES)),
    (
        13,
        "chat.read by nickname: last page",
        Here("the_users_own_client_reads_a_chat_a_page_at_a_time_with_v2s_arguments"),
    ),
    (
        14,
        "chat.read by key, the page before",
        Here("the_users_own_client_reads_a_chat_a_page_at_a_time_with_v2s_arguments"),
    ),
    (
        15,
        "a nickname's last word finds the chat",
        Here("a_chat_is_found_by_its_nicknames_last_word_and_a_shared_word_names_both"),
    ),
    (
        16,
        "a word two chats share is an error naming both",
        Here("a_chat_is_found_by_its_nicknames_last_word_and_a_shared_word_names_both"),
    ),
    (
        17,
        "an unknown chat is an error",
        Here("the_users_own_client_reads_a_chat_a_page_at_a_time_with_v2s_arguments"),
    ),
    (
        18,
        "arguments are checked against the table",
        Here("the_users_own_client_reads_a_chat_a_page_at_a_time_with_v2s_arguments"),
    ),
    (
        19,
        "unknown arguments are refused",
        Here("the_users_own_client_reads_a_chat_a_page_at_a_time_with_v2s_arguments"),
    ),
    (
        20,
        "unknown operations are refused",
        Here("an_operation_the_table_lacks_is_refused_by_name"),
    ),
    (
        21,
        "accounts through a window",
        Test(
            "crates/faustiand/tests/accounts.rs",
            "an_account_says_its_plan_its_agents_at_work_and_what_a_new_one_can_run_on",
        ),
    ),
    (
        22,
        "projects through a window",
        Test(
            "crates/faustiand/tests/projects.rs",
            "the_hub_answers_as_v2_does_on_the_same_files",
        ),
    ),
    (
        23,
        "docker reads go to a window with the grants",
        Waits("va2qqd", "Docker is not in faustiand yet"),
    ),
    (
        24,
        "the user's terminal may restart a container (the window decides)",
        Waits("va2qqd", "Docker is not in faustiand yet"),
    ),
    (
        25,
        "an agent reads Docker with the read grant only",
        Waits(
            "va2qqd",
            "Docker is not in faustiand yet; agents' grants with g19yb1 HUB-32",
        ),
    ),
    (
        26,
        "docker restart needs the docker grant",
        Waits(
            "va2qqd",
            "Docker is not in faustiand yet; grants with g19yb1 HUB-32",
        ),
    ),
    (
        27,
        "the terminal has the items, projects, devices and docker grants",
        Here("a_local_client_is_the_users_terminal_and_says_its_grants"),
    ),
    (
        28,
        "docker prune is not a Link operation",
        Here("an_operation_the_table_lacks_is_refused_by_name"),
    ),
    (
        29,
        "a client cannot register chats",
        Test(WIRE, "pings_get_pongs_and_odd_lines_are_counted"),
    ),
    (
        30,
        "a client cannot turn on phone access",
        Waits("c436nc", PHONE),
    ),
    (
        31,
        "phone access on: its port listens",
        Waits("c436nc", PHONE),
    ),
    (
        32,
        "windows are told it is on",
        NotInV3("no windows: the app is told through the hub's events (c436nc)"),
    ),
    (
        33,
        "windows are told it is off",
        NotInV3("no windows: the app is told through the hub's events (c436nc)"),
    ),
    (
        34,
        "phone access off: its port closes",
        Waits("c436nc", PHONE),
    ),
    (
        35,
        "the socket stays up after phone access is off",
        Waits("c436nc", PHONE),
    ),
    (36, "the hub still runs", Waits("c436nc", PHONE)),
    (
        37,
        "settings alone leave phone access off",
        Waits("c436nc", PHONE),
    ),
    (
        38,
        "a closed window's chats are gone",
        Test(
            "crates/faustiand/tests/close.rs",
            "a_closed_chat_sleeps_and_its_next_message_takes_up_the_session",
        ),
    ),
    (
        39,
        "transcript: sender kept, long text cut with a note",
        Test(
            "crates/faustiand/src/hub/team_ops.rs",
            "a_chat_read_by_the_team_gives_messages_and_tool_titles_only",
        ),
    ),
    (
        40,
        "transcript: tools give paths, no diffs, a few output lines",
        NotInV3(
            "on purpose: read_chat gives a tool's title only, no paths and no output (team_ops.rs)",
        ),
    ),
    (
        41,
        "transcript: the open permission card is given",
        NotInV3("on purpose: read_chat never gives a permission card (team_ops.rs)"),
    ),
    (42, "transcript: paging", Test(TEAM_TOOLS, PAGES)),
    (
        43,
        "every operation in the table has a grant and a description",
        Here("every_operation_in_the_table_has_a_grant_and_a_description"),
    ),
    (
        44,
        "the hub ends once nothing is connected",
        Test(
            "crates/faustiand/tests/closing.rs",
            "a_hub_with_only_idle_chats_ends_when_its_last_client_leaves",
        ),
    ),
    (
        45,
        "the log records clients and phone access",
        Waits(
            "c436nc",
            "the phone access lines; the client lines are here (the_hubs_log_says_each_client_that_connects_and_nothing_private)",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_link_hub_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=45).collect::<Vec<_>>());
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let here = include_str!("link_hub.rs");
    for (n, name, counterpart) in CHECKS {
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
            NotInV3(why) => assert!(!why.trim().is_empty(), "check {n}: no reason"),
            Waits(item, what) => {
                assert!(!what.trim().is_empty(), "check {n}: nothing said");
                let id = item.split(' ').next().unwrap();
                assert!(
                    repo.join(".faustian/project/items")
                        .join(format!("{id}.md"))
                        .is_file(),
                    "check {n}: no item {id}"
                );
            }
        }
    }
}

/// 43: every op of the table has a grant and a description (v2 checked its ops.js the same way).
#[test]
fn every_operation_in_the_table_has_a_grant_and_a_description() {
    for op in faustian_proto::generated::ops::OPS {
        assert!(!op.grant.trim().is_empty(), "{} has no grant", op.name);
        assert!(
            !op.description.trim().is_empty(),
            "{} has no description",
            op.name
        );
    }
}

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fl")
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
            let text = p["items"].as_array().unwrap().iter().rev().find_map(|i| {
                i["text"]
                    .as_str()
                    .filter(|t| i["kind"] == "agent" && t.starts_with(start))
                    .map(str::to_string)
            });
            if p["meta"]["state"] == "idle"
                && let Some(t) = text
            {
                return t;
            }
            last = p;
        }
    })
    .await;
    got.unwrap_or_else(|_| panic!("not in time; the page: {last}"))
}

/// Sends `text` and waits for the echo of it.
async fn said(c: &HubClient, chat: &str, text: &str) -> String {
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
    answered(c, chat, &format!("echo: {text}")).await
}

async fn start(c: &HubClient, folder: &Path, prompt: &str) -> String {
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
    chat
}

/// The result the stand-in's echo carries for `tool`, when its agent called it.
async fn tool(c: &HubClient, chat: &str, tool: &str, args: Value) -> Value {
    let echo = said(c, chat, &format!("team-call {tool} {args}")).await;
    let at = echo
        .find(&format!("[team {tool}: "))
        .unwrap_or_else(|| panic!("no {tool} result: {echo}"));
    serde_json::Deserializer::from_str(&echo[at + tool.len() + 8..])
        .into_iter::<Value>()
        .next()
        .unwrap()
        .unwrap()
}

/// 8, 11, 13: a list_chats row has the chat's key, nickname and state, and a chat the user
/// started names no starter; read_chat finds a chat by its nickname as by its key.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chats_row_has_its_key_nickname_and_state_and_is_read_by_its_nickname() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let work = dir.path().join("w");
    let a = start(&c, &work, "hello a").await;
    let b = start(&c, &work, "hello b").await;
    said(&c, &b, "one").await;

    let list = tool(&c, &a, "list_chats", json!({})).await;
    let rows = list["chats"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{list}");
    for r in rows {
        assert!(r["chat"].as_str().is_some_and(|k| k == a || k == b), "{r}");
        assert!(r["nickname"].as_str().is_some_and(|n| !n.is_empty()), "{r}");
        assert!(r["state"].as_str().is_some_and(|s| !s.is_empty()), "{r}");
        assert!(r.get("startedBy").is_none(), "the user started it: {r}");
    }
    let nickname = rows.iter().find(|r| r["chat"] == b.as_str()).unwrap()["nickname"]
        .as_str()
        .unwrap()
        .to_string();

    let by_key = tool(&c, &a, "read_chat", json!({"chat": b, "limit": 2})).await;
    let by_name = tool(&c, &a, "read_chat", json!({"chat": nickname, "limit": 2})).await;
    assert_eq!(by_name["chat"], b.as_str(), "{by_name}");
    assert_eq!(by_name["items"], by_key["items"]);
    assert_eq!(by_name["nextBefore"], by_key["nextBefore"]);
    stop(c, &root).await;
}

/// 20, 28: an op the table does not have (v2's `chat.delete`, Docker's `prune`) is refused with
/// its name, on the hub's own socket.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_operation_the_table_lacks_is_refused_by_name() {
    for op in ["chat.delete", "docker.prune"] {
        assert!(
            !faustian_proto::generated::ops::OPS
                .iter()
                .any(|o| o.name == op),
            "{op} is in the table"
        );
    }
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    for op in ["chat.delete", "docker.prune"] {
        let e = c.call_raw(op, json!({})).await.unwrap_err();
        let text = e.to_string();
        assert!(
            text.contains("unknown operation") && text.contains(op),
            "{op}: {text}"
        );
    }
    stop(c, &root).await;
}

/// The stand-in's echo for a call of `tool` that was refused: the refusal's code and text.
async fn refusal(c: &HubClient, chat: &str, tool: &str, args: Value) -> String {
    let echo = said(c, chat, &format!("team-call {tool} {args}")).await;
    let at = echo
        .find(&format!("[team {tool} refused: "))
        .unwrap_or_else(|| panic!("{tool} was not refused: {echo}"));
    echo[at + tool.len() + 16..].to_string()
}

/// 15, 16: read_chat finds a chat by its whole nickname or its last word, in any case; a word
/// two chats share is refused, naming both by nickname and key; a word no chat has is unknown.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_is_found_by_its_nicknames_last_word_and_a_shared_word_names_both() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let work = dir.path().join("w");
    let a = start(&c, &work, "hello a").await;
    let b = start(&c, &work, "hello b").await;
    let d = start(&c, &work, "hello d").await;
    for (chat, nickname) in [(&b, "Deli Recep"), (&d, "Uzun Recep")] {
        c.call_raw("chat.rename", json!({"chat": chat, "nickname": nickname}))
            .await
            .unwrap();
    }

    for name in ["Deli Recep", "deli recep"] {
        let got = tool(&c, &a, "read_chat", json!({"chat": name, "limit": 1})).await;
        assert_eq!(got["chat"], b.as_str(), "{name}: {got}");
    }
    let got = tool(
        &c,
        &a,
        "read_chat",
        json!({"chat": "  Uzun Recep ", "limit": 1}),
    )
    .await;
    assert_eq!(got["chat"], d.as_str(), "{got}");
    // A last word two chats end in names both.
    let both = refusal(&c, &a, "read_chat", json!({"chat": "recep"})).await;
    assert!(
        both.starts_with("team_ambiguous_chat: \"recep\" names 2 chats: "),
        "{both}"
    );
    assert!(both.contains(&format!("Deli Recep ({b})")), "{both}");
    assert!(both.contains(&format!("Uzun Recep ({d})")), "{both}");
    // A last word only one chat has.
    c.call_raw("chat.rename", json!({"chat": d, "nickname": "Uzun Temel"}))
        .await
        .unwrap();
    let got = tool(&c, &a, "read_chat", json!({"chat": "temel", "limit": 1})).await;
    assert_eq!(got["chat"], d.as_str(), "{got}");
    let got = tool(&c, &a, "read_chat", json!({"chat": "Recep", "limit": 1})).await;
    assert_eq!(got["chat"], b.as_str(), "{got}");
    let none = refusal(&c, &a, "read_chat", json!({"chat": "Nobody"})).await;
    assert!(none.starts_with("team_unknown_chat: "), "{none}");
    stop(c, &root).await;
}

/// 18, 19: the hub checks a team tool's arguments as v2's did, with v2's words: over the table's
/// limit (`chat.read: limit must be at most 100`) and one the tool does not list are refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_team_tools_arguments_are_checked_against_the_table() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let work = dir.path().join("w");
    let a = start(&c, &work, "hello a").await;
    let b = start(&c, &work, "hello b").await;
    let over = refusal(&c, &a, "read_chat", json!({"chat": b, "limit": 1000})).await;
    assert!(
        over.starts_with("team_bad_args: chat.read: limit must be at most 100"),
        "{over}"
    );
    let extra = refusal(&c, &a, "read_chat", json!({"chat": b, "nope": 1})).await;
    assert!(
        extra.starts_with("team_bad_args: chat.read: unknown argument nope"),
        "{extra}"
    );
    // Within the table, the same call reads.
    let page = tool(&c, &a, "read_chat", json!({"chat": b, "limit": 100})).await;
    assert_eq!(page["chat"], b.as_str(), "{page}");
    stop(c, &root).await;
}

/// Checks 2 and 27: a local client with no chat is the user's terminal, and `whoami` says the
/// grants of the table it has: all but the app's own `ui`, which only the app has.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_local_client_is_the_users_terminal_and_says_its_grants() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let me = c.call_raw("whoami", json!({})).await.unwrap();
    assert_eq!(
        (&me["role"], &me["name"]),
        (&json!("terminal"), &json!("faustian-cli")),
        "{me}"
    );
    let grants: Vec<&str> = me["grants"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for g in [
        "read",
        "control",
        "jobs",
        "jobsAdmin",
        "items",
        "projects",
        "devices",
        "docker",
    ] {
        assert!(grants.contains(&g), "{g} in {grants:?}");
    }
    assert!(
        !grants.contains(&"ui"),
        "the terminal is not the app: {grants:?}"
    );

    let mut o = opts(&root);
    o.link.role = faustian_proto::Role::Ui;
    let app = HubClient::connect(o).await.unwrap();
    let me = app.call_raw("whoami", json!({})).await.unwrap();
    assert_eq!(me["role"], "ui", "{me}");
    assert!(
        me["grants"].as_array().unwrap().contains(&json!("ui")),
        "{me}"
    );
    assert_ne!(
        me["client"],
        c.call_raw("whoami", json!({})).await.unwrap()["client"]
    );
    app.close().await;
    stop(c, &root).await;
}

/// 13, 14, 17, 18, 19: the user's own client reads a chat with v2's `chat.read`: by its
/// nickname the last page, by its key the page before; a name no chat has is "no chat named",
/// and the arguments are checked against the table in v2's words.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_users_own_client_reads_a_chat_a_page_at_a_time_with_v2s_arguments() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let chat = start(&c, &dir.path().join("w"), "hello").await;
    for text in ["one", "two", "three", "four"] {
        said(&c, &chat, text).await;
    }
    c.call_raw(
        "chat.rename",
        json!({"chat": chat, "nickname": "Deli Recep"}),
    )
    .await
    .unwrap();
    let read = |args: Value| c.call_raw("chat.read", args);

    let page = read(json!({"chat": "Deli Recep", "limit": 4}))
        .await
        .unwrap();
    let items = page["items"].as_array().unwrap();
    let total = page["total"].as_u64().unwrap();
    assert_eq!(items.len(), 4, "{page}");
    assert_eq!(page["chat"], chat.as_str());
    assert!(
        items[3]["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("echo: four")),
        "the newest last: {page}"
    );
    assert_eq!(items[3]["at"], total - 1, "{page}");
    let before = page["nextBefore"].as_u64().expect("a page before");
    assert_eq!(page["more"], true);

    let earlier = read(json!({"chat": chat, "before": before, "limit": 4}))
        .await
        .unwrap();
    let items = earlier["items"].as_array().unwrap();
    assert!(!items.is_empty(), "{earlier}");
    assert!(
        items.iter().all(|i| i["at"].as_u64().unwrap() < before),
        "only items before {before}: {earlier}"
    );
    assert_eq!(items.last().unwrap()["at"], before - 1, "{earlier}");

    let refused = |r: Result<Value, faustian_link::LinkError>| match r {
        Err(faustian_link::LinkError::Hub { code, message, .. }) => (code, message),
        other => panic!("refused, not {other:?}"),
    };
    use faustian_proto::ErrorCode;
    let (code, message) = refused(read(json!({"chat": "Nobody"})).await);
    assert_eq!(code, Some(ErrorCode::NotFound));
    assert_eq!(message, "no chat named Nobody");
    let (code, message) = refused(read(json!({"chat": "Deli Recep", "limit": 1000})).await);
    assert_eq!(code, Some(ErrorCode::BadArgs));
    assert!(message.contains("at most 100"), "{message}");
    let (code, message) = refused(read(json!({"chat": "Deli Recep", "nope": 1})).await);
    assert_eq!(code, Some(ErrorCode::BadArgs));
    assert!(message.contains("unknown argument nope"), "{message}");
    stop(c, &root).await;
}

/// 45, its client half: the hub's log says each client that connects, by its label, name and
/// role, as v2's says `client connected`; no cookie and no folder in it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_hubs_log_says_each_client_that_connects_and_nothing_private() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let mut o = opts(&root);
    o.link.role = faustian_proto::Role::Ui;
    let app = HubClient::connect(o).await.unwrap();
    // An answer means the hub let it in and said it (`opened` comes before its first call);
    // being through its own side of the hello does not.
    app.call_raw("whoami", json!({})).await.unwrap();
    let cookie = std::fs::read(root.remote_dir().join("local.cookie")).unwrap();
    app.close().await;
    stop(c, &root).await;

    let log = std::fs::read_to_string(root.log_file()).unwrap();
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("client connected"))
        .collect();
    // In either order: a client is through once its answer is sent, and the hub says it in
    // `opened`, after reading where its process is (o29j8t), so the second may be said first.
    assert_eq!(lines.len(), 2, "{log}");
    assert!(
        lines
            .iter()
            .any(|l| l.contains(r#""name":"faustian-cli""#) && l.contains(r#""role":"client""#)),
        "{log}"
    );
    assert!(lines.iter().any(|l| l.contains(r#""role":"ui""#)), "{log}");
    let hex: String = cookie.iter().map(|b| format!("{b:02x}")).collect();
    assert!(
        !log.contains(&hex) && !log.as_bytes().windows(cookie.len()).any(|w| w == cookie),
        "no cookie in the log"
    );
    for l in &lines {
        assert!(
            !l.contains(&*dir.path().to_string_lossy()),
            "no folder: {l}"
        );
    }
}

/// `hub.stop` is answered to a client that reads late: the hub ends once its answer is
/// written, not a set time after it is queued. (Under load its writer came late, and the answer
/// went with it: "the hub closed the connection".) Here the answer waits behind a heap of
/// others the client has not read when the hub begins to stop.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_that_reads_late_still_gets_the_answer_to_hub_stop() {
    use faustian_proto::ndjson::{self, NdjsonDecoder};
    use faustian_proto::{Auth, Call, ClientInfo, Hello, Msg, Role};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let line = |m: &Msg| {
        let mut out = Vec::new();
        ndjson::encode(m, &mut out).unwrap();
        out
    };
    let call = |id: u64, op: &str| {
        line(&Msg::Call(Call {
            id,
            op: op.into(),
            args: Some(Default::default()),
        }))
    };
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    let cookie = std::fs::read(root.remote_dir().join("local.cookie")).unwrap();
    let io = faustian_link::transport::Target::from(root.address())
        .dial()
        .await
        .unwrap()
        .io;
    let (mut r, mut w) = tokio::io::split(io);
    let mut dec = NdjsonDecoder::new();
    let mut buf = vec![0u8; 64 * 1024];
    let name = "faustian-cli";
    w.write_all(&line(&Msg::Hello(Hello {
        role: Role::Cli,
        protocol: Some(4),
        client: Some(ClientInfo {
            name: name.into(),
            version: Some("0".into()),
            build: None,
        }),
        features: None,
        token: None,
        chat: None,
        resume: None,
    })))
    .await
    .unwrap();
    let welcome = loop {
        if let Some(m) = dec.next_msg() {
            break m.unwrap();
        }
        let n = r.read(&mut buf).await.unwrap();
        assert!(n > 0, "no welcome");
        dec.push(&buf[..n]);
    };
    let Msg::Welcome(welcome) = welcome else {
        panic!("not a welcome: {welcome:?}")
    };
    let nonce = welcome.nonce.expect("a local hub asks for the cookie");
    let mac = faustian_link::auth::mac(&cookie, &nonce, name);
    let mut out = line(&Msg::Auth(Auth { mac, ui: None }));
    // Answers the client does not read yet: far more than a socket holds (about 450 KB; a Unix
    // socket holds some 200 KB at most), and no more, so reading them all takes little of the
    // hub's bounded wait (2 s for its answer to be written) on a loaded machine too.
    const HEAP: u64 = 500;
    for id in 1..=HEAP {
        out.extend(call(id, "hub.metrics"));
    }
    out.extend(call(HEAP + 1, "hub.stop"));
    w.write_all(&out).await.unwrap();
    w.flush().await.unwrap();
    // The hub is stopping (it takes no new connection) while nothing is read here.
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            check.tick().await;
            let j = faustian_hub_life::hub_json::read(&root.hub_json());
            if !matches!(j, Ok(Some(ref j)) if j.state != faustian_hub_life::hub_json::HubState::Stopping)
            {
                break;
            }
        }
    })
    .await
    .expect("the hub stops (hub.json says stopping within 10 s)");
    // From here the hub waits at most 2 s for its answer to be written: each failure below says
    // how much of that the read took.
    let stopping = std::time::Instant::now();
    // sleep-ok: negative check: the hub used to end 100 ms after its answer was queued; reading only later shows it waits for the answer to be written
    tokio::time::sleep(Duration::from_millis(200)).await;
    // Read as fast as a client can: the bytes as they come, only the answer's line decoded (the
    // hub waits for its answer a bounded time, which decoding the heap one message at a time in
    // a debug build, on a loaded machine, could outlast).
    let mut answered = None;
    let wanted = format!("\"id\":{}", HEAP + 1);
    // Nothing came after the welcome before the calls were sent: the read starts afresh.
    let mut rest: Vec<u8> = Vec::new();
    let mut read = 0usize;
    let read_all = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let n = r.read(&mut buf).await.unwrap_or(0);
            if n == 0 {
                break;
            }
            rest.extend_from_slice(&buf[..n]);
            read += n;
            let mut from = 0;
            while let Some(end) = rest[from..].iter().position(|&b| b == b'\n') {
                let one = &rest[from..from + end + 1];
                if one.windows(wanted.len()).any(|w| w == wanted.as_bytes()) {
                    let mut d = NdjsonDecoder::new();
                    d.push(one);
                    if let Some(Ok(Msg::Result(res))) = d.next_msg()
                        && res.id == HEAP + 1
                    {
                        answered = Some(res);
                    }
                }
                from += end + 1;
            }
            rest.drain(..from);
            if answered.is_some() {
                break;
            }
        }
    })
    .await;
    let took = stopping.elapsed();
    assert!(
        read_all.is_ok(),
        "read to the end within 20 s: {read} bytes in {took:?} since the hub stopped"
    );
    let answered = answered.unwrap_or_else(|| {
        panic!(
            "the answer to hub.stop came, behind the others: the connection ended after {read} \
             bytes, {took:?} after the hub stopped"
        )
    });
    assert!(answered.ok, "{answered:?}");
    assert_eq!(answered.data, Some(json!({"stopping": true})));
    drop((r, w));
    c.close().await;
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}
