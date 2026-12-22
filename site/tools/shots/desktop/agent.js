// A scripted ACP agent for the website's captures of jobs and computers: no account, no model, no
// network. It plays a fixed, made-up turn chosen by a word in the prompt (see SCRIPTS), with tool
// calls, a reply and, for one script, a permission question; the "tests" script keeps working for
// half an hour, so a chat stays live while it is captured. Started by Faustian's job runner through
// FAUSTIAN_TEST_AGENT, as extension/test/stub-agent.js is in the tests.
const write = (m) => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...m }) + '\n');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

let nextId = 1000;
const waiting = new Map();
const ask = (method, params) => new Promise((resolve) => { const id = nextId++; waiting.set(id, resolve); write({ id, method, params }); });
const update = (sessionId, u) => write({ method: 'session/update', params: { sessionId, update: u } });
const say = (sessionId, text) => update(sessionId, { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } });
const tool = (sessionId, id, kind, title, input, output, status = 'completed') => {
  update(sessionId, { sessionUpdate: 'tool_call', toolCallId: id, title, kind, status: 'in_progress', rawInput: { command: input } });
  if (status !== 'in_progress') {
    update(sessionId, { sessionUpdate: 'tool_call_update', toolCallId: id, status, content: output ? [{ type: 'content', content: { type: 'text', text: output } }] : [] });
  } else if (output) {
    update(sessionId, { sessionUpdate: 'tool_call_update', toolCallId: id, status, content: [{ type: 'content', content: { type: 'text', text: output } }] });
  }
};

/** The turns, by a word of the prompt. Each returns when its turn ends. */
const SCRIPTS = {
  async commits(s) {
    tool(s, 'c1', 'execute', 'git log --since=yesterday main', 'git log --since=yesterday --oneline main', 'f3a91c2 Round line totals with roundMoney\n8b20e7d Apply coupons to the net price\n41cc0a9 Unlock the cart after a failed payment');
    await sleep(300);
    tool(s, 'c2', 'edit', 'Write notes/daily.md', 'notes/daily.md', '');
    await sleep(300);
    say(s, 'Three commits on main yesterday: line totals now round with `roundMoney`, coupons apply to the net price, and a failed payment unlocks the cart. The summary is in `notes/daily.md`.');
  },
  async release(s) {
    tool(s, 'r1', 'read', 'Read CHANGES.md', 'CHANGES.md', '');
    await sleep(300);
    tool(s, 'r2', 'execute', 'git log v1.4.0..main', 'git log --oneline v1.4.0..main', '12 commits');
    await sleep(300);
    say(s, '**Shop 1.5**\n\n- Prices are rounded to the cent, without the one-cent errors.\n- Coupons apply to the net price.\n- A declined card says why, and the cart stays as it was.');
  },
  async dependencies(s) {
    tool(s, 'd1', 'execute', 'npm outdated', 'npm outdated', 'vitest   2.1.8  3.0.2  3.0.2\nzod      3.23.8 3.24.1 3.24.1');
    await sleep(300);
    say(s, 'Two packages are behind. Updating them needs `npm install`.');
    await ask('session/request_permission', {
      sessionId: s,
      toolCall: { toolCallId: 'd2', title: 'npm install vitest@3 zod@3.24', kind: 'execute', rawInput: { command: 'npm install vitest@3 zod@3.24' } },
      options: [{ optionId: 'allow', name: 'Allow', kind: 'allow_once' }, { optionId: 'reject', name: 'Reject', kind: 'reject_once' }],
    });
    say(s, '\nUpdated.');
  },
  async tests(s) {
    update(s, { sessionUpdate: 'plan', entries: [{ content: 'Build the API', status: 'completed', priority: 'medium' }, { content: 'Run the integration tests', status: 'in_progress', priority: 'medium' }, { content: 'Report what failed', status: 'pending', priority: 'medium' }] });
    tool(s, 't1', 'execute', 'npm run build', 'npm run build', 'built in 14.2 s');
    tool(s, 't2', 'execute', 'npm run test:integration', 'npm run test:integration', ' ✓ orders (38 tests)\n ✓ payments (21 tests)\n … stock', 'in_progress');
    await sleep(30 * 60e3);
  },
};

let turn = null;

async function prompt(id, params) {
  const text = (params.prompt || []).map((p) => p.text || '').join('\n').toLowerCase();
  const me = { cancelled: false };
  turn = me;
  const key = Object.keys(SCRIPTS).find((k) => text.includes(k));
  if (key) { await SCRIPTS[key](params.sessionId); } else { say(params.sessionId, 'Done.'); }
  if (turn !== me) { return; }
  turn = null;
  write({ id, result: { stopReason: me.cancelled ? 'cancelled' : 'end_turn', usage: { inputTokens: 18400, outputTokens: 1200, totalTokens: 19600 } } });
}

let buffer = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', (chunk) => {
  buffer += chunk;
  let at;
  while ((at = buffer.indexOf('\n')) >= 0) {
    const line = buffer.slice(0, at);
    buffer = buffer.slice(at + 1);
    if (!line.trim()) { continue; }
    let m;
    try { m = JSON.parse(line); } catch { continue; }
    if (m.id !== undefined && !m.method) { const r = waiting.get(m.id); if (r) { waiting.delete(m.id); r(m.result); } continue; }
    switch (m.method) {
      case 'initialize': write({ id: m.id, result: { protocolVersion: 1, agentCapabilities: { loadSession: false, sessionCapabilities: { systemPrompt: {} } } } }); break;
      case 'session/new': write({ id: m.id, result: { sessionId: `demo-${process.pid}`, configOptions: [] } }); break;
      case 'session/prompt': prompt(m.id, m.params); break;
      case 'session/cancel':
        if (turn) { turn.cancelled = true; for (const [, r] of waiting) { r({ outcome: { outcome: 'cancelled' } }); } waiting.clear(); }
        break;
      default: if (m.id !== undefined) { write({ id: m.id, error: { code: -32601, message: 'not here' } }); }
    }
  }
});
process.stdin.on('end', () => process.exit(0));
