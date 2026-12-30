// xbk5ff: a Faustian 2 hub or window never stops Faustian 3's hub. v3's real hub (crates/faustiand)
// runs in a scratch HOME, on the socket v2 uses; v2's own code meets it, at a commit with V2G-2
// (`extension/remote/owner.js`): its hub (`remote/hub.js`, under Node) and its window
// (`remote/client.js`, over v2's stand-in editor, `test/fakes.js`). Twice:
//   - beside v3, before any cutover: no owner.json (a hub that took the lock writes none,
//     crates/faustiand/tests/owner_file.rs);
//   - after a cutover: owner.json `app: faustian3`, written here (only v3's adoption writes it,
//     plan/08 §2.7 B.3, and no code adopts yet).
// Each time v3's hub is the same process after, holds its lock, keeps its socket and answers a call
// there. Nothing but the two hubs and v2's stand-in window is started, all in the scratch HOME, and
// every process the test started has ended when it ends.
// v2's tree is the one pin.json names (its commit, and the SHA-256 of the files this test runs);
// CI checks that commit out (.github/workflows/oracle.yml, job v2-guard).
// Run: node testing/v2-guard/real-hub-test.js <faustiand> <v2's extension folder>
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const crypto = require('crypto');
const { spawn } = require('child_process');

// On Windows the hub is faustiand.exe; the name without it is taken too.
const given = path.resolve(process.argv[2] || '');
const BIN = process.platform === 'win32' && !fs.existsSync(given) && fs.existsSync(`${given}.exe`) ? `${given}.exe` : given;
const V2 = path.resolve(process.argv[3] || '');
if (!fs.existsSync(BIN) || !fs.existsSync(path.join(V2, 'remote', 'owner.js'))) {
  console.error('usage: node testing/v2-guard/real-hub-test.js <faustiand> <v2 extension folder with remote/owner.js>');
  process.exit(2);
}
// v2's tree is the pinned one: each file it runs is as at that commit. CRLF is read as LF, so a
// Windows checkout (core.autocrlf) hashes as the commit does (as the oracle's manifest reads it).
const PIN = require('./pin.json');
const lf = (buf) => Buffer.from(buf.toString('latin1').replace(/\r\n/g, '\n'), 'latin1');
const changed = Object.entries(PIN.files).filter(([f, sum]) => {
  try { return crypto.createHash('sha256').update(lf(fs.readFileSync(path.join(V2, f)))).digest('hex') !== sum; } catch { return true; }
});
if (changed.length) {
  console.error(`v2's tree is not ${PIN.v2_commit}: ${changed.map(([f]) => f).join(', ')} differ`);
  process.exit(2);
}
// A short path: a Unix socket's path has a limit of about 104 bytes on macOS.
const base = fs.realpathSync.native(process.platform === 'win32' ? os.tmpdir() : '/tmp');
const REAL_HOME = fs.realpathSync.native(os.homedir());
const HOME = fs.realpathSync.native(fs.mkdtempSync(path.join(base, 'fo-guard-')));
// The scratch HOME is a new folder in the temporary one, and neither the real home nor inside it
// (unless the temporary folder itself is) nor holding it: no path of the test reaches ~/.faustian.
// Windows paths are compared without case, as the file system does.
const folded = (p) => (process.platform === 'win32' ? p.toLowerCase() : p);
const inside = (a, b) => folded(a) === folded(b) || folded(a).startsWith(folded(b) + path.sep);
if (!inside(HOME, base) || inside(base, HOME) || inside(REAL_HOME, HOME) || (inside(HOME, REAL_HOME) && !inside(base, REAL_HOME))) {
  console.error(`the scratch HOME ${HOME} is not a scratch folder (real home ${REAL_HOME})`);
  process.exit(2);
}
// v2's stand-in editor takes the home it finds when it is loaded.
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const fakes = require(path.join(V2, 'test', 'fakes'));
const DATA = path.join(HOME, '.faustian');
const OWNER = path.join(DATA, 'owner.json');
const LOCK = path.join(DATA, 'run', 'faustiand.lock');
const HUB_LOG = path.join(DATA, 'remote', 'hub.log');
const SOCK = fakes.SOCK;

// On Windows the hub is a named pipe, outside the file system; its name hashes the home, so the
// scratch HOME's pipe is its own and not the real home's (v3's hub takes the same one: its data
// root is the default one of that home, faustian-link discover.rs).
const platform = require(path.join(V2, 'platform'));
const ownSock = process.platform === 'win32'
  ? SOCK === platform.hubSocket(HOME) && SOCK !== platform.hubSocket(REAL_HOME)
  : inside(SOCK, HOME);
if (inside(DATA, path.join(REAL_HOME, '.faustian')) || !ownSock) {
  console.error(`the data folder or the socket is not in the scratch HOME: ${SOCK}`);
  process.exit(2);
}

let failed = 0;
const check = (name, ok, extra) => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${ok || extra === undefined ? '' : ` ${JSON.stringify(extra)}`}`); if (!ok) { failed++; } };
const hubJson = () => { try { return JSON.parse(fs.readFileSync(path.join(DATA, 'run', 'hub.json'), 'utf8')); } catch { return null; } };
// (Kept before the window's socket is watched below: the test's own calls are not the window's.)
const rawConnect = net.connect;
/**
 * A call to v3's hub on its socket, as a local client of its own (`role: cli`, the cookie's answer
 * to the welcome's nonce, crates/faustian-link/src/auth.rs): the call's result, or why there is none.
 */
const call = (op) => new Promise((resolve) => {
  const s = rawConnect(SOCK);
  const name = 'v2-guard';
  let buf = '';
  const done = (r) => { clearTimeout(timer); s.destroy(); resolve(r); };
  const timer = setTimeout(() => done({ error: 'no answer in 10 s' }), 10000);
  s.on('error', (e) => done({ error: e.message }));
  s.on('connect', () => s.write(JSON.stringify({ t: 'hello', role: 'cli', protocol: 4, client: { name } }) + '\n'));
  s.on('data', (chunk) => {
    buf += chunk;
    let at;
    while ((at = buf.indexOf('\n')) >= 0) {
      let m = null; try { m = JSON.parse(buf.slice(0, at)); } catch { /* not JSON */ }
      buf = buf.slice(at + 1);
      if (!m) { continue; }
      if (m.t === 'welcome') {
        if (m.nonce) {
          const cookie = fs.readFileSync(path.join(DATA, 'remote', 'local.cookie'));
          s.write(JSON.stringify({ t: 'auth', mac: crypto.createHmac('sha256', cookie).update(m.nonce).update(name).digest('hex') }) + '\n');
        }
        s.write(JSON.stringify({ t: 'call', id: 1, op }) + '\n');
      } else if (m.t === 'result' && m.id === 1) { done(m); } else if (m.t === 'bye') { done({ error: `bye ${m.code}` }); }
    }
  });
});
/** Every file under the data folder with its SHA-256, but those v3's hub keeps writing itself. */
const OWN = [path.join('remote', 'hub.log'), 'run', 'logs'];
const files = (dir = DATA, into = {}) => {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    const rel = path.relative(DATA, p);
    if (OWN.some((o) => inside(rel, o))) { continue; }
    if (e.isDirectory()) { files(p, into); } else if (e.isFile()) { into[rel] = crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex'); }
  }
  return into;
};
const diff = (a, b) => [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((k) => a[k] !== b[k]);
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
  // v3's hub, with its data in the folder v2 uses. Its idle time is an argument (faustiand
  // reads no FAUSTIAN_HUB_IDLE_MS): without one it ends 30 s after its last client.
  fs.mkdirSync(DATA, { recursive: true });
  const v3 = spawn(BIN, ['--idle-ms', '600000'], { env: { ...process.env, HOME, USERPROFILE: HOME, FAUSTIAN_HOME: DATA }, stdio: 'ignore' });
  children.push(v3);
  const up = await until(() => { const j = hubJson(); return j && j.state === 'ready' && j.pid === v3.pid; }, 30000);
  check("v3's hub comes up in the folder v2 uses", up, hubJson());
  if (!up) { process.exit(1); }
  // On Windows a Preview hub (P1-P3, faustian-hub-life paths.rs CHANNEL) listens on its own
  // '-preview' pipe, not v2's: v2 finding v3's hub there is the Stable channel's guarantee.
  const at = hubJson().socket;
  if (process.platform === 'win32' && at !== SOCK && /^\\\\\.\\pipe\\faustian-preview-hub-/i.test(at)) {
    console.log(`SKIP Preview pipe is '-preview' suffixed by design (plan/13); v2 discovery is a Stable-channel guarantee (v3's hub: ${at}, v2's: ${SOCK})`);
    process.exit(0);
  }
  const still = async (when) => {
    check(`${when}: v3's hub is still running`, v3.exitCode === null, { exit: v3.exitCode });
    const j = hubJson();
    check(`${when}: ...the same process, ready (hub.json)`, !!j && j.pid === v3.pid && j.state === 'ready', j);
    check(`${when}: ...holding its lock`, fs.existsSync(LOCK));
    const who = await call('whoami');
    check(`${when}: ...and answering a call on its socket (whoami)`, who.ok === true, who);
  };
  check('a hub that took the lock wrote no owner.json', !fs.existsSync(OWNER));

  // ---- beside v3, before a cutover (no owner.json)
  let h = v2Hub(); children.push(h);
  check("no owner.json: v2's hub.js starts, finds a hub on the socket and ends (exit 0)", (await ended(h, 15000)) === 0);
  check("...saying another hub is running (its log)", /another hub is running/.test(log()));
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
  const before = files();
  win = await fakes.fakeWindow('Managed');
  check('owner.json: the v2 window says the data is managed by Faustian 3', await until(() => win.warnings.some((w) => /managed by Faustian 3/.test(w)), 10000), win.warnings);
  check('...and did not say a word on the socket', wire.sent.length === said, wire.sent.slice(said).map((m) => m.t));
  end(win);
  check('...and wrote nothing in the data folder (but what v3\'s hub keeps writing)', diff(before, files()).length === 0, diff(before, files()));
  await still('after a managed v2 window');
  h = v2Hub(); children.push(h);
  check("owner.json: v2's hub.js does not start (exit 0)", (await ended(h, 15000)) === 0);
  check('...and says why in its log', /managed by Faustian 3: this hub does not start/.test(log()));
  await still('after a managed v2 hub.js');

  // v3's hub is stopped as the app stops it (a call), and every process the test started ends.
  const stop = await call('hub.stop');
  check("v3's hub stops when asked", stop.ok === true && (await ended(v3, 15000)) !== 'still running', stop);
  const left = children.filter((c) => c.exitCode === null && c.signalCode === null).map((c) => c.pid);
  // ...and none that v2's window started on its own (a hub.js it spawns detached, remote/client.js join).
  // Windows has no ps: each process's command line comes from WMI (CIM), compared without case.
  const ps = process.platform === 'win32'
    ? require('child_process').execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command',
      'Get-CimInstance Win32_Process | ForEach-Object { "$($_.ProcessId) $($_.CommandLine)" }'], { encoding: 'utf8' })
    : require('child_process').execFileSync('ps', ['-A', '-o', 'pid=,command='], { encoding: 'utf8' });
  for (const line of ps.split(/\r?\n/)) {
    if (folded(line).includes(folded(path.join(V2, 'remote', 'hub.js'))) || folded(line).includes(folded(HOME))) { left.push(line.trim()); }
  }
  check('no process the test started is left', left.length === 0, left);
  console.log(failed ? `${failed} failed` : 'all passed');
  process.exit(failed ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
