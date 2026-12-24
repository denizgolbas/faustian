// HUB-05: faustiand (the SEA) from the app bundle, its single-instance lock and hub.json.
//   node sea/lock-test.js <faustiand>
// 1. 10 starters at once in one fresh HOME → exactly one hub (one "lock-held", nine "lock-busy"),
//    hub.json {state:'ready', pid alive}, the socket answers, and the losers never touched it.
// 2. A stale socket file (its hub killed with SIGKILL) while ANOTHER process holds the lock: a
//    starter leaves it alone and exits. Once the lock is free, the next starter clears it and serves.
// 3. Start time of the SEA hub to ready (median of 5 cold starts).
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn, spawnSync } = require('child_process');

const EXE = path.resolve(process.argv[2] || path.join(__dirname, 'out/Faustian.app/Contents/Resources/bin/faustiand'));
let pass = 0; let fail = 0;
const check = (name, ok, extra) => { if (ok) { pass++; console.log(`PASS ${name}`); } else { fail++; console.log(`FAIL ${name} ${extra === undefined ? '' : JSON.stringify(extra)}`); } };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const up = (sock) => new Promise((r) => { const s = net.connect(sock); s.once('connect', () => { s.destroy(); r(true); }); s.once('error', () => r(false)); });
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
const readJson = (f) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return null; } };
const home = () => fs.mkdtempSync(path.join(os.tmpdir(), 'nbhdjh-lock-'));
const paths = (h) => ({ sock: path.join(h, '.faustian/remote/hub.sock'), json: path.join(h, '.faustian/run/hub.json'), lock: path.join(h, '.faustian/run/faustiand.lock'), trace: path.join(h, 'trace.txt') });
const start = (h, extra = {}) => spawn(EXE, [], { env: { ...process.env, HOME: h, USERPROFILE: h, FAUSTIAND_TRACE: paths(h).trace, FAUSTIAN_HUB_IDLE_MS: '60000', ...extra }, stdio: 'ignore', detached: false });
const waitExit = (c) => new Promise((r) => { if (c.exitCode !== null) { r(c.exitCode); } else { c.once('exit', (code) => r(code)); } });
async function until(fn, ms) { const end = Date.now() + ms; while (Date.now() < end) { if (await fn()) { return true; } await sleep(20); } return false; }

(async () => {
  check('faustiand is inside the app bundle (macOS) or the app folder (Linux)', process.platform === 'darwin' ? /\.app\/Contents\/Resources\/bin\/faustiand$/.test(EXE) : /\/faustian\/bin\/faustiand$/.test(EXE), EXE);
  // 1. ten at once
  const h1 = home(); const p1 = paths(h1);
  const kids = Array.from({ length: 10 }, () => start(h1));
  check('the socket answers', await until(() => up(p1.sock), 15000));
  await until(async () => (readJson(p1.json) || {}).state === 'ready', 5000);
  const codes = await Promise.race([Promise.all(kids.filter((k) => k.exitCode === null).map((k) => Promise.race([waitExit(k), sleep(3000).then(() => 'running')]))), sleep(5000)]);
  const trace = fs.readFileSync(p1.trace, 'utf8').trim().split('\n');
  const held = trace.filter((l) => l.endsWith('lock-held'));
  const busy = trace.filter((l) => l.endsWith('lock-busy'));
  check('10 parallel starters → exactly one took the lock', held.length === 1 && busy.length === 9, trace);
  const running = kids.filter((k) => k.exitCode === null);
  check('...and exactly one is still running (the hub)', running.length === 1 && String(running[0].pid) === held[0].split(' ')[0], { running: running.map((k) => k.pid), held, codes });
  const j = readJson(p1.json);
  check('hub.json written: ready, its pid alive, socket and lock named', j && j.state === 'ready' && alive(j.pid) && j.pid === running[0].pid && j.socket === p1.sock && (process.platform === 'darwin' ? j.lock === p1.lock : typeof j.lock === 'string' && j.lock.length > 0) && j.build === 'node-sea', j);
  check('hub.json is owner-only', (fs.statSync(p1.json).mode & 0o077) === 0);
  const inode = fs.statSync(p1.sock).ino;
  // A late starter while the hub lives: exits, the socket is the same file.
  const late = start(h1); await waitExit(late);
  check('a starter while the hub lives exits 0 and leaves the socket alone', late.exitCode === 0 && fs.statSync(p1.sock).ino === inode && await up(p1.sock));
  running[0].kill('SIGKILL'); await waitExit(running[0]);
  check('after SIGKILL the socket file is left behind (stale)', fs.existsSync(p1.sock) && !(await up(p1.sock)));

  // 2. stale socket + lock held by someone else
  // the same lock the hub takes (lock.js: flock on macOS, an abstract socket on Linux)
  const holder = spawn(process.execPath, ['-e', `require(${JSON.stringify(path.join(__dirname, 'lock.js'))}).tryLock(${JSON.stringify(path.join(h1, '.faustian'))}).then((l)=>{console.log(l?'held':'busy');setInterval(()=>{},1000)})`], { stdio: ['ignore', 'pipe', 'inherit'] });
  await new Promise((r) => holder.stdout.once('data', r));
  const blocked = start(h1); await waitExit(blocked);
  // Nobody answers while the lock is held: a stuck hub, reported with exit 3 (w0mzyq review).
  check('with the lock held elsewhere and no hub answering, a starter reports it (exit 3) and does not clear the stale socket', blocked.exitCode === 3 && fs.existsSync(p1.sock) && fs.statSync(p1.sock).ino === inode);
  holder.kill('SIGKILL'); await waitExit(holder);
  const next = start(h1);
  // (an inode number can be reused on Linux, so the proof is the trace: the new pid took the lock)
  const served = await until(() => up(p1.sock), 15000);
  const tookIt = fs.readFileSync(p1.trace, 'utf8').includes(`${next.pid} lock-held`);
  check('once the lock is free, the next starter clears the stale socket and serves', served && tookIt, { served, tookIt });
  next.kill('SIGTERM'); await waitExit(next);
  check('a hub that ends says stopping in hub.json', ['stopping'].includes((readJson(p1.json) || {}).state), readJson(p1.json));

  // 3. cold start to ready
  const times = [];
  for (let i = 0; i < 5; i++) {
    const h = home(); const p = paths(h);
    const t0 = process.hrtime.bigint();
    const c = start(h);
    await until(async () => (readJson(p.json) || {}).state === 'ready', 15000);
    times.push(Number(process.hrtime.bigint() - t0) / 1e6);
    c.kill('SIGTERM'); await waitExit(c);
    fs.rmSync(h, { recursive: true, force: true });
  }
  times.sort((a, b) => a - b);
  console.log(`start to ready (hub.json state=ready), ms: ${times.map((t) => t.toFixed(0)).join(', ')}; median ${times[2].toFixed(0)}`);
  fs.rmSync(h1, { recursive: true, force: true });
  console.log(`\nfaustiand lock: ${pass} passed, ${fail} failed`);
  process.exit(fail ? 1 : 0);
})();
