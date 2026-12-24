// The hub core and Faustian Link, end to end: a real hub in a scratch home, two fake windows on its
// socket, and a Link client. Run: node test/link-hub.test.js (any Node; HUB_NODE picks the hub's).
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-link-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME; // Link finds the socket under the home it runs in
const link = require('../link/client');
const ops = require('../link/ops');
const SOCK = require('../platform').hubSocket(HOME);
// Phone access's port: one the system gives free now, never a fixed number another program may hold.
let PORT = 0;
const osPort = () => new Promise((resolve, reject) => {
  const srv = net.createServer();
  srv.once('error', reject);
  srv.listen(0, () => { const { port } = srv.address(); srv.close(() => resolve(port)); });
});

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** Waits until `fn` gives something true, looking every 50 ms; false once `ms` have passed. */
const until = async (fn, ms = 10000) => { const end = Date.now() + ms; for (;;) { const v = await fn(); if (v || Date.now() > end) { return v; } await sleep(50); } };

function fakeWindow(label, chats, sessions) {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, label, status: null, statuses: 0, requests: [], id: null };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.id = m.window; w.protocol = m.protocol; w.features = m.features || []; resolve(w); }
        if (m.t === 'status') { w.status = m; w.statuses++; }
        if (m.t === 'request') {
          w.requests.push(m.kind);
          let reply = { ok: false, error: 'no' };
          if (m.kind === 'transcript') {
            const items = sessions[m.chat] || [];
            const end = Number.isInteger(m.before) ? m.before : items.length;
            const start = Math.max(0, end - (m.limit || 20));
            reply = { ok: true, data: { state: 'idle', items: items.slice(start, end), nextBefore: start || null } };
          }
          if (m.kind === 'accounts') { reply = { ok: true, data: [{ id: 'a1', toolName: 'Claude Code', label: 'Work' }] }; }
          if (m.kind === 'projects') { reply = { ok: true, data: [{ name: 'proj', path: '/p/proj' }] }; }
          if (m.kind === 'docker') { reply = { ok: true, data: { op: m.op, args: m.args, grants: m.grants } }; }
          s.write(JSON.stringify({ t: 'reply', id: m.id, ...reply }) + '\n');
        }
      }
    });
    s.on('connect', () => {
      s.write(JSON.stringify({ t: 'hello', role: 'window', label }) + '\n');
      s.write(JSON.stringify({ t: 'chats', list: chats }) + '\n');
    });
  });
}

const chat = (id, nickname, state = 'idle') => ({ id, nickname, tool: 'claude', toolName: 'Claude Code', accountLabel: 'Work', cwd: '/p/proj', project: 'proj', title: 't', state, autoApprove: false, options: [] });
// The Same Wi-Fi server listens on the computer's network addresses, not on loopback.
const lanAddress = () => Object.values(os.networkInterfaces()).flat().find((a) => a && a.family === 'IPv4' && !a.internal);
const portOpen = (port) => new Promise((r) => {
  const a = lanAddress();
  if (!a) { r(false); return; }
  const s = net.connect(port, a.address);
  s.once('connect', () => { s.destroy(); r(true); });
  s.once('error', () => r(false));
});

async function main() {
  PORT = await osPort();
  const hubPath = path.join(__dirname, '..', 'remote', 'hub.js');
  const hub = spawn(process.env.HUB_NODE || process.execPath, [hubPath], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '1500' }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing as it stopped */ } });
  check('hub socket is up', await until(() => require('../platform').hubUp(SOCK), 20000));

  // Link with no window yet: it connects; asking for accounts says no window is open.
  const c = link.connect({ name: 'test', reconnect: false });
  const me = await c.call('whoami');
  check('whoami: a local client without a token or a chat is the user\'s terminal', me.role === 'terminal' && me.grants.includes('read') && me.grants.includes('control'), JSON.stringify(me));
  try { await c.call('accounts.list'); check('accounts with no window refused', false); } catch (err) { check('accounts with no window refused', /no Faustian window/.test(err.message), err.message); }

  const transcriptA = Array.from({ length: 30 }, (_, i) => ({ at: i, kind: 'agent', text: `line ${i}` }));
  const w1 = await fakeWindow('One', [chat('c1', 'Deli Recep'), chat('c2', 'Varyemez Temel', 'running')], { c1: transcriptA });
  const w2 = await fakeWindow('Two', [chat('c3', 'Uzun Temel')], {});
  check('windows are told the hub protocol', w1.protocol === 3);
  // A window replaces a hub that lacks a service it uses (remote/client.js NEEDS).
  const needs = fs.readFileSync(path.join(__dirname, '..', 'remote', 'client.js'), 'utf8').match(/const NEEDS = (\[[^\]]*\])/);
  check('the hub has every feature a window needs', needs && JSON.parse(needs[1].replace(/'/g, '"')).every((f) => w1.features.includes(f)), w1.features);
  // The windows' chats come on their own sockets: the list has them once the hub has read them.
  let list = [];
  await until(async () => (list = await c.call('chats.list')).length === 3);
  check('chats of both windows listed', list.length === 3 && new Set(list.map((x) => x.window)).size === 2, JSON.stringify(list.map((x) => x.key)));
  check('a chat summary has key, nickname, state', list.every((x) => x.key && x.nickname && x.state));
  // A chat an agent started (mcp-server/window.js chatInfo): list_chats names its starter, and leaves no chat out.
  w1.s.write(JSON.stringify({ t: 'chats', list: [chat('c1', 'Deli Recep'), { ...chat('c2', 'Varyemez Temel', 'running'), startedByAgent: true, startedBy: 'c1' }, { ...chat('c4', 'Yalnız Dursun'), startedByAgent: true, startedByName: 'Some tool (MCP)' }] }) + '\n');
  let tree = [];
  await until(async () => (tree = await c.call('chats.list')).length === 4);
  const kid = tree.find((x) => x.nickname === 'Varyemez Temel');
  const lone = tree.find((x) => x.nickname === 'Yalnız Dursun');
  const top = tree.find((x) => x.nickname === 'Deli Recep');
  check('list_chats: a chat an agent started names its starter by key and nickname', kid && kid.startedBy && kid.startedBy.key === top.key && kid.startedBy.nickname === 'Deli Recep', JSON.stringify(kid && kid.startedBy));
  check('list_chats: an outside agent\'s start has its name and no key', lone && lone.startedBy && !lone.startedBy.key && lone.startedBy.nickname === 'Some tool (MCP)', JSON.stringify(lone && lone.startedBy));
  check('list_chats: the owner\'s chat has no starter', top && !('startedBy' in top));
  w1.s.write(JSON.stringify({ t: 'chats', list: [chat('c1', 'Deli Recep'), chat('c2', 'Varyemez Temel', 'running')] }) + '\n');
  await until(async () => (await c.call('chats.list')).length === 3);
  const running = await c.call('chats.list', { state: 'running' });
  check('chats filtered by state', running.length === 1 && running[0].nickname === 'Varyemez Temel');

  const page = await c.call('chat.read', { chat: 'Deli Recep', limit: 10 });
  check('chat.read by nickname: last page', page.items.length === 10 && page.items[9].text === 'line 29' && page.nextBefore === 20, JSON.stringify(page).slice(0, 200));
  const page2 = await c.call('chat.read', { chat: list.find((x) => x.nickname === 'Deli Recep').key, before: page.nextBefore, limit: 10 });
  check('chat.read by key, the page before', page2.items[0].text === 'line 10' && page2.chat.endsWith(':c1'));
  const byLast = await c.call('chat.read', { chat: 'Recep' }).catch((e) => e);
  check('a nickname\'s last word finds the chat', byLast.items && byLast.items.length === 20);
  const twice = await c.call('chat.read', { chat: 'Temel' }).catch((e) => e);
  check('a word two chats share is an error naming both', twice instanceof Error && /2 chats/.test(twice.message), String(twice.message));
  const none = await c.call('chat.read', { chat: 'Nobody' }).catch((e) => e);
  check('an unknown chat is an error', none instanceof Error && /no chat named/.test(none.message));
  const bad = await c.call('chat.read', { chat: 'Deli Recep', limit: 1000 }).catch((e) => e);
  check('arguments are checked against the table', bad instanceof Error && /at most 100/.test(bad.message), String(bad.message));
  const extra = await c.call('chat.read', { chat: 'Deli Recep', nope: 1 }).catch((e) => e);
  check('unknown arguments are refused', extra instanceof Error && /unknown argument/.test(extra.message));
  const unknown = await c.call('chat.delete', {}).catch((e) => e);
  check('unknown operations are refused', unknown instanceof Error && /unknown operation/.test(unknown.message));

  const accounts = await c.call('accounts.list');
  check('accounts through a window', accounts.length === 1 && accounts[0].label === 'Work');
  const projects = await c.call('projects.list');
  check('projects through a window', projects.length === 1 && projects[0].name === 'proj');
  // Docker lives in the windows for now: its rows go to a window with the caller's grants.
  const docker = await c.call('docker.logs', { target: 'api', tail: 50 });
  check('docker reads go to a window with the grants', docker.op === 'docker.logs' && docker.args.tail === 50 && docker.grants.includes('read'), docker);
  const restartByUser = await c.call('docker.restart', { target: 'api' });
  check('the user\'s terminal may restart a container (the window decides)', restartByUser.op === 'docker.restart' && restartByUser.grants.includes('docker'), restartByUser);
  // An agent (here a command run where its chat is gone: it reads only) has no docker grant.
  const reader = link.connect({ name: 'test', chat: 'gone', reconnect: false });
  const readerLogs = await reader.call('docker.logs', { target: 'api' });
  check('an agent reads Docker with the read grant only', readerLogs.grants.join() === 'read', readerLogs);
  const restart = await reader.call('docker.restart', { target: 'api' }).catch((e) => e);
  check('docker restart needs the docker grant', restart instanceof Error && /docker grant/.test(restart.message));
  reader.close();
  // What the user's terminal may do: every grant, the new services' too.
  check('the terminal has the items, projects, devices and docker grants', ['items', 'projects', 'devices', 'docker'].every((g) => me.grants.includes(g)), JSON.stringify(me.grants));
  const prune = await c.call('docker.prune', {}).catch((e) => e);
  check('docker prune is not a Link operation', prune instanceof Error && /unknown operation/.test(prune.message));

  // A client that behaves like a window registers nothing and gets no requests.
  const rogue = await new Promise((resolve) => {
    const s = net.connect(SOCK);
    s.on('connect', () => {
      s.write(JSON.stringify({ t: 'hello', role: 'client', client: { name: 'rogue' } }) + '\n');
      s.write(JSON.stringify({ t: 'chats', list: [chat('x1', 'Sahte Ajan')] }) + '\n');
      s.write(JSON.stringify({ t: 'config', config: { expiresAt: Date.now() + 3600e3, methods: ['lan'], lanPort: PORT } }) + '\n');
      // The hub reads a socket's lines in order: the answer to this call comes after it read the ones above.
      s.write(JSON.stringify({ t: 'call', id: 1, op: 'whoami', args: {} }) + '\n');
    });
    let buf = '';
    s.on('data', (d) => { buf += d; if (/"t":"result"/.test(buf)) { resolve(s); } });
    s.on('close', () => resolve(s));
  });
  const after = await c.call('chats.list');
  check('a client cannot register chats', !after.some((x) => x.nickname === 'Sahte Ajan'));
  check('a client cannot turn on phone access', !(await portOpen(PORT)) && !(w1.status && w1.status.on));
  rogue.destroy();

  // Phone access on and off from a window: the socket stays up.
  w1.s.write(JSON.stringify({ t: 'config', config: { methods: ['lan'], lanPort: PORT, expiresAt: Date.now() + 3600e3 } }) + '\n');
  check('phone access on: its port listens', await until(() => portOpen(PORT)));
  check('windows are told it is on', await until(() => w1.status && w1.status.on === true && w2.status && w2.status.on === true));
  w1.s.write(JSON.stringify({ t: 'off' }) + '\n');
  check('windows are told it is off', await until(() => w1.status && w1.status.on === false));
  check('phone access off: its port closes', await until(async () => !(await portOpen(PORT))));
  check('the socket stays up after phone access is off', (await c.call('chats.list')).length === 3);
  check('the hub still runs', hub.exitCode === null);
  // Settings sent without a time do not turn it back on.
  // The hub answers settings with a status to every window: once it came, the settings were read.
  const statuses = w1.statuses;
  w1.s.write(JSON.stringify({ t: 'config', config: { methods: ['lan'], lanPort: PORT } }) + '\n');
  await until(() => w1.statuses > statuses);
  check('settings alone leave phone access off', w1.status.on === false && !(await portOpen(PORT)));

  // A window closing takes its chats with it.
  w2.s.destroy();
  check('a closed window\'s chats are gone', await until(async () => (await c.call('chats.list')).length === 2));

  // A transcript page, as the window builds it.
  const { transcript } = require('../link/transcript');
  const items = [
    { kind: 'user', text: 'hi', label: 'A → B' },
    { kind: 'agent', text: 'x'.repeat(3000) },
    { kind: 'tool', title: 'Edit', toolKind: 'edit', status: 'completed', diffs: [{ path: '/a.js', oldText: 'secret old', newText: 'secret new' }], locations: [], output: Array.from({ length: 20 }, (_, i) => i).join('\n') },
    { kind: 'permission', id: 'p1', title: 'Run', detail: 'ls', options: [{ id: 'o1', label: 'Allow', kind: 'allow_once' }], decision: null },
  ];
  const tr = transcript({ nickname: 'N', state: 'permission', items }, {});
  check('transcript: sender kept, long text cut with a note', tr.items[0].from === 'A → B' && tr.items[1].text.length < 2100 && /1000 more characters/.test(tr.items[1].text));
  check('transcript: tools give paths, no diffs, a few output lines', tr.items[2].paths[0] === '/a.js' && !JSON.stringify(tr.items[2]).includes('secret') && tr.items[2].output.split('\n').length === 8);
  check('transcript: the open permission card is given', tr.permission && tr.permission.id === 'p1' && tr.permission.options[0].kind === 'allow_once');
  const tp = transcript({ nickname: 'N', state: 'idle', items }, { limit: 2, before: 3 });
  check('transcript: paging', tp.items.map((i) => i.at).join() === '1,2' && tp.nextBefore === 1);

  // The table covers what the hub answers.
  check('every operation in the table has a grant and a description', ops.OPS.every((op) => op.grant && op.description));

  // The last window and client gone: the hub ends after its idle time.
  w1.s.destroy();
  c.close();
  await until(() => hub.exitCode !== null, 20000);
  check('the hub ends once nothing is connected', hub.exitCode === 0, String(hub.exitCode));

  const logText = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  check('the log records clients and phone access', /client connected/.test(logText) && /phone access on/.test(logText) && /phone access off/.test(logText));

  console.log(`\nlink and hub: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
