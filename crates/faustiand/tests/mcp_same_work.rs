//! v2's `test/mcp-same-work.test.js`, check by check, against v3's hub. The oracle counts that
//! file as not equivalent against the Rust hub (testing/oracle/manifest.json): its chats are v2's
//! fake window's (v2's window protocol, which v3's hub refuses: `bye V3_OWNS`), and it reads the
//! window's own settings and questions (`agentLink.settings()`, its questions, its notes). So
//! each of its 60 checks is here as one of:
//! - a v3 test that checks the same thing (its file and name, both checked to exist);
//! - "bilerek farklı": v3 does it otherwise on purpose, and how;
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! v2's "same work" is v3's too (crates/faustiand/src/reach.rs): the team, a chain of starts, one
//! folder inside the other (never the home or a disk's root), or items of one work-item project.
//! What v2 freed the same work from (its caps) and the guards it set there instead are plan/18's
//! rows the hub reads (`mcp.sameWorkFree`, `agents.sameWorkHourly`, `agents.sameWorkStarts`).
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names (`${…}` as v2 wrote
//! them: the numbers come from v2's window code).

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

const TEAM_TOOLS: &str = "crates/faustiand/tests/team_tools.rs";
const TEAM_MESSAGES: &str = "crates/faustiand/tests/team_messages.rs";
const PROJECTS: &str = "crates/faustiand/tests/projects.rs";
/// The limit registry's rows the hub applies, each its registry row (defaults included).
const LIMITS_SRC: &str = "crates/faustiand/src/limits.rs";
const ROWS: &str = "every_row_the_hub_applies_is_the_registrys_row";
/// On the same work: no chain, rate or waiting cap, only the hourly guard; off, asked again.
const FREE: &str = "agents_on_the_same_work_pass_the_caps_but_the_hourly_loop_guard";
/// Another work's messages: the chain's limit holds.
const CHAIN: &str = "a_chain_of_agents_messages_stops_at_the_most_allowed";
/// Starts on the starter's work: held past `agents.sameWorkStarts` until the user writes.
const STARTS: &str = "starts_on_the_starters_work_are_held_past_the_hourly_guard";
const STARTS_NEAR: &str = "a_team_agent_starts_agents_in_its_folder_and_no_further";
/// Chats bound to items of one project: one work.
const PROJECT: &str = "chats_on_items_of_one_project_are_on_the_same_work";
/// A chat in the home: not on the work of every chat under it.
const HOME: &str = "a_chat_in_the_home_folder_is_not_on_the_work_of_every_chat_under_it";
/// v2's notes ("held", with a button) have no v3 surface yet (plan/18 §6).
const NO_NOTE: &str = "v3 refuses the call with its code and v2's words (team_same_work_hourly, team_same_work_starts) and says nothing in the chat or a note; v2's note and its button have no v3 surface yet (plan/18 §6 Bilerek farklı)";
/// v3 counts a chat's starts, not a work's.
const PER_CHAT: &str = "v3 counts agents.sameWorkStarts for each starting chat (until the user writes to it), not for the whole work across its chats; children (3 open), the chain (2 deep) and busy still hold (plan/18 §6 Bilerek farklı)";
const TEAM_START: &str = "crates/faustiand/tests/team_start.rs";
const REACH: &str = "crates/faustiand/tests/reach.rs";
const REACH_CARD: &str = "crates/faustiand/tests/reach_card.rs";
/// The same-work rules' own tests.
const REACH_SRC: &str = "crates/faustiand/src/reach.rs";
const SEE: &str =
    "the_team_sees_every_open_chat_and_whom_it_may_reach_but_nothing_written_in_the_others";
/// Same folder, not the team: message, wait and stop with no question.
const NEAR: &str = "chats_of_one_folder_message_wait_for_and_stop_each_other_without_a_question";
const WHY: &str = "chats_on_the_same_work_say_why_in_v2s_order";
const ASKED: &str = "the_user_is_asked_and_only_the_app_answers_for_an_hour_never_or_for_good";
const GOOD: &str = "the_user_sees_the_pairs_allowed_for_good_and_only_the_app_takes_one_away";
const OUT: &str = "an_agent_may_reach_a_chat_outside_its_work_as_the_users_setting_says";

/// mcp-same-work's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "the setting is on by default and goes to the hub",
        Test(TEAM_MESSAGES, FREE),
    ),
    (
        2,
        "list_chats: a chat in a folder inside one's own may be messaged, marked as the same work",
        Test(TEAM_TOOLS, SEE),
    ),
    (
        3,
        "read_chat of an unlinked chat in the same folder: no question",
        Test(TEAM_TOOLS, SEE),
    ),
    (
        4,
        "send_message with wait: the reply, no question",
        Test(REACH, NEAR),
    ),
    (
        5,
        "...and the two are not linked behind the user's back",
        Different(
            "v3 keeps no links: whether two chats are on the same work is worked out at each call (crates/faustiand/src/reach.rs same_work), never saved",
        ),
    ),
    (6, "wait_reply: no question", Test(REACH, NEAR)),
    (7, "stop: no question", Test(REACH, NEAR)),
    (
        8,
        "no cap: past the hop counter, the hourly cap and 4 waiting, every message goes without a question",
        Test(TEAM_MESSAGES, FREE),
    ),
    (
        9,
        "...and the hop counter is left for agents of other work",
        Test(TEAM_MESSAGES, CHAIN),
    ),
    (
        10,
        "start_agent in its own folder past 3 starts: no question",
        Different(
            "on its own work v3 counts a chat's starts against agents.sameWorkStarts (20 an hour), not the 3 of other work; but a chat has at most 3 open chats it started (team_children) and a chain is 2 deep, on its own work too (plan/18 §6 Bilerek farklı; team_start starts_on_the_starters_work_are_held_past_the_hourly_guard)",
        ),
    ),
    (
        11,
        "an agent started by an agent starts one in its folder without the question",
        Test(TEAM_START, STARTS_NEAR),
    ),
    (
        12,
        "a start in another folder (a known project) is still asked, once",
        Different(
            "v3 asks nobody about a start's folder: its own folder or one inside it and a known project itself are taken, any other is refused (team_start a_team_agent_starts_agents_in_its_folder_and_no_further)",
        ),
    ),
    (
        13,
        "...offering Always allow",
        Different(
            "v3 asks nobody about a start's folder: its own folder or one inside it and a known project itself are taken, any other is refused (team_start a_team_agent_starts_agents_in_its_folder_and_no_further)",
        ),
    ),
    (
        14,
        "the first agent and the one its child started elsewhere: the same work through the chain",
        Test(REACH_SRC, WHY),
    ),
    (
        15,
        "...read without a question",
        Test(
            REACH_SRC,
            "can_message_follows_the_users_setting_for_other_work_only",
        ),
    ),
    (
        16,
        "a work-item project",
        Test(
            "crates/faustiand/tests/projects.rs",
            "projects_are_made_as_v2_makes_them",
        ),
    ),
    (
        17,
        "chats bound to items of the same project: the same work",
        Test(PROJECTS, PROJECT),
    ),
    (18, "...message without a question", Test(PROJECTS, PROJECT)),
    (
        19,
        "list_chats: another folder is still \"ask\"",
        Test(REACH, OUT),
    ),
    (
        20,
        "four calls at once to a chat of another folder: one question",
        Different(
            "one card asks for a pair at a time; another call for the same pair while it is open is refused `reach_asking` (crates/faustiand/src/hub/team_ops/ask.rs), it does not wait for that card's answer",
        ),
    ),
    (
        21,
        "...with Always allow among its buttons",
        Test(REACH_CARD, ASKED),
    ),
    (
        22,
        "a Deny (or no answer) is kept: the next call is refused without a new question",
        Test(REACH_CARD, ASKED),
    ),
    (
        23,
        "after the user writes to the chat it is asked again; Allow lets it",
        Different(
            "a no holds the pair for ten minutes (`reach_denied`, plan/18 `agents.denyCooldown`), whatever the user writes meanwhile (reach_card the_user_is_asked_and_only_the_app_answers_for_an_hour_never_or_for_good)",
        ),
    ),
    (24, "...Allow does not link them", Test(REACH_CARD, ASKED)),
    (
        25,
        "...and lets the pair go on without asking again",
        Test(REACH_CARD, ASKED),
    ),
    (
        26,
        "past the hop counter with another folder: one question for three messages",
        Different(
            "v2 asked the user at the chain's limit; v3 asks nobody: the chain stops (`team_hops`) and the user's next message starts a new one (team_messages a_chain_of_agents_messages_stops_at_the_most_allowed)",
        ),
    ),
    (
        27,
        "...Always allow frees that pair from the caps",
        Different(
            "an always-allowed pair reaches each other with no question, but it is not the same work: the caps of other work (team_hops, team_rate, team_pending) hold for it (crates/faustiand/src/reach.rs same_work has no reason for it)",
        ),
    ),
    (
        28,
        "Always allow on reaching a chat links the two",
        Test(REACH_CARD, GOOD),
    ),
    (
        29,
        "...and the pair is the same work from then on",
        Different(
            "a pair allowed for good reaches each other without a question (reach_card the_user_sees_the_pairs_allowed_for_good_and_only_the_app_takes_one_away) but is not the same work: that is the team, a chain of starts or a folder",
        ),
    ),
    (
        30,
        "a fourth start in another folder is asked once",
        Different(
            "v3 asks nobody about a start's folder: its own folder or one inside it and a known project itself are taken, any other is refused (team_start a_team_agent_starts_agents_in_its_folder_and_no_further)",
        ),
    ),
    (
        31,
        "...and Always allow keeps that folder",
        Different(
            "v3 asks nobody about a start's folder: its own folder or one inside it and a known project itself are taken, any other is refused (team_start a_team_agent_starts_agents_in_its_folder_and_no_further)",
        ),
    ),
    (
        32,
        "...so starts there are not asked again",
        Different(
            "v3 asks nobody about a start's folder: its own folder or one inside it and a known project itself are taken, any other is refused (team_start a_team_agent_starts_agents_in_its_folder_and_no_further)",
        ),
    ),
    (
        33,
        "account groups still hold for agents on the same work",
        Test(
            TEAM_START,
            "a_team_agent_starts_agents_only_with_accounts_of_its_own_group",
        ),
    ),
    (
        34,
        "the guard is much higher than the old caps",
        Test(LIMITS_SRC, ROWS),
    ),
    (
        35,
        "the ${max}th message in an hour still goes",
        Test(TEAM_MESSAGES, FREE),
    ),
    (
        36,
        "past it the messages are held",
        Test(TEAM_MESSAGES, FREE),
    ),
    (
        37,
        "...with one note for the user, not one per message",
        Different(NO_NOTE),
    ),
    (38, "...and the chat says why", Different(NO_NOTE)),
    (
        39,
        "writing to the chat lets it go on",
        Test(TEAM_MESSAGES, FREE),
    ),
    (40, "...and so does the note's button", Different(NO_NOTE)),
    (
        41,
        "starts in its own folder are held past the guard too, with one note",
        Test(TEAM_START, STARTS),
    ),
    (
        42,
        "${w1.agentLink.GROUP_RUNNING} agents busy in the folder tree: a start into it is held",
        Waiting(
            "xfvwz4",
            "plan/18's `agents.groupRunning` (12 agents busy in one folder tree, then starts are held with one note) is a registry row only; v3 has `accounts.parallelPerAccount` (`team_busy`), per account",
        ),
    ),
    (
        43,
        "...also for another chat of the same work, with no second note and no question",
        Waiting(
            "xfvwz4",
            "plan/18's `agents.groupRunning` (12 agents busy in one folder tree, then starts are held with one note) is a registry row only; v3 has `accounts.parallelPerAccount` (`team_busy`), per account",
        ),
    ),
    (
        44,
        "...and the chat says why, once",
        Waiting(
            "xfvwz4",
            "plan/18's `agents.groupRunning` (12 agents busy in one folder tree, then starts are held with one note) is a registry row only; v3 has `accounts.parallelPerAccount` (`team_busy`), per account",
        ),
    ),
    (
        45,
        "when they finish, starts go again",
        Waiting(
            "xfvwz4",
            "plan/18's `agents.groupRunning` (12 agents busy in one folder tree, then starts are held with one note) is a registry row only; v3 has `accounts.parallelPerAccount` (`team_busy`), per account",
        ),
    ),
    (
        46,
        "${maxStarts} starts into one work from two of its chats go",
        Different(PER_CHAT),
    ),
    (
        47,
        "the next start into that work is held, from any of its chats",
        Different(PER_CHAT),
    ),
    (
        48,
        "...with one note for the group, not one per start",
        Different(NO_NOTE),
    ),
    (
        49,
        "...offering \"Let it go on\" (Devam etsin)",
        Different(NO_NOTE),
    ),
    (
        50,
        "...whose button lets the work start agents again",
        Different(NO_NOTE),
    ),
    (
        51,
        "setting off: the hub is told",
        Test(TEAM_MESSAGES, FREE),
    ),
    (
        52,
        "setting off: a chat in the same folder is \"ask\" again",
        Test(TEAM_MESSAGES, FREE),
    ),
    (
        53,
        "...reading it asks, with Allow and Deny only",
        Different(
            "v3 asks with its one reach card everywhere: Allow for an hour, Always allow, Deny (crates/faustiand/src/hub/team_ops/ask.rs)",
        ),
    ),
    (
        54,
        "...and a refusal is asked again at the next call, as before",
        Different(
            "a Deny keeps the two apart for ten minutes in v3 (reach_denied), then the next call asks again (crates/faustiand/src/hub/team_ops/ask.rs)",
        ),
    ),
    (
        55,
        "the target's window decides: its setting off, an agent of a window with it on is asked about",
        Different(
            "v3 has no windows: the user's reach setting is one for the computer (`reach.set`, reach only_the_app_changes_whom_agents_may_reach_and_it_stays_after_a_restart)",
        ),
    ),
    (
        56,
        "...and the hop counter asks, as before",
        Different(
            "v2 asked the user at the chain's limit; v3 asks nobody: the chain stops (`team_hops`) and the user's next message starts a new one (team_messages a_chain_of_agents_messages_stops_at_the_most_allowed)",
        ),
    ),
    (
        57,
        "...and so does a fourth start in its own folder",
        Different(
            "v2 asked the user at a chat's fourth start; v3 asks nobody and refuses it, `team_children` (team_start a_team_agent_starts_agents_in_its_folder_and_no_further)",
        ),
    ),
    (
        58,
        "the same folder, or one inside the other, is the same work",
        Test(REACH_SRC, WHY),
    ),
    (59, "sibling folders are not", Test(REACH_SRC, WHY)),
    (
        60,
        "the home folder and the root do not hold everything under them",
        Test(TEAM_TOOLS, HOME),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_mcp_same_work_has_its_v3_counterpart_or_a_reason() {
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
