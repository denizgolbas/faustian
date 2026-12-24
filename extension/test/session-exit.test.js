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
  // How the turn ended, for chatoutcome.js: the agent died mid-turn, never "Bitti".
  const outcome = require('../chatoutcome');
  check('the turn\'s end is kept: the agent exited', s.lastStop && s.lastStop.reason === 'exited', s.lastStop);
  check('...which is "Yarım kaldı"', outcome.outcomeOf(s).key === 'interrupted', outcome.outcomeOf(s));
  try { s.connection.stop && s.connection.stop(); } catch { /* gone already */ }

  // A turn that ends normally, one the agent ends with an error, and one in a limit's words.
  const t = new AgentSession({ account: { id: 'demo', tool: 'claude', label: 'Demo' }, nickname: 'Cemal', cwd: __dirname, command: { executable: process.execPath, args: [stub], env: { ELECTRON_RUN_AS_NODE: '1' } } });
  await t.start();
  check('no turn yet: ready', outcome.outcomeOf(t).key === 'ready');
  t.send('REPLY: Tamam');
  await until(() => t.state === 'idle' && t.lastStop);
  check('a turn that ended normally: done', t.lastStop.reason === 'end_turn' && outcome.outcomeOf(t).key === 'done', t.lastStop);
  t.send('ERROR: socket hang up');
  await until(() => t.state === 'idle' && t.lastStop);
  check('an error ends it half way', t.lastStop.reason === 'error' && outcome.outcomeOf(t).key === 'interrupted', t.lastStop);
  t.send('ERROR: Claude AI usage limit reached');
  await until(() => t.state === 'idle' && t.lastStop);
  check('the account\'s limit: limit, with when it opens', outcome.outcomeOf(t, { resetsAt: 123 }).key === 'limit' && outcome.outcomeOf(t, { resetsAt: 123 }).resetsAt === 123, t.lastStop);
  t.send('REPLY: yine');
  check('a new turn clears it while it runs', t.lastStop === null || t.state !== 'running');
  await until(() => t.state === 'idle' && t.lastStop);
  check('...and it ends done again', outcome.outcomeOf(t).key === 'done');
  try { t.connection.stop && t.connection.stop(); } catch { /* gone already */ }
  console.log(`session exit: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error(err); process.exit(1); });
