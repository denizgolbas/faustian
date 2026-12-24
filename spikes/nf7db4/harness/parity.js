#!/usr/bin/env node
// CLI-0.1: runs the Rust `faustian` and v2's cli/faustian.js against the same hub, compares exit code,
// stdout and stderr byte for byte, and checks every --json document against v2's cli/schema.json
// (the same `matches()` rules as v2's test/cli.test.js). Exit 1 on any difference.
//
//   node parity.js --rust <faustian> --v2 <v2 extension dir> --home <scratch HOME with a running hub> [--down-home <HOME without hub>]
'use strict';
const { spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

function arg(name, dflt) { const i = process.argv.indexOf(`--${name}`); return i > 0 ? process.argv[i + 1] : dflt; }
const rust = arg('rust');
const v2 = path.resolve(arg('v2'));
const home = arg('home');
const downHome = arg('down-home');
const schema = JSON.parse(fs.readFileSync(path.join(v2, 'cli', 'schema.json'), 'utf8'));

// The same rules as test/cli.test.js `matches()`.
function matches(doc, name) {
  const entry = schema[name];
  if (!entry || !doc) { return `no ${name}`; }
  const type = (x) => (Array.isArray(x) ? 'array' : x === null ? 'null' : typeof x);
  for (const [k, t] of Object.entries(entry.fields)) { if (type(doc[k]) !== t) { return `${name}.${k} is ${type(doc[k])}, not ${t}`; } }
  if (doc.v !== 1) { return `${name}: v is ${doc.v}`; }
  const list = entry.list ? doc[entry.list] : name === 'status.running' ? doc.windows : null;
  for (const el of list || []) {
    for (const [k, t] of Object.entries(entry.items || {})) { if (type(el[k]) !== t) { return `${name}[].${k} is ${type(el[k])}, not ${t}`; } }
  }
  return '';
}

// The hub must not see an agent's identity: this process may itself run inside a Faustian chat.
function cleanEnv(h) {
  const env = { ...process.env, HOME: h, USERPROFILE: h, NO_COLOR: '1', FAUSTIAN_LAUNCH: '', FAUSTIAN_CHAT: '', FAUSTIAN_CHAT_TOKEN: '', FAUSTIAN_TOKEN: '', FAUSTIAN_MCP_TOKEN: '' };
  delete env.FAUSTIAN_MACHINE;
  return env;
}
const run = (cmd, args, h) => { const r = spawnSync(cmd, args, { env: cleanEnv(h), encoding: 'utf8' }); return { code: r.status, out: r.stdout, err: r.stderr }; };

let failed = 0; let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };

function compare(label, args, h, schemaName) {
  const a = run(rust, args, h);
  const b = run(process.execPath, [path.join(v2, 'cli', 'faustian.js'), ...args], h);
  // The version is the app's, which a spike binary does not have: compare the shape only.
  if (args.includes('--version')) { const v = JSON.parse(spawnSync(process.execPath, [path.join(v2, 'cli', 'faustian.js'), '--version', '--json'], { env: cleanEnv(h), encoding: 'utf8' }).stdout).version; const mine = JSON.parse(spawnSync(rust, ['--version', '--json'], { encoding: 'utf8' }).stdout).version; b.out = b.out.split(v).join(mine); }
  check(`${label}: exit code (${a.code} vs v2 ${b.code})`, a.code === b.code);
  check(`${label}: stdout identical`, a.out === b.out, `\nrust: ${JSON.stringify(a.out)}\nv2:   ${JSON.stringify(b.out)}`);
  check(`${label}: stderr identical`, a.err === b.err, `\nrust: ${JSON.stringify(a.err)}\nv2:   ${JSON.stringify(b.err)}`);
  if (schemaName) {
    let doc = null; try { doc = JSON.parse(a.out); } catch { /* reported below */ }
    const why = doc ? matches(doc, schemaName) : 'not JSON';
    check(`${label}: passes cli/schema.json "${schemaName}"`, !why, why);
  }
}

compare('status', ['status'], home);
compare('chats', ['chats'], home);
compare('status --json', ['status', '--json'], home, 'status.running');
compare('chats --json', ['chats', '--json'], home, 'chats');
compare('--version', ['--version'], home);
compare('--version --json', ['--version', '--json'], home, 'version');
compare('unknown command', ['frobnicate'], home);
compare('unknown command --json', ['frobnicate', '--json'], home, 'error');
if (downHome) {
  compare('down: status', ['status'], downHome);
  compare('down: status --json', ['status', '--json'], downHome, 'status');
  compare('down: chats', ['chats'], downHome);
  compare('down: chats --json', ['chats', '--json'], downHome, 'error');
}
console.log(`${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
