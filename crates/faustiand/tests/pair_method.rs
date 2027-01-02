//! v2's `test/pair-method.test.js`, check by check, against v3's hub. The oracle counts that file
//! as not equivalent against the Rust hub (testing/oracle/manifest.json): a fake window (`hello
//! role: 'window'`) asks the hub for each pairing code, which v3's hub refuses (`bye V3_OWNS`).
//! Against the Rust hub the file stops there, so most of its checks never run. So each of its 8
//! checks is here as one of:
//! - "bekliyor": not in v3 yet, and the work item it waits for.
//!
//! [`CHECKS`] is the list, in the v2 file's order, with v2's check names as its run prints them.

/// Where one v2 check stands in v3.
enum Counterpart {
    /// Not in v3 yet ("bekliyor"): the work item and what is missing.
    Waiting(&'static str, &'static str),
}
use Counterpart::*;

/// pair-method's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "Same Wi-Fi is up ",
        Waiting(
            "1kbrgt",
            "faustiand has no Same Wi-Fi listener for phones and reports no addresses.",
        ),
    ),
    (
        2,
        "a code for any way carries the addresses that are up, and says no way was chosen ",
        Waiting(
            "k1szsc",
            "there is no phone pairing code, so none carries the addresses that are up or says no way was chosen.",
        ),
    ),
    (
        3,
        "a code for Same Wi-Fi carries its addresses and names the way ",
        Waiting(
            "k1szsc",
            "there is no way (route) to ask a pairing code for, so no code carries only Same Wi-Fi's addresses and names it.",
        ),
    ),
    (
        4,
        "...and opens the computer's own page, not the web page ",
        Waiting(
            "k1szsc",
            "there is no Same Wi-Fi pairing code, so none opens the computer's own page instead of the web page.",
        ),
    ),
    (
        5,
        "each code is new ",
        Waiting(
            "1kbrgt",
            "v3's hub makes no pairing codes, so nothing checks that each is new.",
        ),
    ),
    (
        6,
        "a code for a way that is not up carries no address ",
        Waiting(
            "k1szsc",
            "there are no routes to choose (Cloudflare among them), so no code for a way that is not up is made without addresses.",
        ),
    ),
    (
        7,
        "a way the hub does not know counts as any way ",
        Waiting(
            "k1szsc",
            "there is no route choice for pairing, so an unknown way is not taken as any way.",
        ),
    ),
    (
        8,
        "the log says which way a code was for ",
        Waiting(
            "k1szsc",
            "faustiand writes no pairing-started log line, with or without the way it was for.",
        ),
    ),
];

/// Every check is in the list once, in order, and each has its reason or its item.
#[test]
fn every_check_of_pair_method_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=8).collect::<Vec<_>>());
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
