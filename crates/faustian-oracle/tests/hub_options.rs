//! A test's own hub options reach the hub. mcp-agents.test.js starts its hub with
//! `NODE_OPTIONS=--require fixtures/clock-behind.js`; the first oracle dropped the whole
//! NODE_OPTIONS for the redirected hub, so that condition was silently off and the file green.
//! Here a fake test asks its hub to load a module that leaves a mark, and checks the mark:
//! - node hub: the option is passed on, the mark is there, green;
//! - rust hub (non-Node): it cannot honour a --require, so the file is "not equivalent", never green.

#[cfg(unix)]
mod common;

#[cfg(not(unix))]
#[test]
fn skipped_on_windows() {
    eprintln!("skipped on Windows: hub_options (the fake hub is a #!/usr/bin/env node script)");
}

#[cfg(unix)]
mod on_unix {
    use super::common::*;
    use faustian_oracle::run::Status;

    const MARK: &str = "require('fs').writeFileSync(require('path').join(process.env.HOME, 'mark'), String(process.pid));\n";

    const ASKS: &str = r#"const { spawn } = require('child_process');
const fs = require('fs'); const os = require('os'); const path = require('path');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'oracle-opt-'));
const mark = path.join(__dirname, 'mark.js').replace(/\\/g, '/');
spawn(process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, NODE_OPTIONS: `${process.env.NODE_OPTIONS || ''} --require "${mark}"`.trim() }, stdio: 'ignore' });
setTimeout(() => {
  console.log(fs.existsSync(path.join(HOME, 'mark')) ? 'PASS the hub loaded what the test asked for' : 'FAIL the hub did not load the test\'s --require');
  process.exit(0);
}, 1500);
"#;

    #[test]
    fn a_node_hub_gets_the_tests_own_node_options() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (_, r) = run_with(
            "opt-node",
            "node",
            "asks.test.js",
            None,
            &[("asks.test.js", ASKS), ("mark.js", MARK)],
            &[],
        );
        let f = &r.files[0];
        assert_eq!(f.status, Status::Green, "{f:?}");
        assert_eq!((f.passed, f.failed), (1, 0), "{f:?}");
    }

    #[test]
    fn a_non_node_hub_is_not_equivalent_never_green() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (_, r) = run_with(
            "opt-rust",
            "rust",
            "asks.test.js",
            Some("rust"),
            &[("asks.test.js", ASKS), ("mark.js", MARK)],
            &[],
        );
        let f = &r.files[0];
        assert_eq!(f.status, Status::Transit, "{f:?}");
        assert!(
            f.note.as_deref().unwrap_or("").contains("not equivalent"),
            "{f:?}"
        );
        assert!(!f.evidence.not_equivalent.is_empty(), "{f:?}");
    }
}
