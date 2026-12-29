// xbk5ff: a Faustian 2 hub or window never stops Faustian 3's hub. v3's real hub (crates/faustiand)
// runs in a scratch HOME, on the socket v2 uses; v2's own code meets it, at a commit with V2G-2
// (`extension/remote/owner.js`): its hub (`remote/hub.js`, under Node) and its window
// (`remote/client.js`, over v2's stand-in editor, `test/fakes.js`). Twice:
//   - beside v3, before any cutover: no owner.json (a hub that took the lock writes none,
//     crates/faustiand/tests/owner_file.rs);
//   - after a cutover: owner.json `app: faustian3`, written here (only v3's adoption writes it,
//     plan/08 §2.7 B.3, and no code adopts yet).
// Each time v3's hub is the same process after, holds its lock, keeps its socket and answers there.
// Nothing but the two hubs and v2's stand-in window is started, all in the scratch HOME.
// Run: node testing/v2-guard/real-hub-test.js <faustiand> <v2's extension folder>
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const BIN = path.resolve(process.argv[2] || '');
const V2 = path.resolve(process.argv[3] || '');
if (!fs.existsSync(BIN) || !fs.existsSync(path.join(V2, 'remote', 'owner.js'))) {
  console.error('usage: node testing/v2-guard/real-hub-test.js <faustiand> <v2 extension folder with remote/owner.js>');
  process.exit(2);
}
// A short path: a Unix socket's path has a limit of about 104 bytes on macOS.
const base = process.platform === 'win32' ? os.tmpdir() : '/tmp';
const HOME = fs.realpathSync.native(fs.mkdtempSync(path.join(base, 'fo-guard-')));
// v2's stand-in editor takes the home it finds when it is loaded.
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const fakes = require(path.join(V2, 'test', 'fakes'));
const DATA = path.join(HOME, '.faustian');
const OWNER = path.join(DATA, 'owner.json');
const LOCK = path.join(DATA, 'run', 'faustiand.lock');
const HUB_LOG = path.join(DATA, 'remote', 'hub.log');
const SOCK = fakes.SOCK;

let failed = 0;
const check = (name, ok, extra) => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${ok || extra === undefined ? '' : ` ${JSON.stringify(extra)}`}`); if (!ok) { failed++; } };
const hubJson = () => { try { return JSON.parse(fs.readFileSync(path.join(DATA, 'run', 'hub.json'), 'utf8')); } catch { return null; } };
const answers = () => new Promise((r) => { const s = net.connect(SOCK); s.once('connect', () => { s.destroy(); r(true); }); s.once('error', () => r(false)); });
/** Until `f` holds, at most `ms`: what it reads (a file the hub writes, a window's notices) has no event to wait on, so it is read again every 20 ms, as sea-handoff-test.js does. */
const until = async (f, ms) => { for (const end = Date.now() + ms; Date.now() < end;) { if (await f()) { return true; } await new Promise((r) => setTimeout(r, 20)); } return !!(await f()); };
/** A process's end: its exit code, or 'still running' after `ms`. */
const ended = (child, ms) => new Promise((resolve) => {
  if (child.exitCode !== null) { resolve(child.exitCode); return; }
  const timer = setTimeout(() => resolve('still running'), ms);
  child.on('exit', (code) => { clearTimeout(timer); resolve(code); });
});
const children = [];
process.on('exit', () => { for (const c of children) { try { c.kill(); } catch { /* gone */ } } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* still writing */ } });
const end = (win) => { for (const d of win.context.subscriptions) { try { d.dispose(); } catch { /* gone */ } } };
const v2Hub = () => spawn(process.execPath, [path.join(V2, 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', NODE_OPTIONS: '' }, stdio: 'ignore' });
const log = () => { try { return fs.readFileSync(HUB_LOG, 'utf8'); } catch { return ''; } };

// What v2's window (in this process) says on the hub's socket and hears there, line by line.
const wire = { sent: [], heard: [], waits: [] };
const lines = (into) => { let buf = ''; return (chunk) => { buf += chunk; let at; while ((at = buf.indexOf('\n')) >= 0) { let m = null; try { m = JSON.parse(buf.slice(0, at)); } catch { /* not a line of JSON */ } buf = buf.slice(at + 1); if (m) { into.push(m); for (const w of wire.waits.splice(0)) { w(); } } } }; };
for (const name of ['connect', 'createConnection']) {
  const orig = net[name];
  net[name] = function guarded(...args) {
    const s = orig.apply(this, args);
    const to = typeof args[0] === 'string' ? args[0] : args[0] && args[0].path;
    if (to === SOCK) {
      const write = s.write;
      const sent = lines(wire.sent);
      s.write = function recorded(chunk, ...rest) { sent(String(chunk)); return write.call(this, chunk, ...rest); };
      s.on('data', lines(wire.heard));
    }
    return s;
  };
}
/** Until v2's window heard `t` from the hub (each line it hears looks again), at most `ms`. */
const heard = (t, ms) => new Promise((resolve) => {
  const look = () => { if (wire.heard.some((m) => m.t === t)) { clearTimeout(timer); resolve(true); } else { wire.waits.push(look); } };
  const timer = setTimeout(() => resolve(false), ms);
  look();
});

(async () => {
  // v3's hub, with its data in the folder v2 uses.
  fs.mkdirSync(DATA, { recursive: true });
  const v3 = spawn(BIN, [], { env: { ...process.env, HOME, USERPROFILE: HOME, FAUSTIAN_HOME: DATA, FAUSTIAN_HUB_IDLE_MS: '600000' }, stdio: 'ignore' });
  children.push(v3);
  const up = await until(() => { const j = hubJson(); return j && j.state === 'ready' && j.pid === v3.pid; }, 30000);
  check("v3's hub comes up in the folder v2 uses", up, hubJson());
  if (!up) { process.exit(1); }
  const still = async (when) => {
    check(`${when}: v3's hub is still running`, v3.exitCode === null, { exit: v3.exitCode });
    const j = hubJson();
    check(`${when}: ...the same process, ready (hub.json)`, !!j && j.pid === v3.pid && j.state === 'ready', j);
    check(`${when}: ...holding its lock`, fs.existsSync(LOCK));
    check(`${when}: ...and answering on the socket`, await answers());
  };
  check('a hub that took the lock wrote no owner.json', !fs.existsSync(OWNER));

  // ---- beside v3, before a cutover (no owner.json)
  let h = v2Hub(); children.push(h);
  check("no owner.json: v2's hub.js finds a hub on the socket and ends (exit 0)", (await ended(h, 15000)) === 0);
  await still('after v2\'s hub.js');
  let win = await fakes.fakeWindow('Beside');
  // v3's hub says bye V3_OWNS to a v2 window (it serves no windows, plan/05-deep §2.6).
  check('no owner.json: the v2 window says hello on the socket and v3\'s hub says bye', await heard('bye', 10000), { sent: wire.sent.map((m) => m.t), heard: wire.heard });
  const bye = wire.heard.find((m) => m.t === 'bye') || {};
  check("...with V3_OWNS and the words for the window's user", bye.code === 'V3_OWNS' && /managed by Faustian 3/.test(bye.error || ''), bye);
  check('...and the window sent neither quit nor off', !wire.sent.some((m) => m.t === 'quit' || m.t === 'off'), wire.sent.map((m) => m.t));
  end(win);
  await still('after a v2 window');
  check('...and still no owner.json', !fs.existsSync(OWNER));

  // ---- after a cutover: owner.json says Faustian 3 owns the folder
  fs.writeFileSync(OWNER, JSON.stringify({ v: 1, app: 'faustian3', version: '3.0.0', since: '2028-03-01T10:00:00Z', slots: ['hub'], rollback_snapshot: null }));
  const said = wire.sent.length;
  win = await fakes.fakeWindow('Managed');
  check('owner.json: the v2 window says the data is managed by Faustian 3', await until(() => win.warnings.some((w) => /managed by Faustian 3/.test(w)), 10000), win.warnings);
  check('...and did not say a word on the socket', wire.sent.length === said, wire.sent.slice(said).map((m) => m.t));
  end(win);
  await still('after a managed v2 window');
  h = v2Hub(); children.push(h);
  check("owner.json: v2's hub.js does not start (exit 0)", (await ended(h, 15000)) === 0);
  check('...and says why in its log', /managed by Faustian 3: this hub does not start/.test(log()));
  await still('after a managed v2 hub.js');

  console.log(failed ? `${failed} failed` : 'all passed');
  process.exit(failed ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
