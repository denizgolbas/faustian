//! v2's `test/mcp-agents.test.js`, check by check, against v3's hub. The oracle counts that file
//! as not equivalent against the Rust hub (testing/oracle/manifest.json): its chats are v2's
//! fake window's (v2's window protocol, which v3's hub refuses: `bye V3_OWNS`), and much of what
//! it checks is that window's own state (the hop counter, Talks With links, its questions and
//! log), which v3 keeps in the hub. The 2mwct1 trial drove the hub in the window's place and the
//! file still stopped at the first such check. So each of its 81 checks is here as one of:
//! - a v3 test that checks the same thing (its file and name, both checked to exist);
//! - "bilerek farklı": v3 does it otherwise on purpose, and how;
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! v3's words for `send_message`'s result differ from v2's: `answered` and `answer` (v2
//! `replied`, `reply`), `waiting` (v2 `pending`), `sent` or `queued` (v2 `delivered`, `queued`).
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names.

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

const TEAM: &str = "crates/faustiand/tests/team.rs";
const TEAM_MESSAGES: &str = "crates/faustiand/tests/team_messages.rs";
const TEAM_TOOLS: &str = "crates/faustiand/tests/team_tools.rs";
const TEAM_START: &str = "crates/faustiand/tests/team_start.rs";
const REACH: &str = "crates/faustiand/tests/reach.rs";
const REACH_CARD: &str = "crates/faustiand/tests/reach_card.rs";
const MCP_CLIENTS: &str = "crates/faustiand/tests/mcp_clients.rs";
const LINK_HUB: &str = "crates/faustiand/tests/link_hub.rs";
/// Sent, labelled, answered (in the call or as a message), refused with why, a circle.
const GOES: &str = "a_team_message_goes_its_way_and_its_answer_comes_back";
/// The chain of agents' messages and its limit.
const CHAIN: &str = "a_chain_of_agents_messages_stops_at_the_most_allowed";
/// Waiting later, only the sender waits, another agent stops a turn.
const WAITS: &str = "an_agent_waits_for_an_answer_later_and_another_stops_the_turn_before_it";
/// Not answered in its time: `waiting`, then `wait_reply`.
const LATE: &str = "a_message_not_answered_in_its_time_is_waiting_and_wait_reply_brings_the_answer";
/// Its chat closed while a call waits; no message text in a log.
const CLOSES: &str = "a_message_waited_for_ends_when_its_chat_closes_and_no_log_has_its_text";

/// mcp-agents' checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "send_message with wait returns the reply in the same call",
        Test(TEAM_MESSAGES, GOES),
    ),
    (
        2,
        "the message shows in the target with the sender label",
        Test(TEAM_MESSAGES, GOES),
    ),
    (
        3,
        "the hop counter goes with the message",
        Test(TEAM_MESSAGES, CHAIN),
    ),
    (
        4,
        "a reply waited for is not sent to the sender's chat as well",
        Test(TEAM_MESSAGES, GOES),
    ),
    (
        5,
        "the same across two windows",
        Different(
            "v3 has no windows: the hub keeps every chat of the computer, so a chat \"in another window\" is reached as any other (check 1)",
        ),
    ),
    (
        6,
        "the label in the other window",
        Different(
            "v3 has no windows: the hub keeps every chat of the computer, so a chat \"in another window\" is reached as any other (check 1)",
        ),
    ),
    (
        7,
        "a reply not ready in time: pending with a messageId",
        Test(TEAM_MESSAGES, LATE),
    ),
    (8, "wait_reply brings the reply", Test(TEAM_MESSAGES, LATE)),
    (
        9,
        "a reply stays for a later wait_reply",
        Different(
            "v3 gives an answer once: a later wait_reply for it is refused `team_unknown_message` (team_tools an_agent_waits_for_an_answer_later_and_another_stops_the_turn_before_it)",
        ),
    ),
    (
        10,
        "another chat cannot wait for someone else's message",
        Test(TEAM_TOOLS, WAITS),
    ),
    (
        11,
        "without wait: accepted at once",
        Test(TEAM_MESSAGES, GOES),
    ),
    (
        12,
        "without wait, the reply arrives in the sender's chat, labelled",
        Test(TEAM_MESSAGES, GOES),
    ),
    (
        13,
        "...with the question and the reply",
        Different(
            "v3's answer message names who answers and carries the answer (\"[The answer from <name> (<chat>) to your message.]\"), not the question again (team_messages a_team_message_goes_its_way_and_its_answer_comes_back)",
        ),
    ),
    (
        14,
        "stop ends the turn and gives the state after it",
        Test(TEAM_TOOLS, WAITS),
    ),
    (
        15,
        "a stopped turn still answers the waiting message",
        Test(TEAM_TOOLS, WAITS),
    ),
    (
        16,
        "the counter is shared: 3 more messages after 5 relays, then the user is asked; no answer refuses",
        Different(
            "v2 asked the user at the chain's limit and went on at Allow; v3 asks nobody: the chain stops (`team_hops`), both chats say so, and the user's next message starts a new chain (team_messages a_chain_of_agents_messages_stops_at_the_most_allowed)",
        ),
    ),
    (
        17,
        "...asked in the window, by name and count",
        Different(
            "v2 asked the user at the chain's limit and went on at Allow; v3 asks nobody: the chain stops (`team_hops`), both chats say so, and the user's next message starts a new chain (team_messages a_chain_of_agents_messages_stops_at_the_most_allowed)",
        ),
    ),
    (18, "the chat says why", Test(TEAM_MESSAGES, CHAIN)),
    (
        19,
        "Allow lets it go on, and the count starts again",
        Different(
            "v2 asked the user at the chain's limit and went on at Allow; v3 asks nobody: the chain stops (`team_hops`), both chats say so, and the user's next message starts a new chain (team_messages a_chain_of_agents_messages_stops_at_the_most_allowed)",
        ),
    ),
    (
        20,
        "...asked again at the next 8, and refused without an answer",
        Different(
            "v2 asked the user at the chain's limit and went on at Allow; v3 asks nobody: the chain stops (`team_hops`), both chats say so, and the user's next message starts a new chain (team_messages a_chain_of_agents_messages_stops_at_the_most_allowed)",
        ),
    ),
    (
        21,
        "writing to the chat lets it go on",
        Test(TEAM_MESSAGES, CHAIN),
    ),
    (
        22,
        "two agents messaging each other stop",
        Test(TEAM_MESSAGES, CHAIN),
    ),
    (
        23,
        "...and a chat says it stopped after 8",
        Test(TEAM_MESSAGES, CHAIN),
    ),
    (
        24,
        "writing to one lets them go on",
        Test(TEAM_MESSAGES, CHAIN),
    ),
    (
        25,
        "B asking A with wait while A waits for B is refused at once",
        Test(TEAM_MESSAGES, GOES),
    ),
    (
        26,
        "...and A still gets B's answer",
        Test(TEAM_MESSAGES, GOES),
    ),
    (
        27,
        "past 4 messages waiting for a reply the user is asked; no answer refuses",
        Different(
            "v2 asked the user past its limit and went on at Allow; v3 asks nobody and refuses one more, `team_pending` (team_messages a_chat_has_at_most_so_many_messages_waiting_for_their_answers). Its limit is 5 (`limits::PENDING`); v2's and plan/18's `agents.waitingReplies` is 4",
        ),
    ),
    (
        28,
        "Allow lets a fifth go",
        Different(
            "v2 asked the user past its limit and went on at Allow; v3 asks nobody and refuses one more, `team_pending` (team_messages a_chat_has_at_most_so_many_messages_waiting_for_their_answers). Its limit is 5 (`limits::PENDING`); v2's and plan/18's `agents.waitingReplies` is 4",
        ),
    ),
    (
        29,
        "list_chats says whom an agent may message",
        Test(
            TEAM_TOOLS,
            "the_team_sees_every_open_chat_and_whom_it_may_reach_but_nothing_written_in_the_others",
        ),
    ),
    (
        30,
        "an agent reaching an unlinked chat asks in that chat's window",
        Test(
            REACH_CARD,
            "the_user_is_asked_and_only_the_app_answers_for_an_hour_never_or_for_good",
        ),
    ),
    (
        31,
        "Deny refuses the call",
        Test(
            REACH_CARD,
            "the_user_is_asked_and_only_the_app_answers_for_an_hour_never_or_for_good",
        ),
    ),
    (
        32,
        "Allow lets it through",
        Test(
            REACH_CARD,
            "the_user_is_asked_and_only_the_app_answers_for_an_hour_never_or_for_good",
        ),
    ),
    (
        33,
        "once allowed, it is not asked again",
        Test(
            REACH_CARD,
            "the_user_is_asked_and_only_the_app_answers_for_an_hour_never_or_for_good",
        ),
    ),
    (
        34,
        "Allow in the same window links them",
        Test(
            REACH_CARD,
            "the_user_sees_the_pairs_allowed_for_good_and_only_the_app_takes_one_away",
        ),
    ),
    (
        35,
        "reach \"linked\": refused without asking",
        Test(
            REACH,
            "an_agent_may_reach_a_chat_outside_its_work_as_the_users_setting_says",
        ),
    ),
    (
        36,
        "...and list_chats says so",
        Test(
            REACH,
            "an_agent_may_reach_a_chat_outside_its_work_as_the_users_setting_says",
        ),
    ),
    (
        37,
        "an agent cannot message its own chat",
        Test(TEAM_MESSAGES, GOES),
    ),
    (
        38,
        "start_agent opens a chat in the caller's folder and returns its first reply",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_in_its_folder_and_no_further",
        ),
    ),
    (
        39,
        "...with a notice of who started it and with which account",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_in_its_folder_and_no_further",
        ),
    ),
    (
        40,
        "...the first message labelled",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_in_its_folder_and_no_further",
        ),
    ),
    (
        41,
        "...and the two are linked both ways",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_in_its_folder_and_no_further",
        ),
    ),
    (
        42,
        "not anywhere on disk",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_in_its_folder_and_no_further",
        ),
    ),
    (
        43,
        "in a known project",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_in_its_folder_and_no_further",
        ),
    ),
    (
        44,
        "at a fourth start the user is asked; no answer refuses",
        Different(
            "v2 asked the user at a chat's fourth start and went on at Allow; v3 asks nobody and refuses it, `team_children` (at most 3 open chats a chat started: team_start a_team_agent_starts_agents_in_its_folder_and_no_further)",
        ),
    ),
    (
        45,
        "Allow starts the fourth",
        Different(
            "v2 asked the user at a chat's fourth start and went on at Allow; v3 asks nobody and refuses it, `team_children` (at most 3 open chats a chat started: team_start a_team_agent_starts_agents_in_its_folder_and_no_further)",
        ),
    ),
    (
        46,
        "an agent started by an agent asks the user before it starts one; no answer refuses",
        Different(
            "v3 lets a chain of starts go 2 deep with no question; past it, plan/18's agents.nestedStart \"ask\" (the default) asks the user in the starting chat, once for the chat, and Deny or no answer refuses team_depth (team_start an_agent_past_the_deepest_chain_is_let_on_by_the_users_card)",
        ),
    ),
    (
        47,
        "...and Allow lets it",
        Test(
            TEAM_START,
            "an_agent_past_the_deepest_chain_is_let_on_by_the_users_card",
        ),
    ),
    (
        48,
        "the question goes to the hub for the phones, with the buttons' words",
        Waiting("1kbrgt", "the phones: v3 has no phone yet"),
    ),
    (
        49,
        "Allow from a phone lets the agent go on with nobody at the computer",
        Waiting("1kbrgt", "the phones: v3 has no phone yet"),
    ),
    (
        50,
        "...and the question is then taken off the phones",
        Waiting("1kbrgt", "the phones: v3 has no phone yet"),
    ),
    (
        51,
        "the test's agent runs on the Work account",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_only_with_accounts_of_its_own_group",
        ),
    ),
    (
        52,
        "list_accounts says each account's group",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_only_with_accounts_of_its_own_group",
        ),
    ),
    (
        53,
        "an account of another group: the start is refused, naming both groups and what it may use",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_only_with_accounts_of_its_own_group",
        ),
    ),
    (
        54,
        "...and nobody is asked: it is the user's rule, not an amount",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_only_with_accounts_of_its_own_group",
        ),
    ),
    (
        55,
        "an account of its ownGroup group starts",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_only_with_accounts_of_its_own_group",
        ),
    ),
    (
        56,
        "agents of different groups still message each other",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_only_with_accounts_of_its_own_group",
        ),
    ),
    (
        57,
        "a group's name is compared without case or outer spaces",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_only_with_accounts_of_its_own_group",
        ),
    ),
    (
        58,
        "accounts with no group are a group of their own",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_only_with_accounts_of_its_own_group",
        ),
    ),
    (
        59,
        "with no groups set, any account starts, as before",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_only_with_accounts_of_its_own_group",
        ),
    ),
    (
        60,
        "faustian.mcp.agentsMayStart off",
        Test(
            TEAM_START,
            "no_agent_starts_an_agent_while_the_user_has_it_off",
        ),
    ),
    (
        61,
        "the hub refuses permission.answer sent by hand with a chat token",
        Test(
            "crates/faustiand/tests/agent_tree.rs",
            "every_op_of_the_table_from_an_agents_process_meets_the_gate",
        ),
    ),
    (
        62,
        "...and the question is still open",
        Test(
            "crates/faustiand/tests/agent_tree.rs",
            "every_op_of_the_table_from_an_agents_process_meets_the_gate",
        ),
    ),
    (
        63,
        "an outside client without the permissions grant is not offered answer_permission",
        Test(
            MCP_CLIENTS,
            "an_outside_client_answers_a_permission_question_as_its_grants_allow",
        ),
    ),
    (
        64,
        "...and is refused when it calls it anyway",
        Test(
            MCP_CLIENTS,
            "an_outside_client_answers_a_permission_question_as_its_grants_allow",
        ),
    ),
    (
        65,
        "the client reads the open question",
        Test(
            MCP_CLIENTS,
            "an_outside_client_answers_a_permission_question_as_its_grants_allow",
        ),
    ),
    (
        66,
        "\"allow always\" is never offered to a client",
        Test(
            MCP_CLIENTS,
            "an_outside_client_answers_a_permission_question_as_its_grants_allow",
        ),
    ),
    (
        67,
        "a client with the permissions grant allows once",
        Test(
            MCP_CLIENTS,
            "an_outside_client_answers_a_permission_question_as_its_grants_allow",
        ),
    ),
    (
        68,
        "a client's message is labelled with the name given in Faustian",
        Test(
            MCP_CLIENTS,
            "an_outside_client_messages_starts_stops_marks_and_sets_as_its_grants_allow",
        ),
    ),
    (
        69,
        "a client cannot message a chat in automatic approval without autoChats",
        Test(
            MCP_CLIENTS,
            "an_outside_client_messages_starts_stops_marks_and_sets_as_its_grants_allow",
        ),
    ),
    (
        70,
        "...nor one in an automatic mode",
        Test(
            MCP_CLIENTS,
            "an_outside_client_messages_starts_stops_marks_and_sets_as_its_grants_allow",
        ),
    ),
    (
        71,
        "with autoChats it may",
        Test(
            MCP_CLIENTS,
            "an_outside_client_messages_starts_stops_marks_and_sets_as_its_grants_allow",
        ),
    ),
    (
        72,
        "start_agent needs the start grant",
        Test(
            MCP_CLIENTS,
            "an_outside_client_messages_starts_stops_marks_and_sets_as_its_grants_allow",
        ),
    ),
    (
        73,
        "the client list shows it online, without the token or its hash",
        Test(
            MCP_CLIENTS,
            "the_app_connects_changes_and_removes_an_outside_client",
        ),
    ),
    (
        74,
        "a call on its way when its client is removed: \"not connected\"",
        Test(
            MCP_CLIENTS,
            "a_hub_connection_with_a_client_token_is_that_client_and_nothing_more",
        ),
    ),
    (
        75,
        "removing a client cuts it off within a second",
        Test(
            MCP_CLIENTS,
            "the_app_connects_changes_and_removes_an_outside_client",
        ),
    ),
    (
        76,
        "a chat closed while a message waits: the caller is told",
        Test(TEAM_MESSAGES, CLOSES),
    ),
    (
        77,
        "a message a chat could not take after all (a failed wake): the caller is told why, not left waiting",
        Test(
            TEAM_MESSAGES,
            "a_waiting_message_to_a_chat_that_cannot_start_is_answered_at_once",
        ),
    ),
    (
        78,
        "the window log records calls",
        Different(
            "v3 has no window log: the hub's log says each team call (` team.call ` lines, read by team_tools waits_of)",
        ),
    ),
    (
        79,
        "the hub log records clients connecting and refusals",
        Test(
            LINK_HUB,
            "the_hubs_log_says_each_client_that_connects_and_nothing_private",
        ),
    ),
    (
        80,
        "no message text in any log",
        Test(TEAM_MESSAGES, CLOSES),
    ),
    (
        81,
        "no token in any log",
        Test(
            TEAM,
            "a_team_chat_sees_the_team_and_no_more_and_its_token_goes_nowhere",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_mcp_agents_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=81).collect::<Vec<_>>());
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
