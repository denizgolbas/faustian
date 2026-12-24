// A stand-in ACP agent for the jobs tests: no account, no model. What it does in a turn is written
// in the prompt, one instruction per line:
//   REPLY: text                    says the text
//   PERMIT: {json toolCall}        asks permission for that tool call; says how it was answered
//   SLEEP: ms                      waits
//   AWAIT: file                    waits until the file exists (or the turn is cancelled): a test
//                                  ends a long turn when it is ready, not after a guessed time
//   HANG                           never ends the turn, and ignores session/cancel
//   USAGE: n                       reports n tokens for the turn
//   FAIL: reason                   ends its reply with OUTCOME: failed: reason
//   UPDATE: {json}                 sends that session update as it is (a tool call with a diff, …)
//   SPAWN                          starts a long-running child process (a stand-in dev server)
//   TOOL: status                   reports a tool call left in that status (pending, in_progress)
//   SCHEDULE: {json}               reports a completed Claude Code tool call: {name, input, output}
//                                  (ScheduleWakeup, CronCreate, CronDelete, Monitor…), as the adapter does
//   CRASH                          exits in the middle of the turn (an agent that dies)
//   LATER: ms                      after the turn, works on its own (as a scheduled wakeup firing does):
//                                  sends a few updates with no prompt of the client's open
//   SHELL: command                 runs the command with sh, in the agent's environment (its PATH and
//                                  FAUSTIAN_CHAT), as an agent's shell tool does; says its output
//   ERROR: message                 ends the turn with that error from the agent (a provider's refusal)
//   BALANCE                        a provider out of balance: unless a free model is in use, the turn
//                                  ends with DeepSeek's "Insufficient Balance" error (402)
//   STDERR_EXIT: message           writes the message to stderr and exits (an agent that quit with it)
// With STUB_AGENT_RESUME=1 it can also continue a chat (session/resume, and session/load, which
// plays back a few messages; a chat id `stub-long-N` plays back N items of a long chat), as
// Claude Code does when a sleeping chat wakes. With STUB_AGENT_MCP=1 it starts the stdio MCP servers
// it is given, as a child process each, and initializes each and lists its tools, as Claude Code does, then calls list_chats once.
// With STUB_AGENT_FAIL_FILE set, session/resume and session/load fail while that file exists (a
// chat that cannot be woken); STUB_AGENT_RESUME_DELAY delays their answer by that many ms.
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
const { spawn } = require('child_process');

// '1': session/resume and session/load; 'load': session/load only.
const RESUME = ['1', 'load'].includes(process.env.STUB_AGENT_RESUME);
const children = [];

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
// DeepSeek runs on OpenCode: its DeepSeek model first, then OpenCode Zen's free models, as OpenCode lists them.
if (process.env.STUB_AGENT_TOOL === 'deepseek') {
  options.model = { ...options.model, currentValue: 'deepseek/deepseek-flash', options: [{ value: 'deepseek/deepseek-flash', name: 'DeepSeek/DeepSeek Flash' }, { value: 'opencode/big-pickle', name: 'OpenCode Zen/Big Pickle' }, { value: 'opencode/flint-40b-free', name: 'OpenCode Zen/Flint 40B Free' }] };
}
const freeInUse = () => /(^|[\s/-])free\b|big-pickle/i.test(options.model.currentValue);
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
    if (cmd === 'AWAIT') { while (!me.cancelled && !fs.existsSync(String(arg || '').trim())) { await new Promise((r) => setTimeout(r, 50)); } }
    if (cmd === 'UPDATE') { write({ method: 'session/update', params: { sessionId, update: JSON.parse(arg) } }); }
    if (cmd === 'SPAWN') {
      const child = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' }, stdio: 'ignore' });
      children.push(child);
      log('spawned', { child: child.pid });
      say(sessionId, `spawned ${child.pid}\n`);
    }
    if (cmd === 'TOOL') { write({ method: 'session/update', params: { sessionId, update: { sessionUpdate: 'tool_call', toolCallId: `tool${nextId++}`, title: 'stub tool', kind: 'execute', status: arg || 'in_progress' } } }); }
    if (cmd === 'SCHEDULE') {
      const t = JSON.parse(arg);
      const toolCallId = `sched${nextId++}`;
      write({ method: 'session/update', params: { sessionId, update: { sessionUpdate: 'tool_call', toolCallId, title: t.name, kind: 'other', status: 'pending', rawInput: t.input || {}, _meta: { claudeCode: { toolName: t.name } } } } });
      write({ method: 'session/update', params: { sessionId, update: { sessionUpdate: 'tool_call_update', toolCallId, status: 'completed', ...(t.output !== undefined ? { rawOutput: t.output } : {}), _meta: { claudeCode: { toolName: t.name } } } } });
    }
    if (cmd === 'LATER') {
      const ms = Number(arg) || 0;
      setTimeout(() => {
        log('own turn');
        say(sessionId, 'a scheduled wakeup fired; checking\n');
        write({ method: 'session/update', params: { sessionId, update: { sessionUpdate: 'tool_call', toolCallId: `own${nextId++}`, title: 'check CI', kind: 'execute', status: 'completed' } } });
      }, ms);
    }
    if (cmd === 'SHELL') {
      const out = await new Promise((resolve) => {
        const child = spawn('/bin/sh', ['-c', arg || 'true'], { cwd: process.env.HOME, env: process.env, stdio: ['ignore', 'pipe', 'pipe'] });
        let text = '';
        child.stdout.on('data', (d) => { text += d; });
        child.stderr.on('data', (d) => { text += d; });
        child.on('error', (err) => resolve(String(err.message)));
        child.on('exit', (code) => resolve(`${text}(exit ${code})`));
      });
      log('shell', { command: arg, out: out.slice(-2000) });
      say(sessionId, '```\n' + out.slice(-4000) + '\n```\n');
    }
    if (cmd === 'CRASH') { log('crash'); process.exit(3); }
    if (cmd === 'ERROR' || (cmd === 'BALANCE' && !freeInUse())) {
      const message = cmd === 'ERROR' ? arg || 'stub error' : 'Insufficient Balance';
      log('error', { message, model: options.model.currentValue });
      if (turn === me) { turn = null; }
      write({ id, error: { code: -32603, message, ...(cmd === 'BALANCE' ? { data: { status: 402, provider: 'deepseek' } } : {}) } });
      return;
    }
    if (cmd === 'STDERR_EXIT') { process.stderr.write(`${arg || 'stub exit'}\n`); log('stderr exit'); setTimeout(() => process.exit(1), 20); return; }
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

/** Starts the stdio MCP servers it was given, with STUB_AGENT_MCP=1 (they are only kept running). */
function startServers(list) {
  if (process.env.STUB_AGENT_MCP !== '1') { return; }
  for (const srv of list || []) {
    if (!srv.command) { continue; }
    const env = { ...process.env };
    for (const e of srv.env || []) { env[e.name] = e.value; }
    const child = spawn(srv.command, srv.args || [], { env, stdio: ['pipe', 'pipe', 'ignore'] });
    child.on('error', () => {});
    children.push(child);
    log('mcp started', { name: srv.name, child: child.pid });
    // As Claude Code does: initialize, then list the tools; the names go to the log, and list_chats
    // tells which chat the server takes this agent for.
    let buffer = '';
    child.stdout.on('data', (d) => {
      buffer += d;
      let at;
      while ((at = buffer.indexOf('\n')) >= 0) {
        let m;
        try { m = JSON.parse(buffer.slice(0, at)); } catch { m = null; }
        buffer = buffer.slice(at + 1);
        if (m && m.id === 2 && m.result) {
          log('mcp tools', { name: srv.name, child: child.pid, tools: (m.result.tools || []).map((t) => t.name) });
          if (m.result.tools.some((t) => t.name === 'list_chats')) { send({ id: 3, method: 'tools/call', params: { name: 'list_chats', arguments: {} } }); }
        }
        // Which chat the server says this agent is (`you`), so a test sees each chat call as itself.
        if (m && m.id === 3 && m.result) { const chats = (m.result.structuredContent || {}).chats || []; log('mcp you', { name: srv.name, child: child.pid, you: (chats.find((c) => c.you) || {}).nickname || '', error: m.result.isError ? m.result.content[0].text : '' }); }
      }
    });
    const send = (m) => { try { child.stdin.write(JSON.stringify({ jsonrpc: '2.0', ...m }) + '\n'); } catch { /* gone */ } };
    send({ id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'stub-agent', version: '1' } } });
    send({ method: 'notifications/initialized' });
    send({ id: 2, method: 'tools/list', params: {} });
  }
}

/** Plays a chat back: `stub-long-N` as N items of a long chat (messages with Markdown and tool calls), else two messages. */
function replay(sessionId) {
  const long = /^stub-long-(\d+)$/.exec(sessionId);
  const update = (u) => write({ method: 'session/update', params: { sessionId, update: u } });
  const text = (kind, t) => update({ sessionUpdate: kind, content: { type: 'text', text: t } });
  if (!long) { text('user_message_chunk', 'earlier question'); text('agent_message_chunk', 'earlier answer'); return; }
  const n = Number(long[1]);
  for (let i = 0; i < n; i++) {
    const k = i % 4;
    if (k === 0) { text('user_message_chunk', `Question ${i}: please look at \`src/file${i}.js\` and explain what it does.`); }
    else if (k === 1) { text('agent_message_chunk', `## Answer ${i}\n\nThe file **file${i}.js** does several things:\n\n- reads the config\n- starts the server on port ${3000 + i}\n- logs \`ready\`\n\n\`\`\`js\nconst x = require('./x');\nfunction f${i}(a, b) { return a + b * ${i}; }\nmodule.exports = { f${i} };\n\`\`\`\n\nSee [the docs](https://example.com/${i}) for more.`); }
    else if (k === 2) { update({ sessionUpdate: 'tool_call', toolCallId: `r${i}`, title: `Read src/file${i}.js`, kind: 'read', status: 'completed', rawInput: { file_path: `/tmp/src/file${i}.js` }, content: [{ type: 'content', content: { type: 'text', text: 'line\n'.repeat(30) } }] }); }
    else { update({ sessionUpdate: 'tool_call', toolCallId: `e${i}`, title: `Edit src/file${i}.js`, kind: 'edit', status: 'completed', content: [{ type: 'diff', path: `/tmp/src/file${i}.js`, oldText: 'a\nb\nc\n', newText: 'a\nB\nc\nd\n' }] }); }
  }
}

process.on('exit', () => { for (const c of children) { try { c.kill(); } catch { /* gone */ } } });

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
      case 'initialize': write({ id: m.id, result: { protocolVersion: 1, agentCapabilities: { loadSession: RESUME, sessionCapabilities: { systemPrompt: {}, ...(process.env.STUB_AGENT_RESUME === '1' ? { resume: {} } : {}) } } } }); break;
      case 'session/resume':
      case 'session/load': {
        if (!RESUME || (m.method === 'session/resume' && process.env.STUB_AGENT_RESUME !== '1')) { write({ id: m.id, error: { code: -32601, message: 'not here' } }); break; }
        // STUB_AGENT_RESUME_FAIL=1: resume refused, as Claude Code refuses a chat it cannot find.
        if (m.method === 'session/resume' && process.env.STUB_AGENT_RESUME_FAIL === '1') { write({ id: m.id, error: { code: -32002, message: 'Resource not found' } }); break; }
        if (process.env.STUB_AGENT_FAIL_FILE && fs.existsSync(process.env.STUB_AGENT_FAIL_FILE)) { log('continue refused', { method: m.method }); write({ id: m.id, error: { code: -32603, message: 'stub cannot continue' } }); break; }
        const sessionId = m.params.sessionId;
        log(m.method === 'session/resume' ? 'resume' : 'load', { sessionId, cwd: m.params.cwd, mcp: (m.params.mcpServers || []).map((x) => x.name), note: !!m.params.systemPrompt });
        startServers(m.params.mcpServers);
        if (m.method === 'session/load') { replay(sessionId); }
        const answer = () => write({ id: m.id, result: { configOptions: configOptions() } });
        if (Number(process.env.STUB_AGENT_RESUME_DELAY) > 0) { setTimeout(answer, Number(process.env.STUB_AGENT_RESUME_DELAY)); } else { answer(); }
        break;
      }
      case 'session/new': {
        const note = m.params && m.params.systemPrompt ? (m.params.systemPrompt.content || []).map((c) => c.text).join('\n') : '';
        log('session', { cwd: m.params.cwd, note, mcp: (m.params.mcpServers || []).map((s) => s.name) });
        startServers(m.params.mcpServers);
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
