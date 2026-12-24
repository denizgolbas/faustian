// Opening a long chat from a phone, in pages: a real hub (scratch home), a stub window holding a
// chat of 2,000 items (about 9 MB of text, as the long chats in a real hub's log), and fake phones
// that speak the page's protocol with the page's own crypto. A phone that says `page` gets the
// chat's end at once and asks for earlier items page by page; nothing more comes unasked. A phone
// that does not (an older page or app) gets the chat as before, and a window of an older build
// (no `tail` or `earlier`) is cut by the hub, so the phone sees no difference. The window's side
// (remote/pages.js on a real session) and the page's chat cache (media/remote/chatcache.js) are
// checked here too.
// Run: node test/remote-paging.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const zlib = require('zlib');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-paging-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const platform = require('../platform');
const pages = require('../remote/pages');
const chatCache = require('../media/remote/chatcache.js');
const { AgentSession } = require('../session');
const C = require('../media/remote/crypto.js');
const SOCK = platform.hubSocket(HOME);
const PORT = 48000 + (process.pid % 900);
let base = '';

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const kb = (n) => `${Math.round(n / 1024)} KB`;

/** Words in a fixed random order (the same every run), so the chat compresses about as real text does. */
let seed = 7;
const rnd = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const VOCAB = ['dosyayı', 'okudum', 'öncekiyle', 'karşılaştırdım', 'değişiklik', 'test', 'geçti', 'the', 'check', 'passed', 'after', 'change', 'build', 'src/app.ts', 'line', 'error', 'fixed', 'kontrol', 'ettim', 'function', 'returns', 'value', 'çıktı', 'şimdi', 'ğ', 'ü', 'ı'];
const words = (n) => Array.from({ length: n }, () => (rnd() < 0.15 ? Math.floor(rnd() * 1e8).toString(36) : VOCAB[Math.floor(rnd() * VOCAB.length)])).join(' ');
/** A long working chat: 2,000 items of about 4.5 KB, words and steps with output, as the long chats in a real hub's log. */
const N = 2000;
const ITEMS = Array.from({ length: N }, (_, i) => (i % 4 === 0
  ? { id: `i${i}`, kind: 'agent', text: `Adım ${i}: ${words(600)}` }
  : { id: `i${i}`, kind: 'tool', title: `npm test (${i})`, toolKind: 'execute', status: 'completed', input: 'npm test', output: words(600), locations: [], diffs: [] }));
const META = { nickname: 'Uzun Hasan', state: 'idle', options: [], commands: [], queued: [] };
const FULL = { type: 'update', full: true, meta: META, order: ITEMS.map((x) => x.id), items: ITEMS };
const FULL_BYTES = JSON.stringify(FULL).length;

// ---------------------------------------------------------------- the window's side, on a real session

function windowSide() {
  AgentSession.systemNote = () => '';
  AgentSession.mcpFor = () => [];
  const s = new AgentSession({ account: { id: 'a', tool: 'claude', label: 'Work' }, nickname: 'Uzun Hasan', cwd: HOME, command: { executable: process.execPath, args: [], env: {} } });
  s.items.push(...ITEMS.map((x) => ({ ...x })));
  let started = process.hrtime.bigint();
  const full = JSON.stringify({ type: 'update', full: true, ...s.snapshot(true) });
  const fullMs = Number(process.hrtime.bigint() - started) / 1e6;
  started = process.hrtime.bigint();
  const tail = pages.tailOf(s.snapshot(true), 80);
  const tailText = JSON.stringify(tail);
  const tailMs = Number(process.hrtime.bigint() - started) / 1e6;
  console.log(`window: whole chat ${kb(full.length)} in ${fullMs.toFixed(1)} ms; its end ${kb(tailText.length)} in ${tailMs.toFixed(1)} ms`);
  check('the window answers a chat\'s end in well under 200 ms', tailMs < 200, `${tailMs} ms`);
  check('...with its last 80 items, the whole order and how many it leaves out', tail.items.length === 80 && tail.items[79].id === `i${N - 1}` && tail.order.length === N && tail.before === N - 80 && tail.full === true && same(tail.meta, s.snapshot(true).meta));
  check('...a small part of the whole chat', tailText.length * 20 < full.length, `${tailText.length} against ${full.length}`);

  const page = pages.pageBefore(s.items, tail.items[0].id, 100);
  check('a page: the 100 items just before the one given, oldest first', page.items.length === 100 && page.items[0].id === `i${N - 180}` && page.items[99].id === `i${N - 81}` && page.before === N - 180);
  check('the first page ends at the chat\'s start', same(pages.pageBefore(s.items, 'i30', 100), { items: s.items.slice(0, 30), before: 0 }));
  check('an item the chat no longer has gives no page', pages.pageBefore(s.items, 'nope', 100) === null);
  const small = Array.from({ length: 500 }, (_, i) => ({ id: `s${i}`, kind: 'user', text: 'ok' }));
  check('the count asked is kept between 1 and 200', pages.pageBefore(small, 's499', 5000).items.length === 200 && pages.pageBefore(small, 's499', -3).items.length === pages.PAGE && pages.tailOf({ meta: META, items: small }, 'x').items.length === pages.TAIL);

  // A few huge tool outputs fill a part before the count does, but it always has an item.
  const huge = [{ id: 'h0', kind: 'agent', text: 'hi' }, ...Array.from({ length: 5 }, (_, i) => ({ id: `h${i + 1}`, kind: 'tool', output: 'x'.repeat(300 * 1024) }))];
  const big = pages.tailOf({ meta: META, order: huge.map((x) => x.id), items: huge }, 80);
  check('long items: a part stops at about half a megabyte', big.items.length === 1 && big.before === 5, JSON.stringify([big.items.length, big.before]));
  check('...and a single item longer than that still comes', pages.tailOf({ meta: META, items: [{ id: 'z', kind: 'tool', output: 'y'.repeat(900 * 1024) }] }).items.length === 1);
}

// ---------------------------------------------------------------- the page's cache

function cacheSide() {
  const cache = chatCache.create({ chats: 2, items: 300 });
  const tail = pages.tailOf(FULL, 80);
  cache.take('a', tail);
  let kept = cache.update('a');
  check('cache: a chat\'s end is kept as it came', kept.cached && kept.items.length === 80 && kept.before === N - 80 && kept.order.length === N && same(kept.meta, META));
  cache.take('a', pages.pageBefore(ITEMS, tail.items[0].id, 100));
  cache.take('a', { type: 'update', full: false, meta: { ...META, state: 'running' }, order: [...FULL.order, 'new'], items: [{ id: 'new', kind: 'agent', text: 'more' }, { ...ITEMS[N - 1], status: 'failed' }] });
  kept = cache.update('a');
  check('...pages and rounds of changes go on top of it', kept.items.length === 181 && kept.before === N - 180 && kept.items[180].id === 'new' && kept.items[179].status === 'failed' && kept.meta.state === 'running');
  cache.take('a', pages.tailOf({ ...FULL, order: [...FULL.order, 'new'], items: [...ITEMS, { id: 'new', kind: 'agent', text: 'more' }] }, 80));
  kept = cache.update('a');
  check('...a chat\'s end that comes again keeps the earlier items it had', kept.items.length === 181 && kept.items[0].id === `i${N - 180}`);
  for (let i = 0; i < 3; i++) { cache.take('a', pages.pageBefore(ITEMS, cache.update('a').items[0].id, 100)); }
  kept = cache.update('a');
  check('...and holds only a chat\'s last items', kept.items.length <= 350 && kept.items[kept.items.length - 1].id === 'new', kept.items.length);
  cache.take('a', { type: 'update', full: true, meta: META, order: ['x'], items: [{ id: 'x', kind: 'user', text: 'hi' }] });
  check('...a whole chat replaces it', same(cache.update('a').items.map((x) => x.id), ['x']) && cache.update('a').before === 0);
  cache.take('b', tail);
  cache.take('c', tail);
  check('...and only the chats opened last are kept', !cache.has('a') && cache.has('b') && cache.has('c') && cache.size === 2);
  check('...an unknown chat gives nothing', cache.update('zzz') === null);
}

// ---------------------------------------------------------------- a real hub

/** A window on the hub's socket with one long chat. `pagesToo`: it answers `tail` and `earlier` (else only `full`, as older builds). */
function stubWindow(pagesToo, asked) {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, link: null, id: '' };
    let buf = '';
    const answer = (m) => {
      if (m.chat !== 'long') { return { ok: false, error: 'This chat is closed.' }; }
      if (m.kind === 'full') { return { ok: true, data: FULL }; }
      if (pagesToo && m.kind === 'tail') { return { ok: true, data: pages.tailOf(FULL, m.n) }; }
      if (pagesToo && m.kind === 'earlier') { const page = pages.pageBefore(ITEMS, m.before, m.n); return page ? { ok: true, data: page } : { ok: false, error: 'gone' }; }
      return { ok: false, error: 'unknown request' };
    };
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'status') { w.status = m; }
        if (m.t === 'pairing') { w.link = m.link; }
        if (m.t === 'approve') { w.send({ t: 'approveAnswer', id: m.id, ok: true }); }
        if (m.t === 'request') { asked.push(m.kind); w.send({ t: 'reply', id: m.id, ...answer(m) }); }
      }
    });
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    s.on('connect', () => w.send({ t: 'hello', role: 'window', label: pagesToo ? 'New' : 'Old' }));
  });
}

/** A phone's socket whose frames are kept as they come, each with its size and when it came. */
function open() {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(base.replace(/^http/, 'ws') + '/ws');
    const got = [];
    const waiting = [];
    ws.addEventListener('message', (e) => { const f = JSON.parse(e.data); f.bytes = e.data.length; f.at = performance.now(); if (waiting.length) { waiting.shift()(f); } else { got.push(f); } });
    ws.next = (timeout = 15000) => new Promise((done) => {
      if (got.length) { done(got.shift()); return; }
      const timer = setTimeout(() => { waiting.splice(waiting.indexOf(take), 1); done(null); }, timeout);
      const take = (f) => { clearTimeout(timer); done(f); };
      waiting.push(take);
    });
    ws.addEventListener('open', () => resolve(ws), { once: true });
    ws.addEventListener('error', () => reject(new Error('the hub did not take the connection')), { once: true });
  });
}

async function pair(link) {
  const hash = new URLSearchParams(link.split('#')[1]);
  base = hash.get('a').split(',')[0].replace(/\/$/, '');
  const k = await (await fetch(base + '/k')).json();
  const hubPub = C.unb64(k.pub);
  const me = C.keyPair();
  const n = C.random(16);
  const box = C.seal(C.hkdf(C.x25519(me.priv, hubPub), n, C.INFO_PAIR, 32), new Uint8Array(12), C.encode(JSON.stringify({ code: hash.get('c'), name: 'Test phone' })));
  const ws = await open();
  ws.send(JSON.stringify({ t: 'pair', v: 1, pub: C.b64(me.pub), n: C.b64(n), box: C.b64(box) }));
  let f = await ws.next();
  if (f && f.t === 'pairWait') { f = await ws.next(); }
  if (!f || f.t !== 'hello') { throw new Error(`pairing failed: ${JSON.stringify(f)}`); }
  ws.close();
  return { device: f.device, priv: me.priv, hubPub };
}

/** Connects as the paired phone saying `auth`; gives a way to read its messages as the page does. */
async function connect(phone, auth) {
  const ws = await open();
  const n = C.random(16);
  ws.send(JSON.stringify({ t: 'hello', v: 1, device: phone.device, n: C.b64(n) }));
  const f = await ws.next();
  if (!f || f.t !== 'hello') { throw new Error(`hello failed: ${JSON.stringify(f)}`); }
  const channel = C.channel(C.sessionKeys(C.x25519(phone.priv, phone.hubPub), n, C.unb64(f.n)));
  const p = { ws, features: [] };
  /** The next message, unpacked, with its frame's size and time; null when none comes in time. */
  p.next = async (timeout) => {
    const frame = await ws.next(timeout);
    if (!frame) { return null; }
    const outer = channel.unwrap(frame);
    const m = outer.t === 'z' ? JSON.parse(zlib.inflateSync(Buffer.from(outer.d, 'base64')).toString('utf8')) : outer;
    return { m, bytes: frame.bytes, at: frame.at, packed: outer.t === 'z' };
  };
  p.send = (m) => ws.send(JSON.stringify(channel.wrap(m)));
  p.send({ t: 'auth', ...auth });
  for (;;) { const got = await p.next(); if (!got) { throw new Error('no ready'); } if (got.m.t === 'ready') { p.features = got.m.features || []; } if (got.m.t === 'chats') { break; } }
  let id = 1;
  /**
   * Sends a request and reads until its reply: the `update`s for the chat on the way, when the first
   * of them came and how many bytes had come by then.
   */
  p.ask = async (m) => {
    const ask = { ...m, id: ++id };
    const sent = performance.now();
    p.send(ask);
    const out = { updates: [], reply: null, bytes: 0, firstMs: 0, firstBytes: 0, ms: 0 };
    while (!out.reply) {
      const got = await p.next();
      if (!got) { break; }
      out.bytes += got.bytes;
      if (got.m.t === 'update') {
        if (!out.updates.length) { out.firstMs = got.at - sent; out.firstBytes = out.bytes; }
        out.updates.push({ msg: got.m.msg, bytes: got.bytes, packed: got.packed });
      }
      if (got.m.t === 'reply' && got.m.id === ask.id) { out.reply = got.m; out.ms = got.at - sent; }
    }
    return out;
  };
  return p;
}

async function main() {
  windowSide();
  cacheSide();

  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '60000' }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing its log */ } });
  for (let i = 0; i < 50 && !platform.hubUp(SOCK); i++) { await sleep(100); }

  const askedNew = [];
  const askedOld = [];
  const w = await stubWindow(true, askedNew);
  const old = await stubWindow(false, askedOld);
  w.send({ t: 'chats', list: [{ id: 'long', nickname: 'Uzun Hasan', state: 'idle' }] });
  old.send({ t: 'chats', list: [{ id: 'long', nickname: 'Uzun Hasan', state: 'idle' }] });
  w.send({ t: 'config', config: { methods: ['lan'], lanPort: PORT, pageUrl: '', expiresAt: Date.now() + 3600e3 } });
  for (let i = 0; i < 100 && !(w.status && w.status.addresses && w.status.addresses.length); i++) { await sleep(100); }
  w.send({ t: 'pairStart' });
  for (let i = 0; i < 50 && !w.link; i++) { await sleep(100); }
  check('the hub gives a pairing link', !!w.link, JSON.stringify(w.status));
  const phone = await pair(w.link);
  const long = `${w.id}:long`;

  // Before: a page as it was (compressed, the end first, the rest right after it, unasked).
  const before = await connect(phone, { z: true, tail: true });
  const was = await before.ask({ t: 'follow', chat: long });
  check('an older page still gets the whole chat: its end, then the rest', was.reply && was.reply.ok && was.updates.length === 2 && was.updates[0].msg.items.length === 60 && was.updates[1].msg.earlier === N - 60);
  await sleep(200);
  before.ws.close();

  // After: a page that pages.
  const p = await connect(phone, { z: true, tail: true, page: true });
  check('the hub says it serves pages of earlier items', p.features.includes('earlier'), JSON.stringify(p.features));
  askedNew.length = 0;
  const now = await p.ask({ t: 'follow', chat: long });
  const end = now.updates[0] && now.updates[0].msg;
  check('a paging phone gets one message: the chat\'s end', now.reply && now.reply.ok && now.updates.length === 1, now.updates.length);
  check('...its last 80 items, the whole order, and how many are left out', !!end && end.full === true && end.items.length === 80 && end.items[79].id === `i${N - 1}` && end.order.length === N && end.before === N - 80 && same(end.meta, META) && end.ui === 1);
  check('...the window was asked for the end only, never for the whole chat', same(askedNew, ['tail']), JSON.stringify(askedNew));
  check('...the first item comes within a second', now.firstMs < 1000, `${now.firstMs.toFixed(0)} ms`);
  check('...after a small part of the bytes an older page waits for', now.firstBytes * 10 < was.bytes && now.firstBytes < 200 * 1024, `${now.firstBytes} against ${was.bytes}`);
  // Nothing more comes unasked.
  const extra = await p.next(600);
  check('nothing more comes until the phone asks', extra === null, extra && JSON.stringify(extra.m).slice(0, 120));

  // Scrolling up: page after page, back to the chat's start, each one asked for.
  const have = new Map(end.items.map((x) => [x.id, x]));
  let earliest = end.items[0].id;
  let left = end.before;
  let pagesAsked = 0;
  let pageBytes = 0;
  let slowest = 0;
  let pushed = 0;
  while (left > 0 && pagesAsked < 40) {
    const r = await p.ask({ t: 'earlier', chat: long, before: earliest, n: 100 });
    pagesAsked++;
    pageBytes += r.bytes;
    pushed += r.updates.length;
    slowest = Math.max(slowest, r.ms);
    if (!r.reply || !r.reply.ok) { break; }
    for (const x of r.reply.data.items) { have.set(x.id, x); }
    if (!r.reply.data.items.length) { break; }
    earliest = r.reply.data.items[0].id;
    left = r.reply.data.before;
  }
  check('pages of 100 lead back to the chat\'s start', left === 0 && pagesAsked === Math.ceil((N - 80) / 100), `${pagesAsked} pages, ${left} left`);
  check('...together with the end they are the whole chat, in order, each item once', same([...have.keys()].sort((a, b) => Number(a.slice(1)) - Number(b.slice(1))), FULL.order) && same(FULL.order.map((id) => have.get(id)), ITEMS));
  // The stub window and this phone share one process here, so the margin is wide.
  check('...a page comes quickly', slowest < 3000, `${slowest.toFixed(0)} ms`);
  check('...as a reply, not pushed as updates', pushed === 0);
  console.log(`before: first item after ${was.firstMs.toFixed(0)} ms and ${kb(was.firstBytes)}, ${kb(was.bytes)} pushed in all (whole chat ${kb(FULL_BYTES)} unpacked)`);
  console.log(`after:  first item after ${now.firstMs.toFixed(0)} ms and ${kb(now.firstBytes)}; ${pagesAsked} pages of earlier items, ${kb(pageBytes)}, only when asked (slowest ${slowest.toFixed(0)} ms)`);

  const gone = await p.ask({ t: 'earlier', chat: long, before: 'not-an-item', n: 100 });
  check('a page before an item the chat no longer has: an error, no items', gone.reply && gone.reply.ok === false && gone.reply.error === 'gone');
  const many = [];
  for (let i = 0; i < 40; i++) { many.push(p.ask({ t: 'earlier', chat: long, before: `i${N - 1}`, n: 1 })); }
  check('pages are reading: forty quick ones are not refused as too many requests', (await Promise.all(many)).every((r) => r.reply && r.reply.ok));
  p.ws.close();

  // A window of an older build: the hub asks it for the whole chat and cuts it itself.
  const q = await connect(phone, { z: true, tail: true, page: true });
  const oldKey = `${old.id}:long`;
  askedOld.length = 0;
  const cut = await q.ask({ t: 'follow', chat: oldKey });
  const cutEnd = cut.updates[0] && cut.updates[0].msg;
  check('an older window: the phone still gets the chat\'s end only', cut.reply && cut.reply.ok && cut.updates.length === 1 && cutEnd.items.length === 80 && cutEnd.before === N - 80 && cutEnd.order.length === N);
  check('...the hub asked for `tail`, then the whole chat', same(askedOld, ['tail', 'full']), JSON.stringify(askedOld));
  const oldPage = await q.ask({ t: 'earlier', chat: oldKey, before: cutEnd.items[0].id, n: 100 });
  check('...and pages of it, the same as from a newer window', oldPage.reply && oldPage.reply.ok && same(oldPage.reply.data, pages.pageBefore(ITEMS, cutEnd.items[0].id, 100)));
  q.ws.close();

  // Compressing a whole chat for an older page takes about a second here (several for a longer
  // one): it is done off the hub's thread, which goes on answering another phone meanwhile. What
  // still waits is reading the window's answer, and this process's own stub window writing it
  // (compressing on the hub's thread held the other phone up 1.3 s here).
  const a = await connect(phone, { z: true });
  const b = await connect(phone, {});
  let arrived = false;
  a.ws.addEventListener('message', () => { arrived = true; }, { once: true });
  const sentAt = performance.now();
  a.send({ t: 'follow', chat: long, id: 99 });
  let last = sentAt;
  let stalled = 0;
  let answered = 0;
  for (let id = 1000; !arrived && performance.now() - sentAt < 30000; id++) {
    b.send({ t: 'list', id });
    for (;;) { const got = await b.next(5000); if (!got || (got.m.t === 'reply' && got.m.id === id)) { answered += got ? 1 : 0; break; } }
    const at = performance.now();
    stalled = Math.max(stalled, at - last);
    last = at;
  }
  const aTook = performance.now() - sentAt;
  let aUpdate = null;
  for (;;) { const got = await a.next(); if (!got) { break; } if (got.m.t === 'update') { aUpdate = got; } if (got.m.t === 'reply' && got.m.id === 99) { break; } }
  console.log(`compressing: the whole chat went out after ${aTook.toFixed(0)} ms; meanwhile ${answered} answers to another phone, the longest wait ${stalled.toFixed(0)} ms`);
  check('compressing a whole chat does not hold up the hub', answered >= 3 && stalled < 600, `${answered} answers, longest wait ${stalled.toFixed(0)} ms of ${aTook.toFixed(0)}`);
  check('...and the compressed chat arrives whole', !!aUpdate && aUpdate.packed && aUpdate.m.msg.items.length === N && same(aUpdate.m.msg.items[N - 1], ITEMS[N - 1]));
  a.ws.close();
  b.ws.close();

  // An older page or app that says nothing: the whole chat in one message, as before.
  const plain = await connect(phone, {});
  const whole = await plain.ask({ t: 'follow', chat: long });
  check('a phone that says nothing gets the whole chat in one plain message', whole.reply && whole.reply.ok && whole.updates.length === 1 && !whole.updates[0].packed && whole.updates[0].msg.items.length === N);
  plain.ws.close();

  await sleep(200);
  const logText = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  const opened = logText.split('\n').filter((l) => / phone chat opened /.test(l)).map((l) => JSON.parse(l.slice(l.indexOf('{'))));
  const paged = opened.filter((o) => o.paged);
  check('the hub logs each opening: how long the window took, the bytes, and how long until the first item went', opened.length >= 4 && opened.every((o) => Number.isInteger(o.windowMs) && o.bytes > 0 && o.first > 0 && Number.isInteger(o.firstMs) && Number.isInteger(o.items)), JSON.stringify(opened.slice(-2)));
  check('...a paged opening says how much it sent of how much', paged.length >= 2 && paged.every((o) => o.items === N && o.sent === 80 && o.bytes === o.first), JSON.stringify(paged));
  check('...and its window answered in under 200 ms', paged.length >= 1 && paged[0].windowMs < 200, JSON.stringify(paged[0]));
  check('...pages are logged too', /phone chat page \{/.test(logText));
  check('...and nothing of the chat itself', !/Adım \d|npm test \(/.test(logText));

  console.log(`\nopening a long chat in pages: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
