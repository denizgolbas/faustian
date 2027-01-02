//! The CLI lane (rfmv8x): `oracle run --cli-bin=<faustian>` makes a v2 test's
//! `<node> cli/faustian.js …` run that binary with the same arguments, with FAUSTIAN_HOME at the
//! test home's `.faustian` (where v2's CLI finds its hub). A file counts as run against it only
//! when it started the CLI through the oracle; anything else (a shell line, no CLI at all) is in
//! transit, as is a file the Rust CLI fails. The lane exits 0 unless something is red in every lane.

#[cfg(unix)]
mod common;

#[cfg(not(unix))]
#[test]
fn skipped_on_windows() {
    eprintln!("skipped on Windows: cli_lane (the fake CLI is a #!/bin/sh script)");
}

#[cfg(unix)]
mod on_unix {
    use super::common::*;
    use faustian_oracle::report::RunResult;
    use faustian_oracle::run::Status;
    use std::path::Path;
    use std::process::Command;

    /// v2's CLI in the fake tree: says it is v2's.
    const V2_CLI: &str = "console.log('V2-CLI ' + process.argv.slice(2).join(' '));\n";

    /// The Rust CLI stand-in: says who it is, where its data root is, and its arguments.
    const FAKE_CLI: &str = "#!/bin/sh\necho \"RUST-CLI home=$FAUSTIAN_HOME args=$*\"\n";

    /// Runs the CLI as v2's tests do and checks who answered.
    const RUNS_CLI: &str = r#"const { spawn } = require('child_process');
const fs = require('fs'); const os = require('os'); const path = require('path');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'oracle-cli-'));
const c = spawn(process.execPath, [path.join(__dirname, '..', 'cli', 'faustian.js'), 'status', '--json'], { env: { ...process.env, HOME, USERPROFILE: HOME } });
let out = '';
c.stdout.on('data', (d) => { out += d; });
c.on('close', () => {
  const want = `RUST-CLI home=${path.join(HOME, '.faustian')} args=status --json`;
  console.log(out.trim() === want ? 'PASS the Rust CLI ran with the test home' : `FAIL got ${JSON.stringify(out.trim())}`);
  process.exit(0);
});
"#;

    /// Runs v2's CLI through a shell line: the oracle cannot rewrite it.
    const SHELL_CLI: &str = r#"const { exec } = require('child_process');
const path = require('path');
exec(`"${process.execPath}" "${path.join(__dirname, '..', 'cli', 'faustian.js')}" status`, (e, out) => {
  console.log('PASS ran: ' + out.trim());
  process.exit(0);
});
"#;

    /// Starts no CLI at all.
    const NO_CLI: &str = "console.log('PASS nothing to do');\n";

    /// `oracle run --hub=v2 --cli-bin=<fake>` on `file`; returns (exit, result, all output).
    fn cli_run(tag: &str, file: &str, src: &str) -> (i32, RunResult, String) {
        let (root, manifest, _hub) = fixture_with(tag, &[(file, src)]);
        let ext = root.join("extension");
        write(&ext.join("cli/faustian.js"), V2_CLI);
        let cli = root.join("fakecli");
        write(&cli, FAKE_CLI);
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = root.join("out.json");
        let output = Command::new(env!("CARGO_BIN_EXE_oracle"))
            .args([
                "run",
                "--hub=v2",
                &format!("--cli-bin={}", cli.display()),
                &format!("--v2={}", root.display()),
                &format!("--manifest={}", manifest.display()),
                &format!("--logs={}", root.join("logs").display()),
                &format!("--out={}", out.display()),
                file,
            ])
            .env_remove("NODE_OPTIONS")
            .output()
            .unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        let r: RunResult = serde_json::from_str(&text).unwrap();
        let mut all = String::from_utf8_lossy(&output.stdout).to_string();
        all += &String::from_utf8_lossy(&output.stderr);
        all += &logs(&root.join("logs"));
        let _ = std::fs::remove_dir_all(&root);
        (output.status.code().unwrap_or(-1), r, all)
    }

    fn logs(dir: &Path) -> String {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| std::fs::read_to_string(e.path()).unwrap_or_default())
            .collect()
    }

    #[test]
    fn v2s_cli_start_runs_the_rust_cli_with_the_test_home() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (code, r, all) = cli_run("cli-runs", "runs-cli.test.js", RUNS_CLI);
        let f = &r.files[0];
        assert_eq!(f.status, Status::Green, "{f:?}\n{all}");
        assert_eq!((f.passed, f.failed), (1, 0), "{all}");
        assert_eq!(f.evidence.cli.len(), 1, "{f:?}");
        assert!(r.cli_bin.as_deref().is_some_and(|b| b.ends_with("fakecli")));
        assert!(all.contains("CLI lane:"), "{all}");
        assert_ne!(
            code, 1,
            "in transit is not red (the fake tree exits 3: no pinned set): {all}"
        );
    }

    #[test]
    fn a_cli_start_through_a_shell_line_is_in_transit() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (code, r, all) = cli_run("cli-shell", "shell-cli.test.js", SHELL_CLI);
        let f = &r.files[0];
        assert_eq!(f.status, Status::Transit, "{f:?}\n{all}");
        assert!(
            f.note
                .as_deref()
                .is_some_and(|n| n.contains("CLI started without the oracle")),
            "{f:?}"
        );
        assert_ne!(code, 1, "in transit is not red: {all}");
    }

    #[test]
    fn a_file_that_starts_no_cli_is_in_transit() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (code, r, all) = cli_run("cli-none", "no-cli.test.js", NO_CLI);
        let f = &r.files[0];
        assert_eq!(f.status, Status::Transit, "{f:?}\n{all}");
        assert!(
            f.note
                .as_deref()
                .is_some_and(|n| n.contains("started no CLI")),
            "{f:?}"
        );
        assert_ne!(
            code, 1,
            "in transit is not red (the fake tree exits 3: no pinned set): {all}"
        );
    }
}
