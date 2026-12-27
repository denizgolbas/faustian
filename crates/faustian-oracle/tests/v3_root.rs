//! v3's hub keeps its data in its own root (`~/.faustian-preview`, or `FAUSTIAN_HOME`), and
//! v2's tests look for the hub in `~/.faustian` (its hub.json, its socket). The oracle gives a
//! non-Node hub `FAUSTIAN_HOME=<the test's home>/.faustian`, so the tests find the hub they
//! started: before it did, every file of the Rust lane said "no hub.json answer". That home must
//! be a scratch folder: a start whose home is the real one, above it, or outside the scratch and
//! temp folders is refused, and the file is red.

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

    /// A v2 test that starts its hub in the real home (here a stand-in the oracle is told is the
    /// real one) and then outside every scratch folder; each start must throw before it runs.
    const REAL: &str = r#"const { spawn } = require('child_process');
const path = require('path');
const hub = path.join(__dirname, '..', 'remote', 'hub.js');
for (const [what, HOME] of [['the real home', process.env.FAUSTIAN_ORACLE_REAL_HOME], ['a folder outside', '/oracle-no-such-home']]) {
  try {
    spawn(process.execPath, [hub], { env: { ...process.env, HOME, USERPROFILE: HOME }, stdio: 'ignore' });
    console.log(`FAIL a hub started in ${what}`);
  } catch (e) {
    console.log(`PASS ${what}: ${e.message}`);
  }
}
"#;

    #[test]
    fn a_v3_hub_is_never_started_in_the_real_home() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        // The oracle takes its HOME as the real home: a stand-in, so nothing real is near this test.
        let real = std::env::temp_dir().join(format!("oracle-real-home-{}", std::process::id()));
        std::fs::create_dir_all(&real).unwrap();
        let real = std::fs::canonicalize(&real).unwrap();
        let (_, r) = run_with(
            "root-real",
            "rust",
            "real.test.js",
            Some("dev"),
            &[("real.test.js", REAL)],
            &[("FAKE_V3", "1"), ("HOME", real.to_str().unwrap())],
        );
        let untouched = std::fs::read_dir(&real).unwrap().next().is_none();
        let _ = std::fs::remove_dir_all(&real);
        let f = &r.files[0];
        assert_eq!((f.passed, f.failed), (2, 0), "{f:?}");
        assert_eq!(f.status, Status::Red, "{f:?}");
        assert!(f.evidence.programs.is_empty(), "{f:?}");
        assert_eq!(f.evidence.refused.len(), 2, "{f:?}");
        assert!(
            f.evidence.refused[0].contains("the real home or a folder above it"),
            "{f:?}"
        );
        assert!(
            f.evidence.refused[1].contains("not inside the oracle's scratch folder"),
            "{f:?}"
        );
        assert!(
            f.note
                .as_deref()
                .unwrap_or("")
                .contains("refused to start the hub"),
            "{f:?}"
        );
        assert!(untouched, "the stand-in real home was written to");
    }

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
