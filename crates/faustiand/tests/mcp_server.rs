//! v2's `test/mcp-server.test.js`, check by check, against v3's hub. The oracle counts that file as
//! not equivalent against the Rust hub (testing/oracle/manifest.json): from its line 60 it builds a
//! fake window (`fakeWindow('One')`, `hello role: 'window'`) whose chats and settings the agent's
//! checks rest on, and v3's hub refuses that window (`bye V3_OWNS`). Against the Rust hub its first
//! fourteen checks run without a window; after them, v2's window code does not read the hub's bye,
//! so each of its `w.remote.call('settings', ...)` waits its own 120 s for an answer
//! (remote/client.js) and the file reaches the oracle's 300 s limit: 13 passed, 6 failed, 23 never
//! run. The agent's chat token is the refused window's chat, which v3 never knew (team_off). So
//! each of its 42 checks is here as one of:
//! - a v3 test that checks the same thing (its file and name, both checked to exist);
//! - "bilerek farklı": v3 does it otherwise on purpose, and how;
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names as its run prints them.

use std::path::Path;

/// Where one v2 check stands in v3.
enum Counterpart {
    /// A test in the repository: its file (from the repository root) and its name.
    Test(&'static str, &'static str),
    /// v3 does it otherwise on purpose ("bilerek farklı"): how.
    Different(&'static str),
    /// Not in v3 yet ("bekliyor"): the work item and what is missing.
    Waiting(&'static str, &'static str),
}
use Counterpart::*;

/// mcp-server's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "initialize answers without the hub ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "the_server_speaks_mcp_as_v2s_does",
        ),
    ),
    (
        2,
        "an agent is shown its tools without the hub ",
        Different(
            "v3 lists v2's 13 agent tools and its own five more (set_chat_flag, create_items, update_items, get_limits, set_limit), so the list is not v2's exactly as this check wants; plan/17 HUB-03's 'Bilerek farklı' paragraph (line 173) (crates/faustiand/tests/mcp_pipe.rs with_faustian_closed_an_agent_lists_v2s_tools_and_each_says_it_is_not_running).",
        ),
    ),
    (
        3,
        "with Faustian closed, every tool answers \"Faustian is not running\" ",
        Test(
            "crates/faustiand/tests/mcp_pipe.rs",
            "with_faustian_closed_an_agent_lists_v2s_tools_and_each_says_it_is_not_running",
        ),
    ),
    (
        4,
        "an older version is spoken when asked ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "the_server_speaks_mcp_as_v2s_does",
        ),
    ),
    (
        5,
        "no outputSchema for a version before structured results ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "no_structured_content_before_2025_06_18",
        ),
    ),
    (
        6,
        "no structuredContent before 2025-06-18 ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "no_structured_content_before_2025_06_18",
        ),
    ),
    (
        7,
        "an unknown version gets the newest ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "the_server_speaks_mcp_as_v2s_does",
        ),
    ),
    (
        8,
        "tools have input and output schemas from the ops table ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "tools_have_an_output_schema_from_2025_06_18",
        ),
    ),
    (
        9,
        "send_message requires chat and text, limits timeoutSeconds ",
        Test(
            "crates/faustiand/src/mcp.rs",
            "the_tools_v2_had_take_v2s_arguments",
        ),
    ),
    (
        10,
        "ping ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "the_server_speaks_mcp_as_v2s_does",
        ),
    ),
    (
        11,
        "an unknown method is an error ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "the_server_speaks_mcp_as_v2s_does",
        ),
    ),
    (
        12,
        "an unknown tool is an error ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "an_unknown_tool_is_a_json_rpc_error",
        ),
    ),
    (
        13,
        "a broken line is a parse error ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "a_broken_line_is_a_parse_error",
        ),
    ),
    (
        14,
        "the tool names match the ops table ",
        Test(
            "crates/faustiand/src/mcp.rs",
            "the_tools_are_v2s_tools_and_each_reaches_the_hub",
        ),
    ),
    (
        15,
        "an agent sees its tools and the browser's, never answer_permission ",
        Different(
            "v3's agent list is v2's with the browser's plus v3's own five (set_chat_flag, create_items, update_items, get_limits, set_limit), so it is not v2's list exactly; plan/17 line 173. crates/faustiand/tests/team.rs v2s_tools_not_here_yet_are_listed_and_say_which_item_brings_them checks every v2 agent and browser tool is listed and answer_permission is not.",
        ),
    ),
    (
        16,
        "with agentsMayCreate on, an agent also sees create_project ",
        Different(
            "v3 has no window settings call: only the proven window turns it on, with reach.set {mayCreateProjects}, and the list also has v3's own five tools (plan/17 line 173). crates/faustiand/tests/agent_projects.rs an_agent_makes_a_project_only_where_and_when_the_user_lets_it checks create_project is listed once it is on.",
        ),
    ),
    (
        17,
        "create_project requires folder and title, and says where an agent may create one ",
        Test(
            "crates/faustiand/src/mcp.rs",
            "the_tools_are_v2s_tools_and_each_reaches_the_hub",
        ),
    ),
    (
        18,
        "with it off, not ",
        Different(
            "v3 turns it off with the proven window's reach.set {mayCreateProjects: false}, not a window settings call, and the list also has v3's own five tools (plan/17 line 173). crates/faustiand/tests/agent_projects.rs an_agent_makes_a_project_only_where_and_when_the_user_lets_it checks create_project is not listed while it is off.",
        ),
    ),
    (
        19,
        "list_accounts: an account's plan and limits, a model's own limit kept apart ",
        Waiting(
            "g19yb1",
            "v3 takes an account's plan from its sign-in file and its use from what its agents report (team_tools.rs a_team_agent_lists_the_accounts_with_their_limits_and_nothing_private); no test gives list_accounts a model's own window with its group and a usage-limited note, as v2's service reader did.",
        ),
    ),
    (
        20,
        "list_accounts: an account not read yet has no limits ",
        Different(
            "v3 leaves usage out, rather than giving [], for an account nothing has reported on yet: its use is unknown and none is guessed (crates/faustiand/tests/limit.rs an_account_says_what_its_agent_last_said_of_its_rate_limit).",
        ),
    ),
    (
        21,
        "list_accounts: never the email, the sign-in or a folder ",
        Test(
            "crates/faustiand/tests/team_tools.rs",
            "a_team_agent_lists_the_accounts_with_their_limits_and_nothing_private",
        ),
    ),
    (
        22,
        "list_chats gives structured content with you and canMessage ",
        Test(
            "crates/faustiand/tests/team_tools.rs",
            "the_team_sees_every_open_chat_and_whom_it_may_reach_but_nothing_written_in_the_others",
        ),
    ),
    (
        23,
        "and the same as text for clients that read text only ",
        Test(
            "crates/faustiand/tests/mcp_protocol.rs",
            "no_structured_content_before_2025_06_18",
        ),
    ),
    (
        24,
        "an agent calling answer_permission anyway is refused ",
        Test(
            "crates/faustiand/src/mcp.rs",
            "an_agent_may_what_v2s_table_lets_it_and_nothing_else",
        ),
    ),
    (
        25,
        "arguments out of range are refused with the reason ",
        Test(
            "crates/faustiand/tests/link_hub.rs",
            "a_team_tools_arguments_are_checked_against_the_table",
        ),
    ),
    (
        26,
        "no token: every tool says to connect the client ",
        Test(
            "crates/faustiand/tests/mcp_clients.rs",
            "an_outside_client_reads_the_chats_with_its_token_as_its_grants_allow",
        ),
    ),
    (
        27,
        "an unknown token: not connected ",
        Test(
            "crates/faustiand/tests/mcp_clients.rs",
            "an_outside_client_reads_the_chats_with_its_token_as_its_grants_allow",
        ),
    ),
    (
        28,
        "an unknown token is shown the default tools ",
        Different(
            "v3's default grants (read, message) list v2's nine tools and four more (set_chat_flag, get_limits, list_mcp_servers, list_chat_mcp_servers; plan/19 line 147 opens the last two to clients with read), so the list is not v2's exactly; crates/faustiand/tests/mcp_clients.rs an_outside_client_reads_the_chats_with_its_token_as_its_grants_allow checks an unknown token gets that default list (READ_AND_MESSAGE).",
        ),
    ),
    (
        29,
        "a client is added and its token given once ",
        Test(
            "crates/faustiand/tests/mcp_clients.rs",
            "the_app_connects_changes_and_removes_an_outside_client",
        ),
    ),
    (
        30,
        "a client with the default grants sees read and message tools ",
        Different(
            "v3's read and message grants list v2's nine tools and four more (set_chat_flag, get_limits, list_mcp_servers, list_chat_mcp_servers; plan/19 line 147), so the list is not v2's exactly; crates/faustiand/tests/mcp_clients.rs the_app_connects_changes_and_removes_an_outside_client checks a new client lists that default list (READ_AND_MESSAGE).",
        ),
    ),
    (
        31,
        "a tool of a grant that is off is refused when called anyway ",
        Test(
            "crates/faustiand/tests/mcp_clients.rs",
            "an_outside_client_reads_the_chats_with_its_token_as_its_grants_allow",
        ),
    ),
    (
        32,
        "the hub keeps only a hash of the token, owner-only ",
        Test(
            "crates/faustiand/tests/mcp_clients.rs",
            "the_app_connects_changes_and_removes_an_outside_client",
        ),
    ),
    (
        33,
        "a grant turned on shows its tools ",
        Test(
            "crates/faustiand/tests/mcp_clients.rs",
            "an_outside_client_answers_a_permission_question_as_its_grants_allow",
        ),
    ),
    (
        34,
        "an outside client never sees create_project, whatever its grants ",
        Test(
            "crates/faustiand/tests/mcp_clients.rs",
            "an_outside_client_with_every_grant_never_makes_a_project",
        ),
    ),
    (
        35,
        "with a chat token and a client token, the server acts as the chat ",
        Test(
            "crates/faustiand/tests/mcp_clients.rs",
            "an_outside_client_reads_the_chats_with_its_token_as_its_grants_allow",
        ),
    ),
    (
        36,
        "...and never offers answer_permission ",
        Test(
            "crates/faustiand/tests/team.rs",
            "v2s_tools_not_here_yet_are_listed_and_say_which_item_brings_them",
        ),
    ),
    (
        37,
        "a closed chat's token is refused ",
        Test(
            "crates/faustiand/tests/team.rs",
            "a_team_chat_sees_the_team_and_no_more_and_its_token_goes_nowhere",
        ),
    ),
    (
        38,
        "~/.faustian/bin/faustian-mcp runs this Node with the server, owner-only ",
        Different(
            "v3 has no Node server: the hub writes <data root>/bin/faustian-mcp (0700) that runs this build's `faustiand mcp --home`, with no ELECTRON_RUN_AS_NODE or server.js; crates/faustiand/tests/mcp_clients.rs an_outside_client_messages_and_starts_through_the_command_the_hub_writes checks it.",
        ),
    ),
    (
        39,
        "the stable command starts the server ",
        Test(
            "crates/faustiand/tests/mcp_clients.rs",
            "an_outside_client_messages_and_starts_through_the_command_the_hub_writes",
        ),
    ),
    (
        40,
        "no token in the hub log ",
        Test(
            "crates/faustiand/tests/team.rs",
            "a_team_chat_sees_the_team_and_no_more_and_its_token_goes_nowhere",
        ),
    ),
    (
        41,
        "no token in the window log ",
        Different(
            "v3 has no window process and so no window log; tokens are kept out of the hub's log and every file of the data root instead (crates/faustiand/tests/team.rs a_team_chat_sees_the_team_and_no_more_and_its_token_goes_nowhere, crates/faustiand/tests/mcp_clients.rs the_app_connects_changes_and_removes_an_outside_client).",
        ),
    ),
    (
        42,
        "no token on any server's error output ",
        Waiting(
            "g19yb1",
            "no v3 test reads what `faustiand mcp` writes to its error output to show no chat or client token is in it.",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_mcp_server_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=42).collect::<Vec<_>>());
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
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
            Different(why) => assert!(!why.trim().is_empty(), "check {n}: no reason"),
            Waiting(item, what) => assert!(
                item.len() == 6 && !what.trim().is_empty(),
                "check {n}: no work item or nothing said"
            ),
        }
    }
}
