// The alarm clock's tick (run by ~/.faustian/bin/faustian-jobs, which launchd, systemd or Task
// Scheduler start at the jobs' times): makes sure a hub runs. A hub that is already up keeps its
// own timers, so the tick does nothing; otherwise it starts one, which catches up what is due, runs
// it and exits a few minutes after its last run and its last window are gone. Idempotent: a tick
// early, late or twice for one minute starts at most one run per occurrence (the hub records the
// occurrence in jobs/state.json before starting it, and only one hub holds the socket).
//   ELECTRON_RUN_AS_NODE=1 <editor> jobs/tick.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');
const platform = require('../platform');

const SOCK = platform.hubSocket();
const LOG = path.join(os.homedir(), '.faustian', 'jobs', 'tick.log');

function log(text) {
  try { fs.mkdirSync(path.dirname(LOG), { recursive: true, mode: 0o700 }); fs.appendFileSync(LOG, `${new Date().toISOString()} ${text}\n`, { mode: 0o600 }); } catch { /* ignore */ }
}

/** Whether a hub answers on the socket. */
function answers() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const timer = setTimeout(() => { s.destroy(); resolve(false); }, 3000);
    s.once('connect', () => { clearTimeout(timer); s.end(); resolve(true); });
    s.once('error', () => { clearTimeout(timer); resolve(false); });
  });
}

async function main() {
  if (await answers()) { log('tick: the hub is running'); return 0; }
  const hub = path.join(__dirname, '..', 'remote', 'hub.js');
  if (!fs.existsSync(hub)) { log(`tick: Faustian is not at ${hub} any more`); return 0; }
  const child = spawn(process.execPath, [hub], { env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' }, detached: true, stdio: 'ignore', windowsHide: true });
  child.unref();
  for (let i = 0; i < 40; i++) {
    await new Promise((r) => setTimeout(r, 150));
    if (await answers()) { log(`tick: hub started (pid ${child.pid})`); return 0; }
  }
  log('tick: the hub did not start');
  return 1;
}

main().then((code) => process.exit(code), (err) => { log(`tick failed: ${err.message}`); process.exit(1); });
