// The computer's memory, cheaply. On macOS: used memory as Activity Monitor counts it (app memory,
// wired and compressed, from `vm_stat`'s pages), cached files, swap (`vm.swapusage`) and memory
// pressure (`kern.memorystatus_vm_pressure_level`: 1 normal, 2 warning, 4 critical). On Linux:
// `/proc/meminfo` and the pressure stall figures of `/proc/pressure/memory`, read as files.
const fs = require('fs');
const os = require('os');
const { execFile } = require('child_process');
const { EventEmitter } = require('events');

const run = (cmd, args, timeout = 4000) => new Promise((resolve, reject) => {
  execFile(cmd, args, { timeout, maxBuffer: 1024 * 1024 }, (err, out) => (err ? reject(err) : resolve(String(out))));
});

/** `vm_stat` output → page counts by name, and the page size. */
function parseVmStat(text) {
  const size = /page size of (\d+) bytes/.exec(text);
  const pages = {};
  for (const line of String(text).split('\n')) {
    const m = /^"?([^:"]+)"?:\s+(\d+)\.?\s*$/.exec(line.trim());
    if (m) { pages[m[1].trim().toLowerCase()] = Number(m[2]); }
  }
  const get = (name) => pages[name] || 0;
  return {
    pageSize: size ? Number(size[1]) : 4096,
    free: get('pages free'),
    active: get('pages active'),
    inactive: get('pages inactive'),
    speculative: get('pages speculative'),
    wired: get('pages wired down'),
    purgeable: get('pages purgeable'),
    fileBacked: get('file-backed pages'),
    anonymous: get('anonymous pages'),
    compressor: get('pages occupied by compressor'),
  };
}

/** "total = 11264.00M  used = 9934.00M  free = 1330.00M  (encrypted)" → bytes. */
function parseSwap(text) {
  const unit = { K: 1024, M: 1024 ** 2, G: 1024 ** 3, T: 1024 ** 4 };
  const val = (name) => { const m = new RegExp(`${name} = ([\\d.]+)([KMGT])`).exec(text); return m ? Math.round(Number(m[1]) * unit[m[2]]) : 0; };
  return { total: val('total'), used: val('used') };
}

const PRESSURE = { 1: 'normal', 2: 'warning', 4: 'critical' };

/**
 * The figures on macOS from `vm_stat`, `hw.memsize`, `vm.swapusage` and the pressure level.
 * Used = app memory (anonymous pages less purgeable ones) + wired + compressed, as Activity Monitor.
 */
function macFigures({ vm, total, swap, level }) {
  const p = vm.pageSize;
  const app = Math.max(0, vm.anonymous - vm.purgeable) * p;
  const wired = vm.wired * p;
  const compressed = vm.compressor * p;
  const used = Math.min(total, app + wired + compressed);
  const cached = (vm.fileBacked + vm.purgeable) * p;
  return { total, used, app, wired, compressed, cached, free: Math.max(0, total - used - cached), swapUsed: swap.used, swapTotal: swap.total, pressure: PRESSURE[level] || 'normal', level: Number(level) || 1 };
}

/** `/proc/meminfo` → bytes by name. */
function parseMeminfo(text) {
  const out = {};
  for (const line of String(text).split('\n')) {
    const m = /^(\w+(?:\(\w+\))?):\s+(\d+)(?:\s+kB)?/.exec(line);
    if (m) { out[m[1]] = Number(m[2]) * (line.includes('kB') ? 1024 : 1); }
  }
  return out;
}

/** `/proc/pressure/memory` → the 10-second averages of `some` and `full`, in percent. */
function parsePsi(text) {
  const avg = (kind) => { const m = new RegExp(`^${kind} avg10=([\\d.]+)`, 'm').exec(String(text || '')); return m ? Number(m[1]) : 0; };
  return { some: avg('some'), full: avg('full') };
}

/** Pressure from PSI: tasks stalled on memory for a tenth of the time is a warning; fully stalled ones are critical. */
function psiPressure(psi) {
  if (psi.full >= 10 || psi.some >= 40) { return 'critical'; }
  if (psi.some >= 10) { return 'warning'; }
  return 'normal';
}

function linuxFigures({ meminfo, psi }) {
  const total = meminfo.MemTotal || os.totalmem();
  const available = meminfo.MemAvailable !== undefined ? meminfo.MemAvailable : (meminfo.MemFree || 0) + (meminfo.Cached || 0);
  const used = Math.max(0, total - available);
  const cached = (meminfo.Cached || 0) + (meminfo.Buffers || 0);
  return { total, used, app: used, wired: 0, compressed: 0, cached, free: meminfo.MemFree || 0, swapUsed: Math.max(0, (meminfo.SwapTotal || 0) - (meminfo.SwapFree || 0)), swapTotal: meminfo.SwapTotal || 0, pressure: psi ? psiPressure(psi) : 'normal', psi };
}

/** One sample of the computer's memory. */
async function sample() {
  if (process.platform === 'darwin') {
    const [sys, vmText] = await Promise.all([run('/usr/sbin/sysctl', ['-n', 'hw.memsize', 'vm.swapusage', 'kern.memorystatus_vm_pressure_level']), run('/usr/bin/vm_stat', [])]);
    const [memsize, swapLine, level] = sys.trim().split('\n');
    return { at: Date.now(), ...macFigures({ vm: parseVmStat(vmText), total: Number(memsize) || os.totalmem(), swap: parseSwap(swapLine || ''), level: Number(level) }) };
  }
  if (process.platform === 'linux') {
    const meminfo = parseMeminfo(fs.readFileSync('/proc/meminfo', 'utf8'));
    let psi = null;
    try { psi = parsePsi(fs.readFileSync('/proc/pressure/memory', 'utf8')); } catch { /* an older kernel */ }
    return { at: Date.now(), ...linuxFigures({ meminfo, psi }) };
  }
  // Windows (and anything else): what Node reads, the system's available memory. With no pressure
  // figure to read, nearly full memory stands for it.
  const total = os.totalmem();
  const used = total - os.freemem();
  const pressure = used / total >= 0.97 ? 'critical' : used / total >= 0.9 ? 'warning' : 'normal';
  return { at: Date.now(), total, used, app: 0, wired: 0, compressed: 0, cached: 0, free: os.freemem(), swapUsed: 0, swapTotal: 0, pressure };
}

/**
 * Samples at two speeds: every 10 seconds for the gauge, every 2 seconds while a view that shows
 * memory is in sight. Emits `sample` with each one.
 */
class MemorySampler extends EventEmitter {
  constructor({ slow = 10000, fast = 2000, sampleFn = sample } = {}) {
    super();
    this.slow = slow;
    this.fast = fast;
    this.sampleFn = sampleFn;
    this.fastFor = new Set();
    this.latest = null;
    this.timer = null;
    this.running = false;
    /** Time spent sampling, to check the sampler's own cost. */
    this.cost = { samples: 0, ms: 0 };
  }

  start() { this.running = true; this.tick(); }
  stop() { this.running = false; clearTimeout(this.timer); }

  /** A view that shows memory came into sight (on) or left it (off). */
  setFast(source, on) {
    const before = this.fastFor.size > 0;
    if (on) { this.fastFor.add(source); } else { this.fastFor.delete(source); }
    if (this.running && !before && this.fastFor.size) { clearTimeout(this.timer); this.tick(); }
  }

  interval() { return this.fastFor.size ? this.fast : this.slow; }

  async tick() {
    clearTimeout(this.timer);
    if (!this.running) { return; }
    const started = Date.now();
    try {
      this.latest = await this.sampleFn();
      this.cost.samples += 1;
      this.cost.ms += Date.now() - started;
      this.emit('sample', this.latest);
    } catch (err) {
      this.emit('error', err);
    }
    if (this.running) { this.timer = setTimeout(() => this.tick(), this.interval()); }
  }
}

module.exports = { parseVmStat, parseSwap, macFigures, parseMeminfo, parsePsi, psiPressure, linuxFigures, sample, MemorySampler, PRESSURE };
