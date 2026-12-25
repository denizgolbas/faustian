// ED-M1-39: the editor and review rows of plan/04-deep §4.4 are in the op table under the names
// plan/12 §6 settled (changes.*), with the grants edit, changes and changesDecide, and agents
// lack changesDecide by default. Run against the generated JavaScript (the hub), the generated
// TypeScript (the phone) and schema/ops.json (what hub.ops answers; the CLI and faustian-mcp are
// built from the same rows in crates/faustian-proto, tested in its tests/changes.rs).
//   node --test schema/tools/changes-ops.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const js = require('../gen/proto.js');
const ts = await import('../gen/protocol.ts');
const table = JSON.parse(fs.readFileSync(new URL('../ops.json', import.meta.url), 'utf8'));
const samples = JSON.parse(fs.readFileSync(new URL('../tests/samples.json', import.meta.url), 'utf8'));

/** op → [grant, agents, MCP tool, CLI words or null]. */
const ROWS = {
  'changes.list': ['changes', true, 'changes_list', ['changes', 'list']],
  'changes.get': ['changes', true, 'changes_get', ['changes', 'show']],
  'changes.diff': ['changes', true, 'changes_diff', ['changes', 'diff']],
  'changes.watch': ['changes', true, undefined, ['changes', 'watch']],
  'changes.decide': ['changesDecide', true, 'changes_decide', null],
  'changes.lease': ['changesDecide', true, undefined, null],
  'changes.release': ['changesDecide', true, undefined, null],
  'changes.observe': ['changesDecide', false, undefined, null],
  'changes.record.begin': ['changesDecide', true, undefined, null],
  'changes.record.end': ['changesDecide', true, undefined, null],
  'editor.apply': ['edit', true, 'editor_apply', null],
  'editor.claim': ['ui', false, undefined, null],
  'editor.release': ['ui', false, undefined, null],
};
const DECIDE = Object.keys(ROWS).filter((name) => ROWS[name][0] === 'changesDecide');

for (const [name, lib] of [['JavaScript', js], ['TypeScript', ts]]) {
  const grantOf = (g) => lib.GRANTS.find((x) => x.name === g);
  // The op table is in the JavaScript file only (the phone's file has the types and the checks);
  // each file's own refusal() is applied to its rows.
  const row = (op) => js.OPS.find((o) => o.name === op);
  /** The MCP tools an agent that holds `grants` is offered. */
  const tools = (grants) => js.OPS.filter((o) => o.tool && lib.refusal(o, grants, true) === '').map((o) => o.tool);

  test(`${name}: agents lack changesDecide by default`, () => {
    assert.equal(grantOf('changesDecide').agents, 'byUser');
    assert.equal(lib.AGENT_GRANTS.includes('changesDecide'), false);
    assert.deepEqual(lib.AGENT_GRANTS, lib.GRANTS.filter((g) => g.agents === 'default').map((g) => g.name));
    assert.equal(DECIDE.length, 6);
    for (const op of DECIDE) {
      const no = lib.refusal(row(op), lib.AGENT_GRANTS, true);
      assert.ok(no, `${op} is refused to an agent with the default grants`);
      assert.match(no, op === 'changes.observe' ? /^changes\.observe: agents cannot do this/ : new RegExp(`^not allowed: ${op.replace(/\./g, '\\.')} needs the changesDecide grant$`));
      assert.equal(lib.refusal(row(op), new Set(lib.AGENT_GRANTS), true), no, 'the same for a Set');
    }
    // No other grant an agent holds opens a deciding op: there is no agentGrant on these rows.
    for (const op of Object.keys(ROWS)) { assert.equal(row(op).agentGrant, undefined, op); }
    assert.equal(tools(lib.AGENT_GRANTS).includes('changes_decide'), false, 'the tool is not offered');
    // Reading change sets and writing through the editor are an agent's by default.
    for (const g of ['changes', 'edit']) { assert.equal(lib.AGENT_GRANTS.includes(g), true, g); }
    for (const op of ['changes.list', 'changes.get', 'changes.diff', 'changes.watch', 'editor.apply']) { assert.equal(lib.refusal(row(op), lib.AGENT_GRANTS, true), '', op); }
    for (const tool of ['changes_list', 'changes_get', 'changes_diff', 'editor_apply']) { assert.equal(tools(lib.AGENT_GRANTS).includes(tool), true, tool); }
  });

  test(`${name}: a chat the user gave changesDecide may decide, and still not speak for the app`, () => {
    const reviewer = [...lib.AGENT_GRANTS, 'changesDecide'];
    for (const op of DECIDE.filter((o) => o !== 'changes.observe')) { assert.equal(lib.refusal(row(op), reviewer, true), '', op); }
    assert.equal(tools(reviewer).includes('changes_decide'), true);
    assert.match(lib.refusal(row('changes.observe'), reviewer, true), /agents cannot do this/);
    // The app's own rows are closed to agents whatever they hold, ui included.
    assert.equal(grantOf('ui').agents, 'never');
    const everything = lib.GRANTS.map((g) => g.name);
    for (const op of ['editor.claim', 'editor.release', 'changes.observe']) { assert.match(lib.refusal(row(op), everything, true), /agents cannot do this/, op); }
    // Not an agent: the grant alone decides (the app, the user's terminal).
    for (const op of Object.keys(ROWS)) {
      assert.equal(lib.refusal(row(op), everything, false), '', op);
      assert.match(lib.refusal(row(op), ['read'], false), /^not allowed: .* needs the (changes|changesDecide|edit|ui) grant$/, op);
    }
  });

  test(`${name}: the rows of plan/04-deep §4.4, under plan/12's names`, () => {
    for (const [op, [grant, agents, tool]] of Object.entries(ROWS)) {
      const r = row(op);
      assert.ok(r, op);
      assert.deepEqual([r.grant, r.agents !== false, r.tool], [grant, agents, tool], op);
      assert.ok(grantOf(grant), `${grant} is in the grants table`);
      assert.equal(lib.checkArgs(op, { zzUnknown: 1 }).includes('unknown argument zzUnknown') || /is required/.test(lib.checkArgs(op, { zzUnknown: 1 })), true, op);
    }
    // 04-deep's first names are not ops: review.* is v2's, for project items, and stays so.
    for (const old of ['review.list', 'review.get', 'review.diff', 'review.watch', 'review.decide', 'review.lease', 'review.release', 'review.observe', 'review.record.begin', 'review.record.end', 'editor.open']) {
      assert.equal(row(old), undefined, old);
    }
    assert.deepEqual([row('review.start').since, row('review.submit').since], ['v2', 'v2']);
    assert.deepEqual(js.OPS.filter((o) => /^(changes|editor)\./.test(o.name)).map((o) => o.name), Object.keys(ROWS), 'no other row in these areas');
    assert.deepEqual(['edit', 'changes', 'changesDecide', 'ui'].map((g) => [grantOf(g).since, grantOf(g).agents]), [['v3', 'default'], ['v3', 'default'], ['v3', 'byUser'], ['v3', 'never']]);
  });

  test(`${name}: arguments and data of the change-set ops`, () => {
    assert.equal(lib.checkArgs('changes.list', {}), '');
    assert.equal(lib.checkArgs('changes.list', { chat: 'Recep', state: 'pending', path: 'src/**/*.rs', since: 0, summary: true, project: '/work/project' }), '');
    assert.equal(lib.checkArgs('changes.list', { state: 'open' }), 'changes.list: state must be one of: pending, conflicted, stale, decided, all');
    assert.equal(lib.checkArgs('changes.decide', {}), 'changes.decide: decision is required');
    assert.equal(lib.checkArgs('changes.decide', { decision: 'accept', targets: ['01jg7k:2:3'], contentHashes: { '01jg7k:2:3': '9f8e7d6c5b4a3921' }, dryRun: true }), '');
    assert.equal(lib.checkArgs('changes.decide', { decision: 'reject', mode: 'keep-later', chat: 'Recep', path: 'src/*', force: true }), '');
    assert.equal(lib.checkArgs('changes.decide', { decision: 'ask', verb: 'explain', text: 'why?', targets: ['01jg7k:2:3'] }), '');
    assert.equal(lib.checkArgs('changes.decide', { decision: 'approve' }), 'changes.decide: decision must be one of: accept, reject, reopen, ask');
    assert.equal(lib.checkArgs('changes.decide', { decision: 'reject', mode: 'force' }), 'changes.decide: mode must be one of: refuse, cascade, keep-later');
    assert.equal(lib.checkArgs('changes.decide', { decision: 'accept', targets: Array(1001).fill('x') }), 'changes.decide: targets has more than 1000 entries');
    assert.equal(lib.checkArgs('changes.lease', {}), 'changes.lease: path is required');
    assert.equal(lib.checkArgs('changes.observe', { path: 'a', beforeHash: 'absent', afterHash: 'a'.repeat(64) }), '');
    assert.equal(lib.checkArgs('editor.apply', { path: 'a', baseHash: 'absent', edits: [{ range: { start: 0, end: 0 }, text: 'x' }] }), '');
    assert.equal(lib.checkArgs('editor.apply', { path: 'a', baseHash: 'absent', edits: [{ range: { start: 0 }, text: 'x' }] }), 'editor.apply: edits[0].range.end is required');
    assert.equal(lib.checkArgs('editor.claim', { paths: ['a', 7] }), 'editor.claim: paths[1] must be a string');
    for (const [op, data] of Object.entries(samples.data).filter(([op]) => /^(changes|editor)\./.test(op))) { assert.equal(lib.checkData(op, data), '', op); }
    for (const type of ['LedgerRecord', 'LedgerFormat', 'LedgerProject', 'ChangeSets', 'DecisionReport', 'ChangesUpdated']) {
      assert.ok(samples.types[type].length >= 1, type);
      for (const value of samples.types[type]) { assert.equal(lib.validate(type, value), '', `${type} ${JSON.stringify(value).slice(0, 80)}`); }
    }
    assert.equal(samples.types.LedgerRecord.length, 8, 'a sample of every ledger record type');
    // A change set's event carries ledger records, checked as such.
    const bad = structuredClone(samples.types.ChangesUpdated[0]);
    bad.records[1].file = 65536;
    assert.equal(lib.validate('ChangesUpdated', bad), 'ChangesUpdated.records[1].file must be at most 65535');
  });
}

test('schema/ops.json (hub.ops): the same rows, each with how the CLI reaches it', () => {
  for (const [op, [grant, agents, tool, words]] of Object.entries(ROWS)) {
    const r = table.ops.find((o) => o.name === op);
    assert.ok(r, op);
    assert.deepEqual([r.grant, r.agents, r.tool, r.since, r.feature, r.area], [grant, agents, tool, 'v3', 'changes', op.split('.')[0]], op);
    if (words) { assert.deepEqual(r.cli, { path: words }, op); } else { assert.ok(typeof r.cli.none === 'string' && r.cli.none.length > 10, `${op}: why it has no command`); }
    assert.ok(r.description.length > 20, op);
  }
  assert.deepEqual(table.ops.find((o) => o.name === 'changes.watch').events, ['changes.updated']);
  assert.equal(table.ops.find((o) => o.name === 'changes.decide').destructive, true);
  for (const op of ['changes.list', 'changes.get', 'changes.diff']) { assert.equal(table.ops.find((o) => o.name === op).readOnly, true, op); }
});

test('the TypeScript and JavaScript files carry the same grants', () => {
  assert.deepEqual(ts.GRANTS, js.GRANTS);
  assert.deepEqual(ts.AGENT_GRANTS, js.AGENT_GRANTS);
  assert.equal(js.GRANTS.length, new Set(js.GRANTS.map((g) => g.name)).size);
});
