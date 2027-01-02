//! v2's `test/phone-jobs.test.js`, check by check, against v3's hub. The oracle counts that file as
//! not equivalent against the Rust hub (testing/oracle/manifest.json): it pairs its phone through a fake window (`hello role: 'window'`, pairStart), which v3's hub refuses (`bye V3_OWNS`), and its first seven checks call v2's own history module, not the hub. Against the Rust
//! hub the file waited for its window for good and then ended with exit 0, which the oracle took
//! for green. So each of its 23 checks is here as one of:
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

/// phone-jobs's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "history: seven days, today last",
        Test(
            "crates/faustiand/tests/usage.rs",
            "each_turn_is_logged_with_what_it_spent_and_summed_per_day",
        ),
    ),
    (
        2,
        "history: today's turns summed per account",
        Test(
            "crates/faustiand/tests/usage.rs",
            "each_turn_is_logged_with_what_it_spent_and_summed_per_day",
        ),
    ),
    (
        3,
        "history: a cost in another currency adds tokens, not dollars",
        Waiting(
            "6b969t",
            "usage::history sums only USD costs (crates/faustiand/src/usage.rs history), but no test gives it a turn in another currency and checks that its tokens and turns count and its cost does not.",
        ),
    ),
    (
        4,
        "history: a turn older than the span is left out",
        Waiting(
            "6b969t",
            "usage::history reads only the months in the span and drops days outside it, but no test puts in a turn older than the span and checks that it is left out.",
        ),
    ),
    (
        5,
        "history: nothing but sums and names leaves the log",
        Test(
            "crates/faustiand/tests/usage.rs",
            "each_turn_is_logged_with_what_it_spent_and_summed_per_day",
        ),
    ),
    (
        6,
        "history: an unknown span is seven days",
        Test(
            "crates/faustiand/tests/usage.rs",
            "each_turn_is_logged_with_what_it_spent_and_summed_per_day",
        ),
    ),
    (
        7,
        "history: no log is an empty history",
        Waiting(
            "6b969t",
            "usage::history skips a month file it cannot read, so no log gives zero totals, but no test calls usage.history with no usage folder.",
        ),
    ),
    (
        8,
        "the hub says it knows jobs and history",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: faustiand has no pairing and no phone ready message with its features (the welcome's features are only [\"page\"], crates/faustiand/src/daemon.rs).",
        ),
    ),
    (
        9,
        "the phone lists the jobs",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.list (the jobs ops wait for ffpya0 in crates/faustiand/src/mcp.rs), and no phone can call it.",
        ),
    ),
    (
        10,
        "...with the last run",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.list and no runs log, so a job has no last run to show.",
        ),
    ),
    (
        11,
        "the phone reads a job: its prompt and next runs",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.get: no job's prompt and no next run times.",
        ),
    ),
    (
        12,
        "the phone pauses a job",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.pause and no phone job request.",
        ),
    ),
    (
        13,
        "...and resumes it",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.resume and no phone job request.",
        ),
    ),
    (
        14,
        "the phone cannot create a job",
        Waiting(
            "ffpya0",
            "faustiand has no jobs ops and no phone rule: nothing refuses jobs.create from a phone.",
        ),
    ),
    (
        15,
        "the phone cannot update a job",
        Waiting(
            "ffpya0",
            "faustiand has no jobs ops and no phone rule: nothing refuses jobs.update from a phone.",
        ),
    ),
    (
        16,
        "the phone cannot delete a job",
        Waiting(
            "ffpya0",
            "faustiand has no jobs ops and no phone rule: nothing refuses jobs.delete from a phone.",
        ),
    ),
    (
        17,
        "the job is still there, unchanged",
        Waiting(
            "ffpya0",
            "faustiand has no job store, so no test checks that a refused change leaves the job unchanged.",
        ),
    ),
    (
        18,
        "the phone runs a job now, without waiting for it",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.run: no run started from a phone that answers with the run id without waiting.",
        ),
    ),
    (
        19,
        "the run ends and shows in the job's history",
        Waiting(
            "ffpya0",
            "faustiand has no job runner, runs log or jobs.history.",
        ),
    ),
    (
        20,
        "the phone reads the run's record, which names the phone",
        Waiting(
            "ffpya0",
            "faustiand has no runs.get and no run record naming the phone that started it.",
        ),
    ),
    (
        21,
        "the phone reads the spending of seven days",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: usage.history is there for the hub's clients (tests/usage.rs), but no phone can call it.",
        ),
    ),
    (
        22,
        "...with nothing but sums and names",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: no test checks what a phone gets of usage.history.",
        ),
    ),
    (
        23,
        "the hub logs the phone's job actions",
        Waiting(
            "ffpya0",
            "faustiand has no phone job actions, so it logs none (v2's 'phone job' log line for jobs.run and jobs.pause).",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_phone_jobs_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=23).collect::<Vec<_>>());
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
