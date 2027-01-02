//! v2's `test/remote-flows.test.js`, check by check, against v3's hub. The oracle counts that file
//! as not equivalent against the Rust hub (testing/oracle/manifest.json): a fake window (`hello
//! role: 'window'`) pairs the phone and answers its approval, and two computers pair through v2's
//! windows (machines-fakes), all of which v3's hub refuses (`bye V3_OWNS`). Against the Rust hub
//! the file stops there, so most of its checks never run. So each of its 10 checks is here as one
//! of:
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names as its run prints them.

/// Where one v2 check stands in v3.
enum Counterpart {
    /// Not in v3 yet ("bekliyor"): the work item and what is missing.
    Waiting(&'static str, &'static str),
}
use Counterpart::*;

/// remote-flows's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "phone access is on, Same Wi-Fi up ",
        Waiting(
            "1kbrgt",
            "faustiand has no phone access switch and no Same Wi-Fi listener: it reports no phone status with addresses.",
        ),
    ),
    (
        2,
        "the phone waits for the user ",
        Waiting(
            "1kbrgt",
            "v3's hub has no phone pairing, so no phone is told to wait (pairWait) while the user is asked.",
        ),
    ),
    (
        3,
        "the windows are told the question is over when the phone leaves ",
        Waiting(
            "1kbrgt",
            "there is no pairing question for a phone, so nothing closes it when the phone leaves before the user answers.",
        ),
    ),
    (
        4,
        "a phone that left is not kept, even when the user says yes late ",
        Waiting(
            "1kbrgt",
            "faustiand keeps no paired phones, so no test checks that a phone gone before a late yes is not kept.",
        ),
    ),
    (
        5,
        "...and no one is told it paired ",
        Waiting(
            "1kbrgt",
            "there is no phone pairing, so no paired notice is sent or held back.",
        ),
    ),
    (
        6,
        "an approved phone is kept ",
        Waiting(
            "1kbrgt",
            "faustiand has no paired-phone store and no phone list, so an approved phone is kept nowhere.",
        ),
    ),
    (
        7,
        "phone access ends when its time is over ",
        Waiting(
            "c436nc",
            "phone access has no time in v3: the remote.expiryHours and remote.whenExpired limit rows (crates/faustiand/src/limits/registry.rs) are read by nothing.",
        ),
    ),
    (
        8,
        "the target saying no ends the pairing at once ",
        Waiting(
            "53q4cd",
            "faustiand serves no machine.add or machine.answer (only in schema/ops.json), so no pairing between two hubs ends at the target's no.",
        ),
    ),
    (
        9,
        "...and the question on the caller's screen is closed ",
        Waiting(
            "53q4cd",
            "there is no machine pairing, so no pairing question (machine.pairAsk) is shown on the caller's screen or closed there.",
        ),
    ),
    (
        10,
        "computer access ends when its time is over ",
        Waiting(
            "2fv6gv",
            "faustiand serves no machine.access and no machines.list: the machines.expiryHours limit row is read by nothing, so computer access has no time to end.",
        ),
    ),
];

/// Every check is in the list once, in order, and each has its reason or its item.
#[test]
fn every_check_of_remote_flows_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=10).collect::<Vec<_>>());
    for (n, name, counterpart) in CHECKS {
        assert!(!name.trim().is_empty(), "check {n} has no name");
        match counterpart {
            Waiting(item, what) => assert!(
                item.len() == 6 && !what.trim().is_empty(),
                "check {n}: no work item or nothing said"
            ),
        }
    }
}
