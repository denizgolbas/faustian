// The phone's link to one computer: pairing, the handshake, the encrypted channel, requests and
// their replies, and reconnecting. The same protocol as the phone page (extension/media/remote/app.js)
// and the hub (extension/remote/hub.js, onPhone and handshake), without any screen: it runs in the
// app and, for the tests, in Node against a real hub. It needs only the global WebSocket and fetch.
import { unzlibSync } from 'fflate';
import { b64, equal, fromUtf8, unb64 } from './bytes';
import { channel, compareCode, fingerprint, publicKey, sealPairing, sessionKeys, sharedSecret, type Channel } from './crypto';
import { isTunnel, mergeAddresses, wsUrl, type PairLink } from './pairlink';
import { randomBytes } from './random';

/** What the phone keeps for a paired computer (in the Keychain / Keystore, see store/computers.ts). */
export interface Computer {
  /** The fingerprint of the computer's key: the computer's id on this phone. */
  fp: string;
  /** This phone's id on that computer. */
  device: string;
  /** This phone's key pair for that computer, base64url. */
  priv: string;
  pub: string;
  /** The computer's public key, base64url. */
  hubPub: string;
  addresses: string[];
  name: string;
}

/** What the app tells the hub it is (hub.js, clientOf). */
export interface ClientInfo { kind: 'app'; os: 'ios' | 'android' | 'other'; version: string }

export type Status = 'connecting' | 'online' | 'offline' | 'forgotten';

export interface ChatSummary {
  key: string;
  id: string;
  nickname: string;
  tool?: string;
  toolName?: string;
  accountLabel?: string;
  color?: string;
  title?: string;
  state: string;
  sleeping?: boolean;
  autoApprove?: boolean;
  cwd?: string;
  project?: string;
  window: string;
  windowLabel?: string;
  lastActivity?: number;
  /** Started by an agent; `parentKey` is the chat that started it while that one is open. */
  startedByAgent?: boolean;
  parentKey?: string;
  startedByName?: string;
  /** The user wants every chat as a row of its own (faustian.chats.flatList). */
  listFlat?: boolean;
  [more: string]: unknown;
}

export interface Reply { ok: boolean; data?: any; error?: string }

export interface Handlers {
  status?(status: Status, via?: 'wifi' | 'tunnel'): void;
  /** `resumed`: the computer carried on the session it had for this phone, and sent what it missed. */
  ready?(info: { computer: string; api: number; features: string[]; resumed: boolean }): void;
  chats?(list: ChatSummary[]): void;
  update?(chat: string, msg: any): void;
  /** The computer's record changed (a name, new addresses): the app saves it. */
  changed?(computer: Computer): void;
}

const OPEN_TIMEOUT = 5000;
const HELLO_TIMEOUT = 8000;
/** Tries again after a failure: first soon, then less and less often, up to RETRY_MOST. */
const RETRY_FIRST = 1000;
const RETRY_MOST = 30000;
/** A connection that closed after working is made again at once (a moment, not a backoff)... */
const RETRY_DROPPED = 300;
/** ...when it worked at least this long; one that closes sooner counts as a failure. */
const STAYED_UP = 10000;
/** With sessions (`resume`): how often a quiet connection is checked, and how long its answer may take. */
const PING_EVERY = 20000;
const PONG_WITHIN = 6000;
/** How soon after a numbered message the computer is told it came (`ack`), so it keeps no more than it must. */
const ACK_AFTER = 2000;
/** How long a request that changes something (requestOnce) is tried again, over new connections. */
const ONCE_FOR = 45000;

/** A new id for a request that must be done once however often it is sent (hub.js `cid`). */
export function newCid(): string { return b64(randomBytes(12)); }

/** The wait before try number `n` (from 0) after failures: doubled each time, with some jitter. */
export function retryDelay(n: number): number {
  const base = Math.min(RETRY_MOST, RETRY_FIRST * 2 ** Math.min(n, 10));
  return Math.round(base * (0.8 + Math.random() * 0.4));
}

/**
 * Opens a socket to every address at once and gives the first that opens, with its address; the
 * others are closed. Null when none opens in time. On a new network the computer's Wi-Fi address
 * may hang while its tunnel answers: neither waits for the other.
 */
export function firstOpen(urls: string[], timeout = OPEN_TIMEOUT): Promise<{ s: WebSocket; url: string } | null> {
  return new Promise((resolve) => {
    let left = urls.length;
    let won = false;
    if (!left) { resolve(null); return; }
    for (const url of urls) {
      openSocket(url, timeout).then((s) => {
        left--;
        if (s && !won) { won = true; resolve({ s, url }); } else if (s) { try { s.close(); } catch { /* closed */ } }
        if (!left && !won) { resolve(null); }
      });
    }
  });
}

/** A WebSocket that opened, or null after the time limit. */
function openSocket(url: string, timeout = OPEN_TIMEOUT): Promise<WebSocket | null> {
  return new Promise((resolve) => {
    let s: WebSocket;
    try { s = new WebSocket(wsUrl(url)); } catch { resolve(null); return; }
    const timer = setTimeout(() => { try { s.close(); } catch { /* never opened */ } resolve(null); }, timeout);
    s.onopen = () => { clearTimeout(timer); resolve(s); };
    s.onerror = () => { clearTimeout(timer); resolve(null); };
  });
}

/** The next frame of a handshake (plain JSON), or null when the socket closes or the time runs out. */
function nextFrame(s: WebSocket, timeout = 0): Promise<any> {
  return new Promise((resolve) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const done = (v: any) => { if (timer) { clearTimeout(timer); } s.onmessage = null; s.onclose = null; resolve(v); };
    s.onmessage = (e) => { try { done(JSON.parse(String(e.data))); } catch { done(null); } };
    s.onclose = () => done(null);
    if (timeout) { timer = setTimeout(() => done(null), timeout); }
  });
}

export class PairError extends Error {
  constructor(public reason: 'wrong-key' | 'offline' | 'rejected' | 'code' | 'paired', message?: string) { super(message || reason); }
}

/**
 * Pairs with the computer of a scanned link. `onCompare` gets the six digits to show while the
 * computer asks its user. Resolves with the computer to keep and a connection already up.
 */
export async function pair(link: PairLink, opts: { name: string; client: ClientInfo; onCompare?(code: string): void; handlers?: Handlers }): Promise<{ computer: Computer; connection: Connection }> {
  if (!link.code) { throw new PairError('code'); }
  let hubPub: Uint8Array | null = null;
  let got: { s: WebSocket; url: string } | null = null;
  for (const url of link.addresses) {
    try {
      // The computer's key, checked against the fingerprint in the QR code before anything is sent.
      // An address that does not answer (the computer's Wi-Fi address, from mobile data) is given
      // up on like a socket that does not open, so the next address gets its turn.
      const stop = new AbortController();
      const timer = setTimeout(() => stop.abort(), HELLO_TIMEOUT);
      const r = await fetch(`${url}/k`, { cache: 'no-store', signal: stop.signal } as RequestInit).finally(() => clearTimeout(timer));
      const k = await r.json();
      const pub = unb64(String(k.pub || ''));
      if (fingerprint(pub) !== link.fingerprint) { throw new PairError('wrong-key'); }
      hubPub = pub;
      const s = await openSocket(url);
      if (s) { got = { s, url }; break; }
    } catch (err) {
      if (err instanceof PairError) { throw err; }
      /* the next address */
    }
  }
  if (!hubPub || !got) { throw new PairError('offline'); }
  const priv = randomBytes(32);
  const pub = publicKey(priv);
  const n = randomBytes(16);
  const shared = sharedSecret(priv, hubPub);
  const box = sealPairing(shared, n, { code: link.code, name: opts.name });
  got.s.send(JSON.stringify({ t: 'pair', v: 1, pub: b64(pub), n: b64(n), box: b64(box), client: opts.client }));
  let f = await nextFrame(got.s, HELLO_TIMEOUT);
  if (f && f.t === 'pairWait') {
    opts.onCompare?.(compareCode(hubPub, pub));
    f = await nextFrame(got.s); // the computer's user takes their time; the hub gives up after 2 minutes
  }
  if (!f || f.t !== 'hello' || typeof f.device !== 'string') {
    try { got.s.close(); } catch { /* closed */ }
    throw new PairError(f && f.e === 'rejected' ? 'rejected' : f && f.e === 'pairing-code' ? 'code' : 'offline');
  }
  const computer: Computer = { fp: link.fingerprint, device: f.device, priv: b64(priv), pub: b64(pub), hubPub: b64(hubPub), addresses: link.addresses, name: '' };
  const connection = new Connection(computer, opts.client, opts.handlers || {});
  connection.adopt(got.s, got.url, sessionKeys(shared, n, unb64(String(f.n || ''))));
  return { computer, connection };
}

/** A paired computer's connection: connects, reconnects, and carries requests. */
export class Connection {
  status: Status = 'offline';
  via: 'wifi' | 'tunnel' | undefined;
  /** The address in use while connected: which way the phone reaches the computer. */
  url = '';
  api = 1;
  features: string[] = [];
  chats: ChatSummary[] = [];
  private sock: WebSocket | null = null;
  private chan: Channel | null = null;
  private attempt = 0;
  private trying = 0;
  private retry: ReturnType<typeof setTimeout> | null = null;
  private closed = false;
  private nextId = 1;
  private waiting = new Map<number, (r: Reply) => void>();
  private chunks = new Map<number, string[]>();
  /** How many messages came compressed. */
  packed = 0;
  /** Who hears messages of a kind the connection itself does not handle (`projectChanged`…): kind -> listeners. */
  private hearers = new Map<string, Set<(m: any) => void>>();
  /** Failures in a row, for the wait before the next try (retryDelay). */
  private failures = 0;
  /**
   * The session the computer keeps for this phone (hub.js `resume`), and the number of the last
   * message of it that came: a new connection asks for what came after it.
   */
  sid = '';
  last = 0;
  /** Whether the last `ready` carried the session on (what was missed came) or started anew. */
  resumed = false;
  /** How long the computer remembers a request's id (`cidFor` in `ready`); 0 when it does not say. */
  cidFor = 0;
  /** When the last `ready` came. */
  private upAt = 0;
  private ackTimer: ReturnType<typeof setTimeout> | null = null;
  private acked = 0;
  private pingTimer: ReturnType<typeof setInterval> | null = null;
  private pongDue = 0;
  private pongTimer: ReturnType<typeof setTimeout> | null = null;
  private onlineWaiters = new Set<() => void>();
  /** Between `ready` and the connection's end: requests can go. */
  private up = false;

  constructor(public computer: Computer, private client: ClientInfo, public handlers: Handlers) {}

  private setStatus(status: Status) {
    this.status = status;
    this.handlers.status?.(status, this.via);
    if (status === 'online') { for (const fn of [...this.onlineWaiters]) { fn(); } }
  }

  /**
   * Connects over the first address that answers (all are tried at once); on failure tries again
   * later by itself. `keep`: the connection there is now stays in use until the new one is up
   * (the network changed: the old one may still work, and the computer hands the session over).
   */
  async connect(keep = false): Promise<void> {
    if (this.closed) { return; }
    const turn = ++this.attempt;
    this.trying = Date.now();
    this.clearRetry();
    const keeping = keep && !!this.sock;
    if (!keeping) { this.drop(); this.setStatus('connecting'); }
    const got = await firstOpen(this.computer.addresses);
    if (turn !== this.attempt) { got?.s.close(); return; }
    if (!got) { this.failed(keeping); return; }
    const n = randomBytes(16);
    got.s.send(JSON.stringify({ t: 'hello', v: 1, device: this.computer.device, n: b64(n), client: this.client }));
    const hello = await nextFrame(got.s, HELLO_TIMEOUT);
    if (turn !== this.attempt) { got.s.close(); return; }
    if (!hello || hello.t !== 'hello') {
      try { got.s.close(); } catch { /* closed */ }
      if (hello && hello.e === 'unknown-device') { this.drop(); this.trying = 0; this.setStatus('forgotten'); return; }
      this.failed(keeping);
      return;
    }
    const shared = sharedSecret(unb64(this.computer.priv), unb64(this.computer.hubPub));
    // The old connection, kept until now, is let go: the computer moves the session to the new one.
    if (keeping) { this.drop(); }
    this.adopt(got.s, got.url, sessionKeys(shared, n, unb64(String(hello.n || ''))));
  }

  /**
   * The phone's network changed (Wi-Fi to mobile data, a new Wi-Fi), or came back: a connection
   * is made at once over whichever address answers now, with no wait from earlier failures. One
   * that is up stays in use until the new one is (connect `keep`).
   */
  netChanged(connected = true) {
    if (this.closed || this.status === 'forgotten' || !connected) { return; }
    this.failures = 0;
    this.connect(true);
  }

  /** From the handshake on, every frame is encrypted; the first one proves this phone's key. */
  adopt(s: WebSocket, url: string, keys: ReturnType<typeof sessionKeys>) {
    this.clearRetry();
    this.trying = 0;
    this.upAt = 0;
    this.sock = s;
    this.chan = channel(keys);
    this.via = isTunnel(url) ? 'tunnel' : 'wifi';
    this.url = url;
    s.onmessage = (e) => {
      if (this.sock !== s || !this.chan) { return; }
      let frame: unknown;
      try { frame = JSON.parse(String(e.data)); } catch { return; }
      let m: any = this.chan.unwrap(frame);
      // A long message (a whole chat) comes compressed: `z` in `auth` asked for it (hub.js sendPhone).
      if (m && m.t === 'z') { try { m = JSON.parse(fromUtf8(unzlibSync(unb64(String(m.d))))); this.packed++; } catch { m = null; } }
      if (m) { this.onMessage(m); } else { s.close(); }
    };
    s.onclose = () => {
      if (this.sock !== s) { return; }
      this.drop();
      // A connection that worked a while and closed is made again at once. One that closed soon
      // after it was up (the computer let it go at once) is a failure: the waits grow.
      if (this.closed) { return; }
      this.setStatus('offline');
      if (this.upAt && Date.now() - this.upAt >= STAYED_UP) { this.failures = 0; this.again(RETRY_DROPPED); } else { this.again(retryDelay(this.failures++)); }
    };
    // `z`: long messages may come compressed. `page`: a long chat comes as its end only, and its
    // earlier items in pages as the chat is scrolled up to them (`earlier`, model.ts). `tail`: for a
    // computer from before pages, a long chat's end comes first and the rest after it. `resume`:
    // the computer keeps a session for this phone; with the one it had and the last message of it
    // that came, what was sent meanwhile comes now (hub.js authPhone).
    this.send({ t: 'auth', z: true, tail: true, page: true, resume: true, ...(this.sid ? { sid: this.sid, last: this.last } : {}) });
  }

  /** No connection was made. `keeping`: the one there is still works, as far as is known. */
  private failed(keeping = false) {
    this.trying = 0;
    if (keeping && this.sock) { return; }
    this.setStatus('offline');
    this.again(retryDelay(this.failures++));
  }

  private again(ms: number) {
    this.clearRetry();
    this.retry = setTimeout(() => { if (!this.sock && !this.closed) { this.connect(); } }, ms);
  }

  private clearRetry() { if (this.retry) { clearTimeout(this.retry); this.retry = null; } }

  /** The connection is given up; whoever waited for an answer is told. */
  private drop() {
    const s = this.sock;
    this.sock = null;
    this.chan = null;
    this.up = false;
    this.stopTimers();
    if (s) { s.onclose = null; s.onmessage = null; try { s.close(); } catch { /* closed */ } }
    const asked = [...this.waiting.values()];
    this.waiting.clear();
    this.chunks.clear();
    for (const done of asked) { done({ ok: false, error: 'offline' }); }
  }

  /**
   * The app came back to the foreground, or the network changed. A connection that died without a
   * word is tested, and a new one is made when it does not answer.
   */
  wake() {
    if (this.closed || this.status === 'forgotten') { return; }
    if (!this.sock) { if (!this.trying || Date.now() - this.trying > 6000) { this.failures = 0; this.connect(); } return; }
    if (this.features.includes('resume')) { this.ping(4000); return; }
    const s = this.sock;
    this.request({ t: 'list' }, 4000).then((r) => { if (!r.ok && this.sock === s) { this.connect(); } });
  }

  /** Stops for good: no more tries. */
  close() {
    this.closed = true;
    this.clearRetry();
    this.drop();
    this.setStatus('offline');
    for (const fn of [...this.onlineWaiters]) { fn(); }
  }

  /**
   * Asks the computer whether the connection still works (and says what came, as `ack` does); one
   * that does not answer within `within` is given up and made again. Only with sessions.
   */
  private ping(within = PONG_WITHIN) {
    const s = this.sock;
    if (!s || this.pongDue) { return; }
    this.pongDue = Date.now() + within;
    this.send({ t: 'ping', id: 0, s: this.last });
    this.acked = this.last;
    this.pongTimer = setTimeout(() => {
      this.pongTimer = null;
      if (this.sock === s && this.pongDue && Date.now() >= this.pongDue) { this.pongDue = 0; this.connect(); }
    }, within);
  }

  private stopTimers() {
    if (this.pingTimer) { clearInterval(this.pingTimer); this.pingTimer = null; }
    if (this.ackTimer) { clearTimeout(this.ackTimer); this.ackTimer = null; }
    if (this.pongTimer) { clearTimeout(this.pongTimer); this.pongTimer = null; }
    this.pongDue = 0;
  }

  /** Waits until the connection is online (true), or `ms` passes or it is closed (false). */
  untilOnline(ms: number): Promise<boolean> {
    if (this.up) { return Promise.resolve(true); }
    return new Promise((resolve) => {
      const done = () => { clearTimeout(timer); this.onlineWaiters.delete(done); resolve(this.up); };
      const timer = setTimeout(done, Math.max(0, ms));
      this.onlineWaiters.add(done);
    });
  }

  /**
   * A request that changes something (a message, an answer to a permission), done once however
   * often it is sent: it carries an id of its own (`cid`, hub.js ONCE), and is sent again over the
   * next connection when the one it went on was lost before the answer came.
   */
  async requestOnce(m: { t: string; [k: string]: unknown }, timeout = 25000, cid = newCid()): Promise<Reply> {
    const end = Date.now() + ONCE_FOR;
    // A computer from before ids (no `resume`) could do it twice: asked once only.
    if (!this.features.includes('resume')) { return this.request(m, timeout); }
    for (;;) {
      const r = await this.request({ ...m, cid }, timeout);
      if (r.ok || r.error !== 'offline' || this.closed || Date.now() >= end) { return r; }
      if (!(await this.untilOnline(end - Date.now()))) { return r; }
    }
  }

  send(m: object) { if (this.sock && this.chan) { this.sock.send(JSON.stringify(this.chan.wrap(m))); } }

  /** A request and its reply; `{ ok: false }` when offline or after the time limit. */
  request(m: { t: string; [k: string]: unknown }, timeout = 60000): Promise<Reply> {
    return new Promise((resolve) => {
      if (!this.sock || !this.chan) { resolve({ ok: false, error: 'offline' }); return; }
      const id = this.nextId++;
      const timer = setTimeout(() => { this.chunks.delete(id); if (this.waiting.delete(id)) { resolve({ ok: false, error: 'timeout' }); } }, timeout);
      this.waiting.set(id, (r) => { clearTimeout(timer); resolve(r); });
      this.send({ ...m, id });
    });
  }

  /** Hears the computer's messages of one kind; returns the function that stops hearing them. */
  on(kind: string, fn: (m: any) => void): () => void {
    const set = this.hearers.get(kind) || new Set();
    set.add(fn);
    this.hearers.set(kind, set);
    return () => { set.delete(fn); if (!set.size) { this.hearers.delete(kind); } };
  }

  private onMessage(m: any) {
    // A numbered message of the session (hub.js sendPhone): one that came before (sent again
    // after a change of connection) is not taken twice.
    if (typeof m.s === 'number' && m.t !== 'pong') {
      if (this.sid && m.s <= this.last) { return; }
      this.last = m.s;
      if (!this.ackTimer) { this.ackTimer = setTimeout(() => { this.ackTimer = null; if (this.last > this.acked) { this.acked = this.last; this.send({ t: 'ack', s: this.last }); } }, ACK_AFTER); }
    }
    for (const fn of this.hearers.get(String(m.t)) || []) { try { fn(m); } catch { /* a screen's fault is its own */ } }
    switch (m.t) {
      case 'ready': {
        this.api = Number(m.api) || 1;
        this.features = Array.isArray(m.features) ? m.features.map(String) : [];
        // A session carried on keeps its numbers; a new one (or none: an older computer) starts them again.
        this.resumed = m.resumed === true && typeof m.sid === 'string' && m.sid === this.sid;
        if (!this.resumed) { this.last = 0; this.acked = 0; }
        this.sid = typeof m.sid === 'string' ? m.sid : '';
        this.cidFor = Number(m.cidFor) > 0 ? Number(m.cidFor) : 0;
        this.upAt = Date.now();
        this.up = true;
        if (this.sid && !this.pingTimer) { this.pingTimer = setInterval(() => this.ping(), PING_EVERY); }
        this.computer = { ...this.computer, name: String(m.computer || this.computer.name || ''), addresses: mergeAddresses(m.addresses, this.computer.addresses) };
        this.handlers.changed?.(this.computer);
        this.setStatus('online');
        this.handlers.ready?.({ computer: this.computer.name, api: this.api, features: this.features, resumed: this.resumed });
        break;
      }
      case 'addresses':
        this.computer = { ...this.computer, addresses: mergeAddresses(m.list, this.computer.addresses) };
        this.handlers.changed?.(this.computer);
        break;
      case 'chats':
        this.chats = Array.isArray(m.list) ? m.list : [];
        this.handlers.chats?.(this.chats);
        break;
      case 'update': this.handlers.update?.(String(m.chat), m.msg); break;
      case 'pong': this.pongDue = 0; if (this.pongTimer) { clearTimeout(this.pongTimer); this.pongTimer = null; } break;
      case 'chunk': {
        if (!this.waiting.has(m.id)) { break; }
        const list = this.chunks.get(m.id) || [];
        list[m.n] = m.data;
        this.chunks.set(m.id, list);
        break;
      }
      case 'reply': {
        const done = this.waiting.get(m.id);
        // A file sent in chunks: its parts are put back together before the reply is given.
        if (m.data && m.data.chunks) { m.data.data = (this.chunks.get(m.id) || []).join(''); }
        this.chunks.delete(m.id);
        if (done) { this.waiting.delete(m.id); done(m); }
        break;
      }
      default:
    }
  }
}

/** Whether a computer's saved key still matches its fingerprint (a damaged store is not trusted). */
export function sane(c: Computer): boolean {
  try { return equal(unb64(fingerprint(unb64(c.hubPub))), unb64(c.fp)) && unb64(c.priv).length === 32; } catch { return false; }
}
