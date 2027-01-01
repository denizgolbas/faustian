//! v2's `test/workitems-close.test.js`, check by check, against v3's hub. The oracle counts that
//! file as not equivalent against the Rust hub (testing/oracle/manifest.json): its fake window
//! keeps the chats itself (v2's window protocol: role window, `openChat`, `closeChat`, the
//! window's `item.chatClosed`), which v3's hub does not serve: it keeps the chats, and closes a
//! finished item's chat itself. So each of its 32 checks is here as one of these:
//! - a v3 test that checks the same thing (its file and name, both checked to exist);
//! - "not in v3": why;
//! - the work item it waits for.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names.

use std::path::Path;

/// Where one v2 check stands in v3.
enum Counterpart {
    /// A test in the repository: its file (from the repository root) and its name.
    Test(&'static str, &'static str),
    /// Not in v3, and why.
    NotInV3(&'static str),
    /// Waits for this work item (its id), and what is missing.
    Waits(&'static str, &'static str),
}
use Counterpart::*;

const PROJECTS: &str = "crates/faustiand/tests/projects.rs";
/// Checks 5–9, 16, 18.
const CLOSES: &str = "a_finished_items_chat_closes_after_its_last_words_and_opens_again_waiting";
/// Checks 21–32.
const WAITS: &str = "a_finished_items_chat_waits_for_its_turn_and_stays_open_while_it_is_the_users";
const CLOSED_AS_V2: &str = "a_finished_items_chat_is_closed_as_v2s_window_closes_it";
const MARK: &str = "the Projects view has no \"chat closed\" mark: Sürdür shows for any \
                    finished item with a worker chat (design first)";

/// workitems-close's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "the work items part shares the window's hub connection",
        NotInV3(
            "the app has no work items part with a connection of its own to share: it is one \
             client of the hub, which keeps the projects (plan/13)",
        ),
    ),
    (
        2,
        "a project for the scene",
        Test(PROJECTS, "projects_are_made_as_v2_makes_them"),
    ),
    (
        3,
        "its items",
        Test(
            PROJECTS,
            "items_are_made_and_deleted_with_their_logs_and_runtime",
        ),
    ),
    (
        4,
        "the item's chat is bound and runs",
        Test(PROJECTS, "an_item_starts_its_agent_in_its_own_worktree"),
    ),
    (
        5,
        "its agent says it is done: the item goes to review",
        Test(PROJECTS, CLOSES),
    ),
    (
        6,
        "the chat is still open right after its last words",
        Test(PROJECTS, CLOSES),
    ),
    (
        7,
        "a moment later the chat closes by itself",
        Test(PROJECTS, CLOSES),
    ),
    (
        8,
        "its tab is gone from the window and its agent stopped",
        Test(PROJECTS, CLOSES),
    ),
    (
        9,
        "the transcript stays: the agent's chat id is kept on the item",
        Test(PROJECTS, CLOSES),
    ),
    (
        10,
        "the item records that its chat was closed",
        Test(PROJECTS, CLOSED_AS_V2),
    ),
    (11, "...and its log says so", Test(PROJECTS, CLOSED_AS_V2)),
    (
        12,
        "only a window marks a chat closed, never an agent",
        NotInV3(
            "no one marks it: the hub writes a closed chat on its item itself, and there is no \
             item.chatClosed op (crates/faustiand/src/projects/close.rs)",
        ),
    ),
    (
        13,
        "the Projects view shows the chat closed and offers Open Chat",
        Waits("3ihw46", MARK),
    ),
    (
        14,
        "Open Chat is a command of the Projects view",
        Test(
            "crates/fa-shell-pane/tests/pane.rs",
            "the_projects_view_continues_an_items_chat_and_shows_it",
        ),
    ),
    (
        15,
        "Open Chat resumes the same conversation with the agent",
        Test(PROJECTS, "an_items_chat_is_continued_with_its_session"),
    ),
    (
        16,
        "the reopened chat waits for the user",
        Test(PROJECTS, CLOSES),
    ),
    (
        17,
        "the item no longer shows the chat closed",
        Waits("3ihw46", MARK),
    ),
    (
        18,
        "a follow-up in the reopened chat does not close it (the item did not finish again)",
        Test(PROJECTS, CLOSES),
    ),
    (
        19,
        "sent back by the review, the comment reaches the open chat",
        Test(PROJECTS, "a_reopened_items_comment_goes_to_its_agent"),
    ),
    (
        20,
        "done again: to review, and the chat closes again",
        Waits(
            "3ihw46",
            "no test finishes an item again after Sürdür (item.continue): its row keeps \
             \"closed\", and a closed row is no chat to close (close.rs); the closing test \
             reopens with item.reopen only",
        ),
    ),
    (
        21,
        "the agent asks permission mid-turn",
        Test(PROJECTS, WAITS),
    ),
    (
        22,
        "the item is set done while the turn still runs",
        Test(PROJECTS, WAITS),
    ),
    (
        23,
        "a chat mid-turn, with an open permission card, is not closed",
        Test(PROJECTS, WAITS),
    ),
    (
        24,
        "once the permission is answered and the turn ends, it closes",
        Test(PROJECTS, WAITS),
    ),
    (
        25,
        "done with a question for the user",
        Test(PROJECTS, WAITS),
    ),
    (
        26,
        "a chat that asks the user something stays open",
        Test(PROJECTS, WAITS),
    ),
    (
        27,
        "done while the user's message waits",
        Test(PROJECTS, WAITS),
    ),
    (
        28,
        "a chat the user wrote to stays open: it is theirs again",
        Test(PROJECTS, WAITS),
    ),
    (
        29,
        "with the setting off, the item still finishes",
        Test(PROJECTS, WAITS),
    ),
    (30, "...and its chat stays open", Test(PROJECTS, WAITS)),
    (
        31,
        "a chat not started for an item stays open, even when it says ITEM: done",
        Test(PROJECTS, WAITS),
    ),
    (
        32,
        "only the chats of finished items were closed",
        Test(PROJECTS, WAITS),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_workitems_close_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=32).collect::<Vec<_>>());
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
            NotInV3(why) => assert!(!why.trim().is_empty(), "check {n}: no reason"),
            Waits(item, what) => {
                assert!(!what.trim().is_empty(), "check {n}: nothing said");
                assert!(
                    repo.join(".faustian/project/items")
                        .join(format!("{item}.md"))
                        .is_file(),
                    "check {n}: no item {item}"
                );
            }
        }
    }
}
