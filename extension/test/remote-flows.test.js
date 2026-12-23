// Pairing and access, end to end on the hub (remote/hub.js, remote/peers.js): a real hub in a
// scratch home, a window by hand, and a phone that speaks the page's protocol with its own crypto.
// A phone that leaves while the user is asked is not kept (it could never connect), and the
// windows are told the question is over. Phone access ends when its time does, not up to half a
// minute later. Two computers: the first no ends pairing on both sides at once, closing the
// question on the other screen, and computer access ends when its time does.
// Run: node test/remote-flows.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-flows-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const platform = require('../platform');
const C = require('../media/remote/crypto.js');
const mm = require('./machines-fakes');
const SOCK = platform.hubSocket(HOME);
const PORT = 45000 + (process.pid % 900);
let base = '';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const { check } = mm;

function fakeWindow(autoApprove = true) {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, statuses: [], link: null, id: '', all: [], approves: [], devices: null };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        w.all.push(m);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'status') { w.status = m; w.statuses.push(m); }
        if (m.t === 'pairing') { w.link = m.link; }
        if (m.t === 'devices') { w.devices = m.list; }
        if (m.t === 'approve') { w.approves.push(m); if (w.auto) { w.send({ t: 'approveAnswer', id: m.id, ok: true }); } }
      }
    });
    w.auto = autoApprove;
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    w.list = async () => { w.devices = null; w.send({ t: 'devices' }); for (let i = 0; i < 40 && !w.devices; i++) { await sleep(50); } return w.devices; };
    s.on('connect', () => w.send({ t: 'hello', role: 'window', label: 'Test' }));
  });
}

function open() {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(base.replace(/^http/, 'ws') + '/ws');
    const got = [];
    const waiting = [];
    ws.addEventListener('message', (e) => { const f = JSON.parse(e.data); if (waiting.length) { waiting.shift()(f); } else { got.push(f); } });
    ws.next = (timeout = 8000) => new Promise((done) => {
      if (got.length) { done(got.shift()); return; }
      const timer = setTimeout(() => { waiting.splice(waiting.indexOf(take), 1); done(null); }, timeout);
      const take = (f) => { clearTimeout(timer); done(f); };
      waiting.push(take);
    });
    ws.closed = new Promise((r) => ws.addEventListener('close', (e) => r(e.code)));
    ws.addEventListener('open', () => resolve(ws), { once: true });
    ws.addEventListener('error', () => reject(new Error('no connection')), { once: true });
  });
}

async function pairStart(link, name = 'Test phone') {
  const hash = new URLSearchParams(link.split('#')[1]);
  base = hash.get('a').split(',')[0].replace(/\/$/, '');
  const k = await (await fetch(base + '/k')).json();
  const hubPub = C.unb64(k.pub);
  const me = C.keyPair();
  const n = C.random(16);
  const shared = C.x25519(me.priv, hubPub);
  const box = C.seal(C.hkdf(shared, n, C.INFO_PAIR, 32), new Uint8Array(12), C.encode(JSON.stringify({ code: hash.get('c'), name })));
  const ws = await open();
  ws.send(JSON.stringify({ t: 'pair', v: 1, pub: C.b64(me.pub), n: C.b64(n), box: C.b64(box) }));
  return { ws, me, hubPub };
}
async function pair(link, name) {
  const { ws, me, hubPub } = await pairStart(link, name);
  let f = await ws.next();
  if (f && f.t === 'pairWait') { f = await ws.next(); }
  if (!f || f.t !== 'hello') { throw new Error(`pairing failed: ${JSON.stringify(f)}`); }
  ws.close();
  return { device: f.device, priv: me.priv, hubPub };
}
async function connect(phone) {
  const ws = await open();
  const n = C.random(16);
  ws.send(JSON.stringify({ t: 'hello', v: 1, device: phone.device, n: C.b64(n) }));
  const f = await ws.next();
  if (!f || f.t !== 'hello') { return { ws, error: f }; }
  const channel = C.channel(C.sessionKeys(C.x25519(phone.priv, phone.hubPub), n, C.unb64(f.n)));
  ws.say = (m) => ws.send(JSON.stringify(channel.wrap(m)));
  ws.read = async (timeout = 3000) => { const frame = await ws.next(timeout); return frame ? channel.unwrap(frame) : null; };
  ws.until = async (kinds, timeout = 3000) => { const end = Date.now() + timeout; for (;;) { const m = await ws.read(Math.max(1, end - Date.now())); if (!m || kinds.includes(m.t)) { return m; } } };
  ws.say({ t: 'auth' });
  const ready = await ws.until(['ready']);
  return { ws, ready };
}

async function main() {
  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '60000' }, stdio: 'inherit' });
  const computers = [];
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } for (const x of computers) { x.clean(); } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* still writing */ } });
  for (let i = 0; i < 50 && !platform.hubUp(SOCK); i++) { await sleep(100); }
  const w = await fakeWindow(false);
  w.send({ t: 'config', config: { methods: ['lan'], lanPort: PORT, expiresAt: Date.now() + 3600e3 } });
  for (let i = 0; i < 100 && !(w.status && w.status.addresses && w.status.addresses.length); i++) { await sleep(100); }
  check('phone access is on, Same Wi-Fi up', !!w.status && w.status.on && w.status.addresses.length > 0, JSON.stringify(w.status));

  // The phone leaves while the window asks; the user says yes afterwards.
  w.send({ t: 'pairStart' }); for (let i = 0; i < 50 && !w.link; i++) { await sleep(100); }
  const p = await pairStart(w.link, 'Gone phone');
  check('the phone waits for the user', ((await p.ws.next()) || {}).t === 'pairWait');
  for (let i = 0; i < 40 && !w.approves.length; i++) { await sleep(50); }
  const ask = w.approves[0];
  p.ws.close();
  for (let i = 0; i < 40 && !w.all.some((m) => m.t === 'approveDone'); i++) { await sleep(50); }
  check('the windows are told the question is over when the phone leaves', !!ask && w.all.some((m) => m.t === 'approveDone' && m.id === ask.id), JSON.stringify(w.all.map((m) => m.t)));
  w.send({ t: 'approveAnswer', id: ask.id, ok: true });
  await sleep(300);
  check('a phone that left is not kept, even when the user says yes late', (await w.list()).length === 0, JSON.stringify(w.devices));
  check('...and no one is told it paired', !w.all.some((m) => m.t === 'paired'));

  // A phone that stays and is approved is kept, and the question ends for every window.
  w.auto = true;
  w.link = null; w.send({ t: 'pairStart' }); for (let i = 0; i < 50 && !w.link; i++) { await sleep(100); }
  const phone = await pair(w.link, 'Phone');
  check('an approved phone is kept', (await w.list()).map((d) => d.name).join() === 'Phone' && !!phone.device);

  // Access ends when its time does.
  w.send({ t: 'config', config: { expiresAt: Date.now() + 800, whenExpired: 'all' } });
  await sleep(1400);
  check('phone access ends when its time is over', !!w.status && w.status.on === false, JSON.stringify(w.status));

  // Two computers: the target says no while the caller is still asked.
  const A = await mm.computer('Alpha');
  const B = await mm.computer('Beta');
  computers.push(A, B);
  const wa = await mm.window(A, 'A');
  const wb = await mm.window(B, 'B');
  wb.pairAnswer = false;
  wa.pairAnswer = null;
  const started = Date.now();
  const r = await mm.pair(wa, wb);
  check('the target saying no ends the pairing at once', !!r.added && r.added.ok === false && Date.now() - started < 10000, JSON.stringify(r.added));
  await mm.until(() => wa.events.some((e) => e.event === 'pairDone'), 3000);
  check('...and the question on the caller\'s screen is closed', wa.asked.length === 1 && wa.events.some((e) => e.event === 'pairDone' && e.id === wa.asked[0].id), JSON.stringify(wa.events.map((e) => e.event)));

  // Computer access ends when its time does.
  await wa.machine('access', { on: true, ms: 800 });
  await sleep(1400);
  const listed = await wa.machine('list');
  check('computer access ends when its time is over', listed.ok && listed.data.access.on === false, JSON.stringify(listed.data && listed.data.access));

  const { passed, failed } = mm.counts();
  console.log(`\nremote flows: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
