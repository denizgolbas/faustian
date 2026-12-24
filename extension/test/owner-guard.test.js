// V2G-2: a Faustian 2 window honours owner.json. When Faustian 3 owns the data folder
// (`~/.faustian/owner.json`, `app: 'faustian3'`, with run/faustiand.lock held), the window does not
// join, start, replace or stop a hub, says "managed by Faustian 3" with "Roll back…", and changes
// nothing. A stand-in protocol-4 hub (what Faustian 3's hub is) listens on the socket and records
// everything it is sent; real v2 windows (remote/client.js) over the editor's stand-in API are the
// other side. Also: the file's states (missing, v2, v3, unreadable, not JSON, another app), the
// welcome that arrives after owner.json appeared, the old behaviour when nobody owns the folder
// (an older hub is still replaced), and the real hub.js refusing to start under a Faustian 3 owner.
// Run: node test/owner-guard.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-owner-')));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
process.env.FAUSTIAN_TEST_HOOKS = '1'; // remote/client.js then exports standDownForTest (the second line of defence is reachable no other way)
const fakes = require('./fakes');
const { check, sleep, SOCK } = fakes;
const owner = require('../remote/owner');
const ROOT = path.join(__dirname, '..');
const DATA = path.join(HOME, '.faustian');
const OWNER = path.join(DATA, 'owner.json');
const LOCK = path.join(DATA, 'run', 'faustiand.lock');
const SNAP = path.join(DATA, 'backups', 'pre-v3-2028-03-01T10-00-00Z');

const v3 = (extra = {}) => JSON.stringify({ v: 1, app: 'faustian3', version: '3.0.0', since: '2028-03-01T10:00:00Z', slots: ['hub'], rollback_snapshot: 'backups/pre-v3-2028-03-01T10-00-00Z/', ...extra });
const features = ['mcp', 'projects', 'devices', 'docker', 'previews', 'jobs', 'machines'];
const clear = () => { fs.rmSync(OWNER, { force: true }); fs.rmSync(LOCK, { force: true }); };

/** A hub on the socket: `protocol`/`features` as it welcomes (a protocol-4 hub has neither v2's features nor its `built`), optionally after `delay` ms. */
function standInHub({ protocol = 4, feats = [], built = 0, delay = 0, before } = {}) {
  const hub = { got: [], conns: 0, sock: null };
  hub.server = net.createServer((s) => {
    hub.conns++; hub.sock = s;
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        let m; try { m = JSON.parse(buf.slice(0, at)); } catch { m = null; }
        buf = buf.slice(at + 1);
        if (!m) { continue; }
        hub.got.push(m);
        if (m.t === 'hello') {
          setTimeout(() => { if (before) { before(); } if (!s.destroyed) { s.write(JSON.stringify({ t: 'welcome', window: 'w1', protocol, features: feats, built }) + '\n'); } }, delay);
        }
      }
    });
    s.on('error', () => {});
  });
  fs.mkdirSync(path.dirname(SOCK), { recursive: true });
  fs.rmSync(SOCK, { force: true });
  return new Promise((resolve) => hub.server.listen(SOCK, () => resolve(hub)));
}
const close = (hub) => new Promise((r) => { if (hub.sock) { hub.sock.destroy(); } hub.server.close(() => r()); });
/** Ends a window (its hub connection and its reconnecting), so that it cannot start a hub of its own between two parts. */
const end = (win) => { for (const d of win.context.subscriptions) { try { d.dispose(); } catch { /* gone */ } } };
const told = (hub, ...kinds) => hub.got.filter((m) => kinds.includes(m.t));

(async () => {
  // ---- the file's states
  clear();
  fs.mkdirSync(path.join(DATA, 'run'), { recursive: true });
  check('no owner.json: none, nothing to stand down for', owner.read(DATA).state === 'none' && !owner.standsDown(owner.read(DATA)));
  fs.writeFileSync(OWNER, v3());
  check('app faustian3: v3, stands down (lock or not)', owner.read(DATA).state === 'v3' && owner.standsDown(owner.read(DATA)) && owner.read(DATA).lock === false);
  fs.writeFileSync(LOCK, '');
  check('the lock file is noted', owner.read(DATA).lock === true);
  fs.writeFileSync(OWNER, JSON.stringify({ v: 1, app: 'faustian2', version: '2.0.0' }));
  check('app faustian2 (handed back after a rollback): v2, does not stand down', owner.read(DATA).state === 'v2' && !owner.standsDown(owner.read(DATA)));
  for (const [what, text] of [['not JSON', '{ nope'], ['empty', ''], ['an array', '[]'], ['null', 'null'], ['another app', JSON.stringify({ app: 'faustian4' })], ['no app', '{}']]) {
    fs.writeFileSync(OWNER, text);
    check(`owner.json that is ${what}: unknown, stands down (fails safe)`, owner.read(DATA).state === 'unknown' && owner.standsDown(owner.read(DATA)));
  }
  fs.rmSync(OWNER); fs.mkdirSync(OWNER);
  check('owner.json that cannot be read (a folder): unknown, stands down', owner.read(DATA).state === 'unknown' && owner.standsDown(owner.read(DATA)));
  fs.rmdirSync(OWNER);
  fs.mkdirSync(SNAP, { recursive: true });
  fs.writeFileSync(OWNER, v3());
  check('the snapshot named in the file is found inside the data folder', owner.snapshotDir(DATA, owner.read(DATA)) === SNAP);
  fs.writeFileSync(OWNER, v3({ rollback_snapshot: '../../elsewhere' }));
  check('a snapshot path that steps out of the data folder is not used', owner.snapshotDir(DATA, owner.read(DATA)) === '');
  fs.writeFileSync(OWNER, v3({ rollback_snapshot: 'backups/missing/' }));
  check('a snapshot that is not there is not used', owner.snapshotDir(DATA, owner.read(DATA)) === '');

  // ---- Faustian 3 owns the folder and its protocol-4 hub holds the socket: the window leaves it alone
  fs.writeFileSync(OWNER, v3()); fs.writeFileSync(LOCK, '');
  let hub = await standInHub();
  let win = await fakes.fakeWindow('Guarded');
  await sleep(300);
  check('the window never joined the hub (no hello, no connection)', hub.conns === 0 && hub.got.length === 0, { conns: hub.conns, got: hub.got.map((m) => m.t) });
  check('no quit and no off was sent', told(hub, 'quit', 'off').length === 0);
  check('the notice says the data is managed by Faustian 3, with Roll back…', win.warnings.some((w) => /managed by Faustian 3/.test(w)), win.warnings);
  check('the notice is shown once, not at every retry', win.warnings.filter((w) => /managed by Faustian 3/.test(w)).length === 1);
  check('no hub process was started (the socket is the stand-in\'s)', hub.conns === 0 && fs.existsSync(SOCK));
  check('the window says no hub is there for the rest of the editor', win.remote.toHub({ t: 'status' }) === false && win.remote.toHub({ t: 'off' }) === false);
  win.remote.turnOff();
  await sleep(100);
  check('turning phone access off from the menu sends nothing either', hub.got.length === 0);
  end(win);
  end(win);
  await close(hub);

  // ---- the second line of defence: send() itself refuses quit and off once the window is managed.
  // The first line (leaving the hub) closes the connection, so only a stand-down that leaves it open
  // reaches send(): the welcome re-check and join() are tried above; here the stand-down is called by
  // itself over a live connection.
  clear();
  hub = await standInHub({ protocol: 99, feats: features, built: Date.now() + 1e9 });
  win = await fakes.fakeWindow('Control');
  await sleep(300);
  check('control: a window that is not managed, with a live hub, sends off when asked (the guard is not just a dead connection)', hub.got.some((m) => m.t === 'hello'));
  win.remote.turnOff();
  await sleep(150);
  check('control: ...and the off arrives', told(hub, 'off').length === 1, hub.got.map((m) => m.t));
  end(win);
  await close(hub);
  hub = await standInHub({ protocol: 99, feats: features, built: Date.now() + 1e9 });
  win = await fakes.fakeWindow('Second');
  await sleep(300);
  // The hook is test-only: a client loaded without the variable does not have it.
  const savedHooks = process.env.FAUSTIAN_TEST_HOOKS;
  delete process.env.FAUSTIAN_TEST_HOOKS;
  delete require.cache[require.resolve('../remote/client')];
  check('the test hook is not exported unless FAUSTIAN_TEST_HOOKS=1 was set when the client loaded', require('../remote/client').standDownForTest === undefined);
  process.env.FAUSTIAN_TEST_HOOKS = savedHooks;
  delete require.cache[require.resolve('../remote/client')];
  check('second line: the window is joined (live connection)', hub.got.some((m) => m.t === 'hello'));
  const seen = hub.got.length;
  win.remote.standDownForTest({ state: 'v3', owner: { app: 'faustian3' }, lock: true, snapshot: '' });
  win.remote.turnOff();
  win.remote.toHub({ t: 'quit' });
  await sleep(150);
  check('second line: managed, with the connection still open, turnOff() sends no off', told(hub, 'off').length === 0, hub.got.map((m) => m.t));
  check('second line: ...and nothing at all is sent after the stand-down', hub.got.length === seen, hub.got.slice(seen).map((m) => m.t));
  check('second line: ...and the notice is shown', win.warnings.some((w) => /managed by Faustian 3/.test(w)));
  end(win);
  await close(hub);

  // ---- "Roll back…" changes nothing: it shows the backup and says the steps
  fs.writeFileSync(OWNER, v3());
  const before = fs.readFileSync(OWNER, 'utf8');
  hub = await standInHub();
  const rolling = await fakes.fakeWindow('Roller', {}, { answer: (text, buttons) => buttons.find((b) => /Roll back/.test(b)) });
  await sleep(300);
  check('Roll back… shows the backup folder', rolling.executed.some(([id, uri]) => id === 'revealFileInOS' && uri.path === SNAP), rolling.executed);
  check('...and says the steps (modal), naming the folder', rolling.questions.some((q) => /restore the backup/.test(q) && q.includes(SNAP)), rolling.questions);
  check('...and changed nothing: owner.json and the backup are as they were', fs.readFileSync(OWNER, 'utf8') === before && fs.existsSync(SNAP));
  check('...and still no message reached the hub', hub.conns === 0);
  end(rolling);
  await close(hub);

  // ---- owner.json appears after the window joined (the welcome comes later): no quit, the window leaves
  clear();
  hub = await standInHub({ protocol: 4, feats: [], built: 0, delay: 400, before: () => { fs.writeFileSync(OWNER, v3()); fs.writeFileSync(LOCK, ''); } });
  win = await fakes.fakeWindow('Late');
  await sleep(1200);
  check('the window had joined (owner.json was not there yet)', hub.got.some((m) => m.t === 'hello'));
  check('a protocol-4 hub with none of v2\'s features is not sent quit or off once Faustian 3 owns the folder', told(hub, 'quit', 'off').length === 0, hub.got.map((m) => m.t));
  check('...and the notice is shown', win.warnings.some((w) => /managed by Faustian 3/.test(w)));
  end(win);
  await close(hub);

  // ---- nobody owns the folder: the old behaviour stays (an older hub is replaced)
  clear();
  hub = await standInHub({ protocol: 2, feats: [], built: 0 });
  win = await fakes.fakeWindow('Plain');
  await sleep(300);
  check('no owner.json: the window joins as before', hub.got.some((m) => m.t === 'hello'));
  check('...and still replaces a hub of an older protocol', told(hub, 'quit').length === 1, hub.got.map((m) => m.t));
  check('...with no managed notice', !win.warnings.some((w) => /managed by Faustian 3/.test(w)));
  end(win);
  await close(hub);

  // ---- owner.json handed back to Faustian 2 (a rollback): joins normally
  fs.writeFileSync(OWNER, JSON.stringify({ v: 1, app: 'faustian2', version: '2.0.0' }));
  hub = await standInHub({ protocol: 99, feats: features, built: Date.now() + 1e9 });
  win = await fakes.fakeWindow('Back');
  await sleep(200);
  check('owner.json with app faustian2: the window joins and nothing is replaced', hub.got.some((m) => m.t === 'hello') && told(hub, 'quit', 'off').length === 0);
  end(win);
  await close(hub);

  // ---- unreadable owner.json: stands down
  fs.writeFileSync(OWNER, '{ half');
  hub = await standInHub();
  const oddButtons = [];
  win = await fakes.fakeWindow('Odd', {}, { answer: (text, buttons) => { oddButtons.push(...buttons); } });
  await sleep(200);
  check('an owner.json that cannot be understood: no join, no quit, the notice', hub.conns === 0 && win.warnings.length === 1, win.warnings);
  check('...the notice says the file could not be read, with why, and not that Faustian 3 manages the data', /could not read ~\/\.faustian\/owner\.json \(not JSON\)/.test(win.warnings[0]) && !/managed by Faustian 3/.test(win.warnings[0]) && !/Roll back/.test(win.warnings[0]), win.warnings);
  check('...with no Roll back… button (nothing to roll back from)', oddButtons.length === 0, oddButtons);
  end(win);
  await close(hub);
  // The reasons, as owner.js tells them.
  fs.writeFileSync(OWNER, '[1,2]'); check('owner.json that is not an object: why says so', owner.read(DATA).why === 'not an object');
  fs.writeFileSync(OWNER, JSON.stringify({ app: 'other' })); check('owner.json of another app: why says so', owner.read(DATA).why === 'names another app');
  fs.rmSync(OWNER); fs.mkdirSync(OWNER); check('owner.json that is a folder: why is the error code', owner.read(DATA).state === 'unknown' && /^EISDIR/.test(owner.read(DATA).why), owner.read(DATA));
  fs.rmdirSync(OWNER);
  fs.writeFileSync(OWNER, v3()); check('a good v3 owner.json has no why', owner.read(DATA).why === '');
  // ...and a Faustian 3 owner still gets the managed notice, with the list of what is still written and Roll back…
  fs.writeFileSync(OWNER, v3());
  hub = await standInHub();
  win = await fakes.fakeWindow('Managed');
  await sleep(200);
  check('a Faustian 3 owner.json: the managed notice names what is still written', win.warnings.length === 1 && /managed by Faustian 3/.test(win.warnings[0]) && /still writes the usage records/.test(win.warnings[0]) && /downloaded adapters/.test(win.warnings[0]), win.warnings);
  end(win);
  await close(hub);

  // ---- the real hub.js does not start under a Faustian 3 owner
  fs.rmSync(SOCK, { force: true });
  fs.mkdirSync(path.join(DATA, 'remote'), { recursive: true });
  fs.writeFileSync(OWNER, v3()); fs.writeFileSync(LOCK, '');
  const code = await new Promise((resolve) => {
    const child = spawn(process.execPath, [path.join(ROOT, 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '1000' }, stdio: 'ignore' });
    const timer = setTimeout(() => { child.kill(); resolve('still running'); }, 8000);
    child.on('close', (c) => { clearTimeout(timer); resolve(c); });
  });
  check('hub.js exits at once when Faustian 3 owns the folder', code === 0, code);
  check('...and made no socket', !fs.existsSync(SOCK));
  const hubLog = path.join(DATA, 'remote', 'hub.log');
  check('...and said why in its log', fs.existsSync(hubLog) && /managed by Faustian 3/.test(fs.readFileSync(hubLog, 'utf8')));

  console.log(fakes.counts().failed ? `${fakes.counts().failed} failed` : 'all passed');
  fs.rmSync(HOME, { recursive: true, force: true });
  process.exit(fakes.counts().failed ? 1 : 0);
})().catch((error) => { console.log('FAIL', error && error.stack); process.exit(1); });

