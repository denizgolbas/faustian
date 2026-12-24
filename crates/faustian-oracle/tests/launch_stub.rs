//! A test that asks v2's CLI to start Faustian without stubbing the launch itself would open the
//! real app on macOS (`open -b …` ignores HOME). The oracle sets `FAUSTIAN_LAUNCH_COMMAND` to a
//! stub that starts nothing, records the call and fails, and the file goes red with "tried to
//! launch the app". A test that sets its own launch command (as cli.test.js does) is left alone.
//!
//! The fake tests below run the launch command the way v2's CLI does (`/bin/sh -c "$CMD \"$@\""`);
//! nothing real is ever launched. Unix only (the shell form); prints a skip line elsewhere.

#[cfg(unix)]
mod common;

#[cfg(unix)]
const UNSTUBBED: &str = r#"const { spawnSync } = require('child_process');
// As cli/faustian.js launchCommand: the env's FAUSTIAN_LAUNCH_COMMAND through /bin/sh.
const r = spawnSync('/bin/sh', ['-c', `${process.env.FAUSTIAN_LAUNCH_COMMAND} "$@"`, 'sh', '--new-window'], { env: process.env });
console.log('PASS the test itself does not look at the launch result', r.status);
"#;

#[cfg(unix)]
const STUBBED: &str = r#"const { spawnSync } = require('child_process');
const own = `"${process.execPath}" -e "process.exit(0)"`;
const r = spawnSync('/bin/sh', ['-c', `${own} "$@"`, 'sh'], { env: { ...process.env, FAUSTIAN_LAUNCH_COMMAND: own } });
console.log(r.status === 0 ? 'PASS its own fake app ran' : 'FAIL its own fake app');
"#;

#[cfg(unix)]
#[test]
fn a_launch_the_test_did_not_stub_is_red() {
    use common::*;
    use faustian_oracle::run::Status;
    if !have_node() {
        eprintln!("skipped: no node");
        return;
    }
    for lane in ["v2", "node"] {
        let (_, r) = run_with(
            &format!("launch-{lane}"),
            lane,
            "unstubbed.test.js",
            None,
            &[("unstubbed.test.js", UNSTUBBED)],
            &[("FAUSTIAN_LAUNCH_COMMAND", "/usr/bin/false")],
        );
        let f = &r.files[0];
        assert_eq!(f.status, Status::Red, "{lane}: {f:?}");
        assert!(
            f.note
                .as_deref()
                .unwrap_or("")
                .contains("tried to launch the app"),
            "{lane}: {f:?}"
        );
        assert_eq!(f.evidence.launched.len(), 1, "{lane}: {f:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_test_with_its_own_launch_command_is_left_alone() {
    use common::*;
    use faustian_oracle::run::Status;
    if !have_node() {
        eprintln!("skipped: no node");
        return;
    }
    let (_, r) = run_with(
        "launch-own",
        "v2",
        "stubbed.test.js",
        None,
        &[("stubbed.test.js", STUBBED)],
        &[],
    );
    let f = &r.files[0];
    assert_eq!(f.status, Status::Green, "{f:?}");
    assert!(f.evidence.launched.is_empty(), "{f:?}");
}

#[cfg(not(unix))]
#[test]
fn skipped_on_windows() {
    println!("skipped on Windows: launch_stub uses the /bin/sh form of v2's launch command");
}
