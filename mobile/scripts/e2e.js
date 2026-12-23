// Runs the end-to-end flows (.maestro/) against the fake computer:
//   node scripts/e2e.js                      (the booted iOS simulator or Android emulator)
//   node scripts/e2e.js --device <id>        (one device: a simulator's UDID or `emulator-5554`)
//   node scripts/e2e.js .maestro/02-chat.yaml   (one flow; pairing is the first flow's work)
// The app must be installed with its JavaScript inside (a release build, or a debug build with
// Metro running). Maestro must be on the PATH, or its folder in MAESTRO_HOME. For an Android
// emulator the fake computer's port is forwarded with `adb reverse`.
const { spawn, spawnSync } = require('child_process');
const http = require('http');
const path = require('path');

const LINK_PORT = 8719;
const args = process.argv.slice(2);
const at = args.indexOf('--device');
const device = at >= 0 ? args[at + 1] : '';
const flows = args.filter((a, i) => !a.startsWith('--') && (at < 0 || i !== at + 1));
const root = path.join(__dirname, '..');
const maestro = process.env.MAESTRO_HOME ? path.join(process.env.MAESTRO_HOME, 'bin', 'maestro') : 'maestro';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const link = () => new Promise((resolve) => {
  http.get(`http://127.0.0.1:${LINK_PORT}/`, (res) => { let body = ''; res.on('data', (d) => { body += d; }); res.on('end', () => { try { resolve(JSON.parse(body)); } catch { resolve(null); } }); }).on('error', () => resolve(null));
});

async function main() {
  // A fixed name, so the first flow can check that the phone took this computer (and no screenshot
  // shows the name of the Mac it runs on).
  const fake = spawn(process.execPath, [path.join(__dirname, 'fake-computer.js'), '--link-port', String(LINK_PORT), '--name', 'Demo Mac'], { stdio: ['ignore', 'ignore', 'inherit'] });
  const done = (code) => { try { fake.kill(); } catch { /* gone */ } process.exit(code); };
  process.on('SIGINT', () => done(130));
  let first = null;
  for (let i = 0; i < 50 && !first; i++) { await sleep(200); first = await link(); }
  if (!first) { console.error('The fake computer did not start.'); done(1); }
  // An Android emulator reaches this computer's 127.0.0.1 only through a forwarded port.
  if (!device || /^emulator-|^[\w.]+:\d+$/.test(device)) {
    spawnSync('adb', [...(device ? ['-s', device] : []), 'reverse', `tcp:${first.port}`, `tcp:${first.port}`], { stdio: 'ignore' });
  }
  const run = spawn(maestro, [...(device ? ['--device', device] : []), 'test', ...(flows.length ? flows : ['.maestro']), '-e', `LINK_URL=http://127.0.0.1:${LINK_PORT}/`], { cwd: root, stdio: 'inherit' });
  run.on('error', (err) => { console.error(`Maestro did not start: ${err.message}`); done(1); });
  run.on('exit', (code) => done(code ?? 1));
}

main();
