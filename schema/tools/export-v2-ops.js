#!/usr/bin/env node
// Exports v2's Link op table (extension/link/ops.js and the sub-tables it spreads in: devices,
// docker, machines, jobs, browser) to schema/hub/ops/<area>.json, the one source of the v3
// protocol (plan/12 §6, task CLI-0.2). Run once; after that the JSON files are the source and
// ops-parity.test.js proves they still say what v2's table says.
//
//   node schema/tools/export-v2-ops.js <v2 extension dir>
//
// Re-running it is safe: a row v2 does not have (`"since": "v3"`) and an op's hand-written
// `data` schema, `events` and the file's `$defs` are kept; everything else of a v2 row is taken from v2 again.
//
// Every field of a v2 row is kept one to one (plan/05-deep §3.4): name, grant, tool, agents,
// agentsIf, agentGrant, readOnly, destructive, confirm, description. Added:
//   routable  the op is in link/machines.js ROUTABLE: it takes `machine` (MACHINE_ARG)
//   cli       {path: [words]} the v2 `faustian` command that calls it, {none: reason}, or {local: true}
//   args      the v2 arg specs as JSON Schema; v2's implicit limits are written out:
//             a string's maxLength 10000, an array's or object's 200000 JSON characters
//             (`x-maxJson`), and a terminal-only arg (`cli: true`) is `x-cli: true`.
'use strict';
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const V2 = path.resolve(process.argv[2] || '');
if (!process.argv[2] || !fs.existsSync(path.join(V2, 'link', 'ops.js'))) {
  console.error('usage: export-v2-ops.js <v2 extension dir>');
  process.exit(2);
}
const OUT = path.join(__dirname, '..', 'hub', 'ops');
const { OPS } = require(path.join(V2, 'link', 'ops'));
const machines = require(path.join(V2, 'link', 'machines'));

let commit = '';
try { commit = execFileSync('git', ['-C', V2, 'rev-parse', '--short=7', 'HEAD'], { encoding: 'utf8' }).trim(); } catch { /* not a checkout */ }

/** Which area file each op goes to: by the v2 module that defines it, else by its name. */
const MODULE_AREA = [
  [require(path.join(V2, 'docker', 'ops')).linkRows(), 'docker'],
  [machines.linkRows(), 'machines'],
  [require(path.join(V2, 'jobs', 'ops')).linkRows(), 'jobs'],
  [require(path.join(V2, 'link', 'browser')).linkRows(), 'browser'],
];
function areaOf(name) {
  for (const [rows, area] of MODULE_AREA) { if (rows.some((r) => r.name === name)) { return area; } }
  if (name === 'whoami' || name.startsWith('hub.')) { return 'hub'; }
  if (/^(chats?|reply|permission|agent)\./.test(name)) { return 'chats'; }
  if (/^(accounts|usage)\./.test(name)) { return 'accounts'; }
  if (/^(projects?|items?|plan|review)\./.test(name)) { return 'projects'; }
  if (/^(devices?|runtimes|runs?|app)\./.test(name)) { return 'devices'; }
  throw new Error(`no area for ${name}`);
}

/**
 * The v2 `faustian` command that calls each op, read off cli/faustian.js COMMANDS and the
 * sub-command files (cli/items.js, cli/devices.js, cli/machines.js, jobs/cli.js) at the commit
 * this was exported from. ops-parity.test.js checks every literal op name in those files is here.
 */
const V2_CLI = {
  'hub.status': ['status'],
  'chats.list': ['chats'],
  'chat.read': ['show'], // also `permissions`
  'chat.follow': ['follow'],
  'accounts.list': ['accounts'],
  'usage.history': ['usage'],
  'projects.list': ['projects'],
  'chat.send': ['send'],
  'reply.wait': ['send'], // send --wait, start --wait
  'chat.stop': ['stop'],
  'agent.start': ['start'],
  'chat.close': ['close'],
  'chat.reveal': ['reveal'],
  'permission.answer': ['allow'], // also `reject`, `decide`
  'chat.option': ['mode'], // also `model`, `effort`
  'chat.autoApprove': ['auto-approve'],
  'project.list': ['project', 'list'],
  'project.create': ['project', 'new'],
  'project.overview': ['items'], // also `project show`
  'item.get': ['item', 'show'],
  'items.create': ['item', 'add'],
  'item.start': ['item', 'start'],
  'item.continue': ['item', 'continue'],
  'item.accept': ['item', 'accept'],
  'item.reopen': ['item', 'reopen'],
  'item.drop': ['item', 'drop'],
  'item.answer': ['item', 'answer'],
  'devices.list': ['devices'],
  'device.boot': ['device', 'boot'],
  'device.shutdown': ['device', 'shutdown'],
  'device.apps': ['device', 'apps'],
  'device.screenshot': ['device', 'screenshot'],
  'device.openUrl': ['device', 'open-url'],
  'machines.list': ['machines'],
  'machine.accept': ['machine', 'accept'],
  'machine.answer': ['machine', 'accept'],
  'machine.add': ['machine', 'add'],
  'machine.grants': ['machine', 'grants'],
  'machine.setGrants': ['machine', 'grants'],
  'machine.revoke': ['machine', 'revoke'],
  'machine.rename': ['machine', 'rename'],
  'machine.access': ['machine', 'access'],
  'jobs.list': ['jobs'],
  'jobs.get': ['job', 'show'],
  'jobs.run': ['job', 'run'],
  'jobs.pause': ['job', 'pause'],
  'jobs.resume': ['job', 'resume'],
  'jobs.create': ['job', 'new'],
  'jobs.update': ['job', 'edit'],
  'jobs.delete': ['job', 'rm'],
  'jobs.history': ['runs'],
  'runs.get': ['run', 'show'],
  'runs.cancel': ['run', 'cancel'],
  'runs.wait': ['run', 'wait'],
};
/** Why an op has no command: the v2 table's own comments, in short. */
function noCli(op) {
  if (op.tool) { return 'MCP tool only in v2'; }
  if (op.name.startsWith('docker.')) { return 'app and MCP only in v2 (docker/ops.js)'; }
  if (op.name.startsWith('browser.')) { return 'an agent\'s own browser pages (link/browser.js)'; }
  if (/^(items?|review|plan)\./.test(op.name)) { return 'agents\' work-item tools and the app in v2'; }
  return 'no v2 command';
}

/** One v2 arg spec as JSON Schema, with v2's implicit limits written out (ops.js check()). */
function argSchema(spec) {
  const s = { type: spec.type };
  if (spec.description !== undefined) { s.description = spec.description; }
  if (spec.min !== undefined) { s.minimum = spec.min; }
  if (spec.max !== undefined) { s.maximum = spec.max; }
  if (spec.type === 'string') { s.maxLength = spec.maxLength !== undefined ? spec.maxLength : 10000; }
  if (spec.type === 'array' && spec.maxItems !== undefined) { s.maxItems = spec.maxItems; }
  if (spec.type === 'array' || spec.type === 'object') { s['x-maxJson'] = 200000; }
  if (spec.cli) { s['x-cli'] = true; }
  const known = new Set(['type', 'description', 'min', 'max', 'maxLength', 'maxItems', 'cli', 'required']);
  for (const k of Object.keys(spec)) { if (!known.has(k)) { throw new Error(`unknown arg field ${k}`); } }
  return s;
}

function row(op) {
  const r = { name: op.name, grant: op.grant };
  if (op.tool) { r.tool = op.tool; }
  r.agents = op.agents !== false;
  if (op.agentsIf) { r.agentsIf = op.agentsIf; }
  if (op.agentGrant) { r.agentGrant = op.agentGrant; }
  if (op.readOnly) { r.readOnly = true; }
  if (op.destructive) { r.destructive = true; }
  if (op.confirm) { r.confirm = op.confirm; }
  if (machines.ROUTABLE.has(op.name)) { r.routable = true; }
  r.since = 'v2';
  r.cli = V2_CLI[op.name] ? { path: V2_CLI[op.name] } : { none: noCli(op) };
  r.description = op.description;
  const known = new Set(['name', 'grant', 'tool', 'agents', 'agentsIf', 'agentGrant', 'readOnly', 'destructive', 'confirm', 'description', 'args']);
  for (const k of Object.keys(op)) { if (!known.has(k)) { throw new Error(`${op.name}: unknown op field ${k}`); } }
  const properties = {};
  const required = [];
  for (const [name, spec] of Object.entries(op.args || {})) {
    properties[name] = argSchema(spec);
    if (spec.required) { required.push(name); }
  }
  r.args = { type: 'object', properties, required, additionalProperties: false };
  return r;
}

const areas = new Map();
for (const op of OPS) {
  const area = areaOf(op.name);
  if (!areas.has(area)) { areas.set(area, []); }
  areas.get(area).push(row(op));
}

fs.mkdirSync(OUT, { recursive: true });
let total = 0;
for (const [area, rows] of areas) {
  const file = path.join(OUT, `${area}.json`);
  let old = null;
  try { old = JSON.parse(fs.readFileSync(file, 'utf8')); } catch { /* first export */ }
  const kept = new Map((old ? old.ops : []).map((o) => [o.name, o]));
  const ops = rows.map((r) => {
    const before = kept.get(r.name);
    if (before && before.data !== undefined) { r.data = before.data; }
    if (before && before.events !== undefined) { r.events = before.events; }
    return r;
  });
  // v3 rows stay where they were (after the v2 row they followed, else at the end).
  if (old) {
    old.ops.forEach((o, i) => {
      if (o.since === 'v2') { return; }
      const prev = i > 0 ? old.ops[i - 1].name : null;
      const at = prev ? ops.findIndex((x) => x.name === prev) : -1;
      ops.splice(at >= 0 ? at + 1 : ops.length, 0, o);
    });
  }
  const doc = {
    $schema: '../../meta/ops.schema.json',
    area,
    'x-source': `v2 extension/link/ops.js${commit ? ` @ ${commit}` : ''} (schema/tools/export-v2-ops.js)`,
    ...(old && old.$defs ? { $defs: old.$defs } : {}),
    ops,
  };
  fs.writeFileSync(file, JSON.stringify(doc, null, 2) + '\n');
  total += rows.length;
  console.log(`${area}.json: ${rows.length} v2 ops${ops.length > rows.length ? ` + ${ops.length - rows.length} v3` : ''}`);
}
console.log(`${total} ops from v2${commit ? ` @ ${commit}` : ''}`);
