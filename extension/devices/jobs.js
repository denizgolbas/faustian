// Long-running child processes of the hub (builds, Metro, Expo CLI): each in its own process group,
// so stopping one also stops what it started (npx starts node, which starts watchers), with its
// output given line by line.
const { spawn } = require('child_process');
const env = require('./env');
const shims = require('./shims');
const platform = require('../platform');

/**
 * Starts a job.
 * @param {string} cmd
 * @param {string[]} args
 * @param {{cwd?: string, env?: object, onLine?: (line: string, stream: 'out'|'err') => void}} [opts]
 * @returns {{proc: import('child_process').ChildProcess, done: Promise<number>, kill: (signal?: string) => void}}
 */
function job(cmd, args, opts = {}) {
  const childEnv = { ...env.tools().env, ...(opts.env || {}) };
  // With faustian.devices.inPreview the shims come first, so Expo's `open -a Simulator` and its
  // like show nothing: the run's card already shows the device (QUIET: no second card).
  const dir = shims.pathDir();
  if (dir) { Object.assign(childEnv, platform.withPath(childEnv, shims.prependTo(platform.envValue(childEnv, 'PATH'), dir)), { FAUSTIAN_SHIM_QUIET: '1' }); }
  const spec = platform.spawnSpec(cmd, args, { env: childEnv });
  const proc = spawn(spec.command, spec.args, { cwd: opts.cwd, env: childEnv, stdio: ['ignore', 'pipe', 'pipe'], detached: process.platform !== 'win32', ...spec.options });
  const split = (stream) => {
    let buf = '';
    proc[stream === 'out' ? 'stdout' : 'stderr'].on('data', (d) => {
      buf += d;
      // Progress lines end with a carriage return; each counts as a line.
      const parts = buf.split(/\r?\n|\r/);
      buf = parts.pop();
      for (const line of parts) { if (opts.onLine) { opts.onLine(line, stream); } }
      if (buf.length > 64 * 1024) { if (opts.onLine) { opts.onLine(buf, stream); } buf = ''; }
    });
    proc[stream === 'out' ? 'stdout' : 'stderr'].on('end', () => { if (buf && opts.onLine) { opts.onLine(buf, stream); } buf = ''; });
  };
  split('out');
  split('err');
  const done = new Promise((resolve) => {
    proc.on('error', (err) => { if (opts.onLine) { opts.onLine(`${cmd}: ${err.message}`, 'err'); } resolve(-1); });
    proc.on('exit', (code, signal) => resolve(code === null ? (signal ? -2 : -1) : code));
  });
  const kill = (signal = 'SIGTERM') => {
    if (proc.exitCode !== null || proc.signalCode) { return; }
    // Windows has no process groups: the tree is ended with taskkill.
    if (process.platform === 'win32') { platform.killTree(proc); return; }
    try { process.kill(-proc.pid, signal); } catch { try { proc.kill(signal); } catch { /* gone */ } }
  };
  return { proc, done, kill };
}

module.exports = { job };
