#!/usr/bin/env node
// Replays the checked-in v2 compat corpus against a CLI and compares exit code, stdout and stderr
// byte for byte; also validates every JSON document of every recorded run against the converted
// JSON Schema (cli-output.v1.schema.json).
//
//   node verify.js --v2 <v2 extension dir> --cli "<command…>" [--groups <case group,…>] [--jobs 3] [--schema-only]
//
// --cli "node <v2>/cli/faustian.js"   the v2 CLI itself: it must reproduce its own corpus (determinism)
// --cli ".../faustian"                 the Rust spike: only the cases it implements (--groups status,chats,chats-empty,version)
// --schema-only                        no replay; check the recorded outputs against the JSON Schema
'use strict';
const fs = require('fs');
const path = require('path');
const Ajv2020 = require('ajv/dist/2020');
const { runCase } = require('./run-case');

function arg(name, dflt) { const i = process.argv.indexOf(`--${name}`); return i > 0 ? process.argv[i + 1] : dflt; }
const v2 = arg('v2') && path.resolve(arg('v2'));
const cliText = arg('cli');
const only = arg('groups') ? arg('groups').split(',') : null;
const jobs = Number(arg('jobs', '3'));
const schemaOnly = process.argv.includes('--schema-only');
const dir = path.join(__dirname, 'cases');
const cases = fs.readdirSync(dir).filter((f) => f.endsWith('.case.json')).sort().map((f) => JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8')));

const ajv = new Ajv2020({ strict: false, allErrors: true });
const schema = JSON.parse(fs.readFileSync(path.join(__dirname, 'cli-output.v1.schema.json'), 'utf8'));
ajv.addSchema(schema);
const validators = {};
const validatorFor = (name) => validators[name] || (validators[name] = ajv.compile({ $ref: `${schema.$id}#/$defs/${name}` }));

/** Which schema entry a JSON line is: the case's own, or an event line's `event.<name>`. */
function schemaOf(c, doc) {
  if (doc && doc.ok === false) { return 'error'; }
  if (doc && typeof doc.event === 'string') { return { item: 'event.item', state: 'event.state', permission: 'event.permission', end: 'event.end' }[doc.event] || null; }
  return c.schema;
}

const stats = { checked: 0, failed: 0, docs: 0, docFailed: 0, noSchema: 0 };
const failures = [];
function checkDocs(c, stdout) {
  if (!c.args.includes('--json') && !/^--json$/.test(c.args.join(' '))) { return; }
  for (const line of stdout.split('\n').filter(Boolean)) {
    let doc; try { doc = JSON.parse(line); } catch { stats.docFailed++; failures.push(`${c.id}: not JSON: ${line.slice(0, 80)}`); continue; }
    const name = schemaOf(c, doc);
    if (!name) { stats.noSchema++; continue; }
    stats.docs++;
    const validate = validatorFor(name);
    if (!validate(doc)) { stats.docFailed++; failures.push(`${c.id}: does not match "${name}": ${ajv.errorsText(validate.errors).slice(0, 200)}`); }
  }
}

(async () => {
  let todo = cases;
  if (only) { todo = cases.filter((c) => only.includes(c.group)); }
  if (schemaOnly) {
    for (const c of todo) { checkDocs(c, c.stdout); }
  } else {
    const cli = cliText.split(' ');
    let next = 0;
    const worker = async (w) => {
      while (next < todo.length) {
        const c = todo[next++];
        const r = await runCase(c, { cli, v2, n: w });
        stats.checked++;
        const same = r.exit === c.exit && r.stdout === c.stdout && r.stderr === c.stderr;
        if (!same) { stats.failed++; failures.push(`${c.id}: replay differs\n  exit ${r.exit} vs ${c.exit}\n  stdout ${JSON.stringify(r.stdout).slice(0, 200)}\n    want ${JSON.stringify(c.stdout).slice(0, 200)}\n  stderr ${JSON.stringify(r.stderr).slice(0, 200)}\n    want ${JSON.stringify(c.stderr).slice(0, 200)}`); }
        checkDocs(c, r.stdout);
      }
    };
    await Promise.all(Array.from({ length: jobs }, (_, w) => worker(w)));
  }
  for (const f of failures) { console.log('FAIL', f); }
  console.log(JSON.stringify({ cases: todo.length, ...stats }));
  process.exit(stats.failed || stats.docFailed ? 1 : 0);
})();
