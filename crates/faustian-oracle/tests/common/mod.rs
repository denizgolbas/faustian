//! A fake v2 tree (its own tiny runner, a fake `remote/hub.js`) and a fake hub binary, for
//! driving the real `oracle run` in tests. Unix only (the fake hub is a `#!/usr/bin/env node`
//! script); callers skip when `node` is missing.
#![allow(dead_code)]

use faustian_oracle::manifest::{Entry, Manifest, Role, hash_file};
use faustian_oracle::report::RunResult;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const RUNNER: &str = r#"// v2's runner shape: run each file, print its output, then one summary line per file.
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
pub const V2_HUB: &str = "setTimeout(() => {}, 1500);\n";

pub const GOOD: &str = r#"const { spawn } = require('child_process');
const fs = require('fs'); const os = require('os'); const path = require('path');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'oracle-fake-'));
spawn(process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME }, stdio: 'ignore' });
setTimeout(() => { console.log('PASS the hub ran'); process.exit(0); }, 1500);
"#;

pub const BYPASS: &str = r#"const { spawn, exec } = require('child_process');
const fs = require('fs'); const os = require('os'); const path = require('path');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'oracle-fake-'));
const hub = path.join(__dirname, '..', 'remote', 'hub.js');
spawn(process.execPath, [hub], { env: { ...process.env, HOME, USERPROFILE: HOME }, stdio: 'ignore' });
// The second start goes around the redirect: a shell command line.
exec(`"${process.execPath}" "${hub}"`, { env: { ...process.env, HOME, USERPROFILE: HOME } });
setTimeout(() => { console.log('PASS the hub ran'); process.exit(0); }, 1500);
"#;

pub const FAKE_HUB: &str = r#"#!/usr/bin/env node
// A hub that answers by writing hub.json as faustiand does; FAKE_BUILD picks the build it names.
// FAKE_V3: its data root is v3's, FAUSTIAN_HOME or else ~/.faustian-preview (faustian-hub-life).
// The arguments it was started with go in run/argv.json, beside hub.json: whole, by a rename,
// since a test reads it as soon as it is there. Started with `mcp`, it is the MCP server instead.
const fs = require('fs'); const path = require('path');
const root = process.env.FAKE_V3 ? process.env.FAUSTIAN_HOME || path.join(process.env.HOME, '.faustian-preview') : path.join(process.env.HOME, '.faustian');
const run = path.join(root, 'run');
fs.mkdirSync(run, { recursive: true });
fs.writeFileSync(path.join(run, 'argv.json.part'), JSON.stringify(process.argv.slice(2)));
fs.renameSync(path.join(run, 'argv.json.part'), path.join(run, 'argv.json'));
// Started as the MCP server (`<hub> mcp`): the variables that say who it serves, in mcp.json.
if (process.argv[2] === 'mcp') {
  const keys = ['FAUSTIAN_TEAM_TOKEN', 'FAUSTIAN_TEAM_ADDRESS', 'FAUSTIAN_CHAT_TOKEN', 'FAUSTIAN_MCP_TOKEN', 'FAUSTIAN_HOME', 'NODE_OPTIONS'];
  fs.writeFileSync(path.join(run, 'mcp.json.part'), JSON.stringify(Object.fromEntries(keys.map((k) => [k, process.env[k] === undefined ? null : process.env[k]]))));
  fs.renameSync(path.join(run, 'mcp.json.part'), path.join(run, 'mcp.json'));
  process.exit(0);
}
fs.writeFileSync(path.join(run, 'hub.json'), JSON.stringify({ v: 1, pid: process.pid, build: process.env.FAKE_BUILD || 'node-sea', state: 'ready' }));
setTimeout(() => {}, 3000);
"#;

pub fn have_node() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

pub fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A fake v2 checkout, its manifest and the fake hub; returns (root, manifest, hub).
pub fn fixture(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    fixture_with(tag, &[])
}

/// As `fixture`, plus extra hub test files (`name`, source).
pub fn fixture_with(tag: &str, extra: &[(&str, &str)]) -> (PathBuf, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("oracle-fool-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let ext = root.join("extension");
    write(&ext.join("test/run.js"), RUNNER);
    write(&ext.join("remote/hub.js"), V2_HUB);
    write(&ext.join("test/good.test.js"), GOOD);
    write(&ext.join("test/bypass.test.js"), BYPASS);
    for (name, src) in extra {
        write(&ext.join("test").join(name), src);
    }
    let hub = root.join("fakehub");
    write(&hub, FAKE_HUB);
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&hub, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut paths: Vec<String> = ["test/good.test.js", "test/bypass.test.js", "test/run.js"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    paths.extend(extra.iter().map(|(n, _)| format!("test/{n}")));
    let files = paths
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
        not_equivalent: vec![],
    };
    let mp = root.join("manifest.json");
    m.save(&mp).unwrap();
    (root, mp, hub)
}

pub fn run(tag: &str, file: &str, build: Option<&str>) -> (i32, RunResult) {
    run_with(tag, "node", file, build, &[], &[])
}

/// `oracle run --hub=<hub>` on one file of a fake tree with `extra` files and `env` set.
pub fn run_with(
    tag: &str,
    hub_kind: &str,
    file: &str,
    build: Option<&str>,
    extra: &[(&str, &str)],
    env: &[(&str, &str)],
) -> (i32, RunResult) {
    let (status, r, _) = run_with_output(tag, hub_kind, file, build, extra, env);
    (status, r)
}

/// As `run_with`, plus everything the run wrote: the oracle's own output, the result file and
/// every log (the test's output, the preload's log), one text.
pub fn run_with_output(
    tag: &str,
    hub_kind: &str,
    file: &str,
    build: Option<&str>,
    extra: &[(&str, &str)],
    env: &[(&str, &str)],
) -> (i32, RunResult, String) {
    let (root, manifest, hub) = fixture_with(tag, extra);
    let out = root.join("out.json");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_oracle"));
    cmd.args([
        "run",
        &format!("--hub={hub_kind}"),
        &format!("--hub-bin={}", hub.display()),
        &format!("--v2={}", root.display()),
        &format!("--manifest={}", manifest.display()),
        &format!("--logs={}", root.join("logs").display()),
        &format!("--out={}", out.display()),
        file,
    ])
    .env_remove("NODE_OPTIONS");
    for (k, v) in env {
        cmd.env(k, v);
    }
    match build {
        Some(b) => cmd.env("FAKE_BUILD", b),
        None => cmd.env_remove("FAKE_BUILD"),
    };
    let output = cmd.output().unwrap();
    let status = output.status.code().unwrap_or(-1);
    let result = std::fs::read_to_string(&out).unwrap();
    let r: RunResult = serde_json::from_str(&result).unwrap();
    let mut all = String::from_utf8_lossy(&output.stdout).to_string();
    all += &String::from_utf8_lossy(&output.stderr);
    all += &result;
    for e in std::fs::read_dir(root.join("logs"))
        .into_iter()
        .flatten()
        .flatten()
    {
        all += &std::fs::read_to_string(e.path()).unwrap_or_default();
    }
    let _ = std::fs::remove_dir_all(&root);
    (status, r, all)
}
