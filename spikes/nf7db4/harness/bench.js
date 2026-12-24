#!/usr/bin/env node
// CLI-0.1: wall-clock time of one process start, per command, measured by the parent around spawnSync
// (fork/exec + run + exit). Prints min / median / p90 / max in ms, the load average, and writes JSON.
//   node bench.js --rust <faustian> --home <HOME with a hub> [--runs 100] [--v2 <dir>] [--out file.json]
'use strict';
const { spawnSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');
function arg(name, dflt) { const i = process.argv.indexOf(`--${name}`); return i > 0 ? process.argv[i + 1] : dflt; }
const rust = arg('rust'); const home = arg('home'); const runs = Number(arg('runs', '100')); const v2 = arg('v2');
const env = { ...process.env, HOME: home, USERPROFILE: home, NO_COLOR: '1', FAUSTIAN_LAUNCH: '', FAUSTIAN_CHAT: '', FAUSTIAN_CHAT_TOKEN: '' };
function time(cmd, args) {
  const ms = [];
  for (let i = 0; i < runs + 5; i++) {
    const t0 = process.hrtime.bigint();
    const r = spawnSync(cmd, args, { env, stdio: ['ignore', 'pipe', 'pipe'] });
    const dt = Number(process.hrtime.bigint() - t0) / 1e6;
    if (r.status !== 0) { throw new Error(`${cmd} ${args.join(' ')} exited ${r.status}: ${r.stderr}`); }
    if (i >= 5) { ms.push(dt); } // five warm-up runs dropped
  }
  ms.sort((a, b) => a - b);
  const q = (p) => ms[Math.min(ms.length - 1, Math.floor(p * ms.length))];
  return { runs: ms.length, min: +ms[0].toFixed(2), median: +q(0.5).toFixed(2), p90: +q(0.9).toFixed(2), max: +ms[ms.length - 1].toFixed(2) };
}
const result = { when: new Date().toISOString(), load: os.loadavg().map((x) => +x.toFixed(1)), platform: `${os.platform()} ${os.arch()}`, cpus: os.cpus().length, rust: {}, v2: {} };
for (const [name, args] of [['--version', ['--version']], ['status --json', ['status', '--json']], ['chats --json', ['chats', '--json']]]) {
  result.rust[name] = time(rust, args);
  console.log(`rust  ${name.padEnd(14)}`, JSON.stringify(result.rust[name]));
}
if (v2) {
  for (const [name, args] of [['--version', ['--version']], ['chats --json', ['chats', '--json']]]) {
    result.v2[name] = time(process.execPath, [path.join(v2, 'cli', 'faustian.js'), ...args]);
    console.log(`v2 js ${name.padEnd(14)}`, JSON.stringify(result.v2[name]));
  }
}
result.load_after = os.loadavg().map((x) => +x.toFixed(1));
const out = arg('out'); if (out) { fs.writeFileSync(out, JSON.stringify(result, null, 2) + '\n'); }
