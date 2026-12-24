//! The oracle set, pinned in the oracle itself: every (role, path) the manifest must list, no more
//! and no fewer. Taking a file out of testing/oracle/manifest.json (so it is neither run nor
//! hashed) or adding one is red in `verify` until this list is changed too, in a reviewed commit.
//! `oracle discover` prints the list to paste here when the set really changes.

/// v2 commit the list was taken at.
pub const V2_COMMIT: &str = "824d0c72e2be5b9f705423630369596fed6bf4ba";

/// Hub tests in the set.
pub const HUB_TESTS: usize = 29;

pub const FILES: &[(&str, &str)] = &[
    ("hub", "test/agent-browser.test.js"),
    ("hub", "test/cli-audit.test.js"),
    ("hub", "test/cli.test.js"),
    ("hub", "test/devices-hub.test.js"),
    ("hub", "test/jobs-hub.test.js"),
    ("hub", "test/jobs-schedule.test.js"),
    ("hub", "test/link-hub.test.js"),
    ("hub", "test/link-terminal.test.js"),
    ("hub", "test/machines-agents.test.js"),
    ("hub", "test/machines-cli.test.js"),
    ("hub", "test/machines-hub.test.js"),
    ("hub", "test/machines-ui.test.js"),
    ("hub", "test/mcp-agents.test.js"),
    ("hub", "test/mcp-same-work.test.js"),
    ("hub", "test/mcp-server.test.js"),
    ("hub", "test/pair-method.test.js"),
    ("hub", "test/phone-ask.test.js"),
    ("hub", "test/phone-jobs.test.js"),
    ("hub", "test/phone-language.test.js"),
    ("hub", "test/phone-open.test.js"),
    ("hub", "test/phone-projects.test.js"),
    ("hub", "test/phone-resume.test.js"),
    ("hub", "test/remote-flows.test.js"),
    ("hub", "test/remote-paging.test.js"),
    ("hub", "test/remove-phone.test.js"),
    ("hub", "test/start-options.test.js"),
    ("hub", "test/workitems-agents.test.js"),
    ("hub", "test/workitems-close.test.js"),
    ("hub", "test/workitems-hub.test.js"),
    ("helper", "test/run.js"),
    ("helper", "test/fakes.js"),
    ("helper", "test/machines-fakes.js"),
    ("helper", "test/stub-agent.js"),
    ("helper", "test/fixtures/clock-behind.js"),
    ("helper", "../build/frame/faustian-browser.js"),
    ("golden", "test/remote-vectors.json"),
];
