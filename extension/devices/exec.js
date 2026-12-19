// Running the device tools: one short command and its output, with the jobs' environment.
const { execFile } = require('child_process');
const env = require('./env');
const platform = require('../platform');

/**
 * Runs a program and resolves with its standard output; rejects with its last error line when it
 * fails or takes too long.
 * @param {string} cmd
 * @param {string[]} args
 * @param {{timeout?: number, input?: string, cwd?: string, env?: object}} [opts]
 */
function run(cmd, args, opts = {}) {
  return new Promise((resolve, reject) => {
    const childEnv = { ...env.tools().env, ...(opts.env || {}) };
    // A `.bat` or `.cmd` tool (avdmanager, npx) on Windows needs cmd.exe (see platform.spawnSpec).
    const spec = platform.spawnSpec(cmd, args, { env: childEnv });
    const child = execFile(spec.command, spec.args, { timeout: opts.timeout || 15000, maxBuffer: 32 * 1024 * 1024, cwd: opts.cwd, env: childEnv, ...spec.options }, (err, stdout, stderr) => {
      if (err) {
        const text = String(stderr || '').trim() || String(stdout || '').trim() || err.message;
        const e = new Error(text.split('\n').filter(Boolean).slice(-3).join(' ').slice(0, 600) || 'failed');
        e.stderr = String(stderr || '');
        e.code = err.code;
        e.killed = err.killed;
        reject(e);
        return;
      }
      resolve(String(stdout));
    });
    if (opts.input !== undefined) { child.stdin.end(opts.input); }
  });
}

module.exports = { run };
