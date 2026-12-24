#!/usr/bin/env node
// T-0.9 (73tcpn): lists every PASS name v2's test run prints, grouped by test file, so no v2 check
// is forgotten when acceptance/v2-parity.yaml is filled in (plan/10 §3.2, plan/17).
//
//   node acceptance/tools/v2-pass-names.mjs --v2 <v2 repo> [--ref HEAD] [--out acceptance/v2-pass-names.json]
//       Exports <ref> of the v2 repo with `git archive` into a scratch folder (the v2 checkout is only
//       read), runs `node test/run.js` there with HOME pointing at a scratch folder, and writes the list.
//   node acceptance/tools/v2-pass-names.mjs --v2 <v2 repo> --dry-run
//       Lists the test files that would run and the ones skipped, and why. Runs nothing.
//   node acceptance/tools/v2-pass-names.mjs --log <run.js output> [--out …]
//       Reads a saved `node test/run.js` output instead (for example from v2's CI log).
//
// Launch guard: a v2 test that launches or opens Faustian or a window is never run. Those files are
// listed in EXCLUDED with the reason. The script refuses to run unless that list is in force (see
// assertExclusionActive), and the run gets FAUSTIAN_LAUNCH='' with FAUSTIAN_LAUNCH_COMMAND removed.
//
// Names: a check's name can carry a measured value or a dumped object (for example a FAIL line that
// prints "(1930 ms …)" or {"device": …}). stableName() cuts those, so a re-run gives the same names.
//
// No dependencies; Node 20 or newer. The output is sorted and stable, so a re-run on the same v2
// commit gives the same file and a diff shows exactly which checks v2 added or lost.

import { spawnSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

function args(argv) {
  const out = { ref: 'HEAD', out: 'acceptance/v2-pass-names.json' };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--v2' || a === '--ref' || a === '--out' || a === '--log') { out[a.slice(2)] = argv[++i]; }
    else if (a === '--dry-run') { out.dryRun = true; }
    else if (a === '-h' || a === '--help') { out.help = true; }
    else { throw new Error(`unknown argument: ${a}`); }
  }
  return out;
}

// Splits run.js output into files. run.js prints "=== <file>" before each file and "=== summary" at
// the end. A test file prints "PASS <name>" / "FAIL <name>" per check, or (assert-based files) one
// "<n> checks passed" line.
export function parseRunLog(text) {
  const files = new Map();
  let cur = null;
  for (const raw of text.split(/\r?\n/)) {
    const head = /^=== (.+?)\s*$/.exec(raw);
    if (head) {
      cur = head[1] === 'summary' ? null : head[1];
      if (cur && !files.has(cur)) files.set(cur, { pass: [], fail: [], checksPassed: null });
      continue;
    }
    if (!cur) continue;
    const f = files.get(cur);
    const m = /^(PASS|FAIL)\b ?(.*)$/.exec(raw);
    if (m) {
      const name = m[2].trim();
      (m[1] === 'PASS' ? f.pass : f.fail).push(name);
      continue;
    }
    const total = /(\d+) checks passed/.exec(raw);
    if (total) f.checksPassed = Number(total[1]);
  }
  return files;
}

// Test files that launch or open Faustian or a window, or hand the CLI a launch that can reach the
// real app. They are not run. Each entry says why, and the reason must be filled in.
//  - cli.test.js: the only v2 test that asks for a launch (`--launch`, lines 249–250). On macOS the
//    default launch is `open -b dev.faustian.editor`, the real app. The test sets a fake command, but
//    a regression would start the real app. Cost: all 97 of its PASS names are missing from the list.
//  - device-shims.test.js: runs the `open` and `osascript` shims (Simulator windows). The PATH it uses
//    reaches the real /usr/bin/open; the shim is the only thing that stops it.
//  - mac-update.test.js: runs the update script, whose default opener is /usr/bin/open (the app is
//    opened again after the update). The tests pass /usr/bin/true, but the script itself is real.
export const EXCLUDED = {
  'cli.test.js': 'asks for --launch: starts Faustian (the real app on macOS unless FAUSTIAN_LAUNCH_COMMAND is set)',
  'device-shims.test.js': 'runs the open / osascript shims: Simulator windows; the real /usr/bin/open is on the PATH',
  'mac-update.test.js': 'runs the update script whose default opener is /usr/bin/open (reopens the app)',
};

// The file list of run.js (it skips *-live and snap on Windows when run with no names). Kept here
// because a run with names bypasses run.js's own filter.
const LIVE = /-live\.test\.js$/;
const NOT_ON = { win32: ['snap.test.js'] };

/** Which test files run and which are skipped (with the reason). Pure: reads nothing. */
export function planRun(allFiles, excluded = EXCLUDED, platform = process.platform) {
  const run = [];
  const skipped = [];
  for (const f of [...allFiles].sort()) {
    if (!f.endsWith('.test.js') || LIVE.test(f)) continue;
    if (Object.prototype.hasOwnProperty.call(excluded, f)) { skipped.push({ file: f, why: excluded[f] }); continue; }
    if ((NOT_ON[platform] || []).includes(f)) { skipped.push({ file: f, why: `not on ${platform}` }); continue; }
    run.push(f);
  }
  return { run, skipped };
}

/** Throws unless the launch guard is in force for this plan. Every rule here is a refusal. */
export function assertExclusionActive(plan, excluded = EXCLUDED, allFiles = []) {
  const names = Object.keys(excluded);
  if (names.length === 0) throw new Error('refusing to run: EXCLUDED is empty (the launch guard is off)');
  for (const [f, why] of Object.entries(excluded)) {
    if (typeof why !== 'string' || why.trim().length < 10) throw new Error(`refusing to run: ${f} has no reason in EXCLUDED`);
    if (allFiles.length && !allFiles.includes(f)) throw new Error(`refusing to run: ${f} is in EXCLUDED but not in the v2 tree (stale entry)`);
  }
  const bad = plan.run.filter((f) => Object.prototype.hasOwnProperty.call(excluded, f));
  if (bad.length) throw new Error(`refusing to run: excluded file(s) in the run list: ${bad.join(', ')}`);
  return true;
}

/**
 * A check name as it should be stored: a dumped JSON object or array after the name is cut, a
 * measured duration is replaced by <ms>, and a random id by <id>. Fixed thresholds in PASS names
 * ("within 300 ms", "under 200 ms") are kept, since they do not change between runs. A FAIL line's
 * text is different: it ends with what the check measured ("… minute 4677 ms"), so a trailing
 * "N ms" is replaced there too (pass isFail = true).
 */
export function stableName(n, isFail = false) {
  let s = n
    .replace(/\s+\{"[\s\S]*$/, '')
    .replace(/\s+\[\[[\s\S]*$/, '')
    .replace(/\(\s*\d+(?:\.\d+)?\s*ms,/g, '(<ms>,')
    .replace(/(?<![A-Za-z0-9])[a-z]{1,2}-[A-Za-z0-9]{8,}\b/g, '<id>');
  if (isFail) s = s.replace(/\s\d+(?:\.\d+)?\s*ms$/, ' <ms>');
  return s.trim();
}

export function toReport(files, source) {
  const dosyalar = [...files.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([file, f]) => {
      const counts = new Map();
      const pass = f.pass.map(stableName);
      for (const n of pass) counts.set(n, (counts.get(n) || 0) + 1);
      const row = {
        dosya: file.replace(/\.test\.js$/, ''),
        pass_sayisi: pass.length,
        pass: [...counts.keys()].sort((a, b) => a.localeCompare(b)),
      };
      // Same name printed more than once (a check inside a loop): kept once, the count says how often.
      const repeated = [...counts.entries()].filter(([, c]) => c > 1).map(([n, c]) => ({ ad: n, kez: c }));
      if (repeated.length) row.tekrar = repeated.sort((a, b) => a.ad.localeCompare(b.ad));
      if (f.checksPassed !== null && f.pass.length === 0) row.toplu_denetim = f.checksPassed;
      if (f.fail.length) row.fail = [...new Set(f.fail.map((n) => stableName(n, true)))].sort((a, b) => a.localeCompare(b));
      return row;
    });
  const sum = (k) => dosyalar.reduce((s, d) => s + (d[k] || 0), 0);
  return {
    aciklama: 'v2 test koşusunun PASS adları (T-0.9, 73tcpn). acceptance/tools/v2-pass-names.mjs üretir; elle düzenlenmez.',
    kaynak: source,
    ozet: {
      dosya: dosyalar.length,
      pass_satiri: sum('pass_sayisi'),
      ayri_pass_adi: dosyalar.reduce((s, d) => s + d.pass.length, 0),
      toplu_denetim: sum('toplu_denetim'),
      fail: dosyalar.reduce((s, d) => s + (d.fail ? d.fail.length : 0), 0),
    },
    dosyalar,
  };
}

function git(repo, ...a) {
  const r = spawnSync('git', ['-C', repo, ...a], { encoding: 'utf8' });
  if (r.status !== 0) throw new Error(`git ${a.join(' ')}: ${r.stderr}`);
  return r.stdout.trim();
}

/** The test file names at a v2 commit (read with git only; nothing is checked out or run). */
function v2TestFiles(repo, commit) {
  return git(repo, 'ls-tree', '--name-only', commit, 'extension/test/')
    .split('\n')
    .map((l) => l.replace(/^extension\/test\//, ''))
    .filter((l) => l.endsWith('.test.js'));
}

/** Plan only: what would run and what is skipped. Nothing is extracted or executed. */
export function dryRun(repo, ref) {
  const commit = git(repo, 'rev-parse', `${ref}^{commit}`);
  const all = v2TestFiles(repo, commit);
  const plan = planRun(all);
  assertExclusionActive(plan, EXCLUDED, all);
  return { commit, plan, all };
}

async function runV2(repo, ref) {
  const commit = git(repo, 'rev-parse', `${ref}^{commit}`);
  // The guard runs before anything is extracted: a refusal costs nothing.
  const all = v2TestFiles(repo, commit);
  const plan = planRun(all);
  assertExclusionActive(plan, EXCLUDED, all);
  const describe = spawnSync('git', ['-C', repo, 'describe', '--tags', '--always', commit], { encoding: 'utf8' }).stdout.trim();
  // A short root: v2's hub tests put a Unix socket under HOME and TMPDIR, and macOS refuses socket
  // paths over 104 bytes (EINVAL). Under /var/folders/…/T the paths are too long and the hub tests fail.
  const base = process.platform === 'win32' ? os.tmpdir() : '/tmp';
  const scratch = fs.mkdtempSync(path.join(base, 'v2p-'));
  const tree = path.join(scratch, 'v2');
  const home = path.join(scratch, 'home');
  fs.mkdirSync(tree);
  fs.mkdirSync(home);
  // git archive: the v2 checkout is read, never written (no worktree, no checkout).
  const tar = path.join(scratch, 'v2.tar');
  git(repo, 'archive', '--format=tar', '-o', tar, commit);
  const x = spawnSync('tar', ['-xf', tar, '-C', tree]);
  if (x.status !== 0) throw new Error(`tar: ${x.stderr}`);
  const ext = path.join(tree, 'extension');
  process.stderr.write(`v2 ${describe} (${commit.slice(0, 12)}) → ${ext}\n`);
  fs.mkdirSync(path.join(scratch, 'tmp'));
  const started = Date.now();
  const out = await new Promise((resolve) => {
    let text = '';
    // The launch guard, part two: the launch variables are blanked so no test that is run can reach a
    // launch (the CLI launches only with --launch or FAUSTIAN_LAUNCH=1, and only when this is not blank).
    const env = { ...process.env, HOME: home, USERPROFILE: home, TMPDIR: path.join(scratch, 'tmp'), TMP: path.join(scratch, 'tmp'), TEMP: path.join(scratch, 'tmp'), FAUSTIAN_LAUNCH: '' };
    delete env.FAUSTIAN_LAUNCH_COMMAND;
    // Explicit file names: run.js runs exactly these (it applies its own filter only when given none).
    const child = spawn(process.execPath, ['test/run.js', ...plan.run], { cwd: ext, env, stdio: ['ignore', 'pipe', 'pipe'] });
    child.stdout.on('data', (d) => { text += d; });
    child.stderr.on('data', (d) => { text += d; });
    child.on('close', (code) => resolve({ text, code }));
  });
  fs.writeFileSync(path.join(scratch, 'run.log'), out.text);
  process.stderr.write(`run.js exit ${out.code}, ${Math.round((Date.now() - started) / 1000)} s; log: ${path.join(scratch, 'run.log')}\n`);
  return {
    text: out.text,
    source: {
      v2_commit: commit,
      v2_surum: describe,
      komut: 'node test/run.js ' + plan.run.join(' '),
      cikis_kodu: out.code,
      node: process.version,
      platform: `${process.platform}-${process.arch}`,
      calistirilmayan: plan.skipped.map((x) => ({ dosya: x.file.replace(/\.test\.js$/, ''), neden: x.why })),
      kosulmayan_canli_testler: all.filter((f) => LIVE.test(f)).map((f) => f.replace(/\.test\.js$/, '')),
    },
  };
}

async function main() {
  const o = args(process.argv.slice(2));
  if (o.help || (!o.v2 && !o.log)) {
    console.log('usage: v2-pass-names.mjs (--v2 <repo> [--ref <ref>] [--dry-run] | --log <file>) [--out <file>]');
    process.exit(o.help ? 0 : 2);
  }
  if (o.dryRun) {
    const { commit, plan } = dryRun(path.resolve(o.v2), o.ref);
    console.log(`v2 ${commit.slice(0, 12)}: would run ${plan.run.length} test files:`);
    for (const f of plan.run) console.log(`  run   ${f}`);
    console.log(`skipped ${plan.skipped.length}:`);
    for (const x of plan.skipped) console.log(`  skip  ${x.file}: ${x.why}`);
    return;
  }
  const { text, source } = o.log
    ? { text: fs.readFileSync(o.log, 'utf8'), source: { log: path.basename(o.log), komut: 'node test/run.js' } }
    : await runV2(path.resolve(o.v2), o.ref);
  const files = parseRunLog(text);
  if (files.size === 0) throw new Error('no "=== <file>" sections found: is this node test/run.js output?');
  const report = toReport(files, source);
  fs.writeFileSync(o.out, `${JSON.stringify(report, null, 2)}\n`);
  const s = report.ozet;
  console.log(`${o.out}: ${s.dosya} files, ${s.pass_satiri} PASS lines, ${s.ayri_pass_adi} distinct names, ${s.toplu_denetim} assert checks, ${s.fail} FAIL`);
  if (s.fail) process.exitCode = 1;
}

if (process.argv[1]?.endsWith('v2-pass-names.mjs')) {
  main().catch((e) => { console.error(e.message); process.exit(2); });
}
