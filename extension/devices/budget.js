// Resource care: how much memory each running device uses (measured, not guessed), whether one more
// boot fits in the budget, and which devices Faustian booted have sat idle long enough to shut down.
// Devices the user booted elsewhere are never shut down here.
const os = require('os');
const { run } = require('./exec');

/**
 * Memory per simulator, in bytes, from one `ps` listing: each simulator's `launchd_sim` (its
 * device folder, with the UDID, is in its arguments) and every process below it.
 * @param {string} psText Output of `ps -axo pid=,ppid=,rss=,command=`.
 * @returns {Map<string, number>} UDID → bytes.
 */
function simMemory(psText) {
  const procs = [];
  const children = new Map();
  for (const line of String(psText).split('\n')) {
    const m = /^\s*(\d+)\s+(\d+)\s+(\d+)\s+(.*)$/.exec(line);
    if (!m) { continue; }
    const p = { pid: Number(m[1]), ppid: Number(m[2]), rss: Number(m[3]) * 1024, command: m[4] };
    procs.push(p);
    if (!children.has(p.ppid)) { children.set(p.ppid, []); }
    children.get(p.ppid).push(p);
  }
  const out = new Map();
  for (const p of procs) {
    const m = /launchd_sim\b.*?Devices\/([0-9A-F-]{36})\//i.exec(p.command);
    if (!m) { continue; }
    let total = 0;
    const stack = [p];
    const seen = new Set();
    while (stack.length) {
      const q = stack.pop();
      if (seen.has(q.pid)) { continue; }
      seen.add(q.pid);
      total += q.rss;
      stack.push(...(children.get(q.pid) || []));
    }
    out.set(m[1].toUpperCase(), (out.get(m[1].toUpperCase()) || 0) + total);
  }
  return out;
}

/** Memory of Android emulators by AVD name, from the same listing (`qemu-system-*` processes). */
function emulatorMemory(psText) {
  const out = new Map();
  for (const line of String(psText).split('\n')) {
    const m = /^\s*\d+\s+\d+\s+(\d+)\s+(\S*qemu-system-\S+.*)$/.exec(line);
    if (!m) { continue; }
    const avd = (/-avd\s+(\S+)/.exec(m[2]) || /@(\S+)/.exec(m[2]) || [])[1];
    if (avd) { out.set(avd, (out.get(avd) || 0) + Number(m[1]) * 1024); }
  }
  return out;
}

/** Measures memory now: `{sims, emulators}`, each a Map of bytes. */
async function measure() {
  if (process.platform === 'win32') { return { sims: new Map(), emulators: new Map() }; }
  const text = await run('ps', ['-axo', 'pid=,ppid=,rss=,command='], { timeout: 8000 });
  return { sims: simMemory(text), emulators: emulatorMemory(text) };
}

/** macOS memory pressure: 'normal', 'warn' or 'critical'. */
async function pressure() {
  if (process.platform !== 'darwin') { return 'normal'; }
  try {
    const level = Number((await run('sysctl', ['-n', 'kern.memorystatus_vm_pressure_level'], { timeout: 4000 })).trim());
    return level >= 4 ? 'critical' : level >= 2 ? 'warn' : 'normal';
  } catch { return 'normal'; }
}

/** The budget in bytes: the setting, or a quarter of the computer's memory. */
function budgetBytes(gb) { return gb > 0 ? gb * 1024 ** 3 : Math.round(os.totalmem() / 4); }

/** What one more device is expected to take, before it has been measured. */
const EXPECTED = { ios: 1.5 * 1024 ** 3, android: 3 * 1024 ** 3 };

/**
 * Whether one more device may boot.
 * @param {{running: {id: string, name: string, bytes: number}[], platform: string, budget: number, maxBooted: number, pressure: string}} o
 * @returns {{ok: boolean, reason?: 'pressure'|'max-booted'|'over-budget', used: number, budget: number}}
 */
function canBoot(o) {
  const used = o.running.reduce((n, d) => n + (d.bytes || 0), 0);
  const base = { used, budget: o.budget };
  if (o.pressure === 'critical') { return { ok: false, reason: 'pressure', ...base }; }
  if (o.maxBooted > 0 && o.running.length >= o.maxBooted) { return { ok: false, reason: 'max-booted', ...base }; }
  if (used + (EXPECTED[o.platform] || EXPECTED.ios) > o.budget) { return { ok: false, reason: 'over-budget', ...base }; }
  return { ok: true, ...base };
}

/**
 * The devices to shut down for being idle: booted by Faustian, still running, and for
 * `idleMinutes` without a viewer, a run, a recording or any use.
 * @param {{id: string, running: boolean, bootedByUs: boolean, busy: boolean, lastUsed: number}[]} devices
 */
function idle(devices, now, idleMinutes) {
  if (!(idleMinutes > 0)) { return []; }
  return devices.filter((d) => d.running && d.bootedByUs && !d.busy && now - (d.lastUsed || 0) >= idleMinutes * 60000).map((d) => d.id);
}

module.exports = { simMemory, emulatorMemory, measure, pressure, budgetBytes, canBoot, idle, EXPECTED };
