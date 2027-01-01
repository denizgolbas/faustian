// CLI-0.2: v2's Link op table (extension/link/ops.js with its sub-tables) and the v3 schema
// (schema/hub/ops/*.json, generated into schema/ops.json and schema/gen/proto.js) have the same
// ops, grants and arguments, but for what v3 adds on purpose, each named in V3_ADDS below: a v2
// caller is still served as v2 served it (V3_CHANGES and V3_DROPS: what v3 decided otherwise, each
// with why). Also: every op name the v2 CLI calls has a `cli` path.
//
//   FAUSTIAN_V2=<v2 extension dir> node --test schema/tools/ops-parity.test.js
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');

const V2 = process.env.FAUSTIAN_V2 || path.join(process.env.HOME || '', 'Projects/faustian/extension');
const SCHEMA = path.join(__dirname, '..');
const v2 = require(path.join(V2, 'link', 'ops'));
const machines = require(path.join(V2, 'link', 'machines'));
const table = JSON.parse(fs.readFileSync(path.join(SCHEMA, 'ops.json'), 'utf8'));
const gen = require(path.join(SCHEMA, 'gen', 'proto.js'));
const fromV2 = table.ops.filter((o) => o.since === 'v2');

// What v3 adds to a v2 op, on purpose. Only additions a v2 caller does not notice:
//   description: v3's description is v2's (its last period may become a comma or more words)
//                and then says more: new fields of the answer, new refusals of new cases;
//   args:        new arguments, never required, so a v2 call is still a call (v2's keep their
//                order among themselves; arguments go by name, so where a new one sits is free);
//   tool:        an MCP tool for an op v2 gave none (its agents reached it otherwise): the op
//                is the same, and a v2 caller never asks for a tool it did not have.
// An op whose meaning for a v2 caller changed (what it does, what it refuses) is not listed here
// but in V3_CHANGES, with why: its description may then differ from v2's altogether.
const V3_ADDS = {
  'accounts.list': { description: true }, // rateLimit, signedIn/auth, signIn, setup
  'chat.send': { description: true, args: ['attachments'] },
  'chat.stop': { description: true },
  'agent.start': { description: true, args: ['nickname', 'worktree', 'attachments', 'team'] },
  'chat.option': { description: true }, // on the running agent; NEEDS_CONFIRM for a mode that does not ask
  'chat.close': { args: ['stop'] },
  // xxn13c: how v3's hub reads them (docker ps), and its refusals docker_not_found and docker_failed.
  'docker.containers': { description: true },
  // dvvkc0: refused when the item's revision is another (CONFLICT), as v2's item edit does.
  'item.setStatus': { args: ['expectRev'] },
  'item.accept': { args: ['expectRev'] },
  'item.reopen': { args: ['expectRev'] },
  'item.drop': { args: ['expectRev'] },
  'item.start': { args: ['expectRev', 'folders'] },
  'item.continue': { args: ['folders'] },
  'item.edit': { args: ['folders'] },
  // dvvkc0: an agent's way in, as v3 has no chat-token CLI (the name v2's planner prompt gives).
  'items.create': { args: ['folders'], tool: 'create_items' },
  'item.delete': { args: ['folders'] },
  'item.move': { args: ['folders'] },
  'items.update': { args: ['folders'], tool: 'update_items' },
};
// Ops whose meaning for a v2 caller v3 changed on purpose, each with why (a decision, not drift).
const V3_CHANGES = {
  'plan.discard': 'v3 decided (coordinator, 28 Dec): kullanıcının işi taslakla silinmez. An item that is not a draft but sits under a discarded draft moves up to the nearest parent that stays, where v2 deleted it with the draft.',
  'item.answer': 'v3 decided (coordinator, 28 Dec): an empty answer is refused and the question stays open, where v2 cleared it and sent nothing.',
  'item.start': 'v3 decided (coordinator, 28 Dec): an item starts its agent on the tool, model, effort, mode and account its own front matter writes (7yk7kf\'s contract), each refused, naming it, when it is not right, where v2 ignored them.',
  'review.start': 'v3 decided (coordinator, 28 Dec): a reviewer starts on the reviewModel and reviewAccount its item\'s own front matter writes (7yk7kf\'s contract), each refused, naming it, when it is not right; the account may be left out for the item\'s own, and a reviewer on the worker\'s model and account is warned of in the item\'s log, where v2 ignored them.',
  'project.commit': 'v3 decided (coordinator, 28 Dec): only the Faustian app commits a project, where v2 let the user\'s terminal too, and git\'s refusals (a hook, no identity, no repository) come back with codes in plain words; the index is put back when git does not commit.',
  'item.accept': 'v3 decided (coordinator, 30 Dec, vcr45a): an item\'s decision is the user\'s, so only the Faustian window that started the hub makes it (plan/19 §3), where v2 let the user\'s terminal too; another connection, the CLI too, is refused proven_window_only.',
  'item.reopen': 'v3 decided (coordinator, 30 Dec, vcr45a): an item\'s decision is the user\'s, so only the Faustian window that started the hub makes it (plan/19 §3), where v2 let the user\'s terminal too; another connection, the CLI too, is refused proven_window_only.',
  'item.drop': 'v3 decided (coordinator, 30 Dec, vcr45a): an item\'s decision is the user\'s, so only the Faustian window that started the hub makes it (plan/19 §3), where v2 let the user\'s terminal too; another connection, the CLI too, is refused proven_window_only.',
  'item.setStatus': 'v3 decided (coordinator, 30 Dec, vcr45a): accepted, reopened and dropped are the user\'s decisions, so only the Faustian window that started the hub sets them (plan/19 §3), where v2 let the user\'s terminal too; another connection, the CLI too, is refused proven_window_only. The other statuses are the state of the agent\'s own work, not a decision, and stay open to the CLI.',
  'chat.close': 'v3 decided (coordinator, 26 Dec): a closed chat leaves the open list and comes back with chat.resume, and closing one at work needs stop: true (the window asks the same), else NEEDS_CONFIRM.',
};
// v2 ops v3 does not have, on purpose, each with why (a decision, not drift): a v2 caller gets
// UNKNOWN_OP for them. Everything below compares the rest of v2's table (v2Ops).
const V3_DROPS = {
  'item.claim': 'v3 decided (coordinator, 1 Jan, gsf3xb): v2 gave it no caller (no CLI command, no MCP tool, not the phone, not the window; its claim_item tool was only planned), and an agent could not reach it on v3\'s hub socket anyway, so v3 leaves it out.',
  'item.attach': 'v3 decided (coordinator, 1 Jan, gsf3xb): v2 gave it no caller (no CLI command, no MCP tool, not the phone, not the window; its attach_result tool was only planned); v3 writes an item\'s result with the agent\'s ITEM: done line and its pull request link with item.edit.',
};
for (const [name, why] of Object.entries(V3_DROPS)) {
  assert.ok(typeof why === 'string' && why.trim().split(/\s+/).length >= 8, `${name}: V3_DROPS needs a sentence saying why`);
  assert.ok(v2.byName[name], `${name}: V3_DROPS names an op v2 does not have`);
  assert.ok(!table.ops.some((o) => o.name === name), `${name}: V3_DROPS names an op v3's table still has`);
  assert.ok(!V3_ADDS[name] && !V3_CHANGES[name], `${name}: a dropped op is neither added to nor changed`);
}
const v2Ops = v2.OPS.filter((o) => !V3_DROPS[o.name]);
// Arguments v2 requires that a V3_CHANGES op lets be left out (its description saying when): each
// must be there, not required, and its op's change says why.
const V3_OPTIONAL = {
  'review.start': ['account'], // the item's own reviewAccount
};
for (const [name, args] of Object.entries(V3_OPTIONAL)) {
  assert.ok(V3_CHANGES[name], `${name}: V3_OPTIONAL needs its op in V3_CHANGES, saying why`);
  assert.ok(args.length > 0, name);
}
/** v3's spec `mine` of argument `n` of `name` as v2's `theirs` when V3_OPTIONAL lets it be left
 * out: not required (checked), its description free; else as it is. */
function v2Optional(name, n, mine, theirs) {
  if (!(V3_OPTIONAL[name] || []).includes(n)) return mine;
  assert.ok(!mine.required, `${name}.${n}: V3_OPTIONAL says v3 lets it be left out, but it is required`);
  const out = { ...mine, description: theirs.description };
  if (theirs.required) out.required = theirs.required; else delete out.required;
  return out;
}
for (const [name, why] of Object.entries(V3_CHANGES)) {
  assert.ok(typeof why === 'string' && why.trim().split(/\s+/).length >= 8, `${name}: V3_CHANGES needs a sentence saying why`);
}
const addsOf = (name) => V3_ADDS[name] || {};
/** v3's tool of op `name`, or v2's when v3 adds one v2 did not have (V3_ADDS). */
function v2Tool(name, v2Tool, v3Tool) {
  const added = addsOf(name).tool;
  if (!added) return v3Tool;
  assert.equal(v2Tool, undefined, `${name}: V3_ADDS gives a tool, but v2 has one`);
  assert.equal(v3Tool, added, `${name}: V3_ADDS names tool ${added}, v3 has ${v3Tool}`);
  return v2Tool;
}
/** v3's description, or v2's when v3's only goes on from it (V3_ADDS). */
function v2Description(name, v2Text, v3Text) {
  if (V3_CHANGES[name]) return v2Text;
  if (!addsOf(name).description || typeof v3Text !== 'string') return v3Text;
  const stem = v2Text.replace(/\.$/, '');
  assert.ok(v3Text.startsWith(stem) && v3Text.length > stem.length,
    `${name}: V3_ADDS says its description only goes on from v2's, but it does not start with it`);
  return v2Text;
}
/** v3's arguments without the ones V3_ADDS names, each of which must be there and not required. */
function withoutAdds(name, entries, required) {
  const added = addsOf(name).args || [];
  const names = entries.map(([n]) => n);
  for (const n of added) {
    assert.ok(names.includes(n), `${name}.${n}: V3_ADDS names an argument v3 does not have`);
    assert.ok(!required.includes(n), `${name}.${n}: an argument v3 adds is never required`);
  }
  return entries.filter(([n]) => !added.includes(n));
}

/** A v2 arg spec with ops.js check()'s implicit limits written out, as the export does. */
function v2Arg(spec) {
  return {
    type: spec.type,
    required: !!spec.required,
    min: spec.min,
    max: spec.max,
    maxLength: spec.type === 'string' ? (spec.maxLength || 10000) : undefined,
    maxItems: spec.type === 'array' ? spec.maxItems : undefined,
    maxJson: spec.type === 'array' || spec.type === 'object' ? 200000 : undefined,
    cli: !!spec.cli,
    description: spec.description,
  };
}
function jsonArg(name, s, required) {
  return {
    type: s.type,
    required: required.includes(name),
    min: s.minimum,
    max: s.maximum,
    maxLength: s.maxLength,
    maxItems: s.maxItems,
    maxJson: s['x-maxJson'],
    cli: !!s['x-cli'],
    description: s.description,
  };
}
const clean = (o) => JSON.parse(JSON.stringify(o));

test('the same ops, in the same order', () => {
  assert.deepEqual(fromV2.map((o) => o.name).sort(), v2Ops.map((o) => o.name).sort());
  // Order within an area follows v2's (the order MCP tools and help list them in).
  const v2Order = v2Ops.map((o) => o.name);
  for (const area of new Set(fromV2.map((o) => o.area))) {
    const names = fromV2.filter((o) => o.area === area).map((o) => o.name);
    assert.deepEqual(names, v2Order.filter((n) => names.includes(n)), area);
  }
});

test('every op: the same grant, tool, agents, agentsIf, agentGrant, flags and description', () => {
  for (const op of v2Ops) {
    const j = table.ops.find((o) => o.name === op.name);
    const pick = (o) => clean({
      grant: o.grant, tool: o.tool, agents: o.agents !== false, agentsIf: o.agentsIf, agentGrant: o.agentGrant,
      readOnly: !!o.readOnly, destructive: !!o.destructive, confirm: o.confirm, description: o.description,
    });
    const mine = pick(j);
    mine.description = v2Description(op.name, op.description, mine.description);
    mine.tool = v2Tool(op.name, op.tool, mine.tool);
    if (mine.tool === undefined) delete mine.tool;
    assert.deepEqual(mine, pick(op), op.name);
    assert.equal(!!j.routable, machines.ROUTABLE.has(op.name), `${op.name} routable`);
  }
});

test('every op: the same arguments, in the same order, with the same types and limits', () => {
  let args = 0;
  for (const op of v2Ops) {
    const j = table.ops.find((o) => o.name === op.name);
    const v2Args = Object.entries(op.args).map(([n, s]) => [n, clean(v2Arg(s))]);
    const theirs = Object.fromEntries(v2Args);
    const jArgs = withoutAdds(op.name, Object.entries(j.args.properties), j.args.required)
      .map(([n, s]) => [n, clean(jsonArg(n, s, j.args.required))])
      .map(([n, s]) => [n, theirs[n] ? v2Optional(op.name, n, s, theirs[n]) : s]);
    assert.deepEqual(jArgs, v2Args, op.name);
    assert.equal(j.args.additionalProperties, false, op.name);
    args += v2Args.length;
  }
  assert.ok(args > 250, `${args} arguments compared`);
});

test('the generated JS table (schema/gen/proto.js) is the same table', () => {
  for (const op of v2Ops) {
    const g = gen.byName[op.name];
    assert.ok(g, op.name);
    assert.equal(g.grant, op.grant, op.name);
    assert.equal(v2Tool(op.name, op.tool, g.tool), op.tool, op.name);
    assert.equal(g.agents, op.agents, op.name);
    const gArgs = withoutAdds(op.name, Object.entries(g.args), Object.keys(g.args).filter((n) => g.args[n].required));
    assert.deepEqual(gArgs.map(([n]) => n), Object.keys(op.args), op.name);
    for (const [n, s] of Object.entries(op.args)) {
      const want = clean({ ...s, maxLength: s.type === 'string' ? (s.maxLength || 10000) : undefined });
      assert.deepEqual(clean(v2Optional(op.name, n, g.args[n], want)), want, `${op.name}.${n}`);
    }
  }
});

test('ops_coverage: every op has a cli block, and every op the v2 CLI calls has a path', () => {
  for (const op of table.ops) {
    const c = op.cli || {};
    assert.ok((Array.isArray(c.path) && c.path.length) || (typeof c.none === 'string' && c.none), op.name);
  }
  // Every op name written as a literal in the v2 CLI's files, plus the ones it builds
  // (`device.${sub}`, `jobs.${sub}`, `item.${sub}`).
  const files = ['cli/faustian.js', 'cli/items.js', 'cli/devices.js', 'cli/machines.js', 'jobs/cli.js'];
  const text = files.map((f) => fs.readFileSync(path.join(V2, f), 'utf8')).join('\n');
  const called = v2Ops.map((o) => o.name).filter((n) => new RegExp(`['"\`]${n.replace(/\./g, '\\.')}['"\`]`).test(text));
  called.push('device.shutdown', 'jobs.pause', 'jobs.resume', 'item.accept', 'item.reopen', 'item.drop');
  const missing = called.filter((n) => !(table.ops.find((o) => o.name === n).cli || {}).path);
  assert.deepEqual(missing, []);
  assert.ok(called.length >= 50, `${called.length} ops called by the v2 CLI`);
});

// ED-M1-39: the grants table (schema/hub/grants.json) and the generated refusal() are v2's
// remote/agents.js for everything v2 has.
test('grants: what an agent holds by default is v2\'s AGENT_GRANTS, and refusal() says what v2 says', () => {
  const source = fs.readFileSync(path.join(V2, 'remote', 'agents.js'), 'utf8');
  const listed = /^const AGENT_GRANTS = (\[[^\]]*\]);$/m.exec(source);
  assert.ok(listed, 'AGENT_GRANTS is still a literal in v2 remote/agents.js');
  const v2Agent = JSON.parse(listed[1].replace(/'/g, '"'));
  const fromV2Grants = gen.GRANTS.filter((g) => g.since === 'v2');
  assert.deepEqual(fromV2Grants.filter((g) => g.agents === 'default').map((g) => g.name).sort(), [...v2Agent].sort());
  // v2 has no grant an agent can be given later: every other v2 grant is never an agent's.
  assert.deepEqual(fromV2Grants.filter((g) => g.agents === 'byUser'), []);
  // Every grant a v2 op names is in the table, as a v2 grant.
  const named = new Set(v2Ops.flatMap((o) => [o.grant, o.agentGrant]).filter(Boolean));
  assert.deepEqual(fromV2Grants.map((g) => g.name).sort(), [...named].sort());

  // v2's own refusal(), for every v2 op and several callers.
  const agents = require(path.join(V2, 'remote', 'agents'));
  const hub = agents.create({ windows: new Map(), clients: new Set(), ask: async () => null, toWindow: async () => null, allChats: () => [], findChat: () => null, log: () => {}, readJson: (_file, fallback) => fallback, writeJson: () => {} });
  const terminal = [...agents.GRANTS, 'control', 'items', 'projects', 'devices', 'docker'];
  const callers = [
    ['chat', v2Agent], ['chat', ['read']], ['chat', []], ['chat', [...v2Agent, 'permissions', 'control', 'projects']],
    ['terminal', terminal], ['client', ['read', 'message']], ['client', []], ['local', ['read']],
  ];
  let compared = 0;
  for (const op of v2Ops) {
    for (const [kind, grants] of callers) {
      const theirs = hub.refusal({ kind, grants: new Set(grants) }, op);
      assert.equal(gen.refusal(gen.byName[op.name], grants, kind === 'chat'), theirs, `${op.name} for ${kind} with ${grants}`);
      assert.equal(gen.refusal(gen.byName[op.name], new Set(grants), kind === 'chat'), theirs, `${op.name} (a Set)`);
      compared++;
    }
  }
  assert.ok(compared >= 900, `${compared} answers compared`);
});
