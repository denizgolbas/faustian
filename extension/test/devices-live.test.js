// Devices end to end on a real simulator, through a real hub in a scratch home. It shuts the given
// simulator down and boots it again, installs an app, and finally lets the idle rule shut it down,
// so give it a throwaway simulator of your own, never one you use:
//
//   FAUSTIAN_TEST_DEVICE=<udid> FAUSTIAN_TEST_APP=/path/Tiny.app [FAUSTIAN_TEST_SCHEME=tiny]
//   [FAUSTIAN_TEST_EXPO=/path/to/expo-app] node test/devices-live.test.js
//
// Without FAUSTIAN_TEST_DEVICE it does nothing.
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn, execFileSync } = require('child_process');

const UDID = process.env.FAUSTIAN_TEST_DEVICE;
if (!UDID) { console.log('SKIP devices live test: set FAUSTIAN_TEST_DEVICE to a throwaway simulator'); process.exit(0); }
const APP = process.env.FAUSTIAN_TEST_APP;
const HOME = process.env.FAUSTIAN_TEST_HOME || fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-live-'));
const SOCK = require('../platform').hubSocket(HOME);

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, extra !== undefined ? extra : ''); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function fakeWindow() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, events: [], frames: [], replies: new Map(), n: 1, onFrame: null };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { resolve(w); }
        if (m.t === 'devEvent') { w.events.push(m); }
        if (m.t === 'devFrame' && w.onFrame) { w.onFrame(m); }
        if (m.t === 'devReply') { const done = w.replies.get(m.id); if (done) { w.replies.delete(m.id); done(m); } }
      }
    });
    s.on('connect', () => s.write(JSON.stringify({ t: 'hello', role: 'window', label: 'Live' }) + '\n'));
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    w.call = (op, args = {}, extra = {}) => new Promise((r) => { const id = w.n++; w.replies.set(id, r); w.send({ t: 'dev', id, op, args, ...extra }); });
  });
}

/** CPU seconds used so far by the processes whose command line matches. */
function cpuOf(match) {
  const out = execFileSync('ps', ['-axo', 'time=,command='], { encoding: 'utf8' });
  let total = 0;
  for (const line of out.split('\n')) {
    if (!match(line)) { continue; }
    const m = /^\s*(?:(\d+):)?(\d+):(\d+(?:\.\d+)?)/.exec(line);
    if (m) { total += (Number(m[1]) || 0) * 3600 + Number(m[2]) * 60 + Number(m[3]); }
  }
  return total;
}

async function main() {
  // A socket left by an earlier run of this test in the same home.
  require('../platform').clearStaleSocket(SOCK);
  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '3000', FAUSTIAN_DEVICES_IDLE_CHECK_MS: '1000' }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } });
  for (let i = 0; i < 50 && !require('../platform').hubUp(SOCK); i++) { await sleep(100); }
  const w = await fakeWindow();
  // No idle shutdown until the end of the test.
  w.send({ t: 'devConfig', config: { idleMinutes: 0, fps: 15 } });

  const list = await w.call('devices.list');
  const me = list.ok && list.data.find((d) => d.id === UDID);
  check('the test device is listed', !!me, list.error);
  if (!me) { process.exit(1); }
  if (me.state === 'booted') { await w.call('device.shutdown', { device: UDID }); }
  let t0 = Date.now();
  const booted = await w.call('device.boot', { device: UDID });
  check('boot through the hub waits until usable, marked as Faustian\'s', booted.ok && booted.data.state === 'booted' && booted.data.bootedByUs, `${Math.round((Date.now() - t0) / 1000)} s ${booted.error || ''}`);

  if (APP) {
    const inst = await w.call('app.install', { device: UDID, path: APP });
    check('install an .app', inst.ok && inst.data.bundle, inst.error || inst.data.bundle);
    const launched = await w.call('app.launch', { device: UDID, bundle: inst.data.bundle });
    check('launch it', launched.ok && launched.data.pid > 0, launched.error || launched.data.pid);
    const apps = await w.call('device.apps', { device: UDID });
    check('it is among the device\'s apps', apps.ok && apps.data.some((a) => a.bundle === inst.data.bundle));
    await sleep(1500);
  }

  // The live screen: frames from idb's MJPEG stream, one in flight.
  const frames = [];
  let first = 0;
  t0 = Date.now();
  w.onFrame = (m) => { if (!first) { first = Date.now() - t0; } frames.push({ at: Date.now(), bytes: m.jpeg.length * 0.75, seq: m.seq }); setImmediate(() => w.send({ t: 'devAck', device: UDID })); };
  const companionCpu0 = cpuOf((l) => l.includes('idb_companion') || l.includes('video-stream') || l.includes('CoreSimulatorService'));
  const hubCpu0 = cpuOf((l) => l.includes(path.join('remote', 'hub.js')));
  w.send({ t: 'devWatch', device: UDID, on: true });
  // A changing screen: the home screen's pages swiped back and forth, so frames are not all equal.
  await sleep(6000);
  await w.call('device.input', { device: UDID, action: 'home' });
  await sleep(1000);
  const mark = frames.length;
  const markAt = Date.now();
  for (let i = 0; i < 6; i++) { await w.call('device.input', { device: UDID, action: 'swipe', x: i % 2 ? 0.15 : 0.85, y: 0.5, x2: i % 2 ? 0.85 : 0.15, y2: 0.5 }); await sleep(300); }
  await sleep(1000);
  const streamSecs = (Date.now() - markAt) / 1000;
  const moving = (frames.length - mark) / streamSecs;
  const cpuStream = (cpuOf((l) => l.includes('idb_companion') || l.includes('video-stream') || l.includes('CoreSimulatorService')) - companionCpu0) + (cpuOf((l) => l.includes(path.join('remote', 'hub.js'))) - hubCpu0);
  const streamWall = (Date.now() - t0) / 1000;
  check('first frame arrives', first > 0, `${first} ms`);
  check('frames while the screen moves', moving > 3, `${moving.toFixed(1)} frames a second, ${frames.length} in all, about ${Math.round(frames.reduce((n, f) => n + f.bytes, 0) / frames.length / 1024)} KB each`);
  console.log(`INFO stream: ${cpuStream.toFixed(2)} CPU seconds in ${((Date.now() - t0) / 1000).toFixed(1)} s (idb, companion, hub)`);
  const tap = await w.call('device.input', { device: UDID, action: 'tap', x: 0.5, y: 0.5 });
  check('a tap through idb', tap.ok, tap.error);
  const home = await w.call('device.input', { device: UDID, action: 'home' });
  check('the home button', home.ok, home.error);

  const shot = await w.call('device.screenshot', { device: UDID });
  check('a screenshot from the live frames', shot.ok && fs.existsSync(shot.data.file) && shot.data.bytes > 1000, shot.error || shot.data.file);
  w.send({ t: 'devWatch', device: UDID, on: false });

  // For comparison: the old screenshot loop at its own rate, for the same time. CPU counts the
  // loop's simctl processes and the simulator service, as the stream's counted idb and the hub.
  const svc0 = cpuOf((l) => l.includes('CoreSimulatorService'));
  const file = path.join(HOME, 'loop.jpg');
  const timed = require('child_process').spawnSync('/usr/bin/time', ['-p', 'sh', '-c', `end=$(($(date +%s)+6)); n=0; while [ $(date +%s) -lt $end ]; do xcrun simctl io ${UDID} screenshot --type=jpeg ${file} >/dev/null 2>&1; n=$((n+1)); done; echo $n`], { encoding: 'utf8' });
  const n = Number(timed.stdout.trim());
  const user = Number((/user\s+([\d.]+)/.exec(timed.stderr) || [])[1]) || 0;
  const sys = Number((/sys\s+([\d.]+)/.exec(timed.stderr) || [])[1]) || 0;
  const loopCpu = user + sys + (cpuOf((l) => l.includes('CoreSimulatorService')) - svc0);
  console.log(`INFO screenshot loop: ${(n / 6).toFixed(1)} frames a second, ${loopCpu.toFixed(2)} CPU seconds in 6 s (${(loopCpu / 6).toFixed(2)} a second; the stream used ${(cpuStream / streamWall).toFixed(2)} a second)`);

  if (APP) {
    const scheme = process.env.FAUSTIAN_TEST_SCHEME || 'faustiantiny';
    await w.call('app.launch', { device: UDID, bundle: 'dev.faustian.tiny' });
    const url = await w.call('device.openUrl', { device: UDID, url: `${scheme}://orders/12` });
    check('a deep link', url.ok, url.error || (url.data.answeredPrompt ? 'iOS asked, and Faustian answered' : ''));
    const linked = await w.call('device.screenshot', { device: UDID });
    if (linked.ok) { console.log(`INFO screenshot after the deep link: ${linked.data.file}`); }
    const push = await w.call('device.push', { device: UDID, bundle: 'dev.faustian.tiny', payload: JSON.stringify({ aps: { alert: { title: 'Faustian', body: 'Live test' } } }) });
    check('a push notification', push.ok, push.error);
  }
  const dark = await w.call('device.appearance', { device: UDID, mode: 'dark' });
  check('dark appearance', dark.ok, dark.error);
  const loc = await w.call('device.location', { device: UDID, lat: 41.0082, lon: 28.9784 });
  check('a location', loc.ok, loc.error);
  const bar = await w.call('device.statusBar', { device: UDID });
  check('a clean status bar', bar.ok, bar.error);
  const rec = await w.call('device.record', { device: UDID, action: 'start' });
  check('recording starts', rec.ok && rec.data.recording, rec.error);
  await sleep(2500);
  const stop = await w.call('device.record', { device: UDID, action: 'stop' });
  check('recording stops with a finished file', stop.ok && fs.statSync(stop.data.file).size > 10000, stop.error || `${stop.data.file} ${fs.statSync(stop.data.file).size} bytes`);
  const after = await w.call('device.screenshot', { device: UDID });
  if (after.ok) { console.log(`INFO screenshot after the device actions: ${after.data.file}`); }
  await w.call('device.statusBar', { device: UDID, clear: true });
  await w.call('device.appearance', { device: UDID, mode: 'light' });
  await w.call('device.location', { device: UDID, clear: true });

  if (process.env.FAUSTIAN_TEST_EXPO) {
    const folder = process.env.FAUSTIAN_TEST_EXPO;
    t0 = Date.now();
    const run = await w.call('run.start', { folder, platform: 'ios', device: UDID });
    check('an Expo run starts', run.ok, run.error);
    let state = run.data;
    for (let i = 0; i < 600 && run.ok && !['running', 'failed'].includes(state.state); i++) { await sleep(1000); state = (await w.call('run.status', { run: run.data.id })).data; }
    check('the Expo Go run is running: Metro, Expo Go installed, the project opened', state.state === 'running', `${state.state} ${state.error || ''} in ${Math.round((Date.now() - t0) / 1000)} s, Metro on ${state.metroPort}`);
    await sleep(12000);
    const s2 = await w.call('device.screenshot', { device: UDID });
    if (s2.ok) { console.log(`INFO screenshot of the Expo app: ${s2.data.file}`); }
    const reload = await w.call('run.reload', { run: run.data.id });
    check('reload through Metro', reload.ok, reload.error);
    const logs = await w.call('app.logs', { run: run.data.id, filter: 'metro' });
    check('the run\'s log has Metro\'s lines', logs.ok && logs.data.lines.length > 0, logs.ok ? `${logs.data.lines.length} lines` : logs.error);
    const stopped = await w.call('run.stop', { run: run.data.id });
    check('the run stops', stopped.ok && stopped.data.state === 'stopped');
    const metro = await w.call('runs.list');
    check('Metro stays a while after the run, for the next one', metro.ok && metro.data.metro.length === 1);
  }

  // Idle shutdown: Faustian booted it, nothing uses it, so it is shut down.
  w.send({ t: 'devConfig', config: { idleMinutes: 0.05 } });
  t0 = Date.now();
  let gone = false;
  for (let i = 0; i < 40 && !gone; i++) {
    await sleep(1000);
    const l = await w.call('devices.list', { platform: 'ios' });
    gone = l.ok && l.data.find((d) => d.id === UDID).state === 'shutdown';
  }
  check('idle shutdown of the device Faustian booted', gone, `${Math.round((Date.now() - t0) / 1000)} s`);
  check('a notice says so', w.events.some((e) => e.kind === 'notice' && e.key === 'devIdleShutdown'));
  const others = (await w.call('devices.list', { state: 'booted' })).data || [];
  console.log(`INFO still running (not Faustian's, untouched): ${others.map((d) => d.name).join(', ') || 'none'}`);
  w.s.end();
  await sleep(500);
  console.log(`\ndevices live: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
