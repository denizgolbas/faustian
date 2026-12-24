#!/usr/bin/env node
// The last step of a CI job: reads the result files and logs the checks wrote and fails unless every
// check this spike claims is there and passed. Prints each one it counts and each one that fails or is
// missing. The steps before it may be allowed to fail so that every log is collected; this is what
// turns a missing or failed check into a red job.
//   node gate.js --kind unix|windows --dir <out>
'use strict';
const fs = require('fs');
const path = require('path');

const arg = (n) => { const i = process.argv.indexOf(`--${n}`); return i > 0 ? process.argv[i + 1] : undefined; };
const kind = arg('kind');
const dir = path.resolve(arg('dir') || 'out');
const problems = [];
const ok = (m) => console.log(`ok       ${m}`);
const bad = (m) => { problems.push(m); console.log(`NOT OK   ${m}`); };
const read = (rel) => { try { return fs.readFileSync(path.join(dir, rel), 'utf8').replace(/^﻿/, ''); } catch { return null; } };

/** A results-*.json file written by a .ps1 check script: at least `min` rows, all `ok`. */
function rows(rel, min) {
  const t = read(rel);
  if (t === null) { return bad(`${rel}: missing (the step did not finish)`); }
  let r; try { r = JSON.parse(t); } catch { return bad(`${rel}: not JSON`); }
  if (!Array.isArray(r)) { r = [r]; }
  if (r.length < min) { return bad(`${rel}: ${r.length} checks, ${min} expected`); }
  const failed = r.filter((x) => x.ok !== true);
  if (failed.length) { failed.forEach((x) => bad(`${rel}: ${x.check}: ${String(x.detail).slice(0, 160)}`)); return; }
  ok(`${rel}: ${r.length} checks passed`);
}
/** A log whose last "N passed, M failed" line must say at least `min` passed and none failed. */
function passedLog(rel, min) {
  const t = read(rel);
  if (t === null) { return bad(`${rel}: missing`); }
  const m = [...t.matchAll(/(\d+) passed, (\d+) failed/g)].pop();
  if (!m) { return bad(`${rel}: no "N passed, M failed" line`); }
  if (+m[2] !== 0 || +m[1] < min) { return bad(`${rel}: ${m[1]} passed, ${m[2]} failed (at least ${min} expected)`); }
  ok(`${rel}: ${m[1]} passed, 0 failed`);
}
/** The corpus replay summary: {"cases":N,"checked":N,"failed":0,...}. */
function corpusLog(rel, cases, checked) {
  const t = read(rel);
  if (t === null) { return bad(`${rel}: missing`); }
  const m = [...t.matchAll(/\{"cases":(\d+),"checked":(\d+),"failed":(\d+),"docs":(\d+),"docFailed":(\d+)/g)].pop();
  if (!m) { return bad(`${rel}: no summary line`); }
  if (+m[1] !== cases || +m[2] !== checked || +m[3] !== 0 || +m[5] !== 0) { return bad(`${rel}: ${m[0]} (expected cases ${cases}, checked ${checked}, none failed)`); }
  ok(`${rel}: ${m[2]}/${m[1]} cases replayed, ${m[4]} documents valid`);
}

if (kind === 'unix') {
  const res = read('results.txt');
  if (res === null) { bad('results.txt: missing'); } else {
    for (const n of ['parity-node', 'parity-sea', 'corpus-schema', 'corpus-v2-replay', 'corpus-rust', 'auth', 'scratch-home']) {
      if (new RegExp(`^RESULT ${n}: ok$`, 'm').test(res)) { ok(`RESULT ${n}`); } else { bad(`RESULT ${n}: not ok or missing`); }
    }
  }
  passedLog('parity-node.txt', 42); passedLog('parity-sea.txt', 42); passedLog('auth.txt', 22);
  corpusLog('corpus-v2-replay.txt', 377, 377); corpusLog('corpus-rust.txt', 16, 16);
} else if (kind === 'windows') {
  rows('checks/results-parity.json', 2); rows('checks/results-corpus.json', 3); rows('checks/results-auth.json', 1); rows('checks/results-console.json', 10);
  rows('alias/alias-results.json', 11); rows('squat/squat-results.json', 4);
  passedLog('checks/parity.txt', 42); passedLog('checks/auth.txt', 21); corpusLog('checks/corpus-rust.txt', 16, 16);
} else {
  console.error('usage: gate.js --kind unix|windows --dir <out>'); process.exit(2);
}
if (problems.length) { console.log(`\n${problems.length} problem(s):`); problems.forEach((p) => console.log(`  - ${p}`)); process.exit(1); }
console.log('\nevery claimed check is there and passed');
