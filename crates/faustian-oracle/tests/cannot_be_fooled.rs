//! The oracle cannot be fooled about which hub answered. A fake v2 tree (its own tiny runner,
//! a fake `remote/hub.js`) and a fake hub binary drive the real `oracle run`:
//! - a test whose hub is the redirected one and says `node-sea` in hub.json: green;
//! - the same with a hub that says another build: red;
//! - a test that also starts v2's hub through `exec` (a command line the oracle cannot rewrite):
//!   red, even though its checks pass and its other start was redirected.
//!
//! Unix only (the fake hub is a `#!/usr/bin/env node` script); skipped when `node` is missing.

#![cfg(unix)]

use faustian_oracle::manifest::{Entry, Manifest, Role, hash_file};
use faustian_oracle::report::RunResult;
use faustian_oracle::run::Status;
use std::path::{Path, PathBuf};
use std::process::Command;

const RUNNER: &str = r#"// v2's runner shape: run each file, print its output, then one summary line per file.
const { spawn } = require('child_process');
const path = require('path');
(async () => {
  const lines = [];
  for (const f of process.argv.slice(2)) {
    const r = await new Promise((resolve) => {
      let out = '';
      const c = spawn(process.execPath, [f], { env: process.env });
      c.stdout.on('data', (d) => { out += d; });
      c.stderr.on('data', (d) => { out += d; });
      c.on('close', (code) => resolve({ out, code }));
    });
    process.stdout.write(r.out);
    const n = (w) => (r.out.match(new RegExp(`^${w}\\b`, 'gm')) || []).length;
    lines.push(`${r.code === 0 && !n('FAIL') ? 'ok  ' : 'FAIL'} ${path.basename(f)}: ${n('PASS')} passed, ${n('FAIL')} failed, exit ${r.code}, 0s`);
  }
  console.log('\n=== summary');
  for (const l of lines) { console.log(l); }
})();
"#;

// Stands in for v2's hub: it never writes hub.json (as v2's does not).
const V2_HUB: &str = "setTimeout(() => {}, 1500);\n";

const GOOD: &str = r#"const { spawn } = require('child_process');
const fs = require('fs'); const os = require('os'); const path = require('path');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'oracle-fake-'));
spawn(process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME }, stdio: 'ignore' });
setTimeout(() => { console.log('PASS the hub ran'); process.exit(0); }, 1500);
"#;

const BYPASS: &str = r#"const { spawn, exec } = require('child_process');
const fs = require('fs'); const os = require('os'); const path = require('path');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'oracle-fake-'));
const hub = path.join(__dirname, '..', 'remote', 'hub.js');
spawn(process.execPath, [hub], { env: { ...process.env, HOME, USERPROFILE: HOME }, stdio: 'ignore' });
// The second start goes around the redirect: a shell command line.
exec(`"${process.execPath}" "${hub}"`, { env: { ...process.env, HOME, USERPROFILE: HOME } });
setTimeout(() => { console.log('PASS the hub ran'); process.exit(0); }, 1500);
"#;

const FAKE_HUB: &str = r#"#!/usr/bin/env node
// A hub that answers by writing hub.json as faustiand does; FAKE_BUILD picks the build it names.
const fs = require('fs'); const path = require('path');
const run = path.join(process.env.HOME, '.faustian', 'run');
fs.mkdirSync(run, { recursive: true });
fs.writeFileSync(path.join(run, 'hub.json'), JSON.stringify({ v: 1, pid: process.pid, build: process.env.FAKE_BUILD || 'node-sea', state: 'ready' }));
setTimeout(() => {}, 3000);
"#;

fn have_node() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A fake v2 checkout, its manifest and the fake hub; returns (root, manifest, hub).
fn fixture(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("oracle-fool-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let ext = root.join("extension");
    write(&ext.join("test/run.js"), RUNNER);
    write(&ext.join("remote/hub.js"), V2_HUB);
    write(&ext.join("test/good.test.js"), GOOD);
    write(&ext.join("test/bypass.test.js"), BYPASS);
    let hub = root.join("fakehub");
    write(&hub, FAKE_HUB);
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&hub, std::fs::Permissions::from_mode(0o755)).unwrap();
    let files = ["test/good.test.js", "test/bypass.test.js", "test/run.js"]
        .iter()
        .map(|p| Entry {
            path: p.to_string(),
            role: if p.ends_with(".test.js") {
                Role::Hub
            } else {
                Role::Helper
            },
            sha256: hash_file(&ext.join(p)).unwrap(),
        })
        .collect();
    let m = Manifest {
        oracle: 1,
        v2_commit: "0".repeat(40),
        discovered_by: "test".into(),
        files,
        quarantine: vec![],
        registered: vec![],
    };
    let mp = root.join("manifest.json");
    m.save(&mp).unwrap();
    (root, mp, hub)
}

fn run(tag: &str, file: &str, build: Option<&str>) -> (i32, RunResult) {
    let (root, manifest, hub) = fixture(tag);
    let out = root.join("out.json");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_oracle"));
    cmd.args([
        "run",
        "--hub=node",
        &format!("--hub-bin={}", hub.display()),
        &format!("--v2={}", root.display()),
        &format!("--manifest={}", manifest.display()),
        &format!("--logs={}", root.join("logs").display()),
        &format!("--out={}", out.display()),
        file,
    ])
    .env_remove("NODE_OPTIONS");
    match build {
        Some(b) => cmd.env("FAKE_BUILD", b),
        None => cmd.env_remove("FAKE_BUILD"),
    };
    let status = cmd.output().unwrap().status.code().unwrap_or(-1);
    let r: RunResult = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    (status, r)
}

#[test]
fn the_redirected_hub_naming_the_right_build_is_green() {
    if !have_node() {
        eprintln!("skipped: no node");
        return;
    }
    let (code, r) = run("good", "good.test.js", None);
    let f = &r.files[0];
    assert_eq!(f.status, Status::Green, "{f:?}");
    assert_eq!(f.hub_spawns, 1);
    assert!(
        f.evidence.builds().iter().all(|b| *b == "node-sea"),
        "{f:?}"
    );
    assert!(f.evidence.unredirected.is_empty());
    // Green for this file, but the set has two files and one was not run: still exit 1.
    assert_eq!(code, 1);
}

#[test]
fn a_hub_naming_another_build_is_red() {
    if !have_node() {
        eprintln!("skipped: no node");
        return;
    }
    let (code, r) = run("wrong", "good.test.js", Some("v2"));
    let f = &r.files[0];
    assert_eq!(f.status, Status::Red, "{f:?}");
    assert!(f.note.as_deref().unwrap_or("").contains("build"), "{f:?}");
    assert_eq!(
        f.passed, 1,
        "its own checks passed; the oracle still says red"
    );
    assert_eq!(code, 1);
}

#[test]
fn a_start_that_goes_around_the_redirect_is_red() {
    if !have_node() {
        eprintln!("skipped: no node");
        return;
    }
    let (code, r) = run("bypass", "bypass.test.js", None);
    let f = &r.files[0];
    assert_eq!(f.status, Status::Red, "{f:?}");
    assert!(
        f.evidence
            .unredirected
            .iter()
            .any(|u| u.starts_with("exec")),
        "{f:?}"
    );
    assert_eq!(f.passed, 1);
    assert_eq!(code, 1);
}
