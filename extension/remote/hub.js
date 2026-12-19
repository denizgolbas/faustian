// The phone access hub: one small process for every Faustian window on this computer.
// It owns the phone page, the connection methods (Same Wi-Fi, Cloudflare tunnels), the paired
// devices and pairing. Windows connect over a local socket (~/.faustian/remote/hub.sock) and
// register their chats; phones connect over a WebSocket, and everything after the handshake is
// encrypted end to end (see remote/crypto.js). Run with the editor's own Node:
// ELECTRON_RUN_AS_NODE=1 <editor> hub.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const http = require('http');
const path = require('path');
const crypto = require('crypto');
const { spawn } = require('child_process');
const ws = require('./ws');
const c = require('./crypto');
const lan = require('./methods/lan');
const cloudflare = require('./methods/cloudflare');

const DIR = path.join(os.homedir(), '.faustian', 'remote');
const SOCK = path.join(DIR, 'hub.sock');
const MEDIA = path.join(__dirname, '..', 'media');
const CHAT_ASSETS = new Set(['chat.js', 'chat.css', 'md.js', 'steps.js', 'steps.css']);
const PAIR_FOR = 2 * 60 * 1000;
const IDLE_EXIT = 5 * 60 * 1000;
const POSTABLE = new Set(['send', 'cancel', 'decide', 'option', 'unqueue', 'steerQueued', 'autoApprove', 'signin', 'link', 'mcpRefresh']);
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.webmanifest': 'application/manifest+json', '.png': 'image/png', '.svg': 'image/svg+xml' };

fs.mkdirSync(DIR, { recursive: true, mode: 0o700 });

function log(what, data) {
  try { fs.appendFileSync(path.join(DIR, 'hub.log'), `${new Date().toISOString()} ${what}${data ? ' ' + JSON.stringify(data) : ''}\n`, { mode: 0o600 }); } catch { /* ignore */ }
}

function readJson(file, fallback) { try { return JSON.parse(fs.readFileSync(path.join(DIR, file), 'utf8')); } catch { return fallback; } }
function writeJson(file, value) {
  const full = path.join(DIR, file);
  fs.writeFileSync(`${full}.tmp`, JSON.stringify(value, null, 2), { mode: 0o600 });
  fs.renameSync(`${full}.tmp`, full);
}

// The computer's key: made once, kept owner-only.
let key = readJson('key.json', null);
if (!key || !key.priv) { key = c.newKeyPair(); writeJson('key.json', key); }
const hubPub = c.unb64(key.pub);
const hubFingerprint = c.fingerprint(hubPub);

let devices = readJson('devices.json', []);
const saveDevices = () => writeJson('devices.json', devices);

/** @type {Map<string, {conn: net.Socket, id: string, label: string, chats: object[], follows: Map<string, number>, pending: Map<string, Function>}>} */
const windows = new Map();
/** @type {Set<{conn: any, device: object|null, channel: any, follows: Set<string>, authed: boolean, posts: number[]}>} */
const phones = new Set();
let config = { methods: ['auto'], lanPort: 47321, expiresAt: Date.now() + 12 * 3600 * 1000, pageUrl: '', keepAwake: true, namedHostname: '', namedToken: '' };
let pairing = null; // { code, expires }
const approvals = new Map(); // id -> { phone, resolve }
const methods = new Map(); // name -> { handle, state, urls, error }
let localServer = null;
let localPort = 0;

// ---------------------------------------------------------------- windows

function toWindow(win, msg) { try { win.conn.write(JSON.stringify(msg) + '\n'); } catch { /* gone */ } }
function toWindows(msg) { for (const win of windows.values()) { toWindow(win, msg); } }

/** Asks a window something and waits for its reply. */
function ask(win, msg, timeout = 20000) {
  return new Promise((resolve) => {
    const id = crypto.randomBytes(8).toString('hex');
    const timer = setTimeout(() => { win.pending.delete(id); resolve({ ok: false, error: 'the window did not answer' }); }, timeout);
    win.pending.set(id, (reply) => { clearTimeout(timer); resolve(reply); });
    toWindow(win, { ...msg, t: 'request', id });
  });
}

function onWindowMessage(win, m) {
  switch (m.t) {
    case 'hello': win.label = String(m.label || ''); win.strings = m.strings || null; broadcastChats(); sendStatus(win); break;
    case 'config': applyConfig(m.config); break;
    case 'chats': win.chats = Array.isArray(m.list) ? m.list : []; broadcastChats(); break;
    case 'update': {
      const chatKey = `${win.id}:${m.chat}`;
      for (const phone of phones) { if (phone.authed && phone.follows.has(chatKey)) { sendPhone(phone, { t: 'update', chat: chatKey, msg: m.msg }); } }
      break;
    }
    case 'reply': { const done = win.pending.get(m.id); if (done) { win.pending.delete(m.id); done(m); } break; }
    case 'pairStart': {
      pairing = { code: crypto.randomBytes(16).toString('base64url'), expires: Date.now() + PAIR_FOR, window: win.id };
      toWindow(win, { t: 'pairing', link: pairingLink(), expires: pairing.expires });
      log('pairing started', { window: win.id });
      break;
    }
    case 'approveAnswer': { const a = approvals.get(m.id); if (a) { approvals.delete(m.id); a.resolve(!!m.ok); } break; }
    case 'devices': toWindow(win, { t: 'devices', list: devices.map(({ id, name, created, lastSeen }) => ({ id, name, created, lastSeen, online: [...phones].some((p) => p.authed && p.device && p.device.id === id) })) }); break;
    case 'revoke': revoke(m.device); break;
    case 'off': turnOff('turned off'); break;
    case 'status': sendStatus(win); break;
    default:
  }
}

function sendStatus(win) {
  const status = {
    t: 'status',
    on: true,
    methods: [...methods.entries()].map(([name, x]) => ({ name, state: x.state, urls: x.urls || [], error: x.error || '' })),
    phones: [...phones].filter((p) => p.authed).length,
    expiresAt: config.expiresAt,
    addresses: addresses(),
  };
  if (win) { toWindow(win, status); } else { toWindows(status); }
}

// ---------------------------------------------------------------- methods

function wantedMethods() {
  const list = Array.isArray(config.methods) ? config.methods : ['auto'];
  if (list.includes('auto')) { return new Set(['lan', ...(cloudflare.find() ? ['cloudflareQuick'] : [])]); }
  return new Set(list.filter((m) => ['lan', 'cloudflareQuick', 'cloudflareNamed'].includes(m)));
}

function applyConfig(next) {
  if (!next) { return; }
  const before = JSON.stringify([config.methods, config.lanPort, config.namedHostname, config.namedToken]);
  config = { ...config, ...next };
  if (Date.now() > config.expiresAt) { turnOff('expired'); return; }
  if (before !== JSON.stringify([config.methods, config.lanPort, config.namedHostname, config.namedToken])) { syncMethods(true); } else { syncMethods(false); }
  sendStatus();
}

function setMethod(name, change) {
  const entry = methods.get(name);
  if (!entry) { return; }
  Object.assign(entry, change);
  sendStatus();
  // A changed address goes to every phone at once, so they can follow it.
  for (const phone of phones) { if (phone.authed) { sendPhone(phone, { t: 'addresses', list: addresses() }); } }
}

function syncMethods(restart) {
  const want = wantedMethods();
  for (const [name, entry] of methods) {
    if (restart || !want.has(name)) { entry.handle.stop(); methods.delete(name); }
  }
  for (const name of want) {
    if (methods.has(name)) { continue; }
    const entry = { state: 'starting', urls: [], error: '' };
    methods.set(name, entry);
    const update = (u) => setMethod(name, { state: u.state, error: u.error || '', urls: u.urls || (u.url ? [u.url] : entry.urls) });
    if (name === 'lan') { entry.handle = lan.serve({ port: config.lanPort, handle: serveHttp, upgrade: onUpgrade, update, log }); }
    if (name === 'cloudflareQuick') { entry.handle = cloudflare.tunnel('quick', { port: localPort, update, log }); }
    if (name === 'cloudflareNamed') {
      if (!config.namedToken || !config.namedHostname) { entry.handle = { stop() {} }; update({ state: 'failed', error: 'set a hostname and a token for the named tunnel' }); continue; }
      entry.handle = cloudflare.tunnel('named', { port: localPort, token: config.namedToken, hostname: config.namedHostname, update, log });
    }
  }
}

/** Every address a phone can use now, fastest first: the local network, then tunnels. */
function addresses() {
  const order = ['lan', 'cloudflareNamed', 'cloudflareQuick'];
  return order.flatMap((name) => { const m = methods.get(name); return m && m.state === 'ready' ? m.urls : []; });
}

/** The page a pairing QR code opens: the hub's own page, or the fixed web page when a tunnel is up. */
function pairingLink() {
  const list = addresses();
  const tunnel = list.find((u) => u.startsWith('https://'));
  const base = tunnel && config.pageUrl ? config.pageUrl : `${list[0] || `http://127.0.0.1:${localPort}`}/remote/`;
  return `${base}#a=${list.map(encodeURIComponent).join(',')}&c=${pairing ? pairing.code : ''}&h=${hubFingerprint}`;
}

// ---------------------------------------------------------------- HTTP

function securityHeaders(res, type) {
  res.setHeader('Content-Type', type);
  res.setHeader('X-Content-Type-Options', 'nosniff');
  res.setHeader('Referrer-Policy', 'no-referrer');
  res.setHeader('Cache-Control', 'no-cache');
  res.setHeader('Content-Security-Policy', "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' http: https: ws: wss:; frame-src 'self'; base-uri 'none'; form-action 'none'");
}

function serveHttp(req, res) {
  const url = new URL(req.url, 'http://x');
  if (req.method !== 'GET') { res.writeHead(405); res.end(); return; }
  if (url.pathname === '/' || url.pathname === '/remote') { res.writeHead(302, { Location: '/remote/' }); res.end(); return; }
  if (url.pathname === '/k') {
    securityHeaders(res, 'application/json');
    // The phone page may come from the fixed web page and ask here across origins; only the public key is given.
    res.setHeader('Access-Control-Allow-Origin', '*');
    res.end(JSON.stringify({ pub: key.pub, computer: os.hostname().replace(/\.local$/, '') }));
    return;
  }
  let file = null;
  const m = /^\/remote\/(chat\/)?([\w.-]*)$/.exec(url.pathname);
  if (m && m[1] && CHAT_ASSETS.has(m[2])) { file = path.join(MEDIA, m[2]); }
  else if (m && !m[1]) { const name = m[2] || 'index.html'; if (!name.startsWith('.')) { file = path.join(MEDIA, 'remote', name); } }
  if (!file || !fs.existsSync(file) || !fs.statSync(file).isFile()) { res.writeHead(404); res.end(); return; }
  securityHeaders(res, TYPES[path.extname(file)] || 'application/octet-stream');
  fs.createReadStream(file).pipe(res);
}

function onUpgrade(req, socket) {
  if (new URL(req.url, 'http://x').pathname !== '/ws') { socket.destroy(); return; }
  const conn = ws.accept(req, socket);
  if (conn) { onPhone(conn); }
}

// ---------------------------------------------------------------- phones

function sendPhone(phone, msg) { if (phone.channel) { phone.conn.send(JSON.stringify(phone.channel.wrap(msg))); } }

function onPhone(conn) {
  const phone = { conn, device: null, channel: null, follows: new Set(), authed: false, posts: [], phoneNonce: null };
  phones.add(phone);
  let first = true;
  conn.on('message', async (text) => {
    let frame;
    try { frame = JSON.parse(text); } catch { conn.close(1003); return; }
    if (first) { first = false; await handshake(phone, frame); return; }
    const m = phone.channel && phone.channel.unwrap(frame);
    if (!m) { log('phone message refused', { device: phone.device && phone.device.id }); conn.close(1008); return; }
    if (!phone.authed) {
      if (m.t !== 'auth') { conn.close(1008); return; }
      phone.authed = true;
      phone.device.lastSeen = Date.now();
      saveDevices();
      log('phone connected', { device: phone.device.id });
      keepAwake();
      sendPhone(phone, { t: 'ready', device: phone.device.id, computer: os.hostname().replace(/\.local$/, ''), addresses: addresses(), strings: firstStrings() });
      sendPhone(phone, { t: 'chats', list: allChats() });
      sendStatus();
      return;
    }
    onPhoneMessage(phone, m).catch((err) => sendPhone(phone, { t: 'reply', id: m.id, ok: false, error: err.message }));
  });
  conn.on('close', () => {
    phones.delete(phone);
    for (const chatKey of phone.follows) { unfollow(chatKey); }
    if (phone.authed) { log('phone disconnected', { device: phone.device.id }); sendStatus(); }
  });
}

async function handshake(phone, f) {
  const { conn } = phone;
  try {
    if (f.v !== 1) { throw new Error('version'); }
    const phoneNonce = c.unb64(f.n || '');
    if (phoneNonce.length !== 16) { throw new Error('nonce'); }
    let device;
    if (f.t === 'hello') {
      device = devices.find((d) => d.id === f.device);
      if (!device) { conn.send(JSON.stringify({ t: 'error', e: 'unknown-device' })); conn.close(1008); return; }
    } else if (f.t === 'pair') {
      const devicePub = c.unb64(f.pub || '');
      if (devicePub.length !== 32) { throw new Error('key'); }
      const body = c.openPairing(key.priv, devicePub, phoneNonce, c.unb64(f.box || ''));
      const given = Buffer.from(String((body && body.code) || ''));
      const want = Buffer.from(pairing ? pairing.code : '');
      const codeOk = !!body && !!pairing && Date.now() <= pairing.expires && given.length === want.length && crypto.timingSafeEqual(given, want);
      if (!codeOk) {
        log('pairing refused', { reason: !pairing ? 'not pairing' : 'code' });
        conn.send(JSON.stringify({ t: 'error', e: 'pairing-code' }));
        conn.close(1008);
        return;
      }
      const asker = windows.get(pairing.window);
      pairing = null; // one phone per code
      const name = String(body.name || 'Phone').slice(0, 60);
      const compare = c.compareCode(hubPub, devicePub);
      conn.send(JSON.stringify({ t: 'pairWait' }));
      const approved = await askApproval(name, compare, asker);
      if (!approved) { log('pairing rejected', { name }); conn.send(JSON.stringify({ t: 'error', e: 'rejected' })); conn.close(1008); return; }
      device = { id: crypto.randomBytes(9).toString('base64url'), name, pub: c.b64(devicePub), created: Date.now(), lastSeen: Date.now() };
      devices.push(device);
      saveDevices();
      log('phone paired', { device: device.id, name });
      toWindows({ t: 'paired', name });
    } else { throw new Error('first message'); }
    const hubNonce = crypto.randomBytes(16);
    phone.device = device;
    phone.channel = c.channel(c.sessionKeys(c.sharedSecret(key.priv, c.unb64(device.pub)), phoneNonce, hubNonce));
    conn.send(JSON.stringify({ t: 'hello', n: c.b64(hubNonce), device: device.id }));
  } catch (err) {
    log('handshake failed', { error: err.message });
    conn.close(1008);
  }
}

/** Asked in the window that showed the QR code (any window if it has closed); the first answer counts. */
function askApproval(name, compare, win) {
  return new Promise((resolve) => {
    const id = crypto.randomBytes(8).toString('hex');
    const timer = setTimeout(() => { approvals.delete(id); resolve(false); }, PAIR_FOR);
    approvals.set(id, { resolve: (ok) => { clearTimeout(timer); resolve(ok); } });
    if (win && windows.has(win.id)) { toWindow(win, { t: 'approve', id, name, compare }); } else { toWindows({ t: 'approve', id, name, compare }); }
  });
}

function firstStrings() { for (const win of windows.values()) { if (win.strings) { return win.strings; } } return null; }

/** The chats of every window, each with its window, for the phone's list. */
function allChats() {
  return [...windows.values()].flatMap((win) => win.chats.map((chat) => ({ ...chat, key: `${win.id}:${chat.id}`, window: win.id, windowLabel: win.label })));
}

let chatsTimer = null;
function broadcastChats() {
  if (chatsTimer) { return; }
  chatsTimer = setTimeout(() => {
    chatsTimer = null;
    const list = allChats();
    for (const phone of phones) { if (phone.authed) { sendPhone(phone, { t: 'chats', list }); } }
  }, 150);
}

function windowOf(chatKey) {
  const at = String(chatKey).indexOf(':');
  return at < 0 ? null : { win: windows.get(chatKey.slice(0, at)), chat: chatKey.slice(at + 1) };
}

function follow(chatKey) {
  const w = windowOf(chatKey);
  if (!w || !w.win) { return; }
  const n = (w.win.follows.get(w.chat) || 0) + 1;
  w.win.follows.set(w.chat, n);
  if (n === 1) { toWindow(w.win, { t: 'follow', chat: w.chat, on: true }); }
}
function unfollow(chatKey) {
  const w = windowOf(chatKey);
  if (!w || !w.win) { return; }
  const n = (w.win.follows.get(w.chat) || 1) - 1;
  if (n <= 0) { w.win.follows.delete(w.chat); toWindow(w.win, { t: 'follow', chat: w.chat, on: false }); } else { w.win.follows.set(w.chat, n); }
}

async function onPhoneMessage(phone, m) {
  // A window's answer carries its own request id; the phone's id goes last so it is the one kept.
  const reply = (data) => sendPhone(phone, { ...data, t: 'reply', id: m.id });
  phone.device.lastSeen = Date.now();
  // At most 30 actions in 10 seconds from one phone.
  const now = Date.now();
  phone.posts = phone.posts.filter((t) => now - t < 10000);
  if (m.t !== 'follow' && m.t !== 'unfollow' && m.t !== 'list') {
    if (phone.posts.length >= 30) { reply({ ok: false, error: 'too many requests' }); return; }
    phone.posts.push(now);
  }
  switch (m.t) {
    case 'list': reply({ ok: true, data: allChats() }); return;
    case 'follow': {
      const w = windowOf(m.chat);
      if (!w || !w.win) { reply({ ok: false, error: 'no such chat' }); return; }
      if (!phone.follows.has(m.chat)) { phone.follows.add(m.chat); follow(m.chat); }
      const full = await ask(w.win, { kind: 'full', chat: w.chat });
      if (full.ok) { sendPhone(phone, { t: 'update', chat: m.chat, msg: full.data }); }
      reply({ ok: full.ok, error: full.error });
      return;
    }
    case 'unfollow': if (phone.follows.delete(m.chat)) { unfollow(m.chat); } reply({ ok: true }); return;
    case 'post': {
      const w = windowOf(m.chat);
      if (!w || !w.win || !m.msg || !POSTABLE.has(m.msg.type)) { reply({ ok: false, error: 'not allowed from a phone' }); return; }
      log('phone action', { device: phone.device.id, chat: m.chat, kind: m.msg.type });
      reply(await ask(w.win, { kind: 'post', chat: w.chat, msg: m.msg, device: phone.device.name }));
      return;
    }
    case 'upload': {
      const w = windowOf(m.chat);
      if (!w || !w.win) { reply({ ok: false, error: 'no such chat' }); return; }
      log('phone upload', { device: phone.device.id, chat: m.chat, bytes: String(m.data || '').length });
      reply(await ask(w.win, { kind: 'upload', chat: w.chat, name: m.name, mime: m.mime, data: m.data }, 60000));
      return;
    }
    case 'accounts': case 'folders': case 'start': {
      const win = windows.get(m.window) || windows.values().next().value;
      if (!win) { reply({ ok: false, error: 'no window is open' }); return; }
      if (m.t === 'start') { log('phone start', { device: phone.device.id, folder: m.folder }); }
      const answer = await ask(win, { kind: m.t, account: m.account, folder: m.folder, path: m.path });
      if (m.t === 'start' && answer.ok && answer.data) { answer.data.key = `${win.id}:${answer.data.chat}`; }
      reply(answer);
      return;
    }
    default: reply({ ok: false, error: 'unknown request' });
  }
}

function revoke(id) {
  devices = devices.filter((d) => d.id !== id);
  saveDevices();
  for (const phone of phones) { if (phone.device && phone.device.id === id) { phone.conn.close(1008); } }
  log('phone revoked', { device: id });
  sendStatus();
}

// ---------------------------------------------------------------- staying awake, turning off

let awake = null;
let awakeTimer = null;
function keepAwake() {
  if (!config.keepAwake) { return; }
  clearTimeout(awakeTimer);
  awakeTimer = setTimeout(() => { if (awake) { awake.kill(); awake = null; } }, 60 * 60 * 1000);
  if (awake) { return; }
  const cmd = process.platform === 'darwin' ? ['caffeinate', ['-i', '-w', String(process.pid)]]
    : ['systemd-inhibit', ['--what=sleep:idle', '--who=Faustian', '--why=Phone access', 'sleep', 'infinity']];
  try { awake = spawn(cmd[0], cmd[1], { stdio: 'ignore' }); awake.on('error', () => { awake = null; }); awake.on('exit', () => { awake = null; }); } catch { awake = null; }
}

function turnOff(why) {
  log('hub off', { why });
  toWindows({ t: 'status', on: false, why });
  for (const entry of methods.values()) { entry.handle.stop(); }
  methods.clear();
  for (const phone of phones) { phone.conn.close(1001); }
  if (awake) { awake.kill(); }
  setTimeout(() => process.exit(0), 300);
}

// ---------------------------------------------------------------- start

function startLocal(done) {
  // The tunnels forward here; nothing else listens beyond this computer.
  localServer = http.createServer(serveHttp);
  localServer.on('upgrade', onUpgrade);
  localServer.listen(0, '127.0.0.1', () => { localPort = localServer.address().port; done(); });
}

function startSocket() {
  const server = net.createServer((conn) => {
    const win = { conn, id: crypto.randomBytes(4).toString('hex'), label: '', chats: [], follows: new Map(), pending: new Map(), strings: null };
    windows.set(win.id, win);
    let buffer = '';
    conn.on('data', (chunk) => {
      buffer += chunk.toString('utf8');
      let at;
      while ((at = buffer.indexOf('\n')) >= 0) {
        const line = buffer.slice(0, at);
        buffer = buffer.slice(at + 1);
        try { onWindowMessage(win, JSON.parse(line)); } catch (err) { log('window message failed', { error: err.message }); }
      }
    });
    conn.on('close', () => { windows.delete(win.id); broadcastChats(); idleCheck(); });
    conn.on('error', () => {});
    toWindow(win, { t: 'welcome', window: win.id });
  });
  server.on('error', (err) => {
    if (err.code !== 'EADDRINUSE') { log('socket failed', { error: err.message }); process.exit(1); }
    // Another hub may be running; if nobody answers there, the socket is left over from a crash.
    const probe = net.connect(SOCK);
    probe.on('connect', () => { probe.end(); log('another hub is running'); process.exit(0); });
    probe.on('error', () => { fs.rmSync(SOCK, { force: true }); server.listen(SOCK); });
  });
  server.listen(SOCK, () => { try { fs.chmodSync(SOCK, 0o600); } catch { /* ignore */ } log('hub started', { pid: process.pid, port: localPort }); });
}

let idleTimer = null;
function idleCheck() {
  clearTimeout(idleTimer);
  if (!windows.size) { idleTimer = setTimeout(() => { if (!windows.size) { turnOff('no window open'); } }, IDLE_EXIT); }
}
setInterval(() => { if (Date.now() > config.expiresAt) { turnOff('expired'); } }, 30000);
process.on('SIGTERM', () => turnOff('stopped'));

startLocal(() => { startSocket(); syncMethods(false); idleCheck(); });

