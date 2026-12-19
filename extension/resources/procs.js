// Who uses the memory: process trees from one `ps` (macOS) or `/proc/<pid>/stat` reads (Linux),
// grouped by owner: each chat's agent (the ACP adapter, the agent CLI, its MCP servers and what it
// started), the Docker engine's VM with its containers per project, simulators and emulators, and
// the editor itself. Everything else is one line, so the groups add up to the used memory. No
// command line or environment is kept or shown; only program names.
const fs = require('fs');
const path = require('path');
const { execFile } = require('child_process');

/** `ps -axo pid=,ppid=,rss=,%cpu=,comm=` → processes (rss in bytes). */
function parsePs(text) {
  const out = [];
  for (const line of String(text).split('\n')) {
    const m = /^\s*(\d+)\s+(\d+)\s+(\d+)\s+([\d.,]+)\s+(.+?)\s*$/.exec(line);
    if (!m) { continue; }
    out.push({ pid: Number(m[1]), ppid: Number(m[2]), rss: Number(m[3]) * 1024, cpu: Number(m[4].replace(',', '.')) || 0, comm: m[5] });
  }
  return out;
}

/** Processes on Linux from /proc: rss from `statm`, CPU left at 0 (it needs two readings). */
function linuxProcesses() {
  const page = 4096;
  const out = [];
  for (const name of fs.readdirSync('/proc')) {
    if (!/^\d+$/.test(name)) { continue; }
    try {
      const stat = fs.readFileSync(`/proc/${name}/stat`, 'utf8');
      const close = stat.lastIndexOf(')');
      const comm = stat.slice(stat.indexOf('(') + 1, close);
      const rest = stat.slice(close + 2).split(' ');
      out.push({ pid: Number(name), ppid: Number(rest[1]), rss: Number(rest[21]) * page, cpu: 0, comm });
    } catch { /* gone */ }
  }
  return out;
}

/**
 * The processes on Windows, from one PowerShell call (wmic is gone from recent Windows): the
 * working set as resident size, and the program's full path when Windows gives it, so the editor's
 * own processes are found by their folder. Starting PowerShell costs about half a second of CPU,
 * so a list is kept for ten seconds.
 */
const WIN_PS = "Get-CimInstance Win32_Process | ForEach-Object { '{0} {1} {2} 0 {3}' -f $_.ProcessId, $_.ParentProcessId, [int64]($_.WorkingSetSize / 1024), $(if ($_.ExecutablePath) { $_.ExecutablePath } else { $_.Name }) }";
const winCache = { at: 0, list: null, pending: null };
function windowsProcesses() {
  if (winCache.list && Date.now() - winCache.at < 10000) { return Promise.resolve(winCache.list); }
  if (winCache.pending) { return winCache.pending; }
  winCache.pending = new Promise((resolve, reject) => {
    execFile('powershell.exe', ['-NoLogo', '-NoProfile', '-NonInteractive', '-Command', WIN_PS], { timeout: 15000, maxBuffer: 16 * 1024 * 1024, windowsHide: true }, (err, out) => {
      winCache.pending = null;
      if (err) { reject(err); return; }
      winCache.list = parsePs(String(out).replace(/\r/g, ''));
      winCache.at = Date.now();
      resolve(winCache.list);
    });
  });
  return winCache.pending;
}

/** Every process, once. */
function listProcesses() {
  if (process.platform === 'linux') { return Promise.resolve(linuxProcesses()); }
  if (process.platform === 'win32') { return windowsProcesses(); }
  return new Promise((resolve, reject) => {
    execFile('/bin/ps', ['-axo', 'pid=,ppid=,rss=,%cpu=,comm='], { timeout: 5000, maxBuffer: 16 * 1024 * 1024 }, (err, out) => (err ? reject(err) : resolve(parsePs(out))));
  });
}

/**
 * `top -l 1 -stats pid,mem` → footprint in bytes by pid. RSS counts shared library pages once per
 * process: a booted simulator's few hundred processes share one runtime cache, so their RSS adds up
 * to several times what they use (27 GB against a 4.7 GB footprint, measured). RSS also leaves out
 * compressed memory. Footprint has neither problem, but one `top` costs about two seconds of CPU.
 */
function parseTopMem(text) {
  const unit = { B: 1, K: 1024, M: 1024 ** 2, G: 1024 ** 3, T: 1024 ** 4 };
  const out = new Map();
  for (const line of String(text).split('\n')) {
    const m = /^\s*(\d+)\*?\s+([\d.]+)([BKMGT])[+-]?\s*$/.exec(line);
    if (m) { out.set(Number(m[1]), Math.round(Number(m[2]) * unit[m[3]])); }
  }
  return out;
}

/** Footprints of every process (macOS only; empty elsewhere). */
function footprints() {
  if (process.platform !== 'darwin') { return Promise.resolve(new Map()); }
  return new Promise((resolve, reject) => {
    execFile('/usr/bin/top', ['-l', '1', '-stats', 'pid,mem'], { timeout: 15000, maxBuffer: 16 * 1024 * 1024 }, (err, out) => (err ? reject(err) : resolve(parseTopMem(out))));
  });
}

/** Children by parent, and processes by pid. */
function tree(procs) {
  const byPid = new Map(procs.map((p) => [p.pid, p]));
  const children = new Map();
  for (const p of procs) { if (!children.has(p.ppid)) { children.set(p.ppid, []); } children.get(p.ppid).push(p); }
  return { byPid, children };
}

/** A process and everything under it, leaving out pids already claimed by another owner. */
function subtree(t, pid, claimed = new Set()) {
  const out = [];
  const stack = [pid];
  const seen = new Set();
  while (stack.length) {
    const at = stack.pop();
    if (seen.has(at) || claimed.has(at)) { continue; }
    seen.add(at);
    const p = t.byPid.get(at);
    if (p) { out.push(p); }
    for (const c of t.children.get(at) || []) { stack.push(c.pid); }
  }
  return out;
}

/**
 * The top process of the editor this code runs in: up from the extension host while the parent is
 * a program of the same app bundle (or folder, on Linux).
 */
function appRoot(t, pid, execPath) {
  const bundle = /^(.*?\.app)\//.exec(execPath) ? /^(.*?\.app)\//.exec(execPath)[1] : path.dirname(execPath);
  let at = t.byPid.get(pid);
  while (at) {
    const parent = t.byPid.get(at.ppid);
    if (!parent || parent.pid <= 1 || !(process.platform === 'win32' ? String(parent.comm).toLowerCase().startsWith(bundle.toLowerCase()) : String(parent.comm).startsWith(bundle))) { break; }
    at = parent;
  }
  return at ? at.pid : pid;
}

const nameOf = (comm) => path.basename(String(comm || '')) || '?';
const sum = (list, f) => list.reduce((s, x) => s + (Number(f(x)) || 0), 0);

/** A group's processes folded by program name, biggest first. */
function byProgram(list) {
  const m = new Map();
  for (const p of list) {
    const n = nameOf(p.comm);
    const x = m.get(n) || { name: n, mem: 0, cpu: 0, count: 0, pids: [] };
    x.mem += p.rss; x.cpu += p.cpu; x.count += 1; x.pids.push(p.pid);
    m.set(n, x);
  }
  return [...m.values()].sort((a, b) => b.mem - a.mem);
}

/**
 * Memory by owner.
 * @param {{procs: object[], used: number, agents?: {id: string, name: string, color?: string, pid: number, state?: string}[],
 *   selfPid?: number, execPath?: string, sims?: {udid: string, name: string, pid: number}[],
 *   docker?: {name: string, vmPids: number[], limit?: number, projects: {name: string, mem: number, cpu: number}[], inVm: boolean}}} o
 * @returns {{groups: object[], rest: number, used: number}}
 */
function groups({ procs, used, agents = [], selfPid = process.pid, execPath = process.execPath, sims = [], docker = null }) {
  const t = tree(procs);
  const claimed = new Set();
  const take = (list) => { for (const p of list) { claimed.add(p.pid); } return list; };
  const out = [];
  for (const a of agents) {
    if (!a.pid || !t.byPid.has(a.pid)) { continue; }
    const list = take(subtree(t, a.pid, claimed));
    const programs = byProgram(list);
    out.push({ kind: 'agent', id: `agent:${a.id}`, name: a.name, color: a.color || '', state: a.state || '', mem: sum(list, (p) => p.rss), cpu: sum(list, (p) => p.cpu), top: programs[0] ? programs[0].name : '', children: programs });
  }
  for (const s of sims) {
    if (!s.pid || !t.byPid.has(s.pid)) { continue; }
    const list = take(subtree(t, s.pid, claimed));
    out.push({ kind: 'simulator', id: `sim:${s.udid}`, name: s.name, mem: sum(list, (p) => p.rss), cpu: sum(list, (p) => p.cpu), children: byProgram(list).slice(0, 8) });
  }
  // Android emulators are qemu processes; their own children belong to them.
  for (const p of procs) {
    if (claimed.has(p.pid) || !/qemu-system-(aarch64|x86_64|arm)/.test(p.comm) || /docker|colima|lima|podman/i.test(p.comm)) { continue; }
    const list = take(subtree(t, p.pid, claimed));
    out.push({ kind: 'simulator', id: `emu:${p.pid}`, name: 'Android emulator', mem: sum(list, (x) => x.rss), cpu: sum(list, (x) => x.cpu), children: [] });
  }
  if (docker) {
    const vm = take(docker.vmPids.flatMap((pid) => subtree(t, pid, claimed)));
    const containers = sum(docker.projects, (p) => p.mem);
    // With a VM, what the Mac gives is the VM's resident size; the containers live inside it.
    // Without one (Linux), the containers are processes of this computer and are counted as such.
    const mem = docker.inVm ? sum(vm, (p) => p.rss) : containers;
    out.push({ kind: 'docker', id: 'docker', name: docker.name, mem, cpu: docker.inVm ? sum(vm, (p) => p.cpu) : sum(docker.projects, (p) => p.cpu), limit: docker.limit || 0, containers, vm: docker.inVm ? sum(vm, (p) => p.rss) : 0, children: docker.projects.map((p) => ({ name: p.name, mem: p.mem, cpu: p.cpu, count: p.count || 0, kind: 'project' })).sort((a, b) => b.mem - a.mem) });
  }
  const root = appRoot(t, selfPid, execPath);
  const editor = subtree(t, root, claimed);
  take(editor);
  out.push({ kind: 'editor', id: 'editor', name: 'Faustian', mem: sum(editor, (p) => p.rss), cpu: sum(editor, (p) => p.cpu), children: byProgram(editor).slice(0, 10) });
  const counted = sum(out, (g) => g.mem);
  // Resident sizes count shared pages more than once, so the rest never goes below zero.
  const rest = Math.max(0, used - counted);
  out.sort((a, b) => b.mem - a.mem);
  return { groups: out, rest, used, counted };
}

/** Booted iOS simulators' launchd_sim processes, by the device id in their command line (read, never kept). */
function simulatorRoots(procs) {
  const roots = procs.filter((p) => /(^|\/)launchd_sim$/.test(p.comm));
  if (!roots.length || process.platform !== 'darwin') { return Promise.resolve([]); }
  return new Promise((resolve) => {
    execFile('/bin/ps', ['-o', 'pid=,command=', '-p', roots.map((p) => p.pid).join(',')], { timeout: 4000 }, (err, out) => {
      if (err) { resolve([]); return; }
      const found = [];
      for (const line of String(out).split('\n')) {
        const m = /^\s*(\d+)\s.*?\/Devices\/([0-9A-F-]{36})\//i.exec(line);
        if (m) { found.push({ pid: Number(m[1]), udid: m[2].toUpperCase() }); }
      }
      resolve(found);
    });
  });
}

module.exports = { parsePs, parseTopMem, footprints, listProcesses, tree, subtree, appRoot, groups, byProgram, simulatorRoots, nameOf };
