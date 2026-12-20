// Sleeping chats (sleep.js, session.js) and hidden chat tabs (chatview.js), docs/plans/memory.md:
// the rules that keep a chat awake, one by one; which tools sleep; the process rules on made-up
// process lists and on real processes (a stand-in agent with a background child stays awake, one
// with only its MCP server sleeps and its server is ended); sleep and wake of a real session with
// the stand-in agent (test/stub-agent.js): wake on send, wake on a relayed message, the settings
// set back, no playback shown twice, turns counted once; and the model of a hidden tab's page.
// Run: node test/sleep.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-sleep-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
// mcp-server/window.js asks the editor for its settings: a stand-in with the defaults.
const Module = require('module');
const VSCODE = path.join(HOME, 'vscode-stand-in.js');
fs.writeFileSync(VSCODE, 'module.exports = { workspace: { getConfiguration: () => ({ get: (k, d) => d }) }, window: {} };\n');
const resolveName = Module._resolveFilename;
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? VSCODE : resolveName.call(this, request, ...rest); };
const { AgentSession } = require('../session');
const sleep = require('../sleep');
const procs = require('../resources/procs');
const { cleanView, ChatMirror } = require('../chatview');

const STUB = path.join(__dirname, 'stub-agent.js');
const LOG = path.join(HOME, 'stub.log');
let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok || extra === undefined ? '' : JSON.stringify(extra)); };
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, ms = 10000) => { for (let i = 0; i < ms / 40; i++) { if (fn()) { return true; } await wait(40); } return !!fn(); };
const stubLog = () => { try { return fs.readFileSync(LOG, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)); } catch { return []; } };
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
const sessions = [];

function stubSession(env = {}) {
  const s = new AgentSession({
    account: { id: 'a1', tool: 'claude', label: 'Test' },
    nickname: 'Deli Recep',
    cwd: HOME,
    command: { executable: process.execPath, args: [STUB], env: { ELECTRON_RUN_AS_NODE: '1', STUB_AGENT_LOG: LOG, STUB_AGENT_RESUME: '1', ...env } },
  });
  s.turns = [];
  s.onTurnUsage = (turn) => s.turns.push(turn);
  sessions.push(s);
  return s;
}
const lastAgent = (s) => [...s.items].reverse().find((i) => i.kind === 'agent');
const turnDone = (s, text) => until(() => s.state === 'idle' && !s.sleeping && lastAgent(s) && lastAgent(s).text.includes(text));

/** A session as the rules see it, made up. */
const SAID = { kind: 'user', text: 'hello' };
const fake = (over = {}) => ({ id: 'x', nickname: 'x', state: 'idle', items: [SAID], queued: [], waiters: new Map(), mcpIncoming: new Map(), account: { tool: 'claude' }, sessionId: 's1', capabilities: { sessionCapabilities: { resume: {} } }, activeAt: 0, ...over });

async function rules() {
  // ---- which tools sleep
  check('Claude Code sleeps; Codex, Gemini, OpenCode, Grok and Antigravity do not', sleep.toolSleeps('claude') && ['codex', 'gemini', 'opencode', 'grok', 'antigravity'].every((t) => !sleep.toolSleeps(t)) && !sleep.toolSleeps('unknown'));
  check('a chat sleeps only when its agent said it can continue a chat (resume or load)', sleep.canSleep(fake()) && sleep.canSleep(fake({ capabilities: { loadSession: true } })) && !sleep.canSleep(fake({ capabilities: {} })));
  check('a chat without an id yet, or of a tool that does not sleep, cannot sleep', !sleep.canSleep(fake({ sessionId: '' })) && !sleep.canSleep(fake({ account: { tool: 'codex' } })));

  // ---- the chat's own rules, one by one
  const r = (over, ctx) => (sleep.chatReason(fake({ ...over, items: [SAID, ...(over.items || [])] }), ctx) || { key: '' }).key;
  check('an idle chat with nothing going on has no reason to stay awake', r({}) === '');
  check('rule: a chat where nothing was said yet has nothing to resume', (sleep.chatReason(fake({ items: [] })) || {}).key === 'empty');
  check('rule: not idle (running, permission, starting)', r({ state: 'running' }) === 'state' && r({ state: 'permission' }) === 'state' && r({ state: 'starting' }) === 'state');
  check('rule: a permission card waiting', r({ items: [{ kind: 'permission', decision: null }] }) === 'permission' && r({ items: [{ kind: 'permission', decision: 'Allow' }] }) === '');
  check('rule: a sign-in card or anything else waiting for the user', r({ items: [{ kind: 'signin', state: 'ask' }] }) === 'permission' && r({ waiters: new Map([['a', () => {}]]) }) === 'permission');
  check('rule: queued messages', r({ queued: [{ text: 'hi' }] }) === 'queued');
  check('rule: a tool call pending or in progress', r({ items: [{ kind: 'tool', status: 'in_progress' }] }) === 'toolCall' && r({ items: [{ kind: 'tool', status: 'pending' }] }) === 'toolCall' && r({ items: [{ kind: 'tool', status: 'completed' }] }) === '');
  check('rule: a subagent still running, or a tool call inside one', r({ items: [{ kind: 'subagent', state: 'running', tools: [] }] }) === 'subagent' && r({ items: [{ kind: 'subagent', state: 'done', tools: [{ status: 'in_progress' }] }] }) === 'subagent');
  check('rule: a compaction running', r({ items: [{ kind: 'compaction', status: 'in_progress' }] }) === 'compaction');
  check('rule: an agent waits for its reply (wait_reply)', r({ mcpIncoming: new Map([['m1', true]]) }) === 'awaited');
  check('rule: followed live by a phone, another computer or a remote tab', r({}, { followed: () => true }) === 'followed');
  check('rule: running a job', r({ policy: () => null }) === 'job' && r({}, { job: () => true }) === 'job');
  check('rule: bound to a work item that is running', r({}, { workItemRunning: () => true }) === 'workItem');

  // ---- MCP servers and process trees, made up
  const playwright = { command: 'npx', args: ['-y', '@playwright/mcp@latest'] };
  const faustian = { command: '/Applications/Faustian.app/Contents/MacOS/Faustian', args: ['/Applications/Faustian.app/x/mcp-server/server.js'] };
  check('an npx server is known by its package, whatever npm calls the process', sleep.isServer('npm exec @playwright/mcp@latest', playwright) && sleep.isServer('node /usr/local/bin/npx -y @playwright/mcp@latest', playwright));
  check('faustian-mcp (the editor\'s Node) is known by its script', sleep.isServer('/Applications/Faustian.app/Contents/Frameworks/Faustian Helper.app/Contents/MacOS/Faustian Helper /Applications/Faustian.app/x/mcp-server/server.js', faustian));
  check('a server with no arguments is known by its program', sleep.isServer('/usr/local/bin/github-mcp', { command: 'github-mcp', args: [] }) && !sleep.isServer('/usr/bin/vim', { command: 'github-mcp', args: [] }));
  check('other programs are not taken for a server', !sleep.isServer('node node_modules/.bin/vite', playwright) && !sleep.isServer('pytest -x', faustian));
  const tree = [
    { pid: 10, ppid: 1, rss: 130e6, cpuTime: 5, comm: 'node', command: 'node /x/claude-agent-acp/dist/index.js' },
    { pid: 11, ppid: 10, rss: 300e6, cpuTime: 20, comm: '/usr/local/bin/claude', command: '/usr/local/bin/claude --output-format stream-json' },
    { pid: 12, ppid: 11, rss: 60e6, cpuTime: 1, comm: 'npm exec @playwright/mcp@latest', command: 'npm exec @playwright/mcp@latest' },
    { pid: 13, ppid: 12, rss: 66e6, cpuTime: 1, comm: 'node', command: 'node /x/mcp-server-playwright' },
    { pid: 14, ppid: 11, rss: 64e6, cpuTime: 1, comm: '/Applications/Faustian.app/Contents/MacOS/Faustian', command: '/Applications/Faustian.app/Contents/MacOS/Faustian /Applications/Faustian.app/x/mcp-server/server.js' },
    { pid: 99, ppid: 1, rss: 1e6, cpuTime: 0, comm: 'other', command: 'other' },
  ];
  const known = { agent: '/usr/local/bin/claude', servers: [playwright, faustian] };
  const quiet = sleep.treeCheck(10, tree, known);
  check('a tree of the adapter, the agent and its MCP servers (and what they started) holds no stranger', quiet.found && !quiet.stranger && quiet.pids.length === 5 && quiet.rss === 620e6 && quiet.cpuTime === 28);
  const withVite = [...tree, { pid: 20, ppid: 11, rss: 90e6, cpuTime: 2, comm: 'node', command: 'node node_modules/.bin/vite --port 5173' }];
  const vite = sleep.treeCheck(10, withVite, known);
  check('rule: a background process under the agent (a dev server) is found, by name', vite.stranger && vite.stranger.pid === 20 && sleep.shownName(vite.stranger) === 'node vite');
  const shell = sleep.treeCheck(10, [...tree, { pid: 21, ppid: 11, rss: 2e6, cpuTime: 0, comm: '/bin/zsh', command: '/bin/zsh -c npm test' }, { pid: 22, ppid: 21, rss: 50e6, cpuTime: 1, comm: 'node', command: 'node jest' }], known);
  check('rule: a shell the agent left running (and what runs in it) is found', shell.stranger && shell.stranger.pid === 21);
  check('rule: an unknown MCP-looking child is a stranger too (when in doubt, stay awake)', !!sleep.treeCheck(10, tree, { agent: known.agent, servers: [faustian] }).stranger);
  check('a missing root is reported as not found', !sleep.treeCheck(555, tree, known).found);
  const consoles = sleep.treeCheck(10, [...tree, { pid: 30, ppid: 10, rss: 8e6, cpuTime: 0, comm: 'conhost.exe', command: '\\??\\C:\\Windows\\system32\\conhost.exe 0x4' }, { pid: 31, ppid: 14, rss: 8e6, cpuTime: 0, comm: 'conhost.exe', command: 'conhost.exe 0x4' }], known);
  check('Windows console hosts under the agent or a server are part of them, not background work', !consoles.stranger && consoles.pids.length === 7);
  // Windows keeps a dead parent's id, and reuses ids: an adb server left by an earlier program can
  // look like a child of the agent. It is older than the agent, so it is neither counted nor killed.
  const win = require('../resources/procs').parseWindowsDetailed(JSON.stringify([
    { ProcessId: 10, ParentProcessId: 1, WorkingSetSize: 130e6, KernelModeTime: 1e7, UserModeTime: 4e7, Name: 'node.exe', ExecutablePath: 'C:\\node\\node.exe', CommandLine: 'node.exe C:\\x\\claude-agent-acp\\dist\\index.js', Started: 2000 },
    { ProcessId: 40, ParentProcessId: 10, WorkingSetSize: 9e6, KernelModeTime: 0, UserModeTime: 0, Name: 'adb.exe', ExecutablePath: 'C:\\sdk\\adb.exe', CommandLine: 'adb.exe -L tcp:5037 fork-server server', Started: 1000 },
    { ProcessId: 41, ParentProcessId: 10, WorkingSetSize: 50e6, KernelModeTime: 0, UserModeTime: 1e7, Name: 'node.exe', ExecutablePath: 'C:\\node\\node.exe', CommandLine: 'node.exe vite', Started: 3000 },
  ]));
  check('the Windows list gives pid, parent, memory, CPU seconds, program and start time', win.length === 3 && win[0].cpuTime === 5 && win[0].comm === 'C:\\node\\node.exe' && win[1].started === 1000);
  const reused = sleep.treeCheck(10, win.slice(0, 2), { agent: 'claude', servers: [] });
  check('a process older than its parent (a reused Windows id) is not the agent\'s', !reused.stranger && reused.pids.join() === '10');
  check('a newer child is still found', sleep.treeCheck(10, win, { agent: 'claude', servers: [] }).stranger.pid === 41);
}

async function sleeperRules() {
  let now = 1000000;
  let list = [];
  const s = fake({ id: 'c1', nickname: 'c1', activeAt: now - 20 * 60000, connection: { child: { pid: 10 } }, sleep() { this.sleeping = true; return true; } });
  const killed = [];
  const sl = new sleep.Sleeper({ sessions: () => [s], afterMs: () => 15 * 60000, list: async () => list, known: () => ({ agent: '/usr/local/bin/claude', servers: [{ command: 'npx', args: ['@playwright/mcp@latest'] }] }), kill: (pid) => killed.push(pid), now: () => now, killAfterMs: 0 });
  const base = [
    { pid: 10, ppid: 1, rss: 100e6, cpuTime: 5, comm: 'node', command: 'node adapter' },
    { pid: 11, ppid: 10, rss: 300e6, cpuTime: 20, comm: '/usr/local/bin/claude', command: '/usr/local/bin/claude' },
    { pid: 12, ppid: 11, rss: 60e6, cpuTime: 1, comm: 'npm', command: 'npm exec @playwright/mcp@latest' },
  ];
  list = base;
  await sl.check();
  check('the first check only opens the CPU window', !s.sleeping && s.sleepReason.key === 'measuring');
  now += 60000;
  list = base.map((p) => (p.pid === 11 ? { ...p, cpuTime: 20 + 30 } : p));
  await sl.check();
  check('rule: CPU in use over the last minute keeps it awake (backstop)', !s.sleeping && s.sleepReason.key === 'cpu' && s.sleepReason.arg === 50, s.sleepReason);
  now += 60000;
  list = [...list, { pid: 30, ppid: 11, rss: 1e6, cpuTime: 0, comm: 'pytest', command: 'pytest -x' }];
  await sl.check();
  check('rule: a background process keeps it awake, with its name', !s.sleeping && s.sleepReason.key === 'background' && s.sleepReason.arg === 'pytest');
  list = list.filter((p) => p.pid !== 30);
  await sl.check();
  now += 60000;
  await sl.check();
  check('with every rule met, the chat sleeps', s.sleeping && s.sleepReason === null && s.freedBytes === 460e6, s.sleepReason);
  await wait(20);
  check('what the adapter left behind (the agent, its MCP server) is ended, never the adapter twice', killed.sort().join(',') === '11,12');
  // A failing process list, a session without its process, the setting at 0, recent use.
  const t = fake({ id: 'c2', nickname: 'c2', activeAt: now - 20 * 60000, connection: { child: { pid: 77 } }, sleep() { this.sleeping = true; return true; } });
  const broken = new sleep.Sleeper({ sessions: () => [t], afterMs: () => 60000, list: async () => { throw new Error('ps failed'); }, known: () => ({}), now: () => now });
  await broken.check();
  check('rule: a check that fails keeps the chat awake', !t.sleeping && t.sleepReason.key === 'noCheck');
  const gone = new sleep.Sleeper({ sessions: () => [t], afterMs: () => 60000, list: async () => base, known: () => ({}), now: () => now });
  await gone.check();
  check('rule: an agent process not found keeps the chat awake', !t.sleeping && t.sleepReason.key === 'noCheck');
  const off = new sleep.Sleeper({ sessions: () => [t], afterMs: () => 0, list: async () => base, known: () => ({}), now: () => now });
  await off.check();
  check('sleepAfterMinutes 0 turns sleeping off', !t.sleeping && t.sleepReason === null);
  const young = fake({ id: 'c3', nickname: 'c3', activeAt: now - 60000, connection: { child: { pid: 10 } }, sleep() { this.sleeping = true; return true; } });
  const fresh = new sleep.Sleeper({ sessions: () => [young], afterMs: () => 15 * 60000, list: async () => base, known: () => ({}), now: () => now });
  await fresh.check();
  check('a chat used a minute ago stays awake', !young.sleeping && young.sleepReason.key === 'recent');
  const codex = fake({ id: 'c4', account: { tool: 'codex' }, activeAt: 0 });
  await new sleep.Sleeper({ sessions: () => [codex], afterMs: () => 60000, list: async () => base, known: () => ({}), now: () => now }).check();
  check('a tool that does not sleep says so', codex.sleepReason.key === 'agent');
}

async function realTrees() {
  // A stand-in agent that started a long-running child (a dev server) stays awake.
  const busy = stubSession();
  await busy.start();
  busy.send('SPAWN\nREPLY: started');
  await turnDone(busy, 'started');
  const spawned = stubLog().filter((e) => e.event === 'spawned').map((e) => e.child);
  const sl1 = new sleep.Sleeper({ sessions: () => [busy], afterMs: () => 1, list: () => procs.listWithCommands(), known: () => ({ servers: [] }), cpuWindowMs: 1200, killAfterMs: 0, kill: () => {} });
  for (let i = 0; i < 4 && !busy.sleeping; i++) { await sl1.check(); await wait(700); }
  check('real processes: a stand-in agent with a background child is not put to sleep', !busy.sleeping && busy.sleepReason && busy.sleepReason.key === 'background', busy.sleepReason);
  check('real processes: the child it started is still running', spawned.length === 1 && alive(spawned[0]));
  busy.close();
  for (const pid of spawned) { try { process.kill(pid); } catch { /* gone */ } }

  // A stand-in agent with only its MCP server under it sleeps, and its server is ended.
  const server = path.join(HOME, 'fake-mcp.js');
  fs.writeFileSync(server, 'setInterval(() => {}, 1000);\n');
  const srv = { name: 'fake', command: process.execPath, args: [server], env: [] };
  AgentSession.mcpFor = () => [srv];
  const calm = stubSession({ STUB_AGENT_MCP: '1' });
  await calm.start();
  calm.send('REPLY: calm');
  await turnDone(calm, 'calm');
  const mcpPid = (stubLog().filter((e) => e.event === 'mcp started').pop() || {}).child;
  const agentPid = calm.connection.child.pid;
  const sl2 = new sleep.Sleeper({ sessions: () => [calm], afterMs: () => 1, list: () => procs.listWithCommands(), known: (s) => ({ servers: s.mcpList }), cpuWindowMs: 1200, killAfterMs: 300, kill: (pid) => require('../platform').killPid(pid) });
  for (let i = 0; i < 8 && !calm.sleeping; i++) { await sl2.check(); await wait(700); }
  check('real processes: a stand-in agent with only its MCP server sleeps', calm.sleeping && calm.freedBytes > 0, calm.sleepReason);
  check('real processes: its agent process and its MCP server are ended', await until(() => !alive(agentPid) && !alive(mcpPid), 8000), { agentPid, mcpPid });
  calm.close();
  AgentSession.mcpFor = () => [];
}

async function sleepAndWake() {
  const s = stubSession();
  const changes = { n: 0 };
  s.onChange = () => { changes.n++; };
  await s.start();
  check('the stand-in agent starts and offers resume', s.state === 'idle' && !!(s.capabilities.sessionCapabilities || {}).resume && sleep.canSleep(s));
  s.send('REPLY: one');
  await turnDone(s, 'one');
  await s.setOption('model', 'opus');
  check('the model is set before the sleep', (s.options.find((o) => o.id === 'model') || {}).current === 'opus');
  const id = s.sessionId;
  const firstPid = s.connection.child.pid;
  check('sleep() puts an idle chat to sleep', s.sleep() === true && s.sleeping && s.state === 'idle' && s.snapshot(true).meta.sleeping === true);
  check('its agent process ends', await until(() => !alive(firstPid)), firstPid);
  check('a second sleep() does nothing', s.sleep() === false);
  const before = s.items.length;

  // Waking on a message the user sends.
  s.send('REPLY: two');
  check('a message to a sleeping chat waits while it wakes ("waking…")', s.queued.length === 1 && s.state === 'starting' && s.snapshot(true).meta.waking === true && s.snapshot(true).meta.sleeping === false);
  await turnDone(s, 'two');
  const log = stubLog();
  const resumed = log.filter((e) => e.event === 'resume');
  check('it wakes with the agent\'s own resume, for the same chat id', resumed.length === 1 && resumed[0].sessionId === id && s.sessionId === id, resumed);
  check('the message is delivered once it is awake', s.items.slice(before).filter((i) => i.kind === 'user').map((i) => i.text).join('|') === 'REPLY: two');
  check('nothing of the chat is played back twice', s.items.length === before + 2, { before, after: s.items.length });
  const newPid = s.connection.child.pid;
  const optionAfter = log.filter((e) => e.event === 'option' && e.pid === newPid);
  check('the model it had is set again on the woken agent', optionAfter.some((e) => e.id === 'model' && e.value === 'opus') && (s.options.find((o) => o.id === 'model') || {}).current === 'opus', optionAfter);
  check('the folder is the same', resumed[0].cwd === HOME);
  check('every turn is counted once (token log and usage)', s.turns.length === 2 && s.turns.every((x) => x.stop === 'end_turn'), s.turns.length);
  check('the chat is awake and idle again', !s.sleeping && s.state === 'idle' && !s.waking);

  // Waking on a message relayed from another agent (send_message, @Name: lines): label and reply.
  s.sleep();
  let reply = null;
  s.send('REPLY: from a relay', { label: 'Varyemez Temel → Deli Recep', onDone: (r) => { reply = r; } });
  await until(() => reply !== null);
  check('a relayed message wakes the chat and its reply goes back to the sender', /from a relay/.test(reply || ''), reply);
  check('the relayed message keeps its label', s.items.some((i) => i.kind === 'user' && i.label === 'Varyemez Temel → Deli Recep'));

  // A send_message from another agent through the Faustian MCP server (mcp-server/window.js).
  s.sleep();
  const toHub = [];
  const agentLink = require('../mcp-server/window');
  agentLink.init({ t: (k, ...a) => (k === 'relayAsk' ? a[a.length - 1] : k), log: () => {}, sessionOf: (x) => (x === s.id ? s : null), toHub: (msg) => toHub.push(msg), toolName: () => 'Claude Code', limit: 8, links: new Map() });
  s.mcpIncoming = new Map();
  const answered = await agentLink.answer({ kind: 'message', chat: s.id, from: { kind: 'chat', nickname: 'Uzun Hasan', toolName: 'Codex', chat: 'other' }, text: 'REPLY: hello over MCP', messageId: 'm-1', hops: 1 });
  check('send_message to a sleeping chat is taken, not refused', answered.ok && ['delivered', 'queued'].includes(answered.data.status), answered);
  check('...and an agent waiting on it keeps it awake (wait_reply)', sleep.chatReason(s) !== null);
  await until(() => toHub.some((m) => m.t === 'done' && m.messageId === 'm-1'));
  const done = toHub.find((m) => m.t === 'done' && m.messageId === 'm-1');
  check('send_message wakes the chat and its reply goes back through the hub', done && /hello over MCP/.test(done.reply) && !s.sleeping, done);

  // Two messages while it wakes: one wake, both delivered in order.
  s.sleep();
  const resumesBefore = stubLog().filter((e) => e.event === 'resume').length;
  s.send('REPLY: first');
  s.send('REPLY: second');
  await turnDone(s, 'second');
  check('two messages during one wake: one resume, both delivered in order', stubLog().filter((e) => e.event === 'resume').length === resumesBefore + 1 && s.items.filter((i) => i.kind === 'user').map((i) => i.text).slice(-2).join('|') === 'REPLY: first|REPLY: second');

  // A setting changed while asleep wakes it and is set.
  s.sleep();
  await s.setOption('mode', 'plan');
  check('changing a setting of a sleeping chat wakes it and sets it', !s.sleeping && (s.options.find((o) => o.id === 'mode') || {}).current === 'plan');
  check('the woken chat is not asleep for the rules', sleep.chatReason(s) === null && !s.sleeping);
  s.close();

  // An agent with session/load only: the playback is not shown again.
  const l = stubSession({ STUB_AGENT_RESUME: 'load' });
  await l.start();
  l.send('REPLY: loaded');
  await turnDone(l, 'loaded');
  const n = l.items.length;
  l.sleep();
  l.send('REPLY: after load');
  await turnDone(l, 'after load');
  check('an agent with session/load only wakes through it', stubLog().some((e) => e.event === 'load'));
  check('its playback is not added to the transcript again', l.items.length === n + 2 && !l.items.some((i) => /earlier (question|answer)/.test(i.text || '')), l.items.map((i) => i.text));
  l.close();

  // An agent that refuses the resume: the chat is loaded instead (its playback not shown again).
  const r = stubSession({ STUB_AGENT_RESUME_FAIL: '1' });
  await r.start();
  r.send('REPLY: refused');
  await turnDone(r, 'refused');
  const k = r.items.length;
  const loadsBefore = stubLog().filter((e) => e.event === 'load').length;
  r.sleep();
  r.send('REPLY: loaded instead');
  await turnDone(r, 'loaded instead');
  check('a refused resume falls back to loading the chat, shown once', stubLog().filter((e) => e.event === 'load').length === loadsBefore + 1 && r.items.length === k + 2 && r.state === 'idle');
  r.close();

  // An agent that cannot continue a chat never sleeps.
  const plain = stubSession({ STUB_AGENT_RESUME: '0' });
  await plain.start();
  check('an agent without resume or load cannot sleep', !sleep.canSleep(plain));
  plain.close();
}

function hiddenTabs() {
  // The page of a hidden tab is dropped; the extension keeps the chat and the page's view.
  const v = cleanView({ draft: 'half a message', scrollTop: 420, atBottom: false, anchor: 'item-7', offset: -12, opened: ['t1', 't2', 5, null], first: 200, extra: 'dropped' });
  check('a page\'s view is kept as given (draft, scroll, anchor, opened boxes)', v.draft === 'half a message' && v.scrollTop === 420 && !v.atBottom && v.anchor === 'item-7' && v.offset === -12 && v.opened.join(',') === 't1,t2' && v.first === 200 && !('extra' in v));
  check('a view with nonsense in it is cleaned', cleanView({ scrollTop: 'x', draft: 5, anchor: 'y'.repeat(200) }).scrollTop === 0 && cleanView({ draft: 5 }).draft === '' && cleanView({ anchor: 'y'.repeat(200) }).anchor === '' && cleanView(null).draft === '');
  check('a very long draft is cut, not dropped', cleanView({ draft: 'a'.repeat(200000) }).draft.length === 100000);

  // A run's tab: what the run sent while the tab was hidden is drawn whole when it shows.
  const m = new ChatMirror();
  const item = (id, text) => ({ id, kind: 'agent', text });
  m.apply({ type: 'update', full: true, meta: { state: 'running', nickname: 'Job' }, order: ['a', 'b'], items: [item('a', 'one'), item('b', 'tw')] });
  // While hidden: a streamed item grows, a new one comes, the state changes.
  m.apply({ type: 'update', full: false, meta: { state: 'running', nickname: 'Job' }, order: ['a', 'b', 'c'], items: [item('b', 'two'), item('c', 'three')] });
  m.apply({ type: 'update', full: false, meta: { state: 'idle', nickname: 'Job' }, order: ['a', 'b', 'c'], items: [] });
  const back = m.full(v);
  check('a hidden tab\'s chat catches up: every item as it is now, in order', back.full && back.order.join(',') === 'a,b,c' && back.items.map((i) => i.text).join(',') === 'one,two,three');
  check('...with the state as it is now and the page\'s view', back.meta.state === 'idle' && back.view.anchor === 'item-7' && back.view.draft === 'half a message');
  m.apply({ type: 'update', full: true, meta: { state: 'idle' }, order: ['c'], items: [item('c', 'three')] });
  check('a full update replaces the kept chat; items no longer there are forgotten', m.items.size === 1 && m.full().items.length === 1);
  m.apply({ type: 'update', full: false, order: ['c', 'd'], items: [item('d', 'four')] });
  m.apply({ type: 'update', full: false, order: ['d'], items: [] });
  check('items taken out of the transcript are dropped from the kept chat', m.full().items.map((i) => i.id).join(',') === 'd' && m.items.size === 1);
  check('a page with no view yet gets the chat without one', !('view' in new ChatMirror().full(null)));
}

(async () => {
  const timer = setTimeout(() => { console.log('FAIL timed out'); process.exit(1); }, 150000);
  try {
    await rules();
    await sleeperRules();
    hiddenTabs();
    await sleepAndWake();
    await realTrees();
  } catch (err) {
    check('no exception', false, String(err && err.stack || err));
  } finally {
    clearTimeout(timer);
    for (const s of sessions) { try { s.close(); } catch { /* gone */ } }
    for (const e of stubLog()) { if (e.child) { try { process.kill(e.child); } catch { /* gone */ } } }
    await wait(300);
    try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* still in use on Windows */ }
    console.log(`sleep: ${passed} passed, ${failed} failed`);
    process.exit(failed ? 1 : 0);
  }
})();
