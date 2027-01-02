//! v2's `test/mcp-same-work.test.js`, check by check, against v3's hub. The oracle counts that
//! file as not equivalent against the Rust hub (testing/oracle/manifest.json): its chats are v2's
//! fake window's (v2's window protocol, which v3's hub refuses: `bye V3_OWNS`), and it reads the
//! window's own settings and questions (`agentLink.settings()`, its questions, its notes). So
//! each of its 60 checks is here as one of:
//! - a v3 test that checks the same thing (its file and name, both checked to exist);
//! - "bilerek farklı": v3 does it otherwise on purpose, and how;
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! v2's "same work" is v3's too (crates/faustiand/src/reach.rs): the team, a chain of starts, or
//! one folder inside the other. What v2 freed the same work from (its caps) and the guards it set
//! there instead are plan/18's rows, not yet read by the hub.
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
        Waiting(
            "xfvwz4",
            "plan/18's `mcp.sameWorkFree` (on by default: chats on the same work are free of the caps) is a row of the limit registry only; nothing reads it, and there is no such setting for the user yet",
        ),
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
        Waiting(
            "xfvwz4",
            "plan/18's `mcp.sameWorkFree`: on the same work no cap holds; today the chain's limit (`team_hops`), the rate (`team_rate`) and the waiting answers (`team_pending`) hold there too",
        ),
    ),
    (
        9,
        "...and the hop counter is left for agents of other work",
        Waiting(
            "xfvwz4",
            "plan/18's `mcp.sameWorkFree`: on the same work no cap holds; today the chain's limit (`team_hops`), the rate (`team_rate`) and the waiting answers (`team_pending`) hold there too",
        ),
    ),
    (
        10,
        "start_agent in its own folder past 3 starts: no question",
        Waiting(
            "xfvwz4",
            "today a chat's starts are capped the same on its own work (`team_children`, `team_depth`); plan/18's `agents.sameWorkStarts` (20 into one work) is a registry row only",
        ),
    ),
    (
        11,
        "an agent started by an agent starts one in its folder without the question",
        Waiting(
            "xfvwz4",
            "today a chat's starts are capped the same on its own work (`team_children`, `team_depth`); plan/18's `agents.sameWorkStarts` (20 into one work) is a registry row only",
        ),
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
        Waiting(
            "xfvwz4",
            "v3's same work is the team, a chain of starts or a folder (crates/faustiand/src/reach.rs); chats bound to items of one work-item project are not one work",
        ),
    ),
    (
        18,
        "...message without a question",
        Waiting(
            "xfvwz4",
            "v3's same work is the team, a chain of starts or a folder (crates/faustiand/src/reach.rs); chats bound to items of one work-item project are not one work",
        ),
    ),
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
        Waiting(
            "xfvwz4",
            "plan/18's `mcp.sameWorkFree`: on the same work no cap holds; today the chain's limit (`team_hops`), the rate (`team_rate`) and the waiting answers (`team_pending`) hold there too",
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
        Waiting(
            "xfvwz4",
            "plan/18's `agents.sameWorkHourly` (200 messages an hour on one work, then held with one note) is a registry row only; nothing holds messages on the same work",
        ),
    ),
    (
        35,
        "the ${max}th message in an hour still goes",
        Waiting(
            "xfvwz4",
            "plan/18's `agents.sameWorkHourly` (200 messages an hour on one work, then held with one note) is a registry row only; nothing holds messages on the same work",
        ),
    ),
    (
        36,
        "past it the messages are held",
        Waiting(
            "xfvwz4",
            "plan/18's `agents.sameWorkHourly` (200 messages an hour on one work, then held with one note) is a registry row only; nothing holds messages on the same work",
        ),
    ),
    (
        37,
        "...with one note for the user, not one per message",
        Waiting(
            "xfvwz4",
            "plan/18's `agents.sameWorkHourly` (200 messages an hour on one work, then held with one note) is a registry row only; nothing holds messages on the same work",
        ),
    ),
    (
        38,
        "...and the chat says why",
        Waiting(
            "xfvwz4",
            "plan/18's `agents.sameWorkHourly` (200 messages an hour on one work, then held with one note) is a registry row only; nothing holds messages on the same work",
        ),
    ),
    (
        39,
        "writing to the chat lets it go on",
        Waiting(
            "xfvwz4",
            "plan/18's `agents.sameWorkHourly` (200 messages an hour on one work, then held with one note) is a registry row only; nothing holds messages on the same work",
        ),
    ),
    (
        40,
        "...and so does the note's button",
        Waiting(
            "xfvwz4",
            "plan/18's `agents.sameWorkHourly` (200 messages an hour on one work, then held with one note) is a registry row only; nothing holds messages on the same work",
        ),
    ),
    (
        41,
        "starts in its own folder are held past the guard too, with one note",
        Waiting(
            "xfvwz4",
            "today a chat's starts are capped the same on its own work (`team_children`, `team_depth`); plan/18's `agents.sameWorkStarts` (20 into one work) is a registry row only",
        ),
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
        Waiting(
            "xfvwz4",
            "today a chat's starts are capped the same on its own work (`team_children`, `team_depth`); plan/18's `agents.sameWorkStarts` (20 into one work) is a registry row only",
        ),
    ),
    (
        47,
        "the next start into that work is held, from any of its chats",
        Waiting(
            "xfvwz4",
            "today a chat's starts are capped the same on its own work (`team_children`, `team_depth`); plan/18's `agents.sameWorkStarts` (20 into one work) is a registry row only",
        ),
    ),
    (
        48,
        "...with one note for the group, not one per start",
        Waiting(
            "xfvwz4",
            "today a chat's starts are capped the same on its own work (`team_children`, `team_depth`); plan/18's `agents.sameWorkStarts` (20 into one work) is a registry row only",
        ),
    ),
    (
        49,
        "...offering \"Let it go on\" (Devam etsin)",
        Waiting(
            "xfvwz4",
            "today a chat's starts are capped the same on its own work (`team_children`, `team_depth`); plan/18's `agents.sameWorkStarts` (20 into one work) is a registry row only",
        ),
    ),
    (
        50,
        "...whose button lets the work start agents again",
        Waiting(
            "xfvwz4",
            "today a chat's starts are capped the same on its own work (`team_children`, `team_depth`); plan/18's `agents.sameWorkStarts` (20 into one work) is a registry row only",
        ),
    ),
    (
        51,
        "setting off: the hub is told",
        Waiting(
            "xfvwz4",
            "plan/18's `mcp.sameWorkFree` (on by default: chats on the same work are free of the caps) is a row of the limit registry only; nothing reads it, and there is no such setting for the user yet",
        ),
    ),
    (
        52,
        "setting off: a chat in the same folder is \"ask\" again",
        Waiting(
            "xfvwz4",
            "plan/18's `mcp.sameWorkFree` (on by default: chats on the same work are free of the caps) is a row of the limit registry only; nothing reads it, and there is no such setting for the user yet",
        ),
    ),
    (
        53,
        "...reading it asks, with Allow and Deny only",
        Waiting(
            "xfvwz4",
            "plan/18's `mcp.sameWorkFree` (on by default: chats on the same work are free of the caps) is a row of the limit registry only; nothing reads it, and there is no such setting for the user yet",
        ),
    ),
    (
        54,
        "...and a refusal is asked again at the next call, as before",
        Waiting(
            "xfvwz4",
            "plan/18's `mcp.sameWorkFree` (on by default: chats on the same work are free of the caps) is a row of the limit registry only; nothing reads it, and there is no such setting for the user yet",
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
        Waiting(
            "xfvwz4",
            "v3's `same_folder` takes one folder inside the other with no exception: a chat in the home or the root is on the same work as every chat under it (crates/faustiand/src/reach.rs)",
        ),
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
