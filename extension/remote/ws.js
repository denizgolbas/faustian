// A small WebSocket server (RFC 6455) for the hub: text messages, ping and pong, close.
// Enough for the phone page; no extensions, no compression. And its client side (`connect`), for a
// hub that dials another computer's hub (remote/peers.js): the same frames, masked as a client's must be.
const http = require('http');
const https = require('https');
const crypto = require('crypto');
const { EventEmitter } = require('events');

const GUID = '258EAFA5-E914-47DA-95CA-C5AB0DC85B11';
const MAX_MESSAGE = 32 * 1024 * 1024;
const PING_EVERY = 25000;

/**
 * Takes over an HTTP upgrade request. Returns the connection, or null after refusing it.
 * The connection emits 'message' (text) and 'close'. `head`: bytes that came with the request,
 * read once the caller has its listeners in place.
 */
function accept(req, socket, head) {
  const key = req.headers['sec-websocket-key'];
  if (String(req.headers.upgrade || '').toLowerCase() !== 'websocket' || !key) {
    socket.end('HTTP/1.1 400 Bad Request\r\n\r\n');
    return null;
  }
  const acceptKey = crypto.createHash('sha1').update(key + GUID).digest('base64');
  socket.write(['HTTP/1.1 101 Switching Protocols', 'Upgrade: websocket', 'Connection: Upgrade', `Sec-WebSocket-Accept: ${acceptKey}`, '', ''].join('\r\n'));
  socket.setNoDelay(true);
  const conn = new Connection(socket);
  if (head && head.length) { setImmediate(() => conn.onData(head)); }
  return conn;
}

class Connection extends EventEmitter {
  /** @param {import('net').Socket} socket @param {{client?: boolean}} [opts] `client`: this side dialled. */
  constructor(socket, opts = {}) {
    super();
    this.socket = socket;
    this.client = !!opts.client;
    this.buffer = Buffer.alloc(0);
    /** Chunks of a frame not all here yet, and how many more bytes it needs: joined once, when they are. */
    this.waiting = [];
    this.waitingLen = 0;
    this.need = 0;
    this.parts = [];
    this.closed = false;
    this.alive = true;
    socket.on('data', (chunk) => this.onData(chunk));
    socket.on('close', () => this.finish());
    socket.on('error', () => this.finish());
    this.pinger = setInterval(() => {
      if (!this.alive) { this.close(1001); return; }
      this.alive = false;
      this.frame(0x9, Buffer.alloc(0));
    }, PING_EVERY);
  }

  onData(chunk) {
    // A long frame (a photo, a chat from another computer) comes in many chunks; joining them all
    // again at each one would copy megabytes a thousand times over.
    this.waiting.push(chunk);
    this.waitingLen += chunk.length;
    if (this.waitingLen < this.need) { return; }
    this.buffer = Buffer.concat([this.buffer, ...this.waiting]);
    this.waiting = [];
    this.waitingLen = 0;
    this.need = 0;
    for (;;) {
      if (this.buffer.length < 2) { return; }
      const b0 = this.buffer[0], b1 = this.buffer[1];
      const fin = (b0 & 0x80) !== 0, opcode = b0 & 0x0f, masked = (b1 & 0x80) !== 0;
      let len = b1 & 0x7f, at = 2;
      if (len === 126) { if (this.buffer.length < 4) { return; } len = this.buffer.readUInt16BE(2); at = 4; }
      else if (len === 127) { if (this.buffer.length < 10) { return; } len = Number(this.buffer.readBigUInt64BE(2)); at = 10; }
      // Browsers (and clients) always mask what they send; a server never does.
      if (masked === this.client || len > MAX_MESSAGE) { this.close(1002); return; }
      const maskLen = masked ? 4 : 0;
      if (this.buffer.length < at + maskLen + len) { this.need = at + maskLen + len - this.buffer.length; return; }
      const payload = Buffer.from(this.buffer.subarray(at + maskLen, at + maskLen + len));
      if (masked) { const mask = this.buffer.subarray(at, at + 4); for (let i = 0; i < payload.length; i++) { payload[i] ^= mask[i & 3]; } }
      this.buffer = this.buffer.subarray(at + maskLen + len);
      this.alive = true;
      if (opcode === 0x8) { this.close(1000); return; }
      if (opcode === 0x9) { this.frame(0xa, payload); continue; }
      if (opcode === 0xa) { continue; }
      if (opcode === 0x1 || opcode === 0x2 || opcode === 0x0) {
        this.parts.push(payload);
        if (this.parts.reduce((n, p) => n + p.length, 0) > MAX_MESSAGE) { this.close(1009); return; }
        if (fin) { const message = Buffer.concat(this.parts).toString('utf8'); this.parts = []; this.emit('message', message); }
      }
    }
  }

  frame(opcode, payload, fin = true) {
    if (this.closed) { return; }
    const len = payload.length;
    const first = (fin ? 0x80 : 0) | opcode;
    const m = this.client ? 0x80 : 0;
    const head = len < 126 ? Buffer.from([first, m | len])
      : len < 65536 ? Buffer.from([first, m | 126, len >> 8, len & 0xff])
        : Buffer.concat([Buffer.from([first, m | 127]), (() => { const b = Buffer.alloc(8); b.writeBigUInt64BE(BigInt(len)); return b; })()]);
    if (!this.client) { this.socket.write(Buffer.concat([head, payload])); return; }
    const mask = crypto.randomBytes(4);
    const body = Buffer.from(payload);
    for (let i = 0; i < body.length; i++) { body[i] ^= mask[i & 3]; }
    this.socket.write(Buffer.concat([head, mask, body]));
  }

  /** A text message; `parts` > 1 sends it in that many fragments (for tests of the other side). */
  send(text, parts = 1) {
    const data = Buffer.from(text, 'utf8');
    if (parts <= 1 || data.length < parts) { this.frame(0x1, data); return; }
    const size = Math.ceil(data.length / parts);
    for (let i = 0, at = 0; at < data.length; i++, at += size) { this.frame(i ? 0x0 : 0x1, data.subarray(at, at + size), at + size >= data.length); }
  }

  close(code = 1000) {
    if (this.closed) { return; }
    const body = Buffer.alloc(2);
    body.writeUInt16BE(code);
    this.frame(0x8, body);
    this.closed = true;
    this.socket.end();
    this.finish();
  }

  finish() {
    clearInterval(this.pinger);
    if (this.done) { return; }
    this.done = true;
    this.closed = true;
    this.emit('close');
  }
}

/**
 * Dials a WebSocket at `url` (http:, https:, ws: or wss:; the path is kept, `/ws` when there is
 * none). Resolves with the connection, rejects when the server does not switch protocols.
 * @param {string} url
 * @param {{timeout?: number}} [opts]
 * @returns {Promise<Connection>}
 */
function connect(url, { timeout = 10000 } = {}) {
  return new Promise((resolve, reject) => {
    let u;
    try { u = new URL(url); } catch { reject(new Error('bad address')); return; }
    const secure = u.protocol === 'https:' || u.protocol === 'wss:';
    if (!['http:', 'https:', 'ws:', 'wss:'].includes(u.protocol)) { reject(new Error('bad address')); return; }
    const key = crypto.randomBytes(16).toString('base64');
    const req = (secure ? https : http).request({
      host: u.hostname.replace(/^\[|\]$/g, ''),
      port: u.port || (secure ? 443 : 80),
      path: (u.pathname && u.pathname !== '/' ? u.pathname : '/ws') + (u.search || ''),
      headers: { Connection: 'Upgrade', Upgrade: 'websocket', 'Sec-WebSocket-Key': key, 'Sec-WebSocket-Version': '13', 'User-Agent': 'Faustian' },
      servername: secure ? u.hostname : undefined,
    });
    const timer = setTimeout(() => { req.destroy(new Error('timed out')); }, timeout);
    req.on('upgrade', (res, socket, head) => {
      clearTimeout(timer);
      const want = crypto.createHash('sha1').update(key + GUID).digest('base64');
      if (res.headers['sec-websocket-accept'] !== want) { socket.destroy(); reject(new Error('not a WebSocket')); return; }
      socket.setNoDelay(true);
      const conn = new Connection(socket, { client: true });
      if (head && head.length) { conn.onData(head); }
      resolve(conn);
    });
    req.on('response', (res) => { clearTimeout(timer); res.resume(); reject(new Error(`refused (${res.statusCode})`)); });
    req.on('error', (err) => { clearTimeout(timer); reject(err); });
    req.end();
  });
}

module.exports = { accept, connect, Connection };
