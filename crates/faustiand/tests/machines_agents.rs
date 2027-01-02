//! v2's `test/machines-agents.test.js`, check by check, against v3's hub. The oracle counts that
//! file as not equivalent against the Rust hub (testing/oracle/manifest.json): it pairs two
//! computers through v2's real windows (the extension's `machines` module over v2's window
//! protocol, which v3's hub refuses: `bye V3_OWNS`), and every check runs across that pair. Against
//! the Rust hub the file stops there, so most of its checks never run. So each of its 60 checks is
//! here as one of:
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

/// machines-agents's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "two computers paired through the real windows",
        Waiting(
            "53q4cd",
            "faustiand serves no machine.accept or machine.add (they are only in schema/ops.json), so two v3 hubs cannot pair.",
        ),
    ),
    (
        2,
        "the windows hold the list of computers",
        Waiting(
            "2fv6gv",
            "faustiand has no machines.list; list_machines waits in crates/faustiand/src/mcp.rs.",
        ),
    ),
    (
        3,
        "list_chats gives the other computer's chats, with the computer and canMessage",
        Waiting(
            "2fv6gv",
            "team list_chats gives only this hub's chats, with no machine field; the one-computer half is team_tools.rs the_team_sees_every_open_chat_and_whom_it_may_reach_but_nothing_written_in_the_others.",
        ),
    ),
    (
        4,
        "list_machines",
        Waiting(
            "2fv6gv",
            "faustiand mcp has no list_machines tool (it waits in crates/faustiand/src/mcp.rs).",
        ),
    ),
    (
        5,
        "a new link lets no agent across, on either side",
        Waiting(
            "2fv6gv",
            "the hub keeps no grants per link, so there is no agents flag that starts off.",
        ),
    ),
    (
        6,
        "while off, the desktop refuses an agent's message, saying where to turn it on, and asks nobody",
        Waiting(
            "2fv6gv",
            "there are no grants per link: nothing refuses another computer's agent with the Computer Access and What It May Do Here words.",
        ),
    ),
    (
        7,
        "while off, the desktop refuses an agent's start too, with the same reason",
        Waiting(
            "2fv6gv",
            "there is no start_agent with a machine argument and no agents grant to refuse it with.",
        ),
    ),
    (
        8,
        "...while the user's own messages still go (the level is Start)",
        Waiting(
            "2fv6gv",
            "there is no way for a user's chat.send to another computer's chat, and no start level.",
        ),
    ),
    (
        9,
        "turned on for this link on the desktop, apart from the level",
        Waiting(
            "2fv6gv",
            "faustiand serves no machine.setGrants with agents apart from the level.",
        ),
    ),
    (
        10,
        "an agent asks an agent on the other computer and gets the answer in the same call",
        Waiting(
            "2fv6gv",
            "team send_message reaches only this hub's chats (one computer: team_messages.rs a_team_message_goes_its_way_and_its_answer_comes_back).",
        ),
    ),
    (
        11,
        "the desktop asked its user first (reach \"ask\")",
        Waiting(
            "2fv6gv",
            "no reach question is asked for another computer's agent, and there is no machines.agentReach setting (one computer: reach_card.rs the_user_is_asked_and_only_the_app_answers_for_an_hour_never_or_for_good).",
        ),
    ),
    (
        12,
        "the label names the sender's computer",
        Waiting(
            "2fv6gv",
            "no message comes from another computer, so no label names one.",
        ),
    ),
    (
        13,
        "the hop counter crossed with the message",
        Waiting(
            "2fv6gv",
            "the chain's count is kept in one hub only (team_hops): nothing carries it to another hub.",
        ),
    ),
    (
        14,
        "once allowed, not asked again",
        Waiting(
            "2fv6gv",
            "there is no reach question across computers, so no allow of one is kept.",
        ),
    ),
    (
        15,
        "two agents on two computers stop: one counter for both",
        Waiting(
            "2fv6gv",
            "there is no chain count shared by two hubs (one hub's stop: team_messages.rs a_chain_of_agents_messages_stops_at_the_most_allowed).",
        ),
    ),
    (
        16,
        "...after each window asked its user",
        Different(
            "v3 asks nobody at the chain's limit: the chain stops (team_hops), both chats say so, and the user's next message starts a new one (team_messages.rs a_chain_of_agents_messages_stops_at_the_most_allowed).",
        ),
    ),
    (
        17,
        "...and a chat says it stopped after 8",
        Waiting(
            "2fv6gv",
            "the stop notice is tested for chats of one hub only; no chain runs across computers.",
        ),
    ),
    (
        18,
        "writing to either chat lets them go on",
        Waiting(
            "2fv6gv",
            "a user's message starts a new chain on one hub only; there is no chain across computers to start again.",
        ),
    ),
    (
        19,
        "A waiting for B while B, in that turn, asks A with wait is refused at once",
        Waiting(
            "2fv6gv",
            "the circle refusal is tested on one hub only (team_messages.rs a_team_message_goes_its_way_and_its_answer_comes_back); no wait spans two hubs.",
        ),
    ),
    (
        20,
        "...and A still gets B's answer",
        Waiting(
            "2fv6gv",
            "the answer after a refused circle is tested within one hub only.",
        ),
    ),
    (
        21,
        "an agent cannot answer a card on the other computer",
        Test(
            "crates/faustiand/tests/agent_tree.rs",
            "every_op_of_the_table_from_an_agents_process_meets_the_gate",
        ),
    ),
    (
        22,
        "an agent cannot turn on automatic approval there",
        Test(
            "crates/faustiand/tests/agent_tree.rs",
            "every_op_of_the_table_from_an_agents_process_meets_the_gate",
        ),
    ),
    (
        23,
        "...nor from the desktop toward the laptop",
        Test(
            "crates/faustiand/tests/agent_tree.rs",
            "every_op_of_the_table_from_an_agents_process_meets_the_gate",
        ),
    ),
    (
        24,
        "\"allow always\" from another computer is refused by the target's window",
        Waiting(
            "2fv6gv",
            "no permission.answer comes from another computer; the hub refuses allow_always from every caller, but no test sends one through a link.",
        ),
    ),
    (
        25,
        "\"allow once\" from the laptop's tab answers the card on the desktop",
        Waiting(
            "2fv6gv",
            "there is no permission.answer from another computer; an allow is the proven window's only today, so the rule for a linked computer's allow once is missing.",
        ),
    ),
    (
        26,
        "...with the laptop's name in the desktop window's log",
        Waiting(
            "2fv6gv",
            "there are no actions of another computer, so no log line names one.",
        ),
    ),
    (
        27,
        "an agent starts on the desktop with its account in its project, and the first reply comes back",
        Waiting(
            "2fv6gv",
            "start_agent has no machine argument and there is no starting there (one computer: team_start.rs a_team_agent_starts_agents_in_its_folder_and_no_further).",
        ),
    ),
    (
        28,
        "...with a notice of who started it, from where, and with which account",
        Waiting(
            "2fv6gv",
            "no start comes from another computer, so no notice names where it came from.",
        ),
    ),
    (
        29,
        "...its turns are counted with the laptop's name (the token log's by)",
        Waiting("2fv6gv", "no turn is marked with another computer's name."),
    ),
    (
        30,
        "start_agent with a model on the other computer: set there, said back, no warning",
        Waiting(
            "2fv6gv",
            "there is no start on another computer to carry model, effort and mode there and say them back.",
        ),
    ),
    (
        31,
        "...on an older Faustian there: started, with a warning that the model was not applied",
        Waiting(
            "2fv6gv",
            "there is no start on another computer, so no warning when its older Faustian did not take the model.",
        ),
    ),
    (
        32,
        "an account of another group on the other computer: refused",
        Waiting(
            "2fv6gv",
            "the account group rule is tested on one hub only (team_start.rs a_team_agent_starts_agents_only_with_accounts_of_its_own_group); nothing compares groups across computers.",
        ),
    ),
    (
        33,
        "...and of the same group: started",
        Waiting(
            "2fv6gv",
            "a same-group start on another computer is not possible yet.",
        ),
    ),
    (
        34,
        "an agent may start agents there only in a known project",
        Waiting(
            "2fv6gv",
            "the known-project rule is tested for one hub (team_start.rs a_team_agent_starts_agents_in_its_folder_and_no_further); there is none for another computer's agent.",
        ),
    ),
    (
        35,
        "an account the desktop does not have is refused",
        Waiting(
            "2fv6gv",
            "there is no start on another computer, so there is no 'no account named X there' refusal.",
        ),
    ),
    (
        36,
        "an agent started by another computer's agent starts none",
        Waiting(
            "2fv6gv",
            "no chat is marked as started by another computer's agent.",
        ),
    ),
    (
        37,
        "started without waiting, the reply comes to the starting chat with the computer in its label",
        Waiting(
            "2fv6gv",
            "there is no start on another computer without wait whose answer comes back labelled with the computer.",
        ),
    ),
    (
        38,
        "New Agent on the desktop with \"Report back here\": the reply comes to the laptop's chat",
        Waiting(
            "2fv6gv",
            "agent.start has no reportTo, and there is no New Agent on another computer.",
        ),
    ),
    (
        39,
        "with Steer, the other computer gives no accounts and no usage",
        Waiting(
            "2fv6gv",
            "there are no levels per link, so nothing shows accounts only with the start level.",
        ),
    ),
    (
        40,
        "accounts of the desktop: label, tool, usage left; never a folder",
        Waiting(
            "2fv6gv",
            "accounts.list goes to no other computer: no test checks that label, tool and use cross and the folder never does.",
        ),
    ),
    (
        41,
        "file.read gives a text file of the chat's folder",
        Waiting(
            "2fv6gv",
            "faustiand has no file.read (it is only in schema/ops.json).",
        ),
    ),
    (
        42,
        ".env is refused",
        Waiting(
            "2fv6gv",
            "there is no file.read and no deny list (machines.denyFiles).",
        ),
    ),
    (
        43,
        "~/.ssh/id_ed25519 is refused even when the chat named it",
        Waiting(
            "2fv6gv",
            "there is no file.read and no deny list for keys such as ~/.ssh/id_ed25519, even when the chat named them.",
        ),
    ),
    (
        44,
        "a file outside the chat's folder is refused",
        Waiting(
            "2fv6gv",
            "there is no file.read, so nothing keeps a read to the chat's folder.",
        ),
    ),
    (
        45,
        "a file over 2 MB is refused",
        Waiting(
            "2fv6gv",
            "there is no file.read; machines.fileMax is a limit registry row read by nothing.",
        ),
    ),
    (
        46,
        "file.list lists the chat's folder without secrets",
        Waiting(
            "2fv6gv",
            "faustiand has no file.list and no filter of secrets.",
        ),
    ),
    (
        47,
        "agents read other computers' chats, not their files (no file tool)",
        Waiting(
            "2fv6gv",
            "read_chat cannot reach another computer's chat (that no file tool exists is held by crates/faustiand/src/mcp.rs an_agent_may_what_v2s_table_lets_it_and_nothing_else).",
        ),
    ),
    (
        48,
        "file.read by an agent is refused",
        Test(
            "crates/faustiand/tests/agent_tree.rs",
            "every_op_of_the_table_from_an_agents_process_meets_the_gate",
        ),
    ),
    (
        49,
        "the desktop logs each file read with its path and size",
        Waiting(
            "2fv6gv",
            "there is no file.read, so no log line gives a file read with its path and size.",
        ),
    ),
    (
        50,
        "no log on either side has an account's folder, a key, .env content or a message",
        Waiting(
            "2fv6gv",
            "there are no computer links to log (one hub's logs: link_hub.rs the_hubs_log_says_each_client_that_connects_and_nothing_private).",
        ),
    ),
    (
        51,
        "the desktop is offline for the laptop",
        Waiting(
            "53q4cd",
            "there is no link between hubs, so no online or offline state; machine.access is not served.",
        ),
    ),
    (
        52,
        "a message to an offline computer waits in the outbox",
        Waiting(
            "2fv6gv",
            "there is no outbox for another computer's chats; machines.outboxHours is a limit registry row read by nothing.",
        ),
    ),
    (
        53,
        "a permission answer typed then is refused: the desktop is offline",
        Waiting(
            "53q4cd",
            "no call goes to another computer, so there is no offline refusal of permission.answer.",
        ),
    ),
    (
        54,
        "typing in the tab while away is kept; stopping is refused",
        Waiting(
            "2fv6gv",
            "there is no outbox for typing into an offline computer's chat, and no offline refusal of chat.stop.",
        ),
    ),
    (
        55,
        "the outbox is listed for the tab",
        Waiting("2fv6gv", "there is no outbox to list."),
    ),
    (
        56,
        "a waiting message can be withdrawn",
        Waiting(
            "2fv6gv",
            "there is no outbox and no op to take a message back from it.",
        ),
    ),
    (
        57,
        "back again: each waiting message is delivered once",
        Waiting(
            "2fv6gv",
            "there is no outbox delivery after the computer is back, so nothing checks it goes once.",
        ),
    ),
    (
        58,
        "a message sent twice with the same id is delivered once",
        Waiting(
            "2fv6gv",
            "chat.send has no message id to send again by and no duplicate status.",
        ),
    ),
    (
        59,
        "an outbox message older than outboxHours is dropped, with a notice",
        Waiting("2fv6gv", "nothing drops old outbox messages or says so."),
    ),
    (
        60,
        "a remote chat's tab gets its snapshot through the window part",
        Waiting(
            "53q4cd",
            "no chat.subscribe goes to another computer's chat.",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_machines_agents_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=60).collect::<Vec<_>>());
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
