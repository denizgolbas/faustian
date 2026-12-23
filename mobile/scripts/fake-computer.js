// A computer for trying the app without the editor: a real hub (extension/remote/hub.js) in a
// scratch home, with one window that speaks the window protocol by hand, a few chats, and
// automatic approval of pairing. Prints a pairing link and the matching faustian:// link that
// opens the app's pair screen in a simulator:
//   node scripts/fake-computer.js            (loopback: simulators on this Mac)
//   node scripts/fake-computer.js --lan      (also on the local network, for a phone)
//   node scripts/fake-computer.js --link-port 8719   (for scripts/e2e.js)
//   node scripts/fake-computer.js --name 'Demo Mac'  (a neutral name for screenshots)
//   node scripts/fake-computer.js --projects  (also four demo projects, their agents and a review)
//   node scripts/fake-computer.js --states   (also a question with choices and an agent stopped by an error)
//   node scripts/fake-computer.js --demo     (also account groups, jobs with runs, a week of spending:
//                                             scripts/demo-data.js; the jobs run with the stub agent)
//   node scripts/fake-computer.js --lan --port 47403   (the hub's port on the network; any free one by default)
//   node scripts/fake-computer.js --control 47413   (changes the chats on request, for the Live Activity,
//                                             the widgets and the notifications; see `control` below)
//   node scripts/fake-computer.js --state-dir /tmp/fake-mac   (keeps its home there: the same keys, pairings
//                                             and demo data after a restart, so a phone reconnects by itself)
// Press Ctrl-C to stop; the scratch home is removed (a --state-dir is kept).
const fs = require('fs');
const os = require('os');
const net = require('net');
const http = require('http');
const path = require('path');
const { spawn } = require('child_process');
const platform = require('../../extension/platform');

const lan = process.argv.includes('--lan');
/** `--link-port 8719`: serves a fresh pairing link at http://127.0.0.1:8719/ (the end-to-end flows ask for one). */
const linkPort = Number(process.argv[process.argv.indexOf('--link-port') + 1]) || 0;
/** `--name "Demo Mac"`: the name the computer gives itself, instead of this Mac's own name (for screenshots). */
const name = process.argv.includes('--name') ? String(process.argv[process.argv.indexOf('--name') + 1] || '') : '';
/** `--projects`: demo projects made through the hub's own operations (see seedProjects below). */
const demoProjects = process.argv.includes('--projects');
/** `--port 47402`: the hub listens on the local network on this port (and the link carries it). */
const lanPortArg = Number(process.argv[process.argv.indexOf('--port') + 1]) || 0;
const demo = process.argv.includes('--demo') ? require('./demo-data') : null;
/** `--control 47413`: http://127.0.0.1:47413/ask?chat=c3 and the like change a chat's state. */
const controlPort = process.argv.includes('--control') ? Number(process.argv[process.argv.indexOf('--control') + 1]) || 0 : 0;
/** `--state-dir <dir>`: the home to keep between runs (made when missing); the demo is seeded once. */
const stateDir = process.argv.includes('--state-dir') ? path.resolve(String(process.argv[process.argv.indexOf('--state-dir') + 1] || '')) : '';
const hubPort = lanPortArg;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// The chats' contents. Deli Recep's has every item kind (src/chat/fixtures/all-kinds.json) and
// waits for a permission answer; the others are short. What the phone sends is acted out: a
// message gets a reply, a permission answer goes on, a stop stops, options change.
const fixture = require('../src/chat/fixtures/all-kinds.json');
const baseMeta = (nickname, tool, label, color, state) => ({ ...fixture.meta, nickname, account: { id: `acc-${label.toLowerCase()}`, tool, label, color }, state, queued: [], steerable: [], usage: null });
const state = {
  c1: { meta: JSON.parse(JSON.stringify(fixture.meta)), items: JSON.parse(JSON.stringify(fixture.items)) },
  c2: { meta: baseMeta('Uzun Hasan', 'codex', 'Home', '#10a37f', 'running'), items: [
    { id: 'u1', kind: 'user', text: 'Run the tests and fix what fails.', label: null, time: Date.now() - 120000 },
    { id: 'u2', kind: 'tool', title: 'npm test', toolKind: 'execute', status: 'in_progress', diffs: [], locations: [], output: '', input: 'npm test', note: 'Run the tests' },
  ] },
  c3: { meta: baseMeta('Varyemez Temel', 'gemini', 'Work', '#4f8ef7', 'idle'), items: [] },
};
const chats = [
  { id: 'c1', title: 'Dark mode' },
  { id: 'c2', title: 'Tests' },
  { id: 'c3', title: 'Release notes' },
];
// `--states`: also a question with choices (not allow or deny) and an agent stopped by an error,
// for the phone's Şimdi cards and its question sheet.
if (process.argv.includes('--states')) {
  state.c3.meta.state = 'error';
  state.c3.items.push({ id: 'e1', kind: 'notice', text: 'The agent stopped: the process exited with code 1.' });
  state.c4 = { meta: { ...baseMeta('Kalfa Nuri', 'codex', 'Home', '#2fbf9b', 'permission'), options: [] }, items: [
    { id: 'q0', kind: 'user', text: 'Add the cart totals.', label: null, time: Date.now() - 300000 },
    { id: 'q1', kind: 'permission', title: 'How should cents be rounded?', detail: 'The cart has three products. Rounding each line can move the total by a cent.', options: [
      { id: 'line', label: 'On every line', kind: 'choice' },
      { id: 'total', label: 'Only on the total', kind: 'choice' },
    ], decision: null },
  ] };
  chats.push({ id: 'c4', title: 'Cart totals' });
}
const summary = (c) => {
  const m = state[c.id].meta;
  return { ...(demoProjects ? { sessionId: `s-${c.id}` } : {}), id: c.id, nickname: m.nickname, tool: m.account.tool, toolName: { claude: 'Claude Code', codex: 'Codex', gemini: 'Gemini CLI' }[m.account.tool], accountLabel: m.account.label, color: m.account.color, cwd: '/Users/me/shop', project: 'shop', title: c.title, state: m.state, autoApprove: !!m.autoApprove, options: m.options };
};
let nextId = 100;

async function main() {
  if (stateDir) { fs.mkdirSync(stateDir, { recursive: true }); }
  const home = stateDir || fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-fake-computer-'));
  // A kept home is seeded once: its demo data, jobs and projects are already there the next time.
  const seededMark = path.join(home, '.fake-computer-seeded');
  const fresh = !fs.existsSync(seededMark);
  const sock = platform.hubSocket(home);
  const env = { ...process.env, HOME: home, USERPROFILE: home, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '86400000', ...(demo ? (fresh ? demo.prepare(home) : demo.envOf(home)) : {}) };
  // A given name replaces os.hostname() in the hub, through a preload in the scratch home.
  const preload = path.join(home, 'name.js');
  if (name) { fs.writeFileSync(preload, `require('os').hostname = () => ${JSON.stringify(name)};\n`); }
  // Also for what the hub starts (a job's runner) and what starts a hub again (a runner that
  // outlived it, with a --state-dir): never this Mac's own name.
  if (name) { env.NODE_OPTIONS = `${env.NODE_OPTIONS ? `${env.NODE_OPTIONS} ` : ''}--require ${JSON.stringify(preload)}`; }
  const hub = spawn(process.execPath, [...(name ? ['-r', preload] : []), path.join(__dirname, '..', '..', 'extension', 'remote', 'hub.js')], { env, stdio: 'inherit' });
  const stop = () => {
    try { hub.kill(); } catch { /* gone */ }
    // A job's runner outlives the hub and would start it again: its command line names this home.
    if (process.platform !== 'win32') { try { require('child_process').execFileSync('pkill', ['-f', path.join(home, '.faustian', 'jobs')], { stdio: 'ignore' }); } catch { /* none */ } }
    if (!stateDir) { try { fs.rmSync(home, { recursive: true, force: true }); } catch { /* busy */ } }
    process.exit(0);
  };
  process.on('SIGINT', stop);
  process.on('SIGTERM', stop);
  for (let i = 0; i < 50 && !platform.hubUp(sock); i++) { await sleep(100); }

  const s = net.connect(sock);
  const send = (m) => s.write(JSON.stringify(m) + '\n');

  /** Tells the phone what changed in a chat, and the chats list its state. */
  const changed = (id, ...touched) => {
    const c = state[id];
    send({ t: 'update', chat: id, msg: { type: 'update', meta: c.meta, order: c.items.map((x) => x.id), items: touched } });
    send({ t: 'chats', list: chats.map(summary) });
  };
  const add = (id, item) => { const it = { id: `n${nextId++}`, ...item }; state[id].items.push(it); return it; };
  const later = (ms, fn) => setTimeout(fn, ms);
  /** A short reply, streamed in two parts, then the agent is idle. */
  const answer = (id, text) => {
    const c = state[id];
    c.meta.state = 'running';
    const tool = add(id, { kind: 'tool', title: 'Read README.md', toolKind: 'read', status: 'in_progress', diffs: [], locations: [{ path: '/Users/me/shop/README.md' }], output: '', input: '/Users/me/shop/README.md', note: '' });
    changed(id, tool);
    later(900, () => { tool.status = 'completed'; const a = add(id, { kind: 'agent', text: text.slice(0, Math.ceil(text.length / 2)) }); changed(id, tool, a);
      later(700, () => { a.text = text; c.meta.state = 'idle'; changed(id, a); }); });
  };
  function act(id, msg) {
    const c = state[id];
    switch (msg.type) {
      case 'send':
        if (['running', 'permission'].includes(c.meta.state)) { c.meta.queued.push(msg.text); c.meta.steerable.push(true); changed(id); break; }
        changed(id, add(id, { kind: 'user', text: msg.text, label: null, time: Date.now() }));
        answer(id, `You said: **${msg.text}**. This is the fake computer: nothing ran.`);
        break;
      case 'cancel': c.meta.state = 'idle'; changed(id, add(id, { kind: 'notice', text: 'Stopped.' })); break;
      case 'decide': {
        const item = c.items.find((x) => x.id === msg.item);
        const option = item && (item.options || []).find((o) => o.id === msg.option);
        if (!item || !option || item.decision) { break; }
        item.decision = option.label;
        changed(id, item);
        if (/reject/.test(option.kind)) { c.meta.state = 'idle'; changed(id, add(id, { kind: 'notice', text: 'The agent was told no.' })); } else { answer(id, 'Installed **zustand**; the choice is kept in a store now.'); }
        break;
      }
      case 'option': {
        const o = c.meta.options.find((x) => x.id === msg.id);
        const choice = o && o.choices.find((x) => x.value === msg.value);
        if (choice) { o.current = choice.value; o.currentName = choice.name; changed(id, add(id, { kind: 'notice', text: `${o.name}: ${choice.name}` })); }
        break;
      }
      case 'autoApprove': c.meta.autoApprove = !c.meta.autoApprove; changed(id, add(id, { kind: 'notice', text: c.meta.autoApprove ? 'Auto-approve is on.' : 'Auto-approve is off.' })); break;
      case 'unqueue': c.meta.queued.splice(msg.index, 1); c.meta.steerable.splice(msg.index, 1); changed(id); break;
      case 'steerQueued': { const [text] = c.meta.queued.splice(msg.index, 1); c.meta.steerable.splice(msg.index, 1); if (text) { changed(id, add(id, { kind: 'user', text, label: null, time: Date.now() })); } break; }
      default: break;
    }
  }
  // For the end-to-end flows (scripts/e2e.js): a fresh pairing link on request, since a code
  // lives two minutes and is used once. Only on this computer.
  const linkWaiters = [];
  if (linkPort) {
    http.createServer((req, res) => {
      linkWaiters.push((link) => { res.setHeader('content-type', 'application/json'); res.end(JSON.stringify({ link, app: `faustian:///pair?link=${encodeURIComponent(link)}`, port: Number(new URL(link).port) })); });
      send({ t: 'pairStart' });
    }).listen(linkPort, '127.0.0.1');
  }
  // `--control`: changes a chat while the phone watches, as an agent at work would. Only on this
  // computer. /ask asks a permission for a command, /question asks a question with choices,
  // /answer answers it on the computer, /run starts work, /done finishes it with a short reply,
  // /fail stops it with an error.
  if (controlPort) {
    http.createServer((req, res) => {
      const u = new URL(req.url || '/', 'http://x');
      const id = u.searchParams.get('chat') || 'c3';
      const c = state[id];
      const what = u.pathname.slice(1);
      if (!c) { res.statusCode = 404; res.end(`no chat ${id}\n`); return; }
      if (what === 'ask') {
        c.meta.state = 'permission';
        changed(id, add(id, { kind: 'permission', title: 'Run git push', detail: u.searchParams.get('cmd') || 'git push origin main', toolKind: 'execute', options: [
          { id: 'allow', label: 'Allow', kind: 'allow_once' }, { id: 'always', label: 'Always allow', kind: 'allow_always' }, { id: 'deny', label: 'Deny', kind: 'reject_once' }], decision: null }));
      } else if (what === 'question') {
        c.meta.state = 'permission';
        changed(id, add(id, { kind: 'permission', title: u.searchParams.get('q') || 'Which branch shall I push to?', detail: '', options: [
          { id: 'main', label: 'main', kind: 'choice' }, { id: 'release', label: 'release', kind: 'choice' }], decision: null }));
      } else if (what === 'run') {
        c.meta.state = 'running';
        changed(id, add(id, { kind: 'tool', title: 'npm test', toolKind: 'execute', status: 'in_progress', diffs: [], locations: [], output: '', input: 'npm test', note: '' }));
      } else if (what === 'done') {
        c.meta.state = 'idle';
        changed(id, add(id, { kind: 'agent', text: 'Done: the tests pass.' }));
      } else if (what === 'answer') {
        // Answered on the computer: the waiting permission is decided and the agent goes on.
        const open = c.items.filter((x) => x.kind === 'permission' && !x.decision);
        for (const x of open) { x.decision = (x.options || [])[0] ? x.options[0].label : 'Allow'; }
        c.meta.state = 'running';
        changed(id, ...open);
      } else if (what === 'fail') {
        c.meta.state = 'error';
        changed(id, add(id, { kind: 'notice', text: 'The agent stopped: the process exited with code 1.' }));
      } else { res.statusCode = 404; res.end('ask, question, answer, run, done or fail\n'); return; }
      console.log(`Control: ${what} ${id}`);
      res.end(`${what} ${id}\n`);
    }).listen(controlPort, '127.0.0.1');
  }
  // Operations this window sends to the hub's projects service, and their answers.
  const opWaiters = new Map();
  let opNext = 1;
  const op = (name, args) => new Promise((done) => { const id = `op${opNext++}`; opWaiters.set(id, done); send({ t: 'op', id, op: name, args }); });
  let buf = '';
  s.on('data', (d) => {
    buf += d;
    let at;
    while ((at = buf.indexOf('\n')) >= 0) {
      const m = JSON.parse(buf.slice(0, at));
      buf = buf.slice(at + 1);
      if (m.t === 'pairing') {
        for (const give of linkWaiters.splice(0)) { give(m.link); }
        console.log(`\nPairing link:\n  ${m.link}\nIn a simulator:\n  xcrun simctl openurl booted 'faustian:///pair?link=${encodeURIComponent(m.link)}'\n`);
      }
      if (m.t === 'opResult' && opWaiters.has(m.id)) { opWaiters.get(m.id)(m); opWaiters.delete(m.id); }
      if (m.t === 'approve') { console.log(`Approving "${m.name}" (compare code ${m.compare})`); send({ t: 'approveAnswer', id: m.id, ok: true }); }
      if (m.t === 'request') {
        let reply = { ok: false, error: 'not in the fake computer' };
        const c = state[m.chat];
        if (m.kind === 'full' && c) { reply = { ok: true, data: { type: 'update', full: true, meta: c.meta, order: c.items.map((x) => x.id), items: c.items } }; }
        if (m.kind === 'post' && c) { console.log('Phone posted', JSON.stringify(m.msg)); act(m.chat, m.msg || {}); reply = { ok: true, data: {} }; }
        if (m.kind === 'upload') { console.log(`Phone sent a file: ${m.name} (${Math.round(String(m.data || '').length * 0.75 / 1024)} KB)`); reply = { ok: true, data: { insert: `@.faustian/dropped/${m.name} ` } }; }
        if (m.kind === 'accounts') { reply = { ok: true, data: demo ? demo.accounts() : accounts() }; }
        if (m.kind === 'folders') { reply = { ok: true, data: folders(m.path) }; }
        if (m.kind === 'start') {
          const account = (demo ? demo.accounts() : accounts()).find((a) => a.id === m.account);
          const id = `c${chats.length + 1}`;
          const name = path.basename(String(m.folder || 'shop'));
          state[id] = { meta: baseMeta('Yeni Osman', account ? account.tool : 'claude', account ? account.label : 'Work', account ? account.color : '#d97757', 'idle'), items: [] };
          chats.push({ id, title: name });
          console.log(`Phone started an agent in ${m.folder}`);
          send({ t: 'chats', list: chats.map(summary) });
          reply = { ok: true, data: { chat: id } };
        }
        // A phone started a work item (remote/projects.js): its chat opens here, bound to the item.
        if (m.kind === 'itemChat' && m.start) {
          const st = m.start;
          const account = accounts().find((a) => a.id === st.account);
          const id = `c${chats.length + 1}`;
          state[id] = { meta: baseMeta('Yeni Osman', account ? account.tool : 'claude', account ? account.label : 'Work', account ? account.color : '#d97757', 'running'), items: [{ id: 'p1', kind: 'user', text: String(st.label || ''), label: null, time: Date.now() }] };
          chats.push({ id, title: String(st.label || '') });
          send({ t: 'chats', list: chats.map(summary) });
          op('item.bind', { project: st.project, item: st.item, sessionId: `s-${id}`, nickname: 'Yeni Osman', account: st.account, role: st.role || 'worker', tool: account ? account.tool : 'claude' });
          console.log(`Phone started work item ${st.label}`);
          reply = { ok: true, data: { chat: id } };
        }
        if (m.kind === 'itemDeliver') { console.log('Phone action sent to an item\'s chat:', m.deliver && m.deliver.kind); reply = { ok: true, data: {} }; }
        if (m.kind === 'previews' && c) { reply = { ok: true, data: { chat: { id: m.chat, title: c.meta.nickname, color: c.meta.account.color, cwd: '/Users/me/shop' }, files: FILES.map((f) => ({ path: f.path, name: path.basename(f.path), ext: path.extname(f.path), where: '~/shop' + path.dirname(f.path).slice('/Users/me/shop'.length), kind: f.data.kind, source: f.source })) } }; }
        if (m.kind === 'file' && c) {
          const asked = path.resolve('/Users/me/shop', String(m.path || ''));
          const f = FILES.find((x) => x.path === asked);
          console.log(`Phone opened ${asked}`);
          reply = f ? { ok: true, data: { name: path.basename(f.path), size: 1, mtime: Date.now(), ...f.data, path: f.path, real: f.path } } : { ok: false, error: 'outside', code: 'outside' };
        }
        send({ t: 'reply', id: m.id, ...reply });
      }
    }
  });
  s.on('connect', () => {
    send({ t: 'hello', role: 'window', label: 'shop' });
    send({ t: 'config', config: { methods: lan || lanPortArg ? ['lan'] : [], lanPort: lanPortArg, expiresAt: Date.now() + 12 * 3600000 } });
    // The demo's runs: one asks permission for a command, one works for a long while.
    if (demo && fresh) { setTimeout(() => { for (const job of demo.START) { send({ t: 'jobs', id: `demo-${job}`, op: 'jobs.run', args: { job } }); } }, 1000); }
    send({ t: 'chats', list: chats.map(summary) });
    if (demoProjects && fresh) { seedProjects(op, home, () => send({ t: 'chats', list: chats.map(summary) })).catch((err) => console.log('Demo projects failed:', err.message)); }
    if (demoProjects && !fresh) { seedAgents(); send({ t: 'chats', list: chats.map(summary) }); }
    if (stateDir && fresh) { fs.writeFileSync(seededMark, new Date().toISOString() + '\n'); }
    setTimeout(() => send({ t: 'pairStart' }), lan ? 1500 : 300);
    // A new pairing code every 2 minutes, as the editor's QR code would be opened again.
    setInterval(() => send({ t: 'pairStart' }), 110000);
  });
}

/** The demo projects' agents: chats of this fake window (their session ids are `s-<chat id>`). */
function seedAgents() {
  const agent = (id, nickname, tool, label, color, st, title, items = []) => {
    state[id] = { meta: baseMeta(nickname, tool, label, color, st), items };
    chats.push({ id, title });
  };
  agent('c11', 'Lucky Jack', 'codex', 'Home', '#7ea7ff', 'idle', 'Makbuz PDF');
  agent('c12', 'Kara Murat', 'claude', 'Work', '#d97757', 'running', 'Rapor filtreleri');
  agent('c13', 'Gözcü Nazlı', 'gemini', 'Work', '#4f8ef7', 'idle', 'İnceleme: Makbuz PDF');
  agent('c14', 'Kalfa Nuri', 'claude', 'Work', '#d97757', 'idle', 'Planla: Bağlantı iyileştirmesi', [
    { id: 'k1', kind: 'user', text: 'Bağlantı iyileştirmesini planla. Tailscale öncelikli, bugünkü sürüme girsin.', label: null, time: Date.now() - 600000 },
    { id: 'k2', kind: 'agent', text: 'Ağacı kurdum: 3 başlık, 6 öğe. Algılama ve Tailscale **birlikte**, kuyruk onlardan **sonra**.' },
  ]);
}

/**
 * Four demo projects, made with the hub's own operations as a window makes them: one under way with
 * a review waiting (in a git repository, so its diff is real), one nearly done, one a planner's
 * draft waiting for approval, and one finished. Their agents are chats of this fake window.
 */
async function seedProjects(op, home, chatsChanged) {
  const must = async (name, args) => { const r = await op(name, args); if (!r.ok) { throw new Error(`${name}: ${r.error}`); } return r.data; };
  const gitEnv = { ...process.env, GIT_AUTHOR_NAME: 'Demo', GIT_AUTHOR_EMAIL: 'demo@example.invalid', GIT_COMMITTER_NAME: 'Demo', GIT_COMMITTER_EMAIL: 'demo@example.invalid' };
  const git = (cwd, ...args) => require('child_process').execFileSync('git', args, { cwd, stdio: 'pipe', env: gitEnv });
  const folder = (name, repo) => {
    const dir = path.join(home, name);
    fs.mkdirSync(dir, { recursive: true });
    if (repo) {
      git(dir, 'init', '-q', '-b', 'main');
      fs.mkdirSync(path.join(dir, 'src'), { recursive: true });
      fs.writeFileSync(path.join(dir, 'src', 'Makbuz.php'), MAKBUZ_BEFORE);
      git(dir, 'add', '.');
      git(dir, 'commit', '-q', '-m', 'Makbuz taslağı');
    }
    return dir;
  };
  seedAgents();
  chatsChanged();
  const bind = (project, item, chat, nickname, account, role, tool) => must('item.bind', { project, item, sessionId: `s-${chat}`, nickname, account, role, tool });
  const ids = (made) => { const out = {}; const walk = (list) => { for (const x of list) { out[x.number] = x.id; walk(x.children || []); } }; walk(made.items); return out; };
  const status = (project, item, to, extra = {}) => must('item.setStatus', { project, item, status: to, ...extra });

  // 1. Saha satış v2: steps one after another; the second's three parts together.
  const saha = await must('project.create', { folder: folder('makierp', true), title: 'Saha satış v2', personal: true });
  const s1 = ids(await must('items.create', { project: saha.id, items: [
    { title: 'Altyapı', children: [{ title: 'Veri modeli' }, { title: 'Yetkiler' }, { title: 'Senkron kuyruğu' }, { title: 'Hata kaydı' }] },
    { title: 'Özellikler', after: ['Altyapı'], children: [
      { title: 'Planlı rotalar', children: [{ title: 'Rota listesi' }, { title: 'Harita' }, { title: 'Ziyaret sırası' }, { title: 'Ziyaret notu' }, { title: 'Rota önbelleği' }, { title: 'Çevrimdışı rota' }] },
      { title: 'Saha tahsilatı', children: [{ title: 'Tahsilat formu' }, { title: 'Kur farkı' },
        { title: 'Tahsilat makbuzu PDF', criteria: ['Tahsilat kaydedilince PDF oluşur, e-postayla gider', 'Nakit, çek, kart ayrı satır; toplam yazıyla', 'Telefonda 3 sn\'den kısa açılır', 'Dövizde kur ve TL karşılığı'] },
        { title: 'Gün sonu kapanışı' }, { title: 'Tahsilat iptali' }, { title: 'Tahsilat raporu' }] },
      { title: 'Raporlar', children: [{ title: 'Günlük satış' }, { title: 'Rapor filtreleri' }, { title: 'Bölge özeti' }, { title: 'Dışa aktarım' }, { title: 'Grafikler' }] },
    ] },
    { title: 'Yayın', after: ['Özellikler'], children: [{ title: 'Mağaza sürümü' }, { title: 'Duyuru' }] },
  ] }));
  for (const n of ['1.1', '1.2', '1.3', '1.4', '1']) { await status(saha.id, s1[n], 'accepted'); }
  // Sırayla under 2.1, 2.2 and 3: each waits for the one before it, as the desktop sets it.
  for (const parent of ['2.1', '2.2', '3']) {
    const kids = Object.keys(s1).filter((k) => k.startsWith(`${parent}.`) && k.split('.').length === parent.split('.').length + 1).sort((a, b) => Number(a.split('.').pop()) - Number(b.split('.').pop()));
    for (let i = 1; i < kids.length; i++) { await must('item.edit', { project: saha.id, item: s1[kids[i]], blockedBy: [s1[kids[i - 1]]] }); }
  }
  for (const n of ['2.1.1', '2.1.2', '2.1.3', '2.2.1', '2.2.2']) { await status(saha.id, s1[n], 'accepted'); }
  await status(saha.id, s1['2.1.4'], 'toReview');
  await status(saha.id, s1['2.3.1'], 'running');
  await bind(saha.id, s1['2.3.1'], 'c2', 'Uzun Hasan', 'acc-home', 'worker', 'codex');
  await must('item.ask', { project: saha.id, item: s1['2.3.1'], question: 'Günlük satış raporu hangi saatte kesilsin?' });
  await status(saha.id, s1['2.3.2'], 'running');
  await bind(saha.id, s1['2.3.2'], 'c12', 'Kara Murat', 'acc-work', 'worker', 'claude');
  // Deli Recep's chat waits for a permission answer; 2.2.3 is in review, with a real branch.
  await status(saha.id, s1['2.3.3'], 'running');
  await bind(saha.id, s1['2.3.3'], 'c1', 'Deli Recep', 'acc-work', 'worker', 'claude');
  const started = await must('item.start', { project: saha.id, item: s1['2.2.3'], account: 'acc-home' }).catch(() => null);
  await bind(saha.id, s1['2.2.3'], 'c11', 'Lucky Jack', 'acc-home', 'worker', 'codex');
  if (started && started.cwd) {
    fs.writeFileSync(path.join(started.cwd, 'src', 'Makbuz.php'), MAKBUZ_AFTER);
    git(started.cwd, 'commit', '-q', '-am', 'Makbuz: ödeme türleri ayrı, toplam yazıyla');
  }
  await status(saha.id, s1['2.2.3'], 'done', { summary: 'Makbuz PDF oluşuyor ve e-postayla gidiyor.', criteria: [{ met: true, evidence: 'MakbuzOlusturTest 6/6' }, { met: true, evidence: '3 görüntü' }, { met: true, evidence: 'telefonda 1,8 sn' }, { met: false, evidence: 'para birimi yalnız toplamda' }] });
  await status(saha.id, s1['2.2.3'], 'toReview');
  await bind(saha.id, s1['2.2.3'], 'c13', 'Gözcü Nazlı', 'acc-gem', 'reviewer', 'gemini');
  await op('review.submit', { project: saha.id, item: s1['2.2.3'], verdict: 'reopen', comment: 'JPY için kuruş 0 hane olmalı.', findings: [{ severity: 'medium', file: 'src/Makbuz.php', line: 14, text: 'Dövizli satırda TL karşılığı yok.' }], criteria: [{ met: true }, { met: true }, { met: true }, { met: false, evidence: 'para birimi yalnız toplamda' }] });

  // 2. Faustian yeni kabuk: together, nearly done.
  const kabuk = await must('project.create', { folder: folder('faustian'), title: 'Faustian yeni kabuk', personal: true });
  const k = ids(await must('items.create', { project: kabuk.id, items: [{ title: 'Üst çubuk' }, { title: 'Pano' }, { title: 'Ajanlar' }, { title: 'Projeler' }, { title: 'Kod' }, { title: 'Komut çubuğu' }] }));
  for (const n of ['1', '2', '3', '4', '5']) { await status(kabuk.id, k[n], 'accepted'); }
  await status(kabuk.id, k['6'], 'toReview');

  // 3. Bağlantı iyileştirmesi: only the planner's draft, waiting for approval.
  const bag = await must('project.create', { folder: folder('baglanti'), title: 'Bağlantı iyileştirmesi', personal: true });
  await bind(bag.id, bag.rootId, 'c14', 'Kalfa Nuri', 'acc-work', 'planner', 'claude');
  const draft = [
    { title: 'Algıla ve bağlan', children: [{ title: 'Adres değişince yeniden bağlan' }, { title: 'Tailscale ad ve keşif' }, { title: 'Yolları birlikte dene' }] },
    { title: 'Kesintide kaybolmasın', after: ['Algıla ve bağlan'], criteria: ['Mesajlar 24 saat bekler', 'İzin yanıtı 2 dakika bekler'] },
    { title: 'Telefon da', after: ['Kesintide kaybolmasın'] },
  ];
  // The version before the last turn, so the draft shows what changed.
  await must('plan.saveVersion', { project: bag.id, item: bag.rootId, items: [
    { key: 'a', title: 'Algıla ve bağlan', criteria: [], after: [], children: [] },
    { key: 'b', title: 'Kesintide kaybolmasın', criteria: [], after: ['Algıla ve bağlan'], children: [] },
  ] });
  await must('items.create', { project: bag.id, draft: true, items: draft });

  // 4. Vade merdiveni: finished.
  const vade = await must('project.create', { folder: folder('vade'), title: 'Vade merdiveni', personal: true });
  const v = ids(await must('items.create', { project: vade.id, items: [{ title: 'Vade tablosu' }, { title: 'Hatırlatma' }] }));
  for (const n of ['1', '2']) { await status(vade.id, v[n], 'accepted'); }
  await status(vade.id, vade.rootId, 'accepted');
  console.log('Demo projects are ready: Saha satış v2, Faustian yeni kabuk, Bağlantı iyileştirmesi, Vade merdiveni.');
}

const MAKBUZ_BEFORE = `<?php
// The receipt of a collection, as a PDF.
class Makbuz
{
    public function satirlar(Tahsilat $t): array
    {
        $tablo = new Tablo();
        foreach ($t->satirlar as $s) {
            $tablo->satir([
                $s->odemeTuru->etiket(),
                tutar($s->tutar),
            ]);
        }
        return $tablo->toplamlar();
    }
}
`;
const MAKBUZ_AFTER = `<?php
// The receipt of a collection, as a PDF.
class Makbuz
{
    public function satirlar(Tahsilat $t): array
    {
        $tablo = new Tablo();
        foreach ($t->satirlar as $s) {
            $tablo->satir([
                $s->odemeTuru->etiket(),
                $s->belgeNo ?? '-',
                tutar($s->tutar, $s->birim),
                $s->birim->kod(),
            ]);
        }
        return $tablo->toplamlar(
            grupla: true,
            yaziyla: true,
        );
    }
}
`;

/** The folders a new agent can start in: two projects, and a small tree under a made-up home. */
function folders(at) {
  const HOME = '/Users/me';
  const tree = { [HOME]: ['Documents', 'shop', 'site'], [`${HOME}/Documents`]: ['notes'], [`${HOME}/Documents/notes`]: [], [`${HOME}/shop`]: ['src', 'test'], [`${HOME}/shop/src`]: [], [`${HOME}/shop/test`]: [], [`${HOME}/site`]: [] };
  const dir = typeof at === 'string' && tree[at] ? at : HOME;
  return {
    path: dir,
    display: '~' + dir.slice(HOME.length),
    parent: dir === HOME ? '/Users' : path.dirname(dir),
    folders: tree[dir].map((name) => ({ name, path: `${dir}/${name}` })),
    projects: at ? [] : [{ name: 'shop', path: `${HOME}/shop`, display: '~/shop' }, { name: 'site', path: `${HOME}/site`, display: '~/site' }],
  };
}

/** The files of a chat's previews, one of each kind the app draws, and one it is refused. */
const FILES = [
  { path: '/Users/me/shop/README.md', source: 'chat', data: { kind: 'markdown', text: '# Shop\n\nA small shop, with a **dark mode**.\n\n- `npm start` runs it\n- `npm test` checks it\n\n```js\nconsole.log(\'hello\');\n```\n' } },
  { path: '/Users/me/shop/src/theme.ts', source: 'chat', data: { kind: 'text', text: Array.from({ length: 80 }, (_, i) => (i === 0 ? '// The colours of the shop, light and dark.' : `export const colour${i} = '#${String(i * 4173).padStart(6, '0').slice(0, 6)}';`)).join('\n') } },
  { path: '/Users/me/shop/prices.csv', source: 'recent', data: { kind: 'table', table: { sheets: [{ name: 'Data', total: 3, rows: [['Item', 'Price', 'Stock'], ['Lamp', '240', '12'], ['Chair', '1150', '4']] }] } } },
  // A 2 by 2 picture, so the fake computer needs no file on disk.
  { path: '/Users/me/shop/logo.png', source: 'recent', data: { kind: 'image', mime: 'image/png', data: 'iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAFElEQVR4nGP8z8Dwn4GBgYGJAQoAHgQCAb8N5pEAAAAASUVORK5CYII=' } },
  { path: '/Users/me/shop/report.pdf', source: 'recent', data: { kind: 'pdf', mime: 'application/pdf', data: 'JVBERi0xLjQK' } },
];

/** Two accounts with limits, as the editor's accounts panel reads them (usage.js shownStatus). */
function accounts() {
  const h = 3600000;
  const gemini = demoProjects ? [{ id: 'acc-gem', tool: 'gemini', toolName: 'Gemini CLI', label: 'Work', color: '#4f8ef7', signedIn: true, plan: '', note: '', updatedAt: Date.now(), usage: [{ name: 'winWeek', percent: 22, resetsAt: Date.now() + 50 * h }] }] : [];
  return [...gemini,
    { id: 'acc-work', tool: 'claude', toolName: 'Claude Code', label: 'Work', color: '#d97757', signedIn: true, plan: 'Max', note: '', updatedAt: Date.now(),
      usage: [{ name: 'win5h', percent: 64, resetsAt: Date.now() + 2.5 * h }, { name: 'winWeek', percent: 31, resetsAt: Date.now() + 80 * h }, { name: 'winWeek', group: 'Fable', percent: 86, resetsAt: Date.now() + 80 * h }] },
    { id: 'acc-home', tool: 'codex', toolName: 'Codex', label: 'Home', color: '#7ea7ff', signedIn: true, plan: 'Plus', note: 'usageLimited', updatedAt: Date.now() - 10 * 60000,
      usage: [{ name: 'win5h', percent: 12, resetsAt: Date.now() + 4 * h }, { name: 'winWeek', percent: 47, resetsAt: Date.now() + 30 * h }] },
  ];
}

main();
