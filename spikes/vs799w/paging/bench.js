#!/usr/bin/env node
// HUB-04: opening a long chat from a phone, on a copy of the v2 hub.
//
// A copy of v2's extension (read only from <v2>) goes to a scratch folder; its remote/hub.js gets
// one new phone request, `subscribe` (v3's chat.subscribe: the last items in light form, served
// from the transcript store in store.js). A fake window holds the chat and answers the hub as v2's
// remote/client.js does (full, tail, earlier). A phone made here pairs with the hub and speaks the
// phone page's protocol with the page's own pure-JavaScript crypto (media/remote/crypto.js). Its
// connection goes through a shaper that adds latency and caps bandwidth (LAN and tunnel).
//
// Ways to open the chat, each measured from the phone's request to the first message it can draw
// (decrypted, inflated and parsed here):
//   v2-whole  auth {z}            follow: the whole chat in one message (the old page and app)
//   v2-tail   auth {z, tail}      follow: the last 60 items whole, then the rest
//   v2-page   auth {z, page}      follow: the last 80 items whole (v2 main since 7f3b2f1)
//   v3        auth {z}            subscribe: the last 50 items light (this prototype)
// The hub's own time (and, for v3, its CPU) comes from its log.
//
//   node bench.js --chat <items.json> [--v2 <extension dir>] [--runs 5] [--profiles none,lan,tunnel] [--out file.json]
//
// Nothing here opens a window: the hub is a Node process with a scratch HOME.
'use strict';
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const zlib = require('zlib');
const { spawn } = require('child_process');

const arg = (name, dflt) => { const i = process.argv.indexOf(`--${name}`); return i > 0 ? process.argv[i + 1] : dflt; };
const V2 = path.resolve(arg('v2', path.join(os.homedir(), 'Projects/faustian/extension')));
const CHAT = arg('chat');
const RUNS = Number(arg('runs', 5));
const PROFILES = arg('profiles', 'none,lan,tunnel').split(',');
const MODES = arg('modes', 'v3,v2-page,v2-tail,v2-whole').split(',');
const OUT = arg('out');
if (!CHAT) { console.error('usage: bench.js --chat <items.json> …'); process.exit(2); }

/**
 * Link profiles: one-way delay and bandwidth from the computer to the phone (and back).
 * lan: home Wi-Fi. tunnel: the Cloudflare quick tunnel v2 uses away from home ("a tunnel carries
 * a few hundred kilobytes a second", v2 test/phone-open.test.js); RTT of a phone on 4G to a
 * Cloudflare edge and back to the computer.
 */
const LINKS = {
  none: { delayMs: 0, bytesPerSec: Infinity },
  lan: { delayMs: 3, bytesPerSec: 50e6 / 8 },
  tunnel: { delayMs: 60, bytesPerSec: 300e3 },
};

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const median = (a) => { const s = [...a].sort((x, y) => x - y); return s.length ? s[Math.floor((s.length - 1) / 2)] : null; };
const max = (a) => (a.length ? Math.max(...a) : null);

// ---------------------------------------------------------------- the v2 hub copy
const ROOT = fs.mkdtempSync(path.join(os.tmpdir(), 'vs799w-hub-'));
const HOME = path.join(ROOT, 'home');
const EXT = path.join(ROOT, 'extension');
fs.mkdirSync(HOME, { recursive: true });
fs.cpSync(V2, EXT, { recursive: true, filter: (p) => !/[\\/](node_modules|test|\.vscode-test)$/.test(p) });
fs.cpSync(path.join(__dirname, 'store.js'), path.join(EXT, 'remote', 'v3store.js'));
fs.mkdirSync(path.join(EXT, 'schema', 'gen'), { recursive: true });
fs.cpSync(path.join(__dirname, '..', '..', '..', 'schema', 'gen', 'proto.js'), path.join(EXT, 'schema', 'gen', 'proto.js'));
// store.js finds the generated validators three folders up: ../../../schema/gen from remote/.
fs.writeFileSync(path.join(EXT, 'remote', 'v3store.js'), fs.readFileSync(path.join(EXT, 'remote', 'v3store.js'), 'utf8').replace("path.join(__dirname, '..', '..', '..', 'schema', 'gen', 'proto.js')", "path.join(__dirname, '..', 'schema', 'gen', 'proto.js')"));

const PATCHES = [
  // The store's module, beside the hub's own.
  ["const pages = require('./pages');", "const pages = require('./pages');\nconst V3 = require('./v3store'); // vs799w prototype\nconst V3_STORES = new Map();"],
  // Reading a chat is not counted against the phone's 30 requests in 10 s.
  ["m.t !== 'earlier' && !reading", "m.t !== 'earlier' && m.t !== 'subscribe' && !reading"],
  // The new request, beside `earlier`.
  ["    case 'earlier': {", `    // vs799w prototype: v3 chat.subscribe over the phone's channel, served from the transcript store.
    case 'subscribe': {
      const t0 = process.hrtime.bigint();
      const w = windowOf(m.chat);
      if (!w || !w.win) { reply({ ok: false, error: 'no such chat' }); return; }
      let st = V3_STORES.get(m.chat);
      let fillMs = 0;
      if (!st) {
        // In v3 the hub holds the chat; this copy fills its store from the window once.
        const full = await ask(w.win, { kind: 'full', chat: w.chat });
        if (!full.ok) { reply({ ok: false, error: full.error }); return; }
        st = new V3.Transcript(m.chat, full.data);
        V3_STORES.set(m.chat, st);
        fillMs = Number(process.hrtime.bigint() - t0) / 1e6;
      }
      const t1 = process.hrtime.bigint();
      const c1 = process.cpuUsage();
      const page = st.subscribe({ ...(Number.isInteger(m.tail) ? { tail: m.tail } : {}), ...(m.form ? { form: m.form } : {}) });
      const built = process.hrtime.bigint();
      const bytes = await reply({ ok: true, data: page });
      const c2 = process.cpuUsage(c1);
      log('v3 subscribe', { items: page.total, sent: page.items.length, bytes, cold: fillMs > 0, fillMs, buildMs: Number(built - t1) / 1e6, serveMs: Number(process.hrtime.bigint() - t1) / 1e6, serveCpuMs: (c2.user + c2.system) / 1000 });
      return;
    }
    case 'earlier': {`],
];
let hubText = fs.readFileSync(path.join(EXT, 'remote', 'hub.js'), 'utf8');
for (const [from, to] of PATCHES) {
  if (!hubText.includes(from)) { throw new Error(`v2 hub.js changed: cannot find ${JSON.stringify(from.slice(0, 60))}`); }
  hubText = hubText.replace(from, to);
}
fs.writeFileSync(path.join(EXT, 'remote', 'hub.js'), hubText);

process.env.HOME = HOME;
process.env.USERPROFILE = HOME;
const platform = require(path.join(EXT, 'platform'));
const pages = require(path.join(EXT, 'remote', 'pages'));
const C = require(path.join(EXT, 'media', 'remote', 'crypto.js'));
const SOCK = platform.hubSocket(HOME);
const PORT = 46000 + (process.pid % 900);

// ---------------------------------------------------------------- the chat and the fake window
const SNAP = JSON.parse(fs.readFileSync(CHAT, 'utf8'));
const FULL = { type: 'update', full: true, meta: SNAP.meta, order: SNAP.items.map((i) => i.id), items: SNAP.items };

function fakeWindow() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, link: null, id: '' };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at));
        buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'status') { w.status = m; }
        if (m.t === 'pairing') { w.link = m.link; }
        if (m.t === 'approve') { w.send({ t: 'approveAnswer', id: m.id, ok: true }); }
        if (m.t === 'request') {
          // As remote/client.js answer(): full, tail and earlier from session.snapshot(true).
          let a = { ok: false, error: 'no' };
          if (m.kind === 'full') { a = { ok: true, data: FULL }; }
          if (m.kind === 'tail') { a = { ok: true, data: pages.tailOf(FULL, m.n) }; }
          if (m.kind === 'earlier') { const p = pages.pageBefore(SNAP.items, m.before, m.n); a = p ? { ok: true, data: p } : { ok: false, error: 'gone' }; }
          w.send({ t: 'reply', id: m.id, ...a });
        }
      }
    });
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    s.on('connect', () => w.send({ t: 'hello', role: 'window', label: 'Bench' }));
  });
}

// ---------------------------------------------------------------- the shaped link
/** A TCP proxy to `target` that delays and paces both directions as `link` says. */
function shaper(target, link) {
  return new Promise((resolve) => {
    const server = net.createServer((client) => {
      const up = net.connect(target.port, target.host);
      // One queue per direction, sent in order by one timer: chunks never pass each other.
      const pace = (from, to) => {
        let free = 0;
        const queue = [];
        let timer = null;
        let closed = false;
        const pump = () => {
          timer = null;
          const now = performance.now();
          while (queue.length && queue[0].at <= now + 0.25) { const c = queue.shift(); if (!to.destroyed) { to.write(c.chunk); } }
          if (queue.length) { timer = setTimeout(pump, Math.max(0, queue[0].at - performance.now())); } else if (closed) { to.destroy(); }
        };
        from.on('data', (chunk) => {
          const now = performance.now();
          const start = Math.max(now, free);
          free = start + (link.bytesPerSec === Infinity ? 0 : (chunk.length / link.bytesPerSec) * 1000);
          queue.push({ at: free + link.delayMs, chunk });
          if (!timer) { pump(); }
        });
        from.on('close', () => { closed = true; if (!timer && !queue.length) { to.destroy(); } });
        from.on('error', () => {});
      };
      pace(client, up);
      pace(up, client);
    });
    server.listen(0, '127.0.0.1', () => resolve({ server, port: server.address().port }));
  });
}

// ---------------------------------------------------------------- the phone
function openWs(url) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    const got = [];
    const waiting = [];
    ws.addEventListener('message', (e) => {
      const f = { text: e.data, at: performance.now() };
      if (waiting.length) { waiting.shift()(f); } else { got.push(f); }
    });
    ws.next = (timeout = 180000) => new Promise((done) => {
      if (got.length) { done(got.shift()); return; }
      const take = (f) => { clearTimeout(timer); done(f); };
      const timer = setTimeout(() => { waiting.splice(waiting.indexOf(take), 1); done(null); }, timeout);
      waiting.push(take);
    });
    ws.addEventListener('open', () => resolve(ws), { once: true });
    ws.addEventListener('error', () => reject(new Error('the hub did not take the connection')), { once: true });
  });
}

let base = '';
async function pair(link) {
  const hash = new URLSearchParams(link.split('#')[1]);
  base = hash.get('a').split(',')[0].replace(/\/$/, '');
  const k = await (await fetch(base + '/k')).json();
  const hubPub = C.unb64(k.pub);
  const me = C.keyPair();
  const n = C.random(16);
  const shared = C.x25519(me.priv, hubPub);
  const box = C.seal(C.hkdf(shared, n, C.INFO_PAIR, 32), new Uint8Array(12), C.encode(JSON.stringify({ code: hash.get('c'), name: 'Bench phone' })));
  const ws = await openWs(base.replace(/^http/, 'ws') + '/ws');
  ws.send(JSON.stringify({ t: 'pair', v: 1, pub: C.b64(me.pub), n: C.b64(n), box: C.b64(box) }));
  let f = JSON.parse((await ws.next()).text);
  if (f.t === 'pairWait') { f = JSON.parse((await ws.next()).text); }
  if (f.t !== 'hello') { throw new Error(`pairing failed: ${JSON.stringify(f)}`); }
  ws.close();
  return { device: f.device, priv: me.priv, hubPub };
}

/**
 * One opening. Gives the phone's times: connect (hello and auth), first (request → the first
 * message with items, decoded), all (→ the reply), and the bytes of the first message on the wire.
 */
async function openChat(phone, port, mode, chat) {
  const t0 = performance.now();
  const ws = await openWs(`ws://127.0.0.1:${port}/ws`);
  const n = C.random(16);
  ws.send(JSON.stringify({ t: 'hello', v: 1, device: phone.device, n: C.b64(n) }));
  const hello = JSON.parse((await ws.next()).text);
  if (hello.t !== 'hello') { throw new Error(`hello failed: ${JSON.stringify(hello)}`); }
  const channel = C.channel(C.sessionKeys(C.x25519(phone.priv, phone.hubPub), n, C.unb64(hello.n)));
  const auth = mode === 'v2-tail' ? { z: true, tail: true } : mode === 'v2-page' ? { z: true, page: true } : { z: true };
  ws.send(JSON.stringify(channel.wrap({ t: 'auth', ...auth })));
  const tReq = performance.now();
  ws.send(JSON.stringify(channel.wrap(mode === 'v3' ? { t: 'subscribe', chat, tail: 50, id: 1 } : { t: 'follow', chat, id: 1 })));
  let first = null;
  let decodeMs = 0;
  let bytes = 0;
  let items = 0;
  let done = null;
  while (!done) {
    const f = await ws.next();
    if (!f) { throw new Error(`${mode}: no answer`); }
    const d0 = performance.now();
    const outer = channel.unwrap(JSON.parse(f.text));
    if (!outer) { throw new Error('could not decrypt'); }
    const m = outer.t === 'z' ? JSON.parse(zlib.inflateSync(Buffer.from(outer.d, 'base64')).toString('utf8')) : outer;
    const d1 = performance.now();
    const drawable = (m.t === 'update' && m.msg && Array.isArray(m.msg.items) && m.msg.items.length) || (m.t === 'reply' && m.id === 1 && m.data && Array.isArray(m.data.items));
    if (drawable && !first) {
      first = d1 - tReq;
      decodeMs = d1 - d0;
      bytes = f.text.length;
      items = m.t === 'reply' ? m.data.items.length : m.msg.items.length;
    }
    if (m.t === 'reply' && m.id === 1) { done = d1 - tReq; if (!m.ok) { throw new Error(`${mode}: ${m.error}`); } }
  }
  ws.close();
  return { connectMs: tReq - t0, firstMs: first, allMs: done, decodeMs, firstBytes: bytes, firstItems: items };
}

function hubLog() {
  try { return fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8'); } catch { return ''; }
}
const logLines = (word) => hubLog().split('\n').filter((l) => l.includes(` ${word} `)).map((l) => JSON.parse(l.slice(l.indexOf('{'))));

async function main() {
  const hub = spawn(process.execPath, [path.join(EXT, 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '600000' }, stdio: ['ignore', 'ignore', 'inherit'] });
  const cleanup = () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(ROOT, { recursive: true, force: true }); } catch { /* still writing */ } };
  process.on('exit', cleanup);
  for (let i = 0; i < 50 && !platform.hubUp(SOCK); i++) { await sleep(100); }
  const w = await fakeWindow();
  w.send({ t: 'chats', list: [{ id: 'long', nickname: 'Bench', state: 'idle' }] });
  w.send({ t: 'config', config: { methods: ['lan'], lanPort: PORT, pageUrl: '', expiresAt: Date.now() + 3600e3 } });
  for (let i = 0; i < 100 && !(w.status && w.status.addresses && w.status.addresses.length); i++) { await sleep(100); }
  w.send({ t: 'pairStart' });
  for (let i = 0; i < 50 && !w.link; i++) { await sleep(100); }
  if (!w.link) { throw new Error('no pairing link'); }
  const phone = await pair(w.link);
  const chat = `${w.id}:long`;
  const target = { host: new URL(base).hostname, port: Number(new URL(base).port) };

  const results = { chat: { items: SNAP.items.length, bytes: JSON.stringify(SNAP.items).length }, v2: path.basename(path.dirname(V2)), node: process.version, cpus: os.cpus().length, cpu: os.cpus()[0].model, loadavg: os.loadavg(), runs: [], hub: {} };
  // The first v3 opening fills the store from the window (cold); the rest are served from it.
  const cold = await openChat(phone, (await shaper(target, LINKS.none)).port, 'v3', chat);
  results.cold = { ...cold, hub: logLines('v3 subscribe')[0] };
  console.log(`v3 cold (store filled from the window): phone first ${cold.firstMs.toFixed(0)} ms; hub ${JSON.stringify(results.cold.hub)}`);
  for (const profile of PROFILES) {
    const { server, port } = await shaper(target, LINKS[profile]);
    for (const mode of MODES) {
      // The whole chat through a tunnel takes about a minute: two runs are enough to show it.
      const runs = mode === 'v2-whole' && profile === 'tunnel' ? Math.min(RUNS, 2) : RUNS;
      for (let r = 0; r < runs; r++) {
        const before = { v3: logLines('v3 subscribe').length, v2: logLines('phone chat opened').length };
        const x = await openChat(phone, port, mode, chat);
        await sleep(50);
        const h = mode === 'v3' ? logLines('v3 subscribe')[before.v3] : logLines('phone chat opened')[before.v2];
        results.runs.push({ profile, mode, run: r, ...x, hub: h || null });
        console.log(`${profile.padEnd(6)} ${mode.padEnd(8)} first ${x.firstMs.toFixed(0).padStart(6)} ms  all ${x.allMs.toFixed(0).padStart(6)} ms  ${(x.firstBytes / 1024).toFixed(0).padStart(6)} KB (${x.firstItems} items)  decode ${x.decodeMs.toFixed(0)} ms  hub ${h ? (mode === 'v3' ? `serve ${h.serveMs.toFixed(1)} ms cpu ${h.serveCpuMs.toFixed(1)} ms` : `window ${h.windowMs} ms first ${h.firstMs || '-'} ms`) : '?'}`);
      }
    }
    server.close();
  }
  // Summary: medians and worst per profile and mode.
  const summary = {};
  for (const profile of PROFILES) {
    for (const mode of MODES) {
      const rs = results.runs.filter((x) => x.profile === profile && x.mode === mode);
      if (!rs.length) { continue; }
      summary[`${profile} ${mode}`] = {
        runs: rs.length,
        firstMs: [median(rs.map((x) => x.firstMs)), max(rs.map((x) => x.firstMs))].map((v) => Math.round(v)),
        allMs: [median(rs.map((x) => x.allMs)), max(rs.map((x) => x.allMs))].map((v) => Math.round(v)),
        firstKB: Math.round(median(rs.map((x) => x.firstBytes)) / 102.4) / 10,
        firstItems: rs[0].firstItems,
        decodeMs: Math.round(median(rs.map((x) => x.decodeMs)) * 10) / 10,
        hub: mode === 'v3'
          ? { serveMs: [median(rs.map((x) => x.hub.serveMs)), max(rs.map((x) => x.hub.serveMs))].map((v) => Math.round(v * 10) / 10), cpuMs: [median(rs.map((x) => x.hub.serveCpuMs)), max(rs.map((x) => x.hub.serveCpuMs))].map((v) => Math.round(v * 10) / 10), bytes: rs[0].hub.bytes }
          : { windowMs: [median(rs.map((x) => x.hub.windowMs)), max(rs.map((x) => x.hub.windowMs))], bytes: rs[0].hub.bytes },
      };
    }
  }
  results.summary = summary;
  results.loadavgAfter = os.loadavg();
  console.log(JSON.stringify(summary, null, 1));
  if (OUT) { fs.writeFileSync(OUT, JSON.stringify(results, null, 1) + '\n'); }
  w.s.destroy();
  process.exit(0);
}

main().catch((e) => { console.error('FAIL', e); process.exit(1); });
