// The SEA's lock handoff (w0mzyq). v2's hub closes its socket when it stops, so that "a job's
// tick at this moment starts the next hub" (remote/hub.js stop()), and its process ends ~300 ms
// later. A faustiand started in that gap must wait for the lock and become the hub, not give up.
// The pre-fix SEA gave up (exit 0, no hub). Run: node testing/oracle/sea-handoff-test.js <faustiand>
// Everything happens in a scratch HOME; nothing but the two hub processes is started.
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const BIN = path.resolve(process.argv[2] || '');
if (!fs.existsSync(BIN)) { console.error('usage: node sea-handoff-test.js <faustiand>'); process.exit(2); }
const base = process.platform === 'win32' ? os.tmpdir() : '/tmp';
const HOME = fs.mkdtempSync(path.join(base, 'fo-hand-'));
const RUN = path.join(HOME, '.faustian', 'run');
const LOG = path.join(HOME, '.faustian', 'remote', 'hub.log');
// path.resolve: a relative v2 path (CI passes `v2/extension`) would make require() look in node_modules.
const SOCK = require(path.resolve(process.argv[3] || path.join(__dirname, '..', '..', 'v2', 'extension'), 'platform')).hubSocket(HOME);
let failed = 0;
const check = (name, ok, extra) => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${ok || extra === undefined ? '' : ` ${JSON.stringify(extra)}`}`); if (!ok) { failed++; } };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const hubJson = () => { try { return JSON.parse(fs.readFileSync(path.join(RUN, 'hub.json'), 'utf8')); } catch { return null; } };
const answers = () => new Promise((r) => { const s = net.connect(SOCK); const t = setTimeout(() => { s.destroy(); r(false); }, 1000); s.once('connect', () => { clearTimeout(t); s.destroy(); r(true); }); s.once('error', () => { clearTimeout(t); r(false); }); });
const until = async (f, ms, step = 20) => { for (const end = Date.now() + ms; Date.now() < end;) { if (await f()) { return true; } await sleep(step); } return false; };
const start = (idle) => spawn(BIN, [path.join(HOME, 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, FAUSTIAN_HUB_IDLE_MS: String(idle), NODE_OPTIONS: '' }, stdio: 'ignore' });
const children = [];
process.on('exit', () => { for (const c of children) { try { c.kill(); } catch { /* gone */ } } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* still writing */ } });

(async () => {
  // A: a hub with no window, which stops itself after 1.5 s idle.
  const a = start(1500); children.push(a);
  check('the first hub comes up', await until(() => { const j = hubJson(); return j && j.state === 'ready' && j.pid === a.pid; }, 20000));
  // The gap: A has logged "hub stopped" and closed its socket, but its process (the lock) lives on.
  const stopped = await until(() => { try { return /hub stopped/.test(fs.readFileSync(LOG, 'utf8')); } catch { return false; } }, 20000, 2);
  const aAlive = a.exitCode === null;
  const b = start(60000); children.push(b);
  check('the second starter came while the first hub was on its way out', stopped && aAlive, { stopped, aAlive });
  let bExit = null;
  b.on('exit', (code) => { bExit = code; });
  const took = await until(() => { const j = hubJson(); return j && j.state === 'ready' && j.pid === b.pid; }, 15000);
  check('the second starter waited for the lock and became the hub (hub.json names it, ready)', took, { hubJson: hubJson(), bExit });
  check('...and it answers on the socket', took && await answers());
  check('the first hub is gone', await until(() => a.exitCode !== null || a.signalCode !== null, 5000));
  console.log(`sea handoff: ${failed ? `${failed} failed` : 'all passed'}`);
  process.exit(failed ? 1 : 0);
})();
