#!/usr/bin/env node
// Records the v2 CLI's behaviour for every case of cases.js into cases/*.json (the v2 compat corpus).
//   node record.js --v2 <v2 extension dir> [--only <id prefix>] [--jobs 4]
// Each case runs the real cli/faustian.js (read-only use of the v2 checkout) against a deterministic
// fake hub in a scratch HOME; nothing of the user's real ~/.faustian or app is touched.
'use strict';
const fs = require('fs');
const path = require('path');
const { expand } = require('./expand');
const { runCase } = require('./run-case');

function arg(name, dflt) { const i = process.argv.indexOf(`--${name}`); return i > 0 ? process.argv[i + 1] : dflt; }
const v2 = path.resolve(arg('v2'));
const only = arg('only');
const jobs = Number(arg('jobs', '3'));
const outDir = path.join(__dirname, 'cases');
fs.mkdirSync(outDir, { recursive: true });

(async () => {
  const { cases } = expand();
  const todo = cases.filter((c) => !only || c.id.startsWith(only));
  const cli = [process.execPath, path.join(v2, 'cli', 'faustian.js')];
  let next = 0; let done = 0;
  const worker = async (w) => {
    while (next < todo.length) {
      const c = todo[next++];
      const r = await runCase(c, { cli, v2, n: w });
      const rec = { id: c.id, group: c.group, args: c.args, ...(c.stdin ? { stdin: c.stdin } : {}), ...(c.cwd ? { cwd: c.cwd } : {}), scenario: c.scenario, schema: c.schema, exit: r.exit, stdout: r.stdout, stderr: r.stderr };
      fs.writeFileSync(path.join(outDir, `${c.id}.case.json`), JSON.stringify(rec, null, 2) + '\n');
      done++;
      if (done % 25 === 0) { console.log(`${done}/${todo.length}`); }
    }
  };
  await Promise.all(Array.from({ length: jobs }, (_, w) => worker(w)));
  console.log(`recorded ${todo.length} cases into ${outDir}`);
})();
