//! v2's `test/remote-paging.test.js`, check by check, against v3's hub. The oracle counts that file as
//! not equivalent against the Rust hub (testing/oracle/manifest.json): its chats are a stub window's, which the hub asks for a chat's end and pages (`hello role: 'window'`), and v3's hub refuses that role (`bye V3_OWNS`); its first sixteen checks call v2's own pages and cache modules, not the hub. Against the Rust
//! hub the file waited for its window for good and then ended with exit 0, which the oracle took
//! for green. So each of its 42 checks is here as one of:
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

/// remote-paging's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "the window answers a chat's end in well under 200 ms",
        Waiting(
            "vax89e",
            "no v3 test times a long chat's end; with no window, the hub builds the page from its own items (crates/faustiand/src/chats.rs Chat::page), and HUB-40's phone-open-1800 scenario is to measure it.",
        ),
    ),
    (
        2,
        "...with its last 80 items, the whole order and how many it leaves out",
        Waiting(
            "53gdeb",
            "chat.subscribe gives the last items (at most 200) with total, first and nextBefore (crates/faustiand/src/chats.rs), but no test checks that page on a long chat.",
        ),
    ),
    (
        3,
        "...a small part of the whole chat",
        Waiting(
            "vax89e",
            "no v3 test compares the size of a chat's end with the whole chat; HUB-40 is to record the first chat.subscribe's size.",
        ),
    ),
    (
        4,
        "a page: the 100 items just before the one given, oldest first",
        Test(
            "crates/faustiand/src/chats.rs",
            "chat_page_reads_before_after_and_around",
        ),
    ),
    (
        5,
        "the first page ends at the chat's start",
        Test(
            "crates/faustiand/src/chats.rs",
            "chat_page_reads_before_after_and_around",
        ),
    ),
    (
        6,
        "an item the chat no longer has gives no page",
        Different(
            "v3 pages by item number, never reused within an epoch, not by id: chat.page's before is kept to the chat's length (crates/faustiand/src/chats.rs page_at), so no item is gone; a page of another epoch is refused by the pane.",
        ),
    ),
    (
        7,
        "the count asked is kept between 1 and 200",
        Waiting(
            "53gdeb",
            "the hub keeps chat.page's limit to 1..200 (100 when not given) and chat.subscribe's tail to at most 200 (crates/faustiand/src/hub.rs), but no test checks either bound.",
        ),
    ),
    (
        8,
        "long items: a part stops at about half a megabyte",
        Waiting(
            "drtzqw",
            "v3 bounds a page by its count only, with no byte limit per page; the light form (long bodies left out) is planned, and today the hub only echoes `form`.",
        ),
    ),
    (
        9,
        "...and a single item longer than that still comes",
        Waiting(
            "53gdeb",
            "chat.body, which gives the rest of a long item the light form cuts, is not served yet; no test sends one very long item through a page.",
        ),
    ),
    (
        10,
        "cache: a chat's end is kept as it came",
        Waiting(
            "vax89e",
            "v3 has no chat cache of a phone's yet: it comes with the phone app's paging (HUB-21).",
        ),
    ),
    (
        11,
        "...pages and rounds of changes go on top of it",
        Waiting(
            "vax89e",
            "v3 has no chat cache of a phone's yet: it comes with the phone app's paging (HUB-21).",
        ),
    ),
    (
        12,
        "...a chat's end that comes again keeps the earlier items it had",
        Different(
            "a v3 client that comes back does not get the chat's end again: it subscribes with since {epoch, seq} and the hub replays only the deltas it missed (crates/faustiand/src/hub.rs subscribe).",
        ),
    ),
    (
        13,
        "...and holds only a chat's last items",
        Waiting(
            "vax89e",
            "the chat pane keeps every item it gets; HUB-22 asks the island to hold at most 300 items of a 5,000-item chat.",
        ),
    ),
    (
        14,
        "...a whole chat replaces it",
        Waiting(
            "vax89e",
            "a new page after a reset or another epoch replaces the pane's model, but no test checks that what was held before is gone.",
        ),
    ),
    (
        15,
        "...and only the chats opened last are kept",
        Waiting(
            "vax89e",
            "v3 has no cache of the chats opened last: it comes with the phone app's paging (HUB-21).",
        ),
    ),
    (
        16,
        "...an unknown chat gives nothing",
        Waiting(
            "vax89e",
            "v3 has no client-side chat cache to look up yet: it comes with the phone app's paging (HUB-21).",
        ),
    ),
    (
        17,
        "the hub gives a pairing link",
        Waiting(
            "1kbrgt",
            "v3's hub has no phone endpoint and no pairing, so it gives no pairing link.",
        ),
    ),
    (
        18,
        "an older page still gets the whole chat: its end, then the rest",
        Waiting(
            "vax89e",
            "HUB-20, the old phone path (the last 60 items, then chunks of 200 from the hub's store): v3's hub has no phone path yet.",
        ),
    ),
    (
        19,
        "the hub says it serves pages of earlier items",
        Waiting(
            "53gdeb",
            "faustiand's welcome says features [\"page\"] (crates/faustiand/src/daemon.rs), but no test checks it, and there is no phone ready message.",
        ),
    ),
    (
        20,
        "a paging phone gets one message: the chat's end",
        Waiting(
            "vax89e",
            "v3 has no phone connection; for v3 clients chat.subscribe answers with one page and then deltas only, but no test opens a long chat and checks that one page comes.",
        ),
    ),
    (
        21,
        "...its last 80 items, the whole order, and how many are left out",
        Waiting(
            "vax89e",
            "no phone gets a chat's end yet (HUB-21), and the hub's own page of a long chat is untested too (check 2).",
        ),
    ),
    (
        22,
        "...the window was asked for the end only, never for the whole chat",
        Different(
            "there is no window to ask: v3's hub refuses the window role (bye V3_OWNS) and reads the chat's items from its own store (crates/faustiand/src/chats.rs Chat::page).",
        ),
    ),
    (
        23,
        "...the first item comes within a second",
        Waiting(
            "vax89e",
            "no phone path and no timing test: HUB-20 asks for the first frame within 0.2 s of hub time for a 1,800-item chat.",
        ),
    ),
    (
        24,
        "...after a small part of the bytes an older page waits for",
        Waiting(
            "vax89e",
            "no test compares the bytes of a paged opening with a whole-chat opening; HUB-40 is to record this.",
        ),
    ),
    (
        25,
        "nothing more comes until the phone asks",
        Waiting(
            "vax89e",
            "after its page chat.subscribe sends only deltas, but no test checks that nothing more comes for an idle chat, and there is no phone path.",
        ),
    ),
    (
        26,
        "pages of 100 lead back to the chat's start",
        Waiting(
            "53gdeb",
            "no test walks chat.page {before: nextBefore} from a long chat's end back to its start; the unit test covers one page only.",
        ),
    ),
    (
        27,
        "...together with the end they are the whole chat, in order, each item once",
        Waiting(
            "53gdeb",
            "no test checks that the end and every earlier page give each item once and in order.",
        ),
    ),
    (
        28,
        "...a page comes quickly",
        Waiting(
            "vax89e",
            "no timing test of chat.page on a long chat; HUB-40 is to measure it.",
        ),
    ),
    (
        29,
        "...as a reply, not pushed as updates",
        Waiting(
            "53gdeb",
            "chat.page's page is its reply (crates/faustiand/src/hub.rs), but no test checks that a page sends no chat.delta to the chat's subscribers.",
        ),
    ),
    (
        30,
        "a page before an item the chat no longer has: an error, no items",
        Different(
            "v3 pages by item number with before kept to the chat's length (crates/faustiand/src/chats.rs page_at), so there is no gone item and no such error.",
        ),
    ),
    (
        31,
        "pages are reading: forty quick ones are not refused as too many requests",
        Different(
            "v3's hub has no cap on the number of requests: its wire caps only bytes and slowness (crates/faustian-hub-wire server.rs), so quick chat.page calls are never refused as too many.",
        ),
    ),
    (
        32,
        "an older window: the phone still gets the chat's end only",
        Different(
            "there are no windows, old or new: the hub owns the chats and refuses v2's window role (bye V3_OWNS).",
        ),
    ),
    (
        33,
        "...the hub asked for `tail`, then the whole chat",
        Different(
            "the hub asks no window for tail or full: it reads its own store (crates/faustiand/src/chats.rs).",
        ),
    ),
    (
        34,
        "...and pages of it, the same as from a newer window",
        Different(
            "every page comes from the hub's own store the same way: there is no window build to differ.",
        ),
    ),
    (
        35,
        "compressing a whole chat does not hold up the hub",
        Waiting(
            "vax89e",
            "HUB-20: compression off the hub's thread for old phones; v3's hub compresses nothing today and has no old-phone path.",
        ),
    ),
    (
        36,
        "...and the compressed chat arrives whole",
        Waiting(
            "vax89e",
            "HUB-20: there is no compressed whole-chat path for old phones yet.",
        ),
    ),
    (
        37,
        "a phone that says nothing gets the whole chat in one plain message",
        Waiting(
            "vax89e",
            "HUB-20: there is no path yet for a phone that says nothing.",
        ),
    ),
    (
        38,
        "the hub logs each opening: how long the window took, the bytes, and how long until the first item went",
        Waiting(
            "vax89e",
            "the hub logs no chat opening (its bytes, the time to its first item); with no window, a window's time means nothing in v3.",
        ),
    ),
    (
        39,
        "...a paged opening says how much it sent of how much",
        Waiting(
            "vax89e",
            "no log line says how many items a paged opening sent of how many; HUB-40 is to record openings.",
        ),
    ),
    (
        40,
        "...and its window answered in under 200 ms",
        Different(
            "there is no window to answer: the hub builds the end from its own items in memory (crates/faustiand/src/chats.rs Chat::page).",
        ),
    ),
    (
        41,
        "...pages are logged too",
        Waiting("vax89e", "the hub does not log chat.page calls."),
    ),
    (
        42,
        "...and nothing of the chat itself",
        Waiting(
            "vax89e",
            "the hub logs no chat opening yet (check 38); when it does, nothing of the chat may be in it.",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_remote_paging_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=42).collect::<Vec<_>>());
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
