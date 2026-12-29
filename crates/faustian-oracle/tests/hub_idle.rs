//! A test's idle time reaches the hub. v2's tests end their hub soon after the last connection
//! with `FAUSTIAN_HUB_IDLE_MS` (v2's remote/hub.js reads it); v3's faustiand reads no such
//! variable and has the same setting as `--idle-ms N`. The preload gives a non-Node hub the flag;
//! a Node hub reads the variable itself and gets no extra argument. Here a fake test starts its
//! hub with the variable and checks the arguments the fake hub was started with.

#[cfg(unix)]
mod common;

#[cfg(not(unix))]
#[test]
fn skipped_on_windows() {
    eprintln!("skipped on Windows: hub_idle (the fake hub is a #!/usr/bin/env node script)");
}

#[cfg(unix)]
mod on_unix {
    use super::common::*;
    use faustian_oracle::run::FileResult;

    /// Starts remote/hub.js with FAUSTIAN_HUB_IDLE_MS = IDLE_GIVEN (left out when that is empty)
    /// and passes when the hub's arguments are WANT_ARGV.
    const IDLE: &str = r#"const { spawn } = require('child_process');
const fs = require('fs'); const os = require('os'); const path = require('path');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'oracle-idle-'));
const env = { ...process.env, HOME, USERPROFILE: HOME };
if (process.env.IDLE_GIVEN) { env.FAUSTIAN_HUB_IDLE_MS = process.env.IDLE_GIVEN; }
const hub = spawn(process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env, stdio: 'ignore' });
const file = path.join(HOME, '.faustian', 'run', 'argv.json');
const end = Date.now() + 10000;
(function look() {
  if (fs.existsSync(file)) {
    const got = fs.readFileSync(file, 'utf8');
    console.log(got === process.env.WANT_ARGV ? 'PASS the hub got the idle time as its own setting' : `FAIL the hub's arguments: ${got}, wanted ${process.env.WANT_ARGV}`);
    hub.kill(); process.exit(0);
  }
  if (Date.now() > end) { console.log('FAIL the hub never wrote its arguments'); hub.kill(); process.exit(0); }
  setTimeout(look, 20);
})();
"#;

    fn idle_run(tag: &str, kind: &str, given: &str, want: &str) -> FileResult {
        let build = if kind == "rust" { Some("rust") } else { None };
        let (_, r) = run_with(
            tag,
            kind,
            "idle.test.js",
            build,
            &[("idle.test.js", IDLE)],
            &[("IDLE_GIVEN", given), ("WANT_ARGV", want)],
        );
        r.files[0].clone()
    }

    #[test]
    fn a_rust_hub_gets_the_tests_idle_time_as_idle_ms() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let f = idle_run("idle-rust", "rust", "1500", r#"["--idle-ms","1500"]"#);
        assert_eq!((f.passed, f.failed), (1, 0), "{f:?}");
        // No variable, or one v2 would not take as a time: no flag, the hub's own default.
        for (tag, given) in [("idle-none", ""), ("idle-word", "soon"), ("idle-zero", "0")] {
            let f = idle_run(tag, "rust", given, "[]");
            assert_eq!((f.passed, f.failed), (1, 0), "{given:?} {f:?}");
        }
    }

    #[test]
    fn a_node_hub_reads_the_variable_itself_and_gets_no_flag() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let f = idle_run("idle-node", "node", "1500", "[]");
        assert_eq!((f.passed, f.failed), (1, 0), "{f:?}");
    }
}
