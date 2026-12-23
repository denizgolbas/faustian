// A chat whose agent process exits in the middle of a turn stays failed, so the bell and the chat
// list show it as a problem instead of a finished turn. Uses the stub ACP agent; no account.
const path = require('path');
const { AgentSession } = require('../session');

let passed = 0;
let failed = 0;
const check = (name, ok, info) => {
  if (ok) { passed++; console.log(`PASS ${name}`); } else { failed++; console.log(`FAIL ${name}`, info === undefined ? '' : JSON.stringify(info)); }
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, ms = 5000) => { const end = Date.now() + ms; while (Date.now() < end) { if (fn()) { return true; } await sleep(20); } return false; };

(async () => {
  const stub = path.join(__dirname, 'stub-agent.js');
  const s = new AgentSession({ account: { id: 'demo', tool: 'claude', label: 'Demo' }, nickname: 'Ada', cwd: __dirname, command: { executable: process.execPath, args: [stub], env: { ELECTRON_RUN_AS_NODE: '1' } } });
  await s.start();
  check('the stub chat opens idle', s.state === 'idle', s.state);
  s.send(`UPDATE: ${JSON.stringify({ sessionUpdate: 'subagent_update', sessionId: 'sub-1', title: 'Tara', state: { state: 'running' } })}\nHANG`);
  check('the turn runs', await until(() => s.state === 'running'), s.state);
  check('its subagent runs', await until(() => s.items.some((i) => i.kind === 'subagent' && i.state === 'running')));
  s.connection.child.kill('SIGKILL');
  await until(() => s.items.filter((i) => i.kind === 'notice').length >= 2);
  await sleep(50);
  check('a turn cut short by the process exiting leaves the chat failed', s.state === 'failed', { state: s.state, notices: s.items.filter((i) => i.kind === 'notice').map((i) => i.text) });
  const sub = s.items.find((i) => i.kind === 'subagent');
  check('a subagent that ran when the process died is not left running', sub && sub.state === 'failed', sub);
  check('the raw English error of the dead connection is not shown as well', !s.items.some((i) => i.kind === 'notice' && /The agent process exited$/.test(i.text)), s.items.filter((i) => i.kind === 'notice').map((i) => i.text));
  try { s.connection.stop && s.connection.stop(); } catch { /* gone already */ }
  console.log(`session exit: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error(err); process.exit(1); });
