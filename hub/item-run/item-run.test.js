'use strict';
// node --test hub/item-run   (UPDATE_GOLDEN=1 rewrites schema/hub/item-run.cases.json)

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');
const { resolve, run } = require('./index');
const { cases, accounts, project } = require('./cases');

const GOLDEN = path.join(__dirname, '..', '..', 'schema', 'hub', 'item-run.cases.json');
const produced = cases.map((c) => ({ ...c, expect: resolve(c.kind, c.input) }));

if (process.env.UPDATE_GOLDEN) { fs.writeFileSync(GOLDEN, `${JSON.stringify({ version: 1, cases: produced }, null, 2)}\n`); }

test('golden file is current (same inputs, same results)', () => {
  const golden = JSON.parse(fs.readFileSync(GOLDEN, 'utf8'));
  assert.deepEqual(golden.cases, JSON.parse(JSON.stringify(produced)), 'run UPDATE_GOLDEN=1 node --test hub/item-run and review the diff');
});

const byName = (prefix) => produced.find((c) => c.name.startsWith(prefix)).expect;

test('RUN-1: opus/high/auto/claude-ravenbord reach start_agent exactly', () => {
  const r = byName('RUN-1 item fields');
  assert.deepEqual(r, { ok: true, options: { tool: 'claude', model: 'opus', effort: 'high', mode: 'auto', account: 'claude-ravenbord' }, warnings: [] });
  assert.deepEqual(byName('RUN-1 v2 keeps').options, r.options);
});

test('RUN-1: an item without fields starts with the project default (claude, default mode)', () => {
  assert.deepEqual(byName('RUN-1 no fields: project default'), { ok: true, options: { tool: 'claude', mode: 'default', account: 'claude-altay-ea-claude' }, warnings: [] });
});

test('RUN-2: review uses reviewModel and reviewAccount', () => {
  assert.deepEqual(byName('RUN-2 review uses').options, { tool: 'claude', model: 'opus', mode: 'default', account: 'claude-ravenbord' });
  assert.equal(byName('RUN-2 review of a DeepSeek').options.tool, 'claude');
});

test('RUN-3: DeepSeek item with opus/xhigh and an Orbitmice account are refused, naming field and allowed values', () => {
  const r = byName('RUN-3 all at once');
  assert.equal(r.ok, false);
  assert.deepEqual(r.errors.map((e) => e.field), ['model', 'effort', 'account']);
  assert.match(r.message, /model "opus" does not fit the tool deepseek: use opencode\/deepseek-v4\.1-flash-free/);
  assert.match(r.message, /effort "xhigh" does not fit the tool deepseek: use low, high, max, default/);
  assert.match(r.message, /account "deepseek-orbitmice" is in the group "Orbitmice", the project is in the group "Faustian"; accounts allowed: deepseek-retrocket/);
  const g = byName('RUN-3 account of the Orbitmice');
  assert.deepEqual(g.errors[0].allowed, ['claude-altay-ea-claude', 'claude-ravenbord', 'claude-full']);
});

test('RUN-3: bypassPermissions starts in default mode and warns', () => {
  const r = byName('RUN-3 bypassPermissions: default');
  assert.equal(r.options.mode, 'default');
  assert.equal(r.warnings[0].field, 'mode');
  assert.equal(byName('RUN-3 bypassPermissions on DeepSeek').options.mode, 'build');
  assert.equal(byName('RUN-3 bypassPermissions as project').options.mode, 'default');
});

// ------------------------------------------------------------------ a fake tool behind start_agent

/** A fake agent CLI: the choices its chat offers (as list_chats shows them), its limits, what it ran. */
class FakeTool {
  constructor({ full = [] } = {}) { this.full = new Set(full); this.started = []; }
  async start({ tool, account }) {
    if (this.full.has(account)) { throw new Error(`usage limit reached for ${account}`); }
    const choices = {
      claude: { model: ['default', 'opus', 'fable', 'sonnet', 'haiku', 'claude-opus-5-5'], effort: ['default', 'low', 'medium', 'high', 'xhigh', 'max'], mode: ['default', 'acceptEdits', 'plan', 'auto', 'bypassPermissions'] },
      deepseek: { model: ['opencode/deepseek-v4.1-flash-free', 'deepseek/deepseek-v4-pro'], effort: ['low', 'high', 'max', 'default'], mode: ['build', 'plan'] },
    }[tool];
    const s = { tool, account, current: { model: 'default', effort: 'default', mode: tool === 'deepseek' ? 'build' : 'default' }, firstTurn: null };
    s.setOption = async (id, value) => {
      if (s.firstTurn) { throw new Error('option set after the first turn'); }
      if (!choices[id].includes(value)) { throw new Error(`${id}: no choice ${value}`); }
      s.current[id] = value;
    };
    s.go = async () => { s.firstTurn = { ...s.current }; };
    this.started.push(s);
    return s;
  }
}

test('fake tool: the agent runs exactly with the item\'s tool/account/model/effort/mode from its first turn', async () => {
  const tool = new FakeTool();
  const log = [];
  const r = await run('start', { project, accounts, item: { id: 'f1', tool: 'claude', account: 'claude-ravenbord', model: 'opus', effort: 'high', mode: 'auto' } }, { driver: tool, log: (e) => log.push(e) });
  assert.equal(r.ok, true);
  assert.equal(tool.started.length, 1);
  assert.deepEqual({ tool: tool.started[0].tool, account: tool.started[0].account, ...tool.started[0].firstTurn }, { tool: 'claude', account: 'claude-ravenbord', model: 'opus', effort: 'high', mode: 'auto' });
  const ds = new FakeTool();
  await run('start', { project, accounts, item: { id: 'f2', tool: 'deepseek', account: 'deepseek-retrocket', model: 'opencode/deepseek-v4.1-flash-free', effort: 'max', mode: 'plan' } }, { driver: ds, log: () => {} });
  assert.deepEqual(ds.started[0].firstTurn, { model: 'opencode/deepseek-v4.1-flash-free', effort: 'max', mode: 'plan' });
});

test('fake tool: bypassPermissions on the item runs in default mode and the log has the warning', async () => {
  const tool = new FakeTool();
  const log = [];
  await run('start', { project, accounts, item: { id: 'f3', mode: 'bypassPermissions' } }, { driver: tool, log: (e) => log.push(e) });
  assert.equal(tool.started[0].firstTurn.mode, 'default');
  assert.ok(log.some((e) => e.kind === 'warning' && e.field === 'mode' && /never taken from an item/.test(e.message)));
});

test('fake tool: a full limit is said, never silently moved to another account', async () => {
  // Known to Faustian as full: refused before starting.
  const known = new FakeTool();
  const log1 = [];
  const r1 = await run('start', { project, accounts, item: { id: 'f4', account: 'claude-full' } }, { driver: known, log: (e) => log1.push(e) });
  assert.equal(r1.ok, false);
  assert.equal(known.started.length, 0);
  assert.match(r1.message, /claude-full" has reached its usage limit until 2026-12-24T18:00:00Z; Faustian does not move to another account by itself/);
  assert.equal(log1[0].kind, 'refused');
  // Found full only by the tool: the start fails and no other account is tried.
  const late = new FakeTool({ full: ['claude-ravenbord'] });
  const r2 = await run('start', { project, accounts, item: { id: 'f5', account: 'claude-ravenbord' } }, { driver: late, log: () => {} });
  assert.equal(r2.ok, false);
  assert.equal(late.started.length, 0);
  assert.match(r2.message, /did not start on claude-ravenbord: usage limit reached/);
});

test('fake tool: a refused item starts nothing and the log names the fields', async () => {
  const tool = new FakeTool();
  const log = [];
  const r = await run('start', { project, accounts, item: { id: 'f6', tool: 'deepseek', model: 'opus', effort: 'xhigh', account: 'deepseek-orbitmice' } }, { driver: tool, log: (e) => log.push(e) });
  assert.equal(r.ok, false);
  assert.equal(tool.started.length, 0);
  assert.deepEqual(log[0].errors.map((e) => e.field), ['model', 'effort', 'account']);
});

test('fake tool: the reviewer runs with reviewModel on reviewAccount', async () => {
  const tool = new FakeTool();
  await run('review', { project, accounts, item: { id: 'f7', model: 'sonnet', account: 'claude-altay-ea-claude', reviewModel: 'opus', reviewAccount: 'claude-ravenbord' } }, { driver: tool, log: () => {} });
  assert.equal(tool.started[0].account, 'claude-ravenbord');
  assert.equal(tool.started[0].firstTurn.model, 'opus');
});
