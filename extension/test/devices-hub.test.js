// The device service inside a real hub (scratch home): a fake window calls it with `dev` messages,
// and a Link client finds the device operations in the table but needs the devices grant, which only
// the user's terminal has. Only reads simulators (the list); boots nothing. Run: node test/devices-hub.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-devhub-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const link = require('../link/client');
const ops = require('../link/ops');
const SOCK = require('../platform').hubSocket(HOME);

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** Waits until `fn` gives something true, looking every 50 ms; false once `ms` have passed. */
const until = async (fn, ms = 10000) => { const end = Date.now() + ms; for (;;) { const v = await fn(); if (v || Date.now() > end) { return v; } await sleep(50); } };

function fakeWindow() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, welcome: null, events: [], replies: new Map(), n: 1 };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.welcome = m; resolve(w); }
        if (m.t === 'devEvent') { w.events.push(m); }
        if (m.t === 'devReply') { const done = w.replies.get(m.id); if (done) { w.replies.delete(m.id); done(m); } }
      }
    });
    s.on('connect', () => s.write(JSON.stringify({ t: 'hello', role: 'window', label: 'Test' }) + '\n'));
    w.call = (op, args = {}, extra = {}) => new Promise((r) => { const id = w.n++; w.replies.set(id, r); s.write(JSON.stringify({ t: 'dev', id, op, args, ...extra }) + '\n'); });
  });
}

async function main() {
  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '1500' }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing its log */ } });
  await until(() => require('../platform').hubUp(SOCK), 20000);
  const w = await fakeWindow();
  check('the hub says it has the device service', (w.welcome.features || []).includes('devices'));
  check('the hub says when its code was written, for a newer build to replace it', w.welcome.built === fs.statSync(path.join(__dirname, '..', 'remote', 'hub.js')).mtimeMs);

  const list = await w.call('devices.list');
  check('a window lists devices through the hub', list.ok && Array.isArray(list.data), JSON.stringify(list).slice(0, 200));
  if (process.platform === 'darwin' && list.ok) {
    check('simulators listed with id, runtime and state', list.data.length > 0 && list.data.every((d) => d.id && d.platform && d.state), String(list.data.length));
    check('nothing is marked as booted by Faustian in a new home', list.data.every((d) => !d.bootedByUs));
  }
  const rts = await w.call('runtimes.list');
  check('runtimes and device types', rts.ok && Array.isArray(rts.data.runtimes) && Array.isArray(rts.data.deviceTypes));

  const proj = path.join(HOME, 'proj');
  fs.mkdirSync(proj, { recursive: true });
  fs.writeFileSync(path.join(proj, 'package.json'), JSON.stringify({ name: 'p', dependencies: { expo: '~58.0.0' } }));
  const configs = await w.call('runs.configs', { folder: proj });
  check('run configurations through the hub', configs.ok && configs.data.length === 2 && configs.data[0].build === 'expo-go', JSON.stringify(configs).slice(0, 200));
  const erase = await w.call('device.erase', { device: 'no such device at all' });
  check('errors come back as errors', !erase.ok && /no device named/.test(erase.error));
  const unknown = await w.call('device.fly');
  check('unknown device operations are refused', !unknown.ok && /unknown device operation/.test(unknown.error));
  const runsList = await w.call('runs.list');
  check('runs and Metro servers listed', runsList.ok && Array.isArray(runsList.data.runs) && Array.isArray(runsList.data.metro));

  // Link: the operations are in the table, and refused without the devices grant.
  const names = ops.OPS.map((o) => o.name);
  check('device operations in Link\'s table', ['devices.list', 'device.boot', 'device.erase', 'run.start', 'app.logs', 'device.screenshot'].every((n) => names.includes(n)));
  check('erase and delete are marked destructive and always confirmed', ['device.erase', 'device.delete'].every((n) => ops.byName[n].destructive && ops.byName[n].confirm === 'always'));
  // By role (remote/agents.js): an agent (a command run in a chat) has no devices grant; the user's
  // terminal (no token, no chat) has it.
  w.s.write(JSON.stringify({ t: 'chats', list: [{ id: 'c1', sessionId: 'S1', nickname: 'Deli Recep', state: 'idle' }] }) + '\n');
  // The hub reads a window's lines in order: the answer to a later call means it has the chat.
  await w.call('runs.list');
  const c = link.connect({ name: 'test', chat: `${w.welcome.window}:c1`, reconnect: false });
  let refused = null;
  try { await c.call('devices.list'); } catch (err) { refused = err; }
  check('an agent without the devices grant is refused', refused && /devices grant/.test(refused.message), refused && refused.message);
  // The shims' call (faustian.devices.inPreview) needs reading only, and names the agent's chat.
  const wish = await c.call('device.surface', { platform: 'ios', device: 'no such device at all', why: 'open' });
  check('an agent\'s command may ask to see a device (it waits for it to run)', wish.waiting === 1 && wish.shown.length === 0, JSON.stringify(wish));
  const running = list.ok ? list.data.filter((d) => d.platform === 'ios' && d.state === 'booted') : [];
  if (running.length) {
    w.events.length = 0;
    await c.call('device.surface', { platform: 'ios', device: running[0].id, why: 'boot' });
    await until(() => w.events.some((e) => e.kind === 'show'), 5000);
    const shown = w.events.find((e) => e.kind === 'show');
    check('the window is told to show it beside the agent\'s own chat', shown && shown.chat === 'c1' && shown.device.id === running[0].id, JSON.stringify(shown));
  }
  c.close();
  const terminal = link.connect({ name: 'test', reconnect: false });
  const me = await terminal.call('whoami');
  check('the user\'s terminal has the devices grant', me.role === 'terminal' && me.grants.includes('devices'), JSON.stringify(me));
  terminal.close();
  w.s.end();
  await sleep(300);
  console.log(`\ndevices hub: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
