// The stub agent's conformance test: every numbered rule of SPEC.md, checked against an implementation.
// Run: node testing/stub-agent/conformance.test.js
// Another implementation: STUB_AGENT_CMD='["/path/to/stub"]' (a JSON list: the program and its arguments).
// It prints PASS/FAIL lines as v2's tests do, and fails when a rule of SPEC.md has no check.
//
// No fixed waits: a check waits for a message, for the agent's exit, or for an answer to a request
// sent after the thing under test (the agent reads its input in order, so that answer is a barrier).
// The two things the agent never reports (a file a child wrote, a child's death) are looked for with `until`.
'use strict';
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');

const CMD = process.env.STUB_AGENT_CMD ? JSON.parse(process.env.STUB_AGENT_CMD) : [process.execPath, path.join(__dirname, 'stub-agent.js')];
const LIMIT = Number(process.env.STUB_SPEC_LIMIT_MS) || 20000;
const WINDOWS = process.platform === 'win32';

let passed = 0;
let failed = 0;
let skipped = 0;
const covered = new Set();
function check(rules, name, ok, extra) {
  for (const r of rules.split(' ')) { covered.add(r); }
  if (ok) { passed++; } else { failed++; }
  console.log(ok ? 'PASS' : 'FAIL', `[${rules}]`, name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra)));
}
function skip(rules, name, why) {
  for (const r of rules.split(' ')) { covered.add(r); }
  skipped++;
  console.log('SKIP', `[${rules}]`, name, `(${why})`);
}
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const agents = new Set();
/** One running agent and everything it wrote. */
class Agent {
  constructor(env = {}) {
    // The test's own STUB_AGENT_* settings must not leak into the agent under test.
    const base = Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('STUB_AGENT_')));
    this.child = spawn(CMD[0], CMD.slice(1), { env: { ...base, ...env }, stdio: ['pipe', 'pipe', 'pipe'] });
    this.messages = []; // parsed, in order
    this.lines = []; // as written
    this.stderr = '';
    this.waiters = [];
    this.nextId = 1;
    this.exit = null;
    agents.add(this);
    let buffer = '';
    this.child.stdout.setEncoding('utf8');
    this.child.stdout.on('data', (d) => {
      buffer += d;
      let at;
      while ((at = buffer.indexOf('\n')) >= 0) {
        const line = buffer.slice(0, at);
        buffer = buffer.slice(at + 1);
        this.lines.push(line);
        try { this.messages.push(JSON.parse(line)); } catch { this.messages.push({ notJson: line }); }
      }
      this.poke();
    });
    this.child.stderr.setEncoding('utf8');
    this.child.stderr.on('data', (d) => { this.stderr += d; });
    this.child.stdin.on('error', () => {});
    // 'close' comes after the output streams have ended, so nothing the agent wrote is missed.
    this.closed = new Promise((resolve) => this.child.on('close', (code, signal) => { this.exit = { code, signal }; agents.delete(this); this.poke(); resolve(this.exit); }));
  }

  poke() { this.waiters = this.waiters.filter((w) => !w()); }

  /** The first message that fits, already seen or still to come. */
  waitFor(fits, what) {
    return new Promise((resolve, reject) => {
      let timer = null;
      const look = () => {
        const m = this.messages.find(fits);
        if (m) { clearTimeout(timer); resolve(m); return true; }
        if (this.exit) { clearTimeout(timer); reject(new Error(`the agent exited before ${what}`)); return true; }
        return false;
      };
      if (look()) { return; }
      timer = setTimeout(() => { this.waiters = this.waiters.filter((w) => w !== look); reject(new Error(`no ${what} within ${LIMIT} ms`)); }, LIMIT);
      this.waiters.push(look);
    });
  }

  send(m) { this.child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...m })}\n`); }
  /** Sends a request; its id at once, its answer (result or error) as a promise. */
  request(method, params) {
    const id = this.nextId++;
    this.send({ id, method, params });
    const answer = this.waitFor((m) => m.id === id && !m.method, `answer to ${method}`);
    answer.catch(() => {});
    return { id, answer };
  }
  call(method, params) { return this.request(method, params).answer; }
  /** Returns when the agent has read everything sent so far. */
  barrier() { return this.call('stub/unknown-method', {}); }
  prompt(sessionId, text) { return this.request('session/prompt', { sessionId, prompt: [{ type: 'text', text }] }); }
  cancel(sessionId) { this.send({ method: 'session/cancel', params: { sessionId } }); }
  answered(id) { return this.messages.some((m) => m.id === id && !m.method); }
  updates(kind) { return this.messages.filter((m) => m.method === 'session/update' && (!kind || m.params.update.sessionUpdate === kind)).map((m) => m.params.update); }
  said() { return this.updates('agent_message_chunk').map((u) => u.content.text); }
  waitSaid(text) { return this.waitFor((m) => m.method === 'session/update' && m.params.update.sessionUpdate === 'agent_message_chunk' && m.params.update.content.text === text, `"${text.trim()}" said`); }
  waitPermission() { return this.waitFor((m) => m.method === 'session/request_permission' && !m.taken && (m.taken = true), 'permission request'); }
  end() { this.child.stdin.end(); return this.closed; }
}

/** An agent with a session open. */
async function open(env = {}, sessionParams = {}) {
  const a = new Agent(env);
  const init = await a.call('initialize', { protocolVersion: 1 });
  const session = await a.call('session/new', { cwd: os.tmpdir(), mcpServers: [], ...sessionParams });
  return { a, init, session, sid: session.result && session.result.sessionId };
}

/** One whole turn: every permission request is answered with `answer`; then the agent is closed. */
async function turn(text, env = {}, answer = { result: { outcome: { outcome: 'selected', optionId: 'allow' } } }) {
  const { a, sid } = await open(env);
  const p = a.prompt(sid, text);
  const asked = [];
  const onMessage = () => {
    for (const m of a.messages) {
      if (m.method === 'session/request_permission' && !m.taken) { m.taken = true; asked.push(m.params); a.send({ id: m.id, ...answer }); }
    }
    return false;
  };
  a.waiters.push(onMessage);
  onMessage();
  const response = await p.answer;
  const exit = await a.end();
  return { a, sid, asked, response, said: a.said(), result: response.result, error: response.error, exit };
}

/** Waits for something the agent does not report. */
async function until(test, what) {
  const start = Date.now();
  while (!test()) {
    if (Date.now() - start > LIMIT) { throw new Error(`no ${what} within ${LIMIT} ms`); }
    await new Promise((r) => setTimeout(r, 20));
  }
}
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch (err) { return err.code === 'EPERM'; } };
const readLog = (file) => (fs.existsSync(file) ? fs.readFileSync(file, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)) : []);
const END = { stopReason: 'end_turn', usage: { inputTokens: 10, outputTokens: 0, totalTokens: 10 } };
const OPTIONS = [{ optionId: 'allow', name: 'Allow', kind: 'allow_once' }, { optionId: 'always', name: 'Always', kind: 'allow_always' }, { optionId: 'reject', name: 'Reject', kind: 'reject_once' }];
const MODE = { id: 'mode', name: 'Mode', category: 'mode', currentValue: 'default', options: [{ value: 'default', name: 'Default' }, { value: 'plan', name: 'Plan' }, { value: 'bypassPermissions', name: 'Bypass Permissions' }] };
const MODEL = { id: 'model', name: 'Model', category: 'model', currentValue: 'sonnet', options: [{ value: 'sonnet', name: 'Sonnet' }, { value: 'opus', name: 'Opus' }] };

const tests = [];
const test = (name, fn) => tests.push({ name, fn });
let dir = '';
let fileNo = 0;
const tmp = (name) => path.join(dir, `${++fileNo}-${name}`);

// ---------- §1 Transport and session methods ----------

test('transport', async () => {
  const a = new Agent();
  a.child.stdin.write('\n   \nthis is not json\n{"half":\n');
  const init = await a.call('initialize', { protocolVersion: 1 });
  check('T-2', 'empty lines and lines that are not JSON are skipped', !!init.result, init);
  check('T-5 R-1', 'initialize: protocol 1, no loadSession, systemPrompt capability', same(init.result, { protocolVersion: 1, agentCapabilities: { loadSession: false, sessionCapabilities: { systemPrompt: {} } } }), init);
  const unknown = await a.call('stub/unknown-method', {});
  a.send({ method: 'stub/unknown-notification', params: {} });
  const session = await a.call('session/new', { cwd: os.tmpdir(), mcpServers: [] });
  check('T-3', 'an unknown request gets -32601; an unknown notification is ignored', unknown.error && unknown.error.code === -32601 && !!session.result && a.messages.length === 3, { unknown, n: a.messages.length });
  check('T-6', 'session/new: a session id and the mode and model options', typeof session.result.sessionId === 'string' && session.result.sessionId.length > 0 && same(session.result.configOptions, [MODE, MODEL]), session);
  const set = await a.call('session/set_config_option', { sessionId: session.result.sessionId, configId: 'model', value: 'opus' });
  const bad = await a.call('session/set_config_option', { sessionId: session.result.sessionId, configId: 'model', value: 'no-such-model' });
  const badId = await a.call('session/set_config_option', { sessionId: session.result.sessionId, configId: 'nothing', value: 'opus' });
  const mode = await a.call('session/set_config_option', { sessionId: session.result.sessionId, configId: 'mode', value: 'plan' });
  check('T-7', 'set_config_option changes the value; an unknown value or option gets -32602',
    same(set.result, { configOptions: [MODE, { ...MODEL, currentValue: 'opus' }] }) && bad.error && bad.error.code === -32602 && badId.error && badId.error.code === -32602
    && same(mode.result, { configOptions: [{ ...MODE, currentValue: 'plan' }, { ...MODEL, currentValue: 'opus' }] }), { set, bad, badId, mode });
  const exit = await a.end();
  check('T-4', 'stdin closed: exit code 0', exit.code === 0, exit);
  check('T-1', 'every line written is one JSON-RPC 2.0 message', a.lines.length > 0 && a.messages.every((m) => m.jsonrpc === '2.0'), a.lines);
});

test('models per tool', async () => {
  const want = {
    codex: [['gpt-5-codex', 'GPT-5 Codex']], gemini: [['gemini-2.5-pro', 'Gemini 2.5 Pro']], grok: [['grok-4', 'Grok 4']],
    antigravity: [['gemini-3-pro', 'Gemini 3 Pro']], opencode: [['default', 'OpenCode']],
    deepseek: [['deepseek/deepseek-flash', 'DeepSeek/DeepSeek Flash'], ['opencode/big-pickle', 'OpenCode Zen/Big Pickle'], ['opencode/flint-40b-free', 'OpenCode Zen/Flint 40B Free']],
  };
  const wrong = [];
  await Promise.all(Object.entries(want).map(async ([tool, models]) => {
    const { a, session } = await open({ STUB_AGENT_TOOL: tool });
    const model = session.result.configOptions[1];
    if (!same(model, { ...MODEL, currentValue: models[0][0], options: models.map(([value, name]) => ({ value, name })) }) || !same(session.result.configOptions[0], MODE)) { wrong.push({ tool, model }); }
    await a.end();
  }));
  check('T-8', 'STUB_AGENT_TOOL: the models of codex, gemini, grok, antigravity, opencode and deepseek', !wrong.length, wrong);
});

// ---------- §2 How a message is read ----------

test('reading a message', async () => {
  const plain = await turn('Merhaba, şu dosyaya bakar mısın?\nİki satırlı bir mesaj.');
  check('S-5', 'a message with no instruction says nothing and ends with end_turn and 10 tokens', !plain.a.updates().length && same(plain.result, END), plain.response);

  const { a, sid } = await open();
  const p = a.request('session/prompt', { sessionId: sid, prompt: [{ type: 'text', text: 'REPLY: one' }, { type: 'image', data: '' }, { type: 'text', text: 'REPLY: two\nREPLY: three' }] });
  await p.answer;
  check('S-1', 'the text blocks of a prompt are joined with a newline', same(a.said(), ['one\n', 'two\n', 'three\n']), a.said());
  await a.end();

  const forms = await turn('Lütfen şunu yap:\n   REPLY:   spaced   \nREPLY:tight\nreply: lower\nReply: mixed\nREPLY : space before colon\nNOTE: not an instruction\nREPLYX: neither\n- REPLY: in a list\nREPLY: last');
  check('S-2 REPLY-1', 'NAME: argument, space dropped, capitals only; other lines do nothing', same(forms.said, ['spaced\n', 'tight\n', 'last\n']) && same(forms.result, END), forms.said);

  const order = await turn('REPLY: 1\nTOOL: pending\nREPLY: 2\nPERMIT: {"title":"x"}\nREPLY: 3\nSLEEP: 1\nREPLY: 4');
  const kinds = order.a.messages.filter((m) => m.method).map((m) => (m.method === 'session/update' ? (m.params.update.content ? m.params.update.content.text.trim() : m.params.update.sessionUpdate) : m.method));
  check('S-3', 'instructions run in the order written, each after the one before has finished', same(kinds, ['1', 'tool_call', '2', 'session/request_permission', 'permission x: allow', '3', '4']), kinds);
  const updates = order.a.messages.filter((m) => m.method === 'session/update');
  check('S-4', 'every update is a session/update for the prompt\'s session; a said text is an agent_message_chunk',
    updates.every((m) => m.params.sessionId === order.sid && m.id === undefined) && same(updates[0].params, { sessionId: order.sid, update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: '1\n' } } }), updates[0]);
});

// ---------- §3 Instructions ----------

test('PERMIT', async () => {
  const call = { title: 'git push', kind: 'execute', rawInput: { command: 'git push' } };
  const allow = await turn(`PERMIT: ${JSON.stringify(call)}\nREPLY: after`);
  const asked = allow.asked[0] || {};
  const { toolCallId, ...rest } = asked.toolCall || {};
  check('PERMIT-1', 'asks with session/request_permission: the tool call with an id, and the three options',
    allow.asked.length === 1 && asked.sessionId === allow.sid && same(rest, call) && typeof toolCallId === 'string' && toolCallId.length > 0 && same(asked.options, OPTIONS), asked);
  const own = await turn('PERMIT: {"toolCallId":"mine","title":"t"}');
  check('PERMIT-1', 'a tool call\'s own id is kept', own.asked[0].toolCall.toolCallId === 'mine', own.asked);
  check('PERMIT-2', 'says the option that was chosen, then goes on', same(allow.said, ['permission git push: allow\n', 'after\n']) && same(allow.result, END), allow.said);
  const reject = await turn('PERMIT: {"title":"rm"}', {}, { result: { outcome: { outcome: 'selected', optionId: 'reject' } } });
  const always = await turn('PERMIT: {"kind":"edit"}', {}, { result: { outcome: { outcome: 'selected', optionId: 'always' } } });
  check('PERMIT-2', 'reject and always are said the same way; no title is an empty title', same(reject.said, ['permission rm: reject\n']) && same(always.said, ['permission : always\n']), [reject.said, always.said]);
  const cancelled = await turn('PERMIT: {"title":"a"}\nREPLY: on', {}, { result: { outcome: { outcome: 'cancelled' } } });
  const none = await turn('PERMIT: {"title":"b"}\nREPLY: on', {}, { result: {} });
  const error = await turn('PERMIT: {"title":"c"}\nREPLY: on', {}, { error: { code: -32603, message: 'no' } });
  check('PERMIT-3', 'another outcome is "cancelled", no outcome or an error is "none"; the script goes on',
    same(cancelled.said, ['permission a: cancelled\n', 'on\n']) && same(none.said, ['permission b: none\n', 'on\n']) && same(error.said, ['permission c: none\n', 'on\n']) && same(error.result, END), [cancelled.said, none.said, error.said]);
});

test('SLEEP and AWAIT', async () => {
  const { a, sid } = await open();
  // The clock starts before the prompt is sent, so the sleep lies wholly inside the measured time
  // and a busy machine can only make it longer. A timer may fire a millisecond early; 140 allows for it.
  const start = process.hrtime.bigint();
  const p = a.prompt(sid, 'REPLY: before\nSLEEP: 150\nREPLY: after');
  await a.waitSaid('after\n');
  const ms = Number(process.hrtime.bigint() - start) / 1e6;
  check('SLEEP-1', 'waits at least that long before the next instruction', ms >= 140 && same(a.said(), ['before\n', 'after\n']) && same((await p.answer).result, END), { ms });
  // On a busy machine the time alone proves little, so also by order: a LATER of 40 ms fires inside
  // a SLEEP of 400 ms. Both are timers of the one agent, so the order does not depend on the machine.
  const b = await open();
  await b.a.prompt(b.sid, 'LATER: 40\nSLEEP: 400\nREPLY: slept').answer;
  const order = b.a.said();
  check('SLEEP-1', 'the script stands still meanwhile: a LATER due inside the sleep fires before the next instruction', same(order, ['a scheduled wakeup fired; checking\n', 'slept\n']), order);
  await b.a.end();

  const gate = tmp('gate');
  const q = a.prompt(sid, `REPLY: waiting\nAWAIT: ${gate}\nREPLY: through`);
  await a.waitSaid('waiting\n');
  await a.barrier();
  const held = !a.said().includes('through\n') && !a.answered(q.id);
  fs.writeFileSync(gate, '');
  const done = await q.answer;
  check('AWAIT-1', 'waits until the file exists', held && a.said().includes('through\n') && same(done.result, END), { held, said: a.said() });
  const r = a.prompt(sid, `AWAIT: ${gate}\nREPLY: at once`);
  check('AWAIT-1', 'a file that is already there is no wait', same((await r.answer).result, END) && a.said().includes('at once\n'), a.said());

  const never = tmp('never');
  const s = a.prompt(sid, `REPLY: stuck\nAWAIT: ${never}\nREPLY: not said\nFAIL: not said either`);
  await a.waitSaid('stuck\n');
  a.cancel(sid);
  const stopped = await s.answer;
  check('AWAIT-2 C-1', 'a cancel ends the wait: no further instruction, stopReason cancelled, no OUTCOME line',
    same(stopped.result, { stopReason: 'cancelled' }) && !a.said().includes('not said\n') && !a.said().some((t) => t.startsWith('OUTCOME')), { stopped, said: a.said() });
  await a.end();
});

test('HANG', async () => {
  const log = tmp('hang.log');
  const { a, sid } = await open({ STUB_AGENT_LOG: log });
  const p = a.prompt(sid, 'REPLY: before the hang\nHANG\nREPLY: never');
  await a.waitSaid('before the hang\n');
  a.cancel(sid);
  const alive1 = await a.barrier();
  a.cancel(sid);
  const option = await a.call('session/set_config_option', { sessionId: sid, configId: 'mode', value: 'plan' });
  const exit = await a.end();
  check('HANG-1', 'the turn is never answered; what was said before it stays', !a.answered(p.id) && same(a.said(), ['before the hang\n']), a.lines);
  check('HANG-2', 'cancel does nothing to a hanging turn; other requests are still answered', !a.answered(p.id) && alive1.error.code === -32601 && !!option.result && exit.code === 0, { alive1, option, exit });
  const events = readLog(log);
  check('L-2', 'log: hanging, and cancel with hang true', events.some((e) => e.event === 'hanging') && events.filter((e) => e.event === 'cancel').length === 2 && events.filter((e) => e.event === 'cancel').every((e) => e.hang === true), events);
});

test('USAGE and FAIL', async () => {
  const usage = await turn('USAGE: 5\nREPLY: x\nUSAGE: 900');
  check('USAGE-1', 'sets the tokens of the answer; the last one wins', same(usage.result, { stopReason: 'end_turn', usage: { inputTokens: 900, outputTokens: 0, totalTokens: 900 } }), usage.response);
  const fail = await turn('REPLY: first\nFAIL: tests are red\nREPLY: second');
  check('FAIL-1', 'OUTCOME: failed: reason is the last thing said, with no newline; later instructions still run', same(fail.said, ['first\n', 'second\n', 'OUTCOME: failed: tests are red']) && same(fail.result, END), fail.said);
  const bare = await turn('FAIL');
  const twice = await turn('FAIL: one\nFAIL: two');
  check('FAIL-2', 'FAIL alone is "stub failure"; the last FAIL wins', same(bare.said, ['OUTCOME: failed: stub failure']) && same(twice.said, ['OUTCOME: failed: two']), [bare.said, twice.said]);
});

test('UPDATE, TOOL and SCHEDULE', async () => {
  const update = { sessionUpdate: 'tool_call', toolCallId: 'e1', title: 'Edit a.js', kind: 'edit', status: 'completed', content: [{ type: 'diff', path: '/tmp/a.js', oldText: 'a\n', newText: 'b\n' }], extra: { nested: [1, 'iki', null] } };
  const u = await turn(`UPDATE: ${JSON.stringify(update)}`);
  check('UPDATE-1', 'the object is sent as the update, unchanged', same(u.a.updates(), [update]) && same(u.result, END), u.a.updates());

  const t = await turn('TOOL: pending\nTOOL\nTOOL: in_progress');
  const tools = t.a.updates('tool_call');
  const shape = (x, status) => { const { toolCallId, ...rest } = x; return typeof toolCallId === 'string' && toolCallId.length > 0 && same(rest, { sessionUpdate: 'tool_call', title: 'stub tool', kind: 'execute', status }); };
  check('TOOL-1', 'a tool call left in the status given (in_progress when none), each with a new id, nothing after it',
    tools.length === 3 && t.a.updates().length === 3 && shape(tools[0], 'pending') && shape(tools[1], 'in_progress') && shape(tools[2], 'in_progress') && new Set(tools.map((x) => x.toolCallId)).size === 3, tools);

  const s = await turn('SCHEDULE: {"name":"ScheduleWakeup","input":{"delaySeconds":60,"reason":"CI"},"output":"scheduled"}\nSCHEDULE: {"name":"CronDelete"}');
  const [a1, a2, b1, b2] = s.a.updates();
  const meta = (name) => ({ claudeCode: { toolName: name } });
  check('SCHEDULE-1', 'a pending tool call, then its completed update, with the tool name in _meta.claudeCode',
    s.a.updates().length === 4 && typeof a1.toolCallId === 'string' && a1.toolCallId.length > 0
    && same(a1, { sessionUpdate: 'tool_call', toolCallId: a1.toolCallId, title: 'ScheduleWakeup', kind: 'other', status: 'pending', rawInput: { delaySeconds: 60, reason: 'CI' }, _meta: meta('ScheduleWakeup') })
    && same(a2, { sessionUpdate: 'tool_call_update', toolCallId: a1.toolCallId, status: 'completed', rawOutput: 'scheduled', _meta: meta('ScheduleWakeup') }), [a1, a2]);
  check('SCHEDULE-2', 'no input is {}; no output is no rawOutput; a new id each time',
    !!b1 && !!b2 && same(b1.rawInput, {}) && !('rawOutput' in b2) && b2.status === 'completed' && b1.toolCallId === b2.toolCallId && b1.toolCallId !== a1.toolCallId, [b1, b2]);
});

test('SPAWN', async () => {
  const log = tmp('spawn.log');
  const { a, sid } = await open({ STUB_AGENT_LOG: log });
  const answer = await a.prompt(sid, 'SPAWN\nREPLY: went on').answer;
  const said = a.said();
  const pid = Number((/^spawned (\d+)\n$/.exec(said[0] || '') || [])[1]);
  const running = pid > 0 && alive(pid);
  check('SPAWN-1', 'starts a child that keeps running and says its pid', running && said[1] === 'went on\n' && same(answer.result, END), { said, running });
  check('L-2', 'log: spawned, with the child\'s pid', readLog(log).some((e) => e.event === 'spawned' && e.child === pid), readLog(log));
  await a.end();
  await until(() => !alive(pid), 'end of the spawned child').then(() => check('SPAWN-2', 'the child ends when the agent exits', true), (err) => check('SPAWN-2', 'the child ends when the agent exits', false, err.message));
});

test('CRASH and STDERR_EXIT', async () => {
  const log = tmp('crash.log');
  const { a, sid } = await open({ STUB_AGENT_LOG: log });
  const p = a.prompt(sid, 'CRASH\nREPLY: never');
  const exit = await a.closed;
  check('CRASH-1', 'exits with code 3; the turn is not answered', exit.code === 3 && !a.answered(p.id) && !a.said().length, { exit, lines: a.lines });
  check('L-2', 'log: crash', readLog(log).some((e) => e.event === 'crash'), readLog(log));

  const log2 = tmp('stderr.log');
  const b = await open({ STUB_AGENT_LOG: log2 });
  const q = b.a.prompt(b.sid, 'REPLY: before\nSTDERR_EXIT: API key is not valid\nREPLY: never');
  const exit2 = await b.a.closed;
  check('STDERR_EXIT-1', 'writes the message to stderr and exits with code 1; the turn is not answered',
    exit2.code === 1 && b.a.stderr === 'API key is not valid\n' && !b.a.answered(q.id) && same(b.a.said(), ['before\n']), { exit2, stderr: b.a.stderr, said: b.a.said() });
  check('L-2', 'log: stderr exit', readLog(log2).some((e) => e.event === 'stderr exit'), readLog(log2));
  const c = await open();
  c.a.prompt(c.sid, 'STDERR_EXIT');
  const exit3 = await c.a.closed;
  check('STDERR_EXIT-1', 'without a message it writes "stub exit"', exit3.code === 1 && c.a.stderr === 'stub exit\n', { exit3, stderr: c.a.stderr });
});

test('LATER', async () => {
  const log = tmp('later.log');
  const { a, sid } = await open({ STUB_AGENT_LOG: log });
  const p = a.prompt(sid, 'LATER: 60\nREPLY: done for now');
  const answer = await p.answer;
  const chunk = await a.waitSaid('a scheduled wakeup fired; checking\n');
  const tool = await a.waitFor((m) => m.method === 'session/update' && m.params.update.sessionUpdate === 'tool_call', 'tool call of LATER');
  const { toolCallId, ...rest } = tool.params.update;
  check('LATER-1', 'does not hold up the turn; later, with no prompt open, says it woke and reports a completed tool call',
    same(answer.result, END) && a.messages.indexOf(chunk) > a.messages.indexOf(answer) && a.messages.indexOf(tool) > a.messages.indexOf(chunk) && a.said()[0] === 'done for now\n'
    && chunk.params.sessionId === sid && tool.params.sessionId === sid && typeof toolCallId === 'string' && toolCallId.length > 0
    && same(rest, { sessionUpdate: 'tool_call', title: 'check CI', kind: 'execute', status: 'completed' }), a.lines);
  check('L-2', 'log: own turn', readLog(log).some((e) => e.event === 'own turn'), readLog(log));
  await a.end();
});

test('SHELL', async () => {
  if (WINDOWS) { skip('SHELL-1', 'SHELL runs the command with sh', 'no /bin/sh on Windows; SPEC.md §3 SHELL'); return; }
  const home = fs.realpathSync(fs.mkdtempSync(path.join(dir, 'home-')));
  const log = tmp('shell.log');
  const r = await turn('SHELL: echo out; echo err 1>&2; echo "$FAUSTIAN_CHAT"; pwd; exit 7\nREPLY: next', { HOME: home, FAUSTIAN_CHAT: 'chat-42', STUB_AGENT_LOG: log });
  const text = r.said[0] || '';
  const body = text.split('\n');
  check('SHELL-1', 'runs with sh in $HOME with the agent\'s environment; says stdout, stderr and the exit code between backtick fences',
    r.said.length === 2 && r.said[1] === 'next\n' && text.startsWith('```\n') && text.endsWith('(exit 7)\n```\n')
    && ['out', 'err', 'chat-42', home].every((l) => body.includes(l)), r.said);
  const long = await turn('SHELL: i=0; while [ $i -lt 500 ]; do echo 0123456789; i=$((i+1)); done', { HOME: home });
  const said = long.said[0] || '';
  check('SHELL-1', 'only the last 4000 characters of the output are said', said.length === '```\n'.length + 4000 + '\n```\n'.length && said.endsWith('0123456789\n(exit 0)\n```\n'), { length: said.length });
  const events = readLog(log);
  check('L-2', 'log: shell, with the command and its output', events.some((e) => e.event === 'shell' && e.command.startsWith('echo out') && e.out.includes('(exit 7)')), events);
  check('L-2', 'log: started, with the working directory and FAUSTIAN_CHAT', events[0] && events[0].event === 'started' && typeof events[0].cwd === 'string' && same(events[0].env, { FAUSTIAN_CHAT: 'chat-42' }), events[0]);
});

test('ERROR and BALANCE', async () => {
  const log = tmp('error.log');
  const e = await turn('REPLY: before\nERROR: The model is overloaded\nREPLY: never\nFAIL: never', { STUB_AGENT_LOG: log });
  check('ERROR-1', 'the turn is answered with error -32603 and the message; the script stops', same(e.error, { code: -32603, message: 'The model is overloaded' }) && e.result === undefined && same(e.said, ['before\n']), e.response);
  const bare = await turn('ERROR');
  check('ERROR-1', 'without a message it is "stub error"', same(bare.error, { code: -32603, message: 'stub error' }), bare.response);
  check('L-2', 'log: error, with the message and the model', readLog(log).some((x) => x.event === 'error' && x.message === 'The model is overloaded' && x.model === 'sonnet'), readLog(log));

  const b = await turn('BALANCE\nREPLY: never');
  const paid = await turn('BALANCE\nREPLY: never', { STUB_AGENT_TOOL: 'deepseek' });
  const want = { code: -32603, message: 'Insufficient Balance', data: { status: 402, provider: 'deepseek' } };
  check('BALANCE-1', 'on a paid model the turn ends with the 402 "Insufficient Balance" error; the script stops', same(b.error, want) && same(paid.error, want) && !b.said.length && !paid.said.length, [b.response, paid.response]);

  const { a, sid } = await open({ STUB_AGENT_TOOL: 'deepseek' });
  const results = [];
  for (const model of ['opencode/big-pickle', 'opencode/flint-40b-free', 'deepseek/deepseek-flash']) {
    await a.call('session/set_config_option', { sessionId: sid, configId: 'model', value: model });
    const r = await a.prompt(sid, `BALANCE\nREPLY: ran on ${model}`).answer;
    results.push(r.error ? 'error' : 'ok');
  }
  check('BALANCE-2', 'on a free model BALANCE does nothing and the script goes on', same(results, ['ok', 'ok', 'error']) && same(a.said(), ['ran on opencode/big-pickle\n', 'ran on opencode/flint-40b-free\n']), { results, said: a.said() });
  await a.end();
});

// ---------- §4 Cancel ----------

test('cancel', async () => {
  const log = tmp('cancel.log');
  const { a, sid } = await open({ STUB_AGENT_LOG: log });
  a.cancel(sid);
  const first = await a.prompt(sid, 'REPLY: still works').answer;
  check('C-3', 'a cancel with no turn open does nothing', same(first.result, END) && same(a.said(), ['still works\n']), first);

  const p = a.prompt(sid, 'PERMIT: {"title":"deploy"}\nREPLY: not said\nFAIL: not said');
  await a.waitPermission();
  a.cancel(sid);
  const answer = await p.answer;
  check('C-2 C-1', 'an open permission request counts as cancelled: it is said, then the turn ends with stopReason cancelled',
    same(answer.result, { stopReason: 'cancelled' }) && same(a.said().slice(1), ['permission deploy: cancelled\n']), { answer, said: a.said() });
  const next = await a.prompt(sid, 'REPLY: next turn').answer;
  check('C-1', 'the turn after a cancelled one runs as usual', same(next.result, END) && a.said().slice(-1)[0] === 'next turn\n', next);
  await a.end();
  const events = readLog(log);
  check('L-2', 'log: cancel with hang false, and the permission\'s title and outcome',
    events.filter((e) => e.event === 'cancel').length === 2 && events.filter((e) => e.event === 'cancel').every((e) => e.hang === false) && events.some((e) => e.event === 'permission' && e.title === 'deploy' && e.outcome === 'cancelled'), events);
});

// ---------- §5 Scenario files ----------

test('scenario files', async () => {
  const table = tmp('scenarios.json');
  const env = { STUB_AGENT_SCENARIOS: table };
  fs.writeFileSync(table, JSON.stringify({
    'Her gece bağımlılıkları güncelle': ['REPLY: 3 paket güncellendi'],
    'Her gece bağımlılıkları güncelle ve testleri çalıştır': [{ PERMIT: { title: 'npm test', kind: 'execute', rawInput: { command: 'npm test' } } }, 'REPLY: 412 test geçti', { USAGE: 900 }, { FAIL: null }, { TOOL: true }, { REPLY: 'bitti' }],
    '   Padded match  ': 'REPLY: one line, not a list',
    '': ['REPLY: empty match'],
    '  ': ['REPLY: blank match'],
    'Çok satır': ['REPLY: bir\niki'],
  }));
  const long = await turn('Her gece bağımlılıkları güncelle ve testleri çalıştır.\n\nYou run as a job.', env);
  check('F-2 F-4', 'the map form; of two entries that match, the longest wins', long.asked.length === 1 && long.said[0] === 'permission npm test: allow\n' && long.said[1] === '412 test geçti\n', long.said);
  check('F-5', 'a line as an object: JSON for an object or number, NAME alone for true and null, the text for a string',
    same(long.asked[0].toolCall.rawInput, { command: 'npm test' }) && long.result.usage.totalTokens === 900 && same(long.said.slice(2), ['bitti\n', 'OUTCOME: failed: stub failure'])
    && long.a.updates('tool_call').length === 1 && long.a.updates('tool_call')[0].status === 'in_progress', { said: long.said, result: long.result });
  const short = await turn('Her gece bağımlılıkları güncelle.', env);
  check('F-4', 'the shorter entry plays for a message that holds only it', same(short.said, ['3 paket güncellendi\n']) && !short.asked.length, short.said);
  const cased = await turn('her gece bağımlılıkları güncelle', env);
  const none = await turn('Merhaba', env);
  check('F-4 F-8', 'case counts, an empty text never matches; a message nothing matches plays only its own lines', !cased.said.length && !none.said.length && same(none.result, END), [cased.said, none.said]);
  const padded = await turn('Here is a Padded match in a sentence', env);
  check('F-4 F-9', 'space around the match text is dropped; a script may be one line', same(padded.said, ['one line, not a list\n']), padded.said);
  const multi = await turn('Çok satır', env);
  check('F-9', 'a string line of a scenario may hold newlines in its argument', same(multi.said, ['bir\niki\n']), multi.said);
  const both = await turn('Her gece bağımlılıkları güncelle.\nREPLY: önce bu', env);
  check('F-6', 'the message\'s own lines run first', same(both.said, ['önce bu\n', '3 paket güncellendi\n']), both.said);

  const { a, sid } = await open(env);
  await a.prompt(sid, 'Sabah PR özeti hazırla').answer;
  const before = a.said().length;
  fs.writeFileSync(table, JSON.stringify([{ match: 'Sabah PR özeti', script: ['REPLY: liste olarak'] }, { match: 'Sabah', script: ['REPLY: kısa'] }, { script: ['REPLY: no match key'] }, null]));
  await a.prompt(sid, 'Sabah PR özeti hazırla').answer;
  check('F-1 F-3', 'the list form; the file is read again at every prompt', before === 0 && same(a.said(), ['liste olarak\n']), a.said());

  const log = tmp('scenarios.log');
  fs.writeFileSync(table, '{ not json');
  const bad = await turn('Sabah PR özeti hazırla\nREPLY: own line', { ...env, STUB_AGENT_LOG: log });
  const missing = await turn('Sabah PR özeti hazırla\nREPLY: own line', { STUB_AGENT_SCENARIOS: tmp('no-such-file.json') });
  check('F-7', 'a file that is not JSON, or is missing, is no scenario and not a failure', same(bad.said, ['own line\n']) && same(bad.result, END) && bad.exit.code === 0 && same(missing.said, ['own line\n']) && same(missing.result, END), [bad.response, missing.response]);
  check('L-2', 'log: scenarios unreadable, and the prompt\'s text', readLog(log).some((e) => e.event === 'scenarios unreadable' && typeof e.error === 'string') && readLog(log).some((e) => e.event === 'prompt' && e.text === 'Sabah PR özeti hazırla\nREPLY: own line'), readLog(log));
  await a.end();
});

// ---------- §6 Continuing a chat ----------

test('continuing a chat', async () => {
  const params = (sessionId) => ({ sessionId, cwd: os.tmpdir(), mcpServers: [] });
  const off = await open();
  const offResume = await off.a.call('session/resume', params('s1'));
  const offLoad = await off.a.call('session/load', params('s1'));
  check('R-1', 'unset: session/resume and session/load get -32601', offResume.error.code === -32601 && offLoad.error.code === -32601 && !off.a.updates().length, [offResume, offLoad]);
  await off.a.end();

  const log = tmp('resume.log');
  const on = new Agent({ STUB_AGENT_RESUME: '1', STUB_AGENT_LOG: log });
  const init = await on.call('initialize', { protocolVersion: 1 });
  const resumed = await on.call('session/resume', { ...params('chat-7'), systemPrompt: { content: [{ type: 'text', text: 'note' }] } });
  const quiet = on.updates().length === 0;
  const turn1 = await on.prompt('chat-7', 'REPLY: awake').answer;
  check('R-2', 'STUB_AGENT_RESUME=1: both capabilities; resume answers with the options, and the chat takes prompts',
    same(init.result.agentCapabilities, { loadSession: true, sessionCapabilities: { systemPrompt: {}, resume: {} } }) && same(resumed.result, { configOptions: [MODE, MODEL] })
    && same(turn1.result, END) && on.messages.some((m) => m.method === 'session/update' && m.params.sessionId === 'chat-7' && m.params.update.content.text === 'awake\n'), { init, resumed });
  const at = on.messages.length;
  const loaded = await on.call('session/load', params('chat-8'));
  const played = on.messages.slice(at, on.messages.indexOf(loaded)).map((m) => [m.params.sessionId, m.params.update.sessionUpdate, m.params.update.content.text]);
  check('R-2 R-4', 'session/load plays back a question and an answer before it answers; session/resume plays nothing',
    quiet && same(loaded.result, { configOptions: [MODE, MODEL] }) && same(played, [['chat-8', 'user_message_chunk', 'earlier question'], ['chat-8', 'agent_message_chunk', 'earlier answer']]), played);
  const at2 = on.messages.length;
  const long = await on.call('session/load', params('stub-long-9'));
  const items = on.messages.slice(at2, on.messages.indexOf(long)).map((m) => m.params.update);
  const kinds = items.map((u) => (u.sessionUpdate === 'tool_call' ? `${u.kind}:${u.status}` : u.sessionUpdate));
  check('R-5', 'stub-long-N plays back N items: user, agent with Markdown, read tool call, edit tool call with a diff',
    !!long.result && same(kinds, ['user_message_chunk', 'agent_message_chunk', 'read:completed', 'edit:completed', 'user_message_chunk', 'agent_message_chunk', 'read:completed', 'edit:completed', 'user_message_chunk'])
    && /^## /.test(items[1].content.text) && items[1].content.text.includes('```') && items[3].content[0].type === 'diff' && typeof items[3].content[0].oldText === 'string' && typeof items[3].content[0].newText === 'string', kinds);
  await on.end();
  const events = readLog(log);
  check('L-2', 'log: resume and load, with the chat id and whether a note came',
    events.some((e) => e.event === 'resume' && e.sessionId === 'chat-7' && e.note === true && same(e.mcp, [])) && events.some((e) => e.event === 'load' && e.sessionId === 'chat-8' && e.note === false), events);

  const only = new Agent({ STUB_AGENT_RESUME: 'load' });
  const init2 = await only.call('initialize', { protocolVersion: 1 });
  const r2 = await only.call('session/resume', params('c'));
  const l2 = await only.call('session/load', params('c'));
  check('R-3', 'STUB_AGENT_RESUME=load: loadSession without resume; load works, resume gets -32601',
    same(init2.result.agentCapabilities, { loadSession: true, sessionCapabilities: { systemPrompt: {} } }) && r2.error.code === -32601 && !!l2.result, { init2, r2, l2 });
  await only.end();

  const refuse = await open({ STUB_AGENT_RESUME: '1', STUB_AGENT_RESUME_FAIL: '1' });
  const r3 = await refuse.a.call('session/resume', params('c'));
  const l3 = await refuse.a.call('session/load', params('c'));
  check('R-6', 'STUB_AGENT_RESUME_FAIL=1: resume gets -32002 "Resource not found"; load still works', same(r3.error, { code: -32002, message: 'Resource not found' }) && !!l3.result, { r3, l3 });
  await refuse.a.end();

  const flag = tmp('cannot-continue');
  const log2 = tmp('refused.log');
  fs.writeFileSync(flag, '');
  const gated = await open({ STUB_AGENT_RESUME: '1', STUB_AGENT_FAIL_FILE: flag, STUB_AGENT_LOG: log2 });
  const r4 = await gated.a.call('session/resume', params('c'));
  const l4 = await gated.a.call('session/load', params('c'));
  const nothingPlayed = gated.a.updates().length === 0;
  fs.rmSync(flag);
  const r5 = await gated.a.call('session/resume', params('c'));
  const l5 = await gated.a.call('session/load', params('c'));
  check('R-7', 'STUB_AGENT_FAIL_FILE: both get -32603 "stub cannot continue" while the file exists, and work when it is gone',
    same(r4.error, { code: -32603, message: 'stub cannot continue' }) && same(l4.error, r4.error) && nothingPlayed && !!r5.result && !!l5.result, { r4, l4, r5, l5 });
  await gated.a.end();
  check('L-2', 'log: continue refused, with the method', same(readLog(log2).filter((e) => e.event === 'continue refused').map((e) => e.method), ['session/resume', 'session/load']), readLog(log2));

  const slow = await open({ STUB_AGENT_RESUME: '1', STUB_AGENT_RESUME_DELAY: '150' });
  const start = process.hrtime.bigint();
  const r6 = await slow.a.call('session/resume', params('c'));
  const mid = process.hrtime.bigint();
  const l6 = await slow.a.call('session/load', params('c'));
  const ms = [Number(mid - start) / 1e6, Number(process.hrtime.bigint() - mid) / 1e6];
  // A timer may fire a millisecond early against this clock; 140 allows for it.
  check('R-8', 'STUB_AGENT_RESUME_DELAY holds back both answers', !!r6.result && !!l6.result && ms[0] >= 140 && ms[1] >= 140, ms);
  await slow.a.end();
});

// ---------- §7 MCP servers ----------

test('MCP servers', async () => {
  const server = (marker) => ({
    name: 'faustian', command: process.execPath,
    args: ['-e', 'require("fs").writeFileSync(process.argv[1], process.env.STUB_MARK + "|" + process.argv[2]); process.stdin.resume(); setInterval(() => {}, 1000)', marker, 'arg-two'],
    env: [{ name: 'STUB_MARK', value: 'from-env' }, { name: 'ELECTRON_RUN_AS_NODE', value: '1' }],
  });
  const log = tmp('mcp.log');
  const marks = [tmp('mark-new'), tmp('mark-resume'), tmp('mark-load')];
  const { a, sid } = await open({ STUB_AGENT_MCP: '1', STUB_AGENT_RESUME: '1', STUB_AGENT_LOG: log }, { mcpServers: [server(marks[0]), { name: 'http-one', type: 'http', url: 'http://127.0.0.1:9' }] });
  await a.call('session/resume', { sessionId: sid, cwd: os.tmpdir(), mcpServers: [server(marks[1])] });
  await a.call('session/load', { sessionId: sid, cwd: os.tmpdir(), mcpServers: [server(marks[2])] });
  let started = true;
  try { await until(() => marks.every((f) => fs.existsSync(f) && fs.readFileSync(f, 'utf8') === 'from-env|arg-two'), 'the three servers to start'); } catch { started = false; }
  const events = readLog(log);
  const pids = events.filter((e) => e.event === 'mcp started').map((e) => e.child);
  check('M-1', 'STUB_AGENT_MCP=1: the stdio servers of session/new, resume and load are started with their arguments and environment, and kept running',
    started && pids.length === 3 && pids.every((p) => alive(p)) && events.filter((e) => e.event === 'mcp started').every((e) => e.name === 'faustian'), { started, events });
  check('L-2', 'log: session, with the names of its servers; mcp started', events.some((e) => e.event === 'session' && same(e.mcp, ['faustian', 'http-one'])), events);
  await a.end();
  let ended = true;
  try { await until(() => pids.every((p) => !alive(p)), 'the servers to end'); } catch { ended = false; }
  check('M-1 SPAWN-2', 'the servers end with the agent', ended, pids);

  const log2 = tmp('mcp-off.log');
  const mark = tmp('mark-off');
  const off = await open({ STUB_AGENT_LOG: log2, FAUSTIAN_CHAT: 'chat-9' }, { mcpServers: [server(mark)], systemPrompt: { content: [{ type: 'text', text: 'You are in Faustian.' }, { type: 'text', text: 'Second part.' }] } });
  await off.a.prompt(off.sid, 'REPLY: x').answer;
  await off.a.call('session/set_config_option', { sessionId: off.sid, configId: 'mode', value: 'bypassPermissions' });
  await off.a.end();
  const events2 = readLog(log2);
  check('M-2', 'without it no server is started', !events2.some((e) => e.event === 'mcp started') && !fs.existsSync(mark), events2);
  check('L-1', 'the log is JSON lines of { pid, event, … }; without STUB_AGENT_LOG there is none',
    events2.length >= 4 && events2.every((e) => e.pid === off.a.child.pid && typeof e.event === 'string') && same(events2.map((e) => e.event), ['started', 'session', 'prompt', 'option']), events2);
  // Also checked in the SHELL group, which does not run on Windows.
  check('L-2', 'log: started, with the working directory and FAUSTIAN_CHAT', typeof events2[0].cwd === 'string' && events2[0].cwd.length > 0 && same(events2[0].env, { FAUSTIAN_CHAT: 'chat-9' }), events2[0]);
  check('L-2', 'log: session with the system note and cwd, the prompt, the option',
    events2[1].note === 'You are in Faustian.\nSecond part.' && events2[1].cwd === os.tmpdir() && same(events2[1].mcp, ['faustian']) && events2[2].text === 'REPLY: x' && events2[3].id === 'mode' && events2[3].value === 'bypassPermissions', events2);
});

// ---------- run ----------

/** The rule ids of SPEC.md: every "**[ID]**". */
function rules() {
  const text = fs.readFileSync(path.join(__dirname, 'SPEC.md'), 'utf8');
  return [...text.matchAll(/\*\*\[([A-Z_]+-\d+)\]\*\*/g)].map((m) => m[1]);
}

async function main() {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'stub-spec-')));
  const only = process.argv[2];
  try {
    // The groups share nothing (each has its own agents and files), so they run side by side.
    await Promise.all(tests.filter((t) => !only || t.name.includes(only)).map(async (t) => {
      try { await t.fn(); } catch (err) { failed++; console.log('FAIL', `${t.name}: ${err && err.stack ? err.stack : err}`); }
    }));
    if (!only) {
      const all = rules();
      const missing = all.filter((r) => !covered.has(r));
      const unknown = [...covered].filter((r) => !all.includes(r));
      const twice = all.filter((r, i) => all.indexOf(r) !== i);
      check('SPEC', `every rule of SPEC.md has a check (${all.length} rules)`, all.length > 0 && !missing.length, missing);
      check('SPEC', 'every check names a rule of SPEC.md, and no rule id is used twice', !unknown.filter((r) => r !== 'SPEC').length && !twice.length, { unknown, twice });
    }
  } finally {
    for (const a of agents) { try { a.child.kill(); } catch { /* gone */ } }
    fs.rmSync(dir, { recursive: true, force: true });
  }
  console.log(`\nstub-agent conformance (${CMD.map((c) => path.basename(c)).join(' ')}): ${passed} passed, ${failed} failed, ${skipped} skipped`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
