// The chat's strings in the phone's language: a real hub (scratch home), a fake window that says its
// strings as the editor does, and a phone that speaks the page's protocol with the page's own crypto.
// The phone says its language in `auth` and `ready` carries that language's table; a phone that
// says none, and a window that sent no tables, get the computer's strings as before.
// Run: node test/phone-language.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-phonelang-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const platform = require('../platform');
const C = require('../media/remote/crypto.js');
const i18n = require('../i18n');
const SOCK = platform.hubSocket(HOME);
const PORT = 47000 + (process.pid % 900);
/** Where the hub listens (the first address of the pairing link): the computer's address on its network. */
let base = '';

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A window on the hub's socket: `hello` is what it says of itself (with or without the tables). */
function fakeWindow(hello) {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, link: null };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { resolve(w); }
        if (m.t === 'status') { w.status = m; }
        if (m.t === 'pairing') { w.link = m.link; }
        if (m.t === 'approve') { w.send({ t: 'approveAnswer', id: m.id, ok: true }); }
      }
    });
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    s.on('connect', () => w.send({ t: 'hello', role: 'window', label: 'Test', ...hello }));
  });
}

/** The next frame of a socket, or null when none comes. */
function nextFrame(ws, timeout = 8000) {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve(null), timeout);
    ws.addEventListener('message', (e) => { clearTimeout(timer); resolve(JSON.parse(e.data)); }, { once: true });
    ws.addEventListener('close', () => { clearTimeout(timer); resolve(null); }, { once: true });
  });
}

function open() {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(base.replace(/^http/, 'ws') + '/ws');
    ws.addEventListener('open', () => resolve(ws), { once: true });
    ws.addEventListener('error', () => reject(new Error('the hub did not take the connection')), { once: true });
  });
}

/** Sends `auth` (what the page's `start` does) and gives what `ready` says. */
async function ready(ws, keys, auth) {
  const channel = C.channel(keys);
  ws.send(JSON.stringify(channel.wrap({ t: 'auth', ...auth })));
  const frame = await nextFrame(ws);
  const m = frame && channel.unwrap(frame);
  ws.close();
  return m && m.t === 'ready' ? m : null;
}

/** Pairs as the page does and gives the paired phone with what `ready` said. */
async function pair(link, auth) {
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
  let f = await nextFrame(ws);
  if (f && f.t === 'pairWait') { f = await nextFrame(ws); }
  if (!f || f.t !== 'hello') { throw new Error(`pairing failed: ${JSON.stringify(f)}`); }
  const phone = { device: f.device, priv: me.priv, hubPub };
  return { phone, said: await ready(ws, C.sessionKeys(shared, n, C.unb64(f.n)), auth) };
}

/** Connects again as a paired phone, as the page does on every later visit. */
async function connect(phone, auth) {
  const ws = await open();
  const n = C.random(16);
  ws.send(JSON.stringify({ t: 'hello', v: 1, device: phone.device, n: C.b64(n) }));
  const f = await nextFrame(ws);
  if (!f || f.t !== 'hello') { throw new Error(`hello failed: ${JSON.stringify(f)}`); }
  return ready(ws, C.sessionKeys(C.x25519(phone.priv, phone.hubPub), n, C.unb64(f.n)), auth);
}

async function main() {
  const tables = i18n.tables();
  check('the tables are whole: every English key is in the Turkish one', Object.keys(tables.en).every((key) => typeof tables.tr[key] === 'string'), Object.keys(tables.en).filter((key) => typeof tables.tr[key] !== 'string').join(' '));
  check('each table says its language', tables.en.lang === 'en' && tables.tr.lang === 'tr');
  check('the tables differ where the chat reads them', tables.en.placeholderSteer !== tables.tr.placeholderSteer && tables.en.lTalksWith !== tables.tr.lTalksWith && tables.en.working !== tables.tr.working);

  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '60000' }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing its log */ } });
  for (let i = 0; i < 50 && !platform.hubUp(SOCK); i++) { await sleep(100); }

  // An English computer whose window sends the tables, as this build's does.
  let w = await fakeWindow({ strings: tables.en, languages: tables });
  w.send({ t: 'config', config: { methods: ['lan'], lanPort: PORT, pageUrl: '', expiresAt: Date.now() + 3600e3 } });
  for (let i = 0; i < 100 && !(w.status && w.status.addresses && w.status.addresses.length); i++) { await sleep(100); }
  w.send({ t: 'pairStart' });
  for (let i = 0; i < 50 && !w.link; i++) { await sleep(100); }
  check('the hub gives a pairing link', !!w.link, JSON.stringify(w.status));

  const { phone, said } = await pair(w.link, { lang: 'tr' });
  check('the hub says it knows `lang`', !!said && (said.features || []).includes('lang'), JSON.stringify(said && said.features));
  check('English computer, Turkish phone: Turkish strings', !!said && said.strings.lang === 'tr' && said.strings.placeholderSteer === tables.tr.placeholderSteer, said && said.strings && said.strings.lang);
  let got = await connect(phone, { lang: 'en' });
  check('English computer, English phone: English strings', !!got && got.strings.lang === 'en' && got.strings.working === tables.en.working);
  got = await connect(phone, { lang: 'tr-TR' });
  check('a language with a region is taken by its first part', !!got && got.strings.lang === 'tr');
  got = await connect(phone, { lang: 'de' });
  check('a language Faustian does not have gets English', !!got && got.strings.lang === 'en');
  got = await connect(phone, { lang: '__proto__' });
  check('a name that is no language gets English', !!got && got.strings.lang === 'en');
  got = await connect(phone, {});
  check('a phone that says no language (an older page, the app) gets the computer\'s strings', !!got && got.strings.lang === 'en');

  // A Turkish computer takes the English one's place.
  w.s.destroy();
  await sleep(200);
  w = await fakeWindow({ strings: tables.tr, languages: tables });
  await sleep(200);
  got = await connect(phone, { lang: 'en' });
  check('Turkish computer, English phone: English strings', !!got && got.strings.lang === 'en' && got.strings.lTalksWith === tables.en.lTalksWith);
  got = await connect(phone, {});
  check('Turkish computer, a phone that says no language: Turkish strings, as before', !!got && got.strings.lang === 'tr');

  // A window of an older build sends its own strings only.
  w.s.destroy();
  await sleep(200);
  w = await fakeWindow({ strings: tables.tr });
  await sleep(200);
  got = await connect(phone, { lang: 'en' });
  check('a window without the tables: the computer\'s strings, as before', !!got && got.strings.lang === 'tr' && got.strings.working === tables.tr.working);
  w.s.destroy();
  await sleep(200);
  w = await fakeWindow({});
  await sleep(200);
  got = await connect(phone, { lang: 'tr' });
  check('a window without any strings: none, and the phone still gets `ready`', !!got && got.strings === null);

  console.log(`\n${passed} passed, ${failed} failed`);
  hub.kill();
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
