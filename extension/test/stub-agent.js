// A stand-in ACP agent for the jobs tests: no account, no model. What it does in a turn is written
// in the prompt, one instruction per line:
//   REPLY: text                    says the text
//   PERMIT: {json toolCall}        asks permission for that tool call; says how it was answered
//   SLEEP: ms                      waits
//   HANG                           never ends the turn, and ignores session/cancel
//   USAGE: n                       reports n tokens for the turn
//   FAIL: reason                   ends its reply with OUTCOME: failed: reason
//   UPDATE: {json}                 sends that session update as it is (a tool call with a diff, …)
// It logs what it saw (its pid, the system note, prompts, permission answers) as JSON lines to
// $STUB_AGENT_LOG, so a test can check it.
//
// A scenario file keeps the script out of the message, so a scene's chats and jobs read as a person
// wrote them: $STUB_AGENT_SCENARIOS names a JSON file, read at each prompt, of
//   { "<text in the message>": [<line>, …], … }   or   [{ "match": "<text>", "script": [<line>, …] }, …]
// A message that contains a match (the longest one wins) is played as if those lines followed it.
// A line is a string ("REPLY: Tamam", "HANG") or an object of one instruction, whose value is sent
// as JSON when it is not a string ({ "PERMIT": { "title": "git push", "kind": "execute" } }).
// Instructions written in the message itself still work, before the scenario's.
const fs = require('fs');

const LOG = process.env.STUB_AGENT_LOG || '';
const log = (event, data = {}) => { if (LOG) { try { fs.appendFileSync(LOG, JSON.stringify({ pid: process.pid, event, ...data }) + '\n'); } catch { /* ignore */ } } };
const write = (m) => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...m }) + '\n');

let nextId = 1000;
const waiting = new Map();
const ask = (method, params) => new Promise((resolve) => { const id = nextId++; waiting.set(id, resolve); write({ id, method, params }); });
const say = (sessionId, text) => write({ method: 'session/update', params: { sessionId, update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } } } });

const options = {
  mode: { id: 'mode', name: 'Mode', category: 'mode', currentValue: 'default', options: [{ value: 'default', name: 'Default' }, { value: 'plan', name: 'Plan' }, { value: 'bypassPermissions', name: 'Bypass Permissions' }] },
  model: { id: 'model', name: 'Model', category: 'model', currentValue: 'sonnet', options: [{ value: 'sonnet', name: 'Sonnet' }, { value: 'opus', name: 'Opus' }] },
};
// Run in a window for a tool other than Claude (STUB_AGENT_TOOL), it offers that tool's kind of models.
const OTHER_MODELS = { codex: ['gpt-5-codex', 'GPT-5 Codex'], gemini: ['gemini-2.5-pro', 'Gemini 2.5 Pro'], grok: ['grok-4', 'Grok 4'], antigravity: ['gemini-3-pro', 'Gemini 3 Pro'], opencode: ['default', 'OpenCode'] };
if (OTHER_MODELS[process.env.STUB_AGENT_TOOL]) {
  const [value, name] = OTHER_MODELS[process.env.STUB_AGENT_TOOL];
  options.model = { ...options.model, currentValue: value, options: [{ value, name }] };
}
const configOptions = () => Object.values(options);
let turn = null; // { id, cancelled, hang }

/** The scenario's lines for a message ($STUB_AGENT_SCENARIOS), or [] when none matches. */
function scenarioLines(text) {
  const file = process.env.STUB_AGENT_SCENARIOS;
  if (!file) { return []; }
  let table;
  try { table = JSON.parse(fs.readFileSync(file, 'utf8')); } catch (err) { log('scenarios unreadable', { error: err.message }); return []; }
  const entries = Array.isArray(table) ? table : Object.entries(table || {}).map(([match, script]) => ({ match, script }));
  const hit = entries.filter((e) => e && typeof e.match === 'string' && e.match.trim() && text.includes(e.match.trim())).sort((a, b) => b.match.length - a.match.length)[0];
  if (!hit) { return []; }
  const script = Array.isArray(hit.script) ? hit.script : [hit.script];
  return script.flatMap((l) => {
    if (typeof l === 'string') { return [l]; }
    if (!l || typeof l !== 'object') { return []; }
    return Object.entries(l).map(([cmd, arg]) => (arg === true || arg === null ? cmd : `${cmd}: ${typeof arg === 'string' ? arg : JSON.stringify(arg)}`));
  });
}

log('started', { cwd: process.cwd(), env: { FAUSTIAN_CHAT: process.env.FAUSTIAN_CHAT || '' } });

async function prompt(id, params) {
  const text = (params.prompt || []).map((p) => p.text || '').join('\n');
  log('prompt', { text });
  const me = { id, cancelled: false, hang: false };
  turn = me;
  const sessionId = params.sessionId;
  let usage = 10;
  let fail = '';
  const lines = [...text.split('\n'), ...scenarioLines(text)];
  for (const line of lines) {
    if (me.cancelled) { break; }
    const [, cmd, arg] = /^(\w+)(?::\s*([\s\S]*))?$/.exec(line.trim()) || [];
    if (cmd === 'REPLY') { say(sessionId, arg + '\n'); }
    if (cmd === 'USAGE') { usage = Number(arg) || 0; }
    if (cmd === 'FAIL') { fail = arg || 'stub failure'; }
    if (cmd === 'SLEEP') { await new Promise((r) => setTimeout(r, Number(arg) || 0)); }
    if (cmd === 'UPDATE') { write({ method: 'session/update', params: { sessionId, update: JSON.parse(arg) } }); }
    if (cmd === 'HANG') { me.hang = true; log('hanging'); return; }
    if (cmd === 'PERMIT') {
      const toolCall = JSON.parse(arg);
      const answer = await ask('session/request_permission', {
        sessionId,
        toolCall: { toolCallId: `t${nextId}`, ...toolCall },
        options: [{ optionId: 'allow', name: 'Allow', kind: 'allow_once' }, { optionId: 'always', name: 'Always', kind: 'allow_always' }, { optionId: 'reject', name: 'Reject', kind: 'reject_once' }],
      });
      const outcome = answer && answer.outcome ? (answer.outcome.outcome === 'selected' ? answer.outcome.optionId : 'cancelled') : 'none';
      log('permission', { title: toolCall.title || '', outcome });
      say(sessionId, `permission ${toolCall.title || ''}: ${outcome}\n`);
    }
  }
  if (turn !== me) { return; }
  turn = null;
  if (me.cancelled) { write({ id, result: { stopReason: 'cancelled' } }); return; }
  if (fail) { say(sessionId, `OUTCOME: failed: ${fail}`); }
  write({ id, result: { stopReason: 'end_turn', usage: { inputTokens: usage, outputTokens: 0, totalTokens: usage } } });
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
      case 'session/new': {
        const note = m.params && m.params.systemPrompt ? (m.params.systemPrompt.content || []).map((c) => c.text).join('\n') : '';
        log('session', { cwd: m.params.cwd, note, mcp: (m.params.mcpServers || []).map((s) => s.name) });
        write({ id: m.id, result: { sessionId: `stub-${process.pid}`, configOptions: configOptions() } });
        break;
      }
      case 'session/set_config_option': {
        const o = options[m.params.configId];
        if (!o || !o.options.some((c) => c.value === m.params.value)) { write({ id: m.id, error: { code: -32602, message: 'no such value' } }); break; }
        o.currentValue = m.params.value;
        log('option', { id: o.id, value: o.currentValue });
        write({ id: m.id, result: { configOptions: configOptions() } });
        break;
      }
      case 'session/prompt': prompt(m.id, m.params); break;
      case 'session/cancel':
        log('cancel', { hang: !!(turn && turn.hang) });
        if (turn && !turn.hang) { turn.cancelled = true; for (const [, r] of waiting) { r({ outcome: { outcome: 'cancelled' } }); } waiting.clear(); }
        break;
      default: if (m.id !== undefined) { write({ id: m.id, error: { code: -32601, message: 'not here' } }); }
    }
  }
});
process.stdin.on('end', () => process.exit(0));
