// A small WebSocket server (RFC 6455) for the hub: text messages, ping and pong, close.
// Enough for the phone page; no extensions, no compression.
const crypto = require('crypto');
const { EventEmitter } = require('events');

const GUID = '258EAFA5-E914-47DA-95CA-C5AB0DC85B11';
const MAX_MESSAGE = 32 * 1024 * 1024;
const PING_EVERY = 25000;

/**
 * Takes over an HTTP upgrade request. Returns the connection, or null after refusing it.
 * The connection emits 'message' (text) and 'close'.
 */
function accept(req, socket) {
  const key = req.headers['sec-websocket-key'];
  if (String(req.headers.upgrade || '').toLowerCase() !== 'websocket' || !key) {
    socket.end('HTTP/1.1 400 Bad Request\r\n\r\n');
    return null;
  }
  const acceptKey = crypto.createHash('sha1').update(key + GUID).digest('base64');
  socket.write(['HTTP/1.1 101 Switching Protocols', 'Upgrade: websocket', 'Connection: Upgrade', `Sec-WebSocket-Accept: ${acceptKey}`, '', ''].join('\r\n'));
  socket.setNoDelay(true);
  return new Connection(socket);
}

class Connection extends EventEmitter {
  constructor(socket) {
    super();
    this.socket = socket;
    this.buffer = Buffer.alloc(0);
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
    this.buffer = Buffer.concat([this.buffer, chunk]);
    for (;;) {
      if (this.buffer.length < 2) { return; }
      const b0 = this.buffer[0], b1 = this.buffer[1];
      const fin = (b0 & 0x80) !== 0, opcode = b0 & 0x0f, masked = (b1 & 0x80) !== 0;
      let len = b1 & 0x7f, at = 2;
      if (len === 126) { if (this.buffer.length < 4) { return; } len = this.buffer.readUInt16BE(2); at = 4; }
      else if (len === 127) { if (this.buffer.length < 10) { return; } len = Number(this.buffer.readBigUInt64BE(2)); at = 10; }
      // Browsers always mask what they send; anything else is not a browser.
      if (!masked || len > MAX_MESSAGE) { this.close(1002); return; }
      if (this.buffer.length < at + 4 + len) { return; }
      const mask = this.buffer.subarray(at, at + 4);
      const payload = Buffer.from(this.buffer.subarray(at + 4, at + 4 + len));
      for (let i = 0; i < payload.length; i++) { payload[i] ^= mask[i & 3]; }
      this.buffer = this.buffer.subarray(at + 4 + len);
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

  frame(opcode, payload) {
    if (this.closed) { return; }
    const len = payload.length;
    const head = len < 126 ? Buffer.from([0x80 | opcode, len])
      : len < 65536 ? Buffer.from([0x80 | opcode, 126, len >> 8, len & 0xff])
        : Buffer.concat([Buffer.from([0x80 | opcode, 127]), (() => { const b = Buffer.alloc(8); b.writeBigUInt64BE(BigInt(len)); return b; })()]);
    this.socket.write(Buffer.concat([head, payload]));
  }

  send(text) { this.frame(0x1, Buffer.from(text, 'utf8')); }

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

module.exports = { accept };
