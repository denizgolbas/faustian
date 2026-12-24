// The owner's marks on the phone: a real hub (scratch home), a fake window that answers as the editor
// does, and a phone that speaks the page's protocol with the page's own crypto. The hub says it
// knows `flags`; the phone's list carries each chat's starred and important; the phone's
// `{ t: 'flag' }` reaches the window that holds the chat, with the mark and on or off, and a mark
// that is not one or a chat that is not there is refused before any window is asked.
// Run: node test/phone-flags.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-phoneflags-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const platform = require('../platform');
const C = require('../media/remote/crypto.js');
const SOCK = platform.hubSocket(HOME);
const PORT = 47000 + (process.pid % 900);
let base = '';

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A window on the hub's socket with one chat; it marks the chat as the editor does and says so in its list. */
function fakeWindow() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, link: null, id: '', asked: [], chat: { id: 'c1', nickname: 'Deli Recep', state: 'idle', starred: false, important: false } };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.id = m.window; w.send({ t: 'chats', list: [w.chat] }); resolve(w); }
        if (m.t === 'status') { w.status = m; }
        if (m.t === 'pairing') { w.link = m.link; }
        if (m.t === 'approve') { w.send({ t: 'approveAnswer', id: m.id, ok: true }); }
        if (m.t === 'request' && m.kind === 'flag') {
          w.asked.push(m);
          if (m.chat !== w.chat.id) { w.send({ t: 'reply', id: m.id, ok: false, error: 'This chat is closed.' }); continue; }
          w.chat = { ...w.chat, [m.flag]: m.on };
          w.send({ t: 'reply', id: m.id, ok: true, data: { nickname: w.chat.nickname, starred: w.chat.starred, important: w.chat.important } });
          w.send({ t: 'chats', list: [w.chat] });
        }
      }
    });
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    s.on('connect', () => w.send({ t: 'hello', role: 'window', label: 'Test' }));
  });
}

/** A phone's socket whose frames are kept as they come, so none is missed between two reads. */
function open() {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(base.replace(/^http/, 'ws') + '/ws');
    const got = [];
    const waiting = [];
    ws.addEventListener('message', (e) => { const f = JSON.parse(e.data); f.bytes = e.data.length; if (waiting.length) { waiting.shift()(f); } else { got.push(f); } });
    ws.next = (timeout = 8000) => new Promise((done) => {
      if (got.length) { done(got.shift()); return; }
      const timer = setTimeout(() => { waiting.splice(waiting.indexOf(take), 1); done(null); }, timeout);
      const take = (f) => { clearTimeout(timer); done(f); };
      waiting.push(take);
    });
    ws.addEventListener('open', () => resolve(ws), { once: true });
    ws.addEventListener('error', () => reject(new Error('the hub did not take the connection')), { once: true });
  });
}

/** Pairs as the page does; gives the paired phone. */
async function pair(link) {
  const hash = new URLSearchParams(link.split('#')[1]);
  base = hash.get('a').split(',')[0].replace(/\/$/, '');
  const k = await (await fetch(base + '/k')).json();
  const hubPub = C.unb64(k.pub);
  const me = C.keyPair();
  const n = C.random(16);
  const shared = C.x25519(me.priv, hubPub);
  const box = C.seal(C.hkdf(shared, n, C.INFO_PAIR, 32), new Uint8Array(12), C.encode(JSON.stringify({ code: hash.get('c'), name: 'Test phone' })));
  const ws = await open();
  ws.send(JSON.stringify({ t: 'pair', v: 1, pub: C.b64(me.pub), n: C.b64(n), box: C.b64(box) }));
  let f = await ws.next();
  if (f && f.t === 'pairWait') { f = await ws.next(); }
  if (!f || f.t !== 'hello') { throw new Error(`pairing failed: ${JSON.stringify(f)}`); }
  ws.close();
  return { device: f.device, priv: me.priv, hubPub };
}

/** Connects as a paired phone; gives its socket with `read()` for the next message and `say(m)`. */
async function connect(phone) {
  const ws = await open();
  const n = C.random(16);
  ws.send(JSON.stringify({ t: 'hello', v: 1, device: phone.device, n: C.b64(n) }));
  const f = await ws.next();
  if (!f || f.t !== 'hello') { throw new Error(`hello failed: ${JSON.stringify(f)}`); }
  const channel = C.channel(C.sessionKeys(C.x25519(phone.priv, phone.hubPub), n, C.unb64(f.n)));
  ws.say = (m) => ws.send(JSON.stringify(channel.wrap(m)));
  ws.read = async (timeout = 3000) => { const frame = await ws.next(timeout); return frame ? channel.unwrap(frame) : null; };
  /** The next message of one of these kinds; others (the chat list, usage) are passed over. */
  ws.until = async (kinds, timeout = 3000) => { const end = Date.now() + timeout; for (;;) { const m = await ws.read(Math.max(1, end - Date.now())); if (!m || kinds.includes(m.t)) { return m; } } };
  ws.say({ t: 'auth' });
  const ready = await ws.until(['ready']);
  return { ws, ready };
}

async function main() {
  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '60000' }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing its log */ } });
  for (let i = 0; i < 50 && !platform.hubUp(SOCK); i++) { await sleep(100); }

  const w = await fakeWindow();
  w.send({ t: 'config', config: { methods: ['lan'], lanPort: PORT, pageUrl: '', expiresAt: Date.now() + 3600e3 } });
  for (let i = 0; i < 100 && !(w.status && w.status.addresses && w.status.addresses.length); i++) { await sleep(100); }
  w.send({ t: 'pairStart' });
  for (let i = 0; i < 50 && !w.link; i++) { await sleep(100); }
  const phone = await pair(w.link);
  const a = await connect(phone);
  check('the hub says it knows `flags`', !!a.ready && (a.ready.features || []).includes('flags'), JSON.stringify(a.ready && a.ready.features));

  const key = `${w.id}:c1`;
  /** Asks the hub as the app does (a request with its own id) and gives the answer. */
  let n = 0;
  const request = async (m) => { const id = `r${++n}`; a.ws.say({ ...m, id }); for (;;) { const r = await a.ws.read(4000); if (!r) { return null; } if (r.t === 'reply' && r.id === id) { return r; } } };
  const listed = async () => { const r = await request({ t: 'list' }); return r && r.ok ? r.data.find((c) => c.key === key) : null; };
  const before = await listed();
  check('the phone\'s list carries the chat\'s marks', before && before.starred === false && before.important === false, JSON.stringify(before));

  const star = await request({ t: 'flag', chat: key, flag: 'starred', on: true });
  check('the phone stars a chat: the window that holds it is asked', star && star.ok && star.data.starred === true && w.asked.length === 1 && w.asked[0].chat === 'c1' && w.asked[0].flag === 'starred' && w.asked[0].on === true && w.asked[0].from.kind === 'phone', JSON.stringify([star, w.asked]));
  await sleep(200);
  check('...and the list has it', (await listed()).starred === true);
  const flag = await request({ t: 'flag', chat: key, flag: 'important', on: true });
  check('the phone flags it important', flag && flag.ok && flag.data.important === true && w.asked.length === 2);
  const off = await request({ t: 'flag', chat: key, flag: 'starred', on: 'yes' });
  check('anything but on: true clears the mark', off && off.ok && w.asked[2].on === false && off.data.starred === false, JSON.stringify(w.asked[2]));
  const wrong = await request({ t: 'flag', chat: key, flag: 'pinned', on: true });
  check('a mark that is not one is refused, no window asked', wrong && !wrong.ok && w.asked.length === 3);
  const gone = await request({ t: 'flag', chat: `${w.id}:nope`, flag: 'starred', on: true });
  check('a chat that is not there is refused', gone && !gone.ok && /closed/.test(gone.error));
  a.ws.close();

  const logText = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  check('the hub logs the phone\'s mark as an action', /phone action/.test(logText) && /"kind":"flag"/.test(logText));

  console.log(`\nmarks on the phone: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
