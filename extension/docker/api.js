// A small Docker Engine API client on Node's own `http`, with no dependency: a Unix socket (Docker
// Desktop, OrbStack, colima, Podman and the rest), TCP with or without TLS (remote contexts), or an
// `ssh ... docker system dial-stdio` child for SSH contexts, as the docker CLI does it. It also has
// the decoders for what the engine streams: multiplexed log frames and JSON event lines.
const http = require('http');
const https = require('https');
const { spawn } = require('child_process');
const { Duplex } = require('stream');

/** The API versions Faustian works with: 1.41 brought one-shot stats; 1.54 is the newest tested. */
const MIN_MINOR = 41;
const MAX_MINOR = 54;

/** "1.47" → 47; anything else → 0. */
const minorOf = (v) => { const m = /^1\.(\d+)$/.exec(String(v || '').trim()); return m ? Number(m[1]) : 0; };

/**
 * The version to speak with an engine: the lower of what it offers and the newest tested.
 * @returns {string|null} null when the engine is older than Faustian supports.
 */
function pickVersion(server) {
  const minor = minorOf(server);
  if (!minor) { return `1.${MAX_MINOR}`; }
  if (minor < MIN_MINOR) { return null; }
  return `1.${Math.min(minor, MAX_MINOR)}`;
}

class ApiError extends Error {
  constructor(status, message) { super(message); this.status = status; }
}

/**
 * A connection to an engine made from an ssh child's stdin and stdout. Only what `http` uses of a
 * socket is there. BatchMode keeps ssh from asking for a password: a key or the agent is needed.
 */
function sshSocket(ep) {
  const args = ['-o', 'BatchMode=yes', '-o', 'ConnectTimeout=10', ...(ep.port ? ['-p', String(ep.port)] : []), '--', ep.target, 'docker', 'system', 'dial-stdio'];
  const child = spawn('ssh', args, { stdio: ['pipe', 'pipe', 'ignore'] });
  const sock = new Duplex({
    read() {},
    write(chunk, enc, done) { if (child.stdin.writable) { child.stdin.write(chunk, done); } else { done(new Error('ssh closed')); } },
    final(done) { child.stdin.end(); done(); },
    destroy(err, done) { try { child.kill(); } catch { /* gone */ } done(err); },
  });
  child.stdout.on('data', (d) => sock.push(d));
  child.stdout.on('end', () => sock.push(null));
  child.on('error', (err) => sock.destroy(err));
  child.on('exit', () => sock.push(null));
  for (const name of ['setTimeout', 'setNoDelay', 'setKeepAlive', 'ref', 'unref']) { sock[name] = () => sock; }
  return sock;
}

class SshAgent extends http.Agent {
  constructor(ep) { super({ keepAlive: true, maxSockets: 2 }); this.ep = ep; }
  createConnection(options, done) { const s = sshSocket(this.ep); if (done) { process.nextTick(() => done(null, s)); } return s; }
}

/** `?a=1&filters={...}` from an object; objects become JSON, empty values are left out. */
function queryString(query) {
  if (!query) { return ''; }
  const pairs = Object.entries(query).filter(([, v]) => v !== undefined && v !== null && v !== '').map(([k, v]) => [k, typeof v === 'object' ? JSON.stringify(v) : String(v)]);
  return pairs.length ? '?' + new URLSearchParams(pairs).toString() : '';
}

class EngineApi {
  /**
   * @param {{kind: 'unix'|'tcp'|'ssh', path?: string, host?: string, port?: number, tls?: {ca?: Buffer, cert?: Buffer, key?: Buffer, verify?: boolean}, target?: string}} endpoint
   */
  constructor(endpoint) {
    this.endpoint = endpoint;
    /** The API version agreed on by ping(); requests before it go unversioned. */
    this.version = null;
    this.agent = endpoint.kind === 'ssh' ? new SshAgent(endpoint) : endpoint.kind === 'unix' ? new http.Agent({ keepAlive: true, maxSockets: 12 }) : null;
    /** Requests made, for tests and for the "no stats while nothing is shown" check. */
    this.requests = 0;
    this.onRequest = null;
  }

  /** Sends a request; resolves with the response once its head arrives (the body is the caller's). */
  raw(method, p, { query, body, timeout = 15000, versioned = true } = {}) {
    const ep = this.endpoint;
    const opts = {
      method,
      path: (versioned && this.version ? `/v${this.version}` : '') + p + queryString(query),
      headers: { Host: 'docker', 'User-Agent': 'Faustian' },
      agent: this.agent || undefined,
    };
    let mod = http;
    if (ep.kind === 'unix') { opts.socketPath = ep.path; }
    else if (ep.kind === 'tcp') {
      opts.host = ep.host; opts.port = ep.port;
      if (ep.tls) { mod = https; Object.assign(opts, { ca: ep.tls.ca, cert: ep.tls.cert, key: ep.tls.key, rejectUnauthorized: ep.tls.verify !== false }); }
    }
    const data = body === undefined ? null : Buffer.from(JSON.stringify(body));
    if (data) { opts.headers['Content-Type'] = 'application/json'; opts.headers['Content-Length'] = data.length; }
    this.requests += 1;
    if (this.onRequest) { this.onRequest(method, p); }
    return new Promise((resolve, reject) => {
      const req = mod.request(opts, (res) => { req.setTimeout(0); resolve(res); });
      req.on('error', reject);
      if (timeout) { req.setTimeout(timeout, () => req.destroy(new Error(`the engine did not answer in ${Math.round(timeout / 1000)} s`))); }
      req.end(data || undefined);
    });
  }

  /** The whole body of a response, as text; at most `limit` bytes. */
  static read(res, limit = 64 * 1024 * 1024) {
    return new Promise((resolve, reject) => {
      const parts = [];
      let size = 0;
      res.on('data', (d) => { size += d.length; if (size > limit) { res.destroy(new Error('answer too large')); return; } parts.push(d); });
      res.on('end', () => resolve(Buffer.concat(parts).toString('utf8')));
      res.on('error', reject);
    });
  }

  /** A request whose answer is JSON (or nothing); errors carry the engine's message. */
  async json(method, p, options = {}) {
    const res = await this.raw(method, p, options);
    const text = await EngineApi.read(res);
    if (res.statusCode >= 400) {
      let message = text.trim();
      try { message = JSON.parse(text).message || message; } catch { /* plain text */ }
      throw new ApiError(res.statusCode, message || `HTTP ${res.statusCode}`);
    }
    if (!text.trim()) { return null; }
    try { return JSON.parse(text); } catch { return text; }
  }

  get(p, query, options) { return this.json('GET', p, { ...options, query }); }
  post(p, query, body, options) { return this.json('POST', p, { ...options, query, body }); }
  del(p, query, options) { return this.json('DELETE', p, { ...options, query }); }

  /**
   * `GET /_ping`: whether the engine answers, and the version to speak with it, which is kept.
   * @returns {Promise<{ok: boolean, version?: string, server?: string, error?: string}>}
   */
  async ping(timeout = 3000) {
    try {
      const res = await this.raw('GET', '/_ping', { timeout, versioned: false });
      const server = res.headers['api-version'] || '';
      await EngineApi.read(res, 4096);
      if (res.statusCode !== 200) { return { ok: false, error: `HTTP ${res.statusCode}` }; }
      const version = pickVersion(server);
      if (!version) { return { ok: false, server, error: `API ${server} is older than 1.${MIN_MINOR}` }; }
      this.version = version;
      return { ok: true, version, server };
    } catch (err) {
      return { ok: false, error: err.code === 'ENOENT' || err.code === 'ECONNREFUSED' ? 'not running' : err.message };
    }
  }

  /** Lets go of kept-alive connections. */
  close() { if (this.agent) { this.agent.destroy(); } }
}

/**
 * Splits Docker's multiplexed stream (no TTY): each frame is an 8-byte header (stream: 1 stdout,
 * 2 stderr; then the length, big-endian, in bytes 4-7) and its payload. Frames may be split across
 * chunks and a chunk may hold many; what is left over waits for the next chunk.
 */
class Demuxer {
  constructor(onFrame) { this.onFrame = onFrame; this.pending = Buffer.alloc(0); }
  push(chunk) {
    let buf = this.pending.length ? Buffer.concat([this.pending, chunk]) : chunk;
    while (buf.length >= 8) {
      const size = buf.readUInt32BE(4);
      if (buf.length < 8 + size) { break; }
      this.onFrame(buf[0] === 2 ? 'err' : 'out', buf.subarray(8, 8 + size));
      buf = buf.subarray(8 + size);
    }
    this.pending = Buffer.from(buf);
  }
}

/** Joins chunks of text into whole lines, per stream; a line cut across chunks waits for its end. */
class LineSplitter {
  constructor(onLine) { this.onLine = onLine; this.rest = { out: '', err: '' }; this.decoders = {}; }
  push(stream, chunk) {
    // A decoder per stream keeps a character split across chunks whole.
    if (!this.decoders[stream]) { this.decoders[stream] = new (require('string_decoder').StringDecoder)('utf8'); }
    const text = this.rest[stream] + this.decoders[stream].write(chunk);
    const lines = text.split('\n');
    this.rest[stream] = lines.pop();
    for (const line of lines) { this.onLine(stream, line.endsWith('\r') ? line.slice(0, -1) : line); }
  }
  flush() { for (const s of Object.keys(this.rest)) { if (this.rest[s]) { this.onLine(s, this.rest[s]); this.rest[s] = ''; } } }
}

/** True when a response streams multiplexed frames (API 1.42+ says so in its content type). */
const isMultiplexed = (res, tty) => {
  const type = String(res.headers['content-type'] || '');
  if (type.includes('multiplexed-stream')) { return true; }
  if (type.includes('raw-stream')) { return false; }
  return !tty;
};

/** Calls `onObject` for each JSON object of a newline-separated stream (events, pulls, stats). */
function jsonLines(res, onObject) {
  let rest = '';
  res.setEncoding('utf8');
  res.on('data', (d) => {
    rest += d;
    let at;
    while ((at = rest.indexOf('\n')) >= 0) {
      const line = rest.slice(0, at).trim();
      rest = rest.slice(at + 1);
      if (!line) { continue; }
      try { onObject(JSON.parse(line)); } catch { /* a broken line is skipped */ }
    }
  });
}

/**
 * A log line from a stream with `timestamps=1`: "2026-12-19T16:45:41.123456789Z text".
 * @returns {{ts: string, t: number, text: string}}
 */
function splitTimestamp(line) {
  const m = /^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.(\d+))?(?:Z|[+-]\d\d:\d\d)) ?/.exec(line);
  if (!m) { return { ts: '', t: 0, text: line }; }
  // Fractions are padded to nine digits so that timestamps sort as text, whoever wrote them.
  const ts = m[1].replace(/(\d\d:\d\d:\d\d)(?:\.(\d+))?/, (all, hms, frac) => `${hms}.${(frac || '').padEnd(9, '0').slice(0, 9)}`);
  return { ts, t: Date.parse(m[1]) || 0, text: line.slice(m[0].length) };
}

module.exports = { EngineApi, ApiError, Demuxer, LineSplitter, isMultiplexed, jsonLines, splitTimestamp, pickVersion, queryString, MIN_MINOR, MAX_MINOR };
