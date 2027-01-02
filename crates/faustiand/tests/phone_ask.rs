//! v2's `test/phone-ask.test.js`, check by check, against v3's hub. The oracle counts that file as
//! not equivalent against the Rust hub (testing/oracle/manifest.json): its two fake windows (`hello
//! role: 'window'`) pair the phone and ask its questions, which v3's hub refuses (`bye V3_OWNS`).
//! Against the Rust hub the file stops there, so most of its checks never run. So each of its 12
//! checks is here as one of:
//! - "bilerek farklı": v3 does it otherwise on purpose, and how;
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names as its run prints them.

/// Where one v2 check stands in v3.
enum Counterpart {
    /// v3 does it otherwise on purpose ("bilerek farklı"): how.
    Different(&'static str),
    /// Not in v3 yet ("bekliyor"): the work item and what is missing.
    Waiting(&'static str, &'static str),
}
use Counterpart::*;

/// phone-ask's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "the hub gives a pairing link ",
        Waiting(
            "1kbrgt",
            "v3's hub has no phone endpoint and no pairing, so it gives no pairing link.",
        ),
    ),
    (
        2,
        "the hub says it knows `ask` ",
        Waiting(
            "1kbrgt",
            "there is no phone ready message, so nothing tells a phone that the hub knows ask (faustiand's welcome features are only [\"page\"]).",
        ),
    ),
    (
        3,
        "the phone is shown the question ",
        Waiting(
            "1kbrgt",
            "no phone path: v3's questions are cards in a chat (crates/faustiand/tests/reach_card.rs), but none is sent to a phone with its text and button words.",
        ),
    ),
    (
        4,
        "Allow on the phone reaches the window that asked ",
        Waiting(
            "1kbrgt",
            "no phone path: no phone answers a card, so no test checks that a phone's Allow reaches the agent's waiting call.",
        ),
    ),
    (
        5,
        "...and no other window ",
        Different(
            "v3's hub serves no windows (a window's hello gets bye V3_OWNS: crates/faustian-hub-wire/tests/wire.rs a_window_or_an_old_protocol_gets_bye_protocol); a question is the hub's own card in a chat, and its answer goes to the agent's waiting call, not to a connection that asked (crates/faustiand/tests/reach_card.rs the_user_is_asked_and_only_the_app_answers_for_an_hour_never_or_for_good).",
        ),
    ),
    (
        6,
        "a question that is over is taken off the phone ",
        Waiting(
            "1kbrgt",
            "no phone path: nothing takes an answered or ended card off a phone.",
        ),
    ),
    (
        7,
        "an answer to a question that is over goes nowhere ",
        Waiting(
            "1kbrgt",
            "no phone path: no test sends a phone's answer to a card that is over and checks that nothing happens.",
        ),
    ),
    (
        8,
        "anything but true is Deny ",
        Waiting(
            "1kbrgt",
            "there is no phone askAnswer, so nothing reads an answer that is not exactly true as Deny.",
        ),
    ),
    (
        9,
        "an answer to a question nobody asked goes nowhere ",
        Waiting(
            "1kbrgt",
            "no phone path: no test sends a phone's answer to an unknown question id and checks that it goes nowhere.",
        ),
    ),
    (
        10,
        "a phone that connects later is shown the open questions ",
        Waiting(
            "1kbrgt",
            "no phone path: no phone that connects later is sent the cards still open.",
        ),
    ),
    (
        11,
        "a closed window's questions are not shown again ",
        Different(
            "in v3 no connection owns a question: a card lives in its chat until it is answered, runs out of time or its chat is closed (crates/faustiand/tests/reach_card.rs a_card_left_unanswered_is_a_no_and_its_chat_says_so, a_chat_only_a_card_holds_is_not_at_work_and_closing_it_takes_the_card_away), and v3 has no windows to close (bye V3_OWNS).",
        ),
    ),
    (
        12,
        "the hub logs who answered, not the question ",
        Waiting(
            "1kbrgt",
            "no phone answers a card, so faustiand writes no log line that a phone answered a question, and no test checks that the question's text stays out of the log.",
        ),
    ),
];

/// Every check is in the list once, in order, and each has its reason or its item.
#[test]
fn every_check_of_phone_ask_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=12).collect::<Vec<_>>());
    for (n, name, counterpart) in CHECKS {
        assert!(!name.trim().is_empty(), "check {n} has no name");
        match counterpart {
            Different(why) => assert!(!why.trim().is_empty(), "check {n}: no reason"),
            Waiting(item, what) => assert!(
                item.len() == 6 && !what.trim().is_empty(),
                "check {n}: no work item or nothing said"
            ),
        }
    }
}
