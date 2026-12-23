// Faustian Link's client: joins the hub's socket (~/.faustian/remote/hub.sock, a named pipe on Windows) as a client and
// calls operations (see ops.js). Used by the MCP server and the CLI; runs on any Node, the
// editor's own included, and needs nothing installed.
//
//   const link = require('./link/client');
//   const c = link.connect({ name: 'faustian-cli' });
//   const chats = await c.call('chats.list');
const net = require('net');
const os = require('os');
const { EventEmitter } = require('events');

const SOCK = require('../platform').hubSocket(os.homedir());

class NotRunning extends Error {
  constructor() { super('Faustian is not running'); this.code = 'NOT_RUNNING'; }
}

class LinkClient extends EventEmitter {
  /**
   * @param {{name: string, version?: string, token?: string, chat?: string, socket?: string, reconnect?: boolean, timeout?: number}} opts
   *   `token`: a chat's token (an agent inside Faustian) or an outside client's; the hub decides
   *   from it who calls and what it may do. `chat`: the chat this process runs in (FAUSTIAN_CHAT,
   *   which Faustian sets for its agents), so a command an agent runs gets no more than the agent.
   *   Without either, a local client is the user's own terminal.
   */
  constructor(opts) {
    super();
    this.opts = { reconnect: true, timeout: 60000, socket: SOCK, ...opts };
    this.conn = null;
    this.ready = null;
    this.pending = new Map();
    this.nextId = 1;
    this.closed = false;
  }

  /** Connects (once; later calls wait for the same connection). Rejects with NotRunning. */
  open() {
    if (this.ready) { return this.ready; }
    this.ready = new Promise((resolve, reject) => {
      const conn = net.connect(this.opts.socket);
      let buffer = '';
      let welcomed = false;
      conn.once('error', () => { this.ready = null; reject(new NotRunning()); });
      conn.on('connect', () => {
        conn.on('error', () => {});
        conn.write(JSON.stringify({ t: 'hello', role: 'client', ...(this.opts.token ? { token: this.opts.token } : {}), ...(this.opts.chat ? { chat: this.opts.chat } : {}), client: { name: this.opts.name, version: this.opts.version || '' } }) + '\n');
      });
      conn.on('data', (chunk) => {
        buffer += chunk.toString('utf8');
        let at;
        while ((at = buffer.indexOf('\n')) >= 0) {
          const line = buffer.slice(0, at);
          buffer = buffer.slice(at + 1);
          let m;
          try { m = JSON.parse(line); } catch { continue; }
          if (m.t === 'welcome' && !welcomed) { welcomed = true; this.conn = conn; this.id = m.client; resolve(this); continue; }
          this.onMessage(m);
        }
      });
      conn.on('close', () => {
        if (!welcomed) { this.ready = null; reject(new NotRunning()); return; }
        // A connection let go already (the hub said why it closes it): a newer one may be open.
        if (this.conn !== conn) { return; }
        this.conn = null;
        this.ready = null;
        for (const [, p] of this.pending) { clearTimeout(p.timer); p.reject(new NotRunning()); }
        this.pending.clear();
        this.emit('disconnect');
        // The hub outlives window reloads; when it does restart, the client follows it.
        if (this.opts.reconnect && !this.closed) { this.retry(500); }
      });
    });
    return this.ready;
  }

  retry(wait) {
    setTimeout(() => {
      if (this.closed || this.conn) { return; }
      this.open().then(() => this.emit('reconnect')).catch(() => this.retry(Math.min(wait * 2, 10000)));
    }, wait).unref();
  }

  onMessage(m) {
    if (m.t === 'result') {
      const p = this.pending.get(m.id);
      if (!p) { return; }
      this.pending.delete(m.id);
      clearTimeout(p.timer);
      if (m.ok) { p.resolve(m.data); } else { const err = new Error(m.error || 'failed'); err.code = m.code || 'REFUSED'; p.reject(err); }
      return;
    }
    if (m.t === 'event') { this.emit('event', m); }
    // The hub closes this connection and says why (an outside client was removed): calls on their
    // way get that reason, and a later call connects again and hears it from the hub.
    if (m.t === 'bye') {
      const conn = this.conn;
      this.conn = null;
      this.ready = null;
      for (const [, p] of this.pending) { clearTimeout(p.timer); p.reject(Object.assign(new Error(m.error || 'closed by Faustian'), { code: m.code || 'REFUSED' })); }
      this.pending.clear();
      if (conn) { conn.end(); this.emit('disconnect'); }
    }
  }

  /** Calls an operation; resolves with its data, rejects with the hub's reason. */
  async call(op, args = {}, { timeout } = {}) {
    await this.open();
    return new Promise((resolve, reject) => {
      const id = this.nextId++;
      const timer = setTimeout(() => { this.pending.delete(id); reject(Object.assign(new Error(`${op}: no answer in time`), { code: 'TIMEOUT' })); }, timeout || this.opts.timeout);
      this.pending.set(id, { resolve, reject, timer });
      this.conn.write(JSON.stringify({ t: 'call', id, op, args }) + '\n');
    });
  }

  close() {
    this.closed = true;
    if (this.conn) { this.conn.end(); }
  }
}

/** A client that connects on its first call. */
function connect(opts) { return new LinkClient(opts); }

module.exports = { connect, LinkClient, NotRunning, SOCK };
