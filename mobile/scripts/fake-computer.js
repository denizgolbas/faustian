// A computer for trying the app without the editor: a real hub (extension/remote/hub.js) in a
// scratch home, with one window that speaks the window protocol by hand, a few chats, and
// automatic approval of pairing. Prints a pairing link and the matching faustian:// link that
// opens the app's pair screen in a simulator:
//   node scripts/fake-computer.js            (loopback: simulators on this Mac)
//   node scripts/fake-computer.js --lan      (also on the local network, for a phone)
//   node scripts/fake-computer.js --link-port 8719   (for scripts/e2e.js)
//   node scripts/fake-computer.js --demo     (also account groups, jobs with runs, a week of spending:
//                                             scripts/demo-data.js; the jobs run with the stub agent)
//   node scripts/fake-computer.js --lan --port 47403   (the hub's port on the network; any free one by default)
// Press Ctrl-C to stop; the scratch home is removed.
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
const demo = process.argv.includes('--demo') ? require('./demo-data') : null;
const hubPort = process.argv.includes('--port') ? Number(process.argv[process.argv.indexOf('--port') + 1]) || 0 : 0;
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
const summary = (c) => {
  const m = state[c.id].meta;
  return { id: c.id, nickname: m.nickname, tool: m.account.tool, toolName: { claude: 'Claude Code', codex: 'Codex', gemini: 'Gemini CLI' }[m.account.tool], accountLabel: m.account.label, color: m.account.color, cwd: '/Users/me/shop', project: 'shop', title: c.title, state: m.state, autoApprove: !!m.autoApprove, options: m.options };
};
let nextId = 100;

async function main() {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-fake-computer-'));
  const sock = platform.hubSocket(home);
  const env = { ...process.env, HOME: home, USERPROFILE: home, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '86400000', ...(demo ? demo.prepare(home) : {}) };
  const hub = spawn(process.execPath, [path.join(__dirname, '..', '..', 'extension', 'remote', 'hub.js')], { env, stdio: 'inherit' });
  const stop = () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(home, { recursive: true, force: true }); } catch { /* busy */ } process.exit(0); };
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
    send({ t: 'config', config: { methods: lan ? ['lan'] : [], lanPort: hubPort, expiresAt: Date.now() + 12 * 3600000 } });
    // The demo's runs: one asks permission for a command, one works for a long while.
    if (demo) { setTimeout(() => { for (const job of demo.START) { send({ t: 'jobs', id: `demo-${job}`, op: 'jobs.run', args: { job } }); } }, 1000); }
    send({ t: 'chats', list: chats.map(summary) });
    setTimeout(() => send({ t: 'pairStart' }), lan ? 1500 : 300);
    // A new pairing code every 2 minutes, as the editor's QR code would be opened again.
    setInterval(() => send({ t: 'pairStart' }), 110000);
  });
}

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
  return [
    { id: 'acc-work', tool: 'claude', toolName: 'Claude Code', label: 'Work', color: '#d97757', signedIn: true, plan: 'Max', note: '', updatedAt: Date.now(),
      usage: [{ name: 'win5h', percent: 64, resetsAt: Date.now() + 2.5 * h }, { name: 'winWeek', percent: 31, resetsAt: Date.now() + 80 * h }, { name: 'winWeek', group: 'Fable', percent: 86, resetsAt: Date.now() + 80 * h }] },
    { id: 'acc-home', tool: 'codex', toolName: 'Codex', label: 'Home', color: '#7ea7ff', signedIn: true, plan: 'Plus', note: 'usageLimited', updatedAt: Date.now() - 10 * 60000,
      usage: [{ name: 'win5h', percent: 12, resetsAt: Date.now() + 4 * h }, { name: 'winWeek', percent: 47, resetsAt: Date.now() + 30 * h }] },
  ];
}

main();
