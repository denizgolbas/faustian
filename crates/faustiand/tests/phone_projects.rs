//! v2's `test/phone-projects.test.js`, check by check, against v3's hub. The oracle counts that
//! file as not equivalent against the Rust hub (testing/oracle/manifest.json): it pairs its phone
//! through a fake window (`hello role: 'window'`, pairStart), which v3's hub refuses (`bye
//! V3_OWNS`). Against the Rust hub the file stops there, so most of its checks never run. So each
//! of its 32 checks is here as one of:
//! - a v3 test that checks the same thing (its file and name, both checked to exist);
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names as its run prints them.

use std::path::Path;

/// Where one v2 check stands in v3.
enum Counterpart {
    /// A test in the repository: its file (from the repository root) and its name.
    Test(&'static str, &'static str),
    /// Not in v3 yet ("bekliyor"): the work item and what is missing.
    Waiting(&'static str, &'static str),
}
use Counterpart::*;

/// phone-projects's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "the hub says it knows projects ",
        Waiting(
            "1kbrgt",
            "v3's hub has no phone endpoint and no phone ready message, so nothing says it knows projects (faustiand's welcome features are only [\"page\"], crates/faustiand/src/daemon.rs).",
        ),
    ),
    (
        2,
        "the window makes a project ",
        Test(
            "crates/faustiand/tests/projects.rs",
            "projects_are_made_as_v2_makes_them",
        ),
    ),
    (
        3,
        "...with items ",
        Test(
            "crates/faustiand/tests/projects.rs",
            "items_are_made_and_deleted_with_their_logs_and_runtime",
        ),
    ),
    (
        4,
        "the phone reads the projects, whole ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: project.list is there for the hub's clients (projects.rs the_hub_answers_as_v2_does_on_the_same_files), but no phone can call it.",
        ),
    ),
    (
        5,
        "...and one project ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: project.snapshot is there for the hub's clients, but no phone can call it.",
        ),
    ),
    (
        6,
        "...and one item with its log ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: item.get with its log is there for the hub's clients, but no phone can call it.",
        ),
    ),
    (
        7,
        "...and a plan's versions ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: plan.versions is there for the hub's clients, but no phone can call it.",
        ),
    ),
    (
        8,
        "an item with no branch has no diff, and says why ",
        Waiting(
            "1kbrgt",
            "v3's hub has no item.diff op (not in crates/faustiand/src/projects/mod.rs OPS), so no item's diff and no why: noBranch.",
        ),
    ),
    (
        9,
        "reading is not held to the limit of actions ",
        Waiting(
            "c436nc",
            "v3 has no phone rate limit yet (30 actions / 10 s), so nothing keeps reads out of it; no test sends many quick reads from a phone.",
        ),
    ),
    (
        10,
        "Sırayla: each child waits for the one before it ",
        Waiting(
            "1kbrgt",
            "v3's hub has no item.mode op (not in projects::OPS), so nothing makes each child wait for the one before it.",
        ),
    ),
    (
        11,
        "the phone is told the project changed, by its id only ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: the hub's clients get projects.changed {project, items} (crates/faustiand/src/projects/watch.rs), but no phone is told a project changed.",
        ),
    ),
    (
        12,
        "Birlikte: no child waits for a sibling; other waits stay ",
        Waiting(
            "1kbrgt",
            "v3's hub has no item.mode op, so nothing clears the waits among siblings and keeps the other waits.",
        ),
    ),
    (
        13,
        "a mode that is not one is refused ",
        Waiting(
            "1kbrgt",
            "v3's hub has no item.mode op, so no mode is checked or refused.",
        ),
    ),
    (
        14,
        "project.create is refused from a phone ",
        Waiting(
            "1kbrgt",
            "v3 has no phone role and no phone op table, so nothing refuses project.create from a phone.",
        ),
    ),
    (
        15,
        "project.delete is refused from a phone ",
        Waiting(
            "1kbrgt",
            "v3 has no phone role and no phone op table, so nothing refuses project.delete from a phone.",
        ),
    ),
    (
        16,
        "item.delete is refused from a phone ",
        Waiting(
            "1kbrgt",
            "v3 has no phone role and no phone op table; item.delete is refused from every connection but the app's, but not as a phone's.",
        ),
    ),
    (
        17,
        "item.edit is refused from a phone ",
        Waiting(
            "1kbrgt",
            "v3 has no phone role and no phone op table; item.edit is refused from every connection but the app's (item_*_ui_only), but not as a phone's.",
        ),
    ),
    (
        18,
        "items.create is refused from a phone ",
        Waiting(
            "1kbrgt",
            "v3 has no phone role and no phone op table; items.create is refused from every connection but the app's, but not as a phone's.",
        ),
    ),
    (
        19,
        "plan.saveVersion is refused from a phone ",
        Waiting(
            "1kbrgt",
            "v3 has no phone role and no phone op table, so nothing refuses plan.saveVersion from a phone.",
        ),
    ),
    (
        20,
        "nope is refused from a phone ",
        Waiting(
            "1kbrgt",
            "v3 has no phone op table: an unknown op is refused as unknown_op for any client, but nothing says it is not allowed from a phone.",
        ),
    ),
    (
        21,
        "...and changed nothing ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so no test checks that a phone's refused ops changed nothing in the project.",
        ),
    ),
    (
        22,
        "the phone answers an item's question ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, and item.answer is the proven window's only today (crates/faustiand/src/hub.rs proven_window), so no phone can answer an item's question.",
        ),
    ),
    (
        23,
        "...as the phone ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: item.answer's log entry is always by \"user\" (crates/faustiand/src/projects/write.rs), never by a named phone.",
        ),
    ),
    (
        24,
        "the phone accepts a plan ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: plan.accept is there for the app (projects.rs a_plan_is_accepted_discarded_and_kept_as_v2_does_it), but no phone can call it.",
        ),
    ),
    (
        25,
        "reopening needs a comment ",
        Test(
            "crates/faustiand/tests/projects.rs",
            "a_refused_status_writes_nothing",
        ),
    ),
    (
        26,
        "the phone accepts an item ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, and item.accept is the proven window's only today (owner_decision in crates/faustiand/src/hub.rs), so no phone can accept an item.",
        ),
    ),
    (
        27,
        "starting needs an account ",
        Test(
            "crates/faustiand/tests/projects.rs",
            "a_start_is_refused_before_anything_is_made",
        ),
    ),
    (
        28,
        "the phone starts an item; its chat opens in the window ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, and item.start is the app's only (item_start_ui_only); the hub starts the item's chat itself, with no window asked.",
        ),
    ),
    (
        29,
        "...in its own worktree, not a folder the phone named ",
        Waiting(
            "1kbrgt",
            "v3 has no phone op table that drops arguments it does not list; item.start reads folder only as \"main\" (crates/faustiand/src/projects/start.rs), and no test gives it another folder.",
        ),
    ),
    (
        30,
        "the phone reads an item's diff as numbered lines ",
        Waiting(
            "1kbrgt",
            "v3's hub has no item.diff op, so no item's diff as numbered lines against its base; only changed_files' names in crates/faustiand/src/projects/git.rs.",
        ),
    ),
    (
        31,
        "the hub logs the phone's actions, not its reads ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so the hub logs no phone project actions and no test checks that reads are left out.",
        ),
    ),
    (
        32,
        "...and never the answer's words ",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so the hub logs no phone actions; when it does, an answer's words may not be in the log.",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_phone_projects_has_its_v3_counterpart_or_a_reason() {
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
            Waiting(item, what) => assert!(
                item.len() == 6 && !what.trim().is_empty(),
                "check {n}: no work item or nothing said"
            ),
        }
    }
}
