// Opening a chat from a phone: a real hub (scratch home), a fake window with one long chat, and a
// phone that speaks the page's protocol with the page's own crypto. A whole chat is megabytes of
// text and a tunnel carries a few hundred kilobytes a second, so a page that says it can (`z`,
// `tail` in `auth`) gets long messages compressed and the chat's end before the rest; a page that
// says neither (an older one, the app) gets the chat as before.
// Run: node test/phone-open.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const zlib = require('zlib');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-phoneopen-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const platform = require('../platform');
const C = require('../media/remote/crypto.js');
const SOCK = platform.hubSocket(HOME);
const PORT = 46000 + (process.pid % 900);
let base = '';

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A long chat as a window's `full` answer gives it: 300 items of ordinary text. */
const ITEMS = Array.from({ length: 300 }, (_, i) => ({ id: `i${i}`, kind: i % 3 ? 'tool' : 'agent', text: `Step ${i}: read the file and compared it with the one before. `.repeat(12), output: i % 3 ? `line ${i}\n`.repeat(60) : '' }));
const FULL = { type: 'update', full: true, meta: { nickname: 'Deli Recep', state: 'idle' }, order: ITEMS.map((x) => x.id), items: ITEMS };
const SHORT = { type: 'update', full: true, meta: { nickname: 'Kısa', state: 'idle' }, order: ['a', 'b'], items: [{ id: 'a', kind: 'user', text: 'Hi' }, { id: 'b', kind: 'agent', text: 'Hello' }] };

/** A window on the hub's socket with two chats, which answers `full` for them. */
function fakeWindow() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, link: null, id: '' };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'status') { w.status = m; }
        if (m.t === 'pairing') { w.link = m.link; }
        if (m.t === 'approve') { w.send({ t: 'approveAnswer', id: m.id, ok: true }); }
        if (m.t === 'request') { w.send({ t: 'reply', id: m.id, ...(m.kind === 'full' ? { ok: true, data: m.chat === 'long' ? FULL : SHORT } : { ok: false, error: 'no' }) }); }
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

/**
 * Connects as a paired phone that says `auth`, follows `chat`, and gives the `update` messages that
 * came for it until the reply: each as the hub sent it (`raw`, with `z` when it was compressed and
 * the frame's size) and as the page would read it (`msg`).
 */
async function follow(phone, auth, chat) {
  const ws = await open();
  const n = C.random(16);
  ws.send(JSON.stringify({ t: 'hello', v: 1, device: phone.device, n: C.b64(n) }));
  const f = await ws.next();
  if (!f || f.t !== 'hello') { throw new Error(`hello failed: ${JSON.stringify(f)}`); }
  const channel = C.channel(C.sessionKeys(C.x25519(phone.priv, phone.hubPub), n, C.unb64(f.n)));
  ws.send(JSON.stringify(channel.wrap({ t: 'auth', ...auth })));
  ws.send(JSON.stringify(channel.wrap({ t: 'follow', chat, id: 1 })));
  const updates = [];
  let reply = null;
  while (!reply) {
    const frame = await ws.next();
    if (!frame) { break; }
    const outer = channel.unwrap(frame);
    if (!outer) { break; }
    const m = outer.t === 'z' ? JSON.parse(zlib.inflateSync(Buffer.from(outer.d, 'base64')).toString('utf8')) : outer;
    if (m.t === 'update') { updates.push({ packed: outer.t === 'z', bytes: frame.bytes, msg: m.msg }); }
    if (m.t === 'reply' && m.id === 1) { reply = m; }
  }
  ws.close();
  return { updates, reply };
}

async function main() {
  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '60000' }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing its log */ } });
  for (let i = 0; i < 50 && !platform.hubUp(SOCK); i++) { await sleep(100); }

  const w = await fakeWindow();
  w.send({ t: 'chats', list: [{ id: 'long', nickname: 'Deli Recep', state: 'idle' }, { id: 'short', nickname: 'Kısa', state: 'idle' }] });
  w.send({ t: 'config', config: { methods: ['lan'], lanPort: PORT, pageUrl: '', expiresAt: Date.now() + 3600e3 } });
  for (let i = 0; i < 100 && !(w.status && w.status.addresses && w.status.addresses.length); i++) { await sleep(100); }
  w.send({ t: 'pairStart' });
  for (let i = 0; i < 50 && !w.link; i++) { await sleep(100); }
  check('the hub gives a pairing link', !!w.link, JSON.stringify(w.status));
  const phone = await pair(w.link);
  const long = `${w.id}:long`;
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

  // A page that says nothing (an older page, the app): the whole chat in one message, as it was.
  const plain = await follow(phone, {}, long);
  check('a phone that says nothing gets the whole chat in one plain message', plain.reply && plain.reply.ok && plain.updates.length === 1 && !plain.updates[0].packed && same(plain.updates[0].msg, { ...FULL, ui: 1 }), JSON.stringify(plain.updates.map((u) => [u.packed, u.bytes])));

  // A page that unpacks: the same chat, several times smaller on the wire.
  const packed = await follow(phone, { z: true }, long);
  check('a phone that unpacks gets it compressed, and it reads the same', packed.updates.length === 1 && packed.updates[0].packed && same(packed.updates[0].msg, { ...FULL, ui: 1 }));
  check('...several times smaller', packed.updates.length === 1 && packed.updates[0].bytes * 4 < plain.updates[0].bytes, [packed.updates[0] && packed.updates[0].bytes, plain.updates[0].bytes].join(' against '));
  check('`z` must be true, not anything said', (await follow(phone, { z: 'yes' }, long)).updates.every((u) => !u.packed));

  // A page that takes the end first: the last 60 items as the whole chat, then the 240 before them.
  const tailed = await follow(phone, { z: true, tail: true }, long);
  const [end, rest] = tailed.updates;
  check('a phone that takes the end first gets two messages', tailed.reply && tailed.reply.ok && tailed.updates.length === 2, tailed.updates.length);
  check('first the chat\'s last 60 items, as a whole chat', !!end && end.msg.full === true && end.msg.items.length === 60 && same(end.msg.order, FULL.order.slice(240)) && same(end.msg.items, ITEMS.slice(240)) && same(end.msg.meta, FULL.meta));
  check('then the 240 before them, as a round of changes that says how many go above', !!rest && rest.msg.full === false && rest.msg.earlier === 240 && same(rest.msg.order, FULL.order) && same(rest.msg.items, ITEMS.slice(0, 240)));
  check('the first message is a small part of the whole', !!end && end.bytes * 3 < packed.updates[0].bytes, [end && end.bytes, packed.updates[0].bytes].join(' against '));
  const noZ = await follow(phone, { tail: true }, long);
  check('the end first works without compression too', noZ.updates.length === 2 && noZ.updates.every((u) => !u.packed) && noZ.updates[1].msg.earlier === 240);

  // A short chat is neither split nor, being small, compressed.
  const short = await follow(phone, { z: true, tail: true }, `${w.id}:short`);
  check('every update says the version of its item kinds', [plain, packed, short].every((p) => p.updates.every((u) => u.msg.ui === 1)) && !!end && end.msg.ui === 1 && !!rest && rest.msg.ui === 1);
  check('a short chat comes whole, in one plain message', short.updates.length === 1 && !short.updates[0].packed && same(short.updates[0].msg, { ...SHORT, ui: 1 }));

  const logText = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  const opened = logText.split('\n').filter((l) => / phone chat opened /.test(l)).map((l) => JSON.parse(l.slice(l.indexOf('{'))));
  check('the hub logs each opening: items, bytes, how long the window took', opened.length >= 6 && opened.every((o) => Number.isInteger(o.items) && o.bytes > 0 && Number.isInteger(o.windowMs)) && opened.some((o) => o.first > 0 && o.packed), JSON.stringify(opened.slice(-2)));
  check('...and nothing of the chat itself', !/read the file and compared/.test(logText));

  console.log(`\nopening a chat from a phone: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
