// The way a phone's pairing code is for, chosen in the shell's Eşleştir dialog (Telefon tab): Hepsi
// (every way that is up) or one way (Aynı Wi-Fi, Hızlı tünel, Adlı tünel). Three parts:
// - remote/client.js joined to a stand-in hub: pairWith sends the way, and the codes made before
//   one runs out or when the ways that are up change are for the same way;
// - shell/panels/pair.js over a stub remote: a way that is not ready cannot be chosen, says why in
//   Turkish, and a chosen way that goes down shows the reason instead of a QR code;
// - the page code (media/shell/panels/pair.js) in a small stand-in for the page's document.
// Run: node test/shell-pair.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const vm = require('vm');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-shellpair-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const fakes = require('./fakes');
const { check, sleep, SOCK } = fakes;
const cf = require('../remote/methods/cloudflare');
const TR = require('../i18n').tables().tr;
const ROOT = path.join(__dirname, '..');

/** Waits until `fn` is true, for at most `ms`. */
async function until(fn, ms = 2000) { for (let i = 0; i < ms / 20 && !fn(); i++) { await sleep(20); } return fn(); }

/** The ways as the hub's status gives them. */
const way = (name, state, error = '') => ({ name, state, urls: state === 'ready' ? [name === 'lan' ? 'http://192.168.1.2:47321' : `https://${name.toLowerCase()}.example.com`] : [], error });

// ------------------------------------------------------------ a stand-in hub

/** Answers a window's hello as a current hub does, keeps what it sends, and answers pairStart with a code. */
function standInHub() {
  const src = fs.readFileSync(path.join(ROOT, 'remote', 'client.js'), 'utf8');
  const features = JSON.parse(/const NEEDS = (\[[^\]]*\])/.exec(src)[1].replace(/'/g, '"'));
  const hub = { got: [], sock: null, expiresIn: 120000, n: 0 };
  hub.send = (m) => { if (hub.sock) { hub.sock.write(JSON.stringify(m) + '\n'); } };
  hub.pairStarts = () => hub.got.filter((m) => m.t === 'pairStart');
  hub.server = net.createServer((s) => {
    hub.sock = s;
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        let m; try { m = JSON.parse(buf.slice(0, at)); } catch { m = null; }
        buf = buf.slice(at + 1);
        if (!m) { continue; }
        hub.got.push(m);
        if (m.t === 'hello') { hub.send({ t: 'welcome', window: 'w1', protocol: 99, features, built: Date.now() + 1e9 }); }
        if (m.t === 'pairStart') { hub.n++; hub.send({ t: 'pairing', link: `https://page.example/remote/#c=code${hub.n}`, expires: Date.now() + hub.expiresIn, method: m.method || '' }); }
      }
    });
    s.on('error', () => {});
  });
  fs.mkdirSync(path.dirname(SOCK), { recursive: true });
  return new Promise((resolve) => hub.server.listen(SOCK, () => resolve(hub)));
}

async function clientPart() {
  const hub = await standInHub();
  const win = await fakes.fakeWindow('Test');
  check('the window joined the stand-in hub', hub.got.some((m) => m.t === 'hello') && !hub.got.some((m) => m.t === 'quit' || m.t === 'off'), hub.got.map((m) => m.t));
  hub.send({ t: 'status', on: true, methods: [way('lan', 'ready'), way('cloudflareQuick', 'ready')], phones: 0, addresses: [] });
  await until(() => win.remote.statusNow().on);

  const shown = [];
  win.remote.onPairing((e) => { shown.push(e); return true; });
  check('the client has pairWith', typeof win.remote.pairWith === 'function');

  // Picking a way asks the hub for a code for that way only.
  await win.remote.pairWith('cloudflareQuick');
  await until(() => shown.length >= 1);
  const first = hub.pairStarts().slice(-1)[0];
  check('picking a way sends pairStart with it', first && first.method === 'cloudflareQuick', first);
  check('the dialog is given the code with the way it is for', shown[0] && shown[0].method === 'cloudflareQuick' && /code\d/.test(shown[0].link), shown[0]);

  // The renewal before the code runs out keeps the way (its wait is made short here).
  const realSet = global.setTimeout;
  global.setTimeout = (fn, ms, ...a) => realSet(fn, ms >= 10000 && ms <= 130000 ? 30 : ms, ...a);
  hub.expiresIn = 1000;
  const before = hub.pairStarts().length;
  await win.remote.pairWith('cloudflareQuick');
  await until(() => hub.pairStarts().length >= before + 3);
  global.setTimeout = realSet;
  hub.expiresIn = 120000;
  await win.remote.pairWith('cloudflareQuick');
  await sleep(100);
  const renewed = hub.pairStarts().slice(before);
  check('renewals keep the way chosen', renewed.length >= 3 && renewed.every((m) => m.method === 'cloudflareQuick'), renewed);

  // The ways that are up change: a new code is asked for, for the same way.
  const atChange = hub.pairStarts().length;
  hub.send({ t: 'status', on: true, methods: [way('lan', 'ready'), way('cloudflareQuick', 'starting', cf.NOT_YET)], phones: 0, addresses: [] });
  await until(() => hub.pairStarts().length > atChange);
  const changed = hub.pairStarts().slice(atChange);
  check('a way going down asks again for the same way', changed.length === 1 && changed[0].method === 'cloudflareQuick', changed);
  hub.send({ t: 'status', on: true, methods: [way('lan', 'ready'), way('cloudflareQuick', 'starting', cf.NOT_YET)], phones: 1, addresses: [] });
  await sleep(150);
  check('a status with the same ways up asks nothing', hub.pairStarts().length === atChange + 1, hub.pairStarts().slice(atChange));

  // Hepsi: every way that is up.
  await win.remote.pairWith('');
  await sleep(100);
  check('Hepsi sends pairStart with no way', hub.pairStarts().slice(-1)[0].method === '', hub.pairStarts().slice(-1)[0]);

  // The dialog closed: the next dialog starts with every way.
  await win.remote.pairWith('lan');
  await sleep(100);
  win.remote.stopPairing();
  await win.remote.pair();
  await sleep(100);
  check('after the dialog closed, a new code is for every way again', hub.pairStarts().slice(-1)[0].method === '', hub.pairStarts().slice(-1)[0]);
}

// ------------------------------------------------------------ the shell's dialog

async function panelPart() {
  const pair = require('../shell/panels/pair');
  let provider = null;
  let refreshed = 0;
  let hook = null;
  let statusFn = null;
  const asked = [];
  let status = { on: true, methods: [way('lan', 'ready'), way('cloudflareQuick', 'starting', cf.NOT_YET), way('cloudflareNamed', 'failed', 'the token was refused')], phones: 0 };
  const remote = {
    onPairing: (fn) => { hook = fn; }, stopPairing: () => { hook = null; },
    pair: async () => { asked.push('pair()'); },
    pairWith: async (method) => { asked.push(method); },
    statusNow: () => status,
    onStatus: (fn) => { statusFn = fn; },
  };
  const ui = { state: () => ({ name: 'demo-air', access: { on: true }, list: [] }), machinesPart: () => null, settings: () => ({ expiryHours: 12 }) };
  const fake = { layer: 'pair', registerPanel: (n, p) => { provider = p; }, refresh: () => { refreshed++; }, openLayer: () => {}, closeLayer: () => {} };
  pair.register(fake, { accounts: () => [], log: () => {}, machinesui: ui, remote });
  const setStatus = (s) => { status = s; if (statusFn) { statusFn(s); } };
  const send = async (m) => { provider.onMessage(m); await sleep(10); };

  provider.opened('phone');
  await sleep(10);
  check('opening the phone tab asks for a code for every way', asked.join() === '', asked);
  let d = provider.data();
  const byId = (id) => d.phone.methods.find((m) => m.id === id);
  check('no way is chosen at first (Hepsi)', d.phone.method === '');
  check('a ready way can be chosen', byId('lan').ready === true && byId('lan').why === '', byId('lan'));
  check('the quick tunnel waiting for Cloudflare is not ready, and says why in Turkish', byId('cloudflareQuick').ready === false && byId('cloudflareQuick').state === 'başlıyor' && byId('cloudflareQuick').why === TR.remoteNotYet, byId('cloudflareQuick'));
  check('an error without Turkish words is said in Turkish, with the hub\'s words kept for the tooltip', /^Açılamadı/.test(byId('cloudflareNamed').why) && byId('cloudflareNamed').raw === 'the token was refused', byId('cloudflareNamed'));
  check('Cloudflare refusing new tunnels is said in Turkish', pair.methodWhy(way('cloudflareQuick', 'starting', cf.REFUSED)) === TR.remoteRefused && pair.methodWhy(way('cloudflareQuick', 'starting', cf.NOT_PUBLISHED)) === TR.remoteNotPublished);
  check('a way installing with no error says what it waits for', /cloudflared kuruluyor/.test(pair.methodWhy(way('cloudflareQuick', 'installing'))));

  hook({ link: 'https://page.example/remote/#c=SECRET1', expires: Date.now() + 120000, method: '' });
  check('with a way up, the code for every way is shown', provider.data().link && provider.data().link.qr.length > 20 && provider.data().phone.noWay === '');

  await send({ op: 'method', method: 'cloudflareQuick' });
  check('a way that is not ready cannot be picked', asked.length === 1 && provider.data().phone.method === '' && provider.data().link, asked);
  await send({ op: 'method', method: 'nothing' });
  check('an unknown way cannot be picked', asked.length === 1 && provider.data().phone.method === '', asked);

  await send({ op: 'method', method: 'lan' });
  check('picking Aynı Wi-Fi asks for a code for it', asked.slice(-1)[0] === 'lan' && provider.data().phone.method === 'lan', asked);
  check('the old code is not shown while the new one comes', provider.data().link === null);
  hook({ link: 'https://page.example/remote/#c=SECRET2', expires: Date.now() + 120000, method: 'lan' });
  check('the code for the way picked is shown, and the way stays picked', provider.data().link && provider.data().phone.method === 'lan');
  await send({ op: 'renew' });
  check('Yenile asks again for the way picked', asked.slice(-1)[0] === 'lan', asked);
  hook({ link: 'https://page.example/remote/#c=SECRET3', expires: Date.now() + 120000, method: 'lan' });

  // The quick tunnel comes up: it can be picked now.
  const shownBefore = refreshed;
  setStatus({ on: true, methods: [way('lan', 'ready'), way('cloudflareQuick', 'ready'), way('cloudflareNamed', 'off')], phones: 0 });
  check('a status change redraws the dialog', refreshed > shownBefore);
  d = provider.data();
  check('the quick tunnel, up now, can be picked', byId('cloudflareQuick').ready === true && byId('cloudflareQuick').url === 'cloudflarequick.example.com', byId('cloudflareQuick'));
  check('a way that is off says so', byId('cloudflareNamed').ready === false && byId('cloudflareNamed').why === 'Kapalı.', byId('cloudflareNamed'));
  await send({ op: 'method', method: 'cloudflareQuick' });
  check('picking Hızlı tünel asks for a code for it', asked.slice(-1)[0] === 'cloudflareQuick' && provider.data().phone.method === 'cloudflareQuick', asked);
  hook({ link: 'https://page.example/remote/#c=SECRET4', expires: Date.now() + 120000, method: 'cloudflareQuick' });
  check('its code is shown', provider.data().link && provider.data().link.qr.length > 20);
  await send({ op: 'copy' });
  check('Kopyala copies the code of the way picked', (await require('vscode').env.clipboard.readText()).includes('SECRET4'));

  // It goes down again: the reason instead of a QR code that leads nowhere.
  setStatus({ on: true, methods: [way('lan', 'ready'), way('cloudflareQuick', 'starting', cf.NOT_YET), way('cloudflareNamed', 'off')], phones: 0 });
  d = provider.data();
  check('the picked way going down hides the QR code', d.link === null, d.link);
  check('...and says why, in Turkish', d.phone.noWay.startsWith('Hızlı tünel hazır değil') && d.phone.noWay.includes(TR.remoteNotYet), d.phone.noWay);
  check('...and the way stays picked, for when it comes back', d.phone.method === 'cloudflareQuick');
  const clipboard = require('vscode').env.clipboard;
  await clipboard.writeText('');
  await send({ op: 'copy' });
  check('Kopyala does not copy a code that leads nowhere', (await clipboard.readText()) === '', await clipboard.readText());
  await send({ op: 'method', method: '' });
  check('Hepsi can always be picked', asked.slice(-1)[0] === '' && provider.data().phone.method === '', asked);
  hook({ link: 'https://page.example/remote/#c=SECRET5', expires: Date.now() + 120000, method: '' });
  check('...and shows a code while a way is up', provider.data().link && provider.data().phone.noWay === '');

  setStatus({ on: true, methods: [way('lan', 'failed', 'no network'), way('cloudflareQuick', 'starting', cf.NOT_YET)], phones: 0 });
  check('with no way up, Hepsi shows no QR code but the reason', provider.data().link === null && /Hazır bir yol yok/.test(provider.data().phone.noWay), provider.data().phone.noWay);
  setStatus({ on: true, methods: [way('lan', 'ready')], phones: 0 });

  await send({ op: 'method', method: 'lan' });
  provider.closed();
  provider.opened('phone');
  await sleep(10);
  check('a new dialog starts with every way', asked.slice(-1)[0] === '' && provider.data().phone.method === '', asked);
  check('the page never gets the link itself', !JSON.stringify(provider.data()).includes('SECRET'));
  provider.closed();
}

// ------------------------------------------------------------ the page code

function pagePart() {
  const text = (n) => (n.nodeType === 3 ? n.data : n.childNodes.map(text).join(''));
  class Node {
    constructor(tag) { this.tagName = tag; this.childNodes = []; this.className = ''; this.attrs = {}; this.style = { setProperty() {} }; this.dataset = {}; this.on = {}; this.disabled = false; }
    get classList() { const n = this; return { add: (c) => { n.className = `${n.className} ${c}`.trim(); }, remove() {}, contains: (c) => n.className.split(/\s+/).includes(c) }; }
    set textContent(s) { this.childNodes = [{ nodeType: 3, data: String(s), childNodes: [] }]; }
    get textContent() { return text(this); }
    append(...kids) { for (const k of kids) { this.childNodes.push(typeof k === 'string' ? { nodeType: 3, data: k, childNodes: [] } : k); } }
    addEventListener(type, fn) { this.on[type] = fn; }
    setAttribute(k, v) { this.attrs[k] = v; }
    querySelectorAll(sel) { const out = []; const walk = (n) => { (n.childNodes || []).forEach((k) => { if (k.tagName === sel) { out.push(k); } walk(k); }); }; walk(this); return out; }
    get isConnected() { return false; }
  }
  const all = (n, cls, out = []) => { if (n.className && n.className.split(/\s+/).includes(cls)) { out.push(n); } (n.childNodes || []).forEach((k) => all(k, cls, out)); return out; };
  const el = (tag, cls, t) => { const e = new Node(tag); if (cls) { e.className = cls; } if (t != null) { e.textContent = String(t); } return e; };
  const posted = [];
  let draw = null;
  const S = { el, svg: (tag) => new Node(tag), hhmm: () => '10:00', postPanel: (name, m) => posted.push(m), closePanel() {}, registerPanel: (name, p) => { draw = p.draw; } };
  const document = { createTextNode: (s) => ({ nodeType: 3, data: String(s), childNodes: [] }), querySelectorAll: () => [], activeElement: null };
  vm.runInNewContext(fs.readFileSync(path.join(ROOT, 'media', 'shell', 'panels', 'pair.js'), 'utf8'), { window: { FaustianShell: S }, document, Node, HTMLInputElement: class {}, setTimeout: () => 0, setInterval: () => 0, clearInterval() {} });
  const methods = [
    { id: 'lan', name: 'Aynı Wi-Fi', state: 'hazır', ready: true, url: '192.168.1.2:47321', why: '' },
    { id: 'cloudflareQuick', name: 'Hızlı tünel', state: 'başlıyor', ready: false, url: '', why: TR.remoteNotYet },
  ];
  const page = (phone, link) => draw({ tab: 'phone', here: 'demo-air', busy: false, error: '', added: '', link, ask: null, paired: null, choice: { level: 'steer', accounts: ['*'], phones: 'ask', agents: false, askImportant: true }, accounts: [], phone: { on: true, expiresAt: 0, phones: 0, method: '', noWay: '', methods, ...phone }, access: { on: true, expiresAt: 0, hours: 12 } });
  const link = { text: 'ABCD-EFGH', qr: ['101', '010', '101'], expires: Date.now() + 60000 };

  let root = page({}, link);
  let rows = all(root, 'e-pr');
  const row = (name) => rows.find((r) => text(r).includes(name));
  check('the page lists Hepsi and every way as buttons', rows.length === 3 && rows.every((r) => r.tagName === 'button') && text(rows[0]).includes('Hepsi'), rows.map(text));
  check('Hepsi is shown picked at first', row('Hepsi').attrs['aria-pressed'] === 'true' && row('Hepsi').className.includes('pick'));
  check('a way that is not ready is shown but cannot be clicked', row('Hızlı tünel').disabled === true && !row('Hızlı tünel').on.click);
  check('...with its state and why', text(row('Hızlı tünel')).includes('başlıyor') && text(row('Hızlı tünel')).includes(TR.remoteNotYet) && row('Hızlı tünel').title === TR.remoteNotYet);
  row('Aynı Wi-Fi').on.click();
  check('clicking a ready way asks for it', JSON.stringify(posted.slice(-1)[0]) === '{"op":"method","method":"lan"}', posted);

  root = page({ method: 'lan' }, link);
  rows = all(root, 'e-pr');
  check('the picked way is shown pressed, Hepsi not', row('Aynı Wi-Fi').attrs['aria-pressed'] === 'true' && text(row('Aynı Wi-Fi')).includes('✓') && row('Hepsi').attrs['aria-pressed'] === 'false');
  const n = posted.length;
  row('Aynı Wi-Fi').on.click();
  check('clicking the way already picked asks nothing', posted.length === n);
  row('Hepsi').on.click();
  check('clicking Hepsi asks for every way', JSON.stringify(posted.slice(-1)[0]) === '{"op":"method","method":""}');

  const why = 'Hızlı tünel hazır değil, o yüzden okutulacak kod yok.';
  root = page({ method: 'cloudflareQuick', noWay: why }, null);
  rows = all(root, 'e-pr');
  check('a picked way that went down stays shown as picked', row('Hızlı tünel').attrs['aria-pressed'] === 'true');
  check('...the reason is shown instead of a QR code', all(root, 'e-nw').map(text).join() === why && text(all(root, 'code')[0]).includes('Yol hazır değil'), all(root, 'e-nw').map(text));
}

async function main() {
  try {
    await clientPart();
    await panelPart();
    pagePart();
  } catch (err) { check('no error', false, String(err && err.stack || err)); }
  const { passed, failed } = fakes.counts();
  console.log(`\nshell pair: ${passed} passed, ${failed} failed`);
  try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* still in use */ }
  process.exit(failed ? 1 : 0);
}

main();
