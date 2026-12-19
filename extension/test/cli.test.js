// The faustian command, end to end: the CLI (cli/faustian.js) run as a process against
//   1. nothing (Faustian not running), and --launch starting a fake app;
//   2. a real hub in a scratch home with fake windows: outputs, --json against cli/schema.json,
//      exit codes, follow with chat.follow events, the steering commands reaching the window as
//      the user's terminal, and the FAUSTIAN_CHAT guard;
//   3. a fake Link hub that has the steering operations as the MCP plan names them (chat.send,
//      reply.wait, chat.stop, agent.start, permission.answer), for send --wait, allow and start.
// Run: node test/cli.test.js (any Node; HUB_NODE picks the hub's).
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');
const { transcript } = require('../link/transcript');

const ROOT = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-cli-'));
const CLI = path.join(__dirname, '..', 'cli', 'faustian.js');
const HUB = path.join(__dirname, '..', 'remote', 'hub.js');
const schema = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'cli', 'schema.json'), 'utf8'));
const homeOf = (name) => { const h = path.join(ROOT, name); fs.mkdirSync(path.join(h, '.faustian', 'remote'), { recursive: true, mode: 0o700 }); return h; };
const sockOf = (home) => require('../platform').hubSocket(home);
const children = [];

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Runs the CLI to its end: its exit code, standard output and error. */
function run(home, args, { env = {}, input } = {}) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [CLI, ...args], { env: { ...process.env, HOME: home, USERPROFILE: home, NO_COLOR: '1', FAUSTIAN_LAUNCH: '', FAUSTIAN_CHAT: '', FAUSTIAN_CHAT_TOKEN: '', ...env }, stdio: ['pipe', 'pipe', 'pipe'] });
    let out = ''; let err = '';
    child.stdout.on('data', (d) => { out += d; });
    child.stderr.on('data', (d) => { err += d; });
    child.on('close', (code) => resolve({ code, out, err }));
    if (input !== undefined) { child.stdin.end(input); } else { child.stdin.end(); }
  });
}

/** Starts the CLI and leaves it running (follow, --wait); `.done` resolves as run() does. */
function startCli(home, args, env = {}) {
  const child = spawn(process.execPath, [CLI, ...args], { env: { ...process.env, HOME: home, USERPROFILE: home, NO_COLOR: '1', FAUSTIAN_CHAT: '', FAUSTIAN_CHAT_TOKEN: '', ...env }, stdio: ['pipe', 'pipe', 'pipe'] });
  children.push(child);
  const r = { child, out: '', err: '' };
  child.stdout.on('data', (d) => { r.out += d; });
  child.stderr.on('data', (d) => { r.err += d; });
  r.done = new Promise((resolve) => child.on('close', (code) => resolve({ code, out: r.out, err: r.err })));
  child.stdin.end();
  return r;
}
const until = async (test, ms = 3000) => { for (let i = 0; i < ms / 25 && !test(); i++) { await sleep(25); } return test(); };

const jsonLines = (text) => text.trim().split('\n').filter(Boolean).map((l) => { try { return JSON.parse(l); } catch { return { unparsed: l }; } });

/** Whether a document matches an entry of cli/schema.json. */
function matches(doc, name) {
  const entry = schema[name];
  if (!entry || !doc) { return `no ${name}`; }
  const type = (x) => (Array.isArray(x) ? 'array' : x === null ? 'null' : typeof x);
  for (const [k, t] of Object.entries(entry.fields)) { if (type(doc[k]) !== t) { return `${name}.${k} is ${type(doc[k])}, not ${t}`; } }
  if (doc.v !== 1) { return `${name}: v is ${doc.v}`; }
  const list = entry.list ? doc[entry.list] : name === 'status.running' ? doc.windows : null;
  for (const el of list || []) {
    for (const [k, t] of Object.entries(entry.items || {})) { if (type(el[k]) !== t) { return `${name}[].${k} is ${type(el[k])}, not ${t}`; } }
  }
  return '';
}

// ---------------------------------------------------------------- fake windows on the real hub

const chat = (id, nickname, state = 'idle', extra = {}) => ({ id, nickname, tool: 'claude', toolName: 'Claude Code', accountLabel: 'Work', cwd: '/p/proj', project: 'proj', title: `about ${nickname}`, state, autoApprove: false, options: [], ...extra });
const MODE = { id: 'mode', category: 'mode', current: 'default', choices: [{ value: 'default', name: 'Default' }, { value: 'acceptEdits', name: 'Accept Edits' }, { value: 'bypassPermissions', name: 'Bypass Permissions' }] };

function fakeWindow(home, label, chats, sessions) {
  return new Promise((resolve) => {
    const s = net.connect(sockOf(home));
    const w = { s, label, id: null, follows: new Set(), chats, asked: [] };
    let buf = '';
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    w.setChats = (list) => { w.chats = list; w.send({ t: 'chats', list }); };
    /** A round of changes of a chat, as the window's update loop sends it. */
    w.update = (chatId, changed, state) => {
      const session = sessions[chatId];
      session.state = state || session.state;
      for (const it of changed) { const at = session.items.findIndex((x) => x.id === it.id); if (at >= 0) { session.items[at] = it; } else { session.items.push(it); } }
      w.send({ t: 'update', chat: chatId, msg: { type: 'update', full: false, meta: { nickname: session.nickname, state: session.state }, order: session.items.map((x) => x.id), items: changed } });
    };
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'follow') { if (m.on) { w.follows.add(m.chat); } else { w.follows.delete(m.chat); } }
        if (m.t === 'request') {
          let reply = { ok: false, error: 'unknown request' };
          if (m.kind === 'transcript') { reply = sessions[m.chat] ? { ok: true, data: transcript(sessions[m.chat], m) } : { ok: false, error: 'This chat is closed.' }; }
          if (m.kind === 'accounts') { reply = { ok: true, data: [{ id: 'claude-work', toolName: 'Claude Code', label: 'Work', color: '#f00' }, { id: 'codex-home', toolName: 'Codex', label: 'Home' }] }; }
          if (m.kind === 'projects') { reply = { ok: true, data: [{ name: 'proj', path: '/p/proj', display: '/p/proj', open: true }, { name: 'site', path: '/p/site', display: '/p/site' }] }; }
          // Steering, as mcp-server/window.js answers it (the real window code is tested in
          // link-terminal.test.js); what was asked is kept for the checks.
          if (['message', 'stop', 'decide', 'startAgent', 'control'].includes(m.kind)) { w.asked.push(m); }
          if (m.kind === 'reach') { reply = { ok: true, data: {} }; } // the user allows an agent to read another chat
          if (m.kind === 'message') { reply = { ok: true, data: { status: 'delivered', state: 'running' } }; }
          if (m.kind === 'stop') { reply = { ok: true, data: { state: 'idle' } }; }
          if (m.kind === 'decide') { reply = { ok: true, data: { decision: m.option } }; }
          if (m.kind === 'startAgent') { reply = { ok: true, data: { chat: 'c9', nickname: 'Yeni Ali', account: 'Claude Code · Work', folder: m.folder } }; }
          if (m.kind === 'control') { reply = { ok: true, data: m.what === 'option' ? { option: m.option, current: m.value } : { autoApprove: !!m.on } }; }
          w.send({ t: 'reply', id: m.id, ...reply });
        }
      }
    });
    s.on('connect', () => { w.send({ t: 'hello', role: 'window', label }); w.send({ t: 'chats', list: chats }); });
  });
}

function startHub(home) {
  const hub = spawn(process.env.HUB_NODE || process.execPath, [HUB], { env: { ...process.env, HOME: home, USERPROFILE: home, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '1500' }, stdio: 'inherit' });
  children.push(hub);
  return hub;
}

// ---------------------------------------------------------------- a fake Link hub with the steering operations

/** A Link hub that answers like the hub will once the MCP work lands; it records each call. */
function fakeLinkHub(home) {
  const calls = [];
  const conns = new Set();
  const sessions = {
    'w:c1': { nickname: 'Deli Recep', state: 'idle', items: [{ id: 'u0', kind: 'user', text: 'earlier' }, { id: 'a0', kind: 'agent', text: 'earlier answer' }] },
    'w:c2': { nickname: 'Soran Ayşe', state: 'idle', items: [] },
    'w:c3': { nickname: 'Sessiz Ali', state: 'idle', items: [] },
    'w:c4': { nickname: 'Bekleyen Can', state: 'permission', items: [{ id: 'p1', kind: 'permission', title: 'Run npm test', detail: 'npm test', options: [{ id: 'o-once', label: 'Allow', kind: 'allow_once' }, { id: 'o-always', label: 'Always', kind: 'allow_always' }, { id: 'o-no', label: 'Reject', kind: 'reject_once' }], decision: null }] },
  };
  const list = () => Object.entries(sessions).map(([key, s]) => ({ key, window: 'w', windowLabel: 'One', nickname: s.nickname, tool: 'claude', toolName: 'Claude Code', account: 'Work', folder: '/p/proj', project: 'proj', title: '', state: s.state, waitingPermission: s.state === 'permission', autoApprove: false, options: [], lastActivity: 0 }));
  const followers = new Map();
  const event = (key, changed) => {
    const s = sessions[key];
    for (const it of changed) { if (!s.items.find((x) => x.id === it.id)) { s.items.push(it); } else { Object.assign(s.items.find((x) => x.id === it.id), it); } }
    const items = changed.map((it) => require('../link/transcript').compact(it, s.items.findIndex((x) => x.id === it.id), 50000));
    for (const conn of followers.get(key) || []) { conn.write(JSON.stringify({ t: 'event', event: 'chat.update', chat: key, nickname: s.nickname, state: s.state, items }) + '\n'); }
  };
  const replies = new Map();
  const server = net.createServer((conn) => {
    conns.add(conn);
    let buf = '';
    conn.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'hello') { conn.write(JSON.stringify({ t: 'welcome', protocol: 2, client: 'x' }) + '\n'); continue; }
        if (m.t !== 'call') { continue; }
        calls.push({ op: m.op, args: m.args });
        const ok = (data) => conn.write(JSON.stringify({ t: 'result', id: m.id, ok: true, data }) + '\n');
        const no = (error) => conn.write(JSON.stringify({ t: 'result', id: m.id, ok: false, error }) + '\n');
        const key = m.args.chat;
        switch (m.op) {
          case 'hub.status': ok({ protocol: 2, phone: false, windows: [{ id: 'w', label: 'One', chats: 4 }] }); break;
          case 'chats.list': ok(list()); break;
          case 'chat.read': ok({ ...transcript(sessions[key], m.args), chat: key }); break;
          case 'chat.follow': (followers.get(key) || followers.set(key, new Set()).get(key)).add(conn); ok({ chat: key, nickname: sessions[key].nickname, state: sessions[key].state }); break;
          case 'chat.send': {
            const messageId = `m${calls.length}`;
            ok({ messageId, state: 'delivered' });
            const s = sessions[key];
            // Recep answers; Ayşe asks for permission first; Ali never answers.
            if (key === 'w:c1') {
              setTimeout(() => { s.state = 'running'; event(key, [{ id: `u-${messageId}`, kind: 'user', text: m.args.text }, { id: `a-${messageId}`, kind: 'agent', text: 'Hel' }]); }, 80);
              setTimeout(() => { event(key, [{ id: `a-${messageId}`, kind: 'agent', text: 'Hello from Recep' }]); }, 160);
              setTimeout(() => { s.state = 'idle'; event(key, []); replies.set(messageId, 'Hello from Recep'); }, 240);
            }
            if (key === 'w:c2') {
              setTimeout(() => { s.state = 'permission'; event(key, [{ id: `u-${messageId}`, kind: 'user', text: m.args.text }, { id: 'p9', kind: 'permission', title: 'Edit a.js', detail: 'a.js', options: [{ id: 'y', label: 'Allow', kind: 'allow_once' }, { id: 'n', label: 'Reject', kind: 'reject_once' }], decision: null }]); }, 80);
            }
            break;
          }
          case 'reply.wait': {
            const t0 = Date.now();
            const poll = () => {
              if (replies.has(m.args.messageId)) { ok({ status: 'done', reply: replies.get(m.args.messageId), state: 'idle' }); return; }
              if (Date.now() - t0 > m.args.timeoutSeconds * 1000) { ok({ status: 'pending', messageId: m.args.messageId }); return; }
              setTimeout(poll, 20);
            };
            poll();
            break;
          }
          case 'chat.stop': ok({ state: 'idle' }); break;
          case 'permission.answer': {
            const card = sessions[key].items.find((x) => x.id === m.args.item);
            const option = card && card.options.find((o) => o.id === m.args.option);
            if (!option) { no('no such option'); break; }
            card.decision = option.label;
            ok({ decision: option.label });
            break;
          }
          case 'accounts.list': ok([{ id: 'claude-work', toolName: 'Claude Code', label: 'Work' }, { id: 'codex-work', toolName: 'Codex', label: 'Work' }]); break;
          case 'projects.list': ok([{ name: 'proj', path: '/p/proj' }]); break;
          case 'agent.start': {
            sessions['w:new'] = { nickname: 'Yeni Veli', state: 'running', items: [{ id: 'u', kind: 'user', text: m.args.prompt || '' }] };
            ok({ key: 'w:new', nickname: 'Yeni Veli', folder: m.args.folder, messageId: 'start1' });
            setTimeout(() => { sessions['w:new'].state = 'idle'; event('w:new', [{ id: 'a', kind: 'agent', text: 'Ready.' }]); replies.set('start1', 'Ready.'); }, 100);
            break;
          }
          default: no(`unknown operation: ${m.op}`);
        }
      }
    });
    conn.on('close', () => conns.delete(conn));
    conn.on('error', () => {});
  });
  return new Promise((resolve) => server.listen(sockOf(home), () => resolve({ server, calls, sessions, close: () => { for (const c of conns) { c.destroy(); } server.close(); } })));
}

// ---------------------------------------------------------------- the tests

async function notRunning() {
  const home = homeOf('none');
  for (const args of [['chats'], ['show', 'x'], ['follow', 'x'], ['accounts'], ['projects'], ['permissions'], ['send', 'x', 'hi'], ['stop', 'x'], ['allow', 'x'], ['start', '--account', 'a']]) {
    const r = await run(home, args);
    check(`not running: ${args[0]} exits 3 with the message`, r.code === 3 && r.err.includes('Faustian is not running. Start it, or pass --launch.'), JSON.stringify(r));
  }
  const s = await run(home, ['status']);
  check('not running: status says so, exit 3, launches nothing', s.code === 3 && /not running/.test(s.out));
  const j = await run(home, ['chats', '--json']);
  const doc = JSON.parse(j.out);
  check('not running: --json error document', j.code === 3 && doc.error.code === 'not-running' && !matches(doc, 'error'), j.out);
  const sj = await run(home, ['status', '--json']);
  check('not running: status --json', sj.code === 3 && !matches(JSON.parse(sj.out), 'status') && JSON.parse(sj.out).running === false);
  // A socket left over from a crash, with nobody behind it (a named pipe on Windows is never left over).
  if (process.platform !== 'win32') {
    fs.writeFileSync(sockOf(home), '');
    const stale = await run(home, ['chats']);
    check('a stale socket file counts as not running', stale.code === 3, JSON.stringify(stale));
    fs.rmSync(sockOf(home));
  }

  // --launch: the "app" starts a hub and a window joins it; the command then goes on.
  const app = path.join(ROOT, 'fake-app.js');
  fs.writeFileSync(app, `
    const { spawn } = require('child_process'); const net = require('net'); const fs = require('fs');
    const hub = spawn(process.env.HUB_NODE || process.execPath, [${JSON.stringify(HUB)}], { env: { ...process.env, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '500' }, stdio: 'ignore' });
    const sock = ${JSON.stringify(sockOf(home))};
    const join = () => { const s = net.connect(sock);
      s.on('connect', () => { s.write(JSON.stringify({ t: 'hello', role: 'window', label: 'Launched' }) + '\\n'); s.write(JSON.stringify({ t: 'chats', list: [{ id: 'l1', nickname: 'Yeni Gelen', tool: 'claude', toolName: 'Claude Code', accountLabel: 'Work', cwd: '/p', state: 'idle' }] }) + '\\n'); });
      s.on('error', () => setTimeout(join, 100)); setTimeout(() => { s.destroy(); hub.kill(); process.exit(0); }, 6000); };
    join();`);
  const launched = await run(home, ['chats', '--launch'], { env: { FAUSTIAN_LAUNCH_COMMAND: `"${process.execPath}" "${app}"` } });
  check('--launch starts Faustian, waits for a window, and goes on', launched.code === 0 && /Yeni Gelen/.test(launched.out) && /Starting Faustian/.test(launched.err), JSON.stringify(launched));
  await sleep(300);
}

async function realHub() {
  const home = homeOf('hub');
  const hub = startHub(home);
  for (let i = 0; i < 50 && !require('../platform').hubUp(sockOf(home)); i++) { await sleep(100); }

  // A hub with no window is "not running" for the CLI.
  const empty = await run(home, ['chats']);
  check('a hub with no window counts as not running', empty.code === 3, JSON.stringify(empty));

  const recep = { nickname: 'Deli Recep', state: 'idle', items: [
    { id: 'i0', kind: 'user', text: 'Run the tests' },
    { id: 'i1', kind: 'tool', title: 'npm test', toolKind: 'execute', status: 'completed', diffs: [], locations: [], output: 'ok' },
    { id: 'i2', kind: 'tool', title: 'Edit src/x.js', toolKind: 'edit', status: 'completed', diffs: [{ path: '/p/proj/src/x.js', oldText: 'a\nb\nc', newText: 'a\nB\nc\nd' }], locations: [] },
    { id: 'i3', kind: 'agent', text: 'All tests pass.' },
  ] };
  const temel = { nickname: 'Varyemez Temel', state: 'permission', items: [
    { id: 'p1', kind: 'permission', title: 'Run rm -rf build', detail: 'rm -rf build', options: [{ id: 'once', label: 'Allow', kind: 'allow_once' }, { id: 'no', label: 'Reject', kind: 'reject_once' }], decision: null },
  ] };
  const w1 = await fakeWindow(home, 'One', [chat('c1', 'Deli Recep', 'idle', { options: [MODE] }), chat('c2', 'Varyemez Temel', 'permission')], { c1: recep, c2: temel });
  const w2 = await fakeWindow(home, 'Two', [chat('c3', 'Uzun Temel', 'running', { tool: 'codex', toolName: 'Codex', cwd: '/p/site', project: 'site' })], { c3: { nickname: 'Uzun Temel', state: 'running', items: [] } });
  await sleep(200);

  const st = await run(home, ['status']);
  check('status: windows, chats, phone access', st.code === 0 && /2 windows, 3 chats \(1 working, 1 waiting for permission\)/.test(st.out) && /Phone access is off/.test(st.out), st.out);
  const stj = await run(home, ['status', '--json']);
  check('status --json matches the schema', stj.code === 0 && !matches(JSON.parse(stj.out), 'status.running'), matches(JSON.parse(stj.out), 'status.running'));

  const t0 = Date.now();
  const chats = await run(home, ['chats']);
  const took = Date.now() - t0;
  check('chats: a table of every window\'s chats', chats.code === 0 && /Deli Recep\s+Claude Code\/Work\s+idle\s+proj/.test(chats.out) && /Uzun Temel\s+Codex\/Work\s+working\s+site/.test(chats.out) && /waiting for permission/.test(chats.out), chats.out);
  check(`chats answers quickly (${took} ms, process start included)`, took < 1500);
  const cj = await run(home, ['chats', '--json']);
  const cdoc = JSON.parse(cj.out);
  check('chats --json matches the schema', cj.code === 0 && cdoc.chats.length === 3 && !matches(cdoc, 'chats'), matches(cdoc, 'chats'));
  check('chats --waiting', JSON.parse((await run(home, ['chats', '--waiting', '--json'])).out).chats.map((x) => x.nickname).join() === 'Varyemez Temel');
  check('chats --tool codex', JSON.parse((await run(home, ['chats', '--tool', 'codex', '--json'])).out).chats.map((x) => x.nickname).join() === 'Uzun Temel');
  check('chats --window Two', JSON.parse((await run(home, ['chats', '--window', 'Two', '--json'])).out).chats.length === 1);
  check('chats --folder', JSON.parse((await run(home, ['chats', '--folder', '/p/site', '--json'])).out).chats.length === 1);

  const show = await run(home, ['show', 'Recep']);
  check('show: messages, tool calls, an edit as +/-, the answer', show.code === 0 && /› Run the tests/.test(show.out) && /• npm test · done/.test(show.out) && /\+2 −1 \/p\/proj\/src\/x\.js/.test(show.out) && /Deli Recep: All tests pass\./.test(show.out), show.out);
  const sj = await run(home, ['show', 'deli recep', '--json', '--last', '2']);
  const sdoc = JSON.parse(sj.out);
  check('show --json --last 2 matches the schema', sj.code === 0 && sdoc.items.length === 2 && sdoc.items[1].text === 'All tests pass.' && !matches(sdoc, 'show'), sj.out);
  const byKey = await run(home, ['show', `${w1.id}:c1`, '--json']);
  check('show by key', byKey.code === 0 && JSON.parse(byKey.out).nickname === 'Deli Recep');
  const byPrefix = await run(home, ['show', w2.id.slice(0, 5), '--json']);
  check('show by a unique start of the key', byPrefix.code === 0 && JSON.parse(byPrefix.out).nickname === 'Uzun Temel', byPrefix.out + byPrefix.err);
  const amb = await run(home, ['show', 'Temel']);
  check('two chats named alike: exit 4 naming both', amb.code === 4 && /Varyemez Temel/.test(amb.err) && /Uzun Temel/.test(amb.err), JSON.stringify(amb));
  const ambj = await run(home, ['show', 'Temel', '--json']);
  check('…and --json says ambiguous', JSON.parse(ambj.out).error.code === 'ambiguous');
  const none = await run(home, ['show', 'Nobody']);
  check('no such chat: exit 4', none.code === 4 && /no chat named Nobody/.test(none.err));
  const noArg = await run(home, ['show']);
  check('show with no chat: wrong usage, exit 2', noArg.code === 2, JSON.stringify(noArg));

  const acc = await run(home, ['accounts']);
  check('accounts', acc.code === 0 && /claude-work\s+Claude Code\s+Work/.test(acc.out));
  const accj = JSON.parse((await run(home, ['accounts', '--json'])).out);
  check('accounts --json matches the schema', !matches(accj, 'accounts') && accj.accounts.length === 2);
  const pr = await run(home, ['projects']);
  check('projects', pr.code === 0 && /proj\s+\/p\/proj\s+open/.test(pr.out) && /site/.test(pr.out));
  check('projects --json matches the schema', !matches(JSON.parse((await run(home, ['projects', '--json'])).out), 'projects'));

  const perms = await run(home, ['permissions']);
  check('permissions: the open card with its options', perms.code === 0 && /Varyemez Temel: \? Run rm -rf build/.test(perms.out) && /\[once\] Allow/.test(perms.out), perms.out);
  const pj = JSON.parse((await run(home, ['permissions', '--json'])).out);
  check('permissions --json matches the schema', !matches(pj, 'permissions') && pj.permissions[0].id === 'p1');

  // Steering: from the user's terminal (no token, no FAUSTIAN_CHAT) the hub lets every command
  // through to the window of the chat.
  const kinds = { send: 'message', stop: 'stop', start: 'startAgent', allow: 'decide', reject: 'decide', mode: 'control', 'auto-approve': 'control' };
  for (const args of [['send', 'Recep', 'hello'], ['stop', 'Recep'], ['start', '--account', 'claude/work', '--folder', ROOT], ['allow', 'Varyemez Temel'], ['reject', 'varyemez temel'], ['mode', 'Recep', 'default'], ['auto-approve', 'Recep', 'off']]) {
    const asked = w1.asked.length;
    const r = await run(home, args);
    const got = w1.asked[asked];
    check(`${args[0]}: from the terminal, to the window as the user`, r.code === 0 && got && got.kind === kinds[args[0]] && got.from && got.from.kind === 'terminal', JSON.stringify({ r, got }));
  }
  const started = w1.asked.find((m) => m.kind === 'startAgent');
  check('start: the account and the folder reach the window', started.account === 'claude-work' && started.folder === ROOT);
  const startOut = await run(home, ['start', '--account', 'claude/work', '--folder', ROOT, '--json']);
  check('start --json gives the new chat\'s key', JSON.parse(startOut.out).key === `${w1.id}:c9`, startOut.out);
  const decided = w1.asked.filter((m) => m.kind === 'decide');
  check('allow and reject pick the card\'s options', decided[0].item === 'p1' && decided[0].option === 'once' && decided[1].option === 'no');
  const autoNo = await run(home, ['auto-approve', 'Recep', 'on']);
  check('auto-approve on without a terminal or --yes: exit 5', autoNo.code === 5 && /--yes/.test(autoNo.err), JSON.stringify(autoNo));
  const autoYes = await run(home, ['auto-approve', 'Recep', 'on', '--yes']);
  const autoAsked = w1.asked[w1.asked.length - 1];
  check('auto-approve on --yes goes to the window, which asks (confirmed: yes)', autoYes.code === 0 && autoAsked.what === 'autoApprove' && autoAsked.on === true && autoAsked.confirmed === 'yes', JSON.stringify(autoAsked));
  // Run by an agent (FAUSTIAN_CHAT in its environment): no more than the agent.
  const asAgent = { env: { FAUSTIAN_CHAT: `${w1.id}:c1` } };
  const agentAllow = await run(home, ['allow', 'Varyemez Temel'], asAgent);
  check('FAUSTIAN_CHAT: allow is refused (exit 5)', agentAllow.code === 5 && /agents cannot/.test(agentAllow.err), JSON.stringify(agentAllow));
  const agentAuto = await run(home, ['auto-approve', 'Recep', 'off', '--json'], asAgent);
  check('FAUSTIAN_CHAT: auto-approve is refused, as JSON', agentAuto.code === 5 && JSON.parse(agentAuto.out).error.code === 'not-allowed', agentAuto.out);
  const agentRead = await run(home, ['chats'], asAgent);
  check('FAUSTIAN_CHAT: reading still works', agentRead.code === 0 && /Deli Recep/.test(agentRead.out));
  const modeNo = await run(home, ['mode', 'Recep', 'bypassPermissions']);
  check('an automatic mode without --yes: exit 5', modeNo.code === 5 && /without asking/.test(modeNo.err), JSON.stringify(modeNo));
  const modeShow = await run(home, ['mode', 'Recep']);
  check('mode: the choices, the current one marked', modeShow.code === 0 && /●\s+default/.test(modeShow.out) && /bypassPermissions/.test(modeShow.out), modeShow.out);
  const modeBad = await run(home, ['mode', 'Recep', 'turbo']);
  check('a mode the chat does not have: exit 4', modeBad.code === 4);

  // follow: the page, then each change once, as the window sends it.
  w1.update('c1', [], 'running');
  const f = startCli(home, ['follow', 'Recep', '--json', '--until', 'idle', '--last', '2']);
  await until(() => w1.follows.has('c1'));
  check('following asks the window for updates', w1.follows.has('c1'));
  await until(() => f.out.includes('"state"'));
  w1.update('c1', [{ id: 'i4', kind: 'user', text: 'again' }, { id: 'i5', kind: 'agent', text: 'Work' }]);
  await sleep(60);
  w1.update('c1', [{ id: 'i5', kind: 'agent', text: 'Working on it' }, { id: 'i6', kind: 'tool', title: 'npm test', toolKind: 'execute', status: 'in_progress', diffs: [], locations: [] }]);
  await sleep(60);
  w1.update('c1', [{ id: 'i6', kind: 'tool', title: 'npm test', toolKind: 'execute', status: 'completed', diffs: [], locations: [] }, { id: 'i7', kind: 'agent', text: 'Done.' }], 'idle');
  const fr = await f.done;
  const lines = jsonLines(fr.out);
  const bad = lines.map((l) => matches(l, `event.${l.event}`)).filter(Boolean);
  check('follow --json: one object per line, each matching the schema', fr.code === 0 && lines.length > 5 && !bad.length, bad.join('; ') + fr.err);
  const items = lines.filter((l) => l.event === 'item').map((l) => l.item);
  check('follow --json: the page first, then the changes in order', items[0].at === 2 && items.some((i) => i.at === 5 && i.text === 'Working on it') && items.some((i) => i.at === 6 && i.status === 'completed'), JSON.stringify(items));
  check('follow --json: states, and the end when idle', lines.filter((l) => l.event === 'state').map((l) => l.state).join() === 'running,idle' && lines[lines.length - 1].event === 'end' && lines[lines.length - 1].reason === 'idle', lines.map((l) => l.event + ':' + (l.state || '')).join());
  await until(() => !w1.follows.has('c1'));
  check('the window stops sending once nobody follows', !w1.follows.has('c1'));

  // follow as text: streamed text printed once, a tool's change of status, then the chat closes.
  const ft = startCli(home, ['follow', 'Recep', '--last', '1']);
  await until(() => w1.follows.has('c1') && ft.out.includes('idle'));
  w1.update('c1', [{ id: 'i8', kind: 'agent', text: 'Str' }], 'running');
  await sleep(50);
  w1.update('c1', [{ id: 'i8', kind: 'agent', text: 'Streaming text' }, { id: 'i9', kind: 'tool', title: 'ls', toolKind: 'execute', status: 'pending', diffs: [], locations: [] }]);
  await sleep(50);
  // A full round, as when a tab opens: everything again, printed once.
  w1.send({ t: 'update', chat: 'c1', msg: { type: 'update', full: true, meta: { nickname: 'Deli Recep', state: 'running' }, order: recep.items.map((x) => x.id), items: recep.items } });
  await sleep(50);
  w1.update('c1', [{ id: 'i9', kind: 'tool', title: 'ls', toolKind: 'execute', status: 'completed', diffs: [], locations: [] }]);
  await sleep(50);
  w1.setChats([chat('c2', 'Varyemez Temel', 'permission')]);
  const ftr = await ft.done;
  check('follow: streamed text once, whole', ftr.out.split('Deli Recep: Str').length === 2 && /Deli Recep: Streaming text\n/.test(ftr.out), JSON.stringify(ftr.out));
  check('follow: a tool call and its change of status', /• ls · running/.test(ftr.out) && /• ls · done/.test(ftr.out));
  check('follow: a full round prints nothing twice', ftr.out.split('All tests pass.').length <= 2 && ftr.out.split('Run the tests').length === 1, ftr.out);
  check('follow ends when the chat closes', ftr.code === 0 && /was closed/.test(ftr.err), JSON.stringify(ftr));

  // follow ends when the window goes.
  const fw = startCli(home, ['follow', 'Uzun Temel']);
  // Followed first, read second: the window goes only once the command has read the chat.
  await until(() => w2.follows.has('c3') && fw.out.includes('idle'));
  w2.s.destroy();
  const fwr = await fw.done;
  check('follow ends when the chat\'s window closes', fwr.code === 0 && /was closed/.test(fwr.err), JSON.stringify(fwr));

  // Link: chat.follow is a read operation; unfollow and a second follower count right.
  const link = require('../link/client');
  process.env.HOME = home; process.env.USERPROFILE = home;
  const a = link.connect({ name: 'a', reconnect: false, socket: sockOf(home) });
  const b = link.connect({ name: 'b', reconnect: false, socket: sockOf(home) });
  const events = [];
  a.on('event', (m) => events.push(m));
  const me = await a.call('whoami');
  const fol = await a.call('chat.follow', { chat: 'Varyemez Temel' });
  await b.call('chat.follow', { chat: 'Varyemez Temel' });
  check('chat.follow (a read operation) for a local client', me.role === 'terminal' && me.grants.includes('read') && fol.chat === `${w1.id}:c2` && fol.state === 'permission');
  w1.update('c2', [{ id: 'p1', kind: 'permission', title: 'Run rm -rf build', detail: 'rm -rf build', options: [], decision: 'Allow' }], 'running');
  await until(() => events.length);
  check('a chat.update event carries the changed items as chat.read gives them', events[0].event === 'chat.update' && events[0].state === 'running' && events[0].items[0].at === 0 && events[0].items[0].decision === 'Allow', JSON.stringify(events[0]));
  await a.call('chat.unfollow', { chat: fol.chat });
  check('one follower left: the window keeps sending', w1.follows.has('c2'));
  b.close();
  await until(() => !w1.follows.has('c2'));
  check('the last follower gone: the window stops', !w1.follows.has('c2'));
  a.close();

  // Completion: names from the hub, scripts for each shell.
  const comp = await run(home, ['__complete', 'chats']);
  check('completion lists chat nicknames', comp.code === 0 && comp.out.trim().split('\n').includes('Varyemez Temel'), comp.out);
  for (const sh of ['zsh', 'bash', 'fish']) {
    const r = await run(home, ['completion', sh]);
    check(`completion ${sh}`, r.code === 0 && /faustian __complete chats/.test(r.out) && r.out.includes('follow'));
  }

  w1.s.destroy();
  hub.kill();
}

async function steering() {
  const home = homeOf('steer');
  const fake = await fakeLinkHub(home);
  const last = (op) => [...fake.calls].reverse().find((x) => x.op === op);

  const sent = await run(home, ['send', 'Recep', 'run', 'the', 'tests']);
  check('send: the words after the chat are the message', sent.code === 0 && last('chat.send').args.text === 'run the tests' && last('chat.send').args.chat === 'w:c1' && /Sent to Deli Recep \(delivered\)/.test(sent.err), JSON.stringify(sent));
  await sleep(400);
  fake.sessions['w:c1'].state = 'idle';
  const stdin = await run(home, ['send', 'Recep', '-', '--json'], { input: 'from a pipe\n' });
  check('send - reads standard input', stdin.code === 0 && last('chat.send').args.text === 'from a pipe\n' && JSON.parse(stdin.out).messageId, stdin.out);
  await sleep(400);
  const file = path.join(ROOT, 'notes.txt');
  fs.writeFileSync(file, 'x');
  await run(home, ['send', 'Recep', 'look', '--attach', file, '--queue']);
  check('send --attach adds @path; --queue is passed on', last('chat.send').args.text === `look @${file}` && last('chat.send').args.queue === true);
  await sleep(400);

  const waited = await run(home, ['send', 'Recep', 'hi', '--wait']);
  check('send --wait prints only the reply on standard output', waited.code === 0 && waited.out === 'Hello from Recep\n' && fake.calls.some((x) => x.op === 'reply.wait'), JSON.stringify(waited));
  await sleep(100);
  const wj = await run(home, ['send', 'Recep', 'hi', '--wait', '--json']);
  const wl = jsonLines(wj.out);
  check('send --wait --json: sent, items, states, end with the reply', wj.code === 0 && wl[0].event === 'sent' && wl.some((l) => l.event === 'item' && l.item.text === 'Hello from Recep') && wl[wl.length - 1].event === 'end' && wl[wl.length - 1].reply === 'Hello from Recep', wj.out);

  const perm = await run(home, ['send', 'Ayşe', 'edit a.js', '--wait']);
  check('send --wait: a card opens, exit 6 with the card', perm.code === 6 && /waiting for permission/.test(perm.err) && /Edit a\.js/.test(perm.err), JSON.stringify(perm));
  const allowed = await run(home, ['allow', 'Ayşe']);
  check('allow answers the open card with allow once', allowed.code === 0 && last('permission.answer').args.item === 'p9' && last('permission.answer').args.option === 'y', JSON.stringify(allowed));
  const pj = await run(home, ['send', 'Ayşe', 'again', '--wait', '--json']);
  check('send --wait --json: a permission event, exit 6', pj.code === 6 && jsonLines(pj.out).some((l) => l.event === 'permission') && jsonLines(pj.out).some((l) => l.error && l.error.code === 'permission'), pj.out);

  const timeout = await run(home, ['send', 'Ali', 'hello?', '--wait', '--timeout', '1']);
  check('send --wait --timeout: exit 124', timeout.code === 124 && /no reply/.test(timeout.err), JSON.stringify(timeout));

  await run(home, ['allow', 'Can', '--always']);
  check('allow --always picks allow always', last('permission.answer').args.option === 'o-always');
  fake.sessions['w:c4'].items[0].decision = null;
  await run(home, ['reject', 'Can']);
  check('reject picks reject', last('permission.answer').args.option === 'o-no');
  fake.sessions['w:c4'].items[0].decision = null;
  const dec = await run(home, ['decide', 'Can', '--card', 'p1', '--option', 'o-once']);
  check('decide with a card and an option', dec.code === 0 && last('permission.answer').args.option === 'o-once');
  const noCard = await run(home, ['allow', 'Recep']);
  check('allow with no open card: exit 4', noCard.code === 4 && /no open permission card/.test(noCard.err));

  const stop = await run(home, ['stop', 'Recep']);
  check('stop', stop.code === 0 && last('chat.stop').args.chat === 'w:c1' && /Stopped Deli Recep/.test(stop.out));

  const amb = await run(home, ['start', '--account', 'Work']);
  check('start: an account label two accounts share is ambiguous', amb.code === 4 && /2 accounts/.test(amb.err), JSON.stringify(amb));
  const started = await run(home, ['start', '--account', 'claude/work', '--folder', ROOT, '--prompt', 'hello', '--wait']);
  check('start --account claude/work --folder --prompt --wait', started.code === 0 && last('agent.start').args.account === 'claude-work' && last('agent.start').args.folder === ROOT && last('agent.start').args.prompt === 'hello' && started.out === 'Ready.\n', JSON.stringify(started));
  const byProject = await run(home, ['start', '--account', 'codex-work', '--folder', 'proj', '--json']);
  check('start --folder takes a project\'s name', byProject.code === 0 && last('agent.start').args.folder === '/p/proj' && JSON.parse(byProject.out).key === 'w:new', byProject.out);
  const here = await run(home, ['start', '--account', 'claude-work']);
  check('start without --folder uses the current folder', here.code === 0 && last('agent.start').args.folder === process.cwd());
  const noFolder = await run(home, ['start', '--account', 'claude-work', '--folder', 'nowhere-at-all']);
  check('start with an unknown folder: exit 4', noFolder.code === 4);
  const usage = await run(home, ['start']);
  check('start without --account: exit 2', usage.code === 2);

  fake.close();
}

async function main() {
  process.on('exit', () => { for (const c of children) { try { c.kill(); } catch { /* gone */ } } fs.rmSync(ROOT, { recursive: true, force: true }); });
  const help = await run(homeOf('help'), ['--help']);
  check('--help lists every command', help.code === 0 && ['status', 'chats', 'show', 'follow', 'send', 'allow', 'start', 'completion'].every((c) => help.out.includes(`  ${c}`)));
  const ver = await run(homeOf('help'), ['--version']);
  check('--version prints a version', ver.code === 0 && /^\d+\.\d+/.test(ver.out));
  const usage = await run(homeOf('help'), ['chats', '--last']);
  check('a wrong option: exit 2', usage.code === 2);
  // The dispatch script knows the same commands as the CLI.
  const script = fs.readFileSync(path.join(__dirname, '..', 'cli', 'faustian'), 'utf8');
  const { COMMANDS } = require('../cli/faustian.js');
  const words = (/^\s*([a-z|-]+)\)\s*# the CLI's commands/m.exec(script) || [])[1] || '';
  check('the faustian script dispatches every CLI command', Object.keys(COMMANDS).filter((c) => c !== 'open').every((c) => words.split('|').includes(c)), words);

  await notRunning();
  await realHub();
  await steering();
  console.log(`\ncli: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
