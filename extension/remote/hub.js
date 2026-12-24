// The hub: one small process for every Faustian window on this computer, running while any window
// is open. Its core is a local socket (~/.faustian/remote/hub.sock, owner-only; a named pipe on
// Windows, see platform.js) that every window
// joins to register its chats and answer requests, and that clients (Faustian Link: the MCP server,
// the CLI) join to call operations (see link/ops.js). Phone access is a part of it that turns on
// and off without ending the process: the phone page, the connection methods (Same Wi-Fi,
// Cloudflare tunnels), the paired devices and pairing. Phones connect over a WebSocket, and
// everything after the handshake is encrypted end to end (see remote/crypto.js).
// Run with the editor's own Node: ELECTRON_RUN_AS_NODE=1 <editor> hub.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const http = require('http');
const path = require('path');
const crypto = require('crypto');
const zlib = require('zlib');
const ws = require('./ws');
const { lineReader } = require('./lines');
const pages = require('./pages');
const c = require('./crypto');
const lan = require('./methods/lan');
const cloudflare = require('./methods/cloudflare');
const ops = require('../link/ops');
const platform = require('../platform');
const agents = require('./agents');
const { compact } = require('../link/transcript');
const workitems = require('./projects');
const deviceService = require('../devices/service');
const ios = require('../devices/ios');
const files = require('./files');
const jobsService = require('../jobs/service');
const peersModule = require('./peers');
const phoneHistory = require('./phonehistory');
const netwatch = require('./netwatch');
const ownerFile = require('./owner');

const DIR = path.join(os.homedir(), '.faustian', 'remote');
const SOCK = platform.hubSocket();
const MEDIA = path.join(__dirname, '..', 'media');
/** What the phone page may load of the editor's own screens (`/remote/chat/<name>`): name → file under media/. */
const CHAT_ASSETS = new Map([
  ...['chat.js', 'chat.css', 'md.js', 'steps.js', 'steps.css', 'previewview.js', 'preview.css'].map((n) => [n, n]),
  ['highlight.min.js', 'hljs/highlight.min.js'], ['pdf.min.mjs', 'pdfjs/pdf.min.mjs'], ['pdf.worker.min.mjs', 'pdfjs/pdf.worker.min.mjs'],
]);
/** Base64 characters in one chunk of a file sent to a phone. */
const CHUNK = 512 * 1024;
const PAIR_FOR = 2 * 60 * 1000;
const IDLE_EXIT = Number(process.env.FAUSTIAN_HUB_IDLE_MS) || 5 * 60 * 1000;
/** Raised when windows and the hub must change together; a window replaces an older hub. */
const PROTOCOL = 3;
/**
 * The services this hub runs, told to every window: a window replaces a hub that lacks one it
 * needs, so a feature can be added without raising the protocol (see remote/client.js).
 */
const FEATURES = ['mcp', 'projects', 'devices', 'docker', 'previews', 'jobs', 'machines'];
/**
 * When this hub's code was written to disk, told to every window. The hub outlives the windows, so
 * after the app is updated it still runs the code it was started with; a window from a newer build
 * replaces it (see remote/client.js).
 */
const BUILT = (() => { try { return fs.statSync(__filename).mtimeMs; } catch { return 0; } })();
/**
 * What a phone client may count on, told in `ready`: the page sends nothing and reads nothing of it;
 * the app (mobile/) hides what a hub lacks. `api` is raised when the phone protocol gains calls.
 * `lang`: a phone may say its language in `auth` (`lang: 'tr'`), and `ready` then carries the
 * chat's strings in that language instead of the computer's.
 */
const PHONE_API = 2;
/**
 * The version of a chat's item kinds and their fields, carried by every `update` to a phone as
 * `ui`. Raise it when media/chat.js learns a new kind or a kind's fields change: the app
 * (mobile/src/chat/model.ts KNOWN_UI) says when the computer is ahead of what it draws.
 */
const PHONE_UI = 1;
// `earlier`: a phone that says `page` in `auth` gets a chat's end only, and asks for earlier items
// in pages (`{ t: 'earlier', chat, before, n }`) as it scrolls up to them.
// `resume`: a phone that says `resume` in `auth` gets a session (`sid` in `ready`) that outlives its
// connection. What the hub sends it unasked is numbered (`s`) and kept for a while (RING_BYTES,
// RING_FOR); connecting again with `sid` and the last number it got (`last`) sends what it missed,
// or, when that is gone, a fresh start (`resumed: false`). Requests that change something carry an
// id of their own (`cid`): one that comes twice is done once and answered twice. `ping` is answered
// with `pong`, and `ack` says what came, so the hub keeps no more than it must.
// `flags`: the chats in the list carry the owner's marks (`starred`, `important`), and
// `{ t: 'flag', chat, flag: 'starred'|'important', on }` sets or clears one (chatflags.js).
const PHONE_FEATURES = ['client', 'usage', 'trouble', 'lang', 'ask', 'projects', 'jobs', 'history', 'earlier', 'resume', 'flags'];
/** What a phone's session keeps of what it was sent, at most: bytes, and time since it was sent. */
const RING_BYTES = Number(process.env.FAUSTIAN_RING_BYTES) || 4 * 1024 * 1024;
const RING_FOR = Number(process.env.FAUSTIAN_RING_MS) || 10 * 60 * 1000;
/** What is not numbered: answers to requests (asked again instead), screens of devices, and the session's own words. */
const UNNUMBERED = new Set(['reply', 'chunk', 'devFrame', 'sims', 'pong', 'ready']);
/** The requests done once for one `cid`; how many ids and for how long each phone's are kept. */
const ONCE = new Set(['post', 'upload', 'start', 'askAnswer', 'op', 'job']);
const CIDS_KEPT = 512;
const CIDS_FOR = 30 * 60 * 1000;
/** How long a request sent again waits for the first one's answer before it says it does not know yet. */
const CID_WAIT = 60 * 1000;
/**
 * The answers that say a request was not done at all (refused before anything happened): its id is
 * forgotten, so the same request may go again. Any other failure (the window did not answer in
 * time…) may have been done: the id is kept, and the same id again gets the same answer.
 */
const REFUSED = new Set(['no such chat', 'not allowed from a phone', 'too many requests', 'gone', 'denied', 'no Faustian window is open', 'no window is open', 'unknown request']);
/**
 * The job operations a phone may ask for (`job`), as docs/plans/jobs.md's "Who may do what" table
 * has it: list, read, history, run now, cancel, pause and resume; never create, change or delete.
 */
const PHONE_JOB_OPS = new Set(['jobs.list', 'jobs.get', 'jobs.history', 'jobs.run', 'jobs.pause', 'jobs.resume', 'runs.get', 'runs.cancel']);
/** "Allow?" questions of the windows that are open now, for the phones: id -> { win, text, allow, deny, at }. */
const asks = new Map();
/** A question nobody answered is forgotten after this (the window gives up after two minutes). */
const ASK_FOR = 130 * 1000;
const short = (v, n) => String(v || '').slice(0, n);
function openAsks() {
  for (const [id, a] of asks) { if (Date.now() - a.at > ASK_FOR || !windows.has(a.win.id)) { asks.delete(id); } }
  return [...asks].map(([id, a]) => ({ t: 'ask', id, text: a.text, allow: a.allow, deny: a.deny }));
}
function toPhones(msg) { for (const phone of phones) { if (phone.authed) { sendPhone(phone, msg); } } }
const POSTABLE = new Set(['send', 'cancel', 'decide', 'option', 'unqueue', 'steerQueued', 'autoApprove', 'signin', 'link', 'mcpRefresh', 'restart', 'balanceFree', 'balanceOther']);
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.webmanifest': 'application/manifest+json', '.png': 'image/png', '.svg': 'image/svg+xml' };

platform.protectDir(path.dirname(DIR));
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
/** Link clients: `{conn, id, name, calls: number[], follows: Set<chatKey>}`. They only call operations. */
const clients = new Set();
/** @type {Set<{conn: any, device: object|null, channel: any, follows: Set<string>, authed: boolean, posts: number[]}>} */
const phones = new Set();
/** A phone connected now: a session kept for a phone that is away (`resume`) has no channel. */
const live = (p) => p.authed && !!p.channel;
/** Requests done once (ONCE) for each paired phone: device id -> cid -> { at, done: Promise<reply> }. */
const cidsByDevice = new Map();
/** Phone access is off until a window turns it on (`phone: true` with `expiresAt`). */
let config = { phone: false, methods: ['auto'], lanPort: 47321, expiresAt: 0, pageUrl: '', keepAwake: true, namedHostname: '', namedToken: '' };
// Tests of computers (FAUSTIAN_MACHINES_LOOPBACK) reach each other on 127.0.0.1 only: no LAN, no tunnel, even with no window to say so.
if (process.env.FAUSTIAN_MACHINES_LOOPBACK) { config.methods = []; }
let pairing = null; // { code, expires }
/** An access time that does not end (expiryHours 0): the latest time a Date holds. */
const NEVER = 8.64e15;
const approvals = new Map(); // id -> { phone, resolve }
const methods = new Map(); // name -> { handle, state, urls, error }
let localServer = null;
let localPort = 0;
/** Agents and outside MCP clients: who calls, messages and their replies, client tokens (agents.js). */
const mcpHub = agents.create({ windows, clients, ask, toWindow, allChats, findChat, log, readJson, writeJson, workOf: (sessionId) => workitems.workOf(sessionId) });
/** Simulators, emulators, runs and screens: owned here so every window, client and phone shares them. */
/** Other computers linked to this one: their connections, pairing, and requests both ways (peers.js). */
const peers = peersModule.create({
  key, hubPub, fingerprint: hubFingerprint, readJson, writeJson, log, windows, ask, toWindow, toWindows,
  toClient: (client, msg) => toClient(client, msg), allChats, findChat, chatSummary: (x) => chatSummary(x),
  runOp: (client, name, args, caller) => runOp(client, name, args, caller), follow: (k) => follow(k), unfollow: (k) => unfollow(k),
  updateEvent: (k, msg) => updateEvent(k, msg), addresses: () => addresses(), localPort: () => localPort,
  syncMethods: (restart) => { syncMethods(!!restart); sendStatus(); }, sendStatus: () => sendStatus(), keepAwake: () => keepAwake(), mcpHub,
});
const deviceSvc = deviceService.create({
  log,
  watchWindows: true,
  emit: (msg) => toWindows(msg),
  // A viewer is a window, or a phone watching a screen in its previews (`phone:<id>`).
  toViewer: (viewer, msg) => {
    if (viewer.startsWith('phone:')) { for (const p of phones) { if (p.authed && p.viewer === viewer) { sendPhone(p, msg); } } return; }
    const win = windows.get(viewer);
    if (win) { toWindow(win, msg); }
  },
  // Erase and delete asked by a Link caller: the user answers in a window; no window, no.
  confirm: async (what) => {
    const win = firstWindow();
    if (!win) { return false; }
    const answer = await ask(win, { kind: 'confirmDevice', ...what }, 120000);
    return !!(answer.ok && answer.data && answer.data.yes);
  },
});

/**
 * Jobs (jobs/service.js): the scheduler, the checks before a run, and the runs. Each run is a
 * runner process that joins this socket like a window (`role: 'runner'`) with one chat, so phones,
 * Link clients and windows follow it as any chat.
 */
const jobs = jobsService.create({ windows: () => windows, toWindow, toWindows, ask, log });

// ---------------------------------------------------------------- windows

/** The first window of the editor (not a job's runner): where questions for the user go. */
function firstWindow() { for (const w of windows.values()) { if (!w.runner) { return w; } } return undefined; }

/** What a job's runner may send: its chat, its token and its run's end; nothing a window decides. */
const RUNNER_MESSAGES = new Set(['chats', 'update', 'reply', 'chatToken', 'chatTokenDrop', 'done', 'runEnd', 'runState']);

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
  if (win.runner && !RUNNER_MESSAGES.has(m.t)) { return; }
  switch (m.t) {
    case 'hello': win.label = String(m.label || ''); win.strings = m.strings || null; win.languages = m.languages && typeof m.languages === 'object' ? m.languages : null; broadcastChats(); sendStatus(win); break;
    case 'config': applyConfig(m.config); break;
    case 'quit': stop('a window replaced the hub'); break;
    // A window asks the user "Allow?": the paired phones show it too, and the first answer counts.
    case 'ask': {
      const id = short(m.id, 40);
      if (!id || win.runner) { break; }
      asks.set(id, { win, text: short(m.text, 500), allow: short(m.allow, 40), deny: short(m.deny, 40), at: Date.now() });
      toPhones({ t: 'ask', id, text: short(m.text, 500), allow: short(m.allow, 40), deny: short(m.deny, 40) });
      break;
    }
    case 'askDone': if (asks.delete(short(m.id, 40))) { toPhones({ t: 'askDone', id: short(m.id, 40) }); } break;
    case 'chats': win.chats = Array.isArray(m.list) ? m.list : []; if (m.mcp && !win.runner) { win.mcp = m.mcp; } if (win.runner) { jobs.chatsOf(win); } broadcastChats(); dropGoneFollows(); workitems.chatsChanged(); break;
    case 'op': workitems.fromWindow(win, m).then((r) => toWindow(win, { ...r, t: 'opResult', id: m.id })); break;
    case 'update': {
      const chatKey = `${win.id}:${m.chat}`;
      for (const phone of phones) { if (phone.authed && phone.follows.has(chatKey)) { sendPhone(phone, { t: 'update', chat: chatKey, msg: m.msg }); } }
      peers.onUpdate(chatKey, m.msg || {});
      const followers = [...clients].filter((x) => x.follows.has(chatKey));
      if (followers.length) { const event = updateEvent(chatKey, m.msg || {}); for (const x of followers) { toClient(x, event); } }
      // A window's viewer tab of a job's run (jobs/window.js).
      for (const w of windows.values()) { if (w.watches && w.watches.has(chatKey)) { toWindow(w, { t: 'watched', chat: chatKey, msg: m.msg }); } }
      break;
    }
    case 'runEnd': case 'runState': if (win.runner) { jobs.fromRunner(win, m); } break;
    case 'jobs': case 'jobsConfig': case 'jobsQuota': jobs.fromWindow(win, m).catch((err) => log('jobs message failed', { error: err.message })); break;
    case 'runWatch': runWatch(win, String(m.chat || ''), !!m.on); break;
    case 'runPost': {
      const w = windowOf(String(m.chat || ''));
      const reply = (data) => toWindow(win, { ...data, t: 'runPostReply', id: m.id });
      if (!w || !w.win || !w.win.runner || !m.msg || !POSTABLE.has(m.msg.type)) { reply({ ok: false, error: 'not a running job\'s chat' }); break; }
      ask(w.win, { kind: 'post', chat: w.chat, msg: m.msg, by: 'editor' }).then(reply);
      break;
    }
    case 'reply': { const done = win.pending.get(m.id); if (done) { win.pending.delete(m.id); done(m); } break; }
    case 'pairStart': {
      if (!config.phone) { break; }
      // `method`: the one way the user chose for this code (the pairing page's buttons); none: every way that is up.
      const only = METHOD_ORDER.includes(m.method) ? m.method : '';
      pairing = { code: crypto.randomBytes(16).toString('base64url'), expires: Date.now() + PAIR_FOR, window: win.id };
      toWindow(win, { t: 'pairing', link: pairingLink(only), expires: pairing.expires, method: only });
      log('pairing started', { window: win.id, ...(only ? { method: only } : {}) });
      break;
    }
    case 'approveAnswer': { const a = approvals.get(m.id); if (a) { approvals.delete(m.id); a.resolve(!!m.ok); } break; }
    // `id` is echoed so the window matches the answer to the question it asked (remote/client.js devices).
    case 'devices': toWindow(win, { t: 'devices', id: typeof m.id === 'string' ? m.id.slice(0, 40) : undefined, list: devices.map(({ id, name, created, lastSeen, client }) => ({ id, name, created, lastSeen, client: client || null, online: [...phones].some((p) => live(p) && p.device && p.device.id === id) })) }); break;
    case 'revoke': revoke(m.device); break;
    case 'off': phoneOff('turned off'); break;
    case 'status': sendStatus(win); break;
    // Devices (devices/service.js): calls, screens and settings from the window's preview and commands.
    case 'dev': deviceSvc.call(m.op, m.args || {}, { from: 'window', confirmed: !!m.confirmed }).then((data) => toWindow(win, { t: 'devReply', id: m.id, ok: true, data }), (err) => toWindow(win, { t: 'devReply', id: m.id, ok: false, error: err.message, data: err.data })); break;
    case 'devWatch': deviceSvc.watch(win.id, String(m.device || ''), !!m.on); break;
    case 'devAck': deviceSvc.ack(win.id, String(m.device || '')); break;
    case 'devList': deviceSvc.listen(win.id, !!m.on); break;
    case 'devConfig': deviceSvc.configure(m.config); break;
    case 'devFront': deviceSvc.front(m.device ? String(m.device) : '').catch(() => {}); break;
    default: if (!peers.onWindowMessage(win, m)) { mcpHub.onWindowMessage(win, m); }
  }
}

function sendStatus(win) {
  const status = {
    t: 'status',
    on: config.phone,
    methods: [...methods.entries()].map(([name, x]) => ({ name, state: x.state, urls: x.urls || [], error: x.error || '' })),
    phones: [...phones].filter(live).length,
    computers: peers.onlineCount(),
    machines: peers.listening(),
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

let expiryTimer = null;
function applyConfig(next) {
  if (!next) { return; }
  const before = JSON.stringify([config.methods, config.lanPort, config.namedHostname, config.namedToken]);
  const wasOn = config.phone;
  config = { ...config, ...next };
  // Turning on comes with the time it ends; settings alone leave it as it was.
  if (next.expiresAt) { config.phone = true; } else { config.phone = wasOn; }
  if (config.phone && Date.now() > config.expiresAt) { timeOver(); if (!config.phone) { return; } }
  if (!config.phone) { sendStatus(); return; }
  if (!wasOn) { log('phone access on', { until: new Date(config.expiresAt).toISOString() }); }
  // Off when the time is over, to the second; the half-minute check stays for a sleeping computer.
  if (next.expiresAt) { clearTimeout(expiryTimer); if (config.expiresAt < NEVER) { expiryTimer = setTimeout(() => { if (config.phone && Date.now() >= config.expiresAt) { timeOver(); } }, Math.min(config.expiresAt - Date.now() + 50, 2 ** 31 - 1)); } }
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
  const want = config.phone || peers.listening() ? wantedMethods() : new Set();
  for (const [name, entry] of methods) {
    if (restart || !want.has(name)) { entry.handle.stop(); methods.delete(name); }
  }
  for (const name of want) {
    if (methods.has(name)) { continue; }
    const entry = { state: 'starting', urls: [], error: '' };
    methods.set(name, entry);
    const update = (u) => setMethod(name, { state: u.state, error: u.error || '', urls: u.urls || (u.url ? [u.url] : entry.urls) });
    if (name === 'lan') { entry.handle = lan.serve({ port: config.lanPort, handle: serveHttp, upgrade: onUpgrade, update, log, overlay: peers.privateNetworks() }); }
    if (name === 'cloudflareQuick') { entry.handle = cloudflare.tunnel('quick', { port: localPort, update, log }); }
    if (name === 'cloudflareNamed') {
      if (!config.namedToken || !config.namedHostname) { entry.handle = { stop() {} }; update({ state: 'failed', error: 'set a hostname and a token for the named tunnel' }); continue; }
      entry.handle = cloudflare.tunnel('named', { port: localPort, token: config.namedToken, hostname: config.namedHostname, update, log });
    }
  }
}

/** The ways a phone connects, fastest first. */
const METHOD_ORDER = ['lan', 'cloudflareNamed', 'cloudflareQuick'];

/** Every address a phone can use now, fastest first: the local network, then tunnels. `only`: of one way. */
function addresses(only) {
  return METHOD_ORDER.filter((name) => !only || name === only).flatMap((name) => { const m = methods.get(name); return m && m.state === 'ready' ? m.urls : []; });
}

/** The page a pairing QR code opens: the hub's own page, or the fixed web page when a tunnel is up. */
function pairingLink(only) {
  const list = addresses(only);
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
  // blob: for the previews: files arrive over the encrypted channel and are shown from memory
  // (images, PDFs drawn by pdf.js in a worker).
  res.setHeader('Content-Security-Policy', "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self' blob: http: https: ws: wss:; worker-src 'self' blob:; frame-src 'self'; base-uri 'none'; form-action 'none'");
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
  if (m && m[1] && CHAT_ASSETS.has(m[2])) { file = path.join(MEDIA, CHAT_ASSETS.get(m[2])); }
  else if (m && !m[1]) { const name = m[2] || 'index.html'; if (!name.startsWith('.')) { file = path.join(MEDIA, 'remote', name); } }
  if (!file || !fs.existsSync(file) || !fs.statSync(file).isFile()) { res.writeHead(404); res.end(); return; }
  securityHeaders(res, TYPES[path.extname(file)] || 'application/octet-stream');
  fs.createReadStream(file).pipe(res);
}

function onUpgrade(req, socket, head) {
  if (!(config.phone || peers.listening()) || new URL(req.url, 'http://x').pathname !== '/ws') { socket.destroy(); return; }
  const conn = ws.accept(req, socket, head);
  if (!conn) { return; }
  // The first message says who connects: another computer (version 2, peers.js) or a phone.
  conn.once('message', (text) => {
    if (peers.incoming(conn, text)) { return; }
    if (!config.phone) { conn.close(1008); return; }
    onPhone(conn);
    conn.emit('message', text);
  });
}

// ---------------------------------------------------------------- phones

/** Messages longer than this go compressed to a phone that can unpack them. */
const PACK_FROM = 4096;
/**
 * For a phone that says `tail` but not `page` (an older page or app): a chat longer than this goes
 * in two parts, this many of its last items, then the rest.
 */
const TAIL_FIRST = 60;

/**
 * A message to a phone. A long one (a whole chat is megabytes of text) is compressed before it is
 * encrypted, for a phone that said it unpacks (`z` in `auth`): a tunnel carries a few hundred
 * kilobytes a second, so the size is what opening a chat costs.
 *
 * Compressing megabytes takes from a fraction of a second to several, so it is done off the hub's
 * thread (zlib's thread pool): the hub goes on serving every other phone, window and client
 * meanwhile. Messages to one phone still go in the order they were given: while one is being
 * compressed, those after it wait behind it. Gives a promise of the bytes sent.
 */
function sendPhone(phone, msg) {
  if (msg.t === 'update' && msg.msg && typeof msg.msg === 'object') { msg = { ...msg, msg: { ...msg.msg, ui: PHONE_UI } }; }
  // A phone with a session: numbered and kept, even while it is away, so it can be sent again.
  if (phone.sid && !UNNUMBERED.has(msg.t)) {
    msg = { ...msg, s: ++phone.seq };
    const text = JSON.stringify(msg);
    keep(phone, msg, text.length);
    return transmit(phone, msg, text);
  }
  return transmit(phone, msg);
}

/** Sends a message as it is, compressed when long (see sendPhone); `known`: its JSON, when already made. */
function transmit(phone, msg, known) {
  if (!phone.channel) { return Promise.resolve(0); }
  const text = phone.packs ? (known || JSON.stringify(msg)) : '';
  const big = text.length > PACK_FROM;
  // Nothing to compress and nothing waiting ahead of it: sent now.
  if (!big && !phone.sending) { return Promise.resolve(putPhone(phone, msg)); }
  // A message still being compressed when its connection is replaced is not sent on the new one:
  // what the session kept is sent there, in order (see resume).
  const gen = phone.gen || 0;
  phone.sending = (phone.sending || 0) + 1;
  // Started at once, so several long messages are compressed side by side; sent in turn.
  const packed = big ? deflate(Buffer.from(text, 'utf8')) : null;
  const done = (phone.queue || Promise.resolve()).then(async () => {
    let out = msg;
    if (packed) { try { out = { t: 'z', d: (await packed).toString('base64') }; } catch { out = msg; } }
    return putPhone(phone, out, gen);
  }).finally(() => { phone.sending--; });
  phone.queue = done.catch(() => 0);
  return done;
}
const deflate = require('util').promisify(zlib.deflate);

/** Encrypts a message and sends it; the bytes sent (none to a phone that has gone). */
function putPhone(phone, out, gen = phone.gen || 0) {
  if (!phone.channel || !phone.conn || phone.conn.closed || (phone.gen || 0) !== gen) { return 0; }
  const frame = JSON.stringify(phone.channel.wrap(out));
  phone.conn.send(frame);
  return frame.length;
}

function onPhone(conn) {
  // Becomes the phone's kept session when the phone resumes one (see authPhone).
  let phone = { conn, device: null, channel: null, follows: new Set(), authed: false, posts: [], phoneNonce: null, viewer: `phone:${crypto.randomBytes(6).toString('hex')}`, watching: null };
  phones.add(phone);
  let first = true;
  conn.on('message', async (text) => {
    // A connection another one of the same phone took over says nothing more.
    if (phone.conn !== conn) { return; }
    let frame;
    try { frame = JSON.parse(text); } catch { conn.close(1003); return; }
    if (first) { first = false; await handshake(phone, frame); return; }
    const m = phone.channel && phone.channel.unwrap(frame);
    if (!m) { log('phone message refused', { device: phone.device && phone.device.id }); conn.close(1008); return; }
    if (!phone.authed) {
      if (m.t !== 'auth') { conn.close(1008); return; }
      phone = authPhone(phone, m);
      return;
    }
    phoneRequest(phone, m);
  });
  conn.on('close', () => phoneGone(phone, conn));
}

/**
 * The phone's first encrypted message. A phone that says `resume` and gives the session it had
 * (`sid`, `last`) gets that session back: the phone object kept for it, with this connection in it,
 * and what it missed. Otherwise it starts anew, as every phone did before sessions.
 */
function authPhone(phone, m) {
  phone.authed = true;
  // A page that unpacks compressed messages says so (see sendPhone).
  phone.packs = m.z === true;
  // ...and one whose chat screen takes a chat's end first and the rest after it.
  phone.tails = m.tail === true;
  // ...and one that takes only a chat's end, and asks for the items before it page by page.
  phone.pages = m.page === true;
  phone.device.lastSeen = Date.now();
  if (phone.client) { phone.device.client = phone.client; }
  saveDevices();
  keepAwake();
  let target = phone;
  let resumed = false;
  if (m.resume === true) {
    const old = [...phones].find((p) => p !== phone && p.sid && p.device && p.device.id === phone.device.id);
    if (old && typeof m.sid === 'string' && m.sid === old.sid && canReplay(old, m.last)) {
      // The kept session takes this connection; a connection it still had (the phone made the new
      // one before giving up the old, or the old one died without a word) is closed.
      const before = old.conn;
      phones.delete(phone);
      clearTimeout(old.ghost);
      old.ghost = null;
      old.gen = (old.gen || 0) + 1;
      old.conn = phone.conn;
      old.channel = phone.channel;
      old.client = phone.client;
      old.packs = phone.packs; old.tails = phone.tails; old.pages = phone.pages;
      if (before && before !== old.conn) { deviceSvc.gone(old.viewer); old.watching = null; try { before.close(1000); } catch { /* gone */ } }
      target = old;
      resumed = true;
    } else {
      // A session that cannot be carried on is ended: its chats are no longer followed for it.
      if (old) { endPhone(old, 1000); }
      phone.sid = crypto.randomBytes(9).toString('base64url');
      phone.seq = 0;
      phone.gen = 0;
      phone.ring = [];
      phone.ringBytes = 0;
    }
  }
  const missed = resumed ? target.ring.filter((x) => x.s > m.last) : [];
  log('phone connected', { device: target.device.id, ...(target.sid ? { resumed, missed: missed.length } : {}) });
  transmit(target, { t: 'ready', device: target.device.id, computer: os.hostname().replace(/\.local$/, ''), addresses: addresses(), strings: stringsFor(m.lang), api: PHONE_API, features: PHONE_FEATURES, cidFor: CIDS_FOR, ...(target.sid ? { sid: target.sid, resumed } : {}) });
  if (resumed) {
    // What it missed, in order, as it was sent: nothing else, since it has everything before.
    for (const x of missed) { transmit(target, x.msg); }
  } else {
    // Questions already open (asked while the phone was away) are shown at once.
    for (const a of openAsks()) { sendPhone(target, a); }
    sendPhone(target, { t: 'chats', list: allChats() });
  }
  sendStatus();
  return target;
}

/** Keeps what was sent to a phone with a session, within RING_BYTES and RING_FOR. */
function keep(phone, msg, size) {
  phone.ring.push({ s: msg.s, msg, size, at: Date.now() });
  phone.ringBytes += size;
  trimRing(phone);
}
function trimRing(phone) {
  const old = Date.now() - RING_FOR;
  while (phone.ring.length && (phone.ringBytes > RING_BYTES || phone.ring[0].at < old)) { phone.ringBytes -= phone.ring.shift().size; }
}
/** The phone has everything up to `s`: that is not kept any more. */
function acked(phone, s) {
  const upTo = Number(s);
  if (!phone.ring || !Number.isFinite(upTo)) { return; }
  while (phone.ring.length && phone.ring[0].s <= upTo) { phone.ringBytes -= phone.ring.shift().size; }
}
/** Whether a phone that got everything up to `last` can be sent the rest from what is kept. */
function canReplay(phone, last) {
  trimRing(phone);
  if (!Number.isInteger(last) || last < 0 || last > phone.seq) { return false; }
  return last === phone.seq || (phone.ring.length > 0 && phone.ring[0].s <= last + 1);
}

/**
 * A phone's connection closed. A phone with a session is kept, without a connection, for
 * RING_FOR: its chats stay followed and what it is sent is kept for when it comes back.
 */
function phoneGone(phone, conn) {
  if (phone.conn !== conn || phone.ended) { return; }
  deviceSvc.gone(phone.viewer);
  phone.watching = null;
  if (phone.sid && phone.authed) {
    phone.conn = null;
    phone.channel = null;
    phone.gen = (phone.gen || 0) + 1;
    clearTimeout(phone.ghost);
    phone.ghost = setTimeout(() => endPhone(phone), RING_FOR);
    log('phone disconnected', { device: phone.device.id, kept: true });
    sendStatus();
    return;
  }
  endPhone(phone);
}

/** Ends a phone for good: forgotten, its chats unfollowed, its connection (if any) closed with `code`. */
function endPhone(phone, code) {
  if (phone.ended) { return; }
  phone.ended = true;
  phones.delete(phone);
  clearTimeout(phone.ghost);
  for (const chatKey of phone.follows) { unfollow(chatKey); }
  phone.follows.clear();
  deviceSvc.gone(phone.viewer);
  if (phone.conn && code) { try { phone.conn.close(code); } catch { /* gone */ } }
  if (phone.authed) { log('phone disconnected', { device: phone.device.id }); sendStatus(); }
}

/**
 * A request of a phone, and its answer. One that changes something and carries a `cid` (ONCE) is
 * done once: the same `cid` again (the phone did not hear the answer, the connection changed) gets
 * the first one's answer, waiting for it when it is not there yet.
 */
async function phoneRequest(phone, m) {
  if (m.t === 'ping' || m.t === 'ack') {
    if (phone.sid) { acked(phone, m.s); }
    if (m.t === 'ping') { transmit(phone, { t: 'pong', id: m.id, s: phone.seq || 0 }); }
    return;
  }
  const send = (data) => sendPhone(phone, { ...data, t: 'reply', id: m.id });
  const cid = typeof m.cid === 'string' && ONCE.has(m.t) ? m.cid.slice(0, 64) : '';
  let cids = null;
  if (cid) {
    cids = cidsByDevice.get(phone.device.id);
    if (!cids) { cids = new Map(); cidsByDevice.set(phone.device.id, cids); }
    // Ids older than CIDS_FOR are forgotten (the oldest are first in the map).
    const old = Date.now() - CIDS_FOR;
    for (const [id, x] of cids) { if (x.at >= old) { break; } cids.delete(id); }
    const seen = cids.get(cid);
    if (seen) {
      log('phone request again', { device: phone.device.id, kind: m.t });
      let timer;
      const answer = await Promise.race([seen.done, new Promise((r) => { timer = setTimeout(() => r({ ok: false, error: 'still being done' }), CID_WAIT); })]);
      clearTimeout(timer);
      if (answer && m.id !== undefined) { send(answer); }
      return;
    }
  }
  let finish = () => {};
  let entry = null;
  if (cids) {
    const done = new Promise((resolve) => { finish = resolve; });
    entry = { at: Date.now(), done };
    cids.set(cid, entry);
    while (cids.size > CIDS_KEPT) { cids.delete(cids.keys().next().value); }
  }
  let answered = null;
  const reply = (data) => { answered = data; return send(data); };
  try { await onPhoneMessage(phone, m, reply); } catch (err) { reply({ ok: false, error: err.message }); }
  // What did not get done may be asked again (the chat is back under a new key): only what was
  // done is remembered as done.
  if (entry && answered && answered.ok === false && REFUSED.has(answered.error) && cids.get(cid) === entry) { cids.delete(cid); }
  finish(answered || { ok: true });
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
      const approved = await askApproval(name, compare, asker, conn);
      // A phone that left while the user was asked is not kept: it never learns its device id, so
      // it would sit in the list as a phone that can never connect.
      if (conn.closed) { log('pairing abandoned', { name, approved }); return; }
      if (!approved) { log('pairing rejected', { name }); conn.send(JSON.stringify({ t: 'error', e: 'rejected' })); conn.close(1008); return; }
      device = { id: crypto.randomBytes(9).toString('base64url'), name, pub: c.b64(devicePub), created: Date.now(), lastSeen: Date.now(), ...(clientOf(f.client) ? { client: clientOf(f.client) } : {}) };
      devices.push(device);
      saveDevices();
      log('phone paired', { device: device.id, name });
      toWindows({ t: 'paired', name });
    } else { throw new Error('first message'); }
    const hubNonce = crypto.randomBytes(16);
    phone.device = device;
    // Kept only once the phone proves its key (its first encrypted frame); `hello` itself is not signed.
    phone.client = clientOf(f.client);
    phone.channel = c.channel(c.sessionKeys(c.sharedSecret(key.priv, c.unb64(device.pub)), phoneNonce, hubNonce));
    conn.send(JSON.stringify({ t: 'hello', n: c.b64(hubNonce), device: device.id }));
  } catch (err) {
    log('handshake failed', { error: err.message });
    conn.close(1008);
  }
}

/** What a phone says it is (`{ kind: 'app', os, version }` from the app; the page says nothing), checked and cut to size. */
function clientOf(given) {
  if (!given || typeof given !== 'object' || given.kind !== 'app') { return null; }
  const system = given.os === 'ios' || given.os === 'android' ? given.os : 'other';
  return { kind: 'app', os: system, version: String(given.version || '').slice(0, 20) };
}

/**
 * Asked in the window that showed the QR code (any window if it has closed); the first answer
 * counts. The phone leaving (`conn` closes) ends the question with no.
 */
function askApproval(name, compare, win, conn) {
  return new Promise((resolve) => {
    const id = crypto.randomBytes(8).toString('hex');
    // However it ends, the windows are told, so a dialog still showing the digits closes.
    const done = (ok) => { clearTimeout(timer); toWindows({ t: 'approveDone', id }); resolve(ok); };
    const timer = setTimeout(() => { approvals.delete(id); done(false); }, PAIR_FOR);
    approvals.set(id, { resolve: done });
    if (conn) { conn.once('close', () => { const a = approvals.get(id); if (a) { approvals.delete(id); a.resolve(false); } }); }
    if (win && windows.has(win.id)) { toWindow(win, { t: 'approve', id, name, compare }); } else { toWindows({ t: 'approve', id, name, compare }); }
  });
}

function firstStrings() { for (const win of windows.values()) { if (win.strings) { return win.strings; } } return null; }

/**
 * The chat's strings for a phone that said its language in `auth`: that language's table, or the
 * English one for a language Faustian does not have. A phone that said none (an older page, the
 * app) and windows that sent no tables (an older build) leave the computer's strings, as before.
 */
function stringsFor(lang) {
  const code = typeof lang === 'string' ? lang.toLowerCase().split(/[-_]/)[0] : '';
  if (code) {
    for (const want of [code, 'en']) {
      for (const win of windows.values()) {
        const table = win.languages && Object.prototype.hasOwnProperty.call(win.languages, want) ? win.languages[want] : null;
        if (table && typeof table === 'object') { return table; }
      }
    }
  }
  return firstStrings();
}

/** The chats of every window, each with its window, for the phone's list. */
function allChats() {
  // `parentKey`: the chat that started it (an agent's start), for the lists to nest it under (chattree.js).
  return [...windows.values()].flatMap((win) => win.chats.map((chat) => ({ ...chat, key: `${win.id}:${chat.id}`, window: win.id, windowLabel: win.label, ...(chat.startedBy && typeof chat.startedBy === 'string' ? { parentKey: `${win.id}:${chat.startedBy}` } : {}) })));
}

let chatsTimer = null;
function broadcastChats() {
  if (chatsTimer) { return; }
  chatsTimer = setTimeout(() => {
    chatsTimer = null;
    const list = allChats();
    for (const phone of phones) { if (phone.authed) { sendPhone(phone, { t: 'chats', list }); } }
    peers.chatsChanged();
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

/** Whether a window's answer says it does not know what it was asked (a window of an older build). */
const unknownAsk = (answer) => !answer.ok && answer.error !== 'the window did not answer' && answer.error !== 'no such chat';

/**
 * A chat's end for a phone (remote/pages.js tailOf). A window of an older build does not know
 * `tail`: its whole chat is asked for and cut here, so the phone gets the same either way.
 */
async function chatTail(w, n) {
  const answer = await ask(w.win, { kind: 'tail', chat: w.chat, n });
  if (answer.ok || !unknownAsk(answer)) { return answer; }
  const full = await ask(w.win, { kind: 'full', chat: w.chat });
  return full.ok ? { ok: true, data: pages.tailOf(full.data, n) } : full;
}

/** A page of a chat's items before the item `before` (remote/pages.js pageBefore), the same way. */
async function chatEarlier(w, before, n) {
  const answer = await ask(w.win, { kind: 'earlier', chat: w.chat, before, n });
  if (answer.ok || !unknownAsk(answer) || answer.error === 'gone') { return answer; }
  const full = await ask(w.win, { kind: 'full', chat: w.chat });
  if (!full.ok) { return full; }
  const page = pages.pageBefore(Array.isArray(full.data.items) ? full.data.items : [], before, n);
  return page ? { ok: true, data: page } : { ok: false, error: 'gone' };
}

/** `reply`: answers this request (a window's answer carries its own request id; the phone's is the one kept). */
async function onPhoneMessage(phone, m, reply) {
  phone.device.lastSeen = Date.now();
  // At most 30 actions in 10 seconds from one phone.
  const now = Date.now();
  phone.posts = phone.posts.filter((t) => now - t < 10000);
  // Reading a project is not counted: a project shown on the phone is read again when it changes.
  const reading = m.t === 'op' && workitems.PHONE_OPS[m.name] === 'see';
  // Pages of a chat's earlier items are reading too: scrolling up a long chat asks for many.
  if (m.t !== 'follow' && m.t !== 'unfollow' && m.t !== 'list' && m.t !== 'simAck' && m.t !== 'earlier' && !reading) {
    if (phone.posts.length >= 30) { reply({ ok: false, error: 'too many requests' }); return; }
    phone.posts.push(now);
  }
  switch (m.t) {
    case 'list': reply({ ok: true, data: allChats() }); return;
    // The phone's tries that did not reach this computer, told once it is connected again: kept in
    // the log, where the reason a phone "could not reach the computer" can be read afterwards.
    // `ask` is the question's id. The page sends its answer as it is; the app (and a page with a
    // session) as a request with its own `id`, answered so its outbox knows it got there.
    case 'askAnswer': {
      const id = short(m.ask !== undefined ? m.ask : m.id, 40);
      const a = asks.get(id);
      if (!a || !windows.has(a.win.id)) { if (m.ask !== undefined) { reply({ ok: false, error: 'gone' }); } return; }
      log('phone answered a question', { device: phone.device.id, allowed: m.allow === true });
      toWindow(a.win, { t: 'askAnswer', id, allow: m.allow === true });
      if (m.ask !== undefined) { reply({ ok: true }); }
      return;
    }
    case 'trouble': {
      const word = (v) => String(v || '').replace(/[^\w.:\-]/g, '').slice(0, 80);
      const tries = (Array.isArray(m.log) ? m.log : []).slice(-30).map((t) => ({ at: new Date(Math.min(Math.max(Number(t && t.at) || 0, 0), 4e12)).toISOString(), host: word(t && t.host), how: word(t && t.how), ms: Number(t && t.ms) || 0, online: !!(t && t.online), seen: !!(t && t.seen) }));
      log('phone trouble', { device: phone.device.id, tries });
      return;
    }
    case 'follow': {
      const w = windowOf(m.chat);
      if (!w || !w.win) { reply({ ok: false, error: 'no such chat' }); return; }
      if (!phone.follows.has(m.chat)) { phone.follows.add(m.chat); follow(m.chat); }
      const asked = Date.now();
      // A phone that pages gets the chat's end only: the window reads nothing of the rest, and the
      // phone has something to show at once however long the chat is.
      if (phone.pages) {
        const part = await chatTail(w, pages.TAIL);
        const windowMs = Date.now() - asked;
        if (part.ok) {
          const bytes = await sendPhone(phone, { t: 'update', chat: m.chat, msg: part.data });
          log('phone chat opened', { device: phone.device.id, items: part.data.order.length, sent: part.data.items.length, bytes, first: bytes, firstMs: Date.now() - asked, packed: !!phone.packs, paged: true, windowMs });
        }
        reply({ ok: part.ok, error: part.error });
        return;
      }
      const full = await ask(w.win, { kind: 'full', chat: w.chat });
      const windowMs = Date.now() - asked;
      if (full.ok) {
        const all = Array.isArray(full.data.items) ? full.data.items : [];
        const order = Array.isArray(full.data.order) ? full.data.order : [];
        let first = 0;
        let firstMs = 0;
        let bytes = 0;
        if (phone.tails && all.length > TAIL_FIRST && order.length === all.length) {
          // The end of the chat first, which is what the phone shows, so it is there at once; the
          // items before it follow as an ordinary round of changes that says how many it puts above.
          const cut = all.length - TAIL_FIRST;
          const rest = sendPhone(phone, { t: 'update', chat: m.chat, msg: { ...full.data, order: order.slice(cut), items: all.slice(cut) } }).then((n) => { first = n; firstMs = Date.now() - asked; });
          bytes = await sendPhone(phone, { t: 'update', chat: m.chat, msg: { type: 'update', full: false, meta: full.data.meta, order, items: all.slice(0, cut), earlier: cut } });
          await rest;
          bytes += first;
        } else {
          bytes = first = await sendPhone(phone, { t: 'update', chat: m.chat, msg: full.data });
          firstMs = Date.now() - asked;
        }
        // How long the window took, how much went out, and how long until the first of it did:
        // what a slow opening is made of.
        log('phone chat opened', { device: phone.device.id, items: all.length, bytes, first, firstMs, packed: !!phone.packs, paged: false, windowMs });
      }
      reply({ ok: full.ok, error: full.error });
      return;
    }
    // A page of the items before the ones a paging phone has (`before`: the id of its earliest).
    case 'earlier': {
      const w = windowOf(m.chat);
      if (!w || !w.win) { reply({ ok: false, error: 'no such chat' }); return; }
      const asked = Date.now();
      const part = await chatEarlier(w, String(m.before || ''), pages.count(m.n, pages.PAGE));
      const bytes = await reply({ ok: part.ok, error: part.error, data: part.data });
      if (part.ok) { log('phone chat page', { device: phone.device.id, sent: part.data.items.length, before: part.data.before, bytes, windowMs: Date.now() - asked }); }
      return;
    }
    case 'unfollow': if (phone.follows.delete(m.chat)) { unfollow(m.chat); } reply({ ok: true }); return;
    // The owner's marks on a chat (chatflags.js): followed (starred) or important.
    case 'flag': {
      const w = windowOf(m.chat);
      if (!w || !w.win) { reply({ ok: false, error: 'no such chat' }); return; }
      if (!['starred', 'important'].includes(m.flag)) { reply({ ok: false, error: 'no such mark' }); return; }
      log('phone action', { device: phone.device.id, chat: m.chat, kind: 'flag' });
      reply(await ask(w.win, { kind: 'flag', chat: w.chat, flag: m.flag, on: m.on === true, from: { kind: 'phone' } }));
      return;
    }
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
    // Projects (remote/projects.js PHONE_OPS): the phone acts as the user, on what the table allows.
    case 'op': {
      const name = String(m.name || '').slice(0, 40);
      const level = workitems.PHONE_OPS[name];
      if (level && level !== 'see') { log('phone project action', { device: phone.device.id, op: name, level }); }
      reply(await workitems.fromPhone(phone.device, name, m.args));
      return;
    }
    case 'previews': case 'file': await phonePreview(phone, m, reply); return;
    case 'simWatch': case 'simAck': case 'simInput': await phoneScreen(phone, m, reply); return;
    case 'accounts': case 'folders': case 'start': {
      const win = (windows.get(m.window) && !windows.get(m.window).runner ? windows.get(m.window) : null) || firstWindow();
      if (!win) { reply({ ok: false, error: 'no window is open' }); return; }
      if (m.t === 'start') { log('phone start', { device: phone.device.id, folder: m.folder }); }
      const answer = await ask(win, { kind: m.t, account: m.account, folder: m.folder, path: m.path });
      if (m.t === 'start' && answer.ok && answer.data) { answer.data.key = `${win.id}:${answer.data.chat}`; }
      reply(answer);
      return;
    }
    // Jobs (jobs/service.js) from the phone's İşler screen: only the operations it may use, and a
    // run is never waited for here (the phone follows the run's chat instead).
    case 'job': {
      const op = String(m.op || '');
      if (!PHONE_JOB_OPS.has(op)) { reply({ ok: false, error: 'not allowed from a phone' }); return; }
      const args = m.args && typeof m.args === 'object' && !Array.isArray(m.args) ? { ...m.args } : {};
      delete args.wait;
      if (!['jobs.list', 'jobs.get', 'jobs.history', 'runs.get'].includes(op)) { log('phone job', { device: phone.device.id, op }); }
      reply(await jobs.call({ kind: 'phone', label: String(phone.device.name || 'phone').slice(0, 60) }, op, args));
      return;
    }
    // What each account spent per day (remote/phonehistory.js), for the phone's Geçmiş screen.
    case 'history': reply({ ok: true, data: phoneHistory.history(path.join(os.homedir(), '.faustian', 'usage'), m.days) }); return;
    default: reply({ ok: false, error: 'unknown request' });
  }
}

// ---------------------------------------------------------------- phone previews

/**
 * A phone's previews of a chat, read only: the list (from the chat's window, with the booted
 * devices added here) and one file's content. The window applies the path rules (remote/files.js);
 * the denylist is checked here too, before asking and on the real path the window read. Images
 * and PDFs come in chunks, so one large file never makes one huge frame.
 */
async function phonePreview(phone, m, reply) {
  const w = windowOf(m.chat);
  if (!w || !w.win) { reply({ ok: false, error: 'no such chat' }); return; }
  if (m.t === 'previews') {
    // Listing the devices can take a moment: the files are not kept waiting for it, and the
    // devices follow when they come later.
    const later = phoneSims();
    const [answer, early] = await Promise.all([ask(w.win, { kind: 'previews', chat: w.chat }), Promise.race([later, new Promise((r) => setTimeout(() => r(null), 300))])]);
    if (answer.ok && answer.data) { answer.data.sims = early || []; }
    reply(answer);
    if (!early && answer.ok) { later.then((list) => { if (list.length && phones.has(phone)) { sendPhone(phone, { t: 'sims', chat: m.chat, list }); } }); }
    return;
  }
  const chat = w.win.chats.find((x) => x.id === w.chat) || {};
  const asked = typeof m.path === 'string' ? m.path : '';
  const full = asked ? path.resolve(chat.cwd || os.homedir(), asked.replace(/^~(?=\/|$)/, os.homedir())) : '';
  if (!full || files.denied(full)) {
    log('phone file refused', { device: phone.device.id, chat: m.chat, why: 'denied' });
    reply({ ok: false, error: 'denied', code: 'denied' });
    return;
  }
  const answer = await ask(w.win, { kind: 'file', chat: w.chat, path: asked }, 60000);
  const data = answer.ok && answer.data ? answer.data : null;
  if (data && (typeof data.real !== 'string' || files.denied(data.real))) {
    log('phone file refused', { device: phone.device.id, chat: m.chat, why: 'denied' });
    reply({ ok: false, error: 'denied', code: 'denied' });
    return;
  }
  // Who read what kind and how much; never the content.
  log('phone file', { device: phone.device.id, chat: m.chat, ok: !!data, kind: data ? data.kind : answer.error, bytes: data ? data.size : 0 });
  if (!data) { reply(answer); return; }
  delete data.real;
  if (typeof data.data === 'string' && data.data.length > CHUNK) {
    const all = data.data;
    data.chunks = Math.ceil(all.length / CHUNK);
    delete data.data;
    for (let i = 0; i < data.chunks; i++) {
      if (!phones.has(phone) || !phone.channel) { return; }
      sendPhone(phone, { t: 'chunk', id: m.id, n: i, data: all.slice(i * CHUNK, (i + 1) * CHUNK) });
      // Encrypting a large file takes a while: other phones and windows get their turn between chunks.
      await new Promise((r) => setImmediate(r));
    }
  }
  reply({ ok: true, data });
}

let touchIos = null;
/**
 * The booted simulators and emulators, for a phone's previews: the list is not kept waiting for
 * them, so a slow simulator list gives none this time.
 */
async function phoneSims() {
  try {
    const list = await Promise.race([deviceSvc.refresh(false), new Promise((r) => setTimeout(() => r([]), 10000))]);
    const booted = (list || []).filter((d) => d.state === 'booted');
    // Whether touches work (idb on iOS) is asked once.
    if (touchIos === null && booted.some((d) => d.platform !== 'android')) { touchIos = await ios.canTouch().catch(() => false); }
    return booted.map((d) => ({ udid: d.id, name: d.name, runtime: d.runtime || '', platform: d.platform || 'ios', touch: d.platform === 'android' ? true : !!touchIos }));
  } catch { return []; }
}

const INPUTS = new Set(['tap', 'swipe', 'text', 'key', 'home']);

/**
 * A device's screen on a phone: watching it (frames come as the phone shows the last one), and
 * touches through the same input path as the preview panel's, within the phone's rate limit.
 * Input goes only to the device the phone is watching.
 */
async function phoneScreen(phone, m, reply) {
  const id = String(m.device || '');
  if (m.t === 'simAck') { deviceSvc.ack(phone.viewer, id); return; }
  if (m.t === 'simWatch') {
    if (phone.watching && (phone.watching !== id || !m.on)) { deviceSvc.watch(phone.viewer, phone.watching, false); phone.watching = null; }
    if (m.on && id) { phone.watching = id; deviceSvc.watch(phone.viewer, id, true); }
    reply({ ok: true });
    return;
  }
  const action = String(m.action || '');
  if (!id || id !== phone.watching || !INPUTS.has(action)) { reply({ ok: false, error: 'not allowed from a phone' }); return; }
  log('phone device input', { device: phone.device.id, action });
  const num = (v) => Math.min(Math.max(Number(v) || 0, 0), 1);
  const args = { device: id, action, x: num(m.x), y: num(m.y), x2: num(m.x2), y2: num(m.y2), ...(action === 'text' ? { text: String(m.text || '').slice(0, 500) } : {}), ...(action === 'key' ? { key: String(m.key || '').slice(0, 20) } : {}) };
  try { await deviceSvc.call('device.input', args, { from: 'phone' }); reply({ ok: true }); } catch (err) { reply({ ok: false, error: String(err.message || err).split('\n')[0].slice(0, 200) }); }
}

function revoke(id) {
  devices = devices.filter((d) => d.id !== id);
  saveDevices();
  for (const phone of [...phones]) { if (phone.device && phone.device.id === id) { if (phone.authed) { endPhone(phone, 1008); } else if (phone.conn) { phone.conn.close(1008); } } }
  cidsByDevice.delete(id);
  log('phone revoked', { device: id });
  sendStatus();
}

// ---------------------------------------------------------------- Link clients

/** The first message on the socket: a window or a client joins. */
function join(conn, m) {
  if (m.t !== 'hello') { conn.destroy(); return null; }
  if (m.role === 'client') {
    // The token (a chat's, or an outside client's) is kept in memory only and never logged. `chat`
    // is the chat a process runs in (FAUSTIAN_CHAT, set for agents): it gets no more than that chat.
    const client = { conn, id: crypto.randomBytes(4).toString('hex'), name: String((m.client && m.client.name) || 'client').slice(0, 60), calls: [], follows: new Set(), token: typeof m.token === 'string' ? m.token.slice(0, 200) : '', chatMark: typeof m.chat === 'string' ? m.chat.slice(0, 200) : '' };
    clients.add(client);
    clearTimeout(idleTimer);
    log('client connected', { client: client.id, name: client.name });
    mcpHub.joined(client);
    toClient(client, { t: 'welcome', protocol: PROTOCOL, features: FEATURES, client: client.id });
    return { kind: 'client', client };
  }
  const win = { conn, id: crypto.randomBytes(4).toString('hex'), label: '', chats: [], follows: new Map(), pending: new Map(), strings: null, languages: null };
  windows.set(win.id, win);
  clearTimeout(idleTimer);
  // A job's runner: a window with one chat and nothing else (see RUNNER_MESSAGES).
  if (m.role === 'runner') { win.label = String(m.label || '').slice(0, 100); jobs.runnerJoined(win, m.run || {}); }
  toWindow(win, { t: 'welcome', window: win.id, protocol: PROTOCOL, features: FEATURES, built: BUILT });
  return { kind: 'window', win };
}

function toClient(client, msg) { try { client.conn.write(JSON.stringify(msg) + '\n'); } catch { /* gone */ } }

/** What the caller may do: an agent's, an outside client's or the user's terminal's grants (see remote/agents.js). */
function grantsOf(client) { return mcpHub.who(client).grants; }

async function onClientMessage(client, m) {
  if (m.t !== 'call') { return; }
  const result = (data) => toClient(client, { ...data, t: 'result', id: m.id });
  const op = ops.byName[m.op];
  if (!op) { result({ ok: false, error: `unknown operation: ${m.op}` }); return; }
  const caller = mcpHub.who(client);
  const no = mcpHub.refusal(caller, op);
  if (no) { log('refused', { caller: caller.kind === 'client' ? caller.record.name : caller.label, op: op.name, why: no.slice(0, 80) }); result({ ok: false, error: no, code: caller.kind === 'unknown' ? 'NOT_CONNECTED' : 'REFUSED' }); return; }
  mcpHub.seen(caller);
  // At most 30 calls in 10 seconds from one client, as for phones; 120 from the user's own
  // terminal (the faustian command), whose scripts read many chats at once (docs/plans/faustian-cli.md).
  const now = Date.now();
  client.calls = client.calls.filter((x) => now - x < 10000);
  if (client.calls.length >= (caller.kind === 'terminal' ? 120 : 30)) { result({ ok: false, error: 'too many requests' }); return; }
  client.calls.push(now);
  const args = m.args && typeof m.args === 'object' ? m.args : {};
  // For another computer (`machine`, or a chat handle with a computer's prefix): its hub answers.
  const routed = peers.route(client, caller, op.name, args);
  if (routed) { const answer = await routed.catch((err) => ({ ok: false, error: err.message })); result(answer); return; }
  delete args.machine;
  const problem = ops.check(op, args);
  if (problem) { result({ ok: false, error: problem }); return; }
  let answer;
  try {
    answer = await runOp(client, op.name, args, caller);
  } catch (err) {
    answer = { ok: false, error: err.message };
  }
  // Every call of an agent or an outside client: who, what, which chat, how it went; never the text.
  if (caller.kind !== 'local' && op.name !== 'whoami') { log('call', { caller: caller.kind === 'client' ? caller.record.name : caller.label, op: op.name, ...(args.chat ? { chat: String(args.chat).slice(0, 60) } : {}), ok: !!answer.ok }); }
  result(answer);
}

/** Runs a Link operation for a caller; windows answer what only they know. */
async function runOp(client, name, args, caller = mcpHub.who(client)) {
  switch (name) {
    case 'whoami': {
      if (caller.kind === 'chat') {
        const me = allChats().find((x) => x.key === caller.key);
        return { ok: true, data: { role: 'chat', chat: caller.key, nickname: me ? me.nickname : '', grants: [...caller.grants], mayRunJobs: jobs.mayRun() && !caller.win.runner, mayCreateProjects: workitems.mayCreate(), mayBrowse: !caller.win.runner && !(caller.win.mcp && caller.win.mcp.browser === false), inJob: !!caller.win.runner } };
      }
      return { ok: true, data: { role: caller.kind === 'terminal' ? 'terminal' : 'client', client: client.id, name: caller.kind === 'client' ? caller.record.name : client.name, grants: [...caller.grants] } };
    }
    case 'chats.list': {
      let list = mcpHub.decorate(caller, allChats().map(chatSummary));
      // The owner's marks (chatflags.js) beside what chatSummary gives.
      const marked = new Map(allChats().map((x) => [x.key, x]));
      list = list.map((x) => ({ ...x, starred: !!(marked.get(x.key) || {}).starred, important: !!(marked.get(x.key) || {}).important }));
      if (args.window) { list = list.filter((x) => x.window === args.window); }
      if (args.state) { list = list.filter((x) => x.state === args.state); }
      return { ok: true, data: list };
    }
    case 'chat.read': {
      const found = findChat(args.chat);
      if (found.error) { return { ok: false, error: found.error }; }
      const no = await mcpHub.reach(caller, found, 'read');
      if (no) { log('refused', { caller: caller.label, op: name, why: no.slice(0, 80) }); return { ok: false, error: no }; }
      const answer = await ask(found.win, { kind: 'transcript', chat: found.chat, before: args.before, limit: args.limit, maxChars: args.maxChars });
      if (answer.ok && answer.data) { answer.data.chat = `${found.win.id}:${found.chat}`; }
      return answer;
    }
    case 'hub.status': return {
      ok: true,
      data: { protocol: PROTOCOL, phone: !!config.phone, phones: [...phones].filter(live).length, windows: [...windows.values()].filter((w) => !w.runner).map((w) => ({ id: w.id, label: w.label, chats: w.chats.length })), jobs: jobs.status() },
    };
    case 'chat.follow': {
      const found = findChat(args.chat);
      if (found.error) { return { ok: false, error: found.error }; }
      const key = `${found.win.id}:${found.chat}`;
      if (!client.follows.has(key)) { client.follows.add(key); follow(key); }
      const chat = allChats().find((x) => x.key === key);
      return { ok: true, data: { chat: key, nickname: chat.nickname, state: chat.state } };
    }
    case 'chat.unfollow': {
      const found = client.follows.has(args.chat) ? { key: args.chat } : findChat(args.chat);
      const key = found.key || (found.win ? `${found.win.id}:${found.chat}` : '');
      if (client.follows.delete(key)) { unfollow(key); }
      return { ok: true, data: { chat: key } };
    }
    // What each account spent per day, as the phone's Geçmiş screen has it; no window is needed.
    case 'usage.history': return { ok: true, data: phoneHistory.history(path.join(os.homedir(), '.faustian', 'usage'), args.days) };
    // The importer of Faustian 3 asks a window for a snapshot of Faustian's files; the window asks the user (the token), so it may take a while.
    case 'v2.export': {
      const win = firstWindow();
      if (!win) { return { ok: false, error: 'no Faustian window is open' }; }
      return ask(win, { kind: 'v2export' }, 10 * 60 * 1000);
    }
    case 'accounts.list': case 'projects.list': {
      const win = firstWindow();
      if (!win) { return { ok: false, error: 'no Faustian window is open' }; }
      return ask(win, { kind: name === 'accounts.list' ? 'accounts' : 'projects' });
    }
    default:
      if (peers.handles(name)) { return peers.run(client, name, args, caller); }
      if (jobs.handles(name)) {
        const who = caller.kind === 'client' ? { kind: 'client', label: caller.record.name } : { kind: caller.kind, label: caller.label, win: caller.win };
        return jobs.call(who, name, args);
      }
      if (workitems.handles(name)) { return workitems.fromClient(client, name, args, caller); }
      if (deviceSvc.handles(name)) { return { ok: true, data: await deviceSvc.call(name, args, { from: 'client', caller: caller.label, chat: caller.kind === 'chat' ? caller.chat : '' }) }; }
      // Docker lives in the windows for now (phase 1 of the Docker plan); the caller's grants go
      // with the request, and the window's Docker service applies the tier rules.
      if (name.startsWith('docker.')) {
        const win = firstWindow();
        if (!win) { return { ok: false, error: 'no Faustian window is open' }; }
        return ask(win, { kind: 'docker', op: name, args, grants: [...caller.grants] }, 60000);
      }
      return (await mcpHub.run(caller, client, name, args)) || { ok: false, error: `not built yet: ${name}` };
  }
}

/** Longest text of an item in a follow event; a streaming answer is sent whole each round. */
const FOLLOW_CHARS = 50000;

/** A window's round of changes as a Link event: the changed items as chat.read gives them. */
function updateEvent(chatKey, msg) {
  const order = Array.isArray(msg.order) ? msg.order : [];
  const items = (Array.isArray(msg.items) ? msg.items : []).map((i) => compact(i, order.indexOf(i.id), FOLLOW_CHARS)).filter((i) => i.at >= 0).sort((a, b) => a.at - b.at);
  const meta = msg.meta || {};
  return { t: 'event', event: 'chat.update', chat: chatKey, nickname: meta.nickname, state: meta.state, total: order.length, full: !!msg.full, items };
}

/** Followed chats that closed, or whose window did: their followers are told, and stop following. */
function dropGoneFollows() {
  const live = new Set(allChats().map((x) => x.key));
  for (const w of windows.values()) {
    for (const key of [...(w.watches || [])]) { if (!live.has(key)) { w.watches.delete(key); unfollow(key); toWindow(w, { t: 'watchGone', chat: key }); } }
  }
  for (const client of clients) {
    for (const key of client.follows) {
      if (live.has(key)) { continue; }
      client.follows.delete(key);
      unfollow(key);
      toClient(client, { t: 'event', event: 'chat.gone', chat: key });
    }
  }
}

/** A window's viewer tab follows a job's run: the run's updates go to that window, the first one whole. */
async function runWatch(win, chatKey, on) {
  if (!win.watches) { win.watches = new Set(); }
  if (!on) { if (win.watches.delete(chatKey)) { unfollow(chatKey); } return; }
  const w = windowOf(chatKey);
  if (!w || !w.win) { toWindow(win, { t: 'watchGone', chat: chatKey }); return; }
  if (!win.watches.has(chatKey)) { win.watches.add(chatKey); follow(chatKey); }
  const full = await ask(w.win, { kind: 'full', chat: w.chat });
  if (full.ok) { toWindow(win, { t: 'watched', chat: chatKey, msg: full.data }); }
}

/** What Link callers see of a chat in a list. */
function chatSummary(x) {
  // `startedBy`: the agent that started it (its chat's key when it is open, and its name), so agents
  // see the tree the user sees; no chat is left out for being started by an agent.
  const by = x.startedByAgent ? { startedBy: { ...(x.parentKey ? { key: x.parentKey } : {}), nickname: String(x.startedByName || (allChats().find((y) => y.key === x.parentKey) || {}).nickname || '') } } : {};
  return { key: x.key, window: x.window, windowLabel: x.windowLabel, nickname: x.nickname, tool: x.tool, ...(x.logo && x.logo !== x.tool ? { logo: x.logo } : {}), toolName: x.toolName, account: x.accountLabel, folder: x.cwd, project: x.project, title: x.title, state: x.state, ...(x.sleeping ? { sleeping: true } : {}), waitingPermission: x.state === 'permission', autoApprove: !!x.autoApprove, automatic: !!x.automatic, options: x.options || [], lastActivity: x.lastActivity || 0, ...(x.outcome ? { outcome: x.outcome } : {}), ...(x.childrenRunning ? { childrenRunning: x.childrenRunning } : {}), ...(x.resetsAt ? { resetsAt: x.resetsAt } : {}), ...by };
}

/**
 * A chat by its `<window>:<chat>` key or its nickname (whole, or its last word, as `@Name:` lines
 * have it). A nickname two chats share is an error naming both keys.
 */
function findChat(handle) {
  const text = String(handle || '').trim();
  const all = allChats();
  let hits = all.filter((x) => x.key === text);
  if (!hits.length) { hits = all.filter((x) => x.nickname.toLowerCase() === text.toLowerCase()); }
  if (!hits.length) { hits = all.filter((x) => x.nickname.split(/\s+/).pop().toLowerCase() === text.toLowerCase()); }
  if (!hits.length) { return { error: `no chat named ${text}` }; }
  if (hits.length > 1) { return { error: `${text} names ${hits.length} chats: ${hits.map((x) => `${x.nickname} (${x.key})`).join(', ')}` }; }
  const w = windowOf(hits[0].key);
  return { win: w.win, chat: w.chat };
}

// ---------------------------------------------------------------- staying awake, turning off

let awake = null;
let awakeTimer = null;
function keepAwake() {
  if (!config.keepAwake) { return; }
  clearTimeout(awakeTimer);
  awakeTimer = setTimeout(() => { if (awake) { awake.kill(); awake = null; } }, 60 * 60 * 1000);
  if (awake) { return; }
  awake = platform.keepAwake(process.pid);
  if (awake) { awake.on('error', () => { awake = null; }); awake.on('exit', () => { awake = null; }); }
}

/** Ends phone access: the methods, the phones, pairing and keep-awake. The socket stays up. */
function phoneOff(why) {
  const wasOn = config.phone;
  config.phone = false;
  config.expiresAt = 0;
  pairing = null;
  // The methods stay up while other computers are accepted (peers.js).
  if (peers.listening()) { syncMethods(false); } else { for (const entry of methods.values()) { entry.handle.stop(); } methods.clear(); }
  // Kept sessions end too: phone access is off.
  for (const phone of [...phones]) { if (phone.authed) { endPhone(phone, 1001); } else if (phone.conn) { phone.conn.close(1001); } }
  if (awake) { awake.kill(); awake = null; }
  clearTimeout(awakeTimer);
  if (wasOn) { log('phone access off', { why }); }
  if (peers.listening()) { sendStatus(); } else { toWindows({ t: 'status', on: false, why, methods: [], phones: 0, addresses: [], computers: peers.onlineCount() }); }
}

/**
 * The access time is over. By default (whenExpired 'all') phone access ends with its phones; with
 * 'pairing' only a pairing under way ends, and the paired phones stay connected and may come back.
 */
function timeOver() {
  if (config.whenExpired !== 'pairing') { phoneOff('expired'); return; }
  pairing = null;
  config.expiresAt = NEVER;
  log('phone access time over: pairing closed, paired phones stay');
  sendStatus();
}

/** Ends the hub itself: phone access, then the process. */
function stop(why) {
  peers.close();
  // A hub on its way out takes no one new: a job's tick at this moment starts the next hub.
  if (socketServer) { try { socketServer.close(); } catch { /* closed */ } }
  phoneOff(why);
  // phoneOff leaves the methods up while other computers are accepted. A hub that ends takes them
  // all down: a tunnel left running would point at a port nobody listens on, and keep running.
  for (const entry of methods.values()) { entry.handle.stop(); }
  methods.clear();
  // Runs go on in their own processes; the next hub adopts them when they join it.
  jobs.stop();
  // Devices Faustian booted are shut down when Faustian closes, not when a newer hub takes over.
  deviceSvc.close(why !== 'a window replaced the hub');
  log('hub stopped', { why });
  setTimeout(() => process.exit(0), 300);
}

// ---------------------------------------------------------------- start

function startLocal(done) {
  // The tunnels forward here; nothing else listens beyond this computer.
  localServer = http.createServer(serveHttp);
  localServer.on('upgrade', onUpgrade);
  localServer.listen(0, '127.0.0.1', () => { localPort = localServer.address().port; done(); });
}

let socketServer = null;
function startSocket() {
  const server = net.createServer((conn) => {
    // The first message says who connects: a window (`role: 'window'`, or no role, as windows of
    // older builds) or a Link client (`role: 'client'`), which can only call operations.
    let peer = null;
    // Read in linear time: a window's answer can be megabytes (see lines.js).
    const read = lineReader((line) => {
      if (conn.destroyed) { return; }
      let m;
      try { m = JSON.parse(line); } catch { return; }
      try {
        if (!peer) { peer = join(conn, m); }
        if (peer && peer.kind === 'window') { onWindowMessage(peer.win, m); }
        if (peer && peer.kind === 'client') { onClientMessage(peer.client, m); }
      } catch (err) { log('socket message failed', { error: err.message }); }
    }, 64 * 1024 * 1024);
    conn.on('data', (chunk) => { if (!read(chunk)) { conn.destroy(); } });
    conn.on('close', () => {
      if (peer && peer.kind === 'window') {
        windows.delete(peer.win.id); peers.windowGone(peer.win); mcpHub.windowGone(peer.win); deviceSvc.gone(peer.win.id);
        for (const key of peer.win.watches || []) { unfollow(key); }
        if (peer.win.runner) { jobs.runnerGone(peer.win); }
        broadcastChats(); dropGoneFollows(); workitems.chatsChanged();
      }
      if (peer && peer.kind === 'client') { clients.delete(peer.client); peers.clientGone(peer.client); mcpHub.clientGone(peer.client); for (const key of peer.client.follows) { unfollow(key); } }
      idleCheck();
    });
    conn.on('error', () => {});
  });
  server.on('error', (err) => {
    if (err.code !== 'EADDRINUSE') { log('socket failed', { error: err.message }); process.exit(1); }
    // Another hub may be running; if nobody answers there, the socket is left over from a crash.
    const probe = net.connect(SOCK);
    probe.on('connect', () => { probe.end(); log('another hub is running'); process.exit(0); });
    probe.on('error', () => { platform.clearStaleSocket(SOCK); server.listen(SOCK); });
  });
  socketServer = server;
  server.listen(SOCK, () => {
    platform.protectSocket(SOCK);
    log('hub started', { pid: process.pid, port: localPort });
    // The scheduler starts once this hub owns the socket: a second hub started at the same moment exits.
    try { jobs.start(); } catch (err) { log('jobs failed to start', { error: err.message }); }
  });
}

let idleTimer = null;
function idleCheck() {
  clearTimeout(idleTimer);
  // Runners count as windows; runs waiting for a slot keep the hub too, and so does a computer
  // without a screen while it accepts other computers (faustian machine accept).
  const busy = () => windows.size || clients.size || jobs.busy() || peers.listening();
  if (!windows.size && !clients.size && !jobs.busy()) { idleTimer = setTimeout(() => { if (busy()) { idleCheck(); } else { stop('no window open'); } }, IDLE_EXIT); }
}
setInterval(() => { if (config.phone && Date.now() > config.expiresAt) { timeOver(); } }, 30000);
process.on('SIGTERM', () => stop('stopped'));

workitems.init({ windows: () => windows, toWindow, toWindows, toPhones, ask, allChats, log });
// The network changed or the computer woke: served on the new addresses at once (the phones are
// told them by setMethod), and announced again to the computers nearby.
netwatch.watch({
  onChange: ({ woke, changed }) => {
    log('network changed', { woke, changed });
    const lanMethod = methods.get('lan');
    if (lanMethod && lanMethod.handle.sync) { lanMethod.handle.sync(); }
    peers.netChanged();
  },
});
// Faustian 3 owns this folder (owner.json): its hub is the one to run, so this one never starts.
const dataOwner = ownerFile.read(path.join(os.homedir(), '.faustian'));
if (ownerFile.standsDown(dataOwner)) {
  log(dataOwner.state === 'unknown' ? 'owner.json cannot be read: this hub does not start' : 'the data folder is managed by Faustian 3: this hub does not start', { owner: dataOwner.state, why: dataOwner.why });
  process.exit(0);
} else {
  startLocal(() => { startSocket(); syncMethods(false); idleCheck(); });
}

