// What was left of the shell's pairing dialog and Computers page after the audit:
// 1. the hub ending a phone's question (approveDone: the phone left, or two minutes passed) takes
//    the six digits off the dialog and asks for a new code (client.js passes the question's id);
// 2. access with no end time (0 hours, or whenExpired 'pairing' after the time) is "süresiz", not a
//    clock time, in the dialog, on the Computers page and in the Computers sidebar;
// 3. the hub's refusals in the pairing and add flow are said in Turkish; an unknown one gets a
//    Turkish line with the hub's words in the tooltip;
// 4. the Computers page says why a phone's way is not up, in Turkish;
// 5. Bağlantı yolları on the Computers page: which ways are used (faustian.remote.methods, "auto"
//    kept), the named tunnel's hostname, and its token through the editor's secret box only;
// 6. the Computers sidebar's tooltip says a computer's last problem in words, not "socket hang up".
// Run: node test/pair-leftovers.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const vm = require('vm');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-pairleft-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const fakes = require('./fakes');
const { check, sleep, SOCK } = fakes;
const ROOT = path.join(__dirname, '..');
const TR = require('../i18n').tables().tr;
const cf = require('../remote/methods/cloudflare');
const NEVER = 8.64e15;

async function until(fn, ms = 2000) { for (let i = 0; i < ms / 20 && !fn(); i++) { await sleep(20); } return fn(); }
const way = (name, state, error = '') => ({ name, state, urls: state === 'ready' ? ['http://192.168.1.2:47321'] : [], error });

// ------------------------------------------------------------ 1. client.js: the question's id and its end

async function clientPart() {
  const src = fs.readFileSync(path.join(ROOT, 'remote', 'client.js'), 'utf8');
  const features = JSON.parse(/const NEEDS = (\[[^\]]*\])/.exec(src)[1].replace(/'/g, '"'));
  const hub = { got: [], sock: null };
  hub.send = (m) => { if (hub.sock) { hub.sock.write(JSON.stringify(m) + '\n'); } };
  const server = net.createServer((s) => {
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
      }
    });
    s.on('error', () => {});
  });
  fs.mkdirSync(path.dirname(SOCK), { recursive: true });
  await new Promise((resolve) => server.listen(SOCK, resolve));
  const win = await fakes.fakeWindow('Test');
  await until(() => hub.got.some((m) => m.t === 'hello'));
  const seen = [];
  win.remote.onPairing((e) => { seen.push(e); return true; });
  hub.send({ t: 'approve', id: 'q1', name: 'Pixel', compare: '482913' });
  await until(() => seen.length >= 1);
  check('the dialog is given the question\'s id with the phone\'s question', seen[0] && seen[0].approve && seen[0].approve.id === 'q1', seen[0]);
  seen[0].answer(true);
  await until(() => hub.got.some((m) => m.t === 'approveAnswer'));
  check('...and its answer goes back with that id', hub.got.find((m) => m.t === 'approveAnswer').id === 'q1');
  hub.send({ t: 'approveDone', id: 'q1' });
  await until(() => seen.length >= 2);
  check('the hub ending it reaches the dialog with the same id', seen[1] && seen[1].approveDone === 'q1', seen[1]);
  win.remote.stopPairing();
  server.close();
  if (hub.sock) { hub.sock.destroy(); }
}

// ------------------------------------------------------------ an editor's API for the panels

const ed = { settings: {}, updated: [], warnings: [], ran: [], clipboard: '' };
const Module = require('module');
const FAKE = path.join(__dirname, '__vscode_pair_leftovers__.js');
const realResolve = Module._resolveFilename;
const vscodeFake = {
  ConfigurationTarget: { Global: 1 },
  Uri: { parse: (s) => ({ toString: () => s }) },
  env: { clipboard: { writeText: async (t) => { ed.clipboard = t; }, readText: async () => ed.clipboard }, openExternal: async () => true },
  commands: { executeCommand: async (id) => { ed.ran.push(id); } },
  window: {
    showWarningMessage: async (text) => { ed.warnings.push(text); },
    showInformationMessage: async () => undefined,
    setStatusBarMessage: () => ({ dispose() {} }),
  },
  workspace: {
    getConfiguration: (section) => ({
      get: (key, d) => (ed.settings[`${section}.${key}`] !== undefined ? ed.settings[`${section}.${key}`] : d),
      update: async (key, value) => { ed.updated.push([`${section}.${key}`, value]); ed.settings[`${section}.${key}`] = value; },
    }),
  },
};

/** Loads a panel module over this file's editor stand-in (fakes.js has its own for the windows). */
function panelModule(rel) {
  Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : realResolve.call(this, request, ...rest); };
  require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: vscodeFake };
  for (const k of Object.keys(require.cache)) { if (k.includes(`${path.sep}shell${path.sep}panels${path.sep}`)) { delete require.cache[k]; } }
  return require(rel);
}

// ------------------------------------------------------------ the pages, in a stand-in document

function pageOf(file) {
  const text = (n) => (n.nodeType === 3 ? n.data : (n.childNodes || []).map(text).join(''));
  class Node {
    constructor(tag) { this.tagName = tag; this.childNodes = []; this.className = ''; this.attrs = {}; this.style = { setProperty() {} }; this.dataset = {}; this.on = {}; this.disabled = false; this.value = ''; this.title = ''; }
    get classList() { const n = this; return { add: (c) => { n.className = `${n.className} ${c}`.trim(); }, remove() {}, contains: (c) => n.className.split(/\s+/).includes(c) }; }
    set textContent(s) { this.childNodes = [{ nodeType: 3, data: String(s), childNodes: [] }]; }
    get textContent() { return text(this); }
    append(...kids) { for (const k of kids) { if (k) { this.childNodes.push(typeof k === 'string' ? { nodeType: 3, data: k, childNodes: [] } : k); } } }
    addEventListener(type, fn) { this.on[type] = fn; }
    setAttribute(k, v) { this.attrs[k] = v; }
    querySelectorAll(sel) { const out = []; const walk = (n) => { (n.childNodes || []).forEach((k) => { if (k.tagName === sel) { out.push(k); } walk(k); }); }; walk(this); return out; }
    querySelector() { return null; }
    replaceWith() {}
    focus() {}
    get isConnected() { return false; }
  }
  const all = (n, cls, out = []) => { if (n.className && n.className.split(/\s+/).includes(cls)) { out.push(n); } (n.childNodes || []).forEach((k) => all(k, cls, out)); return out; };
  const el = (tag, cls, t) => { const e = new Node(tag); if (cls) { e.className = cls; } if (t != null) { e.textContent = String(t); } return e; };
  const posted = [];
  let panel = null;
  const S = { el, svg: (tag) => new Node(tag), hhmm: () => '03:00', av: () => new Node('span'), postPanel: (name, m) => posted.push(m), closePanel() {}, registerPanel: (name, p) => { panel = p; } };
  const document = { createTextNode: (s) => ({ nodeType: 3, data: String(s), childNodes: [] }), querySelectorAll: () => [], activeElement: null };
  vm.runInNewContext(fs.readFileSync(path.join(ROOT, 'media', 'shell', 'panels', file), 'utf8'), { window: { FaustianShell: S }, document, Node, HTMLInputElement: class {}, setTimeout: () => 0, setInterval: () => 0, clearInterval() {} });
  return { draw: (d) => panel.draw(d), posted, all, text };
}

// ------------------------------------------------------------ the pairing dialog

async function pairPart() {
  const pair = panelModule('../shell/panels/pair');
  let provider = null;
  let hook = null;
  const asked = [];
  let status = { on: true, expiresAt: NEVER, methods: [way('lan', 'ready')], phones: 1 };
  let machineReply = { ok: false, error: 'the pairing link was used already, has expired, or is wrong' };
  const requests = [];
  const part = { hooks: {}, request: async (op, args) => { requests.push({ op, args }); return machineReply; } };
  const remote = {
    onPairing: (fn) => { hook = fn; }, stopPairing: () => { hook = null; },
    pair: async () => { asked.push('pair'); }, pairWith: async (m) => { asked.push(`with:${m}`); },
    statusNow: () => status, onStatus: () => {},
  };
  let access = { on: true, expiresAt: NEVER };
  const ui = { state: () => ({ name: 'demo-air', access, list: [] }), machinesPart: () => part, settings: () => ({ expiryHours: 0 }) };
  const shell = { layer: 'pair', registerPanel: (n, p) => { provider = p; }, refresh: () => {}, openLayer: () => {}, closeLayer: () => {} };
  pair.register(shell, { accounts: () => [], log: () => {}, machinesui: ui, remote });
  const send = async (m) => { provider.onMessage(m); await sleep(15); };

  // ---- 1. the hub ends the phone's question
  provider.opened('phone');
  await sleep(10);
  hook({ link: 'https://page.example/remote/#c=FIRST', expires: Date.now() + 120000, method: '' });
  const answers = [];
  hook({ approve: { id: 'q1', name: 'Pixel', compare: '482913' }, answer: (ok) => answers.push(ok) });
  check('the phone\'s six digits are shown', provider.data().ask && provider.data().ask.digits === '482913');
  hook({ approveDone: 'other' });
  check('the end of another question leaves them', provider.data().ask && provider.data().ask.digits === '482913');
  const before = asked.length;
  hook({ approveDone: 'q1' });
  await sleep(10);
  let d = provider.data();
  check('the hub ending this question takes the digits off the dialog', d.ask === null, d.ask);
  check('...the used code is not shown again', d.link === null);
  check('...and a new code is asked for, for the way chosen', asked.length === before + 1 && asked[asked.length - 1] === 'with:', asked);
  hook({ link: 'https://page.example/remote/#c=SECOND', expires: Date.now() + 120000, method: '' });
  check('...so the dialog is back at its QR code', provider.data().link && provider.data().link.qr.length > 20 && provider.data().ask === null);
  check('no answer was sent for the question the hub ended', answers.length === 0, answers);
  // A computer's question is not the phone's: approveDone leaves it.
  provider.onMessage({ op: 'tab', tab: 'computer' });
  await sleep(15);
  part.hooks.pair({ name: 'Desk', compare: '111222', side: 'target' }, async () => {});
  hook({ approveDone: 'q1' });
  check('the end of a phone\'s question leaves a computer\'s digits', provider.data().ask && provider.data().ask.who === 'computer');
  provider.closed();

  // ---- 2. no end time
  provider.opened('phone');
  await sleep(10);
  d = provider.data();
  check('phone access with no end time (8.64e15) has no end time for the page', d.phone.on && d.phone.expiresAt === null, d.phone);
  check('computer access with no end time has none either', d.access.on && d.access.expiresAt === null, d.access);
  check('0 hours stays 0 for the footer (not 12)', d.access.hours === 0, d.access);
  status = { ...status, expiresAt: 0 };
  check('an expiresAt of 0 while on is no end time too', provider.data().phone.expiresAt === null);
  const soon = Date.now() + 3600000;
  status = { ...status, expiresAt: soon };
  access = { on: true, expiresAt: soon };
  check('a real end time is kept', provider.data().phone.expiresAt === soon && provider.data().access.expiresAt === soon);
  provider.closed();

  const page = pageOf('pair.js');
  const base = { tab: 'phone', here: 'demo-air', busy: false, error: '', errorRaw: '', added: '', link: null, ask: null, paired: null, choice: { level: 'steer', accounts: ['*'], phones: 'ask', agents: false, askImportant: true }, accounts: [], phone: { on: true, expiresAt: null, phones: 1, method: '', noWay: '', methods: [] }, access: { on: true, expiresAt: null, hours: 0 } };
  let root = page.draw(base);
  let all = page.text(root);
  check('the dialog says phone access is open with no end ("Süresiz açık")', all.includes('Süresiz açık · 1 telefon bağlı') && !all.includes('’e kadar'), all);
  check('...and so does its footer', page.text(page.all(root, 'e-ft2')[0]).includes('süresiz açık'), page.text(page.all(root, 'e-ft2')[0]));
  root = page.draw({ ...base, phone: { ...base.phone, expiresAt: soon }, access: { ...base.access, expiresAt: soon } });
  all = page.text(root);
  check('a real end time is still a clock time', all.includes('Açık 03:00’e kadar') && page.text(page.all(root, 'e-ft2')[0]).includes('03:00’e kadar açık'), all);
  root = page.draw({ ...base, tab: 'computer', access: { on: false, expiresAt: null, hours: 0 } });
  check('access turned off with 0 hours says it stays open with no end', page.text(page.all(root, 'e-ft2')[0]).includes('süresiz açık kalır'), page.text(page.all(root, 'e-ft2')[0]));

  // ---- 3. the hub's refusals in Turkish
  const peers = fs.readFileSync(path.join(ROOT, 'remote', 'peers.js'), 'utf8');
  const flow = peers.slice(peers.indexOf('async function addByLink'), peers.indexOf('// ------------------------------------------------------------ messages on a link'));
  const thrown = new Set();
  for (const m of flow.matchAll(/(?:new Error\(|lastError = |fail\()'((?:[^'\\]|\\.)+)'/g)) { thrown.add(m[1].replace(/\\'/g, '\'')); }
  for (const line of flow.split('\n').filter((l) => l.includes('throw new Error(e ==='))) { for (const m of line.matchAll(/\? '([^']+)' :/g)) { thrown.add(m[1]); } }
  for (const m of peers.matchAll(/pairingWith\.fail\(m\.by === 'target' \? '([^']+)' : '([^']+)'\)/g)) { thrown.add(m[1]); thrown.add(m[2]); }
  thrown.add('this reconnect link is not for a computer paired here');
  thrown.add('the connection closed');
  for (const w of ['timed out', 'bad address', 'not a WebSocket', 'refused (403)', 'connect ECONNREFUSED 10.0.0.2:47321', 'getaddrinfo ENOTFOUND desk.local', 'socket hang up', 'no computer named Desk (see faustian machines)', 'no such computer', 'Faustian\'s hub is not running; try again in a moment.']) { thrown.add(w); }
  check('the refusals of the pairing flow were found in peers.js', thrown.size >= 20 && thrown.has('already paired with that computer') && thrown.has('that computer does not accept computers now'), [...thrown]);
  const unknownLine = pair.refusal('zzz unknown zzz').text;
  const untranslated = [...thrown].filter((e) => { const r = pair.refusal(e); return r.raw || r.text === unknownLine; });
  check('every refusal of the pairing and add flow is said in Turkish', untranslated.length === 0, untranslated.map((e) => [e, pair.refusal(e)]));
  check('a used, expired or wrong link says what to do', /Link kullanılmış, süresi dolmuş ya da yanlış/.test(pair.refusal('the pairing link was used already, has expired, or is wrong').text));
  check('"already paired" is said in Turkish', /zaten eşlisin/.test(pair.refusal('already paired with that computer').text) && pair.refusal('that computer is already paired with this one').text === pair.refusal('already paired with that computer').text);
  check('"does not accept computers now" is said in Turkish', /şu an bilgisayar kabul etmiyor/.test(pair.refusal('that computer does not accept computers now').text));
  const odd = pair.refusal('Something odd happened');
  check('an unknown refusal gets a Turkish line, with the hub\'s words for the tooltip', /^Eşleşmedi/.test(odd.text) && odd.raw === 'Something odd happened', odd);
  check('Faustian\'s own Turkish words stay as they are', pair.refusal(TR.mcNoHub).text === TR.mcNoHub && !pair.refusal(TR.mcNoHub).raw);

  provider.opened('add');
  await sleep(10);
  await send({ op: 'add', link: 'faustian-pair:ws%3A%2F%2F10.0.0.2%3A1#c=x&h=y' });
  d = provider.data();
  check('Link ile ekle: a used link is said in Turkish, not in the hub\'s English', /^Link kullanılmış/.test(d.error) && d.errorRaw === '' && !/used already/.test(JSON.stringify(d)), d.error);
  machineReply = { ok: false, error: 'that computer does not accept computers now' };
  await send({ op: 'add', link: 'faustian-pair:ws%3A%2F%2F10.0.0.2%3A1#c=x&h=y' });
  check('...a computer not accepting now, too', /şu an bilgisayar kabul etmiyor/.test(provider.data().error), provider.data().error);
  machineReply = { ok: false, error: 'a brand new refusal' };
  await send({ op: 'add', link: 'faustian-pair:ws%3A%2F%2F10.0.0.2%3A1#c=x&h=y' });
  d = provider.data();
  check('...an unknown one is a Turkish line, the hub\'s words in errorRaw', /^Eşleşmedi/.test(d.error) && d.errorRaw === 'a brand new refusal', d);
  machineReply = { ok: false };
  await send({ op: 'add', link: 'faustian-pair:ws%3A%2F%2F10.0.0.2%3A1#h=y&l=mabcdefghij' });
  check('...a reconnect that did not get through says so', /^Yeniden bağlanılamadı/.test(provider.data().error), provider.data().error);
  provider.closed();
  machineReply = { ok: false, error: 'only your own computers can be paired for now' };
  provider.opened('computer');
  await sleep(15);
  check('the Bilgisayar tab\'s link refused is said in Turkish', /yalnız kendi bilgisayarların/.test(provider.data().error), provider.data().error);
  provider.closed();

  root = page.draw({ ...base, tab: 'add', error: 'Eşleşmedi: beklenmeyen bir hata. Ayrıntı için üzerine gel.', errorRaw: 'a brand new refusal' });
  const err = page.all(root, 'e-err')[0];
  check('the page shows the Turkish line, with the hub\'s words only in its tooltip', err && page.text(err).startsWith('Eşleşmedi') && err.title === 'a brand new refusal', err && err.title);

  // ---- 4. a way's reason, the named tunnel's and the port's included
  check('a named tunnel without hostname and token says what it needs', /adres \(hostname\) ve bir anahtar \(token\)/.test(pair.methodWhy(way('cloudflareNamed', 'failed', 'set a hostname and a token for the named tunnel'))) && !pair.methodRaw(way('cloudflareNamed', 'failed', 'set a hostname and a token for the named tunnel')));
  check('a taken port is said in Turkish', /portu/.test(pair.methodWhy(way('lan', 'failed', 'ports 47321-47330 are in use'))));
  check('Cloudflare not publishing the address is said in Turkish', pair.methodWhy(way('cloudflareQuick', 'starting', cf.NOT_PUBLISHED)) === TR.remoteNotPublished);
  check('cloudflared missing is said in Turkish', /cloudflared kurulu değil/.test(pair.methodWhy(way('cloudflareQuick', 'failed', 'cloudflared is not installed'))));
}

// ------------------------------------------------------------ the Computers page

async function computersPart() {
  const computers = panelModule('../shell/panels/computers');
  let provider = null;
  let refreshed = 0;
  let status = { on: true, expiresAt: NEVER, phones: 0, methods: [way('lan', 'failed', 'ports 47321-47330 are in use'), way('cloudflareQuick', 'starting', cf.NOT_PUBLISHED), way('cloudflareNamed', 'failed', 'set a hostname and a token for the named tunnel'), way('cloudflareNamed2', 'failed', 'a strange thing')] };
  let tokenAsked = 0;
  const remote = { statusNow: () => status, onStatus: () => {}, setNamedToken: async () => { tokenAsked++; } };
  const ui = { state: () => ({ name: 'demo-air', access: { on: true, expiresAt: NEVER }, list: [] }), machinesPart: () => null, phonesNow: () => [], onAction: async () => {}, settings: () => ({ expiryHours: 0 }) };
  const shell = { layer: 'computers', registerPanel: (n, p) => { provider = p; }, refresh: () => { refreshed++; }, openLayer: () => {}, closeLayer: () => {} };
  computers.register(shell, { log: () => {}, machinesui: ui, remote, sessions: () => [] });
  const send = async (m) => { provider.onMessage(m); await sleep(15); };

  let d = provider.data();
  check('computer access with no end time has no end time for the page', d.here.access.on && d.here.access.expiresAt === null, d.here.access);
  check('phone access with no end time has none either', d.here.phone.expiresAt === null, d.here.phone);
  const m = (name) => d.here.phone.methods.find((x) => x.name === name);
  check('a way that failed says why in Turkish: the port taken', /portu/.test(m('lan').why), m('lan'));
  check('...Cloudflare not publishing the address, with the pairing dialog\'s words', m('cloudflareQuick').why === TR.remoteNotPublished, m('cloudflareQuick'));
  check('...the named tunnel needing a hostname and a token', /hostname.*token/.test(m('cloudflareNamed').why), m('cloudflareNamed'));
  check('...an unknown one in Turkish, the hub\'s words kept for the tooltip', /^Açılamadı/.test(m('cloudflareNamed2').why) && m('cloudflareNamed2').raw === 'a strange thing', m('cloudflareNamed2'));
  check('the page is not given the hub\'s English for known reasons', !JSON.stringify(d.here.phone).includes('are in use') && !JSON.stringify(d.here.phone).includes('set a hostname'));

  // ---- 5. Bağlantı yolları
  check('with no setting, the ways are "auto": Same Wi-Fi on, the named tunnel off', d.here.ways.auto === true && d.here.ways.on.lan === true && d.here.ways.on.cloudflareNamed === false, d.here.ways);
  check('the named tunnel\'s hostname is empty at first', d.here.ways.hostname === '');
  ed.settings['faustian.remote.methods'] = ['auto'];
  await send({ op: 'way', name: 'cloudflareNamed', on: true });
  const quick = !!cf.find();
  check('turning on the named tunnel while auto writes the ways auto used, plus it', JSON.stringify(ed.settings['faustian.remote.methods']) === JSON.stringify(['lan', ...(quick ? ['cloudflareQuick'] : []), 'cloudflareNamed']), ed.settings['faustian.remote.methods']);
  d = provider.data();
  check('...and the page shows them, auto off', d.here.ways.auto === false && d.here.ways.on.cloudflareNamed && d.here.ways.on.lan, d.here.ways);
  await send({ op: 'way', name: 'lan', on: false });
  check('turning off Same Wi-Fi leaves the others', JSON.stringify(ed.settings['faustian.remote.methods']) === JSON.stringify([...(quick ? ['cloudflareQuick'] : []), 'cloudflareNamed']), ed.settings['faustian.remote.methods']);
  ed.settings['faustian.remote.methods'] = ['cloudflareNamed'];
  const warned = ed.warnings.length;
  await send({ op: 'way', name: 'cloudflareNamed', on: false });
  check('the last way cannot be turned off: it says why, and the setting stays', JSON.stringify(ed.settings['faustian.remote.methods']) === '["cloudflareNamed"]' && ed.warnings.length === warned + 1 && /En az bir/.test(ed.warnings[ed.warnings.length - 1]), ed.warnings);
  await send({ op: 'way', name: 'auto', on: true });
  check('Otomatik on writes "auto" alone', JSON.stringify(ed.settings['faustian.remote.methods']) === '["auto"]');
  await send({ op: 'way', name: 'auto', on: false });
  check('Otomatik off writes out the ways auto used', JSON.stringify(ed.settings['faustian.remote.methods']) === JSON.stringify(['lan', ...(quick ? ['cloudflareQuick'] : [])]), ed.settings['faustian.remote.methods']);
  const n = ed.updated.length;
  await send({ op: 'way', name: 'everything', on: true });
  check('an unknown way writes nothing', ed.updated.length === n);

  await send({ op: 'hostname', value: ' https://Tunnel.Example.com/path ' });
  check('the hostname is kept without scheme and path', ed.settings['faustian.remote.namedTunnelHostname'] === 'tunnel.example.com', ed.settings['faustian.remote.namedTunnelHostname']);
  check('...and shown on the page', provider.data().here.ways.hostname === 'tunnel.example.com');
  const w2 = ed.warnings.length;
  await send({ op: 'hostname', value: 'not a host name' });
  check('a hostname that is not one is refused in Turkish, the setting stays', ed.settings['faustian.remote.namedTunnelHostname'] === 'tunnel.example.com' && ed.warnings.length === w2 + 1 && /adres değil/.test(ed.warnings[ed.warnings.length - 1]));
  await send({ op: 'hostname', value: '' });
  check('an empty hostname clears it', ed.settings['faustian.remote.namedTunnelHostname'] === '');
  check('hostnameOf: names with dots only', computers.hostnameOf('a.b') === 'a.b' && computers.hostnameOf('localhost') === null && computers.hostnameOf('-x.com') === null);

  await send({ op: 'namedToken' });
  check('Token gir asks for the token in the editor\'s secret box', tokenAsked === 1);
  check('the token is never written to the settings', !Object.keys(ed.settings).some((k) => /token/i.test(k)) && !ed.updated.some(([k]) => /token/i.test(k)), ed.updated);
  check('...nor given to the page', !/token/i.test(Object.keys(provider.data().here.ways).join()));

  // The page
  const page = pageOf('computers.js');
  d = provider.data();
  let root = page.draw(d);
  let all = page.text(root);
  check('the page says computer access is open with no end', all.includes('Bilgisayar erişimi süresiz açık') && !all.includes('\'e kadar'), all.slice(0, 200));
  const whys = page.all(root, 'm-why');
  check('the page lists why each way is down, in Turkish', whys.length === 1 && page.text(whys[0]).includes('Aynı Wi-Fi: ') && page.text(whys[0]).includes(TR.remoteNotPublished), whys.map(page.text));
  const rawRow = whys[0].childNodes.find((r) => page.text(r).startsWith('cloudflareNamed2'));
  check('...the hub\'s words only in the tooltip of the one without Turkish words', rawRow && rawRow.title === 'a strange thing', rawRow && rawRow.title);
  const ways = page.all(root, 'm-ways')[0];
  check('Bağlantı yolları is on this computer\'s view', !!ways && all.includes('Bağlantı yolları'));
  const switches = page.all(ways, 's-tg');
  check('...with Otomatik, Aynı Wi-Fi, Hızlı tünel and Adlı tünel as checkboxes', switches.length === 4 && switches.every((s) => s.attrs.role === 'checkbox') && ['Otomatik', 'Aynı Wi-Fi', 'Hızlı tünel', 'Adlı tünel'].every((t) => page.text(ways).includes(t)), switches.map((s) => s.attrs['aria-label']));
  const named = switches.find((s) => s.attrs['aria-label'] === 'Adlı tünel');
  named.on.click();
  check('...clicking one asks to change that way', JSON.stringify(page.posted.slice(-1)[0]) === JSON.stringify({ op: 'way', name: 'cloudflareNamed', on: !d.here.ways.on.cloudflareNamed }), page.posted.slice(-1));
  const form = page.all(ways, 'm-named')[0];
  const input = form.querySelectorAll('input')[0];
  input.value = 'tunnel.example.com';
  form.on.submit({ preventDefault() {} });
  check('...the hostname field saves what is typed', JSON.stringify(page.posted.slice(-1)[0]) === '{"op":"hostname","value":"tunnel.example.com"}', page.posted.slice(-1));
  const tokenBtn = form.querySelectorAll('button').find((b) => page.text(b) === 'Token gir');
  tokenBtn.on.click();
  check('...Token gir asks the extension, with no field for the token on the page', JSON.stringify(page.posted.slice(-1)[0]) === '{"op":"namedToken"}' && form.querySelectorAll('input').length === 1);
  status = { on: false, methods: [], phones: 0 };
  root = page.draw(provider.data());
  check('with phone access off there are no reasons to list', page.all(root, 'm-why').length === 0);
  void refreshed;
}

// ------------------------------------------------------------ 6. the Computers sidebar

function treePart() {
  const base = require('../i18n');
  const { model } = require('../computerstree');
  const when = (ms) => (ms && ms < NEVER ? `T${ms}` : '');
  const server = { id: 's1', name: 'Server', owner: 'self', online: false, lastSeen: 100, error: 'socket hang up', grants: { level: 'none' }, theirGrants: { level: 'see' }, chats: [] };
  const odd = { ...server, id: 's2', name: 'Odd', error: 'Something odd happened' };
  base.setLanguage('tr');
  let rows = model({ name: 'Laptop', access: { on: true, expiresAt: NEVER }, list: [server, odd], phones: [] }, { t: base.t, when });
  check('the sidebar says "bağlantı koptu", not "socket hang up"', rows[1].tooltip.includes('son sorun: bağlantı koptu') && !rows[1].tooltip.includes('socket hang up'), rows[1].tooltip);
  check('...an unknown problem is not shown in English either', rows[2].tooltip.includes('son sorun: bilinmeyen bir hata') && !rows[2].tooltip.includes('odd'), rows[2].tooltip);
  check('computer access with no end time is "süresiz", not an empty time', rows[0].description.endsWith('erişim süresiz açık') && rows[0].tooltip.includes('süresiz'), rows[0]);
  base.setLanguage('en');
  rows = model({ name: 'Laptop', access: { on: true, expiresAt: NEVER }, list: [server], phones: [] }, { t: base.t, when });
  check('in English: words too, not the socket\'s', rows[1].tooltip.includes('last problem: the connection dropped') && rows[0].description.endsWith('access on, no end time'), [rows[0].description, rows[1].tooltip]);
  const words = require('../i18n-machines');
  const missing = Object.keys(words.en).filter((k) => /^mcWhy\.|EverTip|OnEver/.test(k) && !words.tr[k]);
  check('every new word is there in Turkish', missing.length === 0, missing);
}

async function main() {
  try {
    await clientPart();
    await pairPart();
    await computersPart();
    treePart();
  } catch (err) { check('no error', false, String(err && err.stack || err)); }
  const { passed, failed } = fakes.counts();
  console.log(`\npair leftovers: ${passed} passed, ${failed} failed`);
  try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* still in use */ }
  process.exit(failed ? 1 : 0);
}

main();
