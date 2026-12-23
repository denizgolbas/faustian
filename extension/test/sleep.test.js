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
const { cleanView, ChatMirror, withDraft, mergeDrafts } = require('../chatview');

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
  const helper = '/Applications/Faustian.app/Contents/Frameworks/Faustian Helper (Plugin).app/Contents/MacOS/Faustian Helper (Plugin)';
  check('faustian-mcp (the editor\'s Node, a path with spaces) is known by its program and script', sleep.isServer({ comm: helper, command: `${helper} /Applications/Faustian.app/x/mcp-server/server.js` }, { command: helper, args: ['/Applications/Faustian.app/x/mcp-server/server.js'] }));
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
  const reused = sleep.treeCheck(10, win.slice(0, 2), { agent: 'claude', servers: [], reusedIds: true });
  check('a process older than its parent (a reused Windows id) is not the agent\'s', !reused.stranger && reused.pids.join() === '10');
  check('a newer child is still found', sleep.treeCheck(10, win, { agent: 'claude', servers: [], reusedIds: true }).stranger.pid === 41);
}

async function sleeperRules() {
  let now = 1000000;
  let list = [];
  const s = fake({ id: 'c1', nickname: 'c1', activeAt: now - 20 * 60000, connection: { child: { pid: 10 } }, sleep() { this.sleeping = true; return true; } });
  const killed = [];
  const sl = new sleep.Sleeper({ sessions: () => [s], afterMs: () => 15 * 60000, list: async () => list, known: () => ({ agent: '/usr/local/bin/claude', servers: [{ command: 'npx', args: ['@playwright/mcp@latest'] }] }), kill: (pid) => killed.push(pid), now: () => now, killAfterMs: 0 });
  const base = [
    { pid: 10, ppid: 1, rss: 100e6, cpuTime: 5, comm: 'node', command: 'node adapter', started: 5000 },
    { pid: 11, ppid: 10, rss: 300e6, cpuTime: 20, comm: '/usr/local/bin/claude', command: '/usr/local/bin/claude', started: 6000 },
    { pid: 12, ppid: 11, rss: 60e6, cpuTime: 1, comm: 'npm', command: 'npm exec @playwright/mcp@latest', started: 7000 },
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
  const sl2 = new sleep.Sleeper({ sessions: () => [calm], afterMs: () => 1, list: () => procs.listWithCommands(), known: (s) => ({ servers: s.mcpList }), cpuWindowMs: 1200, killAfterMs: 300, kill: (pid) => require('../platform').killOne(pid) });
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

// ---- The review of PR #36: each case where a chat with live work could still sleep, or work be lost.

/** A tool call as the session keeps it. */
const tool = (name, input, output, at, status = 'completed') => ({ kind: 'tool', id: `${name}-${at}`, name, rawInput: input, rawOutput: output, status, time: at });

function reviewRules() {
  const T0 = 10_000_000;
  const reason = (items, over = {}, now = T0) => sleep.chatReason(fake({ items: [SAID, ...items], ...over }), { now: () => now });
  const key = (...a) => { const r = reason(...a); return r ? `${r.key}${r.arg ? `:${r.arg}` : ''}` : ''; };

  // 1. Timers inside the agent: ScheduleWakeup, CronCreate (and /loop), Monitor.
  const wake20 = tool('ScheduleWakeup', { delaySeconds: 1200, prompt: '/loop check CI' }, undefined, T0);
  check('#1 a scheduled wakeup keeps the chat awake until it is due', key([wake20], {}, T0 + 15 * 60000) === 'scheduled:wakeup');
  check('#1 ...and a margin after it', key([wake20], {}, T0 + 20 * 60000 + sleep.DUE_MARGIN_MS - 1000) === 'scheduled:wakeup' && key([wake20], {}, T0 + 20 * 60000 + sleep.DUE_MARGIN_MS + 1000) === '');
  check('#1 the time the agent gave (scheduledFor) wins over the delay asked', key([tool('ScheduleWakeup', { delaySeconds: 60 }, { scheduledFor: T0 + 3600000 }, T0)], {}, T0 + 30 * 60000) === 'scheduled:wakeup');
  check('#1 a delay out of range is taken as the agent clamps it (at most an hour)', key([tool('ScheduleWakeup', { delaySeconds: 99999 }, undefined, T0)], {}, T0 + 3600000 + sleep.DUE_MARGIN_MS + 1000) === '');
  check('#1 a wakeup with no known time stays pending until the agent began a turn on its own after it', key([tool('ScheduleWakeup', {}, undefined, T0)], {}, T0 + 86400000) === 'scheduled:wakeup' && key([tool('ScheduleWakeup', {}, undefined, T0)], { selfTurnStartedAt: T0 + 5000 }, T0 + 86400000) === '');
  check('#1 ScheduleWakeup stop ends the pending wakeups', key([wake20, tool('ScheduleWakeup', { stop: true }, undefined, T0 + 1000)], {}, T0 + 60000) === '');
  check('#1 a failed ScheduleWakeup schedules nothing', key([tool('ScheduleWakeup', { delaySeconds: 1200 }, undefined, T0, 'failed')], {}, T0 + 60000) === '');
  const cron = tool('CronCreate', { cron: '*/20 * * * *', prompt: 'check CI' }, { id: 'job-1', recurring: true }, T0);
  check('#1 a cron job keeps the chat awake for good', key([cron], {}, T0 + 30 * 86400000) === 'scheduled:cron');
  check('#1 ...until it is deleted by its id', key([cron, tool('CronDelete', { id: 'job-1' }, undefined, T0 + 1000)]) === '' && key([cron, tool('CronDelete', { id: 'other' }, undefined, T0 + 1000)]) === 'scheduled:cron');
  check('#1 a job whose id came only as text is matched in that text', key([tool('CronCreate', { cron: '0 9 * * *', prompt: 'x' }, 'Scheduled job abc123 (every day at 9)', T0), tool('CronDelete', { id: 'abc123' }, undefined, T0 + 1)]) === '');
  check('#1 with no id known at all, a delete ends one job, never two', key([tool('CronCreate', { cron: '* * * * *', prompt: 'a' }, undefined, T0), tool('CronCreate', { cron: '* * * * *', prompt: 'b' }, undefined, T0 + 1), tool('CronDelete', { id: 'zz' }, undefined, T0 + 2)]) === 'scheduled:cron');
  check('#1 a one-off job is pending until it fired', key([tool('CronCreate', { cron: '30 14 28 2 *', prompt: 'x', recurring: false }, { id: 'o', recurring: false, nextFireAt: T0 + 7200000 }, T0)], {}, T0 + 3600000) === 'scheduled:cron' && key([tool('CronCreate', { cron: '30 14 28 2 *', prompt: 'x', recurring: false }, { id: 'o', recurring: false, nextFireAt: T0 + 7200000 }, T0)], {}, T0 + 7200000 + sleep.DUE_MARGIN_MS + 1) === '');
  check('#1 a /loop through a cron counts the same (its CronCreate), in a subagent too', key([{ kind: 'subagent', state: 'completed', tools: [cron] }]) === 'scheduled:cron');
  const watch = tool('Monitor', { description: 'logs', timeout_ms: 600000, ws: { url: 'ws://x' } }, { taskId: 'm1', timeoutMs: 600000 }, T0);
  check('#1 a watch (Monitor) keeps the chat awake until its timeout', key([watch], {}, T0 + 9 * 60000) === 'scheduled:watch' && key([watch], {}, T0 + 10 * 60000 + sleep.DUE_MARGIN_MS + 1) === '');
  check('#1 a persistent watch until it is stopped (TaskStop)', key([tool('Monitor', { timeout_ms: 0, command: 'tail -f x' }, { taskId: 'm2', persistent: true }, T0)], {}, T0 + 86400000) === 'scheduled:watch' && key([tool('Monitor', { timeout_ms: 0 }, { taskId: 'm2', persistent: true }, T0), tool('TaskStop', { task_id: 'm2' }, undefined, T0 + 5)], {}, T0 + 86400000) === '');
  check('#1 a turn the agent started on its own counts as busy while its updates come, and a while after', key([], { selfTurnAt: T0 - 60000 }) === 'selfTurn' && key([], { selfTurnAt: T0 - sleep.SELF_TURN_QUIET_MS - 1 }) === '');

  // 2. MCP servers: only the exact program and arguments of a server the chat was given.
  const py = { name: 'srv', command: 'python', args: ['-m', 'server'] };
  check('#2 python manage.py runserver is not the server `python -m server`', !sleep.isServer({ comm: 'python', command: 'python manage.py runserver' }, py) && sleep.isServer({ comm: '/usr/bin/python', command: 'python -m server' }, py));
  check('#2 a server is its whole command line: one argument more or less is not it', !sleep.isServer('python -m server --port 9', py) && !sleep.isServer('python -m', py));
  const uv = { name: 'uvs', command: 'uv', args: ['run', 'server.py'] };
  check('#2 `npm run dev && python server.py` (in a shell) is not `uv run server.py`', !sleep.isServer({ comm: '/bin/sh', command: 'sh -c npm run dev && python server.py' }, uv) && !sleep.isServer('python server.py', uv) && sleep.isServer('uv run server.py', uv));
  check('#2 a server with no arguments is not any command that holds its name', !sleep.isServer('vim /x/github-mcp', { command: 'github-mcp', args: [] }) && !sleep.isServer('grep github-mcp log', { command: 'github-mcp', args: [] }));
  check('#2 a shell is never a server, even one configured as the server', !sleep.isServer('bash -c run-server', { command: 'bash', args: ['-c', 'run-server'] }) && !sleep.isServer({ comm: 'C:\\Windows\\System32\\cmd.exe', command: 'cmd.exe /c npx x' }, { command: 'cmd', args: ['/c', 'npx', 'x'] }));
  const bunx = { name: 'playwright', command: 'bunx', args: ['@playwright/mcp@latest', '--browser', 'chromium'] };
  check('#2 bunx\'s server is known from the folder named after its package', sleep.isServer({ comm: 'node', command: 'node /var/folders/9_/T/bunx-501-@playwright/mcp@latest/node_modules/.bin/playwright-mcp --browser chromium' }, bunx) && !sleep.isServer({ comm: 'node', command: 'node /var/folders/9_/T/bunx-501-@playwright/mcp@latest/node_modules/.bin/playwright-mcp --browser firefox' }, bunx));
  check('#2 a Windows command line with quotes and backslashes', sleep.isServer({ comm: 'C:\\Program Files\\nodejs\\node.exe', command: '"C:\\Program Files\\nodejs\\node.exe" "C:\\x\\server.js"' }, { command: 'C:\\Program Files\\nodejs\\node.exe', args: ['C:\\x\\server.js'] }));
  const agentTree = [
    { pid: 10, ppid: 1, rss: 100e6, cpuTime: 1, comm: 'node', command: 'node /x/claude-agent-acp/dist/index.js' },
    { pid: 11, ppid: 10, rss: 300e6, cpuTime: 1, comm: '/usr/local/bin/claude', command: '/usr/local/bin/claude --output-format stream-json' },
    { pid: 12, ppid: 11, rss: 40e6, cpuTime: 0, comm: '/usr/bin/python', command: 'python -m server' },
  ];
  const known2 = { agent: '/usr/local/bin/claude', servers: [py] };
  check('#2 the given server alone: no stranger', !sleep.treeCheck(10, agentTree, known2).stranger);
  const dev = sleep.treeCheck(10, [...agentTree, { pid: 20, ppid: 11, rss: 50e6, cpuTime: 0, comm: '/usr/bin/python', command: 'python manage.py runserver' }], known2);
  check('#2 a background `python manage.py runserver` next to the `python -m server` server keeps the chat awake', dev.stranger && dev.stranger.pid === 20 && !dev.by);
  const pw = { name: 'playwright', command: 'npx', args: ['-y', '@playwright/mcp@latest'] };
  const npxTree = [
    ...agentTree.slice(0, 2),
    { pid: 30, ppid: 11, rss: 60e6, cpuTime: 0, comm: '/usr/local/bin/node', command: 'npm exec @playwright/mcp@latest' },
    { pid: 31, ppid: 30, rss: 1e6, cpuTime: 0, comm: '/bin/sh', command: 'sh -c mcp-server-playwright' },
    { pid: 32, ppid: 31, rss: 70e6, cpuTime: 0, comm: 'node', command: 'node /Users/x/.npm/_npx/abc/node_modules/.bin/mcp-server-playwright' },
  ];
  const known3 = { agent: '/usr/local/bin/claude', servers: [pw] };
  const idlePw = sleep.treeCheck(10, npxTree, known3);
  check('#2 npx\'s steps (npm exec, the shell it uses, then the program) are the server', !idlePw.stranger && idlePw.pids.length === 5);
  const browsing = sleep.treeCheck(10, [...npxTree, { pid: 40, ppid: 32, rss: 300e6, cpuTime: 0, comm: '/Users/x/Library/Caches/ms-playwright/chromium/Google Chrome for Testing', command: '/Users/x/Library/Caches/ms-playwright/chromium/Google Chrome for Testing --remote-debugging-pipe' }], known3);
  check('#2 a browser a Playwright server opened keeps the chat awake, said as started by it', browsing.stranger && browsing.stranger.pid === 40 && browsing.by === 'playwright');
  const words = sleep.reasonText({ key: 'mcpChild', arg: { what: sleep.shownName(browsing.stranger), server: browsing.by } }, require('../i18n').t);
  check('#2 ...in words: "<program> started by MCP playwright"', words === 'google chrome for testing started by MCP playwright', words);
  const dc = { name: 'desktop-commander', command: 'npx', args: ['-y', '@wonderwhy-er/desktop-commander'] };
  const dcTree = [
    ...agentTree.slice(0, 2),
    { pid: 50, ppid: 11, rss: 60e6, cpuTime: 0, comm: 'npm', command: 'npm exec @wonderwhy-er/desktop-commander' },
    { pid: 51, ppid: 50, rss: 70e6, cpuTime: 0, comm: 'node', command: 'node /x/_npx/1/node_modules/.bin/desktop-commander' },
    { pid: 52, ppid: 51, rss: 2e6, cpuTime: 0, comm: '/bin/zsh', command: '/bin/zsh -c npm run dev' },
    { pid: 53, ppid: 52, rss: 90e6, cpuTime: 0, comm: 'node', command: 'node node_modules/.bin/vite' },
  ];
  const dcCheck = sleep.treeCheck(10, dcTree, { agent: '/usr/local/bin/claude', servers: [dc] });
  check('#2 a dev server an MCP server started (Desktop Commander start_process) keeps the chat awake', dcCheck.stranger && dcCheck.stranger.pid === 52 && dcCheck.by === 'desktop-commander');
  // Which servers count: only those the chat was given, or that Claude Code starts for the account and folder.
  const own = sleep.claudeOwnServers({
    mcpServers: { playwright: { command: 'bunx', args: ['@playwright/mcp@latest'] }, web: { type: 'http', url: 'https://x' }, off: { command: 'off-mcp' } },
    projects: { '/p': { mcpServers: { local: { command: 'local-mcp', args: ['-v'] } }, disabledMcpServers: ['off'], enabledMcpjsonServers: ['ok'], disabledMcpjsonServers: ['no'] }, '/q': { mcpServers: { elsewhere: { command: 'q-mcp' } } } },
  }, { mcpServers: { ok: { command: 'ok-mcp' }, no: { command: 'no-mcp' }, unapproved: { command: 'new-mcp' } } }, '/p');
  check('#2 Claude\'s own servers: the account\'s and this folder\'s, approved .mcp.json ones; not those switched off, of other folders, or remote', own.map((x) => x.name).sort().join(',') === 'local,ok,playwright', own.map((x) => x.name));

  // 3. The delayed end of what the agent left: the same process only.
  const a = { pid: 7, comm: 'node', started: 1000 };
  check('#3 the same process: same id, program and start time', sleep.sameProcess({ pid: 7, comm: 'node', started: 1000 }, a) && sleep.sameProcess({ pid: 7, comm: 'node', started: 1400 }, a));
  check('#3 a later process with the same id and program is not it', !sleep.sameProcess({ pid: 7, comm: 'node', started: 9000 }, a));
  check('#3 a process whose start time is unknown is never taken for the same', !sleep.sameProcess({ pid: 7, comm: 'node' }, a) && !sleep.sameProcess({ pid: 7, comm: 'node', started: 1000 }, { pid: 7, comm: 'node' }));
  check('#3 a delayed end never takes what the process started since (one process, no tree)', typeof require('../platform').killOne === 'function');

  // 5. Drafts across a restart.
  check('#5 a kept draft goes into an empty box, never over what is typed', withDraft(null, 'kept').draft === 'kept' && withDraft({ draft: 'typed' }, 'kept') === null && withDraft({ draft: '' }, 'kept').draft === 'kept');
  check('#5 messages that could not be sent go before what is typed', withDraft({ draft: 'typed', scrollTop: 30 }, 'unsent', true).draft === 'unsent\n\ntyped' && withDraft({ draft: 'typed', scrollTop: 30 }, 'unsent', true).scrollTop === 30);
  const kept = [{ sessionId: 'a', draft: 'old' }, { sessionId: 'b' }, { sessionId: 'c', draft: 'keep me' }];
  const merged = mergeDrafts(kept, (id) => ({ a: 'newer', b: 'fresh', c: null })[id]);
  check('#5 on shutdown the drafts are written at once, other chats untouched', merged && merged.map((e) => e.draft || '').join('|') === 'newer|fresh|keep me' && merged.length === 3);
  check('#5 ...a draft emptied is removed, and nothing changed writes nothing', mergeDrafts([{ sessionId: 'a', draft: 'x' }], () => '')[0].draft === undefined && mergeDrafts(kept, (id) => (kept.find((e) => e.sessionId === id).draft || '')) === null);
}

async function reviewSleeper() {
  // The Sleeper itself: a scheduled wakeup and a turn of the agent's own keep it from sleeping.
  let now = 50_000_000;
  const procsNow = [
    { pid: 10, ppid: 1, rss: 100e6, cpuTime: 5, comm: 'node', command: 'node adapter', started: 1 },
    { pid: 11, ppid: 10, rss: 300e6, cpuTime: 5, comm: '/usr/local/bin/claude', command: '/usr/local/bin/claude', started: 2 },
  ];
  const s = fake({ id: 'r1', nickname: 'r1', activeAt: now - 30 * 60000, connection: { child: { pid: 10 } }, sleep() { this.sleeping = true; return true; }, items: [SAID, tool('ScheduleWakeup', { delaySeconds: 1200 }, undefined, now - 10 * 60000)] });
  const killed = [];
  const sl = new sleep.Sleeper({ sessions: () => [s], afterMs: () => 15 * 60000, list: async () => procsNow, known: () => ({ agent: '/usr/local/bin/claude', servers: [] }), now: () => now, kill: (pid) => killed.push(pid), killAfterMs: 0 });
  await sl.check(); now += 60000; await sl.check();
  check('#1 the Sleeper keeps a chat with a pending wakeup awake, and says why', !s.sleeping && s.sleepReason.key === 'scheduled' && s.sleepReason.arg === 'wakeup');
  now += 20 * 60000;
  await sl.check(); now += 60000; await sl.check();
  check('#1 once the wakeup is long past, the chat may sleep', s.sleeping, s.sleepReason);
  // 3. The leftovers are ended only while they are the same processes.
  await wait(20);
  check('#3 the agent left behind is ended (same id, program and start time)', killed.join() === '11', killed);
  const s2 = fake({ id: 'r2', nickname: 'r2', activeAt: now - 30 * 60000, connection: { child: { pid: 10 } }, sleep() { this.sleeping = true; return true; } });
  let listNow = procsNow;
  const killed2 = [];
  const sl2 = new sleep.Sleeper({ sessions: () => [s2], afterMs: () => 15 * 60000, list: async () => listNow, known: () => ({ agent: '/usr/local/bin/claude', servers: [] }), now: () => now, kill: (pid) => killed2.push(pid), killAfterMs: 30 });
  await sl2.check(); now += 60000; await sl2.check();
  check('#3 (the second chat sleeps)', s2.sleeping, s2.sleepReason);
  // Meanwhile pid 11 ended and the id went to another program of the same name: not touched.
  listNow = [{ pid: 11, ppid: 1, rss: 1e6, cpuTime: 0, comm: '/usr/local/bin/claude', command: '/usr/local/bin/claude', started: 999999 }];
  await wait(120);
  check('#3 a reused id (a later process, same program) is not ended', killed2.length === 0, killed2);
}

async function reviewReal() {
  // 1. A scheduled wakeup through the stand-in agent as Claude Code reports it, and a turn of its own.
  const s = stubSession();
  await s.start();
  s.send(`SCHEDULE: ${JSON.stringify({ name: 'ScheduleWakeup', input: { delaySeconds: 1200, prompt: '/loop check CI', reason: 'CI takes a while' } })}\nREPLY: will check again in 20 minutes`);
  await turnDone(s, '20 minutes');
  const sched = s.items.find((i) => i.kind === 'tool' && i.name === 'ScheduleWakeup');
  check('#1 the session keeps what a ScheduleWakeup asked for', sched && sched.rawInput && sched.rawInput.delaySeconds === 1200);
  const r1 = sleep.chatReason(s, { now: () => Date.now() + 15 * 60000 });
  check('#1 a real chat with a wakeup set for 20 minutes is not put to sleep after 15', r1 && r1.key === 'scheduled' && r1.arg === 'wakeup', r1);
  s.close();

  const own = stubSession();
  await own.start();
  own.send('LATER: 300\nREPLY: done for now');
  await turnDone(own, 'done for now');
  check('(before its own turn, nothing keeps it awake)', sleep.chatReason(own) === null, sleep.chatReason(own));
  await until(() => own.items.some((i) => i.kind === 'agent' && i.text.includes('fired')), 5000);
  const r2 = sleep.chatReason(own);
  check('#1 a turn the agent started on its own (no prompt of ours) makes the chat busy, though its state stays idle', own.state === 'idle' && own.selfTurnAt > 0 && r2 && r2.key === 'selfTurn', { state: own.state, r2 });
  own.close();

  // 4. A wake that fails: nothing is lost, the senders learn it, nothing keeps running, and it can be started again.
  const failFile = path.join(HOME, 'cannot-continue');
  const w = stubSession({ STUB_AGENT_FAIL_FILE: failFile });
  const unsent = [];
  w.onUnsent = (texts) => unsent.push(...texts);
  await w.start();
  w.send('REPLY: first');
  await turnDone(w, 'first');
  const id = w.sessionId;
  w.sleep();
  fs.writeFileSync(failFile, 'x');
  const fails = [];
  w.send('my own message');
  w.send('from another agent', { label: 'A → B', onDone: () => fails.push('done?'), onFail: (why) => fails.push(why) });
  await until(() => w.state === 'failed');
  const failedPid = w.connection.child && w.connection.child.pid;
  check('#4 a failed wake hands the user\'s message back to the composer', unsent.join('|') === 'my own message', unsent);
  check('#4 ...and a sender waiting for a reply gets an error, not silence', fails.length === 1 && fails[0] !== 'done?', fails);
  check('#4 ...and the chat says so, with nothing left queued', w.queued.length === 0 && w.items.some((i) => i.kind === 'notice' && /not sent/.test(i.text)));
  check('#4 the agent started for the wake is stopped', await until(() => !failedPid || !alive(failedPid), 5000), failedPid);
  const before = unsent.length;
  check('#4 send() to a failed chat refuses and hands the text back, never drops it', w.send('typed after') === false && unsent.length === before + 1 && unsent[before] === 'typed after');
  check('#4 a failed chat offers "Start again"', w.canRestart() && w.snapshot(true).meta.restartable === true);
  fs.rmSync(failFile);
  check('#4 Start again continues the same chat', (await w.restart()) === true && w.state === 'idle' && w.sessionId === id && !w.snapshot(true).meta.restartable);
  w.send('REPLY: back again');
  check('#4 ...and it takes messages again', await turnDone(w, 'back again'));
  w.close();

  // 6. Closing a chat while it wakes: it stays closed, and nothing is sent or left running.
  const c = stubSession({ STUB_AGENT_RESUME_DELAY: '600' });
  await c.start();
  c.send('REPLY: hello');
  await turnDone(c, 'hello');
  c.sleep();
  const prompts = stubLog().filter((e) => e.event === 'prompt').length;
  c.send('REPLY: should never go');
  await until(() => stubLog().filter((e) => e.event === 'resume' && e.sessionId === c.sessionId).length > 0, 5000);
  const wakePid = c.connection.child.pid;
  c.close();
  await wait(1200);
  check('#6 a chat closed while it wakes stays closed (not "failed"), with no wake notice', c.state === 'ended' && !c.items.some((i) => i.kind === 'notice' && /woken/.test(i.text)), c.state);
  check('#6 ...the message that woke it is not sent to a closed chat', stubLog().filter((e) => e.event === 'prompt').length === prompts);
  check('#6 ...and its agent is not left running', await until(() => !alive(wakePid), 5000), wakePid);
  check('#6 a closed chat cannot be started again', !c.canRestart());
}

// ---- Follow-ups of the re-review.
async function followUps() {
  // 1. An agent that dies in the middle of a turn: the chat stays `failed`, offers Start again, and
  //    sends nothing to the dead connection.
  const d = stubSession();
  const unsentD = [];
  d.onUnsent = (texts) => unsentD.push(...texts);
  await d.start();
  d.send('REPLY: before\nSLEEP: 100\nCRASH');
  await until(() => d.state === 'failed', 8000);
  await wait(100);
  check('F1 an agent that dies mid-turn leaves the chat failed, not idle', d.state === 'failed', d.state);
  check('F1 ...so Start again shows', d.canRestart() && d.snapshot(true).meta.restartable === true);
  const prompts = stubLog().filter((e) => e.event === 'prompt').length;
  check('F1 a message to it is handed back at once, not sent to the dead connection', d.send('after the crash') === false && unsentD.includes('after the crash') && d.state === 'failed');
  let rejected = '';
  try { await d.connection.request('session/prompt', {}); } catch (err) { rejected = err.message; }
  check('F1 a request on an exited connection fails at once', /exited/.test(rejected), rejected);
  check('F1 Start again brings it back', (await d.restart()) === true && d.state === 'idle');
  d.send('REPLY: alive');
  check('F1 ...and it answers again', await turnDone(d, 'alive') && stubLog().filter((e) => e.event === 'prompt').length === prompts + 1);
  d.close();

  // 2 and 7. Messages that cannot go: no text is lost, and only the desktop's own go to its composer.
  const f = stubSession();
  const back = [];
  f.onUnsent = (texts) => back.push(...texts);
  await f.start();
  f.state = 'failed';
  f.send('Hasan → Recep: here is the answer', { label: 'Hasan → Recep' });
  const relayed = f.items.find((i) => i.kind === 'notice' && i.text.includes('here is the answer'));
  check('F2 a labelled message (a relayed reply) keeps its text, with its label, as an unsent item', relayed && relayed.text.includes('Hasan → Recep') && !back.length, relayed);
  f.unsent([{ text: 'restored from before', label: 'Job → x' }], 'test');
  check('F2 a labelled message restored with the chat keeps its text too', f.items.some((i) => i.kind === 'notice' && i.text.includes('restored from before') && i.text.includes('Job → x')));
  f.send('typed on the phone', { remote: true });
  check('F7 a message from a phone or another computer is not put in the desktop composer, but kept in the chat', !back.includes('typed on the phone') && f.items.some((i) => i.kind === 'notice' && i.text.includes('typed on the phone')));
  f.send('typed here');
  check('F7 the desktop\'s own message still goes back to its composer', back.join('|') === 'typed here');
  f.state = 'idle';
  f.close();

  // 3. On macOS and Linux a child is a child, whatever the clocks say; the age rule is Windows' only.
  const tree = [
    { pid: 10, ppid: 1, rss: 1, cpuTime: 0, comm: 'node', command: 'node adapter', started: 5000 },
    { pid: 11, ppid: 10, rss: 1, cpuTime: 0, comm: '/bin/zsh', command: '/bin/zsh -c npm run dev', started: 4000 },
  ];
  check('F3 on macOS and Linux a child that looks older (a clock turned back) still keeps the chat awake', sleep.treeCheck(10, tree, { servers: [], reusedIds: false }).stranger.pid === 11);
  check('F3 on Windows it is a reused id and left out', !sleep.treeCheck(10, tree, { servers: [], reusedIds: true }).stranger);
  check('F3 the rule follows the platform by default', !!sleep.treeCheck(10, tree, { servers: [] }).stranger === (process.platform !== 'win32'));

  // 4. Timers: a persistent watch as Claude's input says; a wakeup counted from when its call was done.
  const T0 = 20_000_000;
  const key = (items, now) => { const r = sleep.chatReason(fake({ items: [SAID, ...items] }), { now: () => now }); return r ? `${r.key}:${r.arg || ''}` : ''; };
  check('F4a a Monitor with persistent in its input keeps the chat awake for good', key([tool('Monitor', { description: 'x', timeout_ms: 300000, persistent: true }, undefined, T0)], T0 + 86400000) === 'scheduled:watch');
  const waited = { ...tool('ScheduleWakeup', { delaySeconds: 1200 }, undefined, T0), doneAt: T0 + 30 * 60000 };
  check('F4b a wakeup that waited 30 minutes for permission counts from when it was done', key([waited], T0 + 45 * 60000) === 'scheduled:wakeup' && key([waited], T0 + 50 * 60000 + sleep.DUE_MARGIN_MS + 1000) === '');
  const s4 = stubSession();
  await s4.start();
  s4.send(`SCHEDULE: ${JSON.stringify({ name: 'ScheduleWakeup', input: { delaySeconds: 600 } })}\nREPLY: set`);
  await turnDone(s4, 'set');
  const sw = s4.items.find((i) => i.kind === 'tool' && i.name === 'ScheduleWakeup');
  check('F4b the session notes when a scheduler call was done', sw && sw.doneAt >= sw.time);
  s4.close();

  // 5. procps rounds start times: up to two seconds apart is still the same process.
  check('F5 start times 1.5 s apart (procps lstart) are the same process; 2.5 s apart are not', sleep.sameProcess({ pid: 3, comm: 'x', started: 1500 }, { pid: 3, comm: 'x', started: 3000 }) && !sleep.sameProcess({ pid: 3, comm: 'x', started: 500 }, { pid: 3, comm: 'x', started: 3000 }));

  // 6. The default account's servers are read from ~/.claude.json, or from CLAUDE_CONFIG_DIR.
  const P = (...a) => path.join(...a);
  check('F6 an account with its own folder: its .claude.json', sleep.claudeJsonPath({ directory: P('/acc') }, {}, {}, P('/home/u')) === P('/acc', '.claude.json'));
  check('F6 the default account: ~/.claude.json', sleep.claudeJsonPath({}, {}, {}, P('/home/u')) === P('/home/u', '.claude.json'));
  check('F6 ...or CLAUDE_CONFIG_DIR, as the agent gets it or as Faustian has it', sleep.claudeJsonPath({}, { CLAUDE_CONFIG_DIR: P('/cfg') }, {}, P('/home/u')) === P('/cfg', '.claude.json') && sleep.claudeJsonPath({}, {}, { CLAUDE_CONFIG_DIR: P('/env') }, P('/home/u')) === P('/env', '.claude.json'));
}

(async () => {
  const timer = setTimeout(() => { console.log('FAIL timed out'); process.exit(1); }, 240000);
  try {
    await rules();
    await sleeperRules();
    hiddenTabs();
    await sleepAndWake();
    await realTrees();
    reviewRules();
    await reviewSleeper();
    await reviewReal();
    await followUps();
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
