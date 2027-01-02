//! v2's `test/jobs-hub.test.js`, check by check, against v3's hub. The oracle counts that file as
//! not equivalent against the Rust hub (testing/oracle/manifest.json): after its first check it
//! opens v2's fake windows (`hello role: 'window'`, a window's chats and its jobs panel), which
//! v3's hub refuses (`bye V3_OWNS`). Against the Rust hub the file stops there, so most of its
//! checks never run. So each of its 74 checks is here as one of:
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

/// jobs-hub's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "the terminal has the jobs and jobsAdmin grants",
        Test(
            "crates/faustiand/tests/link_hub.rs",
            "a_local_client_is_the_users_terminal_and_says_its_grants",
        ),
    ),
    (
        2,
        "the hub offers the jobs feature to windows",
        Different(
            "v3's hub serves no windows: a window's hello gets bye V3_OWNS (crates/faustian-hub-wire/src/server.rs); the app calls the ops of the shared table, and the welcome's features are only page (crates/faustiand/src/daemon.rs).",
        ),
    ),
    (
        3,
        "jobs.create makes the job file",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.create and no job store: jobs.create is only in the generated op table (faustian-proto ops.rs).",
        ),
    ),
    (
        4,
        "jobs.create refuses a job with an unknown account",
        Waiting(
            "ffpya0",
            "there is no jobs.create, so nothing refuses a job whose account is unknown.",
        ),
    ),
    (
        5,
        "jobs.list lists it",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.list (the ops wait for ffpya0 in crates/faustiand/src/mcp.rs and tree.rs).",
        ),
    ),
    (
        6,
        "a launched run ends done, with the reply, the tokens and the account",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.run and no job runner, so no run ends done with its reply, tokens and account.",
        ),
    ),
    (
        7,
        "the record keeps the trigger, the account, the turns and a transcript",
        Waiting(
            "ffpya0",
            "faustiand has no runs.get and no run record with its trigger, account, turns and transcript.",
        ),
    ),
    (
        8,
        "the token log has the turn with its job and run",
        Waiting(
            "ffpya0",
            "the usage log (crates/faustiand/src/usage.rs) has no job or run field, as there are no runs.",
        ),
    ),
    (
        9,
        "the agent got the job's note and the faustian MCP server, in the job's folder",
        Waiting(
            "ffpya0",
            "faustiand starts no job's agent: nothing gives a run the unattended-job note and the faustian MCP server in the job's folder.",
        ),
    ),
    (
        10,
        "jobs.history has the run, newest first",
        Waiting("ffpya0", "faustiand has no jobs.history and no runs log."),
    ),
    (
        11,
        "the agent's OUTCOME: failed line fails the run with its reason",
        Waiting(
            "ffpya0",
            "faustiand has no job runner to read the agent's OUTCOME: failed line and fail the run with its reason.",
        ),
    ),
    (
        12,
        "mode and model are set before the prompt (by value or name)",
        Waiting(
            "ffpya0",
            "agent.start sets a chat's mode and model before its first message (options.rs a_new_chat_starts_on_the_model_effort_and_mode_asked_for), but no job run applies a job's mode and model.",
        ),
    ),
    (
        13,
        "a failed run notifies the window",
        Waiting(
            "ffpya0",
            "faustiand has no job runs and no event telling the app a run failed.",
        ),
    ),
    (
        14,
        "a model the agent does not offer fails the run, never replaced",
        Waiting(
            "ffpya0",
            "a chat starts on its own model with setting_not_offered (options.rs); a job run must fail instead, and there are no job runs yet.",
        ),
    ),
    (
        15,
        "an allowed command passes without a card; one with shell operators and a denied one do not",
        Waiting(
            "ffpya0",
            "faustiand has no job permission policy: no allow or deny rules and no refusal of shell operators.",
        ),
    ),
    (
        16,
        "the record lists every decision and who made it",
        Waiting(
            "ffpya0",
            "faustiand has no run record listing each permission decision with its rule and who made it.",
        ),
    ),
    (
        17,
        "an unlisted command makes the run \"needs you\"",
        Waiting(
            "ffpya0",
            "faustiand has no ask policy for jobs and no needsYou state in a jobs list.",
        ),
    ),
    (
        18,
        "the window is told it needs you",
        Waiting(
            "ffpya0",
            "faustiand has no job run events, so the app is not told that a run needs the user.",
        ),
    ),
    (
        19,
        "the run is a chat every client sees, waiting for permission",
        Waiting(
            "ffpya0",
            "no job run is a hub chat, so chats.list shows no run waiting for permission.",
        ),
    ),
    (
        20,
        "an answer from a chat screen (the phone's path) is taken",
        Waiting(
            "ffpya0",
            "permission.answer answers a chat's question, but no job run's card exists to be answered from a chat screen or the phone.",
        ),
    ),
    (
        21,
        "the answered card let it go on; the unanswered one was rejected after askMinutes",
        Waiting(
            "ffpya0",
            "faustiand has no askMinutes or afterAsk: no unanswered run card is rejected after its time.",
        ),
    ),
    (
        22,
        "the record says who answered: the chat screen, then the timeout",
        Waiting(
            "ffpya0",
            "faustiand has no run decisions saying who made them.",
        ),
    ),
    (
        23,
        "a run that never ends fails at its timeout",
        Waiting(
            "ffpya0",
            "jobs.maxTimeoutMinutes is a limit registry row only: no run fails at its timeout.",
        ),
    ),
    (
        24,
        "the agent was asked to cancel first",
        Waiting(
            "ffpya0",
            "faustiand has no run timeout that asks the agent to cancel before it is killed.",
        ),
    ),
    (
        25,
        "its agent process is gone after the kill wait",
        Waiting(
            "ffpya0",
            "faustiand has no run timeout that kills the agent's process after the wait.",
        ),
    ),
    (
        26,
        "a run is skipped with reason quota when the reading is above the limit",
        Waiting(
            "ffpya0",
            "jobs.minQuotaLeft is a limit registry row only: no run is skipped for quota.",
        ),
    ),
    (
        27,
        "with a fallback account it runs with that one, and says so",
        Waiting(
            "ffpya0",
            "faustiand has no fallbackAccounts and no run record with fallback.",
        ),
    ),
    (
        28,
        "a window's readings replace the old ones",
        Different(
            "no window sends quota readings in v3: the hub keeps what the agent itself says of its rate limit, and a newer reading replaces the old one (crates/faustiand/src/limit.rs an_account_says_what_its_agent_last_said_of_its_rate_limit).",
        ),
    ),
    (
        29,
        "a zero balance does not skip the run: it starts on that account",
        Waiting(
            "ffpya0",
            "there is no job runner to start a run on a zero-balance account.",
        ),
    ),
    (
        30,
        "...on the free DeepSeek model its tool offers (a DeepSeek card never runs another vendor's)",
        Waiting(
            "ffpya0",
            "the chat's balance card offers the agent's free model (balance.rs), but no job run picks it.",
        ),
    ),
    (
        31,
        "with a fallback that has credit, the zero-balance account ranks below it; the record says why",
        Waiting(
            "ffpya0",
            "faustiand has no ranking of accounts for runs and no list of those tried.",
        ),
    ),
    (
        32,
        "a provider's balance error fails the run with a balance reason, not a bare error",
        Waiting(
            "ffpya0",
            "a chat's balance error becomes a balance card (balance.rs a_turn_out_of_balance_shows_a_card_and_goes_on_with_the_free_model_the_agent_offers), but no job run fails with a balance reason.",
        ),
    ),
    (
        33,
        "the window is told why, with the job to run again",
        Waiting(
            "ffpya0",
            "faustiand has no run events, so the app is not told a run failed for balance.",
        ),
    ),
    (
        34,
        "\"run again on a free model\" from the window: the free model, not the job's paid one, and it works",
        Waiting(
            "ffpya0",
            "chat.balanceFree is there for chats (balance.rs), but jobs.run has no freeModel.",
        ),
    ),
    (
        35,
        "\"run with another account\" from the window: that account, this once",
        Waiting(
            "ffpya0",
            "chat.handover is there for chats, but no job runs on another account for once.",
        ),
    ),
    (
        36,
        "from Link a run cannot be changed: no free model is forced there",
        Waiting(
            "ffpya0",
            "there is no jobs.run and no rule that only the app may run with a free model or another account.",
        ),
    ),
    (
        37,
        "a second run of one account waits",
        Waiting(
            "ffpya0",
            "jobs.perAccount is a limit registry row only: no queue makes a second run of one account wait.",
        ),
    ),
    (
        38,
        "a third concurrent run waits",
        Waiting(
            "ffpya0",
            "jobs.maxConcurrent is a limit registry row only: no queue makes a third run wait.",
        ),
    ),
    (
        39,
        "the hub counts the active and waiting runs",
        Waiting(
            "ffpya0",
            "hub.status has no jobs field with active and queued runs.",
        ),
    ),
    (
        40,
        "the waiting runs start when slots free, and all end done",
        Waiting(
            "ffpya0",
            "faustiand has no run queue that starts waiting runs when slots free.",
        ),
    ),
    (
        41,
        "runs of one account never overlapped",
        Waiting(
            "ffpya0",
            "faustiand has no run records showing that one account's runs never overlap.",
        ),
    ),
    (
        42,
        "overlap skip: a second run of a running job is skipped",
        Waiting(
            "ffpya0",
            "faustiand has no rule that skips a second run of a job that is running.",
        ),
    ),
    (
        43,
        "runs.cancel cancels a running run",
        Waiting(
            "ffpya0",
            "faustiand has no runs.cancel: it is only in the op table.",
        ),
    ),
    (
        44,
        "a paused job is skipped",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.pause and no skip for a paused job.",
        ),
    ),
    (
        45,
        "runsPerDay: a run past the day's limit is skipped",
        Waiting("ffpya0", "faustiand has no runsPerDay limit on runs."),
    ),
    (
        46,
        "automatic approval not confirmed in the editor: skipped",
        Waiting(
            "ffpya0",
            "a chat's automatic approval is the app's only and needs confirming (auto_approve.rs), but a job has no automatic approval skipped until confirmed.",
        ),
    ),
    (
        47,
        "confirmed: it runs and its cards are allowed once",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.confirmAuto and no run whose cards are allowed after confirming.",
        ),
    ),
    (
        48,
        "changing its folder needs a new confirmation",
        Waiting(
            "ffpya0",
            "faustiand has no job confirmation tied to the job's folder.",
        ),
    ),
    (
        49,
        "an agent may list jobs, and may not run them while agentsMayRun is off",
        Waiting(
            "ffpya0",
            "an agent has v2's grants (jobs, not jobsAdmin; crates/faustiand/src/mcp.rs), but team.whoami says no mayRunJobs and nothing checks jobs.run's agentsIf.",
        ),
    ),
    (
        50,
        "an agent lists jobs",
        Waiting(
            "ffpya0",
            "the list_jobs tool is missing (crates/faustiand/src/mcp.rs), and the hub socket refuses jobs.list to an agent's process.",
        ),
    ),
    (
        51,
        "an agent's call to create a job is refused",
        Test(
            "crates/faustiand/src/mcp.rs",
            "an_agent_may_what_v2s_table_lets_it_and_nothing_else",
        ),
    ),
    (
        52,
        "an agent cannot change a job",
        Test(
            "crates/faustiand/src/mcp.rs",
            "an_agent_may_what_v2s_table_lets_it_and_nothing_else",
        ),
    ),
    (
        53,
        "run_job is refused while agentsMayRun is off",
        Waiting(
            "ffpya0",
            "jobs.run carries agentsIf mayRunJobs in the op table, but there is no agentsMayRun setting and nothing refuses run_job while it is off.",
        ),
    ),
    (
        54,
        "an agent cannot pause a job",
        Test(
            "crates/faustiand/src/tree.rs",
            "every_op_of_the_table_meets_the_agents_rules_from_an_agents_process_or_an_unknown_one",
        ),
    ),
    (
        55,
        "the agent's MCP tools: list_jobs, job_history, get_run; no run_job, create_job or update_job",
        Waiting(
            "ffpya0",
            "faustiand mcp lists no list_jobs, job_history or get_run (the job tools wait for ffpya0 in crates/faustiand/src/mcp.rs).",
        ),
    ),
    (
        56,
        "with agentsMayRun on, an agent runs a job; its input is wrapped as data",
        Waiting(
            "ffpya0",
            "faustiand has no agentsMayRun and no run_job tool for an agent.",
        ),
    ),
    (
        57,
        "input from an agent reaches the prompt as quoted data",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.run input, and nothing wraps an agent's input as quoted data in the prompt.",
        ),
    ),
    (
        58,
        "an agent in a job's run cannot run jobs",
        Waiting(
            "ffpya0",
            "faustiand has no caller inside a job's run, and nothing refuses jobs.run to an agent running in one.",
        ),
    ),
    (
        59,
        "an outside client without the jobs grant cannot list jobs",
        Waiting(
            "ffpya0",
            "outside clients have the jobs grants but no job tool (mcp_clients.rs): no test refuses list_jobs without the jobs grant.",
        ),
    ),
    (
        60,
        "a job an outside client creates starts disabled",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.create for outside clients, and no rule that their jobs start disabled.",
        ),
    ),
    (
        61,
        "an outside client can never set automatic approval",
        Waiting(
            "ffpya0",
            "faustiand has no rule that a job's automatic approval is the editor's only, refused to outside clients.",
        ),
    ),
    (
        62,
        "faustian job run … --wait --json runs it with no window focused",
        Waiting(
            "zzn1p8",
            "faustian job run is in the CLI's tree (crates/faustian-cli/src/spec.rs) but has no handler, and it needs ffpya0's jobs.run.",
        ),
    ),
    (
        63,
        "faustian jobs --json lists the jobs",
        Waiting(
            "zzn1p8",
            "faustian job list (v2's jobs) has no handler: the CLI cannot list jobs with --json.",
        ),
    ),
    (
        64,
        "a skipped run exits with 7",
        Waiting(
            "zzn1p8",
            "the golden tests map the skipped error to exit 7 only through faustian call; no test runs faustian job run on a paused job.",
        ),
    ),
    (
        65,
        "faustian runs <job> --json lists its runs",
        Waiting(
            "zzn1p8",
            "faustian run list (v2's runs) has no handler: the CLI cannot list a job's runs with --json.",
        ),
    ),
    (
        66,
        "an unknown job exits with 4",
        Waiting(
            "zzn1p8",
            "the golden tests map no-job to exit 4 only through faustian call; no test runs faustian job run on an unknown job.",
        ),
    ),
    (
        67,
        "a viewer tab gets the run whole, then its changes",
        Waiting(
            "ffpya0",
            "faustiand has no job runs to follow: v3's clients follow a chat with chat.subscribe, but no run is a hub chat.",
        ),
    ),
    (
        68,
        "with the window reloaded mid-run, the run goes on and ends done",
        Waiting(
            "ffpya0",
            "faustiand has no job run, so no test shows a run going on and ending done while a client connects again.",
        ),
    ),
    (
        69,
        "the reloaded window follows it again (whole first, with the earlier text)",
        Waiting(
            "ffpya0",
            "faustiand has no job run for a new client to follow again, whole first with the earlier text.",
        ),
    ),
    (
        70,
        "the viewer is told when the run's chat is gone",
        Waiting(
            "ffpya0",
            "faustiand has no run chat whose end is told to its viewers.",
        ),
    ),
    (
        71,
        "jobs.delete removes the file, the history stays",
        Waiting(
            "ffpya0",
            "faustiand has no jobs.delete and no runs history.",
        ),
    ),
    (
        72,
        "the hub log has runs, outcomes and decisions, never the prompt or the reply",
        Waiting(
            "ffpya0",
            "the hub log has no run, outcome or decision lines of jobs, and no test checks that a run's prompt and reply stay out of it.",
        ),
    ),
    (
        73,
        "no real system command ran: only the stand-in, and no keep-awake",
        Waiting(
            "ffpya0",
            "faustiand registers nothing with the system's scheduler (launchd, systemd, Task Scheduler) and keeps nothing awake.",
        ),
    ),
    (
        74,
        "the hub ends once nothing is connected and no run is active",
        Test(
            "crates/faustiand/tests/closing.rs",
            "a_hub_with_only_idle_chats_ends_when_its_last_client_leaves",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_jobs_hub_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=74).collect::<Vec<_>>());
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
