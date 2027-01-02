//! v2's `test/remove-phone.test.js`, check by check, against v3's hub. The oracle counts that file
//! as not equivalent against the Rust hub (testing/oracle/manifest.json): it builds v2's own window
//! code (`fakeWindow(..., { ui: true })`, `hello role: 'window'`), which v3's hub refuses (`bye
//! V3_OWNS`). Against the Rust hub the file does not stop: it runs to its end with an empty phone
//! list, so 13 of its checks fail and 3 pass only because nothing happens (nothing is on the page
//! to remove again, no sidebar row, a redraw with nothing changed). Those 3 are not taken as done
//! here either. So each of its 16 checks is here as one of:
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names as its run prints them.

/// Where one v2 check stands in v3.
enum Counterpart {
    /// Not in v3 yet ("bekliyor"): the work item and what is missing.
    Waiting(&'static str, &'static str),
}
use Counterpart::*;

/// remove-phone's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "the hub lists the paired phones ",
        Waiting(
            "1kbrgt",
            "faustiand keeps no paired phones and has no op that lists them (no phone op in schema/ops.json; 'phone list' is only in the CLI spec).",
        ),
    ),
    (
        2,
        "a question asked as an earlier one's time runs out is answered ",
        Waiting(
            "1kbrgt",
            "there is no phone-list op to ask, so no test checks that a phone-list call waiting while an earlier one times out is still answered.",
        ),
    ),
    (
        3,
        "...and so is the next one ",
        Waiting(
            "1kbrgt",
            "there is no phone-list op, so no test checks that the call after that one is answered too.",
        ),
    ),
    (
        4,
        "the window knows both phones ",
        Waiting(
            "2fv6gv",
            "v3's app reads no phone list from the hub and keeps none.",
        ),
    ),
    (
        5,
        "the page lists both phones ",
        Waiting(
            "2fv6gv",
            "v3's app has no Computers page, so no page lists the paired phones.",
        ),
    ),
    (
        6,
        "the user was asked before the phone was removed ",
        Waiting(
            "2fv6gv",
            "there is no Remove for a phone and no confirm card naming it before it is removed.",
        ),
    ),
    (
        7,
        "right after confirming, the phone has left the page ",
        Waiting(
            "2fv6gv",
            "there is no Computers page, so no test checks that a removed phone leaves the page right after the user confirms.",
        ),
    ),
    (
        8,
        "...and the page was drawn again at once ",
        Waiting(
            "2fv6gv",
            "there is no Computers page to redraw at once after a phone is removed.",
        ),
    ),
    (
        9,
        "the hub removed it ",
        Waiting(
            "1kbrgt",
            "faustiand has no phone revoke op and no paired-phone store, so the hub removes nothing.",
        ),
    ),
    (
        10,
        "it does not come back with a reading from before the removal ",
        Waiting(
            "2fv6gv",
            "no phone list exists in the app, so no test checks that a reading started before the removal does not bring the phone back.",
        ),
    ),
    (
        11,
        "a removed phone cannot be removed again (it is not on the page) ",
        Waiting(
            "2fv6gv",
            "no Computers page lists phones, so no test checks that Remove on a phone no longer on the page asks nothing and removes nothing.",
        ),
    ),
    (
        12,
        "the sidebar lists the phone left ",
        Waiting(
            "2fv6gv",
            "v3 has no Computers sidebar or rail place with a Phones group listing the phones left.",
        ),
    ),
    (
        13,
        "the sidebar's Remove: the phone leaves the list at once ",
        Waiting(
            "2fv6gv",
            "there is no Remove on a phone row, so no phone leaves a list at once and nothing is redrawn.",
        ),
    ),
    (
        14,
        "...the sidebar has no phone row left ",
        Waiting(
            "2fv6gv",
            "there is no phone row in any Computers list, so no test checks that none is left after the last phone is removed.",
        ),
    ),
    (
        15,
        "...the hub removed it and it stays gone ",
        Waiting(
            "1kbrgt",
            "faustiand has no phone revoke op and keeps no paired phones, so nothing is removed and nothing checks that it stays gone.",
        ),
    ),
    (
        16,
        "the open page was drawn again when the list changed elsewhere ",
        Waiting(
            "2fv6gv",
            "there is no Computers page, and the hub sends no event when the phone list changes (crates/faustiand/src/events.rs), so no open page is redrawn when a phone is removed elsewhere.",
        ),
    ),
];

/// Every check is in the list once, in order, and each has its reason or its item.
#[test]
fn every_check_of_remove_phone_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=16).collect::<Vec<_>>());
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
