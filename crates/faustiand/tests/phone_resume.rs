//! v2's `test/phone-resume.test.js`, check by check, against v3's hub. The oracle counts that file
//! as not equivalent against the Rust hub (testing/oracle/manifest.json): it pairs its phone
//! through a fake window (`hello role: 'window'`, pairStart), which v3's hub refuses (`bye
//! V3_OWNS`). Against the Rust hub the file stops there, so most of its checks never run. So each
//! of its 39 checks is here as one of:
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

/// phone-resume's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "the hub says it can resume",
        Waiting(
            "c436nc",
            "v3's hub has no phone endpoint and no phone ready message, so nothing says it can resume (faustiand's welcome features are only [\"page\"]); the phone.resumeBuffer and phone.cidMemory limit rows are read by nothing.",
        ),
    ),
    (
        2,
        "a phone that asks gets a session, new",
        Waiting(
            "c436nc",
            "v3 has no phone sessions and no sid: v3's own clients resume each subscription by {epoch, seq} (crates/faustiand/src/hub.rs subscribe).",
        ),
    ),
    (
        3,
        "what the hub sends unasked is numbered from 1",
        Waiting(
            "c436nc",
            "v3 numbers no session-wide s on what it sends unasked: each stream is numbered on its own (a chat's deltas by its seq, hub events by theirs).",
        ),
    ),
    (
        4,
        "a phone that is away is not counted as connected",
        Waiting(
            "c436nc",
            "v3 counts no phones: hub.status counts clients, and no test checks that a dropped phone is not counted.",
        ),
    ),
    (
        5,
        "coming back with its session resumes it",
        Test(
            "crates/faustian-hub-client/tests/hub.rs",
            "starts_on_demand_calls_subscribes_and_resumes_after_a_drop",
        ),
    ),
    (
        6,
        "nothing the window sent while it was away is lost",
        Test(
            "crates/faustian-hub-client/tests/hub.rs",
            "starts_on_demand_calls_subscribes_and_resumes_after_a_drop",
        ),
    ),
    (
        7,
        "...and nothing comes twice",
        Test(
            "crates/faustian-hub-client/tests/hub.rs",
            "starts_on_demand_calls_subscribes_and_resumes_after_a_drop",
        ),
    ),
    (
        8,
        "the numbers go on from the last one it had, with no gap",
        Test(
            "crates/faustian-hub-client/tests/hub.rs",
            "starts_on_demand_calls_subscribes_and_resumes_after_a_drop",
        ),
    ),
    (
        9,
        "the question asked while it was away is there",
        Waiting(
            "c436nc",
            "no phone gets ask cards; for v3's clients a permission question is a chat item that comes as a delta, but no test drops a connection while one opens and checks that it comes back.",
        ),
    ),
    (
        10,
        "...once",
        Waiting(
            "c436nc",
            "no test checks that a permission question made during a drop comes once after the resume; there is no phone ask path.",
        ),
    ),
    (
        11,
        "a resumed phone is not sent the chat list again",
        Different(
            "v3's answer to events.subscribe always carries the whole chat list, with since and on an exact resume too (crates/faustiand/src/events.rs Events::subscribe); only its reset flag differs.",
        ),
    ),
    (
        12,
        "the chat is still followed, without asking again",
        Different(
            "v3's hub keeps no subscription of a closed connection (crates/faustiand/src/hub.rs closed); the client's link opens each again with since {epoch, seq} (crates/faustian-link/src/client.rs), so the app does not ask again but the link does (faustian-hub-client hub.rs starts_on_demand_calls_subscribes_and_resumes_after_a_drop).",
        ),
    ),
    (
        13,
        "a second connection takes the session over",
        Waiting(
            "c436nc",
            "there is no phone session for a second connection to take over; v3's link leaves its old connection before it dials again, and no test has two connections of one client.",
        ),
    ),
    (
        14,
        "long messages being compressed at the switch: none lost",
        Waiting(
            "c436nc",
            "v3's hub compresses nothing for phones and has no session to switch; no test sends long messages across a switch of connection.",
        ),
    ),
    (
        15,
        "...none twice",
        Waiting(
            "c436nc",
            "nothing compressed is sent, and no test checks for doubles across a switch of connection.",
        ),
    ),
    (
        16,
        "the old connection is closed by the hub",
        Waiting(
            "c436nc",
            "with no phone session, the hub never closes an older connection of the same client.",
        ),
    ),
    (
        17,
        "a message sent again after a drop reaches the chat once",
        Waiting(
            "c436nc",
            "faustiand has no cid, so no request id is kept; v3's link never sends a call again after a drop, it fails with disconnected.",
        ),
    ),
    (
        18,
        "...and the phone gets its answer on the new connection",
        Waiting(
            "c436nc",
            "a call in flight during a drop fails: no answer to it comes on the new connection, as there is no cid to match it to.",
        ),
    ),
    (
        19,
        "...and once more, later: the first answer again",
        Waiting(
            "c436nc",
            "no cid memory: a later repeat of the same cid does not give the first answer again.",
        ),
    ),
    (
        20,
        "another id is another message",
        Waiting(
            "c436nc",
            "no cid: no test checks that another cid is another message.",
        ),
    ),
    (
        21,
        "a request refused is done when its id comes again",
        Waiting(
            "c436nc",
            "no cid memory: nothing forgets a refused request so that it may run when its id comes again.",
        ),
    ),
    (
        22,
        "a failure that may have been done is not done again for the same id",
        Waiting(
            "c436nc",
            "no cid memory: nothing keeps a failure that may have been done from being done again.",
        ),
    ),
    (
        23,
        "the ready says how long ids are remembered",
        Waiting(
            "c436nc",
            "there is no phone ready message with cidFor; the phone.cidMemory row (30 min) is read by nothing.",
        ),
    ),
    (
        24,
        "a permission answer sent twice reaches the window once",
        Waiting(
            "c436nc",
            "no phone askAnswer and no cid: no test sends permission.answer twice with one id and checks that the agent gets it once.",
        ),
    ),
    (
        25,
        "...and both get an answer",
        Waiting(
            "c436nc",
            "no cid: no test checks that both of two repeated permission answers get an ok.",
        ),
    ),
    (
        26,
        "a ping is answered with the last number sent",
        Waiting(
            "c436nc",
            "no phone ping with s: v3's wire answers a ping with a pong carrying only the ping's time (crates/faustian-hub-wire/src/server.rs), not the last seq sent.",
        ),
    ),
    (
        27,
        "more missed than the hub keeps: a new session",
        Waiting(
            "c436nc",
            "no phone session to start anew; for v3's clients a since older than the chat's ring gets a page with reset, but only a reset from a new epoch (a killed hub) is tested, not one past the ring.",
        ),
    ),
    (
        28,
        "...with the open questions again",
        Waiting(
            "c436nc",
            "no phone gets open questions again after a fresh start; no test checks that open permission items come in a reset page.",
        ),
    ),
    (
        29,
        "...and the chat list",
        Waiting(
            "c436nc",
            "no phone session reset; events.subscribe's reset answer carries the list, but it is tested only for a new hub (events.rs the_chat_list_comes_as_events_and_resumes), not for a gap past the ring.",
        ),
    ),
    (
        30,
        "...and its numbers start again",
        Waiting(
            "c436nc",
            "no session numbers to start again: a chat's seq goes on after a reset past the ring and starts again only in a new epoch.",
        ),
    ),
    (
        31,
        "...and the chats it followed are not followed for it any more (it asks again)",
        Different(
            "in v3 a reset subscription stays open: chat.subscribe keeps the subscription when it answers reset (crates/faustiand/src/hub.rs subscribe), so the client goes on getting the chat's deltas (faustian-hub-client hub.rs a_killed_hub_is_started_again_and_the_stream_resets).",
        ),
    ),
    (
        32,
        "what the phone said it had is not kept: asking from before it starts anew",
        Waiting(
            "c436nc",
            "faustiand has no ack: the chat ring keeps its last 2000 deltas whatever a client has seen, and no phone session is dropped.",
        ),
    ),
    (
        33,
        "coming back does not reset the limit of requests",
        Waiting(
            "c436nc",
            "v3's hub has no cap on the number of requests; the phone.rateLimit row is read by nothing, and no test checks that coming back keeps the count.",
        ),
    ),
    (
        34,
        "a phone without sessions gets no session",
        Waiting(
            "c436nc",
            "there is no phone path, with or without resume: no phone ready message to leave sid and resumed out of.",
        ),
    ),
    (
        35,
        "...and its messages carry no numbers",
        Waiting(
            "c436nc",
            "no phone path: no test checks that a phone that does not resume gets messages with no number.",
        ),
    ),
    (
        36,
        "...its updates come as before",
        Waiting(
            "8638q4",
            "there is no path for an older phone app: no test checks that the store's v2 phone app gets a followed chat's updates from v3's hub.",
        ),
    ),
    (
        37,
        "...its answers to questions as before",
        Waiting(
            "8638q4",
            "an older phone's askAnswer reaches no agent: no test runs the v2 phone app's permission card against v3's hub.",
        ),
    ),
    (
        38,
        "...and it is gone once its connection closes",
        Waiting(
            "c436nc",
            "v3 counts no phones (check 4): no test checks that a phone is gone once its connection closes.",
        ),
    ),
    (
        39,
        "the hub logs resumed connections and requests sent again",
        Waiting(
            "c436nc",
            "faustiand writes no log lines of resumed phone connections or requests sent again: it has no phone sessions and no cid.",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_phone_resume_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=39).collect::<Vec<_>>());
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
