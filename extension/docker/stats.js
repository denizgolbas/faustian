// CPU and memory of containers, cheaply: a one-shot `stats` request every 3 seconds, only for the
// containers someone is looking at (an open project in the view, the resources view), at most 8 at
// once, and nothing at all while nobody looks. One-shot answers carry no previous sample, so CPU is
// worked out from two of Faustian's own samples.

const EVERY_MS = 3000;
const AT_ONCE = 8;

/**
 * CPU use between two samples, in percent of one core (200 = two cores busy), as `docker stats`
 * shows it.
 */
function cpuPercent(prev, cur) {
  if (!prev || !cur || !prev.cpu_stats || !cur.cpu_stats) { return null; }
  const used = Number(cur.cpu_stats.cpu_usage && cur.cpu_stats.cpu_usage.total_usage) - Number(prev.cpu_stats.cpu_usage && prev.cpu_stats.cpu_usage.total_usage);
  const system = Number(cur.cpu_stats.system_cpu_usage) - Number(prev.cpu_stats.system_cpu_usage);
  const cpus = Number(cur.cpu_stats.online_cpus) || ((cur.cpu_stats.cpu_usage && cur.cpu_stats.cpu_usage.percpu_usage) || []).length || 1;
  if (!(system > 0) || !(used >= 0)) { return 0; }
  return (used / system) * cpus * 100;
}

/**
 * Memory a container uses, without the page cache it could give back, as `docker stats` shows it:
 * cgroup v2 subtracts `inactive_file`, cgroup v1 `total_inactive_file` (or `cache` on old engines).
 * @returns {{used: number, limit: number}|null}
 */
function memoryOf(sample) {
  const m = sample && sample.memory_stats;
  if (!m || m.usage === undefined) { return null; }
  const st = m.stats || {};
  let cache = 0;
  if (st.total_inactive_file !== undefined) { cache = Number(st.total_inactive_file); }
  else if (st.inactive_file !== undefined) { cache = Number(st.inactive_file); }
  else if (st.cache !== undefined) { cache = Number(st.cache); }
  const usage = Number(m.usage) || 0;
  return { used: Math.max(0, cache < usage ? usage - cache : usage), limit: Number(m.limit) || 0 };
}

class StatsSampler {
  /**
   * @param {import('./api').EngineApi} api
   * @param {() => string[]} wanted Ids of the running containers someone is looking at now.
   * @param {() => void} onSample Called after each round that changed something.
   */
  constructor(api, wanted, onSample, { every = EVERY_MS, atOnce = AT_ONCE } = {}) {
    this.api = api;
    this.wanted = wanted;
    this.onSample = onSample;
    this.every = every;
    this.atOnce = atOnce;
    /** id → { cpu, mem, limit, at } */
    this.results = new Map();
    this.prev = new Map();
    this.timer = null;
    this.busy = false;
  }

  start() { if (!this.timer) { this.timer = setInterval(() => this.round(), this.every); this.round(); } }
  stop() { clearInterval(this.timer); this.timer = null; }

  /** Asks for a round now (a project was opened), unless one is under way. */
  poke() { if (this.timer) { this.round(); } }

  async round() {
    if (this.busy) { return; }
    const ids = [...new Set(this.wanted())];
    // Samples of containers no longer looked at are dropped, so a later look starts fresh.
    for (const id of this.prev.keys()) { if (!ids.includes(id)) { this.prev.delete(id); this.results.delete(id); } }
    if (!ids.length) { return; }
    this.busy = true;
    try {
      const queue = [...ids];
      const work = async () => {
        while (queue.length) {
          const id = queue.shift();
          try {
            const s = await this.api.get(`/containers/${encodeURIComponent(id)}/stats`, { stream: 'false', 'one-shot': 'true' }, { timeout: 5000 });
            const prev = this.prev.get(id);
            this.prev.set(id, s);
            const mem = memoryOf(s);
            const cpu = cpuPercent(prev, s);
            const old = this.results.get(id);
            this.results.set(id, { cpu: cpu === null ? (old ? old.cpu : null) : cpu, mem: mem ? mem.used : null, limit: mem ? mem.limit : 0, at: Date.now() });
          } catch { /* stopped between the list and the request */ }
        }
      };
      await Promise.all(Array.from({ length: Math.min(this.atOnce, ids.length) }, work));
      this.onSample();
    } finally {
      this.busy = false;
    }
  }

  get(id) { return this.results.get(id) || null; }
}

module.exports = { StatsSampler, cpuPercent, memoryOf };
