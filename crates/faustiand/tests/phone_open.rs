//! v2's `test/phone-open.test.js`, check by check, against v3's hub. The oracle counts that file as
//! not equivalent against the Rust hub (testing/oracle/manifest.json): it pairs its phone through a
//! fake window (`hello role: 'window'`, pairStart), which v3's hub refuses (`bye V3_OWNS`). Against
//! the Rust hub the file stops there, so most of its checks never run. So each of its 14 checks is
//! here as one of:
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names as its run prints them.

/// Where one v2 check stands in v3.
enum Counterpart {
    /// Not in v3 yet ("bekliyor"): the work item and what is missing.
    Waiting(&'static str, &'static str),
}
use Counterpart::*;

/// phone-open's checks, numbered as they run.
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
        "a phone that says nothing gets the whole chat in one plain message ",
        Waiting(
            "vax89e",
            "HUB-20: v3's hub has no path yet for a phone that says nothing, so no whole chat goes in one plain message.",
        ),
    ),
    (
        3,
        "a phone that unpacks gets it compressed, and it reads the same ",
        Waiting(
            "vax89e",
            "HUB-20: v3's hub compresses nothing and has no z message for phones that say they unpack.",
        ),
    ),
    (
        4,
        "...several times smaller ",
        Waiting(
            "vax89e",
            "HUB-20: there is no compressed whole-chat path, so no test compares its size with the plain one.",
        ),
    ),
    (
        5,
        "`z` must be true, not anything said ",
        Waiting(
            "vax89e",
            "HUB-20: v3 reads no phone auth and no z flag, so nothing checks that z must be true.",
        ),
    ),
    (
        6,
        "a phone that takes the end first gets two messages ",
        Waiting(
            "vax89e",
            "HUB-20: the old phone path (the chat's end, then the rest) is not in v3's hub yet.",
        ),
    ),
    (
        7,
        "first the chat's last 60 items, as a whole chat ",
        Waiting(
            "vax89e",
            "HUB-20: no phone gets the chat's last 60 items as a whole chat; v3 clients get chat.subscribe's page instead.",
        ),
    ),
    (
        8,
        "then the 240 before them, as a round of changes that says how many go above ",
        Waiting(
            "vax89e",
            "HUB-20: no phone gets the earlier items as a round of changes with earlier: <count>.",
        ),
    ),
    (
        9,
        "the first message is a small part of the whole ",
        Waiting(
            "vax89e",
            "no phone path and no test compares the first message's bytes with the whole chat's; HUB-40 is to record this.",
        ),
    ),
    (
        10,
        "the end first works without compression too ",
        Waiting(
            "vax89e",
            "HUB-20: there is no end-first phone path, compressed or not.",
        ),
    ),
    (
        11,
        "every update says the version of its item kinds ",
        Waiting(
            "vax89e",
            "v3's hub sends no phone updates, so none says ui: 1; HUB-21 keeps the ui-1 path for old hubs on the phone's side.",
        ),
    ),
    (
        12,
        "a short chat comes whole, in one plain message ",
        Waiting(
            "vax89e",
            "HUB-20: there is no phone path, so no test checks that a short chat comes whole, in one plain message.",
        ),
    ),
    (
        13,
        "the hub logs each opening: items, bytes, how long the window took ",
        Waiting(
            "vax89e",
            "the hub logs no chat opening (items, bytes); with no window in v3, a window's time means nothing, and HUB-40 is to record openings.",
        ),
    ),
    (
        14,
        "...and nothing of the chat itself ",
        Waiting(
            "vax89e",
            "the hub logs no chat opening yet (check 13); when it does, nothing of the chat may be in it.",
        ),
    ),
];

/// Every check is in the list once, in order, and each has its reason or its item.
#[test]
fn every_check_of_phone_open_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=14).collect::<Vec<_>>());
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
