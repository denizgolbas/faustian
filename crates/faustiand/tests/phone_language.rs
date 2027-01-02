//! v2's `test/phone-language.test.js`, check by check, against v3's hub. The oracle counts that file as
//! not equivalent against the Rust hub (testing/oracle/manifest.json): the window hands the hub its strings and their tables (`hello role: 'window'`, `strings`, `languages`) and pairs the phone, which v3's hub refuses (`bye V3_OWNS`); its first three checks read v2's own string tables. Against the Rust
//! hub the file waited for its window for good and then ended with exit 0, which the oracle took
//! for green (a false green). So each of its 15 checks is here as one of:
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

/// phone-language's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "the tables are whole: every English key is in the Turkish one",
        Test(
            "crates/fa-ui/src/i18n.rs",
            "both_languages_are_filled_and_trimmed",
        ),
    ),
    (
        2,
        "each table says its language",
        Different(
            "v3's words are one table of keys, each with its Turkish and English (crates/fa-ui/src/i18n.rs Key::tr and Key::en), not one table per language that names its language.",
        ),
    ),
    (
        3,
        "the tables differ where the chat reads them",
        Waiting(
            "1kbrgt",
            "the chat's strings a phone reads (the steer placeholder, Talks With, working) come with the phone; no v3 test checks that they differ between the languages.",
        ),
    ),
    (
        4,
        "the hub gives a pairing link",
        Waiting(
            "1kbrgt",
            "v3's hub has no phone endpoint and no pairing, so it gives no pairing link.",
        ),
    ),
    (
        5,
        "the hub says it knows `lang`",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet: no pairing, no phone ready message and no strings sent to a phone (crates/faustiand has no phone endpoint).",
        ),
    ),
    (
        6,
        "English computer, Turkish phone: Turkish strings",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so nothing picks a phone's strings by its language. The computer's own language is picked by the first part of its name (crates/faustian-app/src/chat.rs language_of).",
        ),
    ),
    (
        7,
        "English computer, English phone: English strings",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so nothing picks a phone's strings by its language. The computer's own language is picked by the first part of its name (crates/faustian-app/src/chat.rs language_of).",
        ),
    ),
    (
        8,
        "a language with a region is taken by its first part",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so nothing picks a phone's strings by its language. The computer's own language is picked by the first part of its name (crates/faustian-app/src/chat.rs language_of).",
        ),
    ),
    (
        9,
        "a language Faustian does not have gets English",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so nothing picks a phone's strings by its language. The computer's own language is picked by the first part of its name (crates/faustian-app/src/chat.rs language_of).",
        ),
    ),
    (
        10,
        "a name that is no language gets English",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so nothing picks a phone's strings by its language. The computer's own language is picked by the first part of its name (crates/faustian-app/src/chat.rs language_of).",
        ),
    ),
    (
        11,
        "a phone that says no language (an older page, the app) gets the computer's strings",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so nothing picks a phone's strings by its language. The computer's own language is picked by the first part of its name (crates/faustian-app/src/chat.rs language_of).",
        ),
    ),
    (
        12,
        "Turkish computer, English phone: English strings",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so nothing picks a phone's strings by its language. The computer's own language is picked by the first part of its name (crates/faustian-app/src/chat.rs language_of).",
        ),
    ),
    (
        13,
        "Turkish computer, a phone that says no language: Turkish strings, as before",
        Waiting(
            "1kbrgt",
            "v3 has no phone yet, so nothing picks a phone's strings by its language. The computer's own language is picked by the first part of its name (crates/faustian-app/src/chat.rs language_of).",
        ),
    ),
    (
        14,
        "a window without the tables: the computer's strings, as before",
        Different(
            "no window gives v3's hub its strings: the hub refuses the window role (bye V3_OWNS), and the app and the hub have their own words (crates/fa-ui/src/i18n.rs).",
        ),
    ),
    (
        15,
        "a window without any strings: none, and the phone still gets `ready`",
        Different(
            "no window gives v3's hub its strings: the hub refuses the window role (bye V3_OWNS), and the app and the hub have their own words (crates/fa-ui/src/i18n.rs).",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_phone_language_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=15).collect::<Vec<_>>());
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
