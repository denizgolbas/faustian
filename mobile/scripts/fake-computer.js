// A computer for trying the app without the editor: a real hub (extension/remote/hub.js) in a
// scratch home, with one window that speaks the window protocol by hand, a few chats, and
// automatic approval of pairing. Prints a pairing link and the matching faustian:// link that
// opens the app's pair screen in a simulator:
//   node scripts/fake-computer.js            (loopback: simulators on this Mac)
//   node scripts/fake-computer.js --lan      (also on the local network, for a phone)
// Press Ctrl-C to stop; the scratch home is removed.
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');
const platform = require('../../extension/platform');

const lan = process.argv.includes('--lan');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const items = [
  { id: 'i1', kind: 'user', text: 'Add a dark mode toggle to the settings page.' },
  { id: 'i2', kind: 'agent', text: 'I will add a toggle to `Settings.tsx` and keep the choice in local storage.' },
  { id: 'i3', kind: 'tool', title: 'Edit src/Settings.tsx', status: 'completed' },
];
const chats = [
  { id: 'c1', nickname: 'Deli Recep', tool: 'claude', toolName: 'Claude Code', accountLabel: 'Work', color: '#d97757', cwd: '/Users/me/shop', project: 'shop', title: 'Dark mode', state: 'permission', autoApprove: false, options: [] },
  { id: 'c2', nickname: 'Uzun Hasan', tool: 'codex', toolName: 'Codex', accountLabel: 'Home', color: '#10a37f', cwd: '/Users/me/shop', project: 'shop', title: 'Tests', state: 'running', autoApprove: false, options: [] },
  { id: 'c3', nickname: 'Varyemez Temel', tool: 'gemini', toolName: 'Gemini CLI', accountLabel: 'Work', color: '#4f8ef7', cwd: '/Users/me/shop', project: 'shop', title: 'Release notes', state: 'idle', autoApprove: false, options: [] },
];

async function main() {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-fake-computer-'));
  const sock = platform.hubSocket(home);
  const env = { ...process.env, HOME: home, USERPROFILE: home, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '86400000' };
  const hub = spawn(process.execPath, [path.join(__dirname, '..', '..', 'extension', 'remote', 'hub.js')], { env, stdio: 'inherit' });
  const stop = () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(home, { recursive: true, force: true }); } catch { /* busy */ } process.exit(0); };
  process.on('SIGINT', stop);
  process.on('SIGTERM', stop);
  for (let i = 0; i < 50 && !platform.hubUp(sock); i++) { await sleep(100); }

  const s = net.connect(sock);
  const send = (m) => s.write(JSON.stringify(m) + '\n');
  let buf = '';
  s.on('data', (d) => {
    buf += d;
    let at;
    while ((at = buf.indexOf('\n')) >= 0) {
      const m = JSON.parse(buf.slice(0, at));
      buf = buf.slice(at + 1);
      if (m.t === 'pairing') {
        console.log(`\nPairing link:\n  ${m.link}\nIn a simulator:\n  xcrun simctl openurl booted 'faustian:///pair?link=${encodeURIComponent(m.link)}'\n`);
      }
      if (m.t === 'approve') { console.log(`Approving "${m.name}" (compare code ${m.compare})`); send({ t: 'approveAnswer', id: m.id, ok: true }); }
      if (m.t === 'request') {
        let reply = { ok: false, error: 'not in the fake computer' };
        if (m.kind === 'full') { reply = { ok: true, data: { type: 'update', full: true, meta: { nickname: (chats.find((c) => c.id === m.chat) || {}).nickname, state: 'idle' }, order: items.map((x) => x.id), items } }; }
        if (m.kind === 'post') { console.log('Phone posted', JSON.stringify(m.msg)); reply = { ok: true, data: {} }; }
        if (m.kind === 'accounts') { reply = { ok: true, data: accounts() }; }
        send({ t: 'reply', id: m.id, ...reply });
      }
    }
  });
  s.on('connect', () => {
    send({ t: 'hello', role: 'window', label: 'shop' });
    send({ t: 'config', config: { methods: lan ? ['lan'] : [], lanPort: 0, expiresAt: Date.now() + 12 * 3600000 } });
    send({ t: 'chats', list: chats });
    setTimeout(() => send({ t: 'pairStart' }), lan ? 1500 : 300);
    // A new pairing code every 2 minutes, as the editor's QR code would be opened again.
    setInterval(() => send({ t: 'pairStart' }), 110000);
  });
}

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
