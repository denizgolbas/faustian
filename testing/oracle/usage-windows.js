#!/usr/bin/env node
// Fills testing/oracle/golden/usage-windows.json's `v2` column: the usage windows Faustian 2
// lists for each case's service answer, by v2's own `claudeWindows` (usage.js), run here.
// The hub's list for the same use, from what Claude Code said (`said`), must be the same
// (crates/faustiand/tests/usage_windows.rs), but for the cases listed as diverging (`hub`,
// `diverges`): what only the service's reading has, which needs the account's sign-in token.
//
//   node testing/oracle/usage-windows.js [--check] [<v2 extension dir>]
//
// Only that one function's text is taken from v2's file and run on its own: v2's module is
// not loaded, nothing reads a sign-in or asks the service. With --check nothing is written: it
// fails when the file would change.
'use strict';
const fs = require('fs');
const path = require('path');
const vm = require('vm');

const check = process.argv.includes('--check');
const V2 = path.resolve(process.argv.slice(2).find((a) => !a.startsWith('--')) || process.env.FAUSTIAN_V2 || path.join(process.env.HOME || '', 'Projects/faustian/extension'));
const FILE = path.join(__dirname, 'golden', 'usage-windows.json');

const source = fs.readFileSync(path.join(V2, 'usage.js'), 'utf8');
const start = source.indexOf('function claudeWindows(json) {');
const end = source.indexOf('\n}\n', start);
if (start < 0 || end < 0) {
  throw new Error('claudeWindows not found in v2 usage.js');
}
const claudeWindows = vm.runInNewContext(`(${source.slice(start, end + 2)})`, {});

const golden = JSON.parse(fs.readFileSync(FILE, 'utf8'));
for (const c of golden.cases) {
  // Through JSON, as the file keeps it (a missing resetsAt is null).
  c.v2 = JSON.parse(JSON.stringify(claudeWindows(c.service)));
}
const text = JSON.stringify(golden, null, 2) + '\n';
if (check) {
  if (fs.readFileSync(FILE, 'utf8') !== text) {
    console.error('usage-windows: the file is not what v2 gives; run without --check');
    process.exit(1);
  }
} else {
  fs.writeFileSync(FILE, text);
}
console.log(`usage-windows: ${golden.cases.length} cases, ${golden.cases.filter((c) => c.diverges).length} listed divergences`);
