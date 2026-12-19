// Container logs, shared: one stream per container however many viewers follow it (the preview, a
// phone, an agent), a ring buffer per container (the last 5,000 lines or 2 MB) so opening and
// searching need no new request, batches to viewers every 100 ms rather than per line, and the
// stream closed 30 seconds after the last viewer leaves. A compose project's logs are its services'
// streams merged by time, each line marked with its service.
const { Demuxer, LineSplitter, isMultiplexed, splitTimestamp } = require('./api');

const MAX_LINES = 5000;
const MAX_BYTES = 2 * 1024 * 1024;
const LINE_CHARS = 8000;
const BATCH_MS = 100;
const LINGER_MS = 30000;

/** The last lines of a stream, within a count and a size. */
class Ring {
  constructor(maxLines = MAX_LINES, maxBytes = MAX_BYTES) {
    this.maxLines = maxLines;
    this.maxBytes = maxBytes;
    this.lines = [];
    this.bytes = 0;
    this.seq = 0;
  }
  push(line) {
    line.seq = ++this.seq;
    this.lines.push(line);
    this.bytes += line.text.length + 40;
    while (this.lines.length > this.maxLines || (this.bytes > this.maxBytes && this.lines.length > 1)) {
      this.bytes -= this.lines.shift().text.length + 40;
    }
    return line;
  }
  /** Lines after a given sequence number. */
  after(seq) {
    if (!this.lines.length || this.lines[this.lines.length - 1].seq <= seq) { return []; }
    let i = this.lines.length - 1;
    while (i > 0 && this.lines[i - 1].seq > seq) { i--; }
    return this.lines.slice(i);
  }
  clear() { this.lines = []; this.bytes = 0; }
}

/** Merges per-service line lists, each in time order, into one list in time order. */
function mergeByTime(lists) {
  const out = [];
  const at = lists.map(() => 0);
  for (;;) {
    let best = -1;
    for (let i = 0; i < lists.length; i++) {
      if (at[i] >= lists[i].length) { continue; }
      if (best < 0 || lists[i][at[i]].t < lists[best][at[best]].t || (lists[i][at[i]].t === lists[best][at[best]].t && lists[i][at[i]].ts < lists[best][at[best]].ts)) { best = i; }
    }
    if (best < 0) { return out; }
    out.push(lists[best][at[best]++]);
  }
}

/** One container's log stream with its buffer and viewers. */
class ContainerLog {
  constructor(api, id, label, { tail = 1000, log = () => {} } = {}) {
    this.api = api;
    this.id = id;
    this.label = label;
    this.tail = tail;
    this.log = log;
    this.ring = new Ring();
    this.viewers = new Set();
    this.res = null;
    this.lastTs = '';
    this.closed = false;
    this.linger = null;
    this.state = 'idle';
  }

  async open() {
    if (this.res || this.closed) { return; }
    this.state = 'opening';
    const query = { follow: 1, stdout: 1, stderr: 1, timestamps: 1 };
    // After a stop or a reconnect, only what came after the last line kept.
    if (this.lastTs) { query.since = (Date.parse(this.lastTs) / 1000).toFixed(9); } else { query.tail = this.tail; }
    let tty = false;
    try { const info = await this.api.get(`/containers/${encodeURIComponent(this.id)}/json`); tty = !!(info && info.Config && info.Config.Tty); } catch { /* treated as no TTY */ }
    let res;
    try {
      res = await this.api.raw('GET', `/containers/${encodeURIComponent(this.id)}/logs`, { query, timeout: 0 });
    } catch (err) { this.state = 'failed'; this.log('docker logs failed', { id: this.id.slice(0, 12), error: err.message }); return; }
    if (this.closed) { res.destroy(); return; }
    if (res.statusCode !== 200) { res.resume(); this.state = 'failed'; return; }
    this.res = res;
    this.state = 'open';
    const splitter = new LineSplitter((stream, raw) => this.add(stream, raw));
    if (isMultiplexed(res, tty)) {
      const demux = new Demuxer((stream, payload) => splitter.push(stream, payload));
      res.on('data', (d) => demux.push(d));
    } else {
      res.on('data', (d) => splitter.push('out', d));
    }
    const ended = () => { splitter.flush(); this.res = null; if (this.state === 'open') { this.state = 'ended'; } this.flushSoon(); };
    res.on('end', ended);
    res.on('error', ended);
  }

  add(stream, raw) {
    const { ts, t, text } = splitTimestamp(raw);
    // The `since` of a reopened stream repeats the last line kept; it is skipped.
    if (ts && this.lastTs && ts <= this.lastTs) { return; }
    if (ts) { this.lastTs = ts; }
    this.ring.push({ ts, t, s: stream, src: this.label, text: text.length > LINE_CHARS ? text.slice(0, LINE_CHARS) + '…' : text });
    this.flushSoon();
  }

  flushSoon() {
    if (this.batchTimer) { return; }
    this.batchTimer = setTimeout(() => {
      this.batchTimer = null;
      for (const v of this.viewers) { v.pump(); }
    }, BATCH_MS);
  }

  /** The container started again: the stream picks up where it stopped. */
  resume() { if (!this.res && this.viewers.size && !this.closed) { this.open(); } }

  watch(viewer) {
    clearTimeout(this.linger);
    this.viewers.add(viewer);
    this.open();
  }

  unwatch(viewer, onIdle) {
    this.viewers.delete(viewer);
    if (this.viewers.size) { return; }
    clearTimeout(this.linger);
    this.linger = setTimeout(() => { if (!this.viewers.size) { this.close(); onIdle(); } }, LINGER_MS);
  }

  close() {
    this.closed = true;
    clearTimeout(this.linger);
    clearTimeout(this.batchTimer);
    if (this.res) { this.res.destroy(); this.res = null; }
  }
}

/**
 * Every log stream of an engine. A viewer follows one container or several (a project) and gets
 * batches of new lines through `onLines`; `snapshot()` gives what the buffers hold.
 */
class LogHub {
  constructor(api, { log = () => {}, tail = 1000 } = {}) {
    this.api = api;
    this.log = log;
    this.tail = tail;
    /** @type {Map<string, ContainerLog>} */
    this.streams = new Map();
  }

  stream(id, label) {
    let s = this.streams.get(id);
    if (!s || s.closed) {
      s = new ContainerLog(this.api, id, label, { tail: this.tail, log: this.log });
      this.streams.set(id, s);
    }
    return s;
  }

  /**
   * Follows the logs of one or more containers.
   * @param {{id: string, label: string}[]} targets
   * @param {(lines: object[]) => void} onLines Called with each batch of new lines, in time order.
   * @returns {{snapshot: () => object[], close: () => void, streams: ContainerLog[]}}
   */
  follow(targets, onLines) {
    const streams = targets.map((t) => this.stream(t.id, t.label));
    const seen = new Map(streams.map((s) => [s, s.ring.seq]));
    const viewer = {
      pump: () => {
        const fresh = streams.map((s) => { const lines = s.ring.after(seen.get(s)); if (lines.length) { seen.set(s, lines[lines.length - 1].seq); } return lines; }).filter((l) => l.length);
        if (fresh.length) { onLines(fresh.length === 1 ? fresh[0] : mergeByTime(fresh)); }
      },
    };
    for (const s of streams) { s.watch(viewer); }
    return {
      streams,
      snapshot: () => {
        for (const s of streams) { seen.set(s, s.ring.seq); }
        return streams.length === 1 ? [...streams[0].ring.lines] : mergeByTime(streams.map((s) => s.ring.lines));
      },
      close: () => { for (const s of streams) { s.unwatch(viewer, () => { if (this.streams.get(s.id) === s) { this.streams.delete(s.id); } }); } },
    };
  }

  /** A container started: its stream, if followed, continues. */
  started(id) { const s = this.streams.get(id); if (s) { s.resume(); } }

  /**
   * Lines of a container without following: the buffer when it is followed, else one request.
   * @returns {Promise<object[]>}
   */
  async read(id, label, { tail = 200, since, until } = {}) {
    const s = this.streams.get(id);
    if (s && !since && !until && s.state === 'open' && (s.ring.lines.length >= tail || s.ring.lines.length < s.tail)) { return s.ring.lines.slice(-tail); }
    let tty = false;
    try { const info = await this.api.get(`/containers/${encodeURIComponent(id)}/json`); tty = !!(info && info.Config && info.Config.Tty); } catch { /* no TTY */ }
    const res = await this.api.raw('GET', `/containers/${encodeURIComponent(id)}/logs`, { query: { stdout: 1, stderr: 1, timestamps: 1, tail: since ? undefined : tail, since, until } });
    if (res.statusCode !== 200) { res.resume(); throw new Error(`HTTP ${res.statusCode}`); }
    return new Promise((resolve, reject) => {
      const lines = [];
      const splitter = new LineSplitter((stream, raw) => { const { ts, t, text } = splitTimestamp(raw); lines.push({ ts, t, s: stream, src: label, text: text.length > LINE_CHARS ? text.slice(0, LINE_CHARS) + '…' : text }); });
      if (isMultiplexed(res, tty)) { const demux = new Demuxer((st, p) => splitter.push(st, p)); res.on('data', (d) => demux.push(d)); }
      else { res.on('data', (d) => splitter.push('out', d)); }
      res.on('end', () => { splitter.flush(); resolve(lines.slice(-(since || until ? MAX_LINES : tail))); });
      res.on('error', reject);
    });
  }

  closeAll() { for (const s of this.streams.values()) { s.close(); } this.streams.clear(); }
}

/**
 * Lines that match a search: plain text (case ignored) or a regular expression written /like this/.
 * @returns {(text: string) => boolean}
 */
function matcher(query) {
  const q = String(query || '');
  if (!q) { return () => true; }
  const re = /^\/(.+)\/([gimsuy]*)$/.exec(q);
  if (re) {
    try { const rx = new RegExp(re[1], re[2].replace('g', '')); return (t) => rx.test(t); } catch { /* falls back to text */ }
  }
  const low = q.toLowerCase();
  return (t) => t.toLowerCase().includes(low);
}

module.exports = { LogHub, Ring, mergeByTime, matcher, MAX_LINES, MAX_BYTES };
