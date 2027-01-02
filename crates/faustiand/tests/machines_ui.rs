//! v2's `test/machines-ui.test.js`, check by check, against v3's hub. The oracle counts that file
//! as not equivalent against the Rust hub (testing/oracle/manifest.json): it pairs two computers
//! through v2's real windows and checks v2's own Computers sidebar, menus and words (v2's window
//! protocol, which v3's hub refuses: `bye V3_OWNS`). Against the Rust hub the file stops there, so
//! most of its checks never run. So each of its 46 checks is here as one of:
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

/// machines-ui's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "with no other computer: no chip on the tabs, no computers in the Chats panel",
        Waiting(
            "2fv6gv",
            "v3's app has no computers yet: the rail has only projects and places (crates/faustian-app/tests/drive.rs the_rail_has_the_places_the_projects_the_use_and_the_hub); no test checks that no computer part shows while nothing is paired.",
        ),
    ),
    (
        2,
        "Let Another Computer In copies a pairing link",
        Waiting(
            "53q4cd",
            "faustiand has no machine.accept: the op is in the table (crates/faustian-proto/src/generated/ops.rs), but faustiand handles no machine op, and no Add Computer button is wired in the app.",
        ),
    ),
    (
        3,
        "Add A Computer with the pasted link pairs them; both were asked with the six digits",
        Waiting(
            "53q4cd",
            "faustiand has no machine.add and no machine.answer: no pairing between two hubs and no six-digit question on either side.",
        ),
    ),
    (
        4,
        "the Computers page lists the desktop: online, what each may do",
        Waiting(
            "2fv6gv",
            "v3 has no Computers page, and faustiand answers no machines.list.",
        ),
    ),
    (
        5,
        "the Chats panel gets this computer and the desktop, and was redrawn",
        Waiting(
            "2fv6gv",
            "the rail groups chats by project only: no computers reach the shell page, and nothing redraws on a machines change.",
        ),
    ),
    (
        6,
        "this computer's tabs get the chip with its name",
        Waiting(
            "2fv6gv",
            "the chat head does not show this computer's name as a chip once another computer is paired.",
        ),
    ),
    (
        7,
        "Computers (the Chats panel's monitor icon, the status bar item) brings the sidebar forward",
        Waiting(
            "2fv6gv",
            "v3 has no Computers place on the rail and no computers line in the rail's foot (the design draws one).",
        ),
    ),
    (
        8,
        "the sidebar: this computer first, then the desktop, online, with no chat there yet",
        Waiting(
            "2fv6gv",
            "there is no Computers list with this computer first, then the others with online, what they may do and how many run, and 'no chats' under an empty one.",
        ),
    ),
    (
        9,
        "...its row: a green circle, open, and the menus of an online computer it may not start agents on",
        Waiting(
            "2fv6gv",
            "there is no computer row with an online mark, and no menu that leaves out Start An Agent There without the start grant.",
        ),
    ),
    (
        10,
        "...this computer says whether Computer Access is on",
        Waiting(
            "2fv6gv",
            "faustiand has no machine.access, and no row of this computer says whether Computer Access is on.",
        ),
    ),
    (
        11,
        "the Chats panel shows the desktop's chat under it",
        Waiting(
            "2fv6gv",
            "another computer's chats are listed nowhere: the hub relays no paired computer's chat list.",
        ),
    ),
    (
        12,
        "...and the sidebar, redrawn when the hub said so, under the desktop: the Chats panel's row",
        Waiting(
            "2fv6gv",
            "the hub sends no machines change event (crates/faustiand/src/events.rs), so nothing is redrawn when another computer's chats change.",
        ),
    ),
    (
        13,
        "its row says the name once: the title, then the tool and account, and the project",
        Waiting(
            "2fv6gv",
            "there is no row of another computer's chat with its title once, then its tool and account, and its project.",
        ),
    ),
    (
        14,
        "it opens in a tab titled with the computer",
        Waiting(
            "2fv6gv",
            "another computer's chat cannot be opened in a pane, and no chat head names the computer it runs on.",
        ),
    ),
    (
        15,
        "the tab gets the chat with the computer's chip, and nothing to hand over to or link here",
        Waiting(
            "2fv6gv",
            "there is no page of a remote chat with the computer's chip, no handover accounts and no reach link.",
        ),
    ),
    (
        16,
        "opening it again brings the same tab forward",
        Waiting(
            "2fv6gv",
            "another computer's chat cannot be opened, so nothing shows the same pane when it is opened again.",
        ),
    ),
    (
        17,
        "a click on the chat in the sidebar opens its tab",
        Waiting(
            "2fv6gv",
            "no row of another computer's chat exists to open by a click.",
        ),
    ),
    (
        18,
        "a message from the tab reaches the desktop, and the reply streams into the tab",
        Waiting(
            "2fv6gv",
            "no chat.send reaches a paired computer and no reply comes back: faustiand relays nothing to another computer.",
        ),
    ),
    (
        19,
        "a file of the chat opens read-only from the desktop",
        Waiting(
            "2fv6gv",
            "file.read and file.list are in the op table, but faustiand answers neither: no read-only view of another computer's file.",
        ),
    ),
    (
        20,
        ".env is refused, with a warning",
        Waiting(
            "2fv6gv",
            "machines.denyFiles is applied nowhere: nothing refuses .env with a warning.",
        ),
    ),
    (
        21,
        "an edit's diff opens from what the tab has, both sides read-only",
        Waiting(
            "2fv6gv",
            "nothing opens a remote edit's diff read-only from what the page holds (local chats' diffs are drawn in the chat card).",
        ),
    ),
    (
        22,
        "with See only the laptop's tab is read-only, and says so",
        Waiting(
            "2fv6gv",
            "there is no see-only grant: a remote chat's page has no read-only mode and no banner saying why.",
        ),
    ),
    (
        23,
        "...and What It May Do Here was offered with its four levels, and its agents switch (off)",
        Waiting(
            "2fv6gv",
            "there is no 'what it may do here' choice with four levels and an agents switch: faustiand has no machine.setGrants.",
        ),
    ),
    (
        24,
        "Start Agents, in known projects, saved",
        Waiting(
            "2fv6gv",
            "faustiand has no machine.setGrants and keeps no grants, so there is no start level kept to known projects.",
        ),
    ),
    (
        25,
        "the laptop's sidebar now offers Start An Agent There on the desktop, and says what it may do there",
        Waiting(
            "2fv6gv",
            "no Computers row offers starting an agent there or says what this computer may do there.",
        ),
    ),
    (
        26,
        "New Agent asks where, then which of the desktop's accounts and folders",
        Waiting(
            "2fv6gv",
            "the New Agent dialog offers only this computer as where it runs (drive.rs the_dialog_names_this_computer), no paired one and no accounts or folders of one.",
        ),
    ),
    (
        27,
        "...the accounts say whose usage it is, with what is left, and no folder of theirs",
        Waiting(
            "2fv6gv",
            "no account list comes from another computer: no line saying whose account the use counts against and what is left.",
        ),
    ),
    (
        28,
        "...the agent starts on the desktop and opens here in a tab",
        Waiting(
            "2fv6gv",
            "no agent.start goes to a paired computer, and no chat started there opens in the app.",
        ),
    ),
    (
        29,
        "Turn Off Computer Access on the desktop: the laptop's sidebar shows it offline, grey, since when, with Reconnect",
        Waiting(
            "2fv6gv",
            "there is no Computer Access switch (machine.access), and no row shows a computer offline since when, with Reconnect.",
        ),
    ),
    (
        30,
        "offline: the chip turns grey and the banner says since when",
        Waiting(
            "2fv6gv",
            "no remote chat page exists, so there is no grey chip and no 'offline since' banner.",
        ),
    ),
    (
        31,
        "a message typed then waits in the outbox, and the user is told",
        Waiting(
            "2fv6gv",
            "there is no outbox for another computer (machines.outboxHours is a limit registry row only): nothing holds a message and says it goes when the computer is back.",
        ),
    ),
    (
        32,
        "a card answered then is refused: Desktop is offline",
        Waiting(
            "2fv6gv",
            "no remote permission card exists, so nothing refuses an answer while the other computer is offline.",
        ),
    ),
    (
        33,
        "...and is delivered when the desktop is back",
        Waiting(
            "2fv6gv",
            "there is no outbox, so nothing delivers a held message once when the computer is back.",
        ),
    ),
    (
        34,
        "a chat with no title of its own: the name as the title, said once",
        Waiting(
            "2fv6gv",
            "there is no row of another computer's chat that takes the name as the title, says it once and gives its state badge.",
        ),
    ),
    (
        35,
        "a titled chat: the title, then the name, tool and account; waiting for you is a warning badge",
        Waiting(
            "2fv6gv",
            "there is no row of another computer's chat that gives waiting as a warning badge and puts the name after the chat's own title.",
        ),
    ),
    (
        36,
        "an idle chat wears no badge, an unknown state none either",
        Waiting(
            "2fv6gv",
            "there is no row of another computer's chat that gives no badge to idle or unknown states.",
        ),
    ),
    (
        37,
        "every state badge has its words in English and Turkish",
        Waiting(
            "2fv6gv",
            "v3 has no words for remote chat states yet; v3 writes its words as Turkish and English pairs, but these are not there and no test shows them in both.",
        ),
    ),
    (
        38,
        "outside the app, the version is the extension's",
        Different(
            "v3 has no VS Code extension and no extension package.json: its only UI is its own app, and each binary takes its version from its crate (env!(CARGO_PKG_VERSION)).",
        ),
    ),
    (
        39,
        "in the app, the version is the app's (product.json), as faustian --version says",
        Different(
            "v3 reads no product.json: the app's About gives env!(CARGO_PKG_VERSION) (crates/faustian-app/src/window/menus.rs) and faustian --version its crate's (crates/faustian-cli/tests/run.rs version_answers_without_a_hub).",
        ),
    ),
    (
        40,
        "the Computers page shows the version the other computer runs: the app's",
        Waiting(
            "2fv6gv",
            "there is no Computers page and no machines.list row with the other computer's version.",
        ),
    ),
    (
        41,
        "Rename says a bad name while it is typed (\":\", eight hex digits, empty)",
        Waiting(
            "2fv6gv",
            "faustiand has no machine.rename: no rename box says while typing that a name is bad.",
        ),
    ),
    (
        42,
        "...and a name the hub refuses is said in the user's words",
        Waiting(
            "2fv6gv",
            "there is no rename of a computer, so no refusal of the hub's is put in the user's words.",
        ),
    ),
    (
        43,
        "Rename from the sidebar",
        Waiting(
            "2fv6gv",
            "there is no rename of a paired computer from a Computers row or menu.",
        ),
    ),
    (
        44,
        "Unpair from the Computers page unpairs both",
        Waiting(
            "2fv6gv",
            "faustiand has no machine.revoke: nothing unpairs both sides and takes the computer out of the chat list.",
        ),
    ),
    (
        45,
        "...and the sidebar is empty again, so its welcome shows",
        Waiting(
            "2fv6gv",
            "there is no Computers view whose empty state comes back after the last unpairing (design/app/screens/eslestirme.js is a mockup only).",
        ),
    ),
    (
        46,
        "no secret crossed into the laptop's window",
        Waiting(
            "2fv6gv",
            "there is no remote file read and no denyFiles, so no test shows that a secret in another computer's .env never reaches this app's pages or logs.",
        ),
    ),
];

/// Every check is in the list once, in order, and each has its reason or its item.
#[test]
fn every_check_of_machines_ui_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=46).collect::<Vec<_>>());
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
