// An agent whose process dies in the middle of a turn: the chat is failed (Pano's "Process ended"
// state, with Kaldığı yerden yeniden başlat), not idle as if the turn had ended.
// Run: node test/session-crash.test.js
const path = require('path');
const fs = require('fs');
const os = require('os');
const { AgentSession } = require('../session');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };

// A tiny ACP agent: answers the handshake and a new session, and exits when a prompt comes.
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'fs-crash-'));
const agent = path.join(dir, 'agent.js');
fs.writeFileSync(agent, `
let buf = '';
const out = (m) => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...m }) + '\\n');
process.stdin.on('data', (c) => {
  buf += c;
  let i;
  while ((i = buf.indexOf('\\n')) >= 0) {
    const line = buf.slice(0, i); buf = buf.slice(i + 1);
    if (!line.trim()) { continue; }
    const m = JSON.parse(line);
    if (m.method === 'initialize') { out({ id: m.id, result: { protocolVersion: 1, agentCapabilities: {} } }); }
    else if (m.method === 'session/new') { out({ id: m.id, result: { sessionId: 'crash-1' } }); }
    else if (m.method === 'session/prompt') { setTimeout(() => process.exit(3), 50); }
    else if (m.id !== undefined) { out({ id: m.id, result: {} }); }
  }
});
`);
AgentSession.systemNote = () => '';
AgentSession.mcpFor = () => [];

(async () => {
  const s = new AgentSession({ account: { id: 'a', tool: 'claude', label: 'x' }, nickname: 'Test', cwd: dir, command: { executable: process.execPath, args: [agent], env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' } } });
  await s.start();
  check('the chat opens', s.state === 'idle' && s.sessionId === 'crash-1', s.state);
  s.send('do it');
  await new Promise((r) => setTimeout(r, 800));
  check('the agent dying mid-turn leaves the chat failed, with its id kept', s.state === 'failed' && s.sessionId === 'crash-1', s.state);
  check('and says so', s.items.some((i) => i.kind === 'notice'));
  fs.rmSync(dir, { recursive: true, force: true });
  console.log(`\nsession-crash: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error(err); process.exit(1); });
