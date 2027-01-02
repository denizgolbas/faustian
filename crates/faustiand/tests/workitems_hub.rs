//! v2's `test/workitems-hub.test.js`, check by check, against v3's hub. The oracle counts that file as
//! not equivalent against the Rust hub (testing/oracle/manifest.json): its two fake windows speak v2's window protocol (`hello role: 'window'`, project pushes to each window, a window binding a chat), which v3's hub refuses (`bye V3_OWNS`). Against the Rust
//! hub the file waited for its window for good and then ended with exit 0, which the oracle took
//! for green. So each of its 28 checks is here as one of:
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

/// workitems-hub's checks, numbered as they run.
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
        "a window creates a project through the hub",
        Test(
            "crates/faustiand/tests/projects.rs",
            "projects_are_made_as_v2_makes_them",
        ),
    ),
    (
        3,
        "the other window is sent the new project",
        Different(
            "v3 has one app client, the proven window, not several windows on the hub. The app that makes a project gets it in project.create's answer and lists again (crates/faustiand/src/projects/make.rs); projects.changed carries ids only (crates/faustiand/src/events.rs).",
        ),
    ),
    (
        4,
        "a change in one window reaches the other within a second",
        Test(
            "crates/faustiand/tests/projects.rs",
            "a_change_to_a_projects_files_is_told_once_with_its_items",
        ),
    ),
    (
        5,
        "progress arrives with the tree: 3/5",
        Test(
            "crates/faustiand/tests/projects.rs",
            "an_accepted_or_reopened_item_moves_its_parents_progress",
        ),
    ),
    (
        6,
        "a stale title edit is refused with the current item",
        Test(
            "crates/faustiand/tests/projects.rs",
            "a_refused_edit_writes_nothing",
        ),
    ),
    (
        7,
        "a hand edit reaches the windows",
        Test(
            "crates/faustiand/tests/projects.rs",
            "a_change_to_a_projects_files_is_told_once_with_its_items",
        ),
    ),
    (
        8,
        "item.start makes the worktree and gives the context",
        Test(
            "crates/faustiand/tests/projects.rs",
            "an_item_starts_its_agent_in_its_own_worktree",
        ),
    ),
    (
        9,
        "the window binds the chat to the item",
        Different(
            "v3 has no item.bind and no window that binds a chat: item.start starts the item's chat in the hub and writes it into the item's runtime chats itself (crates/faustiand/src/projects/start.rs; projects an_item_starts_its_agent_in_its_own_worktree).",
        ),
    ),
    (
        10,
        "a chat waiting for permission makes its item need you",
        Waiting(
            "xfvwz4",
            "an item needs the user only for a question in its runtime; a chat of the item waiting on a permission does not count yet (Project::needs_you in crates/faustiand/src/projects/mod.rs), and no test covers it.",
        ),
    ),
    (
        11,
        "as the agent: accepting is refused",
        Different(
            "no window reports an agent's calls in v3: the hub reads the agent's reply itself, and its ITEM: lines have no accept (crates/faustiand/src/projects/lines.rs); a worker's done goes to toReview, and item decisions are the proven window's only (vcr45a).",
        ),
    ),
    (
        12,
        "as the agent: done on its own item, found from its chat",
        Test(
            "crates/faustiand/tests/projects.rs",
            "an_items_agent_acts_with_its_replys_item_lines_as_v2_reads_them",
        ),
    ),
    (
        13,
        "Link: project.list",
        Test(
            "crates/faustiand/tests/projects.rs",
            "the_hub_answers_as_v2_does_on_the_same_files",
        ),
    ),
    (
        14,
        "Link: project.overview gives numbers, statuses and progress",
        Test(
            "crates/faustiand/tests/projects.rs",
            "a_tree_rolls_up_as_v2_rolls_it_up",
        ),
    ),
    (
        15,
        "Link: item.get by outline number",
        Test(
            "crates/faustiand/tests/projects.rs",
            "the_hub_answers_as_v2_does_on_the_same_files",
        ),
    ),
    (
        16,
        "Link: changing needs the items grant",
        Test(
            "crates/faustiand/src/tree.rs",
            "every_op_of_the_table_meets_the_agents_rules_from_an_agents_process_or_an_unknown_one",
        ),
    ),
    (
        17,
        "Link: user operations need the projects grant",
        Test(
            "crates/faustiand/tests/projects.rs",
            "a_refused_edit_writes_nothing",
        ),
    ),
    (
        18,
        "Link: an agent has the items grant, not projects",
        Test(
            "crates/faustiand/src/mcp.rs",
            "an_agent_may_what_v2s_table_lets_it_and_nothing_else",
        ),
    ),
    (
        19,
        "Link: an agent flags its own item",
        Test(
            "crates/faustiand/tests/projects.rs",
            "an_items_agent_acts_with_its_replys_item_lines_as_v2_reads_them",
        ),
    ),
    (
        20,
        "Link: an agent cannot flag an item that is not its own",
        Different(
            "an agent names no item when it flags: its ITEM: flag line always acts on its chat's own item (crates/faustiand/src/projects/lines.rs), and on the hub socket an agent's process may only read (crates/faustiand/src/tree.rs).",
        ),
    ),
    (
        21,
        "Link: an agent never accepts",
        Test(
            "crates/faustiand/tests/projects.rs",
            "an_items_decisions_are_the_proven_windows_only",
        ),
    ),
    (
        22,
        "Link: an agent does not start items through Link",
        Test(
            "crates/faustiand/tests/agent_tree.rs",
            "what_an_agent_starts_only_reads_on_the_hubs_socket_and_makes_a_project_as_its_tool_does",
        ),
    ),
    (
        23,
        "Link: argument types are checked (lists)",
        Test(
            "crates/faustiand/tests/projects.rs",
            "the_hub_answers_as_v2_does_on_the_same_files",
        ),
    ),
    (
        24,
        "51 items in one call: the chat's window is asked, and Deny refuses",
        Test(
            "crates/faustiand/tests/projects.rs",
            "an_agent_past_the_items_limits_waits_for_the_users_answer",
        ),
    ),
    (
        25,
        "...and Allow creates them",
        Test(
            "crates/faustiand/tests/projects.rs",
            "an_agent_past_the_items_limits_waits_for_the_users_answer",
        ),
    ),
    (
        26,
        "Link: the terminal acts as the user",
        Waiting(
            "z0a793",
            "the user's terminal cannot change items yet: item.flags has no handler on the hub socket, and item.edit and items.update from any connection but the app are refused item_*_ui_only (crates/faustiand/src/projects/mod.rs).",
        ),
    ),
    (
        27,
        "commit from a window: only the project files",
        Test(
            "crates/faustiand/tests/projects.rs",
            "a_projects_files_are_committed_as_v2_commits_them_and_nothing_else",
        ),
    ),
    (
        28,
        "the hub still ends once nothing is connected",
        Test(
            "crates/faustiand/tests/closing.rs",
            "a_hub_with_only_idle_chats_ends_when_its_last_client_leaves",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_workitems_hub_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=28).collect::<Vec<_>>());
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
