#!/usr/bin/env node
// Writes schema/tests/golden.json and schema/tests/samples.json: the cases every validator must
// answer the same way (plan/12 §6 "the JS/Rust/TS golden decode test").
//
//   node schema/tools/golden.js [--check] [<v2 extension dir>]
//
// Op arguments: the expected answer is v2's own link/ops.js check(), run here. The generated
// JavaScript checker (schema/gen/proto.js) must give the same text for every case, except the
// divergences listed in DIVERGES (each kept in the file with v2's answer beside the new one).
// Types and op data: the expected answer is the generated JavaScript checker's; the Rust crate
// (crates/faustian-proto/tests/golden.rs) and the TypeScript file (golden-ts.test.mjs) must agree.
// With --check nothing is written: it fails when the files would change or when the generated
// checker disagrees with v2.
'use strict';
const fs = require('fs');
const path = require('path');

const check = process.argv.includes('--check');
const V2 = path.resolve(process.argv.slice(2).find((a) => !a.startsWith('--')) || process.env.FAUSTIAN_V2 || path.join(process.env.HOME || '', 'Projects/faustian/extension'));
const SCHEMA = path.join(__dirname, '..');
const OUT = path.join(SCHEMA, 'tests');
const gen = require(path.join(SCHEMA, 'gen', 'proto.js'));
const v2 = require(path.join(V2, 'link', 'ops'));

// ---------------------------------------------------------------- a fixed random sequence
let seed = 0x5eed;
const rand = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const pick = (a) => a[Math.floor(rand() * a.length)];

/** Expands a case's `fill` (big values are kept short in the file). */
function expand(c) {
  const args = JSON.parse(JSON.stringify(c.input === undefined ? null : c.input));
  if (!c.fill) { return args; }
  const f = c.fill;
  const value = f.text !== undefined ? f.text.repeat(f.count) + (f.tail || '') : [...Array(f.count).fill(f.item), ...(f.tail || [])];
  args[f.arg] = f.wrap ? { [f.wrap]: value } : value;
  return args;
}

/** v2's answer for args, with a hand-made op row for v3-only ops (they have no v2 answer). */
const v2Answer = (op, args) => (v2.byName[op] ? v2.check(v2.byName[op], args || {}) : null);

// Names an object inherits in JavaScript: v2's check() looks args up with `!op.args[name]`, so
// these pass as known arguments there. The generated checkers use own properties only.
const INHERITED = ['toString', 'constructor', 'valueOf', 'hasOwnProperty', '__proto__'];
const DIVERGES = {
  inherited: 'v2 check() takes a name Object.prototype has (toString, __proto__, …) for a known argument; v3 refuses it as unknown',
  notObject: 'v2 check() reads a string or a list given as args by its indices ("unknown argument 0"); v3 says the args must be an object',
  v3Arg: 'an argument v3 adds to a v2 op on purpose (V3_ADDS in schema/tools/ops-parity.test.js): v2 check() does not know it; v3 takes it',
  v3Optional: 'an argument v2 requires that v3 may leave out on purpose (V3_CHANGES in schema/tools/ops-parity.test.js, e.g. review.start\'s account: the item\'s own reviewAccount): v2 check() says it is required; v3 takes the args without it',
};
/** The arguments v3 has and v2's row of the op does not: v3's own additions. */
const v3Args = (op) => (v2.byName[op] ? Object.keys(gen.byName[op].args).filter((n) => !(n in v2.byName[op].args)) : []);
/** The arguments v2's row of the op requires and v3's does not: v3 lets them be left out. */
const v3Optional = (op) => (v2.byName[op] ? Object.keys(v2.byName[op].args).filter((n) => v2.byName[op].args[n].required && gen.byName[op].args[n] && !gen.byName[op].args[n].required) : []);
/** A long string, kept short in the file. */
const text = (op, input, arg, t, count, tail) => ({ kind: 'args', op, input, fill: { arg, text: t, count, ...(tail ? { tail } : {}) } });

const cases = [];
const add = (c) => cases.push(c);

// ---------------------------------------------------------------- op arguments
const wrong = ['s', 7, 1.5, -1, true, false, [], [1], {}, { a: 1 }, 0, -0.0, 1e21, 9007199254740993];
for (const op of gen.OPS) {
  const name = op.name;
  const specs = Object.entries(op.args);
  const good = {};
  for (const [n, s] of specs) {
    good[n] = s.type === 'string' ? 'x' : s.type === 'integer' ? (s.min !== undefined ? s.min : 0) : s.type === 'number' ? 0.5 : s.type === 'boolean' ? true : s.type === 'array' ? [] : s.type === 'object' ? {} : 1;
  }
  add({ kind: 'args', op: name, input: {} });
  add({ kind: 'args', op: name, input: good });
  add({ kind: 'args', op: name, input: null });
  add({ kind: 'args', op: name, input: { ...good, zzUnknown: 1 } });
  for (const [n, s] of specs) {
    const without = { ...good }; delete without[n];
    add({ kind: 'args', op: name, input: without });
    add({ kind: 'args', op: name, input: { ...good, [n]: null } });
    for (const w of wrong) { if (rand() < 0.5 || specs.length < 4) { add({ kind: 'args', op: name, input: { ...good, [n]: w } }); } }
    if (s.type === 'integer' || s.type === 'number') {
      for (const b of [s.min, s.max]) {
        if (b === undefined) { continue; }
        add({ kind: 'args', op: name, input: { ...good, [n]: b } });
        add({ kind: 'args', op: name, input: { ...good, [n]: b - 1 } });
        add({ kind: 'args', op: name, input: { ...good, [n]: b + 1 } });
        add({ kind: 'args', op: name, input: { ...good, [n]: b + 0.5 } });
      }
    }
    if (s.type === 'string') {
      const max = s.maxLength;
      // UTF-16 units: an emoji counts 2, as String.length counts it.
      // An enum string has no maxLength of its own (its values are the limit): no length cases.
      if (max !== undefined) {
        add(text(name, good, n, 'a', max));
        add(text(name, good, n, 'a', max + 1));
        if (max % 2 === 0) { add(text(name, good, n, '😀', max / 2)); add(text(name, good, n, '😀', max / 2 - 1, 'é')); }
        add(text(name, good, n, 'é', max - 1, '😀'));
      }
      if (s.enum) { add({ kind: 'args', op: name, input: { ...good, [n]: 'nope' } }); }
    }
    if (s.type === 'array') {
      if (s.maxItems !== undefined) {
        add({ kind: 'args', op: name, input: good, fill: { arg: n, item: 1, count: s.maxItems } });
        add({ kind: 'args', op: name, input: good, fill: { arg: n, item: 1, count: s.maxItems + 1 } });
      }
    }
  }
  // Unknown names: reported in Object.keys order (array-index keys first, ascending).
  add({ kind: 'args', op: name, input: JSON.parse('{"b":1,"10":1,"a":1,"2":1}') });
  add({ kind: 'args', op: name, input: JSON.parse('{"01":1,"4294967295":1,"4294967294":1}') });
  add({ kind: 'args', op: name, input: 'not an object', diverges: 'notObject' });
  add({ kind: 'args', op: name, input: [1, 2], diverges: 'notObject' });
  for (const inh of INHERITED) {
    add({ kind: 'args', op: name, input: JSON.parse(`{${JSON.stringify(inh)}: 1}`), diverges: 'inherited' });
  }
}
// The JSON length limit (x-maxJson 200000 = v2's JSON.stringify(value).length > 200000), at the
// boundary, with characters JSON escapes, non-BMP text and numbers JavaScript prints its own way.
const bigArray = gen.OPS.find((o) => Object.values(o.args).some((s) => s.type === 'array' && s.maxItems === undefined));
const bigArg = Object.entries(bigArray.args).find(([, s]) => s.type === 'array' && s.maxItems === undefined)[0];
for (const [item, tails] of [
  ['"\\\n\u0001é😀', [[], ['a'], ['ab']]],
  [0.1, [[], [1e21], [-0.0, 1.0]]],
  [1e21, [[], [123456789]]],
  [{ k: [null, true, false, 1.5e-7] }, [[], ['x']]],
]) {
  const one = JSON.stringify(item).length;
  for (const tail of tails) {
    const tailLen = tail.reduce((s, t) => s + JSON.stringify(t).length + 1, 0);
    // Lengths around 200000: count items so that 2 + count*one + (count-1) + tailLen straddles it.
    const count = Math.floor((200000 - 1 - tailLen) / (one + 1));
    for (const c of [count - 1, count, count + 1]) {
      add({ kind: 'args', op: bigArray.name, input: {}, fill: { arg: bigArg, item, count: c, tail } });
    }
  }
}
const objectOp = gen.OPS.find((o) => Object.values(o.args).some((s) => s.type === 'object'));
if (objectOp) {
  const arg = Object.entries(objectOp.args).find(([, s]) => s.type === 'object')[0];
  // {"a":"xxxx…"}: 8 characters around the text.
  for (const c of [199991, 199992, 199993]) { add({ kind: 'args', op: objectOp.name, input: {}, fill: { arg, text: 'x', count: c, wrap: 'a' } }); }
}
add({ kind: 'args', op: 'no.such.op', input: {} });

// ---------------------------------------------------------------- types and op data
const ITEM = (kind, extra) => ({ id: `id-${kind}`, n: 3, rev: 1, time: 1766600000000, kind, ...extra });
const SAMPLES = {
  Msg: [
    { t: 'hello', role: 'cli', protocol: 4, client: { name: 'faustian', version: '3.0.0', build: 'abc' }, features: ['page', 'text-delta'], token: 'tok', resume: 'r1' },
    { t: 'hello', role: 'client' },
    // v2's Link hello, as link/client.js writes it (with and without an agent's token and chat).
    { t: 'hello', role: 'client', client: { name: 'faustian-cli', version: '' } },
    { t: 'hello', role: 'client', token: 'chat-token', chat: 'w:c', client: { name: 'faustian-mcp', version: '2.2.0' } },
    // v2's hub welcome to a Link client (remote/hub.js join()).
    { t: 'welcome', protocol: 3, features: ['mcp', 'projects', 'devices', 'docker', 'previews', 'jobs', 'machines'], client: 'a1b2c3d4' },
    { t: 'welcome', protocol: 4, features: ['page'], client: 'c2', nonce: '7f'.repeat(32) },
    { t: 'auth', mac: '0e'.repeat(32) },
    { t: 'welcome', protocol: 4, features: ['page'], client: 'c1', built: 1766600000000, hub: { version: '3.0.0', build: 'b', pid: 42, started: 1, safeMode: false, root: '/r' }, grants: ['read'], limits: { maxFrame: 16777216, maxInflight: 64, defaultWindow: 32, maxSubs: 64 }, schema: gen.SCHEMA_HASH, resume: 'r2' },
    { t: 'call', id: 1, op: 'chat.subscribe', args: { chat: 'w:c', tail: 50 } },
    { t: 'result', id: 1, ok: true, data: { anything: [1, 2] } },
    { t: 'result', id: 2, ok: false, error: 'no such chat', code: 'NOT_FOUND', detail: { what: 'chat' } },
    { t: 'event', event: 'chat.delta', sub: 's1', seq: 7, chat: 'w:c', epoch: 1, total: 10, ops: [] },
    // Numbers that a reader without correct rounding misreads by one ULP (PR #152 review).
    { t: 'event', event: 'x', v: 0.21360247783178374, w: 1234.5678000000001, epoch: 5.555555555555556e110, tiny: 5e-324, big: 1.7976931348623157e308 },
    { t: 'cancel', id: 3 },
    { t: 'ack', sub: 's1', seq: 7, window: 32 },
    { t: 'bye', code: 'DRAINING', error: 'upgrading' },
    { t: 'bye', code: 'UNAUTHENTICATED', error: 'unauthenticated: the local cookie did not match' },
    { t: 'bye', code: 'TOO_SLOW' },
    { t: 'chunk', id: 4, n: 0, of: 2, data: 'AAAA' },
  ],
  Item: [
    ITEM('user', { text: 'run the tests', label: '▣ Kaptan' }),
    ITEM('agent', { text: 'Done.', textBytes: 40000 }),
    ITEM('thought', { text: 'thinking' }),
    ITEM('tool', { toolId: 't1', title: 'Edit a.js', toolKind: 'edit', status: 'completed', name: 'Edit', input: 'a.js', note: '', locations: [{ path: 'a.js', line: 3 }], diffs: [{ path: 'a.js', oldText: 'a', newText: 'b' }], output: 'ok' }),
    ITEM('tool', { toolId: 't2', title: 'npm test', toolKind: 'execute', status: 'failed', locations: [], outputHead: 'FAIL', outputBytes: 123456, diffStat: [{ path: 'a.js', added: 1, removed: 2, bytes: 10 }] }),
    ITEM('permission', { title: 'Run rm', detail: 'rm -rf x', toolKind: 'execute', options: [{ id: 'o1', name: 'Allow', kind: 'allow_once', label: 'Allow', key: 'y' }], decision: 'Allowed', decidedBy: 'phone A', state: 'decided' }),
    ITEM('plan', { entries: [{ text: 'a', done: true }, { text: 'b' }] }),
    ITEM('subagent', { subId: 's', title: 'Explore', agentType: 'Explore', state: 'running', prompt: 'p', report: '', tools: [{ id: 'n1', time: 1, kind: 'tool', toolId: 'x', title: 'Read', status: 'completed' }] }),
    ITEM('notice', { text: 'Stopped.', key: 'stop' }),
    ITEM('compaction', { compactionId: 'c', status: 'done', summary: 's', error: '' }),
    ITEM('mcp', { failed: [{ name: 'x', why: 'y' }], auth: [] }),
    ITEM('signin', { server: 'gh', message: 'sign in', url: 'https://example.invalid', state: 'ask' }),
    ITEM('balance', { state: 'ask', reason: 'empty', retry: '', free: { id: 'model', value: 'zen-free', name: 'free' } }),
    ITEM('limit', { account: 'a', limitKind: 'weekly', resetsAt: 1766600000000, message: 'Weekly limit', actions: ['wait', 'handover'] }),
  ],
  ChatPage: [
    { chat: 'w:c', epoch: 1, seq: 9, total: 1787, first: 1737, items: [ITEM('user', { n: 1737, text: 'hi' })], nextBefore: 1737, meta: { nickname: 'Recep', state: 'idle' }, openCards: [12], form: 'light', sub: 's1' },
    { chat: 'w:c', epoch: 1, seq: 9, total: 0, first: 0, items: [] },
  ],
  ChatDelta: [
    { chat: 'w:c', epoch: 1, total: 11, ops: [{ op: 'upsert', item: ITEM('agent', { text: '' }) }, { op: 'text', n: 10, field: 'text', at: 0, add: 'Hel' }, { op: 'nested', n: 4, tool: { toolId: 'x', status: 'completed' } }, { op: 'reset', reason: 'resume failed' }], meta: { state: 'running' } },
  ],
};
const DATA = {
  'hub.status': { protocol: 4, phone: false, phones: 0, windows: [{ id: 'w', label: 'Faustian', chats: 3 }], jobs: {} },
  'chats.list': [{ key: 'w:c', window: 'w', nickname: 'Recep', state: 'idle', tool: 'claude' }],
  'chat.read': { chat: 'w:c', nickname: 'Recep', state: 'idle', items: [{ at: 0, kind: 'user', text: 'hi' }, { at: 1, kind: 'tool', title: 'Edit', changes: [{ path: 'a', added: 1, removed: 0 }] }], total: 2, nextBefore: null },
  'chat.send': { chat: 'w:c', nickname: 'Recep', messageId: 'm1', status: 'queued' },
  'chat.stop': { chat: 'w:c' },
  'permission.answer': { chat: 'w:c', decision: 'allow' },
  'chat.subscribe': SAMPLES.ChatPage[0],
  'chat.unsubscribe': { sub: 's1' },
  'chat.page': SAMPLES.ChatPage[1],
  'chat.body': { text: 'whole output', total: 12, truncated: false },
};

// The review ledger and the change-set ops (ED-M1-29, ED-M1-39). The ledger samples are records
// the hub's writer wrote (schema/tests/review-ledger/golden): the first of each type.
{
  const records = JSON.parse(fs.readFileSync(path.join(OUT, 'review-ledger', 'golden', 'expect.json'), 'utf8')).records;
  const cs = records[0].cs;
  const set = { id: cs, chat: 'w:c', agent: 'Recep', color: '#a78bfa', toolCall: 'call-1', source: 'acp-diff', said: 'fix the login test', createdMs: 1766600000000,
    files: [{ index: 2, path: 'src/a.rs', kind: 'modified', hunks: [{ id: `${cs}:2:3`, state: 'pending', before: { start: 40, lines: 3 }, after: { start: 40, lines: 13 }, added: 12, removed: 2, contentHash: '9f8e7d6c5b4a3921', beforeText: 'a\n', afterText: 'b\n' }] }] };
  SAMPLES.LedgerRecord = [...new Map(records.map((r) => [r.type, r]).reverse()).values()].reverse();
  SAMPLES.LedgerFormat = [{ format: 'faustian-review', v: 1, created: '2026-12-24T20:00:00.000Z' }];
  SAMPLES.LedgerProject = [{ v: 1, root: '/work/project', gitDir: '/work/project/.git' }];
  SAMPLES.ChangeSets = [{ v: 1, project: '/work/project', changeSets: [set], totals: { pending: 14, conflicted: 1, stale: 0 } }];
  SAMPLES.DecisionReport = [{ decided: [{ hunk: `${cs}:2:3`, state: 'rejected' }], conflicts: [{ hunk: `${cs}:2:4`, kind: 'depends-on-later', dependsOn: [`${cs}:2:5`] }], filesWritten: ['src/a.rs'], noticesQueued: ['w:c'], dryRun: false }];
  SAMPLES.ChangesUpdated = [{ project: '/work/project', records: records.slice(0, 3) }];
  DATA['changes.list'] = SAMPLES.ChangeSets[0];
  DATA['changes.get'] = SAMPLES.ChangeSets[0];
  DATA['changes.diff'] = { format: 'json', files: set.files };
  DATA['changes.watch'] = { sub: 's1', seq: 25 };
  DATA['changes.decide'] = SAMPLES.DecisionReport[0];
  DATA['changes.lease'] = { lease: 'l1', ttl: 10, chain: records.slice(1, 3), blobs: { [records[1].after]: 'text\n' } };
  DATA['changes.observe'] = { cs, seq: 26, duplicate: false };
  DATA['changes.record.end'] = { cs, files: 2 };
  DATA['editor.apply'] = { applied: 1, conflicts: [{ index: 1, kind: 'overlaps-unsaved-edit' }], cs };
}

/** Changes one spot of a sample at a time: another type, null, or removed. */
function mutations(value, max) {
  const out = [];
  const visit = (v, at) => {
    if (out.length >= max || at.length > 5) { return; }
    if (v && typeof v === 'object') {
      for (const k of Object.keys(v)) {
        const x = v[k];
        const others = typeof x === 'string' ? [5, null] : typeof x === 'number' ? ['5', 1.5, -1] : typeof x === 'boolean' ? ['true'] : Array.isArray(x) ? [{}, 'x'] : x && typeof x === 'object' ? [[], 1] : [];
        for (const o of others) { out.push([[...at, k], o]); }
        out.push([[...at, k], undefined]);
        visit(x, [...at, k]);
      }
    }
  };
  visit(value, []);
  return out.slice(0, max);
}
function setAt(v, at, x) {
  const copy = JSON.parse(JSON.stringify(v));
  let o = copy;
  for (const k of at.slice(0, -1)) { o = o[k]; }
  if (x === undefined) { delete o[at[at.length - 1]]; } else { o[at[at.length - 1]] = x; }
  return copy;
}
for (const [type, list] of Object.entries(SAMPLES)) {
  for (const s of list) {
    add({ kind: 'type', type, input: s });
    for (const [at, x] of mutations(s, 60)) { add({ kind: 'type', type, input: setAt(s, at, x) }); }
  }
  add({ kind: 'type', type, input: null });
  add({ kind: 'type', type, input: 'x' });
}
add({ kind: 'type', type: 'Msg', input: { t: 'nope' } });
add({ kind: 'type', type: 'Item', input: { id: 'x', kind: 7 } });
add({ kind: 'type', type: 'NoSuchType', input: {} });
for (const [op, d] of Object.entries(DATA)) {
  add({ kind: 'data', op, input: d });
  for (const [at, x] of mutations(d, 25)) { add({ kind: 'data', op, input: setAt(d, at, x) }); }
  add({ kind: 'data', op, input: null });
}
add({ kind: 'data', op: 'agent.start', input: { anything: 1 } });

// ---------------------------------------------------------------- answers
let disagree = [];
let fromV2 = 0;
for (const c of cases) {
  const input = expand(c);
  if (c.kind === 'args') {
    const mine = gen.checkArgs(c.op, input);
    let theirs = null;
    try { theirs = v2Answer(c.op, input); } catch (e) { theirs = `throws: ${e.message}`; }
    c.expect = mine;
    if (theirs !== null) {
      fromV2++;
      if (c.diverges) {
        if (theirs !== mine) { c.v2 = theirs; } else { delete c.diverges; }
      } else if (theirs !== mine && v3Args(c.op).some((n) => theirs === `${c.op}: unknown argument ${n}`)) {
        c.diverges = 'v3Arg';
        c.v2 = theirs;
      } else if (theirs !== mine && v3Optional(c.op).some((n) => theirs === `${c.op}: ${n} is required`)) {
        c.diverges = 'v3Optional';
        c.v2 = theirs;
      } else if (theirs !== mine) {
        disagree.push({ op: c.op, input: c.fill ? `(filled ${c.fill.count})` : input, v2: theirs, gen: mine });
      }
    } else {
      delete c.diverges;
    }
  } else if (c.kind === 'type') {
    c.expect = gen.validate(c.type, input);
  } else {
    c.expect = gen.checkData(c.op, input);
  }
}
// v2 check() throws on args that are not an object (Object.keys of a string is fine, of null
// is handled); the hub never calls it so, so those are not counted as disagreements.
disagree = disagree.filter((d) => !String(d.v2).startsWith('throws:'));

const doc = {
  $comment: 'Generated by schema/tools/golden.js: do not edit. Every validator (v2 check() for args, schema/gen/proto.js, schema/gen/protocol.ts, crates/faustian-proto) gives `expect` for `input`, with `fill` expanded: args[fill.arg] = fill.text repeated fill.count times + fill.tail, or else [fill.item × fill.count, ...fill.tail]; wrapped as {[fill.wrap]: …} when given. `v2` is v2\'s answer where it differs on purpose (`diverges`).',
  diverges: DIVERGES,
  cases,
};
const samples = { $comment: 'Generated by schema/tools/golden.js: valid values of each type, for the Rust round-trip test.', types: SAMPLES, data: DATA };
const files = [[path.join(OUT, 'golden.json'), JSON.stringify(doc, null, 0).replace(/\},\{"kind"/g, '},\n{"kind"') + '\n'], [path.join(OUT, 'samples.json'), JSON.stringify(samples, null, 2) + '\n']];

const counts = { args: 0, type: 0, data: 0 };
for (const c of cases) { counts[c.kind]++; }
const divergent = cases.filter((c) => c.v2 !== undefined).length;
console.log(`golden: ${cases.length} cases (args ${counts.args}, types ${counts.type}, data ${counts.data}); ${fromV2} args cases answered by v2 check(), ${disagree.length} disagree, ${divergent} listed divergences`);
let bad = false;
if (disagree.length) {
  bad = true;
  console.error('generated checker disagrees with v2 check():');
  for (const d of disagree.slice(0, 20)) { console.error(' ', JSON.stringify(d).slice(0, 300)); }
}
for (const [file, text] of files) {
  const now = fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : '';
  if (now === text) { continue; }
  if (check) { bad = true; console.error(`${path.relative(process.cwd(), file)} differs (run node schema/tools/golden.js)`); } else { fs.mkdirSync(OUT, { recursive: true }); fs.writeFileSync(file, text); }
}
process.exit(bad ? 1 : 0);
