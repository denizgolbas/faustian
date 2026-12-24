#!/usr/bin/env node
// The store's own costs, in this process (no hub, no network): what chat.subscribe, chat.page and
// chat.body cost and send for a long chat, and what a streaming answer sends per subscriber
// (H-B4) against v2's whole-item rounds.
//
//   node micro.js --chat <items.json> [--n 200] [--out file.json]
'use strict';
const fs = require('fs');
const os = require('os');
const zlib = require('zlib');
const { Transcript } = require('./store');
const proto = require('../../../schema/gen/proto.js');

const arg = (name, dflt) => { const i = process.argv.indexOf(`--${name}`); return i > 0 ? process.argv[i + 1] : dflt; };
const snap = JSON.parse(fs.readFileSync(arg('chat'), 'utf8'));
const N = Number(arg('n', 200));
const q = (a, p) => { const s = [...a].sort((x, y) => x - y); return s[Math.min(s.length - 1, Math.floor(p * (s.length - 1)))]; };
const r1 = (x) => Math.round(x * 10) / 10;
const kb = (n) => r1(n / 1024);

const out = { items: snap.items.length, node: process.version, cpu: os.cpus()[0].model, loadavg: os.loadavg() };

// Building the store from the items (in v3 this happens as items arrive, or from the journal).
let t = performance.now();
const st = new Transcript('w:c', snap);
out.storeBuildMs = r1(performance.now() - t);

/** Wall and CPU of `f` over N runs, the first one apart (cold caches). */
function measure(f) {
  const wall = [];
  const cpu = [];
  let first = null;
  for (let i = 0; i <= N; i++) {
    const c0 = process.cpuUsage();
    const w0 = performance.now();
    f(i);
    const w = performance.now() - w0;
    const c = process.cpuUsage(c0);
    if (i === 0) { first = { wallMs: r1(w), cpuMs: r1((c.user + c.system) / 1000) }; continue; }
    wall.push(w);
    cpu.push((c.user + c.system) / 1000);
  }
  return { first, wallMs: { p50: r1(q(wall, 0.5)), p95: r1(q(wall, 0.95)), max: r1(Math.max(...wall)) }, cpuMs: { p50: r1(q(cpu, 0.5)), p95: r1(q(cpu, 0.95)), max: r1(Math.max(...cpu)) } };
}

// H-B1/H-B2: subscribe → page JSON → deflate (what the hub does before encrypting).
let sizes = null;
out.subscribe = measure(() => {
  const page = st.subscribe({ tail: 50 });
  const text = JSON.stringify({ t: 'reply', id: 1, ok: true, data: page });
  const z = zlib.deflateSync(Buffer.from(text));
  sizes = { raw: text.length, deflated: z.length, items: page.items.length, valid: proto.validate('ChatPage', page) || 'valid' };
});
out.subscribe.size = { rawKB: kb(sizes.raw), deflatedKB: kb(sizes.deflated), items: sizes.items, schema: sizes.valid };
// The same page cold: a fresh store, so every light item is made for the first time.
out.subscribeFresh = measure(() => {
  const s = new Transcript('w:c', snap);
  zlib.deflateSync(Buffer.from(JSON.stringify(s.subscribe({ tail: 50 }))));
});

// Scrolling up: chat.page before the first loaded item, 100 light items.
const first = st.subscribe({ tail: 50 }).first;
let pageSize = null;
out.page = measure(() => {
  const p = st.page({ before: first, limit: 100 });
  const text = JSON.stringify(p);
  pageSize = { rawKB: kb(text.length), deflatedKB: kb(zlib.deflateSync(Buffer.from(text)).length), items: p.items.length, schema: proto.validate('ChatPage', p) || 'valid' };
});
out.page.size = pageSize;

// Opening the biggest tool output.
let biggest = 0;
let at = 0;
snap.items.forEach((it, n) => { const l = String(it.output || '').length; if (l > biggest) { biggest = l; at = n; } });
let bodySize = null;
out.body = measure(() => {
  const b = st.body({ n: at, part: 'output' });
  const text = JSON.stringify(b);
  bodySize = { rawKB: kb(text.length), deflatedKB: kb(zlib.deflateSync(Buffer.from(text)).length), schema: proto.checkData('chat.body', b) || 'valid' };
});
out.body.size = bodySize;

// H-B4: a 20,000-character answer streamed into the chat, 100 characters per 100 ms round.
// v2 sends each round as an `update`: the whole changed item and the whole order array
// (remote/hub.js, session.js snapshot(false)), deflated over 4 KB. v3 sends a Text delta.
{
  const item = { id: 'stream', time: Date.now(), kind: 'agent', text: '' };
  const s = new Transcript('w:c', { meta: snap.meta, items: [...snap.items, item] });
  const n = s.full.length - 1;
  const order = s.full.map((x) => x.id);
  const words = 'the hub sends only what changed, as text appended at a known offset. ';
  let v2raw = 0;
  let v2wire = 0;
  let v3raw = 0;
  let text = 0;
  for (let round = 0; round < 200; round++) {
    const add = words.repeat(2).slice(0, 100);
    text += add.length;
    const delta = s.appendText(n, 'text', add);
    const v3 = JSON.stringify({ t: 'event', event: 'chat.delta', sub: 's1', seq: s.seq, ...delta });
    v3raw += v3.length;
    const v2 = JSON.stringify({ t: 'update', chat: 'w:c', msg: { type: 'update', full: false, meta: snap.meta, order, items: [s.full[n]], ui: 1 } });
    v2raw += v2.length;
    v2wire += v2.length > 4096 ? Math.ceil(zlib.deflateSync(Buffer.from(v2)).length * 4 / 3) : v2.length;
  }
  out.stream = { textChars: text, rounds: 200, v2: { rawKB: kb(v2raw), wireKB: kb(v2wire), perTextChar: r1(v2wire / text) }, v3: { rawKB: kb(v3raw), perTextChar: r1(v3raw / text) }, orderKB: kb(JSON.stringify(order).length) };
}
out.loadavgAfter = os.loadavg();
const file = arg('out');
if (file) { fs.writeFileSync(file, JSON.stringify(out, null, 1) + '\n'); }
console.log(JSON.stringify(out, null, 1));
