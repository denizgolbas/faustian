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
  ready?(info: { computer: string; api: number; features: string[] }): void;
  chats?(list: ChatSummary[]): void;
  update?(chat: string, msg: any): void;
  /** The computer's record changed (a name, new addresses): the app saves it. */
  changed?(computer: Computer): void;
}

const OPEN_TIMEOUT = 5000;
const HELLO_TIMEOUT = 8000;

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

  constructor(public computer: Computer, private client: ClientInfo, public handlers: Handlers) {}

  private setStatus(status: Status) {
    this.status = status;
    this.handlers.status?.(status, this.via);
  }

  /** Connects over the first address that answers; on failure tries again later by itself. */
  async connect(): Promise<void> {
    if (this.closed) { return; }
    const turn = ++this.attempt;
    this.trying = Date.now();
    this.clearRetry();
    this.drop();
    this.setStatus('connecting');
    let got: { s: WebSocket; url: string } | null = null;
    for (const url of this.computer.addresses) {
      const s = await openSocket(url);
      if (turn !== this.attempt) { s?.close(); return; }
      if (s) { got = { s, url }; break; }
    }
    if (!got) { this.failed(); return; }
    const n = randomBytes(16);
    got.s.send(JSON.stringify({ t: 'hello', v: 1, device: this.computer.device, n: b64(n), client: this.client }));
    const hello = await nextFrame(got.s, HELLO_TIMEOUT);
    if (turn !== this.attempt) { got.s.close(); return; }
    if (!hello || hello.t !== 'hello') {
      try { got.s.close(); } catch { /* closed */ }
      if (hello && hello.e === 'unknown-device') { this.trying = 0; this.setStatus('forgotten'); return; }
      this.failed();
      return;
    }
    const shared = sharedSecret(unb64(this.computer.priv), unb64(this.computer.hubPub));
    this.adopt(got.s, got.url, sessionKeys(shared, n, unb64(String(hello.n || ''))));
  }

  /** From the handshake on, every frame is encrypted; the first one proves this phone's key. */
  adopt(s: WebSocket, url: string, keys: ReturnType<typeof sessionKeys>) {
    this.clearRetry();
    this.trying = 0;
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
      if (!this.closed) { this.setStatus('offline'); this.again(3000); }
    };
    // `z`: long messages may come compressed. `page`: a long chat comes as its end only, and its
    // earlier items in pages as the chat is scrolled up to them (`earlier`, model.ts). `tail`: for a
    // computer from before pages, a long chat's end comes first and the rest after it.
    this.send({ t: 'auth', z: true, tail: true, page: true });
  }

  private failed() {
    this.trying = 0;
    this.setStatus('offline');
    this.again(5000);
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
    if (!this.sock) { if (!this.trying || Date.now() - this.trying > 6000) { this.connect(); } return; }
    const s = this.sock;
    this.request({ t: 'list' }, 4000).then((r) => { if (!r.ok && this.sock === s) { this.connect(); } });
  }

  /** Stops for good: no more tries. */
  close() {
    this.closed = true;
    this.clearRetry();
    this.drop();
    this.setStatus('offline');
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
    for (const fn of this.hearers.get(String(m.t)) || []) { try { fn(m); } catch { /* a screen's fault is its own */ } }
    switch (m.t) {
      case 'ready': {
        this.api = Number(m.api) || 1;
        this.features = Array.isArray(m.features) ? m.features.map(String) : [];
        this.computer = { ...this.computer, name: String(m.computer || this.computer.name || ''), addresses: mergeAddresses(m.addresses, this.computer.addresses) };
        this.handlers.changed?.(this.computer);
        this.setStatus('online');
        this.handlers.ready?.({ computer: this.computer.name, api: this.api, features: this.features });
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
