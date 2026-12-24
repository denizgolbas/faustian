// Runs one expanded case against a CLI and a fresh fake hub; returns { exit, stdout, stderr } with
// the scratch paths replaced by $TMP and $HOME so a recording is the same on every machine.
'use strict';
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { startFakeHub } = require('./fake-hub');

// One fresh mkdtemp directory per process (or the caller's CORPUS_TMP, which must be under the system temp dir).
const os = require('os');
const { assertScratchHome } = require('../auth/scratch-home');
const BASE = process.env.CORPUS_TMP
  ? assertScratchHome(process.env.CORPUS_TMP)
  : fs.mkdtempSync(path.join(process.platform === 'win32' ? fs.realpathSync.native(os.tmpdir()) : '/tmp', 'nf7c-')); // /tmp: a Unix socket path must stay short
process.on('exit', () => { try { fs.rmSync(BASE, { recursive: true, force: true }); } catch { /* best effort */ } });

function cleanEnv(home) {
  const env = { ...process.env };
  for (const k of Object.keys(env)) { if (/^FAUSTIAN|^ELECTRON_RUN_AS_NODE$|^NODE_OPTIONS$|^NODE_TEST/.test(k)) { delete env[k]; } }
  return { ...env, HOME: home, USERPROFILE: home, NO_COLOR: '1', TZ: 'UTC', LANG: 'en_US.UTF-8', LC_ALL: 'en_US.UTF-8', FAUSTIAN_LAUNCH: '', FAUSTIAN_CHAT: '', FAUSTIAN_CHAT_TOKEN: '' };
}

function scrub(text, root, home) {
  const real = (() => { try { return fs.realpathSync(root); } catch { return root; } })();
  // `resetsAt` is a moment relative to the run (the fake says "in 5.5 hours"); the corpus keeps it as 1.
  return text.split(home).join('$HOME').split(real).join('$TMP').split(root).join('$TMP').replace(/"resetsAt":\d+/g, '"resetsAt":1');
}

async function runCase(c, { cli, v2, n = 0 }) {
  const root = path.join(BASE, String(n));
  fs.rmSync(root, { recursive: true, force: true });
  const home = path.join(root, 'h');
  fs.mkdirSync(path.join(home, '.faustian', 'remote'), { recursive: true, mode: 0o700 });
  for (const d of ['shop/src', 'site', 'elsewhere', 'jobs']) { fs.mkdirSync(path.join(root, d), { recursive: true }); }
  fs.writeFileSync(path.join(root, 'shot.jpg'), 'JPEG');
  const sock = require(path.join(v2, 'platform')).hubSocket(home);
  const sub = (s) => s.split('$TMP').join(root);
  let hub = null;
  if (!c.scenario.down) { hub = await startFakeHub({ sock, v2, root, scenario: c.scenario }); }
  const cwd = c.cwd ? sub(c.cwd) : root;
  const args = c.args.map(sub);
  const child = spawn(cli[0], [...cli.slice(1), ...args], { env: cleanEnv(home), cwd, stdio: ['pipe', 'pipe', 'pipe'] });
  let stdout = ''; let stderr = '';
  child.stdout.setEncoding('utf8').on('data', (d) => { stdout += d; });
  child.stderr.setEncoding('utf8').on('data', (d) => { stderr += d; });
  const killer = setTimeout(() => child.kill('SIGKILL'), 30000);
  child.stdin.on('error', () => {});
  child.stdin.end(c.stdin || '');
  const exit = await new Promise((resolve) => child.on('close', (code, sig) => resolve(sig ? `signal ${sig}` : code)));
  clearTimeout(killer);
  if (hub) { hub.close(); }
  const out = { exit, stdout: scrub(stdout, root, home), stderr: scrub(stderr, root, home) };
  fs.rmSync(root, { recursive: true, force: true });
  return out;
}

module.exports = { runCase };
