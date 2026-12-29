// Front-app guard for bench.mjs, in its own process so it keeps watching while the driver blocks.
//   node guard.mjs <bundleId> <killPattern> <driverPid> <abortFile> [--report <frontLog> <scenarioFile>]
// Every 100 ms: if the app with <bundleId> is the frontmost app, `pkill -9 -f <killPattern>`, write
// <abortFile> and exit 3. If the driver is gone (crash, kill -9) or this guard gets SIGTERM/SIGINT/
// SIGHUP, it kills the copy too and exits. `lsappinfo` is called with a 1 s timeout.
//
// --report (only on a GitHub-hosted runner, where no one's screen is in front; refused anywhere else):
// the copy is not killed and the run goes on. Each time the copy comes to the front, one line
// "<ISO time> <scenario>" goes to <frontLog>, the scenario read from <scenarioFile>.
import { execFileSync } from 'child_process';
import fs from 'fs';
import { onRunner } from './leftovers.mjs';

const argv = process.argv.slice(2);
const r = argv.indexOf('--report');
const [frontLog, scenarioFile] = r >= 0 ? argv.slice(r + 1, r + 3) : [];
const [bundle, pattern, driverPid, abortFile] = r >= 0 ? argv.slice(0, r) : argv;
if (!bundle || !pattern || !pattern.includes('.app/Contents/') || pattern.startsWith('/Applications/') || !driverPid || !abortFile ||
  (r >= 0 && (!frontLog || !scenarioFile))) {
  console.error('guard.mjs: usage: guard.mjs <bundleId> <path/to/Copy.app/Contents/> <driverPid> <abortFile> [--report <frontLog> <scenarioFile>]');
  process.exit(2);
}
if (r >= 0 && !onRunner()) {
  console.error('guard.mjs: --report is refused off a GitHub-hosted runner: here the copy in front is killed.');
  process.exit(2);
}
const kill = () => { try { execFileSync('/usr/bin/pkill', ['-9', '-f', pattern]); } catch { /* none running */ } };
const alive = (pid) => { try { process.kill(Number(pid), 0); return true; } catch { return false; } };
for (const sig of ['SIGTERM', 'SIGINT', 'SIGHUP']) { process.on(sig, () => { kill(); process.exit(0); }); }

let wasFront = false;
setInterval(() => {
  if (!alive(driverPid)) { kill(); process.exit(0); }
  let front = '';
  try {
    const asn = execFileSync('/usr/bin/lsappinfo', ['front'], { timeout: 1000 }).toString().trim();
    front = execFileSync('/usr/bin/lsappinfo', ['info', '-only', 'bundleID', asn], { timeout: 1000 }).toString();
  } catch { return; }
  const isFront = front.includes(`"${bundle}"`);
  if (isFront && frontLog) {
    if (!wasFront) {
      let scenario = '?';
      try { scenario = fs.readFileSync(scenarioFile, 'utf8').trim() || '?'; } catch { /* not yet */ }
      try { fs.appendFileSync(frontLog, `${new Date().toISOString()} ${scenario}\n`); } catch { /* best effort */ }
      console.error(`[guard] ${bundle} came to the front during ${scenario} (runner: reported, not killed)`);
    }
  } else if (isFront) {
    kill();
    try { fs.writeFileSync(abortFile, `${new Date().toISOString()} ${bundle} was frontmost; killed\n`); } catch { /* best effort */ }
    console.error(`[guard] ${bundle} became the frontmost app: killed it`);
    process.exit(3);
  }
  wasFront = isFront;
}, 100);
