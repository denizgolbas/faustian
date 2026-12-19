// The engine's event stream, open while Faustian runs: it keeps the container list current without
// polling (a container stopped from a terminal shows as exited within a second), and tells the view
// when images, volumes or networks change. It costs nothing while nothing happens. On a reconnect,
// `since` fills the gap and a fresh list resets the state.
const { EventEmitter } = require('events');
const { jsonLines } = require('./api');
const { normalize } = require('./compose');

class Watch extends EventEmitter {
  /** @param {import('./api').EngineApi} api */
  constructor(api) {
    super();
    this.api = api;
    /** @type {Map<string, object>} id → normalize()d container */
    this.containers = new Map();
    this.ready = false;
    this.stopped = false;
    this.req = null;
    this.lastEvent = 0;
    this.backoff = 1000;
    this.pending = new Map();
    /** Restarts and crashes seen per container while watched, for the "keeps restarting" mark. */
    this.crashes = new Map();
    /** Containers destroyed while watched; a late read of one is ignored. */
    this.gone = new Set();
    this.errors = 0;
  }

  async start() {
    this.stopped = false;
    await this.reload();
    this.listen();
  }

  stop() {
    this.stopped = true;
    if (this.res) { this.res.destroy(); }
    clearTimeout(this.retry);
    for (const t of this.pending.values()) { clearTimeout(t); }
    this.pending.clear();
  }

  /** Reads the whole container list again. */
  async reload() {
    const list = await this.api.get('/containers/json', { all: 1 });
    this.containers = new Map((list || []).map((c) => [c.Id, normalize(c)]));
    this.ready = true;
    this.emit('change', { reset: true });
  }

  async listen() {
    if (this.stopped) { return; }
    const query = { filters: { type: ['container', 'image', 'volume', 'network'] } };
    if (this.lastEvent) { query.since = Math.floor(this.lastEvent / 1000); }
    try {
      const res = await this.api.raw('GET', '/events', { query, timeout: 0 });
      if (res.statusCode !== 200) { res.resume(); throw new Error(`HTTP ${res.statusCode}`); }
      this.res = res;
      this.backoff = 1000;
      if (this.errors) { this.errors = 0; this.emit('engine', { up: true }); await this.reload().catch(() => {}); }
      jsonLines(res, (ev) => this.onEvent(ev));
      res.on('end', () => this.again());
      res.on('error', () => this.again());
      res.on('close', () => this.again());
    } catch {
      this.again();
    }
  }

  again() {
    if (this.stopped || this.retry) { return; }
    this.res = null;
    this.errors += 1;
    if (this.errors === 1) { this.emit('engine', { up: false }); }
    this.retry = setTimeout(() => { this.retry = null; this.listen(); }, this.backoff);
    this.backoff = Math.min(this.backoff * 2, 30000);
  }

  onEvent(ev) {
    const time = ev.timeNano ? Math.floor(Number(ev.timeNano) / 1e6) : (Number(ev.time) || 0) * 1000;
    if (time) { this.lastEvent = Math.max(this.lastEvent, time); }
    const type = ev.Type || ev.type;
    const action = String(ev.Action || ev.status || '');
    if (type !== 'container') { this.emit('other', { type, action }); return; }
    const id = (ev.Actor && ev.Actor.ID) || ev.id;
    if (!id) { return; }
    if (action === 'die') {
      const code = Number(ev.Actor && ev.Actor.Attributes && ev.Actor.Attributes.exitCode);
      if (code) { this.crashes.set(id, [...(this.crashes.get(id) || []), Date.now()].slice(-20)); }
    }
    this.emit('event', { id, action, time, attributes: (ev.Actor && ev.Actor.Attributes) || {} });
    // exec_* and top events say nothing about the container's state.
    if (/^(exec_|top|attach|resize|archive-path|extract-to-dir|commit|copy|export)/.test(action)) { return; }
    if (action === 'destroy') {
      // A read of the container still under way must not bring it back once it is gone.
      clearTimeout(this.pending.get(id));
      this.pending.delete(id);
      this.gone.add(id);
      if (this.gone.size > 500) { this.gone.delete(this.gone.values().next().value); }
      this.containers.delete(id);
      this.crashes.delete(id);
      this.emit('change', { id });
      return;
    }
    if (action === 'create') { this.gone.delete(id); }
    this.refreshOne(id);
  }

  /** Reads one container again after its events, once per burst. */
  refreshOne(id) {
    if (this.pending.has(id)) { return; }
    this.pending.set(id, setTimeout(async () => {
      this.pending.delete(id);
      try {
        const list = await this.api.get('/containers/json', { all: 1, filters: { id: [id] } });
        if (this.gone.has(id)) { return; }
        if (list && list[0]) { this.containers.set(id, normalize(list[0])); } else { this.containers.delete(id); }
        this.emit('change', { id });
      } catch { /* the next event or reload fixes it */ }
    }, 60));
  }

  /** The containers, newest state, as a list. */
  list() { return [...this.containers.values()]; }

  /** How many times a container died with an error in the last five minutes. */
  recentCrashes(id) { const now = Date.now(); return (this.crashes.get(id) || []).filter((t) => now - t < 5 * 60000).length; }
}

module.exports = { Watch };
