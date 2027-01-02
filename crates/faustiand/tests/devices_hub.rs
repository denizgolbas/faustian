//! v2's `test/devices-hub.test.js`, check by check, against v3's hub. The oracle counts that file
//! as not equivalent against the Rust hub (testing/oracle/manifest.json): it asks the hub for
//! devices through a fake window (`hello role: 'window'`), which v3's hub refuses (`bye V3_OWNS`).
//! Against the Rust hub the file stops there, so most of its checks never run. So each of its 13
//! checks is here as one of:
//! - a v3 test that checks the same thing (its file and name, both checked to exist; a `.js`
//!   file's test is a node:test `test('<name>'`);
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

/// devices-hub's checks, numbered as they run.
const CHECKS: &[(u32, &str, Counterpart)] = &[
    (
        1,
        "the hub says it has the device service ",
        Different(
            "v3's hub serves no windows: a window's hello gets bye V3_OWNS (crates/faustian-hub-wire/src/server.rs); the app calls the ops of the shared table, and the welcome's features are only page (crates/faustiand/src/daemon.rs).",
        ),
    ),
    (
        2,
        "the hub says when its code was written, for a newer build to replace it ",
        Waiting(
            "nn6yff",
            "v3's welcome carries the hub's version, build and schema hash (crates/faustiand/src/daemon.rs), but nothing replaces a running hub of an older build with a newer one (HUB-29, in-place upgrade), and no test checks it.",
        ),
    ),
    (
        3,
        "a window lists devices through the hub ",
        Waiting(
            "va2qqd",
            "faustiand serves no devices.list: the op is only in the generated table (schema/hub/ops/devices.json).",
        ),
    ),
    (
        4,
        "runtimes and device types ",
        Waiting(
            "va2qqd",
            "faustiand serves no runtimes.list, so no runtimes and device types come back.",
        ),
    ),
    (
        5,
        "run configurations through the hub ",
        Waiting(
            "va2qqd",
            "faustiand serves no runs.configs, so no run configurations are read from a project's package.json.",
        ),
    ),
    (
        6,
        "errors come back as errors ",
        Waiting(
            "va2qqd",
            "faustiand serves no device.erase (window_kinds.rs lists it as Later), so no 'no device named' error comes back for an unknown device.",
        ),
    ),
    (
        7,
        "unknown device operations are refused ",
        Test(
            "crates/faustiand/tests/link_hub.rs",
            "an_operation_the_table_lacks_is_refused_by_name",
        ),
    ),
    (
        8,
        "runs and Metro servers listed ",
        Waiting(
            "va2qqd",
            "faustiand serves no runs.list, so no runs and Metro servers are listed.",
        ),
    ),
    (
        9,
        "device operations in Link's table ",
        Test(
            "schema/tools/ops-parity.test.js",
            "the same ops, in the same order",
        ),
    ),
    (
        10,
        "erase and delete are marked destructive and always confirmed ",
        Test(
            "schema/tools/ops-parity.test.js",
            "every op: the same grant, tool, agents, agentsIf, agentGrant, flags and description",
        ),
    ),
    (
        11,
        "an agent without the devices grant is refused ",
        Test(
            "crates/faustiand/src/tree.rs",
            "every_op_of_the_table_meets_the_agents_rules_from_an_agents_process_or_an_unknown_one",
        ),
    ),
    (
        12,
        "an agent's command may ask to see a device (it waits for it to run) ",
        Waiting(
            "va2qqd",
            "faustiand serves no device.surface, so an agent cannot ask to see a device and nothing waits for it to run.",
        ),
    ),
    (
        13,
        "the user's terminal has the devices grant ",
        Test(
            "crates/faustiand/tests/link_hub.rs",
            "a_local_client_is_the_users_terminal_and_says_its_grants",
        ),
    ),
];

/// Every check is in the list once, in order, and each test it names is there.
#[test]
fn every_check_of_devices_hub_has_its_v3_counterpart_or_a_reason() {
    let nums: Vec<u32> = CHECKS.iter().map(|c| c.0).collect();
    assert_eq!(nums, (1..=13).collect::<Vec<_>>());
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (n, name, counterpart) in CHECKS {
        assert!(!name.trim().is_empty(), "check {n} has no name");
        match counterpart {
            Test(file, test) => {
                let text = std::fs::read_to_string(repo.join(file))
                    .unwrap_or_else(|e| panic!("check {n}: {file}: {e}"));
                assert!(
                    text.contains(&format!("fn {test}("))
                        || (file.ends_with(".js") && text.contains(&format!("test('{test}'"))),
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
