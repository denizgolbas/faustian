// Front-app guard for bench.mjs, in its own process so it keeps watching while the driver blocks.
//   node guard.mjs <bundleId> <killPattern> <driverPid> <abortFile>
// Every 100 ms: if the app with <bundleId> is the frontmost app, `pkill -9 -f <killPattern>`, write
// <abortFile> and exit 3. If the driver is gone (crash, kill -9) or this guard gets SIGTERM/SIGINT/
// SIGHUP, it kills the copy too and exits. `lsappinfo` is called with a 1 s timeout.
import { execFileSync } from 'child_process';
import fs from 'fs';

const [bundle, pattern, driverPid, abortFile] = process.argv.slice(2);
if (!bundle || !pattern || !pattern.includes('.app/Contents/') || pattern.startsWith('/Applications/') || !driverPid || !abortFile) {
  console.error('guard.mjs: usage: guard.mjs <bundleId> <path/to/Copy.app/Contents/> <driverPid> <abortFile>');
  process.exit(2);
}
const kill = () => { try { execFileSync('/usr/bin/pkill', ['-9', '-f', pattern]); } catch { /* none running */ } };
const alive = (pid) => { try { process.kill(Number(pid), 0); return true; } catch { return false; } };
for (const sig of ['SIGTERM', 'SIGINT', 'SIGHUP']) { process.on(sig, () => { kill(); process.exit(0); }); }

setInterval(() => {
  if (!alive(driverPid)) { kill(); process.exit(0); }
  let front = '';
  try {
    const asn = execFileSync('/usr/bin/lsappinfo', ['front'], { timeout: 1000 }).toString().trim();
    front = execFileSync('/usr/bin/lsappinfo', ['info', '-only', 'bundleID', asn], { timeout: 1000 }).toString();
  } catch { return; }
  if (front.includes(`"${bundle}"`)) {
    kill();
    try { fs.writeFileSync(abortFile, `${new Date().toISOString()} ${bundle} was frontmost; killed\n`); } catch { /* best effort */ }
    console.error(`[guard] ${bundle} became the frontmost app: killed it`);
    process.exit(3);
  }
}, 100);
