//! v2's `test/start-options.test.js`, check by check, against v3's hub. The oracle counts that
//! file as not equivalent against the Rust hub (testing/oracle/manifest.json): its chats are v2's
//! fake window's (v2's window protocol, which v3's hub refuses: `bye V3_OWNS`), and much of it
//! calls v2's window code itself (`applyChoices`, `optionOf`, the DeepSeek rules). So each of its
//! 31 checks is here as one of:
//! - a v3 test that checks the same thing (its file and name, both checked to exist);
//! - "bilerek farklı": v3 does it otherwise on purpose, and how;
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names (`${…}` as v2 wrote
//! them).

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

const OPTIONS: &str = "crates/faustiand/tests/options.rs";
const TEAM_TOOLS: &str = "crates/faustiand/tests/team_tools.rs";
const TEAM_START: &str = "crates/faustiand/tests/team_start.rs";
/// The start's own settings rules' tests.
const HUB_SRC: &str = "crates/faustiand/src/hub.rs";
const ASKED: &str = "a_new_chat_starts_on_the_model_effort_and_mode_asked_for";
const DEFAULT: &str = "a_new_chat_starts_on_its_accounts_default_model_unless_it_asks_for_one";
const SETS: &str =
    "a_team_agent_sets_another_chats_model_and_mode_but_never_one_that_acts_without_asking";
const DEAF: &str = "a_setting_its_agent_never_answers_is_refused_in_time";
const CHILD: &str =
    "an_agent_starts_one_with_its_name_and_settings_never_a_mode_that_acts_without_asking";

/// start-options' checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "applyChoices: model first, then effort, then mode; names and case are taken",
        Waiting(
            "tyoqxi",
            "v3 takes a setting's exact value only (crates/faustiand/src/hub.rs `start_setting`): not its name, and not in another case",
        ),
    ),
    (
        2,
        "an unknown value: refused with the valid values",
        Different(
            "a start is not refused for a value the agent does not offer: the chat starts on its own setting and says so, `setting_not_offered` with the current one (options a_new_chat_starts_on_the_model_effort_and_mode_asked_for); set_chat_option refuses it with the valid ones (team_tools a_team_agent_sets_another_chats_model_and_mode_but_never_one_that_acts_without_asking)",
        ),
    ),
    (
        3,
        "a mode that acts without asking: the user's only",
        Test(OPTIONS, ASKED),
    ),
    (
        4,
        "an option the tool does not have: said",
        Test(TEAM_TOOLS, SETS),
    ),
    (
        5,
        "an agent that does not take the value: said, not claimed",
        Test(TEAM_TOOLS, DEAF),
    ),
    (
        6,
        "optionOf finds an effort by its id when the tool gives no category",
        Test(
            HUB_SRC,
            "an_effort_is_found_by_its_id_when_the_tool_gives_no_category",
        ),
    ),
    (
        7,
        "a session takes its start options before it opens",
        Test(OPTIONS, ASKED),
    ),
    (
        8,
        "the account's default model, for a new chat",
        Test(OPTIONS, DEFAULT),
    ),
    (
        9,
        "...not for a chat continued (it keeps its own)",
        Waiting(
            "tyoqxi",
            "v3 gives an account's default model to a chat it starts (options a_new_chat_starts_on_its_accounts_default_model_unless_it_asks_for_one); no test yet of a chat continued, of a start asking only for a mode, or of a default the tool stopped offering",
        ),
    ),
    (
        10,
        "a start asking only for a mode, with a stale default model: the mode is set, the start not refused",
        Waiting(
            "tyoqxi",
            "v3 gives an account's default model to a chat it starts (options a_new_chat_starts_on_its_accounts_default_model_unless_it_asks_for_one); no test yet of a chat continued, of a start asking only for a mode, or of a default the tool stopped offering",
        ),
    ),
    (
        11,
        "...a default model still offered goes with an asked mode",
        Waiting(
            "tyoqxi",
            "v3 gives an account's default model to a chat it starts (options a_new_chat_starts_on_its_accounts_default_model_unless_it_asks_for_one); no test yet of a chat continued, of a start asking only for a mode, or of a default the tool stopped offering",
        ),
    ),
    (
        12,
        "a default the tool no longer offers: said in the chat, the chat still opens",
        Waiting(
            "tyoqxi",
            "v3 gives an account's default model to a chat it starts (options a_new_chat_starts_on_its_accounts_default_model_unless_it_asks_for_one); no test yet of a chat continued, of a start asking only for a mode, or of a default the tool stopped offering",
        ),
    ),
    (
        13,
        "a DeepSeek chat OpenCode put on Big Pickle runs DeepSeek's free model (${what})",
        Waiting(
            "tyoqxi",
            "v3's free model is the current one if free, then OpenCode's own, then the first free one (crates/faustiand/src/options.rs `free_model`); there is no rule of a vendor's own free model, DeepSeek's or another's",
        ),
    ),
    (
        14,
        "a DeepSeek chat with 0 balance on the paid model goes to the free DeepSeek one",
        Waiting(
            "tyoqxi",
            "v3's free model is the current one if free, then OpenCode's own, then the first free one (crates/faustiand/src/options.rs `free_model`); there is no rule of a vendor's own free model, DeepSeek's or another's",
        ),
    ),
    (
        15,
        "...unless the account has a default model of its own (set after this)",
        Waiting(
            "tyoqxi",
            "v3's free model is the current one if free, then OpenCode's own, then the first free one (crates/faustiand/src/options.rs `free_model`); there is no rule of a vendor's own free model, DeepSeek's or another's",
        ),
    ),
    (
        16,
        "no free DeepSeek model on offer: never another vendor's instead",
        Waiting(
            "tyoqxi",
            "v3's free model is the current one if free, then OpenCode's own, then the first free one (crates/faustiand/src/options.rs `free_model`); there is no rule of a vendor's own free model, DeepSeek's or another's",
        ),
    ),
    (
        17,
        "a DeepSeek chat on DeepSeek's paid model with nothing known against it stays",
        Test(
            "crates/faustiand/tests/balance.rs",
            "a_turn_out_of_balance_shows_a_card_and_goes_on_with_the_free_model_the_agent_offers",
        ),
    ),
    (
        18,
        "a DeepSeek card's free model is DeepSeek's free one",
        Waiting(
            "tyoqxi",
            "v3's free model is the current one if free, then OpenCode's own, then the first free one (crates/faustiand/src/options.rs `free_model`); there is no rule of a vendor's own free model, DeepSeek's or another's",
        ),
    ),
    (
        19,
        "...even when OpenCode fell back to Big Pickle by itself",
        Waiting(
            "tyoqxi",
            "v3's free model is the current one if free, then OpenCode's own, then the first free one (crates/faustiand/src/options.rs `free_model`); there is no rule of a vendor's own free model, DeepSeek's or another's",
        ),
    ),
    (
        20,
        "other cards as before: the first of OpenCode Zen's free ones",
        Test(
            "crates/faustiand/src/options.rs",
            "the_free_model_is_one_the_agent_lists_its_current_one_first_then_opencodes",
        ),
    ),
    (
        21,
        "start_agent on a free DeepSeek model: the first turn already runs on it",
        Test(TEAM_START, CHILD),
    ),
    (
        22,
        "an unknown model: refused with the valid values, and the new chat closed",
        Different(
            "a start_agent with a model the agent does not offer is not refused and its chat not closed: the new chat starts on its own model and says so (`setting_not_offered`), as every start (options a_new_chat_starts_on_the_model_effort_and_mode_asked_for)",
        ),
    ),
    (
        23,
        "a mode that acts without asking cannot be asked for at the start",
        Test(TEAM_START, CHILD),
    ),
    (
        24,
        "model, effort and mode together",
        Test(TEAM_START, CHILD),
    ),
    (
        25,
        "set_chat_option: an agent changes its own model",
        Waiting(
            "g19yb1",
            "set_chat_option takes the caller's own chat (crates/faustiand/src/hub/team_ops.rs `target`: one's own key is let through), but no test: the stand-in agent answers no request while its own tool call runs, so it cannot be set from its own turn",
        ),
    ),
    (
        26,
        "...and the one it started (linked)",
        Test(TEAM_TOOLS, SETS),
    ),
    (27, "...not a chat it may not reach", Test(TEAM_TOOLS, SETS)),
    (
        28,
        "...an unknown value: the valid ones",
        Test(TEAM_TOOLS, SETS),
    ),
    (
        29,
        "...never a mode that acts without asking",
        Test(TEAM_TOOLS, SETS),
    ),
    (30, "...nothing asked: said", Test(TEAM_TOOLS, SETS)),
    (
        31,
        "list_accounts gives the account's default model",
        Test(
            TEAM_TOOLS,
            "a_team_agent_lists_the_accounts_with_their_limits_and_nothing_private",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_start_options_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=31).collect::<Vec<_>>());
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
