// The container engine's VM: its memory limit and the processes that hold it on the Mac. Each engine
// keeps these differently; only finding them is engine-specific. Read when the engine is found and
// once a minute after that. Linux engines run without a VM.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFile } = require('child_process');

const run = (cmd, args) => new Promise((resolve) => {
  execFile(cmd, args, { timeout: 5000 }, (err, out) => resolve(err ? '' : String(out)));
});

/**
 * Docker Desktop's VM size from its settings file (`MemoryMiB`). The file is not a public interface
 * (open question 9 of the plan); when it moves, only the engine's own figure is shown.
 */
function desktopLimit(home) {
  const dir = path.join(home, 'Library', 'Group Containers', 'group.com.docker');
  for (const file of ['settings-store.json', 'settings.json']) {
    try {
      const data = JSON.parse(fs.readFileSync(path.join(dir, file), 'utf8'));
      const mib = Number(data.MemoryMiB || data.memoryMiB);
      if (mib) { return mib * 1024 * 1024; }
    } catch { /* not this one */ }
  }
  return 0;
}

/** The processes that make the VM of an engine of this kind, found by program name. */
function vmProcesses(kind, procs) {
  const has = (re) => procs.filter((p) => re.test(p.comm));
  if (kind === 'desktop') { return has(/com\.apple\.Virtualization\.VirtualMachine$|com\.docker\.krun$|\/qemu-system-[^/]*$/).filter((p) => !/colima|lima|podman/i.test(p.comm)); }
  if (kind === 'orbstack') { return has(/OrbStack Helper$|orbstack-helper$/); }
  if (kind === 'colima' || kind === 'lima' || kind === 'rancher') { return has(/limactl$|qemu-system-[^/]*$|com\.apple\.Virtualization\.VirtualMachine$/); }
  if (kind === 'podman') { return has(/vfkit$|krunkit$|gvproxy$|qemu-system-[^/]*$/); }
  return [];
}

/**
 * The VM's limit, in bytes, from where the engine keeps it; falls back to the engine's MemTotal.
 * @param {{kind: string, about?: {memory: number}}} engine
 */
async function vmLimit(engine, { home = os.homedir(), searchPath = [] } = {}) {
  const which = (name) => searchPath.map((d) => path.join(d, name)).find((p) => fs.existsSync(p));
  const fallback = (engine.about && engine.about.memory) || 0;
  if (engine.kind === 'desktop') { return desktopLimit(home) || fallback; }
  if (engine.kind === 'orbstack' && which('orb')) {
    const mib = Number((await run(which('orb'), ['config', 'get', 'memory_mib'])).trim());
    return mib ? mib * 1024 * 1024 : fallback;
  }
  if (engine.kind === 'colima' && which('colima')) {
    // One JSON object per line, one per profile.
    for (const line of (await run(which('colima'), ['list', '--json'])).split('\n')) {
      try { const p = JSON.parse(line); if (p.status === 'Running' && p.memory) { return Number(p.memory); } } catch { /* skip */ }
    }
  }
  if (engine.kind === 'podman' && which('podman')) {
    try { const data = JSON.parse(await run(which('podman'), ['machine', 'inspect'])); const mib = data && data[0] && data[0].Resources && data[0].Resources.Memory; if (mib) { return Number(mib) * 1024 * 1024; } } catch { /* skip */ }
  }
  return fallback;
}

/** Whether an engine's containers live in a VM (every engine on macOS; none on Linux, except remote ones). */
const inVm = (engine) => process.platform === 'darwin' && engine && engine.endpoint && engine.endpoint.kind === 'unix';

module.exports = { vmLimit, vmProcesses, desktopLimit, inVm };
