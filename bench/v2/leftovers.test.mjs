// node --test bench/v2/leftovers.test.mjs (v2-baseline.yml runs it first)
// The copy's leftovers are removed only on a GitHub-hosted runner and only under <home>/Library: on any
// other machine nothing is removed, and a linked folder that leads outside is never followed.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'fs';
import os from 'os';
import path from 'path';
import { cleanLeftovers, NAMES, onRunner } from './leftovers.mjs';

const RUNNER = { GITHUB_ACTIONS: 'true', RUNNER_ENVIRONMENT: 'github-hosted' };

function scratchHome() {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'leftovers-'));
  for (const n of NAMES) {
    const p = path.join(home, 'Library', n);
    fs.mkdirSync(path.dirname(p), { recursive: true });
    if (n.endsWith('.plist') || n.endsWith('.binarycookies')) { fs.writeFileSync(p, 'x'); } else { fs.mkdirSync(p); fs.writeFileSync(path.join(p, 'f'), 'x'); }
  }
  return home;
}

test('only a GitHub-hosted runner counts as a runner', () => {
  assert.equal(onRunner(RUNNER), true);
  assert.equal(onRunner({}), false);
  assert.equal(onRunner({ GITHUB_ACTIONS: 'true' }), false);
  assert.equal(onRunner({ GITHUB_ACTIONS: 'true', RUNNER_ENVIRONMENT: 'self-hosted' }), false);
});

test('off a runner nothing is removed, only listed', () => {
  const home = scratchHome();
  const r = cleanLeftovers(home, {});
  assert.equal(r.removed.length, 0);
  assert.equal(r.kept.length, NAMES.length);
  for (const n of NAMES) { assert.ok(fs.existsSync(path.join(home, 'Library', n)), n); }
  fs.rmSync(home, { recursive: true, force: true });
});

test('on a runner every leftover under <home>/Library goes, and nothing else', () => {
  const home = scratchHome();
  const other = path.join(home, 'Library', 'Preferences', 'com.example.other.plist');
  fs.writeFileSync(other, 'x');
  const r = cleanLeftovers(home, RUNNER);
  assert.equal(r.removed.length, NAMES.length);
  for (const n of NAMES) { assert.ok(!fs.existsSync(path.join(home, 'Library', n)), n); }
  assert.ok(fs.existsSync(other));
  fs.rmSync(home, { recursive: true, force: true });
});

test('a linked folder that leads outside <home>/Library is refused, and its target kept', () => {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'leftovers-'));
  const outside = fs.mkdtempSync(path.join(os.tmpdir(), 'outside-'));
  fs.mkdirSync(path.join(outside, 'dev.faustian.s12bench'));
  fs.writeFileSync(path.join(outside, 'dev.faustian.s12bench', 'keep'), 'x');
  fs.mkdirSync(path.join(home, 'Library'), { recursive: true });
  fs.symlinkSync(outside, path.join(home, 'Library', 'Caches'));
  const r = cleanLeftovers(home, RUNNER);
  assert.deepEqual(r.removed, []);
  assert.equal(r.refused.length, 1);
  assert.ok(fs.existsSync(path.join(outside, 'dev.faustian.s12bench', 'keep')));
  fs.rmSync(home, { recursive: true, force: true });
  fs.rmSync(outside, { recursive: true, force: true });
});

test('a leftover that is itself a link is removed as a link, its target kept', () => {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'leftovers-'));
  const outside = fs.mkdtempSync(path.join(os.tmpdir(), 'outside-'));
  fs.writeFileSync(path.join(outside, 'keep'), 'x');
  fs.mkdirSync(path.join(home, 'Library', 'Caches'), { recursive: true });
  fs.symlinkSync(outside, path.join(home, 'Library', 'Caches', 'dev.faustian.s12bench'));
  const r = cleanLeftovers(home, RUNNER);
  assert.equal(r.removed.length, 1);
  assert.ok(fs.existsSync(path.join(outside, 'keep')));
  fs.rmSync(home, { recursive: true, force: true });
  fs.rmSync(outside, { recursive: true, force: true });
});

test('no Library folder: nothing to do', () => {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'leftovers-'));
  assert.deepEqual(cleanLeftovers(home, RUNNER), { removed: [], kept: [], refused: [] });
  fs.rmSync(home, { recursive: true, force: true });
});

test('the guard refuses report-only mode off a GitHub-hosted runner', async () => {
  const { spawnSync } = await import('child_process');
  const here = path.dirname(new URL(import.meta.url).pathname);
  const env = { ...process.env };
  delete env.GITHUB_ACTIONS; delete env.RUNNER_ENVIRONMENT;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'guard-'));
  const r = spawnSync(process.execPath, [path.join(here, 'guard.mjs'), 'dev.faustian.s12bench', path.join(dir, 'Copy.app/Contents/'), String(process.pid),
    path.join(dir, 'abort'), '--report', path.join(dir, 'front.log'), path.join(dir, 'scenario')], { env, encoding: 'utf8', timeout: 10000 });
  assert.equal(r.status, 2, r.stderr);
  assert.match(r.stderr, /refused off a GitHub-hosted runner/);
  fs.rmSync(dir, { recursive: true, force: true });
});
