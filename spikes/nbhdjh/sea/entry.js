// faustiand as a Node single executable (SEA): the v2 hub, bundled, run from the app bundle.
//
//   faustiand                 the hub (lock → stale socket → hub.json → v2 remote/hub.js)
//   faustiand <…>/hub.js      the same: v2 starts its hub as `<node> <dir>/hub.js`, and the
//                             oracle's tests do too (HUB_NODE=<faustiand>), so the path is ignored
//   faustiand <…>/runner.js … a job run (jobs/service.js starts it as `<execPath> <dir>/runner.js`)
//   faustiand <…>/tick.js     the jobs alarm
//   faustiand <file.js> …     any other script on disk, as `node file.js` would (the tests' stub
//                             agents are started through process.execPath)
//
// A SEA gets argv as [execPath, argv0, ...args]; the modules below expect [execPath, script, ...].
const fs = require('fs');
const path = require('path');
const Module = require('module');

const [exe, , first, ...rest] = process.argv;
const base = first ? path.basename(first) : '';

function runOnDisk(file, args) {
  const abs = path.resolve(file);
  process.argv = [exe, abs, ...args];
  // As `node file.js`: its own require, resolving next to it. (Inside a SEA, the plain `require`
  // knows only the built-in modules.)
  const req = Module.createRequire(abs);
  require.main = undefined;
  const mod = new Module(abs, null);
  mod.filename = abs;
  mod.paths = Module._nodeModulePaths(path.dirname(abs));
  process.mainModule = mod;
  mod.require = req;
  mod._compile(fs.readFileSync(abs, 'utf8').replace(/^#!.*/, ''), abs);
  mod.loaded = true;
}

/** Does a hub answer on the socket now? A probe gives up after 3 s, as v2's jobs tick does. */
function answersNow(sock) {
  return new Promise((r) => {
    const s = require('net').connect(sock);
    const t = setTimeout(() => { s.destroy(); r(false); }, 3000);
    s.once('connect', () => { clearTimeout(t); s.destroy(); r(true); });
    s.once('error', () => { clearTimeout(t); r(false); });
  });
}

async function hub() {
  const os = require('os');
  const { tryLock } = require('./lock');
  const home = os.homedir();
  const root = path.join(home, '.faustian');
  const run = path.join(root, 'run');
  fs.mkdirSync(run, { recursive: true, mode: 0o700 });
  let lock = await tryLock(root);
  const writeJson = (state, extra = {}) => {
    const file = path.join(run, 'hub.json');
    const tmp = `${file}.${process.pid}.tmp`;
    fs.writeFileSync(tmp, JSON.stringify({ v: 1, pid: process.pid, version: 'spike-nbhdjh', build: 'node-sea', protocol: 3, node: process.version, socket: SOCK, lock: lock && (lock.file || lock.address), started: STARTED, state, ...extra }, null, 2) + '\n', { mode: 0o600 });
    fs.renameSync(tmp, file);
  };
  const platform = require('@v2/platform');
  const SOCK = platform.hubSocket(home);
  const STARTED = Date.now();
  if (!lock) {
    // A v2 hub on its way out closes its socket first, so that "a job's tick at this moment starts
    // the next hub" (remote/hub.js stop()); its process, and so the lock, ends ~300 ms later.
    // While nobody answers on the socket, wait for the lock instead of giving up (w0mzyq: the
    // oracle's jobs-schedule.test.js found this). A live hub answering means: leave it be.
    for (const end = Date.now() + 10000; !lock && Date.now() < end;) {
      if (await answersNow(SOCK)) { break; }
      await new Promise((r) => setTimeout(r, 50));
      lock = await tryLock(root);
    }
  }
  if (!lock) {
    // Held means a live process (the OS frees it on any death): never touch its socket.
    if (await answersNow(SOCK)) {
      if (process.env.FAUSTIAND_TRACE) { fs.appendFileSync(process.env.FAUSTIAND_TRACE, `${process.pid} lock-busy\n`); }
      process.exit(0);
    }
    // The lock is held but nobody has answered for 10 s: a stuck hub. Say so; exit 3.
    console.error(`faustiand: the hub lock of ${root} is held but no hub answers on ${SOCK} (stuck hub?)`);
    if (process.env.FAUSTIAND_TRACE) { fs.appendFileSync(process.env.FAUSTIAND_TRACE, `${process.pid} lock-stuck\n`); }
    process.exit(3);
  }
  if (process.env.FAUSTIAND_TRACE) { fs.appendFileSync(process.env.FAUSTIAND_TRACE, `${process.pid} lock-held\n`); }
  writeJson('starting');
  // Only the lock holder clears a socket file left by a hub that died (the v2 hub would probe and
  // delete it, which two starters can race on).
  platform.clearStaleSocket(SOCK);
  process.on('exit', () => { try { const j = JSON.parse(fs.readFileSync(path.join(run, 'hub.json'), 'utf8')); if (j.pid === process.pid) { writeJson('stopping'); } } catch { /* gone */ } });
  process.argv = [exe, path.join(__dirname, 'hub.js')];
  require('@v2/remote/hub.js');
  // ready once the socket answers
  const net = require('net');
  const probe = () => new Promise((r) => { const s = net.connect(SOCK); s.once('connect', () => { s.destroy(); r(true); }); s.once('error', () => r(false)); });
  for (let i = 0; i < 400; i++) { if (await probe()) { writeJson('ready'); return; } await new Promise((r) => setTimeout(r, 25)); }
}

if (base === 'runner.js') { process.argv = [exe, path.join(__dirname, 'runner.js'), ...rest]; require('@v2/jobs/runner.js'); }
else if (base === 'tick.js') { process.argv = [exe, path.join(__dirname, 'tick.js'), ...rest]; require('@v2/jobs/tick.js'); }
else if (first && base !== 'hub.js' && /\.(c?js)$/.test(first) && fs.existsSync(first)) { runOnDisk(first, rest); }
else { hub().catch((err) => { console.error(err); process.exit(1); }); }
