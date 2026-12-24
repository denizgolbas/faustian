// A phone's session outlives its connection (hub.js `resume`): a real hub (scratch home), a fake
// window that streams a chat's changes and asks "Allow?" questions, and phones that speak the
// page's protocol with the page's own crypto. A phone drops in the middle of the stream, comes
// back with its session and the last number it got, and gets exactly what it missed: nothing lost,
// nothing twice, the questions still there. A phone that makes its new connection before the old
// one is gone gets everything once, on the new one. A request sent again after a drop is done once.
// A gap too large for what the hub keeps, or a session the hub no longer has, starts anew with the
// open questions and the chat list. A phone that does not say `resume` works as before.
// Run: node test/phone-resume.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const zlib = require('zlib');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-resume-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const platform = require('../platform');
const C = require('../media/remote/crypto.js');
const SOCK = platform.hubSocket(HOME);
/** What the hub keeps of a phone's messages, small here so a long drop runs past it. */
const RING = 200000;
let base = '';

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, ms = 4000) => { for (let i = 0; i < ms / 25; i++) { if (fn()) { return true; } await sleep(25); } return !!fn(); };

/** A window with one chat: answers `tail`, keeps what the phone posts (its answer comes after `postDelay`). */
function fakeWindow() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, link: null, id: '', posts: [], answers: [], postDelay: 0 };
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
        if (m.t === 'askAnswer') { w.answers.push(m); }
        if (m.t === 'request' && (m.kind === 'tail' || m.kind === 'full')) { w.send({ t: 'reply', id: m.id, ok: true, data: { type: 'update', full: true, meta: { nickname: 'Deli Recep', state: 'running' }, order: ['i0'], items: [{ id: 'i0', kind: 'user', text: 'start' }], before: 0 } }); }
        if (m.t === 'request' && m.kind === 'post') { w.posts.push(m); setTimeout(() => w.send({ t: 'reply', id: m.id, ...(m.msg && m.msg.text === 'fails' ? { ok: false, error: 'the agent is busy' } : { ok: true, data: { n: w.posts.length } }) }), w.postDelay); }
      }
    });
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    s.on('connect', () => { w.send({ t: 'hello', role: 'window', label: 'Test' }); w.send({ t: 'chats', list: [{ id: 'c1', nickname: 'Deli Recep', state: 'running' }] }); });
  });
}

/** A round of the chat's changes: item `i<n>`, long when `big` (so it goes compressed to a phone that unpacks). */
const change = (n, big) => ({ type: 'update', full: false, meta: { nickname: 'Deli Recep', state: 'running' }, order: [], items: [{ id: `i${n}`, kind: 'agent', text: big ? `step ${n} ` + 'words of a long answer '.repeat(250) : `step ${n}` }] });
const numOf = (m) => Number(String(m.msg.items[0].id).slice(1));

function open() {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(base.replace(/^http/, 'ws') + '/ws');
    const got = [];
    const waiting = [];
    ws.addEventListener('message', (e) => { const f = JSON.parse(e.data); if (waiting.length) { waiting.shift()(f); } else { got.push(f); } });
    ws.addEventListener('close', () => { while (waiting.length) { waiting.shift()(null); } });
    ws.next = (timeout = 4000) => new Promise((done) => {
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
  // No way of connecting is on (tests): the link's own page, on the hub's loopback port.
  base = (hash.get('a').split(',')[0] || link.split('#')[0].replace(/\/remote\/?$/, '')).replace(/\/$/, '');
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

/**
 * Connects as the paired phone with `auth` (`resume`, `sid`, `last`, `z`). Every message is
 * unpacked and kept in `ws.all` as it comes; `ws.take(kinds)` waits for the next of those kinds.
 */
async function connect(phone, auth = {}) {
  const ws = await open();
  const n = C.random(16);
  ws.send(JSON.stringify({ t: 'hello', v: 1, device: phone.device, n: C.b64(n) }));
  const f = await ws.next();
  if (!f || f.t !== 'hello') { throw new Error(`hello failed: ${JSON.stringify(f)}`); }
  const channel = C.channel(C.sessionKeys(C.x25519(phone.priv, phone.hubPub), n, C.unb64(f.n)));
  ws.say = (m) => ws.send(JSON.stringify(channel.wrap(m)));
  ws.all = [];
  let seen = 0;
  (async () => {
    for (;;) {
      const frame = await ws.next(60000);
      if (!frame) { return; }
      let m = channel.unwrap(frame);
      if (m && m.t === 'z') { m = JSON.parse(zlib.inflateSync(Buffer.from(m.d, 'base64')).toString('utf8')); }
      if (m) { ws.all.push(m); }
    }
  })();
  // `id`: only a reply to that request (the answer to a request sent before a drop may come too).
  ws.take = async (kinds, timeout = 3000, id) => {
    const end = Date.now() + timeout;
    for (;;) {
      const at = ws.all.findIndex((m, i) => i >= seen && kinds.includes(m.t) && (id === undefined || m.id === id));
      if (at >= 0) { seen = at + 1; return ws.all[at]; }
      if (Date.now() > end) { return null; }
      await sleep(10);
    }
  };
  ws.say({ t: 'auth', ...auth });
  const ready = await ws.take(['ready']);
  return { ws, ready };
}

/** The numbered updates of chat `key` a socket got. */
const updatesOf = (ws, key) => ws.all.filter((m) => m.t === 'update' && m.chat === key && m.msg && !m.msg.full);
const last = (ws) => ws.all.reduce((n, m) => (typeof m.s === 'number' ? Math.max(n, m.s) : n), 0);

async function main() {
  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '60000', FAUSTIAN_RING_BYTES: String(RING) }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing its log */ } });
  for (let i = 0; i < 50 && !platform.hubUp(SOCK); i++) { await sleep(100); }

  const w = await fakeWindow();
  w.send({ t: 'config', config: { methods: [], lanPort: 1, pageUrl: '', expiresAt: Date.now() + 3600e3 } });
  await sleep(200);
  w.send({ t: 'pairStart' });
  await until(() => !!w.link);
  const phone = await pair(w.link);
  const key = `${w.id}:c1`;

  // ---- a session, numbered messages
  let a = await connect(phone, { resume: true });
  check('the hub says it can resume', (a.ready.features || []).includes('resume'), JSON.stringify(a.ready.features));
  check('a phone that asks gets a session, new', typeof a.ready.sid === 'string' && a.ready.sid.length > 8 && a.ready.resumed === false, JSON.stringify(a.ready));
  const sid = a.ready.sid;
  const chats = await a.ws.take(['chats']);
  check('what the hub sends unasked is numbered from 1', !!chats && chats.s === 1, JSON.stringify(chats && chats.s));
  a.ws.say({ t: 'follow', chat: key, id: 1 });
  await a.ws.take(['reply']);

  // ---- a drop in the middle of a stream
  let n = 0;
  for (; n < 10; n++) { w.send({ t: 'update', chat: 'c1', msg: change(n + 1) }); }
  await until(() => updatesOf(a.ws, key).length >= 10);
  // The window goes on while the phone loses its connection, and asks a question meanwhile.
  const streaming = (async () => { for (let i = 0; i < 40; i++) { w.send({ t: 'update', chat: 'c1', msg: change(++n) }); if (i === 20) { w.send({ t: 'ask', id: 'q1', text: 'Let it start more agents?', allow: 'Allow', deny: 'Deny' }); } await sleep(5); } })();
  await sleep(60);
  const had = last(a.ws);
  const hadUpdates = updatesOf(a.ws, key).map(numOf);
  a.ws.close();
  await streaming;
  await until(() => w.status && w.status.phones === 0);
  check('a phone that is away is not counted as connected', w.status.phones === 0, JSON.stringify(w.status && w.status.phones));

  a = await connect(phone, { resume: true, sid, last: had });
  check('coming back with its session resumes it', a.ready.resumed === true && a.ready.sid === sid, JSON.stringify(a.ready));
  await until(() => updatesOf(a.ws, key).some((m) => numOf(m) === n));
  const after = updatesOf(a.ws, key).map(numOf);
  const all = [...hadUpdates, ...after];
  check('nothing the window sent while it was away is lost', all.length === n && all.every((x, i) => x === i + 1), JSON.stringify({ n, hadUpdates: hadUpdates.length, after: after.length, first: after[0] }));
  check('...and nothing comes twice', new Set(all).size === all.length);
  const nums = a.ws.all.filter((m) => typeof m.s === 'number').map((m) => m.s);
  check('the numbers go on from the last one it had, with no gap', nums[0] === had + 1 && nums.every((x, i) => x === had + 1 + i), JSON.stringify(nums.slice(0, 5)));
  const card = a.ws.all.find((m) => m.t === 'ask');
  check('the question asked while it was away is there', !!card && card.id === 'q1');
  check('...once', a.ws.all.filter((m) => m.t === 'ask').length === 1);
  check('a resumed phone is not sent the chat list again', !a.ws.all.some((m) => m.t === 'chats'));
  w.send({ t: 'update', chat: 'c1', msg: change(++n) });
  await until(() => updatesOf(a.ws, key).some((m) => numOf(m) === n));
  check('the chat is still followed, without asking again', updatesOf(a.ws, key).some((m) => numOf(m) === n));

  // ---- compressed messages queued when the connection changes
  a.ws.close();
  await sleep(100);
  a = await connect(phone, { resume: true, sid, last: last(a.ws), z: true });
  const zFrom = n;
  const zStream = (async () => { for (let i = 0; i < 12; i++) { w.send({ t: 'update', chat: 'c1', msg: change(++n, true) }); await sleep(3); } })();
  await sleep(15);
  const zHad = last(a.ws);
  const zUpdates = updatesOf(a.ws, key).map(numOf).filter((x) => x > zFrom);
  // A new connection made before the old one is gone (the phone saw the network change).
  const b = await connect(phone, { resume: true, sid, last: zHad, z: true });
  await zStream;
  check('a second connection takes the session over', b.ready.resumed === true);
  await until(() => updatesOf(b.ws, key).some((m) => numOf(m) === n));
  await sleep(150);
  const zAll = [...zUpdates, ...updatesOf(b.ws, key).map(numOf).filter((x) => x > zFrom)];
  check('long messages being compressed at the switch: none lost', zAll.length === n - zFrom && zAll.every((x, i) => x === zFrom + 1 + i), JSON.stringify({ zHad, zUpdates, got: zAll }));
  check('...none twice', new Set(zAll).size === zAll.length);
  await until(() => a.ws.readyState === WebSocket.CLOSED);
  check('the old connection is closed by the hub', a.ws.readyState === WebSocket.CLOSED);
  a = b;

  // ---- a request sent again after a drop is done once
  w.postDelay = 400;
  const before = w.posts.length;
  a.ws.say({ t: 'post', id: 7, cid: 'phone-msg-1', chat: key, msg: { type: 'send', text: 'hello' } });
  await until(() => w.posts.length > before);
  a.ws.close();
  a = await connect(phone, { resume: true, sid, last: last(a.ws) });
  a.ws.say({ t: 'post', id: 7, cid: 'phone-msg-1', chat: key, msg: { type: 'send', text: 'hello' } });
  const answer = await a.ws.take(['reply'], 3000, 7);
  check('a message sent again after a drop reaches the chat once', w.posts.length === before + 1, `${w.posts.length - before} posts`);
  check('...and the phone gets its answer on the new connection', !!answer && answer.id === 7 && answer.ok === true, JSON.stringify(answer));
  a.ws.say({ t: 'post', id: 8, cid: 'phone-msg-1', chat: key, msg: { type: 'send', text: 'hello' } });
  const again = await a.ws.take(['reply'], 3000, 8);
  check('...and once more, later: the first answer again', !!again && again.id === 8 && again.ok === true && w.posts.length === before + 1);
  w.postDelay = 0;
  a.ws.say({ t: 'post', id: 9, cid: 'phone-msg-2', chat: key, msg: { type: 'send', text: 'second' } });
  await a.ws.take(['reply'], 3000, 9);
  check('another id is another message', w.posts.length === before + 2);
  // One that was refused (no such chat) is not remembered: the same id may go again, to the right chat.
  a.ws.say({ t: 'post', id: 13, cid: 'phone-msg-3', chat: 'nowhere:c1', msg: { type: 'send', text: 'third' } });
  const refused = await a.ws.take(['reply'], 3000, 13);
  a.ws.say({ t: 'post', id: 14, cid: 'phone-msg-3', chat: key, msg: { type: 'send', text: 'third' } });
  const taken = await a.ws.take(['reply'], 3000, 14);
  check('a request refused is done when its id comes again', !!refused && refused.ok === false && !!taken && taken.ok === true && w.posts.length === before + 3, JSON.stringify({ refused, taken }));
  // A failure that is not a refusal (the window said something went wrong) may have been done: kept.
  a.ws.say({ t: 'post', id: 15, cid: 'phone-msg-4', chat: key, msg: { type: 'send', text: 'fails' } });
  const failed1 = await a.ws.take(['reply'], 3000, 15);
  a.ws.say({ t: 'post', id: 16, cid: 'phone-msg-4', chat: key, msg: { type: 'send', text: 'fails' } });
  const failed2 = await a.ws.take(['reply'], 3000, 16);
  check('a failure that may have been done is not done again for the same id', !!failed1 && failed1.ok === false && !!failed2 && failed2.ok === false && w.posts.filter((p) => p.msg && p.msg.text === 'fails').length === 1, JSON.stringify({ failed1, failed2 }));
  check('the ready says how long ids are remembered', a.ready.cidFor >= 10 * 60 * 1000, JSON.stringify(a.ready.cidFor));

  // A permission answer with its own id: answered, and done once.
  a.ws.say({ t: 'askAnswer', id: 10, cid: 'ans-1', ask: 'q1', allow: true });
  const r1 = await a.ws.take(['reply'], 3000, 10);
  a.ws.say({ t: 'askAnswer', id: 11, cid: 'ans-1', ask: 'q1', allow: true });
  const r2 = await a.ws.take(['reply'], 3000, 11);
  await sleep(100);
  check('a permission answer sent twice reaches the window once', w.answers.length === 1 && w.answers[0].id === 'q1' && w.answers[0].allow === true, JSON.stringify(w.answers));
  check('...and both get an answer', !!r1 && r1.ok === true && !!r2 && r2.id === 11 && r2.ok === true);

  // ---- ping, ack
  a.ws.say({ t: 'ping', id: 12, s: last(a.ws) });
  const pong = await a.ws.take(['pong']);
  check('a ping is answered with the last number sent', !!pong && pong.id === 12 && pong.s === last(a.ws), JSON.stringify(pong));

  // ---- a gap too large: a fresh start, with the question still there
  w.send({ t: 'ask', id: 'q2', text: 'Second question?', allow: 'Allow', deny: 'Deny' });
  await a.ws.take(['ask']);
  const gapFrom = last(a.ws);
  a.ws.close();
  for (let i = 0; i < 60; i++) { w.send({ t: 'update', chat: 'c1', msg: change(++n, true) }); }
  await sleep(200);
  a = await connect(phone, { resume: true, sid, last: gapFrom });
  check('more missed than the hub keeps: a new session', a.ready.resumed === false && a.ready.sid !== sid, JSON.stringify(a.ready));
  const asks = [await a.ws.take(['ask']), await a.ws.take(['ask'])];
  check('...with the open questions again', asks.every(Boolean) && asks.map((x) => x.id).sort().join() === 'q1,q2', JSON.stringify(asks));
  check('...and the chat list', !!(await a.ws.take(['chats'])));
  check('...and its numbers start again', a.ws.all.filter((m) => typeof m.s === 'number')[0].s === 1);
  w.send({ t: 'update', chat: 'c1', msg: change(++n) });
  await sleep(200);
  check('...and the chats it followed are not followed for it any more (it asks again)', !updatesOf(a.ws, key).length);

  // ---- an acknowledged message is not kept
  const sid2 = a.ready.sid;
  a.ws.say({ t: 'follow', chat: key, id: 20 });
  await a.ws.take(['reply']);
  for (let i = 0; i < 3; i++) { w.send({ t: 'update', chat: 'c1', msg: change(++n) }); }
  await until(() => updatesOf(a.ws, key).length >= 3);
  const acked = last(a.ws);
  a.ws.say({ t: 'ack', s: acked });
  await sleep(100);
  a.ws.close();
  await sleep(100);
  const c = await connect(phone, { resume: true, sid: sid2, last: acked - 2 });
  check('what the phone said it had is not kept: asking from before it starts anew', c.ready.resumed === false, JSON.stringify(c.ready));
  c.ws.close();

  // ---- the limit of requests is not reset by coming back
  let limited = await connect(phone, { resume: true });
  const lsid = limited.ready.sid;
  for (let i = 0; i < 40; i++) { limited.ws.say({ t: 'trouble', log: [] }); }
  await sleep(200);
  const lastL = last(limited.ws);
  limited.ws.close();
  await sleep(100);
  limited = await connect(phone, { resume: true, sid: lsid, last: lastL });
  limited.ws.say({ t: 'post', id: 30, cid: 'phone-msg-limit', chat: key, msg: { type: 'send', text: 'over' } });
  const over = await limited.ws.take(['reply'], 3000, 30);
  check('coming back does not reset the limit of requests', limited.ready.resumed === true && !!over && over.error === 'too many requests', JSON.stringify(over));
  limited.ws.close();
  await sleep(100);

  // ---- a phone that does not say `resume`
  const old = await connect(phone, {});
  check('a phone without sessions gets no session', old.ready.sid === undefined && old.ready.resumed === undefined);
  const oldChats = await old.ws.take(['chats']);
  check('...and its messages carry no numbers', !!oldChats && oldChats.s === undefined);
  old.ws.say({ t: 'follow', chat: key, id: 1 });
  await old.ws.take(['reply']);
  w.send({ t: 'update', chat: 'c1', msg: change(++n) });
  const plain = await old.ws.take(['update']);
  check('...its updates come as before', !!plain && plain.s === undefined && numOf(plain) === n);
  old.ws.say({ t: 'askAnswer', id: 'q2', allow: false });
  await until(() => w.answers.length === 2);
  check('...its answers to questions as before', w.answers.length === 2 && w.answers[1].id === 'q2' && w.answers[1].allow === false, JSON.stringify(w.answers));
  old.ws.close();
  await until(() => w.status && w.status.phones === 0);
  check('...and it is gone once its connection closes', w.status.phones === 0);

  const logText = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  check('the hub logs resumed connections and requests sent again', /"resumed":true/.test(logText) && /phone request again/.test(logText));

  console.log(`\nphone sessions: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
