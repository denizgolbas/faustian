#!/usr/bin/env node
// T-0.9 (73tcpn): lists every PASS name v2's test run prints, grouped by test file, so no v2 check
// is forgotten when acceptance/v2-parity.yaml is filled in (plan/10 §3.2, plan/17).
//
//   node acceptance/tools/v2-pass-names.mjs --v2 <v2 repo> [--ref HEAD] [--out acceptance/v2-pass-names.json]
//       Exports <ref> of the v2 repo with `git archive` into a scratch folder (the v2 checkout is only
//       read), runs `node test/run.js` there with HOME pointing at a scratch folder, and writes the list.
//   node acceptance/tools/v2-pass-names.mjs --log <run.js output> [--out …]
//       Reads a saved `node test/run.js` output instead (for example from v2's CI log).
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

export function toReport(files, source) {
  const dosyalar = [...files.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([file, f]) => {
      const counts = new Map();
      for (const n of f.pass) counts.set(n, (counts.get(n) || 0) + 1);
      const row = {
        dosya: file.replace(/\.test\.js$/, ''),
        pass_sayisi: f.pass.length,
        pass: [...counts.keys()].sort((a, b) => a.localeCompare(b)),
      };
      // Same name printed more than once (a check inside a loop): kept once, the count says how often.
      const repeated = [...counts.entries()].filter(([, c]) => c > 1).map(([n, c]) => ({ ad: n, kez: c }));
      if (repeated.length) row.tekrar = repeated.sort((a, b) => a.ad.localeCompare(b.ad));
      if (f.checksPassed !== null && f.pass.length === 0) row.toplu_denetim = f.checksPassed;
      if (f.fail.length) row.fail = [...new Set(f.fail)].sort((a, b) => a.localeCompare(b));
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

async function runV2(repo, ref) {
  const commit = git(repo, 'rev-parse', `${ref}^{commit}`);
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
    const child = spawn(process.execPath, ['test/run.js'], {
      cwd: ext,
      env: { ...process.env, HOME: home, USERPROFILE: home, TMPDIR: path.join(scratch, 'tmp'), TMP: path.join(scratch, 'tmp'), TEMP: path.join(scratch, 'tmp') },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    child.stdout.on('data', (d) => { text += d; });
    child.stderr.on('data', (d) => { text += d; });
    child.on('close', (code) => resolve({ text, code }));
  });
  fs.writeFileSync(path.join(scratch, 'run.log'), out.text);
  process.stderr.write(`run.js exit ${out.code}, ${Math.round((Date.now() - started) / 1000)} s; log: ${path.join(scratch, 'run.log')}\n`);
  const live = fs.readdirSync(path.join(ext, 'test')).filter((f) => f.endsWith('-live.test.js')).sort();
  return {
    text: out.text,
    source: {
      v2_commit: commit,
      v2_surum: describe,
      komut: 'node test/run.js',
      cikis_kodu: out.code,
      node: process.version,
      platform: `${process.platform}-${process.arch}`,
      kosulmayan_canli_testler: live.map((f) => f.replace(/\.test\.js$/, '')),
    },
  };
}

async function main() {
  const o = args(process.argv.slice(2));
  if (o.help || (!o.v2 && !o.log)) {
    console.log('usage: v2-pass-names.mjs (--v2 <repo> [--ref <ref>] | --log <file>) [--out <file>]');
    process.exit(o.help ? 0 : 2);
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
