// "Allow?" questions on the phone: a real hub (scratch home), a fake window that asks as the editor
// does (`ask`, `askDone`), and a phone that speaks the page's protocol with the page's own crypto.
// The phone is shown the question, its answer reaches the window that asked, and a question that
// is over is taken off the phone. A phone that connects later gets the questions still open.
// Run: node test/phone-ask.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-phoneask-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const platform = require('../platform');
const C = require('../media/remote/crypto.js');
const SOCK = platform.hubSocket(HOME);
const PORT = 45000 + (process.pid % 900);
let base = '';

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A window on the hub's socket, which keeps the answers the hub passes on. */
function fakeWindow() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, link: null, id: '', answers: [] };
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
  const other = await fakeWindow();
  w.send({ t: 'config', config: { methods: ['lan'], lanPort: PORT, pageUrl: '', expiresAt: Date.now() + 3600e3 } });
  for (let i = 0; i < 100 && !(w.status && w.status.addresses && w.status.addresses.length); i++) { await sleep(100); }
  w.send({ t: 'pairStart' });
  for (let i = 0; i < 50 && !w.link; i++) { await sleep(100); }
  check('the hub gives a pairing link', !!w.link, JSON.stringify(w.status));
  const phone = await pair(w.link);

  const a = await connect(phone);
  check('the hub says it knows `ask`', !!a.ready && (a.ready.features || []).includes('ask'), JSON.stringify(a.ready && a.ready.features));

  // A window asks: the phone is shown the question with the window's own words for the buttons.
  w.send({ t: 'ask', id: 'q1', text: 'Deli Recep has started 3 agents. Let it start more?', allow: 'Allow', deny: 'Deny' });
  const shown = await a.ws.until(['ask']);
  check('the phone is shown the question', !!shown && shown.id === 'q1' && shown.text === 'Deli Recep has started 3 agents. Let it start more?' && shown.allow === 'Allow' && shown.deny === 'Deny', JSON.stringify(shown));

  // Allow on the phone reaches the window that asked, and only it.
  a.ws.say({ t: 'askAnswer', id: 'q1', allow: true });
  for (let i = 0; i < 30 && !w.answers.length; i++) { await sleep(50); }
  check('Allow on the phone reaches the window that asked', w.answers.length === 1 && w.answers[0].id === 'q1' && w.answers[0].allow === true, JSON.stringify(w.answers));
  check('...and no other window', other.answers.length === 0);
  // The window says the question is over (as it does after any answer): the phone takes it off.
  w.send({ t: 'askDone', id: 'q1' });
  const gone = await a.ws.until(['askDone']);
  check('a question that is over is taken off the phone', !!gone && gone.id === 'q1');
  a.ws.say({ t: 'askAnswer', id: 'q1', allow: true });
  await sleep(300);
  check('an answer to a question that is over goes nowhere', w.answers.length === 1);

  // Deny, and anything that is not exactly true, is no.
  w.send({ t: 'ask', id: 'q2', text: 'Second?', allow: 'Allow', deny: 'Deny' });
  await a.ws.until(['ask']);
  a.ws.say({ t: 'askAnswer', id: 'q2', allow: 'yes' });
  for (let i = 0; i < 30 && w.answers.length < 2; i++) { await sleep(50); }
  check('anything but true is Deny', w.answers.length === 2 && w.answers[1].id === 'q2' && w.answers[1].allow === false, JSON.stringify(w.answers[1]));
  a.ws.say({ t: 'askAnswer', id: 'nope', allow: true });
  await sleep(200);
  check('an answer to a question nobody asked goes nowhere', w.answers.length === 2);

  // A phone that connects later gets what is still open; q2 was not closed by its window yet.
  w.send({ t: 'ask', id: 'q3', text: 'Third?', allow: 'Allow', deny: 'Deny' });
  await a.ws.until(['ask']);
  a.ws.close();
  const b = await connect(phone);
  const first = await b.ws.until(['ask']);
  const second = await b.ws.until(['ask']);
  check('a phone that connects later is shown the open questions', !!first && !!second && [first.id, second.id].sort().join() === 'q2,q3', JSON.stringify([first, second]));

  // A window that is gone takes its questions with it.
  w.s.destroy();
  await sleep(400);
  b.ws.close();
  const c = await connect(phone);
  check('a closed window\'s questions are not shown again', (await c.ws.until(['ask'], 800)) === null);
  c.ws.close();

  const logText = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  check('the hub logs who answered, not the question', /phone answered a question/.test(logText) && !/Deli Recep has started/.test(logText));

  console.log(`\nquestions on the phone: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
