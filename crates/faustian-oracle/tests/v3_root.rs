//! v3's hub keeps its data in its own root (`~/.faustian-preview`, or `FAUSTIAN_HOME`), and
//! v2's tests look for the hub in `~/.faustian` (its hub.json, its socket). The oracle gives a
//! non-Node hub `FAUSTIAN_HOME=<the test's home>/.faustian`, so the tests find the hub they
//! started: before it did, every file of the Rust lane said "no hub.json answer".

#[cfg(unix)]
mod common;

#[cfg(not(unix))]
#[test]
fn skipped_on_windows() {
    eprintln!("skipped on Windows: v3_root (the fake hub is a #!/usr/bin/env node script)");
}

#[cfg(unix)]
mod on_unix {
    use super::common::*;
    use faustian_oracle::run::Status;

    /// A v2 test that starts its hub in a home of its own and waits for its hub.json there.
    const FINDS: &str = r#"const { spawn } = require('child_process');
const fs = require('fs'); const os = require('os'); const path = require('path');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'oracle-root-'));
spawn(process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME }, stdio: 'ignore' });
const file = path.join(HOME, '.faustian', 'run', 'hub.json');
const end = Date.now() + 5000;
const t = setInterval(() => {
  if (fs.existsSync(file)) { clearInterval(t); console.log('PASS the hub is where v2 looks'); process.exit(0); }
  if (Date.now() > end) { clearInterval(t); console.log('FAIL no hub.json in ~/.faustian'); process.exit(0); }
}, 50);
"#;

    #[test]
    fn a_v3_hub_is_found_where_v2s_tests_look() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (_, r) = run_with(
            "root-rust",
            "rust",
            "finds.test.js",
            Some("dev"),
            &[("finds.test.js", FINDS)],
            &[("FAKE_V3", "1")],
        );
        let f = &r.files[0];
        assert_eq!((f.passed, f.failed), (1, 0), "{f:?}");
        assert_eq!(f.status, Status::Green, "{f:?}");
        assert!(!f.evidence.answered.is_empty(), "{f:?}");
    }
}
