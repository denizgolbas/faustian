// A pretend Faustian window with three demo chats, joined to the real hub (extension/remote/hub.js)
// in a scratch HOME. The phone and terminal captures talk to that hub exactly as they would to a
// real one, but every name, folder and message here is made up.
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const EXT = path.resolve(__dirname, '..', '..', '..', '..', 'extension');
const { AgentSession } = require(path.join(EXT, 'session.js'));
const { transcript } = require(path.join(EXT, 'link', 'transcript.js'));
const i18n = require(path.join(EXT, 'i18n.js'));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A fresh scratch HOME under the system's temp folder, with the demo projects in it. */
function scratchHome(name) {
  const home = path.join(os.tmpdir(), 'faustian-demo', name);
  fs.rmSync(home, { recursive: true, force: true });
  for (const p of ['shop', 'blog']) { fs.mkdirSync(path.join(home, 'Projects', p), { recursive: true }); }
  return home;
}

/** The demo chats, in English or Turkish. */
function demoChats(home, lang) {
  const tr = lang === 'tr';
  const shop = path.join(home, 'Projects', 'shop');
  const blog = path.join(home, 'Projects', 'blog');
  const accounts = {
    work: { id: 'a1', tool: 'claude', toolName: 'Claude Code', label: tr ? 'İş' : 'Work', color: '#d97757' },
    personal: { id: 'a2', tool: 'codex', toolName: 'Codex', label: tr ? 'Kişisel' : 'Personal', color: '#7ea7ff' },
    zen: { id: 'a3', tool: 'opencode', toolName: 'OpenCode', label: 'Zen', color: '#4cc38a' },
  };
  const mk = (account, nickname, state, cwd) => { const s = new AgentSession({ account, nickname, cwd, command: {} }); s.state = state; return s; };
  const tool = (o) => ({ kind: 'tool', diffs: [], locations: [], output: '', input: '', note: '', status: 'completed', ...o });

  const recep = mk(accounts.work, 'Deli Recep', 'running', shop);
  recep.options = [
    { id: 'mode', name: 'Mode', category: 'mode', current: 'default', currentName: 'Default', choices: [{ value: 'default', name: 'Default' }, { value: 'plan', name: 'Plan' }] },
    { id: 'model', name: 'Model', category: 'model', current: 'opus', currentName: 'Opus', choices: [{ value: 'opus', name: 'Opus' }] },
  ];
  recep.append({ kind: 'user', text: tr ? 'Giriş sayfasındaki "şifremi unuttum" bağlantısı çalışmıyor, düzeltir misin?' : 'The "forgot password" link on the sign-in page does nothing. Can you fix it?' });
  recep.append(tool({ toolId: 't1', title: 'Read src/auth/SignIn.tsx', toolKind: 'read', locations: [{ path: path.join(shop, 'src/auth/SignIn.tsx'), line: 42 }] }));
  recep.append(tool({ toolId: 't2', title: 'Edit src/auth/SignIn.tsx', toolKind: 'edit', diffs: [{ path: path.join(shop, 'src/auth/SignIn.tsx'), oldText: '<a href="#">Forgot password?</a>', newText: '<Link to="/reset-password">Forgot password?</Link>' }] }));
  recep.append({ kind: 'agent', text: tr ? 'Bağlantı `href="#"` ile kalmış, yönlendirme yoktu. Şimdi `/reset-password` sayfasına gidiyor:\n\n```tsx\n<Link to="/reset-password">Forgot password?</Link>\n```\n\nTestleri çalıştırıyorum.' : 'The link was left as `href="#"`, with no route. It now goes to `/reset-password`:\n\n```tsx\n<Link to="/reset-password">Forgot password?</Link>\n```\n\nRunning the tests now.' });
  recep.append({ kind: 'plan', entries: [{ text: tr ? 'Bağlantıyı bul' : 'Find the link', done: true }, { text: tr ? 'Yönlendirmeyi ekle' : 'Add the route', done: true }, { text: tr ? 'Testleri çalıştır' : 'Run the tests', done: false }] });
  recep.append(tool({ toolId: 't3', title: 'npm test -- auth', toolKind: 'execute', status: 'in_progress', output: 'PASS src/auth/SignIn.test.tsx\n  ✓ renders the form (41 ms)\n  ✓ links to reset (12 ms)' }));

  const temel = mk(accounts.personal, 'Varyemez Temel', 'permission', shop);
  temel.append({ kind: 'user', text: tr ? 'Bağımlılıkları güncelle ve build al.' : 'Update the dependencies and build.' });
  temel.append({ kind: 'agent', text: tr ? 'Önce kilit dosyasını yenilemem gerekiyor.' : 'I need to refresh the lock file first.' });
  temel.append({ kind: 'permission', title: 'npm install', detail: 'npm install --save-exact', options: [{ id: 'o1', kind: 'allow_once', label: tr ? 'Bir kez izin ver' : 'Allow once' }, { id: 'o2', kind: 'allow_always', label: tr ? 'Her zaman izin ver' : 'Always allow' }, { id: 'o3', kind: 'reject_once', label: tr ? 'Reddet' : 'Reject' }], decision: null });

  const nazli = mk(accounts.zen, 'Hayalci Nazlı', 'idle', blog);
  nazli.append({ kind: 'user', text: tr ? 'README\'ye kurulum adımlarını ekle.' : 'Add the install steps to the README.' });
  nazli.append({ kind: 'agent', text: tr ? 'Ekledim: Homebrew, doğrudan indirme ve Linux için üç bölüm.' : 'Done: three sections, for Homebrew, the direct download and Linux.' });

  for (const s of [recep, temel, nazli]) { s.dirty.clear(); }
  return { accounts, sessions: [recep, temel, nazli], ago: { [recep.id]: 20e3, [temel.id]: 5e3, [nazli.id]: 40 * 60e3 }, folders: { shop, blog } };
}

/**
 * Starts the hub in `home` (with preload.js, so it shows the demo computer name and address) and
 * joins it as a window with the demo chats. Returns { send, sessions, pairing(), approvals(), stop() }.
 */
async function startDemo({ home, lang = 'en', lanPort = 47481 }) {
  i18n.setLanguage(lang);
  const sockPath = path.join(home, '.faustian', 'remote', 'hub.sock');
  const hub = spawn(process.execPath, ['--require', path.join(__dirname, '..', 'preload.js'), path.join(EXT, 'remote', 'hub.js')], {
    env: { ...process.env, HOME: home, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_DEMO_LAN: '1' },
    stdio: 'ignore',
  });
  let sock = null;
  for (let i = 0; i < 80 && !sock; i++) {
    await sleep(100);
    sock = await new Promise((r) => { const s = net.connect(sockPath); s.once('connect', () => r(s)); s.once('error', () => r(null)); });
  }
  if (!sock) { hub.kill(); throw new Error('the demo hub did not start'); }

  const demo = demoChats(home, lang);
  const sessions = new Map(demo.sessions.map((s) => [s.id, s]));
  const state = { pairLink: null, approve: null, following: new Set() };
  const send = (m) => sock.write(`${JSON.stringify(m)}\n`);
  const listChats = () => send({
    t: 'chats',
    list: [...sessions.values()].map((s) => ({ id: s.id, nickname: s.nickname, tool: s.account.tool, toolName: s.account.toolName, accountLabel: s.account.label, color: s.account.color, cwd: s.cwd, project: path.basename(s.cwd), title: '', state: s.state, autoApprove: false, options: s.options || [], lastActivity: Date.now() - (demo.ago[s.id] || 0) })),
  });
  let buf = '';
  sock.on('data', (d) => {
    buf += d;
    let at;
    while ((at = buf.indexOf('\n')) >= 0) {
      const m = JSON.parse(buf.slice(0, at));
      buf = buf.slice(at + 1);
      if (m.t === 'pairing') { state.pairLink = m.link; }
      if (m.t === 'approve') { state.approve = m; }
      if (m.t === 'follow' && m.on && sessions.get(m.chat)) { state.following.add(m.chat); }
      if (m.t === 'request') {
        const s = sessions.get(m.chat);
        let reply = { ok: false, error: 'not in the demo' };
        if (m.kind === 'full' && s) { reply = { ok: true, data: { type: 'update', full: true, ...s.snapshot(true) } }; }
        if (m.kind === 'transcript' && s) { reply = { ok: true, data: transcript(s, m) }; }
        if (m.kind === 'post') { reply = { ok: true }; }
        // The terminal's answers and messages (faustian allow, faustian send): the demo agent goes on.
        if (m.kind === 'decide' && s) {
          const card = s.items.find((i) => i.id === m.item && i.kind === 'permission');
          const option = card && card.options.find((o) => o.id === m.option);
          if (card && option) {
            card.decision = option.kind;
            reply = { ok: true, data: { chat: s.nickname, decision: option.kind, kind: option.kind } };
            setTimeout(() => api.append(s, { kind: 'tool', toolId: 'd1', title: 'npm install --save-exact', toolKind: 'execute', status: 'completed', diffs: [], locations: [], input: '', note: '', output: 'added 3 packages, changed 12 packages in 4s' }, 'running'), 300);
          }
        }
        if (m.kind === 'message' && s) {
          reply = { ok: true, data: { status: 'sent', state: 'running' } };
          const answer = (DEMO_REPLIES[lang] || DEMO_REPLIES.en)[s.nickname] || 'Done.';
          setTimeout(() => api.append(s, { kind: 'user', text: m.text }, 'running'), 200);
          setTimeout(() => {
            api.append(s, { kind: 'agent', text: answer }, 'idle');
            // As a window does when the turn a message started ends (mcp-server/window.js).
            if (m.messageId) { send({ t: 'done', messageId: m.messageId, reply: answer, state: 'idle' }); }
          }, 900);
        }
        if (m.kind === 'accounts') { reply = { ok: true, data: Object.values(demo.accounts).map((a) => ({ id: a.id, tool: a.tool, toolName: a.toolName, label: a.label })) }; }
        if (m.kind === 'projects') { reply = { ok: true, data: Object.values(demo.folders).map((f) => ({ name: path.basename(f), path: f })) }; }
        if (m.kind === 'folders') {
          reply = { ok: true, data: { path: m.path || home, display: '~', parent: null, folders: [{ name: 'Projects', path: path.join(home, 'Projects') }, { name: 'Desktop', path: path.join(home, 'Desktop') }], projects: m.path ? [] : Object.values(demo.folders).map((f) => ({ name: path.basename(f), path: f, display: `~/Projects/${path.basename(f)}` })) } };
        }
        send({ t: 'reply', id: m.id, ...reply });
      }
    }
  });
  send({ t: 'hello', role: 'window', label: 'MacBook Pro', strings: { lang, ...i18n.all() } });
  send({ t: 'config', config: { methods: ['lan'], lanPort, pageUrl: '', expiresAt: Date.now() + 3600e3 } });
  listChats();
  await sleep(1200);
  const api = {
    send,
    sessions: demo.sessions,
    async pairing() {
      send({ t: 'pairStart' });
      for (let i = 0; i < 80 && !state.pairLink; i++) { await sleep(100); }
      return state.pairLink;
    },
    async approveNext() {
      for (let i = 0; i < 100 && !state.approve; i++) { await sleep(100); }
      if (state.approve) { send({ t: 'approveAnswer', id: state.approve.id, ok: true }); }
      return !!state.approve;
    },
    /** Adds an item to a chat and sends the change to whoever follows it, as a window does. */
    append(session, item, newState) {
      session.append(item);
      if (newState) { session.state = newState; listChats(); }
      const msg = session.snapshot(false);
      session.dirty.clear();
      if (state.following.has(session.id)) { send({ t: 'update', chat: session.id, msg }); }
    },
    stop() { try { sock.destroy(); } catch { /* gone */ } hub.kill('SIGTERM'); },
  };
  return api;
}

/** What a demo agent answers to a message from the terminal. */
const DEMO_REPLIES = {
  en: { 'Hayalci Nazlı': 'Added a FAQ section to the README with five questions, under Install.' },
  tr: { 'Hayalci Nazlı': 'README\'ye Kurulum\'un altına beş soruluk bir SSS bölümü ekledim.' },
};

/** The computer's address on the phone's screens; preload.js gives it to the hub. */
const DEMO_ADDRESS = '192.168.1.20';

module.exports = { scratchHome, demoChats, startDemo, EXT, DEMO_ADDRESS };
