// Faustian across computers (docs/plans/multi-machine.md), the hub's part: the links with other
// computers (machines.json, owner-only, beside devices.json), their connections (one per pair,
// dialled by whichever side can, kept alive, dialled again with backoff), pairing on both sides,
// and the forwarding of requests. Hubs talk to hubs; windows never talk to another computer.
//
// The computer acted on decides, always: what another computer may do here is the grants this side
// keeps for it (link/machines.js), checked here for every request and again by the window for what
// reaches a chat. Accounts never leave their computer: requests name an account by id, and nothing
// about its folder, sign-in or keys is sent.
//
// On the wire, after the handshake (remote/handshake.js), every frame is the phone's encrypted
// `channel`, carrying:
//   { t: 'ready', name, version, grants, addresses, fingerprint }   who I am, what you may do here
//   { t: 'call', id, op, args, from } → { t: 'result', id, ok, data, error, code }
//   { t: 'chats', list }  { t: 'update', chat, msg }  { t: 'gone', chat }   for what the other sees
//   { t: 'event', seq, ev }  kept for 24 hours and replayed after { t: 'resume', last }
//   { t: 'ping' } / { t: 'pong' }, { t: 'grants', grants }, { t: 'addresses', list }, { t: 'revoked' }
const os = require('os');
const crypto = require('crypto');
const ws = require('./ws');
const c = require('./crypto');
const hs = require('./handshake');
const grantsOf = require('../link/machines');
const files = require('./files');
const platform = require('../platform');

/** An access time that does not end (expiryHours 0): the latest time a Date holds. */
const NEVER = 8.64e15;
const mdns = require('./mdns');

/** What the wire speaks; a call the other side does not know is answered `unknown-op`. */
const WIRE = 1;
/** How long a pairing link lasts (five minutes; shorter in tests). */
const PAIR_FOR = Number(process.env.FAUSTIAN_MACHINES_PAIR_MS) || 5 * 60 * 1000;
const APPROVE_FOR = 2 * 60 * 1000;
const PING_EVERY = Number(process.env.FAUSTIAN_MACHINES_PING_MS) || 20000;
const MISSED = 3;
const KEEP_EVENTS = 24 * 3600 * 1000;
const MAX_EVENTS = 500;
const UNSEEN_DROP = 90 * 24 * 3600 * 1000;
const MAX_ADDRESSES = 8;
const UPLOAD_MAX = 20 * 1024 * 1024;
const FILE_MAX = 2 * 1024 * 1024;
const READS_PER_MINUTE = 60;
const ACTIONS = { self: 120, other: 30 };
const AGENT_MESSAGES_HOUR = 60;
const AGENT_STARTS_HOUR = 6;
const CHAIN_MAX = 4;
const MAX_WAIT = 60000;
const CALL_TIMEOUT = 150000;

const now = () => Date.now();
const newId = (n = 8) => crypto.randomBytes(n).toString('hex');
/** A link's id: never eight hex digits (a window's id), so keys can be told apart. */
const linkId = () => `m${crypto.randomBytes(8).toString('base64url').replace(/[^a-zA-Z0-9]/g, '').toLowerCase().slice(0, 10).padEnd(10, '0')}`;
const isWindowId = (s) => /^[0-9a-f]{8}$/.test(String(s));

/**
 * @param {object} hub What the hub gives: its key, files, windows, clients and helpers.
 */
function create(hub) {
  const { log } = hub;
  const myFp = hub.fingerprint;
  const myName = () => settings.name || os.hostname().replace(/\.local$/, '');
  // The app's version (2.0.0-beta.2), not the extension's: what `faustian --version` says.
  const VERSION = require('../appversion').appVersion() || '0.0.0';

  // ------------------------------------------------------------ the links, kept

  /** @type {object[]} */
  let links = hub.readJson('machines.json', []);
  if (!Array.isArray(links)) { links = []; }
  const save = () => hub.writeJson('machines.json', links);
  // A computer of mine unseen for 90 days is dropped, as the plan says.
  {
    const before = links.length;
    links = links.filter((l) => l.owner !== 'self' || !l.lastSeen || now() - l.lastSeen < UNSEEN_DROP);
    if (links.length !== before) { save(); log('computers dropped', { unseen: before - links.length }); }
  }

  /** What the windows set: machine access, the settings of faustian.machines.*. */
  /** `kept`: the time ran out with whenExpired 'pairing', so linked computers are still taken. */
  let access = { on: false, expiresAt: 0, kept: false };
  let settings = { expiryHours: 12, agentReach: 'ask', outboxHours: 1, privateNetworks: false, discovery: true, denyFiles: [], name: '' };
  /** The one pairing in progress on this side, as the target: `{code, expires, window, owner}`. */
  let pairing = null;
  /** Questions to the user (pairing approvals) waiting for a window's answer. */
  const asks = new Map();
  /** Pairing questions put to a terminal, by question id: its Link client. */
  const askedClients = new Map();

  /** Per link, what outlives a connection. */
  const states = new Map();
  function stateOf(id) {
    let s = states.get(id);
    if (!s) {
      s = {
        peer: null, // the live connection
        chats: [], // their chats, as they last said
        kept: [], seq: 0, // events kept for them (this side's replies to their messages)
        lastSeq: 0, // the last of their events this side saw
        seenOids: new Map(), // outbox ids already delivered here, for 24 hours
        outbox: [], // messages to their chats while they are offline
        subs: new Map(), // their chat key → Set of subscribers here (windows, Link clients)
        sent: new Map(), // this side's message id → message record (in mcpHub.messages)
        theirMsgs: new Map(), // our window's message id → { aid, targetKey, chain }
        agentMsgs: [], agentStarts: [], actions: [], reads: [],
        retry: null, wait: 1000, dialing: false, since: 0, error: '', removed: false,
        startedHere: new Set(), // chat keys here started from that computer
        crossLinks: new Set(), // `<their chat>><my chat>` allowed to reach each other
      };
      states.set(id, s);
    }
    return s;
  }

  const linkById = (id) => links.find((l) => l.id === id) || null;
  /** A computer by id, name or a unique start of either; '' gives null. Two matches is an error. */
  function resolve(handle) {
    const text = String(handle || '').trim();
    if (!text) { return { link: null }; }
    const lower = text.toLowerCase();
    const tries = [(l) => l.id === text, (l) => l.name.toLowerCase() === lower, (l) => l.id.startsWith(text) || l.name.toLowerCase().startsWith(lower)];
    for (const test of tries) {
      const hits = links.filter(test);
      if (hits.length === 1) { return { link: hits[0] }; }
      if (hits.length > 1) { return { error: `${text} names ${hits.length} computers: ${hits.map((l) => l.name).join(', ')}` }; }
    }
    return { error: `no computer named ${text} (see faustian machines)` };
  }

  const online = (l) => { const s = states.get(l.id); return !!(s && s.peer && s.peer.ready); };

  // ------------------------------------------------------------ access

  /** Whether this hub takes computers now: machine access on, or a link kept accepting. */
  function listening() {
    if (access.on && now() > access.expiresAt) { accessOff('expired'); }
    return access.on || (access.kept && links.length > 0) || links.some((l) => l.keepAccepting);
  }

  let expiryTimer = null;
  function accessOn(hours, ms) {
    const wasOn = access.on;
    // `ms`: a shorter time, for tests of the expiry.
    // 0 hours (asked, or the setting when none is asked): on until it is turned off.
    const h = hours === undefined || hours === null ? Number(settings.expiryHours) : Number(hours);
    access = { on: true, kept: false, expiresAt: Number(ms) > 0 ? now() + Number(ms) : h === 0 ? NEVER : now() + Math.max(1, h || 12) * 3600 * 1000 };
    if (!wasOn) { log('computer access on', { until: new Date(access.expiresAt).toISOString() }); }
    // Off when the time is over, to the second (the half-minute check alone left it shown as on).
    clearTimeout(expiryTimer);
    if (access.expiresAt < NEVER) { expiryTimer = setTimeout(() => { if (access.on && now() >= access.expiresAt) { accessOff('expired'); } }, Math.min(access.expiresAt - now() + 50, 2 ** 31 - 1)); expiryTimer.unref(); }
    hub.syncMethods();
    changed();
  }

  function accessOff(why) {
    if (!access.on && !access.kept) { return; }
    // With whenExpired 'pairing' only taking new computers ends when the time is over.
    const kept = why === 'expired' && settings.whenExpired === 'pairing';
    access = { on: false, expiresAt: 0, kept };
    pairing = null;
    log('computer access off', { why, kept });
    if (kept) { hub.syncMethods(); changed(); return; }
    // Connections the other side dialled end, unless their link is kept accepting.
    for (const l of links) {
      const s = states.get(l.id);
      if (s && s.peer && !s.peer.dialed && !l.keepAccepting) { s.peer.conn.close(1001); }
    }
    hub.syncMethods();
    changed();
  }
  setInterval(() => { if (access.on && now() > access.expiresAt) { accessOff('expired'); } }, 30000).unref();

  /** This hub's addresses for other computers: those of its methods (and loopback in tests). */
  function myAddresses() {
    const list = [...hub.addresses()];
    if (process.env.FAUSTIAN_MACHINES_LOOPBACK && hub.localPort()) { list.push(`http://127.0.0.1:${hub.localPort()}`); }
    return [...new Set(list)];
  }

  // ------------------------------------------------------------ telling the windows

  let changedTimer = null;
  /** The windows' list of computers, sent a moment after anything about them changes. */
  function changed() {
    if (changedTimer) { return; }
    changedTimer = setTimeout(() => { changedTimer = null; hub.toWindows({ t: 'machineEvent', event: 'machines', list: listFor(), access: accessInfo() }); hub.sendStatus(); }, 100);
  }
  const accessInfo = () => ({ on: access.on, expiresAt: access.expiresAt, pairing: !!pairing, addresses: myAddresses().length });

  /** The computers as the windows show them. Nothing secret: no keys, no codes. */
  function listFor() {
    return links.map((l) => {
      const s = stateOf(l.id);
      return {
        id: l.id, name: l.name, owner: l.owner, online: online(l), lastSeen: l.lastSeen || 0, since: s.since || l.lastSeen || 0,
        created: l.created, expires: l.expires || 0, keepAccepting: !!l.keepAccepting, fingerprint: l.fingerprint,
        grants: l.grants, theirGrants: l.theirGrants || grantsOf.NOTHING, version: l.version || '',
        address: s.peer ? s.peer.url || '' : '', addresses: (l.addresses || []).length, error: s.error || '',
        chats: s.chats.map((x) => ({ ...x, key: `${l.id}:${x.key}`, machine: { id: l.id, name: l.name } })),
        outbox: s.outbox.map((o) => ({ id: o.oid, chat: `${l.id}:${o.chat}`, text: o.text.slice(0, 200), created: o.created })),
        startedHere: [...s.startedHere].filter((k) => hub.allChats().some((x) => x.key === k)).length,
      };
    });
  }

  /** How many computers are connected, for the status bar. */
  const onlineCount = () => links.filter(online).length;

  // ------------------------------------------------------------ the connection

  function send(peer, msg) { if (peer && peer.channel && !peer.closed) { try { peer.conn.send(JSON.stringify(peer.channel.wrap(msg))); } catch { /* gone */ } } }

  /** Reads the next plain (handshake) message of a connection, or null after `ms`. */
  function nextPlain(conn, ms = 10000) {
    const box = boxOf(conn);
    return new Promise((resolve) => {
      const parsed = (text) => { try { resolve(JSON.parse(text)); } catch { resolve(null); } };
      if (box.queue.length) { parsed(box.queue.shift()); return; }
      const timer = setTimeout(() => { box.waiter = null; resolve(null); }, ms);
      box.waiter = (text) => { clearTimeout(timer); parsed(text); };
      conn.once('close', () => { clearTimeout(timer); if (box.waiter) { box.waiter = null; resolve(null); } });
    });
  }

  /**
   * A connection's messages, none lost between the steps of a handshake. Two messages can arrive
   * in one piece (the other side's `confirm` and the first encrypted one right behind it), and
   * the connection hands both over at once: a step that waits for one message would take the
   * first and the second would reach nobody. So one listener stays for the connection's life
   * and keeps what nobody waits for yet, for the next step (nextPlain) or the channel (attach).
   */
  function boxOf(conn) {
    if (conn.box) { return conn.box; }
    const box = { queue: [], waiter: null, handler: null };
    conn.on('message', (text) => {
      if (box.handler) { box.handler(text); }
      else if (box.waiter) { const w = box.waiter; box.waiter = null; w(text); }
      else { box.queue.push(text); }
    });
    conn.box = box;
    return box;
  }

  /**
   * A connection whose handshake is done: from now on every frame is encrypted. `pairingWith`:
   * a connection made for pairing, which becomes a link only when both users said yes.
   */
  function attach(conn, channel, { link, dialed, url, pairingWith }) {
    const peer = { conn, channel, link, dialed, url: url || '', ready: false, closed: false, pending: new Map(), next: 1, missed: 0, pingTimer: null, follows: new Set(), pairingWith: pairingWith || null, client: null };
    const take = (text) => {
      let frame; try { frame = JSON.parse(text); } catch { conn.close(1003); return; }
      const m = channel.unwrap(frame);
      if (!m) { log('computer message refused', { machine: peer.link ? peer.link.id : 'pairing' }); conn.close(1008); return; }
      peer.missed = 0;
      onMessage(peer, m).catch((err) => log('computer message failed', { error: err.message }));
    };
    // What arrived behind the handshake's last message goes first, in its order, once the caller
    // of attach has the peer; until then new messages wait behind it.
    const box = boxOf(conn);
    setImmediate(() => { while (box.queue.length) { take(box.queue.shift()); } box.handler = take; });
    conn.on('close', () => closed(peer));
    if (link) { up(peer); }
    return peer;
  }

  /** A link's connection is up: the one connection left standing wins, the other closes. */
  function up(peer) {
    const l = peer.link;
    const s = stateOf(l.id);
    const old = s.peer;
    if (old && old !== peer && !old.closed) {
      // Both sides dialled at once: keep the one dialled by the side with the smaller key, so both agree.
      const oldDialer = old.dialed ? myFp : l.fingerprint;
      const newDialer = peer.dialed ? myFp : l.fingerprint;
      const keepOld = oldDialer !== newDialer && oldDialer < newDialer;
      if (keepOld) { peer.closed = true; peer.conn.close(4000); return; }
      old.replaced = true;
      old.conn.close(4000);
    }
    s.peer = peer;
    s.error = '';
    clearTimeout(s.retry);
    s.retry = null;
    s.wait = 1000;
    peer.pingTimer = setInterval(() => {
      if (++peer.missed > MISSED) { log('computer missed pings', { machine: l.id }); peer.conn.close(1001); return; }
      send(peer, { t: 'ping' });
    }, PING_EVERY);
    send(peer, { t: 'ready', name: myName(), version: VERSION, wire: WIRE, grants: l.grants, addresses: myAddresses(), fingerprint: myFp });
    send(peer, { t: 'resume', last: s.lastSeq });
  }

  function closed(peer) {
    if (peer.closed && !peer.link) { return; }
    peer.closed = true;
    clearInterval(peer.pingTimer);
    for (const [, p] of peer.pending) { clearTimeout(p.timer); p.resolve({ ok: false, error: 'the connection closed', code: 'OFFLINE' }); }
    peer.pending.clear();
    if (peer.pairingWith) { peer.pairingWith.fail('the connection closed'); }
    if (!peer.link) { return; }
    const l = peer.link;
    const s = stateOf(l.id);
    for (const key of peer.follows) { hub.unfollow(key); }
    peer.follows.clear();
    if (s.peer !== peer) { return; }
    s.peer = null;
    if (peer.ready) {
      s.since = now();
      log('computer disconnected', { machine: l.id });
      // Their open tabs here show the last snapshot, read only, with a banner.
      for (const [key, set] of s.subs) { for (const sub of set) { if (sub.kind === 'window') { hub.toWindow(sub.win, { t: 'machineEvent', event: 'offline', key: `${l.id}:${key}` }); } } }
    }
    changed();
    if (!s.removed && linkById(l.id)) { scheduleDial(l, peer.replaced ? 200 : undefined); }
  }

  // ------------------------------------------------------------ dialling

  /** Dials again later: 1 s, doubling, at most a minute; at once when the network changes. */
  function scheduleDial(l, wait) {
    const s = stateOf(l.id);
    if (s.retry || s.peer || s.removed || !(l.addresses || []).length) { return; }
    const delay = wait !== undefined ? wait : s.wait;
    s.wait = Math.min(s.wait * 2, 60000);
    s.retry = setTimeout(() => { s.retry = null; dial(l).catch(() => {}); }, delay);
    if (s.retry.unref) { s.retry.unref(); }
  }

  /** Tries the link's addresses in order until one completes the handshake. */
  async function dial(l, extra = []) {
    const s = stateOf(l.id);
    if (s.peer || s.dialing || s.removed) { return !!s.peer; }
    s.dialing = true;
    try {
      const urls = [...new Set([...extra, ...(l.addresses || [])])];
      for (const url of urls) {
        if (s.peer || s.removed) { return !!s.peer; }
        let conn;
        try { conn = await ws.connect(url, { timeout: 8000 }); } catch (err) { s.error = err.message; continue; }
        const f = hs.fresh();
        conn.send(JSON.stringify({ v: hs.VERSION, t: 'mhello', link: l.id, n: c.b64(f.nonce), e: f.eph.pub }));
        const reply = await nextPlain(conn);
        if (!reply || reply.t !== 'mhello') {
          s.error = reply && reply.e ? reply.e : 'no answer';
          if (reply && reply.e === 'unknown-machine') { log('computer does not know this link', { machine: l.id }); }
          conn.close(1000);
          continue;
        }
        let k;
        try {
          k = hs.derive({ caller: true, myStaticPriv: hub.key.priv, myEphPriv: f.eph.priv, myStatic: hub.hubPub, myEph: c.unb64(f.eph.pub), theirStatic: c.unb64(l.pub), theirEph: c.unb64(reply.e || ''), myNonce: f.nonce, theirNonce: c.unb64(reply.n || '') });
        } catch { conn.close(1008); continue; }
        conn.send(JSON.stringify({ t: 'confirm', m: c.b64(k.mine) }));
        const conf = await nextPlain(conn);
        if (!conf || conf.t !== 'confirm' || !hs.confirmed(k.theirs, conf.m)) { s.error = 'wrong key'; log('computer handshake refused', { machine: l.id, why: 'confirmation' }); conn.close(1008); continue; }
        attach(conn, c.channel(k.channelKeys), { link: l, dialed: true, url });
        return true;
      }
      changed();
      return false;
    } finally {
      s.dialing = false;
      if (!s.peer) { scheduleDial(l); }
    }
  }

  // ------------------------------------------------------------ the local network (mDNS)

  // Advertised while this computer accepts computers and serves on the local network; browsed
  // while a linked computer is offline. Test hubs (loopback only) never touch the network.
  let advertised = null;
  let browser = null;
  function syncDiscovery() {
    if (process.env.FAUSTIAN_MACHINES_LOOPBACK) { return; }
    const on = settings.discovery !== false;
    const lan = myAddresses().map((a) => /^http:\/\/(?!127\.)[^/]+:(\d+)$/.exec(a)).find(Boolean);
    const want = on && lan && listening() ? `${mdns.tag(hub.hubPub)}:${lan[1]}` : '';
    if ((advertised && advertised.key) !== want) {
      if (advertised) { advertised.stop(); }
      advertised = want ? { key: want, ...mdns.advertise(want.split(':')[0], Number(lan[1])) } : null;
    }
    const look = on && links.some((l) => !online(l) && !stateOf(l.id).removed);
    if (look && !browser) { browser = mdns.browse(foundNearby); }
    if (!look && browser) { browser.stop(); browser = null; }
  }

  /** A computer seen on the local network: a linked one, if today's name is its. */
  function foundNearby(name, host, port) {
    for (const l of links) {
      if (online(l) || mdns.tag(l.pub) !== name) { continue; }
      log('computer found nearby', { machine: l.id });
      learnAddresses(l, [`http://${host}:${port}`]);
      save();
      const s = stateOf(l.id);
      if (!s.peer && !s.dialing) { clearTimeout(s.retry); s.retry = null; s.wait = 1000; scheduleDial(l, 0); }
    }
  }

  /** Every link that is not connected is dialled again now (the network changed, the system woke). */
  function dialAll(reset) {
    for (const l of links) {
      const s = stateOf(l.id);
      if (s.peer) { continue; }
      if (reset) { clearTimeout(s.retry); s.retry = null; s.wait = 1000; }
      scheduleDial(l, reset ? 0 : undefined);
    }
  }
  /**
   * The hub saw the network change or the computer wake (remote/netwatch.js): computers not
   * connected are dialled now, and this one is announced again on the local network, since the
   * announcement made on the network before may not have reached the one it is on now.
   */
  function netChanged() {
    dialAll(true);
    if (advertised) { advertised.stop(); advertised = null; }
    if (browser) { browser.stop(); browser = null; }
    syncDiscovery();
  }
  // A new network, or a system that slept (the timer comes late), means trying at once.
  let lastNet = JSON.stringify(Object.keys(os.networkInterfaces()).sort());
  let lastTick = now();
  setInterval(() => {
    const net = JSON.stringify(Object.keys(os.networkInterfaces()).sort());
    const woke = now() - lastTick > 30000;
    lastTick = now();
    if (net !== lastNet || woke) { lastNet = net; dialAll(true); }
    syncDiscovery();
  }, 10000).unref();

  // ------------------------------------------------------------ being dialled

  /**
   * The first message of a WebSocket at /ws: a computer's (version 2) is taken here, and true
   * is returned; anything else is left to the phone's code.
   */
  function incoming(conn, text) {
    let f; try { f = JSON.parse(text); } catch { return false; }
    if (!f || f.v !== hs.VERSION) { return false; }
    boxOf(conn); // from here on nothing this computer sends is lost, whatever accept waits for
    accept(conn, f).catch((err) => { log('computer handshake failed', { error: err.message }); conn.close(1008); });
    return true;
  }

  async function accept(conn, f) {
    const refuse = (e, why) => { log('computer refused', { why: why || e }); conn.send(JSON.stringify({ t: 'error', e })); conn.close(1008); };
    if (f.t === 'mhello') {
      const l = linkById(String(f.link || ''));
      if (!l) { refuse('unknown-machine'); return; }
      if (!access.on && !access.kept && !l.keepAccepting) { refuse('off', 'not accepting'); return; }
      const mine = hs.fresh();
      let k;
      try {
        k = hs.derive({ caller: false, myStaticPriv: hub.key.priv, myEphPriv: mine.eph.priv, myStatic: hub.hubPub, myEph: c.unb64(mine.eph.pub), theirStatic: c.unb64(l.pub), theirEph: c.unb64(f.e || ''), myNonce: mine.nonce, theirNonce: c.unb64(f.n || '') });
      } catch { refuse('handshake'); return; }
      conn.send(JSON.stringify({ t: 'mhello', n: c.b64(mine.nonce), e: mine.eph.pub }));
      const conf = await nextPlain(conn);
      if (!conf || conf.t !== 'confirm' || !hs.confirmed(k.theirs, conf.m)) { log('computer handshake refused', { machine: l.id, why: 'confirmation' }); conn.close(1008); return; }
      conn.send(JSON.stringify({ t: 'confirm', m: c.b64(k.mine) }));
      attach(conn, c.channel(k.channelKeys), { link: l, dialed: false });
      return;
    }
    if (f.t === 'mpair') {
      const theirPub = c.unb64(f.pub || '');
      const nonce = c.unb64(f.n || '');
      if (theirPub.length !== 32 || nonce.length !== 16) { refuse('handshake'); return; }
      const body = c.openPairing(hub.key.priv, theirPub, nonce, c.unb64(f.box || ''));
      const given = Buffer.from(String((body && body.code) || ''));
      const want = Buffer.from(pairing ? pairing.code : '');
      const ok = !!body && !!pairing && now() <= pairing.expires && given.length === want.length && want.length > 0 && crypto.timingSafeEqual(given, want);
      if (!ok) { refuse('pairing-code', !pairing ? 'not pairing' : now() > pairing.expires ? 'expired' : 'code'); return; }
      if (links.some((l) => l.pub === c.b64(theirPub))) { refuse('already-paired'); return; }
      const asked = pairing;
      pairing = null; // one computer per code
      changed();
      const mine = hs.fresh();
      let k;
      try {
        k = hs.derive({ caller: false, myStaticPriv: hub.key.priv, myEphPriv: mine.eph.priv, myStatic: hub.hubPub, myEph: c.unb64(mine.eph.pub), theirStatic: theirPub, theirEph: c.unb64(f.e || ''), myNonce: mine.nonce, theirNonce: nonce });
      } catch { refuse('handshake'); return; }
      conn.send(JSON.stringify({ t: 'mhello', n: c.b64(mine.nonce), e: mine.eph.pub }));
      const conf = await nextPlain(conn);
      if (!conf || conf.t !== 'confirm' || !hs.confirmed(k.theirs, conf.m)) { conn.close(1008); return; }
      conn.send(JSON.stringify({ t: 'confirm', m: c.b64(k.mine) }));
      const name = String(body.name || 'Computer').replace(/[\r\n]/g, ' ').slice(0, 60);
      const compare = c.compareCode(hub.hubPub, theirPub);
      const pending = { fail: () => {} };
      const peer = attach(conn, c.channel(k.channelKeys), { pairingWith: pending });
      const theirs = new Promise((resolve) => { pending.answer = resolve; pending.fail = () => resolve(false); });
      send(peer, { t: 'pairAsk', name: myName(), compare });
      // The first no ends it on both sides: the question still shown here is closed with it.
      const hereAsk = askUser(asked.window, { side: 'target', name, compare });
      const thereAnswer = Promise.race([theirs, new Promise((r) => setTimeout(() => r(false), APPROVE_FOR))]);
      const [here, there] = await new Promise((done) => {
        const got = [undefined, undefined];
        const settle = () => { if (got.includes(false) || (got[0] !== undefined && got[1] !== undefined)) { done(got); } };
        hereAsk.then((ok) => { got[0] = !!ok; settle(); });
        thereAnswer.then((ok) => { got[1] = !!ok; settle(); });
      });
      if (here === undefined) { hereAsk.cancel(); }
      if (!here || !there || peer.closed) {
        log('computer pairing refused', { name, here, there });
        send(peer, { t: 'pairRefused', by: !here ? 'target' : 'caller' });
        if (asked.window && asked.window.client) { hub.toClient(asked.window.client, { t: 'event', event: 'machine.pairRefused', name, by: !here ? 'here' : 'there' }); }
        setTimeout(() => conn.close(1000), 200);
        return;
      }
      const l = { id: linkId(), name: uniqueName(name), pub: c.b64(theirPub), fingerprint: c.fingerprint(theirPub), owner: asked.owner, created: now(), lastSeen: now(), expires: 0, keepAccepting: false, grants: grantsOf.defaults(asked.owner), theirGrants: grantsOf.NOTHING, addresses: [], version: String(body.version || '').slice(0, 40) };
      links.push(l);
      save();
      log('computer paired', { machine: l.id, name: l.name, owner: l.owner, side: 'target' });
      send(peer, { t: 'paired', link: l.id, name: myName(), grants: l.grants });
      peer.pairingWith = null;
      peer.link = l;
      hub.toWindows({ t: 'machineEvent', event: 'paired', id: l.id, name: l.name, side: 'target' });
      if (asked.window && asked.window.client) { hub.toClient(asked.window.client, { t: 'event', event: 'machine.paired', id: l.id, name: l.name }); }
      up(peer);
      changed();
      return;
    }
    refuse('first message');
  }

  /** A name no other link has, and that no window id or key could be mistaken for. */
  function uniqueName(name, except) {
    let base = String(name || 'Computer').replace(/[:\r\n]/g, ' ').trim().slice(0, 40) || 'Computer';
    if (isWindowId(base)) { base = `${base} computer`; }
    let out = base;
    for (let n = 2; links.some((l) => l !== except && l.name.toLowerCase() === out.toLowerCase()); n++) { out = `${base} ${n}`; }
    return out;
  }

  /** Asks the user of this computer (the window that started it, else every window); false after two minutes. */
  function askUser(windowId, question) {
    const id = newId();
    const asking = new Promise((resolve) => {
      const timer = setTimeout(() => { asks.delete(id); hub.toWindows({ t: 'machineEvent', event: 'pairDone', id }); resolve(false); }, APPROVE_FOR);
      asks.set(id, (ok) => { clearTimeout(timer); asks.delete(id); askedClients.delete(id); hub.toWindows({ t: 'machineEvent', event: 'pairDone', id }); resolve(!!ok); });
      // A terminal (`faustian machine accept` or `add`) is asked as a Link event, answered with machine.answer.
      if (windowId && typeof windowId === 'object' && windowId.client) {
        askedClients.set(id, windowId.client);
        hub.toClient(windowId.client, { t: 'event', event: 'machine.pairAsk', ask: id, ...question });
        return;
      }
      const msg = { t: 'machineEvent', event: 'pairAsk', id, ...question };
      const win = hub.windows.get(windowId);
      if (win) { hub.toWindow(win, msg); } else { hub.toWindows(msg); }
    });
    /** The other side ended the pairing: the question is closed as a no (pairDone to the windows). */
    asking.cancel = () => { const a = asks.get(id); if (a) { a(false); } };
    return asking;
  }

  // ------------------------------------------------------------ pairing, as the caller

  /** `faustian-pair:<addresses>#c=<code>&h=<fingerprint>` (or `l=<link>` for a reconnect link). */
  function parseLink(text) {
    const s = String(text || '').trim();
    const m = /^faustian-pair:(?:\/\/)?([^#\s]*)#(\S+)$/.exec(s);
    if (!m) { return null; }
    const params = new URLSearchParams(m[2]);
    const addresses = m[1].split(',').map((a) => { try { return decodeURIComponent(a); } catch { return ''; } }).filter((a) => /^https?:\/\//.test(a)).slice(0, MAX_ADDRESSES);
    return { addresses, code: params.get('c') || '', fingerprint: params.get('h') || '', link: params.get('l') || '' };
  }

  /** The other hub's public key, from its /k (as the phone gets it), checked against the fingerprint. */
  function fetchKey(url, fingerprint) {
    return new Promise((resolve) => {
      let u; try { u = new URL('/k', url); } catch { resolve(null); return; }
      const mod = u.protocol === 'https:' ? require('https') : require('http');
      const req = mod.get(u, { timeout: 8000 }, (res) => {
        let body = '';
        res.on('data', (d) => { body += d; if (body.length > 10000) { req.destroy(); } });
        res.on('end', () => {
          try {
            const j = JSON.parse(body);
            const pub = c.unb64(j.pub || '');
            resolve(pub.length === 32 && c.fingerprint(pub) === fingerprint ? { pub, name: String(j.computer || '') } : { wrong: true });
          } catch { resolve(null); }
        });
      });
      req.on('timeout', () => req.destroy());
      req.on('error', () => resolve(null));
    });
  }

  /**
   * Pairs with the computer of a pairing link: both users compare the six digits. Resolves with
   * the new link, or rejects with why not.
   */
  async function addByLink(text, windowId) {
    const p = parseLink(text);
    if (!p || !p.code || !p.fingerprint || !p.addresses.length) { throw new Error('not a pairing link'); }
    if (links.some((l) => l.fingerprint === p.fingerprint)) { throw new Error('already paired with that computer'); }
    let lastError = 'no address of that computer answered';
    for (const url of p.addresses) {
      const key = await fetchKey(url, p.fingerprint);
      if (!key) { continue; }
      if (key.wrong) { lastError = 'this address is not the computer in the link'; continue; }
      let conn;
      try { conn = await ws.connect(url, { timeout: 8000 }); } catch (err) { lastError = err.message; continue; }
      const f = hs.fresh();
      const box = hs.sealPairing(hub.key.priv, key.pub, f.nonce, { code: p.code, name: myName(), version: VERSION });
      conn.send(JSON.stringify({ v: hs.VERSION, t: 'mpair', pub: c.b64(hub.hubPub), n: c.b64(f.nonce), e: f.eph.pub, box: c.b64(box) }));
      const reply = await nextPlain(conn);
      if (!reply || reply.t !== 'mhello') {
        conn.close(1000);
        const e = reply && reply.e;
        throw new Error(e === 'pairing-code' ? 'the pairing link was used already, has expired, or is wrong' : e === 'already-paired' ? 'that computer is already paired with this one' : e === 'off' ? 'that computer does not accept computers now' : 'no answer');
      }
      let k;
      try {
        k = hs.derive({ caller: true, myStaticPriv: hub.key.priv, myEphPriv: f.eph.priv, myStatic: hub.hubPub, myEph: c.unb64(f.eph.pub), theirStatic: key.pub, theirEph: c.unb64(reply.e || ''), myNonce: f.nonce, theirNonce: c.unb64(reply.n || '') });
      } catch { conn.close(1008); throw new Error('handshake failed'); }
      conn.send(JSON.stringify({ t: 'confirm', m: c.b64(k.mine) }));
      const conf = await nextPlain(conn);
      if (!conf || conf.t !== 'confirm' || !hs.confirmed(k.theirs, conf.m)) { conn.close(1008); throw new Error('the other computer\'s key did not match'); }
      return new Promise((resolve, reject) => {
        const pending = {
          // The other side said no, or the connection closed: a question still shown here is closed.
          fail: (why) => { if (pending.asking) { pending.asking.cancel(); } reject(new Error(why || 'pairing failed')); },
          ask: async (m) => {
            const compare = c.compareCode(key.pub, hub.hubPub);
            if (m.compare !== compare) { send(peer, { t: 'pairAnswer', ok: false }); conn.close(1008); reject(new Error('the compare codes differ')); return; }
            pending.asking = askUser(windowId, { side: 'caller', name: String(m.name || key.name || 'Computer').slice(0, 60), compare });
            const ok = await pending.asking;
            pending.asking = null;
            send(peer, { t: 'pairAnswer', ok });
          },
          done: (m) => {
            const l = { id: String(m.link), name: uniqueName(String(m.name || key.name || 'Computer')), pub: c.b64(key.pub), fingerprint: p.fingerprint, owner: 'self', created: now(), lastSeen: now(), expires: 0, keepAccepting: false, grants: grantsOf.NOTHING, theirGrants: grantsOf.clean(m.grants), addresses: [url, ...p.addresses.filter((a) => a !== url)], version: '' };
            if (!/^m[a-z0-9]{10}$/.test(l.id) || linkById(l.id)) { conn.close(1008); reject(new Error('the other computer sent a bad link')); return; }
            links.push(l);
            save();
            log('computer paired', { machine: l.id, name: l.name, side: 'caller' });
            peer.pairingWith = null;
            peer.link = l;
            hub.toWindows({ t: 'machineEvent', event: 'paired', id: l.id, name: l.name, side: 'caller' });
            up(peer);
            changed();
            resolve(l);
          },
        };
        const peer = attach(conn, c.channel(k.channelKeys), { dialed: true, url, pairingWith: pending });
      });
    }
    throw new Error(lastError);
  }

  /** Starts accepting one computer's pairing: a link to copy, lasting five minutes. */
  async function acceptStart(windowId, owner) {
    if (owner && owner !== 'self') { throw new Error('only your own computers can be paired for now'); }
    if (!access.on) { accessOn(); }
    // The addresses come once the methods are up.
    for (let i = 0; i < 50 && !myAddresses().length; i++) { await new Promise((r) => setTimeout(r, 100)); }
    pairing = { code: crypto.randomBytes(16).toString('base64url'), expires: now() + PAIR_FOR, window: windowId, owner: 'self' };
    log('computer pairing started', { by: windowId && windowId.client ? 'terminal' : 'window' });
    changed();
    return { link: `faustian-pair:${myAddresses().map(encodeURIComponent).join(',')}#c=${pairing.code}&h=${myFp}`, expires: pairing.expires, name: myName() };
  }

  // ------------------------------------------------------------ messages on a link

  async function onMessage(peer, m) {
    if (peer.pairingWith) {
      if (m.t === 'pairAsk' && peer.pairingWith.ask) { peer.pairingWith.ask(m); return; }
      if (m.t === 'pairAnswer' && peer.pairingWith.answer) { peer.pairingWith.answer(!!m.ok); return; }
      if (m.t === 'paired' && peer.pairingWith.done) { peer.pairingWith.done(m); return; }
      if (m.t === 'pairRefused') { peer.pairingWith.fail(m.by === 'target' ? 'the other computer said no' : 'pairing was refused'); peer.conn.close(1000); return; }
      return;
    }
    const l = peer.link;
    if (!l) { return; }
    const s = stateOf(l.id);
    switch (m.t) {
      case 'ping': send(peer, { t: 'pong' }); return;
      case 'pong': return;
      case 'ready': {
        const first = !peer.ready;
        peer.ready = true;
        l.lastSeen = now();
        l.theirGrants = grantsOf.clean(m.grants);
        l.version = String(m.version || '').slice(0, 40);
        if (Array.isArray(m.addresses)) { learnAddresses(l, m.addresses); }
        save();
        if (first) {
          log('computer connected', { machine: l.id, dialed: peer.dialed });
          sendChats(peer);
          // Followed chats are followed again: a full snapshot comes for each.
          for (const key of s.subs.keys()) { call(l, 'chat.follow', { chat: key }).catch(() => {}); }
          flushOutbox(l);
        }
        changed();
        return;
      }
      case 'resume': for (const e of s.kept) { if (e.seq > (Number(m.last) || 0)) { send(peer, { t: 'event', seq: e.seq, ev: e.ev }); } } return;
      case 'grants': l.theirGrants = grantsOf.clean(m.grants); save(); changed(); return;
      case 'addresses': if (Array.isArray(m.list)) { learnAddresses(l, m.list); save(); } return;
      case 'revoked': removed(l, 'by-them'); return;
      case 'chats': s.chats = Array.isArray(m.list) ? m.list.slice(0, 500) : []; dropGoneSubs(l); changed(); return;
      case 'update': fanOut(l, String(m.chat || ''), m.msg || {}); return;
      case 'gone': goneSub(l, String(m.chat || '')); return;
      case 'event': {
        const seq = Number(m.seq) || 0;
        if (seq && seq <= s.lastSeq) { return; }
        if (seq) { s.lastSeq = seq; }
        onEvent(l, m.ev || {});
        return;
      }
      case 'call': {
        const answer = await serve(peer, String(m.op || ''), m.args && typeof m.args === 'object' ? m.args : {}, m.from && typeof m.from === 'object' ? m.from : {});
        send(peer, { ...answer, t: 'result', id: m.id });
        return;
      }
      case 'result': { const p = peer.pending.get(m.id); if (p) { peer.pending.delete(m.id); clearTimeout(p.timer); p.resolve(m); } return; }
      default:
    }
  }

  function learnAddresses(l, list) {
    const fresh = list.filter((a) => typeof a === 'string' && /^https?:\/\//.test(a) && a.length < 300);
    l.addresses = [...new Set([...fresh, ...(l.addresses || [])])].slice(0, MAX_ADDRESSES);
  }

  /** Calls an operation on another computer; resolves with `{ok, data, error, code}`. */
  function call(l, op, args, from = { kind: 'window' }, timeout = CALL_TIMEOUT) {
    const s = stateOf(l.id);
    const peer = s.peer;
    if (!peer || !peer.ready) { return Promise.resolve({ ok: false, error: `${l.name} is offline`, code: 'OFFLINE' }); }
    return new Promise((resolve) => {
      const id = peer.next++;
      const timer = setTimeout(() => { peer.pending.delete(id); resolve({ ok: false, error: `${l.name} did not answer in time`, code: 'TIMEOUT' }); }, timeout);
      peer.pending.set(id, { resolve, timer });
      send(peer, { t: 'call', id, op, args, from });
    });
  }

  // ------------------------------------------------------------ what this side shows the other

  /** This computer's chats as another computer sees them (with See). */
  function chatsFor() {
    // With the owner's marks (chatflags.js), so the other computer's list_chats and `faustian chats --all-machines` show them.
    return hub.allChats().map((x) => ({ ...hub.chatSummary(x), color: x.color || '', starred: !!x.starred, important: !!x.important }));
  }

  function sendChats(peer) {
    if (!peer || !peer.ready || !grantsOf.allows(peer.link.grants, 'chats.list')) { return; }
    send(peer, { t: 'chats', list: chatsFor() });
  }

  /** The chats here changed (called by the hub's own list): every connected computer is told. */
  function chatsChanged() {
    const live = new Set(hub.allChats().map((x) => x.key));
    for (const l of links) {
      const s = stateOf(l.id);
      if (!s.peer || !s.peer.ready) { continue; }
      sendChats(s.peer);
      for (const key of [...s.peer.follows]) { if (!live.has(key)) { s.peer.follows.delete(key); hub.unfollow(key); send(s.peer, { t: 'gone', chat: key }); } }
    }
  }

  let awakeAt = 0;
  /** A round of a chat here: to every computer following it. Keeps this computer awake meanwhile. */
  function onUpdate(chatKey, msg) {
    let any = false;
    for (const l of links) {
      const s = states.get(l.id);
      if (s && s.peer && s.peer.ready && s.peer.follows.has(chatKey)) { send(s.peer, { t: 'update', chat: chatKey, msg }); any = true; }
    }
    if (any && now() - awakeAt > 5 * 60 * 1000) { awakeAt = now(); hub.keepAwake(); }
  }

  /** Keeps an event for the other computer (a reply to its message), and sends it when it can. */
  function emit(l, ev) {
    const s = stateOf(l.id);
    const e = { seq: ++s.seq, at: now(), ev };
    s.kept.push(e);
    const cut = now() - KEEP_EVENTS;
    while (s.kept.length > MAX_EVENTS || (s.kept.length && s.kept[0].at < cut)) { s.kept.shift(); }
    if (s.peer && s.peer.ready) { send(s.peer, { t: 'event', seq: e.seq, ev }); }
  }

  /** An event from the other computer: a reply to a message sent from here. */
  function onEvent(l, ev) {
    if (ev.t !== 'done') { return; }
    const s = stateOf(l.id);
    const msg = s.sent.get(String(ev.aid || ''));
    if (!msg) { return; }
    // A new agent's first reply can come before the answer that started it: it waits for its name.
    if (msg.starting) { msg.early = ev; return; }
    s.sent.delete(msg.id);
    hub.mcpHub.replied(msg, ev.reply, ev.state);
    log('computer reply', { machine: l.id, to: msg.to, state: ev.state });
  }

  // ------------------------------------------------------------ serving the other computer

  const whoOn = (l, from) => {
    const via = ['chat', 'client', 'terminal', 'window', 'phone'].includes(from.kind) ? from.kind : 'window';
    return { via, label: via === 'chat' ? `${String(from.nickname || 'agent').slice(0, 60)} (${l.name})` : via === 'client' ? `${String(from.name || 'client').slice(0, 60)} (${l.name})` : l.name };
  };

  /** A target chat here, by its key or nickname, with its window. */
  const target = (handle) => { const f = hub.findChat(handle); return f.error ? f : { ...f, key: `${f.win.id}:${f.chat}` }; };

  /**
   * Runs what another computer asks here, after its grants. Every request is logged: which
   * computer, who on it, what, which chat, how it went; never the text.
   */
  async function serve(peer, op, args, from) {
    const l = peer.link;
    const s = stateOf(l.id);
    const who = whoOn(l, from);
    const answer = await serveOp(peer, l, s, op, args, from, who).catch((err) => ({ ok: false, error: err.message }));
    if (op !== 'chat.follow' && op !== 'chat.unfollow' && op !== 'chats.list') {
      log('computer call', { machine: l.id, name: l.name, via: who.via, who: who.via === 'chat' || who.via === 'client' ? who.label : undefined, op, ...(args.chat ? { chat: String(args.chat).slice(0, 60) } : {}), ...(op === 'post' && args.msg ? { kind: String(args.msg.type || '') } : {}), ok: !!answer.ok, ...(answer.ok ? {} : { why: String(answer.error || '').slice(0, 80) }) });
    }
    l.lastSeen = now();
    return answer;
  }

  async function serveOp(peer, l, s, op, args, from, who) {
    if (!grantsOf.OP_GRANT[op]) { return { ok: false, error: `unknown operation: ${op}`, code: 'unknown-op' }; }
    if (!grantsOf.allows(l.grants, op)) { return { ok: false, error: `not allowed: ${myName()} does not let ${l.name} do this (${op} needs ${grantsOf.OP_GRANT[op]})`, code: 'REFUSED' }; }
    // Agents never answer permission cards or read files, on any computer.
    const row = require('../link/ops').byName[op];
    if (who.via === 'chat' && row && row.agents === false) { return { ok: false, error: `${op}: agents cannot do this; only the user can`, code: 'REFUSED' }; }
    if (op !== 'chat.follow' && op !== 'chat.unfollow' && op !== 'chats.list') {
      const t = now();
      s.actions = s.actions.filter((x) => t - x < 10000);
      if (s.actions.length >= (ACTIONS[l.owner] || 30)) { return { ok: false, error: 'too many requests' }; }
      s.actions.push(t);
    }
    if (!peer.client) { peer.client = { conn: { write() {} }, id: `m-${l.id}`, name: l.name, calls: [], follows: new Set() }; }
    const caller = { kind: 'machine', id: `machine:${l.id}`, label: l.name, grants: new Set(['read']), machine: l };
    switch (op) {
      case 'chats.list': return { ok: true, data: chatsFor() };
      case 'hub.status': return { ok: true, data: { name: myName(), version: VERSION, windows: hub.windows.size } };
      case 'chat.read': return hub.runOp(peer.client, 'chat.read', pick(args, ['chat', 'before', 'limit', 'maxChars']), caller);
      case 'accounts.list': return accountsFor(l);
      case 'projects.list': {
        const win = hub.windows.values().next().value;
        if (!win) { return { ok: false, error: 'no Faustian window is open' }; }
        return hub.ask(win, { kind: 'projects' });
      }
      case 'chat.follow': {
        const t = target(args.chat);
        if (t.error) { return { ok: false, error: t.error }; }
        if (!peer.follows.has(t.key)) { peer.follows.add(t.key); hub.follow(t.key); }
        hub.keepAwake();
        const full = await hub.ask(t.win, { kind: 'full', chat: t.chat });
        if (full.ok) { send(peer, { t: 'update', chat: t.key, msg: full.data }); }
        return { ok: true, data: { chat: t.key } };
      }
      case 'chat.unfollow': {
        const key = String(args.chat || '');
        if (peer.follows.delete(key)) { hub.unfollow(key); }
        return { ok: true, data: { chat: key } };
      }
      case 'post': {
        const t = target(args.chat);
        if (t.error) { return { ok: false, error: t.error }; }
        const msg = args.msg && typeof args.msg === 'object' ? args.msg : {};
        if (!grantsOf.POST_KINDS.has(msg.type)) { return { ok: false, error: 'not allowed from another computer', code: 'REFUSED' }; }
        if (msg.type === 'send' && args.oid) {
          if (s.seenOids.has(args.oid)) { return { ok: true, data: { duplicate: true } }; }
          s.seenOids.set(String(args.oid), now());
        }
        const answer = await hub.ask(t.win, { kind: 'post', chat: t.chat, msg, device: l.name, machine: { id: l.id, name: l.name } });
        if (answer.ok && msg.type === 'send') { hub.keepAwake(); }
        return answer;
      }
      case 'upload': {
        const t = target(args.chat);
        if (t.error) { return { ok: false, error: t.error }; }
        if (String(args.data || '').length > UPLOAD_MAX * 1.4) { return { ok: false, error: 'the file is larger than 20 MB' }; }
        return hub.ask(t.win, { kind: 'upload', chat: t.chat, name: String(args.name || 'file').slice(0, 200), mime: String(args.mime || ''), data: String(args.data || '') }, 60000);
      }
      case 'file.read': case 'file.list': return fileFor(l, s, op, args);
      case 'folders': {
        const win = hub.windows.values().next().value;
        if (!win) { return { ok: false, error: 'no Faustian window is open' }; }
        if (l.grants.folders === 'any') { return hub.ask(win, { kind: 'folders', path: args.path }); }
        // Known projects only: no folder browser.
        const projects = await hub.ask(win, { kind: 'projects' });
        if (!projects.ok) { return projects; }
        const allowed = allowedFolders(l, projects.data);
        return { ok: true, data: { path: null, display: '', parent: null, folders: [], projects: allowed } };
      }
      case 'chat.send': return incomingSend(l, s, args, from, who);
      case 'chat.stop': {
        const t = target(args.chat);
        if (t.error) { return { ok: false, error: t.error }; }
        if (who.via === 'chat') { const no = await reachHere(l, s, from, t, 'stop'); if (no) { return { ok: false, error: no, code: 'REFUSED' }; } }
        return hub.ask(t.win, { kind: 'stop', chat: t.chat, from: windowFrom(l, from, who) });
      }
      // The owner's marks on a chat (chatflags.js), with the same reach as a stop.
      case 'chat.flag': {
        const t = target(args.chat);
        if (t.error) { return { ok: false, error: t.error }; }
        if (who.via === 'chat') { const no = await reachHere(l, s, from, t, 'stop'); if (no) { return { ok: false, error: no, code: 'REFUSED' }; } }
        return hub.ask(t.win, { kind: 'flag', chat: t.chat, flag: args.flag, on: args.on === true, from: windowFrom(l, from, who) });
      }
      case 'permission.answer': {
        const t = target(args.chat);
        if (t.error) { return { ok: false, error: t.error }; }
        // As an outside client: allow once or reject only; "allow always" is automatic approval.
        const answer = await hub.ask(t.win, { kind: 'decide', chat: t.chat, item: args.item, option: args.option, from: { kind: 'client', name: l.name, label: who.label } });
        return answer;
      }
      case 'agent.start': return incomingStart(l, s, args, from, who);
      default: return { ok: false, error: `unknown operation: ${op}`, code: 'unknown-op' };
    }
  }

  const pick = (o, keys) => Object.fromEntries(keys.filter((k) => o[k] !== undefined).map((k) => [k, o[k]]));

  /** The sender as this side's window sees it: an agent of another computer, its user, or a client. */
  function windowFrom(l, from, who) {
    if (who.via === 'chat') { return { kind: 'chat', key: `${l.id}:${String(from.key || '')}`, chat: '', window: '', nickname: who.label, toolName: String(from.toolName || '').slice(0, 40) }; }
    if (who.via === 'client') { return { kind: 'client', name: who.label, label: who.label }; }
    return { kind: 'terminal', machine: l.name };
  }

  /** The accounts as another computer may see them: id, tool, label, colour, signed in, usage; never a folder. */
  async function accountsFor(l) {
    const win = hub.windows.values().next().value;
    if (!win) { return { ok: false, error: 'no Faustian window is open' }; }
    let answer = await hub.ask(win, { kind: 'machineAccounts' });
    if (!answer.ok) { answer = await hub.ask(win, { kind: 'accounts' }); }
    if (!answer.ok) { return answer; }
    const clean = (a) => ({ id: String(a.id), tool: a.tool || '', toolName: a.toolName || '', label: a.label || '', color: a.color || '', group: String(a.group || '').slice(0, 40), signedIn: a.signedIn !== false, plan: a.plan || '', ...(a.balanceEmpty ? { balanceEmpty: true, balance: String(a.balance || '').slice(0, 60), balanceNote: String(a.balanceNote || '').slice(0, 120) } : {}), usage: Array.isArray(a.usage) ? a.usage.slice(0, 6).map((w) => ({ name: String(w.name || ''), percent: Number(w.percent) || 0, resetsAt: Number(w.resetsAt) || 0 })) : [], canStart: grantsOf.accountAllowed(l.grants, String(a.id)) });
    return { ok: true, data: (answer.data || []).map(clean) };
  }

  /** The folders another computer may start agents in, of the known projects. */
  function allowedFolders(l, projects) {
    const list = Array.isArray(projects) ? projects : [];
    if (l.grants.folders === 'any' || l.grants.folders === 'projects') { return list; }
    const chosen = Array.isArray(l.grants.folders) ? l.grants.folders : [];
    return list.filter((p) => chosen.some((f) => platform.samePath(f, p.path)));
  }

  /** Whether an agent of another computer may reach a chat here: linked, `ask`, `linked` or `none`. */
  async function reachHere(l, s, from, t, op) {
    const theirKey = String(from.key || '');
    if (s.crossLinks.has(`${theirKey}>${t.key}`)) { return ''; }
    const win = t.win;
    const reach = settings.agentReach || 'ask';
    const entry = hub.allChats().find((x) => x.key === t.key);
    const toName = entry ? entry.nickname : t.key;
    if (reach === 'none' || l.owner !== 'self') { return `${myName()} does not let agents of other computers reach its chats.`; }
    if (reach === 'linked') { return `${toName} on ${myName()} is not linked to your chat, and ${myName()} lets agents of other computers reach linked chats only.`; }
    const answer = await hub.ask(win, { kind: 'reach', chat: t.chat, op, from: windowFrom(l, from, whoOn(l, from)) }, APPROVE_FOR + 5000);
    if (!answer.ok) { return answer.error || `the user did not allow you to reach ${toName}`; }
    s.crossLinks.add(`${theirKey}>${t.key}`);
    return '';
  }

  /** A message from another computer to a chat here. */
  async function incomingSend(l, s, args, from, who) {
    const t = target(args.chat);
    if (t.error) { return { ok: false, error: t.error }; }
    const entry = hub.allChats().find((x) => x.key === t.key);
    const toName = entry ? entry.nickname : t.key;
    if (args.oid && s.seenOids.has(String(args.oid))) { return { ok: true, data: { status: 'duplicate', chat: t.key, nickname: toName } }; }
    const chain = Array.isArray(args.chain) ? args.chain.filter((x) => typeof x === 'string').slice(0, 10) : [];
    let linked = false;
    if (who.via === 'chat') {
      if (!grantsOf.agentsAllowed(l.grants)) { return { ok: false, error: agentsOff(l), code: 'REFUSED' }; }
      if (chain.includes(`${myFp}:${t.key}`)) { return { ok: false, error: `${toName} is waiting for your reply; answer in your reply instead`, code: 'REFUSED' }; }
      if (chain.length > CHAIN_MAX) { return { ok: false, error: `too many agents are waiting on each other across computers (${chain.length})`, code: 'REFUSED' }; }
      const tm = now();
      s.agentMsgs = s.agentMsgs.filter((x) => tm - x < 3600 * 1000);
      if (s.agentMsgs.length >= AGENT_MESSAGES_HOUR) { return { ok: false, error: `${l.name}'s agents have sent ${AGENT_MESSAGES_HOUR} messages here in the last hour`, code: 'REFUSED' }; }
      const no = await reachHere(l, s, from, t, 'message');
      if (no) { return { ok: false, error: no, code: 'REFUSED' }; }
      linked = true;
      s.agentMsgs.push(tm);
    }
    if (args.oid) { s.seenOids.set(String(args.oid), now()); }
    const mid = newId();
    s.theirMsgs.set(mid, { aid: String(args.aid || ''), targetKey: t.key, chain: args.wait ? chain : null });
    if (args.wait && chain.length) { incomingChains.set(t.key, { chain, mid }); }
    const answer = await hub.ask(t.win, { kind: 'message', chat: t.chat, text: String(args.text || ''), from: windowFrom(l, from, who), hops: Number.isInteger(args.hops) ? args.hops : null, messageId: mid, autoChats: false, ...(args.queue ? { queue: true } : {}) });
    if (!answer.ok) { s.theirMsgs.delete(mid); if (incomingChains.get(t.key) && incomingChains.get(t.key).mid === mid) { incomingChains.delete(t.key); } return answer; }
    hub.keepAwake();
    if (answer.data && answer.data.status === 'steered') { s.theirMsgs.delete(mid); }
    // A reply that came before this answer was kept for a moment.
    const early = earlyDone.get(mid);
    if (early) { earlyDone.delete(mid); windowDone(mid, early.reply, early.state); }
    return { ok: true, data: { chat: t.key, nickname: toName, status: answer.data.status, state: answer.data.state, ...(linked ? { linked: true } : {}) } };
  }

  /** Chats here working on a message whose sender waits: the chain of who waits, for circles. */
  const incomingChains = new Map();
  /** Replies the window sent before the message's own answer arrived. */
  const earlyDone = new Map();

  /** A reply came here (a window's `done`): if the message came from another computer, it goes back. */
  function windowDone(mid, reply, state) {
    for (const l of links) {
      const s = stateOf(l.id);
      const rec = s.theirMsgs.get(mid);
      if (!rec) { continue; }
      s.theirMsgs.delete(mid);
      if (incomingChains.get(rec.targetKey) && incomingChains.get(rec.targetKey).mid === mid) { incomingChains.delete(rec.targetKey); }
      if (rec.aid) { emit(l, { t: 'done', aid: rec.aid, reply: String(reply || ''), state: state || 'idle' }); }
      return true;
    }
    return false;
  }

  /** An agent started here by another computer. */
  async function incomingStart(l, s, args, from, who) {
    if (who.via === 'chat' && !grantsOf.agentsAllowed(l.grants)) { return { ok: false, error: agentsOff(l), code: 'REFUSED' }; }
    const win0 = hub.windows.values().next().value;
    if (!win0) { return { ok: false, error: 'no Faustian window is open' }; }
    const accounts = await hub.ask(win0, { kind: 'accounts' });
    if (!accounts.ok) { return accounts; }
    const wanted = String(args.account || '').toLowerCase();
    const account = (accounts.data || []).find((a) => a.id === args.account || String(a.label).toLowerCase() === wanted || `${a.toolName} · ${a.label}`.toLowerCase() === wanted);
    if (!account) { return { ok: false, error: `no account named ${args.account} on ${myName()}` }; }
    if (!grantsOf.accountAllowed(l.grants, account.id)) { return { ok: false, error: `${myName()} does not let ${l.name} start agents with ${account.label}`, code: 'REFUSED' }; }
    const folder = String(args.folder || '');
    const projects = await hub.ask(win0, { kind: 'projects' });
    const known = projects.ok ? allowedFolders(l, projects.data) : [];
    const inKnown = known.some((p) => platform.samePath(p.path, folder));
    if (who.via === 'chat' || l.grants.folders !== 'any') {
      if (!inKnown) { return { ok: false, error: who.via === 'chat' ? `an agent of another computer may start agents only in ${myName()}'s known projects` : `${myName()} does not let ${l.name} start agents in that folder`, code: 'REFUSED' }; }
    }
    if (who.via === 'chat') {
      if (from.startedByRemote) { return { ok: false, error: 'an agent started by another computer\'s agent cannot start agents', code: 'REFUSED' }; }
      const tm = now();
      s.agentStarts = s.agentStarts.filter((x) => tm - x < 3600 * 1000);
      if (s.agentStarts.length >= AGENT_STARTS_HOUR) { return { ok: false, error: `${l.name}'s agents have started ${AGENT_STARTS_HOUR} agents here in the last hour`, code: 'REFUSED' }; }
      s.agentStarts.push(tm);
    }
    const win = [...hub.windows.values()].find((w) => (w.chats || []).some((x) => platform.samePath(x.cwd || '', folder))) || win0;
    const mid = args.prompt ? newId() : null;
    if (mid) { s.theirMsgs.set(mid, { aid: String(args.aid || ''), targetKey: '', chain: null }); }
    const opts = Object.fromEntries(['model', 'effort', 'mode'].filter((k) => typeof args[k] === 'string' && args[k]).map((k) => [k, String(args[k]).slice(0, 200)]));
    const answer = await hub.ask(win, { kind: 'startAgent', account: account.id, folder, prompt: String(args.prompt || ''), messageId: mid, ...opts, from: { kind: 'client', name: who.label, label: who.label, ...(who.via === 'chat' || who.via === 'client' ? {} : { person: true }) }, ...(who.via === 'chat' ? { fromGroup: String(from.group || '') } : {}) }, Object.keys(opts).length ? 120000 : 30000);
    if (!answer.ok) { if (mid) { s.theirMsgs.delete(mid); } return answer; }
    const key = `${win.id}:${answer.data.chat}`;
    // A quick first reply may have gone back already.
    const rec = mid && s.theirMsgs.get(mid);
    if (rec) { rec.targetKey = key; }
    s.startedHere.add(key);
    if (who.via === 'chat') { startedByRemoteAgent.add(key); }
    hub.ask(win, { kind: 'machineMark', chat: answer.data.chat, by: { machine: l.id, name: l.name } }).catch(() => {});
    hub.keepAwake();
    log('computer started an agent', { machine: l.id, by: who.via, chat: key, account: account.id });
    changed();
    const early = mid && earlyDone.get(mid);
    if (early) { earlyDone.delete(mid); windowDone(mid, early.reply, early.state); }
    return { ok: true, data: { chat: key, nickname: answer.data.nickname, account: answer.data.account, folder: answer.data.folder, ...(answer.data.options ? { options: answer.data.options } : {}) } };
  }
  /** Why an agent of another computer is refused here: its agents are off for this link. */
  const agentsOff = (l) => `${myName()} does not let agents of ${l.name} start agents or message chats there; the owner of ${myName()} can turn it on in Computer Access, What It May Do Here (or with faustian machine grants ${JSON.stringify(l.name)} --agents on)`;

  /** Chats here started by another computer's agent: they may not start agents themselves. */
  const startedByRemoteAgent = new Set();

  /** A chat's file for another computer: the phone's rules, then this side's limits. */
  async function fileFor(l, s, op, args) {
    const t = target(args.chat);
    if (t.error) { return { ok: false, error: t.error }; }
    const tm = now();
    s.reads = s.reads.filter((x) => tm - x < 60000);
    if (s.reads.length >= READS_PER_MINUTE) { return { ok: false, error: 'too many file reads; wait a minute' }; }
    s.reads.push(tm);
    const chat = t.win.chats.find((x) => x.id === t.chat) || {};
    const asked = typeof args.path === 'string' ? args.path : '';
    const full = asked ? require('path').resolve(chat.cwd || os.homedir(), platform.expandHome(asked, os.homedir())) : (chat.cwd || '');
    if (!full || files.denied(full) || deniedHere(full)) { log('computer file refused', { machine: l.id, why: 'denied' }); return { ok: false, error: 'denied', code: 'denied' }; }
    if (op === 'file.list') {
      const answer = await hub.ask(t.win, { kind: 'fileList', chat: t.chat, path: full });
      if (answer.ok && answer.data && Array.isArray(answer.data.entries)) { answer.data.entries = answer.data.entries.filter((e) => !files.denied(e.path) && !deniedHere(e.path)); }
      return answer;
    }
    const answer = await hub.ask(t.win, { kind: 'file', chat: t.chat, path: full }, 60000);
    const data = answer.ok && answer.data ? answer.data : null;
    if (!data) { return answer; }
    if (typeof data.real !== 'string' || files.denied(data.real) || deniedHere(data.real)) { log('computer file refused', { machine: l.id, why: 'denied' }); return { ok: false, error: 'denied', code: 'denied' }; }
    if (!['text', 'markdown', 'image'].includes(data.kind)) { return { ok: false, error: 'only text and images are shown from another computer', code: 'kind' }; }
    if ((data.size || 0) > FILE_MAX) { return { ok: false, error: 'the file is larger than 2 MB', code: 'tooBig' }; }
    log('computer file', { machine: l.id, path: data.real, bytes: data.size });
    delete data.real;
    return { ok: true, data };
  }

  /** The user's own patterns (faustian.machines.denyFiles): a name or a path with * and **. */
  function deniedHere(file) {
    const name = require('path').basename(file);
    return (settings.denyFiles || []).some((p) => {
      if (typeof p !== 'string' || !p) { return false; }
      const re = new RegExp(`^${p.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*\*/g, '\u0000').replace(/\*/g, '[^/\\\\]*').replace(/\u0000/g, '.*').replace(/\?/g, '.')}$`, 'i');
      return re.test(name) || re.test(file);
    });
  }

  // ------------------------------------------------------------ this side's callers, routed

  /** Link operations about computers (answered here). */
  const handles = (name) => grantsOf.MANAGE.has(name);

  function machineSummary(l) {
    return { id: l.id, name: l.name, mine: l.owner === 'self', online: online(l), lastSeen: l.lastSeen || 0, canHere: l.grants.level, canThere: (l.theirGrants || grantsOf.NOTHING).level };
  }

  async function run(client, name, args) {
    if (name === 'machines.list') { return { ok: true, data: links.map(machineSummary) }; }
    if (name !== 'machines.list' && name !== 'machine.grants') { return manage(client, name, args); }
    if (name === 'machine.grants') {
      const r = resolve(args.computer);
      if (!r.link) { return { ok: false, error: r.error || 'which computer?' }; }
      return { ok: true, data: { machine: r.link.name, here: r.link.grants, there: r.link.theirGrants || grantsOf.NOTHING } };
    }
    return null;
  }

  /** `faustian machine ...`: pairing and managing computers from the user's terminal. */
  async function manage(client, name, args) {
    const asker = { client };
    try {
      switch (name) {
        case 'machine.accept': {
          // A computer without a window has no editor setting for its name: the terminal gives it.
          if (args.name) { settings.name = String(args.name).replace(/[:\r\n]/g, ' ').trim().slice(0, 40) || settings.name; }
          if (args.other) { return { ok: false, error: 'pairing someone else\'s computer is not built yet; only your own computers can be paired' }; }
          return { ok: true, data: await acceptStart(asker, 'self') };
        }
        case 'machine.answer': {
          const a = asks.get(String(args.ask));
          if (!a || askedClients.get(String(args.ask)) !== client) { return { ok: false, error: 'no such question' }; }
          a(!!args.ok);
          return { ok: true };
        }
        case 'machine.add': { const l = await addByLink(args.link, asker); return { ok: true, data: machineSummary(l) }; }
        case 'machine.setGrants': {
          const level = args.level === undefined || args.level === '' ? '' : String(args.level);
          const agents = typeof args.agents === 'boolean' ? { agents: args.agents } : {};
          if (level && !grantsOf.LEVELS.includes(level)) { return { ok: false, error: `level is one of ${grantsOf.LEVELS.join(', ')}` }; }
          if (!level && agents.agents === undefined) { return { ok: false, error: `give a level (${grantsOf.LEVELS.join(', ')}) or agents` }; }
          return fromWindow(null, { op: 'grants', machine: args.computer, grants: { ...(level ? { level } : {}), ...(level === 'start' ? { folders: args.anyFolder ? 'any' : 'projects' } : {}), ...agents } });
        }
        case 'machine.revoke': return fromWindow(null, { op: 'revoke', machine: args.computer });
        case 'machine.rename': return fromWindow(null, { op: 'rename', machine: args.computer, name: args.name });
        case 'machine.access': return fromWindow(null, { op: 'access', on: !!args.on, hours: args.hours });
        default: return { ok: false, error: `unknown operation: ${name}` };
      }
    } catch (err) { return { ok: false, error: err.message }; }
  }

  /** The other computer's chat a handle names: `<their key>` within their list, or a nickname. */
  function findTheirs(l, handle) {
    const text = String(handle || '').trim();
    const all = stateOf(l.id).chats;
    const lower = text.toLowerCase();
    for (const test of [(x) => x.key === text, (x) => String(x.nickname).toLowerCase() === lower, (x) => String(x.nickname).split(/\s+/).pop().toLowerCase() === lower]) {
      const hits = all.filter(test);
      if (hits.length === 1) { return { chat: hits[0] }; }
      if (hits.length > 1) { return { error: `${text} names ${hits.length} chats on ${l.name}: ${hits.map((x) => `${x.nickname} (${l.id}:${x.key})`).join(', ')}` }; }
    }
    return { error: `no chat named ${text} on ${l.name}` };
  }

  /**
   * Which computer a call is for: its `machine`, the prefix of its chat (`desktop:Temel`,
   * `<machine>:<window>:<chat>`), or a chat that only one other computer has. Null: this one.
   */
  function routeOf(args) {
    if (args.machine !== undefined && args.machine !== null && args.machine !== '') {
      const m = String(args.machine);
      if (/^(this|local|here)$/i.test(m)) { return { local: true }; }
      if (m === '*') { return { all: true }; }
      const r = resolve(m);
      return r.link ? { link: r.link, chat: args.chat } : { error: r.error };
    }
    if (typeof args.chat === 'string') {
      const at = args.chat.indexOf(':');
      if (at > 0) {
        const prefix = args.chat.slice(0, at);
        if (!isWindowId(prefix) || !hub.windows.has(prefix)) {
          const exact = linkById(prefix) || links.find((l) => l.name.toLowerCase() === prefix.toLowerCase());
          if (exact) { return { link: exact, chat: args.chat.slice(at + 1) }; }
        }
      }
      // A nickname no chat here has, and exactly one other computer has.
      const here = hub.findChat(args.chat);
      if (here.error && /^no chat named/.test(here.error)) {
        const there = links.filter((l) => online(l) && !findTheirs(l, args.chat).error);
        if (there.length === 1) { return { link: there[0], chat: args.chat }; }
      }
    }
    return null;
  }

  /**
   * A Link client's call: null when it is for this computer only; otherwise its answer, from the
   * other computer. `caller` is mcpHub.who(client).
   */
  function route(client, caller, op, args) {
    // An agent started here by another computer's agent starts none, anywhere.
    if (op === 'agent.start' && caller.kind === 'chat' && startedByRemoteAgent.has(caller.key)) {
      return Promise.resolve({ ok: false, error: 'an agent started by another computer\'s agent cannot start agents', code: 'REFUSED' });
    }
    // Replies to messages sent from here are kept here, whichever computer they went to.
    if (op === 'reply.wait') { delete args.machine; return null; }
    if (grantsOf.MANAGE.has(op)) { return null; }
    const where = routeOf(args);
    if (op === 'chats.list' && links.length && (caller.kind === 'chat' || (where && where.all))) {
      delete args.machine;
      return listAll(client, caller, args);
    }
    if (!where) { return null; }
    delete args.machine;
    if (where.local) { return null; }
    if (where.error) { return Promise.resolve({ ok: false, error: where.error, code: 'NOT_FOUND' }); }
    if (where.all) { return Promise.resolve({ ok: false, error: `${op}: machine * is for chats.list only` }); }
    if (!grantsOf.ROUTABLE.has(op)) { return Promise.resolve({ ok: false, error: `${op} cannot be sent to another computer` }); }
    return routed(client, caller, op, args, where.link, where.chat);
  }

  /** Chats of this computer and of every computer this one may see, for agents and `--all-machines`. */
  async function listAll(client, caller, args) {
    const here = await hub.runOp(client, 'chats.list', args, caller);
    if (!here.ok) { return here; }
    const out = [...here.data];
    for (const l of links) {
      if (!online(l) || !grantsOf.allows(l.theirGrants || {}, 'chats.list')) { continue; }
      const canSteer = grantsOf.allows(l.theirGrants, 'chat.send');
      const s = stateOf(l.id);
      for (const x of s.chats) {
        if (args.state && x.state !== args.state) { continue; }
        const key = `${l.id}:${x.key}`;
        const linked = caller.kind === 'chat' && s.crossLinks.has(`${x.key}>${caller.key}`);
        out.push({ ...x, key, window: `${l.id}:${x.window}`, machine: { id: l.id, name: l.name }, ...(caller.kind === 'chat' ? { you: false, canMessage: canSteer ? (linked ? true : 'ask') : false } : {}) });
      }
    }
    return { ok: true, data: out };
  }

  /** The `from` sent to the other computer: who calls on this one. */
  function fromOf(caller, extra = {}) {
    if (caller.kind === 'chat') { return { kind: 'chat', key: caller.key, ...extra, ...(startedByRemoteAgent.has(caller.key) ? { startedByRemote: true } : {}) }; }
    if (caller.kind === 'client') { return { kind: 'client', name: caller.record ? caller.record.name : caller.label }; }
    if (caller.kind === 'terminal') { return { kind: 'terminal' }; }
    return { kind: 'window' };
  }

  /** The chain of chats waiting on `key` (on this computer and across), for a message sent with wait. */
  function chainFor(key) {
    const out = new Set([`${myFp}:${key}`]);
    const inc = incomingChains.get(key);
    if (inc) { for (const x of inc.chain) { out.add(x); } }
    // Chats here waiting (through others here) for this one.
    const stack = [key];
    const seen = new Set();
    while (stack.length) {
      const at = stack.pop();
      if (seen.has(at)) { continue; }
      seen.add(at);
      for (const [from, to] of hub.mcpHub.waits) {
        if (!to.has(at)) { continue; }
        out.add(`${myFp}:${from}`);
        const more = incomingChains.get(from);
        if (more) { for (const x of more.chain) { out.add(x); } }
        stack.push(from);
      }
    }
    return [...out];
  }

  /** A call for another computer, from a Link client here. */
  async function routed(client, caller, op, args, l, chatHandle) {
    const s = stateOf(l.id);
    let theirChat = null;
    if (chatHandle !== undefined && chatHandle !== null && ['chat.read', 'chat.follow', 'chat.unfollow', 'chat.send', 'chat.stop', 'chat.flag', 'permission.answer', 'file.read', 'file.list'].includes(op)) {
      const f = findTheirs(l, chatHandle);
      if (f.error) {
        if (!online(l)) { return { ok: false, error: `${l.name} is offline`, code: 'OFFLINE' }; }
        return { ok: false, error: f.error };
      }
      theirChat = f.chat;
      args.chat = theirChat.key;
    }
    const remoteKey = theirChat ? `${l.id}:${theirChat.key}` : '';
    const prefixed = (data) => (data && typeof data === 'object' && typeof data.chat === 'string' ? { ...data, chat: `${l.id}:${data.chat}`, machine: { id: l.id, name: l.name } } : data);
    const log2 = (answer) => { log('computer call out', { machine: l.id, op, by: caller.kind === 'chat' ? caller.key : caller.kind, ...(remoteKey ? { chat: remoteKey } : {}), ok: !!answer.ok }); return answer; };

    switch (op) {
      case 'chats.list': {
        if (!online(l)) { return { ok: false, error: `${l.name} is offline`, code: 'OFFLINE' }; }
        const a = await call(l, 'chats.list', {}, fromOf(caller));
        if (!a.ok) { return a; }
        let list = (a.data || []).map((x) => ({ ...x, key: `${l.id}:${x.key}`, window: `${l.id}:${x.window}`, machine: { id: l.id, name: l.name } }));
        if (args.state) { list = list.filter((x) => x.state === args.state); }
        if (args.window) { list = list.filter((x) => x.window === args.window || x.window.endsWith(`:${args.window}`)); }
        return { ok: true, data: list };
      }
      case 'chat.follow': {
        const subs = s.subs.get(theirChat.key) || new Set();
        if (![...subs].some((x) => x.client === client)) { subs.add({ kind: 'client', client }); }
        s.subs.set(theirChat.key, subs);
        const a = await call(l, 'chat.follow', { chat: theirChat.key }, fromOf(caller));
        if (!a.ok) { return a; }
        return { ok: true, data: { chat: remoteKey, nickname: theirChat.nickname, state: theirChat.state, machine: { id: l.id, name: l.name } } };
      }
      case 'chat.unfollow': {
        dropSub(l, theirChat.key, (x) => x.client === client);
        return { ok: true, data: { chat: remoteKey } };
      }
      case 'chat.send': return log2(await sendThere(client, caller, l, s, theirChat, args));
      case 'agent.start': return log2(await startThere(client, caller, l, s, args));
      default: {
        if (caller.kind === 'chat' && (op === 'chat.stop' || op === 'chat.flag')) {
          const no = reachThere(caller, l, s, theirChat);
          if (no) { return { ok: false, error: no }; }
        }
        const a = await call(l, op, args, fromOf(caller));
        return log2(a.ok ? { ok: true, data: prefixed(a.data) } : a);
      }
    }
  }

  /** Why this computer's agent may not reach another computer: its agents are off there. */
  const agentsOffThere = (l) => `${l.name} does not let agents of this computer start agents or message chats there; the owner of ${l.name} can turn it on there, in Computer Access, What It May Do Here`;

  /** This side's own rule for its agent reaching another computer's chat (faustian.mcp.agentReach). */
  function reachThere(caller, l, s, theirChat) {
    const reach = (caller.win && caller.win.mcp && caller.win.mcp.reach) || 'ask';
    if (reach !== 'linked') { return ''; }
    if (s.crossLinks.has(`${theirChat.key}>${caller.key}`) || s.crossLinks.has(`${caller.key}>${theirChat.key}`)) { return ''; }
    return `${theirChat.nickname} on ${l.name} is not linked to your chat, and Faustian is set to let agents reach linked chats only.`;
  }

  /** A message to another computer's chat: sent now, or kept in the outbox while it is offline. */
  async function sendThere(client, caller, l, s, theirChat, args) {
    const remoteKey = `${l.id}:${theirChat.key}`;
    const toName = `${theirChat.nickname} (${l.name})`;
    let hops = null;
    let extra = {};
    if (caller.kind === 'chat') {
      const no = reachThere(caller, l, s, theirChat);
      if (no) { return { ok: false, error: no }; }
      const pending = [...hub.mcpHub.messages.values()].filter((m) => m.from === caller.id && !m.done && m.to).map((m) => m.created);
      const out = await hub.ask(caller.win, { kind: 'outgoing', chat: caller.chat, to: toName, starting: false, pending }, 125000);
      if (!out.ok) { return out; }
      hops = out.data.hops;
      extra = { nickname: out.data.nickname, toolName: out.data.toolName };
    }
    const chain = caller.kind === 'chat' && args.wait ? chainFor(caller.key) : [];
    if (chain.includes(`${l.fingerprint}:${theirChat.key}`)) { return { ok: false, error: `${toName} is waiting for your reply; answer in your reply instead` }; }
    const msg = { id: newId(), from: caller.id, fromKey: caller.kind === 'chat' ? caller.key : null, to: remoteKey, toWin: null, toName, text: String(args.text || ''), created: now(), done: false, waiters: new Set(), awaited: !!args.wait, remote: l.id };
    const wire = { chat: theirChat.key, text: String(args.text || ''), aid: msg.id, ...(hops !== null ? { hops } : {}), ...(chain.length ? { chain, wait: true } : {}), ...(args.queue ? { queue: true } : {}) };
    if (!online(l)) {
      // While it is offline, only messages typed or sent by agents wait; the CLI must ask for it.
      if (caller.kind === 'terminal' && !args.outbox) { return { ok: false, error: `${l.name} is offline`, code: 'OFFLINE' }; }
      // Online, the other computer decides (incomingSend); offline, what it last said: no waiting for a refusal.
      if (caller.kind === 'chat' && !grantsOf.agentsAllowed(l.theirGrants)) { return { ok: false, error: agentsOffThere(l), code: 'REFUSED' }; }
      const o = queueOut(l, s, { ...wire, from: fromOf(caller, extra) });
      hub.mcpHub.messages.set(msg.id, msg);
      s.sent.set(msg.id, msg);
      return { ok: true, data: { messageId: msg.id, chat: remoteKey, nickname: toName, status: 'outbox', outbox: o.oid, note: `${l.name} is offline; the message will be sent when it is back (for ${settings.outboxHours || 1} h).` } };
    }
    hub.mcpHub.messages.set(msg.id, msg);
    s.sent.set(msg.id, msg);
    const a = await call(l, 'chat.send', wire, fromOf(caller, extra));
    if (!a.ok) { hub.mcpHub.messages.delete(msg.id); s.sent.delete(msg.id); return a; }
    if (a.data && a.data.linked && caller.kind === 'chat') { s.crossLinks.add(`${theirChat.key}>${caller.key}`); }
    if (a.data && a.data.status === 'steered') {
      hub.mcpHub.messages.delete(msg.id); s.sent.delete(msg.id);
      return { ok: true, data: { chat: remoteKey, nickname: toName, status: 'steered', state: a.data.state, machine: { id: l.id, name: l.name } } };
    }
    const result = { messageId: msg.id, chat: remoteKey, nickname: toName, status: a.data.status, state: a.data.state, machine: { id: l.id, name: l.name } };
    if (!args.wait) { return { ok: true, data: { ...result, ...(caller.kind === 'chat' ? { note: 'The reply will come to your chat as a new message when it is ready.' } : {}) } }; }
    return { ok: true, data: { ...result, ...(await hub.mcpHub.waitFor(msg, caller, client, args.timeoutSeconds || 45)) } };
  }

  /** An agent started on another computer, with one of its accounts, in one of its folders. */
  async function startThere(client, caller, l, s, args) {
    if (!online(l)) { return { ok: false, error: `${l.name} is offline`, code: 'OFFLINE' }; }
    const msg = args.prompt ? { id: newId(), from: caller.id, fromKey: caller.kind === 'chat' ? caller.key : (args.reportTo || null), to: '', toWin: null, toName: '', text: String(args.prompt), created: now(), done: false, waiters: new Set(), awaited: !!args.wait, remote: l.id, starting: true } : null;
    let extra = {};
    if (caller.kind === 'chat') {
      const settingsHere = caller.win && caller.win.mcp;
      if (settingsHere && settingsHere.mayStart === false) { return { ok: false, error: 'Faustian is set not to let agents start agents (faustian.mcp.agentsMayStart).' }; }
      if (args.prompt) {
        const pending = [...hub.mcpHub.messages.values()].filter((m) => m.from === caller.id && !m.done && m.to).map((m) => m.created);
        const out = await hub.ask(caller.win, { kind: 'outgoing', chat: caller.chat, to: `a new agent on ${l.name}`, starting: true, pending }, 125000);
        if (!out.ok) { return out; }
        extra = { nickname: out.data.nickname, toolName: out.data.toolName };
      } else {
        const me = hub.allChats().find((x) => x.key === caller.key);
        extra = { nickname: me ? me.nickname : caller.key };
      }
      // Its account's group goes along: an agent starts agents only within its own group, there too.
      const mine = hub.allChats().find((x) => x.key === caller.key);
      extra.group = mine ? String(mine.group || '') : '';
    }
    if (msg) { hub.mcpHub.messages.set(msg.id, msg); s.sent.set(msg.id, msg); }
    // The model, effort and mode go only when given: an older Faustian there knows no such arguments.
    const opts = Object.fromEntries(['model', 'effort', 'mode'].filter((k) => typeof args[k] === 'string' && args[k]).map((k) => [k, args[k]]));
    const a = await call(l, 'agent.start', { account: args.account, folder: args.folder, prompt: args.prompt || '', ...opts, ...(msg ? { aid: msg.id } : {}) }, fromOf(caller, extra));
    if (!a.ok) { if (msg) { hub.mcpHub.messages.delete(msg.id); s.sent.delete(msg.id); } return a; }
    const key = `${l.id}:${a.data.chat}`;
    if (msg && !s.sent.has(msg.id) && !msg.done) { s.sent.set(msg.id, msg); }
    // An older Faustian there takes no model, effort or mode and says nothing of them: the caller is told.
    const unapplied = Object.keys(opts).length && !a.data.options ? { warning: `${l.name} runs an older Faustian that did not apply ${Object.keys(opts).join(', ')}; the agent started on its account's own settings` } : {};
    const result = { chat: key, key, nickname: a.data.nickname, account: a.data.account, folder: a.data.folder, ...(a.data.options ? { options: a.data.options } : {}), ...unapplied, machine: { id: l.id, name: l.name } };
    if (caller.kind === 'chat') { s.crossLinks.add(`${a.data.chat}>${caller.key}`); }
    if (!msg) { return { ok: true, data: result }; }
    msg.to = key;
    msg.toName = `${a.data.nickname} (${l.name})`;
    msg.starting = false;
    if (msg.early) { const ev = msg.early; msg.early = null; onEvent(l, ev); }
    if (!args.wait) { return { ok: true, data: { ...result, messageId: msg.id, status: 'queued' } }; }
    return { ok: true, data: { ...result, messageId: msg.id, ...(await hub.mcpHub.waitFor(msg, caller, client, args.timeoutSeconds || 45)) } };
  }

  // ------------------------------------------------------------ the outbox

  function queueOut(l, s, item) {
    const o = { ...item, oid: newId(), created: now() };
    s.outbox.push(o);
    log('computer outbox', { machine: l.id, chat: item.chat, queued: s.outbox.length });
    changed();
    return o;
  }

  /** Sends what waited, in order, once the computer is back; a message older than outboxHours is dropped. */
  async function flushOutbox(l) {
    const s = stateOf(l.id);
    expireOutbox(l);
    while (s.outbox.length && online(l)) {
      const o = s.outbox[0];
      const { from, ...wire } = o;
      const a = o.post
        ? await call(l, 'post', { chat: o.chat, msg: { type: 'send', text: o.text }, oid: o.oid }, from)
        : await call(l, 'chat.send', { ...wire, oid: o.oid }, from);
      if (!a.ok && a.code === 'OFFLINE') { return; }
      s.outbox.shift();
      if (!a.ok) {
        const msg = s.sent.get(o.aid);
        if (msg) { s.sent.delete(o.aid); hub.mcpHub.replied(msg, '', 'failed'); }
        notifyTabs(l, o.chat, { event: 'outboxFailed', text: o.text.slice(0, 80), error: a.error });
      } else { notifyTabs(l, o.chat, { event: 'outboxSent' }); }
      log('computer outbox sent', { machine: l.id, chat: o.chat, ok: !!a.ok });
    }
    changed();
  }

  function expireOutbox(l) {
    const s = stateOf(l.id);
    const limit = (Number(settings.outboxHours) > 0 ? Number(settings.outboxHours) : 1) * 3600 * 1000;
    const keep = [];
    for (const o of s.outbox) {
      if (now() - o.created <= limit) { keep.push(o); continue; }
      const msg = s.sent.get(o.aid);
      if (msg) { s.sent.delete(o.aid); hub.mcpHub.replied(msg, '', 'expired'); }
      notifyTabs(l, o.chat, { event: 'outboxExpired', text: o.text.slice(0, 80) });
      log('computer outbox dropped', { machine: l.id, chat: o.chat });
    }
    if (keep.length !== s.outbox.length) { s.outbox = keep; changed(); }
  }
  setInterval(() => { for (const l of links) { expireOutbox(l); } }, 60000).unref();

  function notifyTabs(l, theirKey, ev) {
    const set = stateOf(l.id).subs.get(theirKey);
    const msg = { t: 'machineEvent', ...ev, key: `${l.id}:${theirKey}` };
    if (set && set.size) { for (const sub of set) { if (sub.kind === 'window') { hub.toWindow(sub.win, msg); } } } else { hub.toWindows(msg); }
  }

  // ------------------------------------------------------------ followed chats of other computers

  function fanOut(l, theirKey, msg) {
    const set = stateOf(l.id).subs.get(theirKey);
    if (!set) { return; }
    const key = `${l.id}:${theirKey}`;
    let event = null;
    for (const sub of set) {
      if (sub.kind === 'window') { hub.toWindow(sub.win, { t: 'machineEvent', event: 'update', key, msg }); }
      else { if (!event) { event = hub.updateEvent(key, msg); } hub.toClient(sub.client, event); }
    }
  }

  function goneSub(l, theirKey) {
    const s = stateOf(l.id);
    const set = s.subs.get(theirKey);
    if (!set) { return; }
    const key = `${l.id}:${theirKey}`;
    for (const sub of set) {
      if (sub.kind === 'window') { hub.toWindow(sub.win, { t: 'machineEvent', event: 'gone', key }); } else { hub.toClient(sub.client, { t: 'event', event: 'chat.gone', chat: key }); }
    }
    s.subs.delete(theirKey);
  }

  function dropGoneSubs(l) {
    const s = stateOf(l.id);
    const live = new Set(s.chats.map((x) => x.key));
    for (const key of [...s.subs.keys()]) { if (!live.has(key)) { goneSub(l, key); } }
  }

  function dropSub(l, theirKey, test) {
    const s = stateOf(l.id);
    const set = s.subs.get(theirKey);
    if (!set) { return; }
    for (const sub of [...set]) { if (test(sub)) { set.delete(sub); } }
    if (!set.size) { s.subs.delete(theirKey); call(l, 'chat.unfollow', { chat: theirKey }).catch(() => {}); }
  }

  function clientGone(client) {
    for (const [id, c2] of [...askedClients]) { if (c2 === client) { const a = asks.get(id); if (a) { a(false); } } }
    for (const l of links) { for (const key of [...stateOf(l.id).subs.keys()]) { dropSub(l, key, (x) => x.client === client); } }
  }
  function windowGone(win) { for (const l of links) { for (const key of [...stateOf(l.id).subs.keys()]) { dropSub(l, key, (x) => x.win === win); } } }

  /** Splits `<machine>:<their key>`. */
  function splitKey(key) {
    const at = String(key || '').indexOf(':');
    if (at < 0) { return null; }
    const l = linkById(key.slice(0, at));
    return l ? { link: l, chat: key.slice(at + 1) } : null;
  }

  // ------------------------------------------------------------ revoking

  /** Removes a link on this side. `why`: 'here' (the user here), 'by-them', 'expired'. */
  function removed(l, why) {
    const s = stateOf(l.id);
    s.removed = true;
    clearTimeout(s.retry);
    if (why !== 'by-them' && s.peer && s.peer.ready) { send(s.peer, { t: 'revoked' }); }
    links = links.filter((x) => x !== l);
    save();
    const started = [...s.startedHere].filter((k) => hub.allChats().some((x) => x.key === k));
    for (const key of [...s.subs.keys()]) { goneSub(l, key); }
    for (const [, msg] of s.sent) { hub.mcpHub.replied(msg, '', 'closed'); }
    states.delete(l.id);
    if (s.peer) { const p = s.peer; setTimeout(() => p.conn.close(1000), why === 'by-them' ? 0 : 50); }
    log('computer removed', { machine: l.id, name: l.name, why });
    hub.toWindows({ t: 'machineEvent', event: 'removed', id: l.id, name: l.name, why, started });
    changed();
  }

  // ------------------------------------------------------------ the windows' requests

  /** What a window asks of the computers part: `{t: 'machine', id, op, ...}`. */
  async function fromWindow(win, m) {
    switch (m.op) {
      case 'list': return { ok: true, data: { list: listFor(), access: accessInfo(), name: myName(), fingerprint: myFp } };
      case 'settings': {
        const overlay = !!settings.privateNetworks;
        settings = { ...settings, ...(m.settings && typeof m.settings === 'object' ? m.settings : {}) };
        hub.syncMethods(overlay !== !!settings.privateNetworks);
        changed();
        return { ok: true };
      }
      case 'access': if (m.on) { accessOn(m.hours, m.ms); } else { accessOff('turned off'); } return { ok: true, data: accessInfo() };
      case 'accept': return { ok: true, data: await acceptStart(win.id, m.owner) };
      case 'acceptStop': pairing = null; changed(); return { ok: true };
      case 'add': { const l = await addByLink(m.link, win.id); return { ok: true, data: { id: l.id, name: l.name } }; }
      case 'pairAnswer': { const a = asks.get(m.ask); if (a) { a(!!m.ok); } return { ok: true }; }
      case 'rename': {
        const r = resolve(m.machine);
        if (!r.link) { return { ok: false, error: r.error }; }
        const name = String(m.name || '').trim();
        if (!name || name.includes(':') || isWindowId(name)) { return { ok: false, error: 'a name without ":" that is not eight hex digits' }; }
        if (links.some((x) => x !== r.link && x.name.toLowerCase() === name.toLowerCase())) { return { ok: false, error: 'another computer has that name' }; }
        r.link.name = name.slice(0, 40);
        save(); changed();
        return { ok: true, data: { name: r.link.name } };
      }
      case 'grants': {
        const r = resolve(m.machine);
        if (!r.link) { return { ok: false, error: r.error }; }
        r.link.grants = grantsOf.clean(m.grants, r.link.grants);
        save();
        log('computer grants', { machine: r.link.id, grants: r.link.grants });
        const s = stateOf(r.link.id);
        if (s.peer && s.peer.ready) { send(s.peer, { t: 'grants', grants: r.link.grants }); sendChats(s.peer); }
        changed();
        return { ok: true, data: r.link.grants };
      }
      case 'keepAccepting': {
        const r = resolve(m.machine);
        if (!r.link) { return { ok: false, error: r.error }; }
        r.link.keepAccepting = r.link.owner === 'self' && !!m.on;
        save(); hub.syncMethods(); changed();
        return { ok: true };
      }
      case 'revoke': { const r = resolve(m.machine); if (!r.link) { return { ok: false, error: r.error }; } removed(r.link, 'here'); return { ok: true }; }
      case 'reconnectLink': {
        const r = resolve(m.machine);
        if (!r.link) { return { ok: false, error: r.error }; }
        return { ok: true, data: { link: `faustian-pair:${myAddresses().map(encodeURIComponent).join(',')}#h=${myFp}&l=${r.link.id}` } };
      }
      case 'reconnect': {
        const p = parseLink(m.link);
        const l = p && p.link ? linkById(p.link) : null;
        if (!l || l.fingerprint !== p.fingerprint) { return { ok: false, error: 'this reconnect link is not for a computer paired here' }; }
        learnAddresses(l, p.addresses);
        save();
        return { ok: await dial(l, p.addresses), data: { name: l.name } };
      }
      case 'dial': { const r = resolve(m.machine); if (r.link) { dialAll(true); } return { ok: true }; }
      case 'call': {
        const r = resolve(m.machine);
        if (!r.link) { return { ok: false, error: r.error }; }
        const op = String(m.callOp || '');
        if (op === 'agent.start') { return startThere(null, { kind: 'window', id: `window:${win.id}`, label: 'window' }, r.link, stateOf(r.link.id), { ...(m.args || {}), reportTo: m.args && m.args.reportTo ? (String(m.args.reportTo).includes(':') ? String(m.args.reportTo) : `${win.id}:${m.args.reportTo}`) : null }); }
        return call(r.link, op, m.args || {}, { kind: 'window' });
      }
      case 'follow': {
        const k = splitKey(m.key);
        if (!k) { return { ok: false, error: 'no such computer' }; }
        if (m.on) {
          const s = stateOf(k.link.id);
          const set = s.subs.get(k.chat) || new Set();
          if (![...set].some((x) => x.win === win)) { set.add({ kind: 'window', win }); }
          s.subs.set(k.chat, set);
          return call(k.link, 'chat.follow', { chat: k.chat });
        }
        dropSub(k.link, k.chat, (x) => x.win === win);
        return { ok: true };
      }
      case 'post': {
        const k = splitKey(m.key);
        if (!k) { return { ok: false, error: 'no such computer' }; }
        const msg = m.msg && typeof m.msg === 'object' ? m.msg : {};
        if (!online(k.link)) {
          if (msg.type !== 'send' || typeof msg.text !== 'string') { return { ok: false, error: `${k.link.name} is offline`, code: 'OFFLINE' }; }
          const o = queueOut(k.link, stateOf(k.link.id), { chat: k.chat, text: msg.text, post: true, from: { kind: 'window' } });
          return { ok: true, data: { outbox: o.oid } };
        }
        if (msg.type === 'dropFile') { return call(k.link, 'upload', { chat: k.chat, name: msg.name, mime: msg.mime, data: msg.data }); }
        return call(k.link, 'post', { chat: k.chat, msg });
      }
      case 'withdraw': {
        for (const l of links) {
          const s = stateOf(l.id);
          const o = s.outbox.find((x) => x.oid === m.oid);
          if (!o) { continue; }
          s.outbox = s.outbox.filter((x) => x !== o);
          const msg = s.sent.get(o.aid);
          if (msg) { s.sent.delete(o.aid); hub.mcpHub.replied(msg, '', 'withdrawn'); }
          changed();
          return { ok: true };
        }
        return { ok: false, error: 'no such message' };
      }
      case 'stopStarted': {
        // After a link is removed: stop the agents it had started here, as the user chose.
        const keys = Array.isArray(m.chats) ? m.chats.map(String) : [];
        for (const key of keys) { const t = target(key); if (!t.error) { await hub.ask(t.win, { kind: 'stop', chat: t.chat, from: { kind: 'terminal' } }); } }
        return { ok: true };
      }
      default: return { ok: false, error: 'unknown request' };
    }
  }

  /** Messages from a window this module takes; false for the rest. */
  function onWindowMessage(win, m) {
    if (m.t === 'machine') {
      fromWindow(win, m).then((r) => hub.toWindow(win, { ...r, t: 'machineReply', id: m.id }), (err) => hub.toWindow(win, { t: 'machineReply', id: m.id, ok: false, error: err.message }));
      return true;
    }
    if (m.t === 'done') {
      // Also the agents' part's (remote/agents.js); a reply to another computer's message is ours.
      if (!windowDone(String(m.messageId || ''), m.reply, m.state)) {
        const id = String(m.messageId || '');
        if (id && !hub.mcpHub.messages.has(id)) { earlyDone.set(id, { reply: m.reply, state: m.state, at: now() }); setTimeout(() => earlyDone.delete(id), 30000).unref(); }
      }
      return false;
    }
    return false;
  }

  /** The hub is stopping: tell no one (they will find the link offline), close the connections. */
  function close() {
    for (const s of states.values()) { clearTimeout(s.retry); s.removed = true; if (s.peer) { s.peer.conn.close(1001); } }
    if (advertised) { advertised.stop(); advertised = null; }
    if (browser) { browser.stop(); browser = null; }
  }

  // Dial every link at start.
  setTimeout(() => dialAll(true), 300).unref();

  return {
    incoming, listening, onlineCount, onUpdate, chatsChanged, route, handles, run, onWindowMessage, clientGone, windowGone, close, netChanged,
    privateNetworks: () => !!settings.privateNetworks,
    // For tests and the CLI's pairing over SSH.
    _links: () => links, parseLink, deniedHere: (f) => deniedHere(f), chainFor,
  };
}

module.exports = { create, linkId, isWindowId };
