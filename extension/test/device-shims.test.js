// Devices in the preview (faustian.devices.inPreview), without a simulator: the shims run for real
// in a scratch folder with fake "real" tools and a fake hub call, so what they swallow, change and
// pass on is seen exactly; the device service's attribution (which chat sees which device, waiting
// for a boot, the device booted last); and the window watch with fake processes.
// Run: node test/device-shims.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-shims-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const shims = require('../devices/shims');
const windows = require('../devices/windows');
const service = require('../devices/service');
const surfaceCli = require('../devices/surface');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ---------------------------------------------------------------- the shims, run

const DIR = path.join(HOME, 'shims');
const FAKES = path.join(HOME, 'fakes');
const LOG = path.join(HOME, 'calls.log');
fs.mkdirSync(FAKES, { recursive: true });

/** A fake tool: writes its name and arguments (one per line, between markers) to the log. */
function fake(name, extra = '') {
  const file = path.join(FAKES, name);
  // A file per call (the hub call runs at the same moment, in the background).
  fs.writeFileSync(file, `#!/bin/sh\nout="REAL ${name}\n"; for a in "$@"; do out="$out[$a]\n"; done; printf "%bEND\\n" "$out" > ${JSON.stringify(LOG)}.$$\n${extra}exit 0\n`, { mode: 0o755 });
  return file;
}
const real = { open: fake('open'), osascript: fake('osascript'), xcrun: fake('xcrun', '[ -n "$FAIL" ] && exit 3\n') };
const emulator = fake('emulator');
// The hub call: the fake "node" is sh, and surface.js a script logging its arguments and the chat.
const surface = path.join(FAKES, 'surface.sh');
fs.writeFileSync(surface, `#!/bin/sh\nout="SURFACE chat=$FAUSTIAN_CHAT node=$ELECTRON_RUN_AS_NODE\n"; for a in "$@"; do out="$out[$a]\n"; done; printf "%bEND\\n" "$out" > ${JSON.stringify(LOG)}.$$\n`, { mode: 0o755 });

function install(on) { return shims.install({ dir: DIR, on, node: '/bin/sh', surface, emulator, real }); }

/** Runs a shim; resolves with its exit code, its output and the log it made (the hub call is in the background). */
async function run(name, args, env = {}) {
  for (const n of fs.readdirSync(HOME)) { if (n.startsWith('calls.log.')) { fs.unlinkSync(path.join(HOME, n)); } }
  const r = spawnSync(path.join(DIR, name), args, { env: { PATH: '/usr/bin:/bin', FAUSTIAN_CHAT: 'chat-1', ...env }, encoding: 'utf8' });
  await sleep(400);
  const log = fs.readdirSync(HOME).filter((n) => n.startsWith('calls.log.')).map((n) => fs.readFileSync(path.join(HOME, n), 'utf8')).join('');
  const calls = log.split('END\n').filter(Boolean).map((block) => { const lines = block.trim().split('\n'); return { head: lines[0], args: lines.slice(1).map((l) => l.replace(/^\[|\]$/g, '')) }; });
  return { code: r.status, out: r.stdout, real: calls.filter((c) => c.head.startsWith('REAL')), surface: calls.filter((c) => c.head.startsWith('SURFACE')) };
}
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

function testScripts() {
  const mac = shims.scripts({ dir: DIR, node: 'n', surface: 's', emulator: '/sdk/emulator/emulator' }, 'darwin');
  check('macOS: open, osascript, xcrun and emulator', same(Object.keys(mac).sort(), ['emulator', 'open', 'osascript', 'xcrun']));
  const linux = shims.scripts({ dir: DIR, node: 'n', surface: 's', emulator: '/sdk/emulator/emulator' }, 'linux');
  check('Linux: the emulator only', same(Object.keys(linux), ['emulator']));
  check('no SDK: no emulator shim', !('emulator' in shims.scripts({ dir: DIR, node: 'n', surface: 's' }, 'linux')));
  check('Windows: none', Object.keys(shims.scripts({ dir: DIR, node: 'n', surface: 's', emulator: 'e' }, 'win32')).length === 0);
  check('paths with quotes are quoted for sh', /REAL='\/a'\\''b'/.test(shims.scripts({ dir: DIR, node: 'n', surface: 's', emulator: "/a'b" }, 'linux').emulator));
  const s = surfaceCli.parse(['--platform', 'ios', '--device', 'U-1', '--why', 'open']);
  check('surface.js reads its arguments', s.platform === 'ios' && s.device === 'U-1' && s.why === 'open');
}

async function testShims() {
  if (process.platform === 'win32') { return; }
  const dir = install(true);
  check('install gives the folder for the PATH', dir === DIR && shims.pathDir(DIR) === DIR);
  check('the shims are executable', (fs.statSync(path.join(DIR, 'emulator')).mode & 0o111) !== 0);
  check('PATH: the shims come first, once', shims.prependTo(['/usr/bin', DIR, '/bin'].join(path.delimiter), DIR) === [DIR, '/usr/bin', '/bin'].join(path.delimiter));
  if (process.platform === 'darwin') {
    // open
    let r = await run('open', ['-a', 'Simulator', '--args', '-CurrentDeviceUDID', 'AAAA-1']);
    check('open -a Simulator (Expo): swallowed', r.code === 0 && r.real.length === 0, JSON.stringify(r));
    check('… and the hub is asked to show that device, for the chat', r.surface.length === 1 && same(r.surface[0].args, ['--platform', 'ios', '--why', 'open', '--device', 'AAAA-1']) && /chat=chat-1 node=1/.test(r.surface[0].head), JSON.stringify(r.surface));
    r = await run('open', ['/Applications/Xcode.app/Contents/Developer/Applications/Simulator.app', '--args', '-CurrentDeviceUDID', 'BBBB-2']);
    check('open <Xcode>/Simulator.app (React Native): swallowed', r.code === 0 && r.real.length === 0 && r.surface.length === 1 && r.surface[0].args.includes('BBBB-2'), JSON.stringify(r));
    r = await run('open', ['-b', 'com.apple.iphonesimulator']);
    check('open -b com.apple.iphonesimulator: swallowed, no device named', r.real.length === 0 && same(r.surface[0] && r.surface[0].args, ['--platform', 'ios', '--why', 'open']), JSON.stringify(r));
    r = await run('open', ['-a', '/Applications/Xcode.app/Contents/Developer/Applications/Simulator.app']);
    check('open -a <path>/Simulator.app: swallowed', r.real.length === 0 && r.surface.length === 1);
    r = await run('open', ['https://example.com/a b?c=d', 'notes file.txt']);
    check('open of anything else: passed on unchanged (spaces kept)', r.code === 0 && r.surface.length === 0 && same(r.real[0] && r.real[0].args, ['https://example.com/a b?c=d', 'notes file.txt']), JSON.stringify(r));
    r = await run('open', ['-a', 'Safari', 'Simulator.txt']);
    check('open -a Safari: passed on', r.real.length === 1 && r.surface.length === 0);
    // osascript
    r = await run('osascript', ['-e', 'tell app "System Events" to count processes whose name is "Simulator"']);
    check('osascript: Expo\'s "is Simulator running?" is answered yes', r.code === 0 && r.out.trim() === '1' && r.real.length === 0, JSON.stringify(r));
    r = await run('osascript', ['-e', 'tell application "Simulator" to activate']);
    check('osascript: Simulator activate is swallowed and shown instead', r.code === 0 && r.real.length === 0 && r.surface.length === 1 && r.surface[0].args.includes('activate'), JSON.stringify(r));
    r = await run('osascript', ['-e', 'tell application "Simulator" to quit']);
    check('osascript: quitting Simulator is passed on', r.real.length === 1 && r.surface.length === 0);
    r = await run('osascript', ['-e', 'display notification "done"', '-e', 'return 1']);
    check('osascript: anything else is passed on with every argument', r.real.length === 1 && same(r.real[0].args, ['-e', 'display notification "done"', '-e', 'return 1']));
    r = await run('osascript', ['-e', `tell application "System Events"\n set frontmost of the first process whose unix id is ${process.pid} to true\nend tell`]);
    check('osascript: bringing a process that is not an emulator to the front is passed on', r.real.length === 1);
    // xcrun
    r = await run('xcrun', ['simctl', 'boot', 'CCCC-3']);
    check('xcrun simctl boot: booted for real, then shown', r.code === 0 && r.real.length === 1 && same(r.real[0].args, ['simctl', 'boot', 'CCCC-3']) && r.surface.length === 1 && r.surface[0].args.includes('CCCC-3'), JSON.stringify(r));
    r = await run('xcrun', ['simctl', 'boot', 'CCCC-3'], { FAIL: '1' });
    check('xcrun simctl boot that fails: its exit code, nothing shown', r.code === 3 && r.surface.length === 0, JSON.stringify(r));
    r = await run('xcrun', ['simctl', 'list', 'devices', '-j']);
    check('xcrun: everything else passed on, nothing shown', r.real.length === 1 && r.surface.length === 0);
  }
  // emulator (macOS and Linux)
  let r = await run('emulator', ['-list-avds']);
  check('emulator -list-avds: passed on unchanged', r.real.length === 1 && same(r.real[0].args, ['-list-avds']) && r.surface.length === 0, JSON.stringify(r));
  r = await run('emulator', ['@Pixel_9']);
  check('emulator @AVD (Expo): started with -no-window', r.real.length === 1 && same(r.real[0].args, ['-no-window', '@Pixel_9']), JSON.stringify(r));
  check('… and shown for the chat once it boots', r.surface.length === 1 && same(r.surface[0].args, ['--platform', 'android', '--why', 'emulator', '--device', 'Pixel_9']));
  r = await run('emulator', ['-avd', 'Pixel_9', '-no-window', '-port', '5560']);
  check('emulator already headless: unchanged', same(r.real[0].args, ['-avd', 'Pixel_9', '-no-window', '-port', '5560']) && r.surface[0].args.includes('Pixel_9'));
  r = await run('emulator', ['-avd', 'Pixel_9', '-qemu', '-no-window']);
  check('emulator: -no-window after -qemu is qemu\'s, not the emulator\'s', same(r.real[0].args, ['-no-window', '-avd', 'Pixel_9', '-qemu', '-no-window']), JSON.stringify(r.real));
  r = await run('emulator', ['@Pixel_9'], { ANDROID_HOME: path.join(HOME, 'nosdk') });
  check('emulator: an ANDROID_HOME without an emulator falls back to the one found', r.real.length === 1);
  r = await run('emulator', ['@Pixel_9'], { FAUSTIAN_SHIM_QUIET: '1' });
  check('Faustian\'s own runs: headless, and no second card (quiet)', same(r.real[0].args, ['-no-window', '@Pixel_9']) && r.surface.length === 0);

  // Off: everything passes, and a new session gets no shims on its PATH.
  install(false);
  check('off: no folder for new sessions\' PATH', shims.pathDir(DIR) === '' && shims.prependTo('/usr/bin:/bin', shims.pathDir(DIR)) === '/usr/bin:/bin');
  r = await run('emulator', ['@Pixel_9']);
  check('off: the emulator opens its window as before', same(r.real[0].args, ['@Pixel_9']) && r.surface.length === 0);
  if (process.platform === 'darwin') {
    r = await run('open', ['-a', 'Simulator']);
    check('off: open -a Simulator opens Simulator', r.real.length === 1 && same(r.real[0].args, ['-a', 'Simulator']) && r.surface.length === 0);
    r = await run('osascript', ['-e', 'tell app "System Events" to count processes whose name is "Simulator"']);
    check('off: osascript asks for real', r.real.length === 1 && r.out === '');
  }
  install(true);
  check('on again', shims.pathDir(DIR) === DIR);
  // An agent's session: the shims of this home come first on its PATH (core/agents.js).
  shims.install({ on: true, node: '/bin/sh', surface, emulator, real });
  process.env.FAUSTIAN_TEST_AGENT = 'stub.js';
  const agents = require('../core/agents');
  const cmd = agents.commandFor({ tool: 'claude', isDefault: true });
  check('an agent\'s PATH starts with the shims', cmd.env.PATH.split(path.delimiter)[0] === shims.DIR() && cmd.env.PATH.includes(agents.PATH_VALUE), cmd.env.PATH.slice(0, 120));
  shims.install({ on: false, node: '/bin/sh', surface, emulator, real });
  check('off: an agent\'s PATH is the usual one', agents.commandFor({ tool: 'claude', isDefault: true }).env.PATH === agents.PATH_VALUE);
  delete process.env.FAUSTIAN_TEST_AGENT;
  // An SDK that went away: its shim goes too, so `emulator` is not found instead of failing.
  shims.install({ dir: DIR, on: true, node: '/bin/sh', surface, real });
  check('no SDK any more: the emulator shim is removed', !fs.existsSync(path.join(DIR, 'emulator')));
}

// ---------------------------------------------------------------- the service: who sees which device

function fakeIos(devs) {
  return {
    list: async () => ({ devices: devs.map((d) => ({ ...d })), runtimes: [] }),
    front: () => {},
  };
}
const dev = (udid, name, state, lastBootedAt = '') => ({ udid, name, platform: 'ios', kind: 'simulator', runtime: 'iOS 26.5', state, available: true, lastBootedAt });

async function testAttribution() {
  const devs = [dev('U1', 'iPhone 17', 'booted', '2026-12-23T10:00:00Z'), dev('U2', 'iPhone 17 Pro', 'shutdown'), dev('U3', 'iPhone 17e', 'booted', '2026-12-23T11:00:00Z')];
  const events = [];
  process.env.FAUSTIAN_SURFACE_EVERY_MS = '50';
  const svc = service.create({ log: () => {}, emit: (m) => events.push(m), toViewer: () => {}, confirm: async () => false, ios: fakeIos(devs), android: null });
  const shows = () => events.filter((e) => e.kind === 'show');
  let r = await svc.call('device.surface', { platform: 'ios', device: 'U1', why: 'open' }, { from: 'client', chat: 'chat-A' });
  check('a running device named by the command is shown at once, for its chat', r.shown.length === 1 && shows().length === 1 && shows()[0].chat === 'chat-A' && shows()[0].device.id === 'U1', JSON.stringify(events.slice(-1)));
  await svc.call('device.surface', { platform: 'ios', device: 'U1', why: 'activate' }, { from: 'client', chat: 'chat-A' });
  check('the same device for the same chat is not shown twice in a row', shows().length === 1);
  await svc.call('device.surface', { platform: 'ios', device: 'U1' }, { from: 'client', chat: 'chat-B' });
  check('another chat asking for it gets it too', shows().length === 2 && shows()[1].chat === 'chat-B');
  r = await svc.call('device.surface', { platform: 'ios', device: 'iPhone 17 Pro', why: 'emulator' }, { from: 'client', chat: 'chat-C' });
  check('a device still booting: the wish waits', r.shown.length === 0 && r.waiting === 1);
  devs[1].state = 'booted';
  await sleep(300);
  check('… and it is shown once it runs, for the chat that asked', shows().length === 3 && shows()[2].device.id === 'U2' && shows()[2].chat === 'chat-C', JSON.stringify(shows()));
  await svc.call('device.surface', { platform: 'ios', why: 'open' }, { from: 'client', chat: 'chat-D' });
  check('no device named (open -a Simulator): the one booted last', shows().length === 4 && shows()[3].device.id === 'U3', JSON.stringify(shows()[3]));
  // Expo: `xcrun simctl boot U1`, then `osascript … activate` (no device): that means U1, not the newest.
  await svc.call('device.surface', { platform: 'ios', device: 'U1', why: 'boot' }, { from: 'client', chat: 'chat-E' });
  await svc.call('device.surface', { platform: 'ios', why: 'activate' }, { from: 'client', chat: 'chat-E' });
  check('a command without a device after one with it, in the same chat: that device', shows().filter((e) => e.chat === 'chat-E').every((e) => e.device.id === 'U1') && shows().filter((e) => e.chat === 'chat-E').length === 1, JSON.stringify(shows().slice(-2)));
  await svc.call('device.surface', { platform: 'ios', why: 'open' }, { from: 'client' });
  check('a terminal\'s command: no chat, for the focused window', shows().length === 6 && shows()[5].chat === '' && shows()[5].device.id === 'U3', JSON.stringify(shows().slice(-1)));
  svc.close();
}

// ---------------------------------------------------------------- the window watch

async function testWindows() {
  const ps = `  101 /Applications/Xcode.app/Contents/Developer/Applications/Simulator.app/Contents/MacOS/Simulator
  202 /Users/x/Library/Android/sdk/emulator/qemu/darwin-aarch64/qemu-system-aarch64
  203 /Users/x/Library/Android/sdk/emulator/qemu/darwin-aarch64/qemu-system-aarch64-headless
  204 /Users/x/Library/Android/sdk/emulator/qemu/darwin-aarch64/qemu-system-aarch64
  300 /bin/zsh`;
  const p = windows.parseProcesses(ps);
  check('watch: Simulator.app and the emulators with a window are found; headless ones are not', same(p.simulators, [101]) && same(p.emulators, [202, 204]), JSON.stringify(p));
  const o = windows.emulatorOrigin('/sdk/qemu-system-aarch64 -avd Pixel_9 -port 5554 PATH=/x FAUSTIAN_CHAT=chat-9 HOME=/h');
  check('watch: an emulator\'s AVD and chat from its arguments and environment', o.avd === 'Pixel_9' && o.chat === 'chat-9' && o.faustian, JSON.stringify(o));
  check('watch: one started from a Faustian terminal is Faustian\'s too', windows.emulatorOrigin('q @Pixel_9 FAUSTIAN_TERMINAL=1').faustian && windows.emulatorOrigin('q @Pixel_9 FAUSTIAN_TERMINAL=1').avd === 'Pixel_9');
  check('watch: one Android Studio started is not', !windows.emulatorOrigin('q -avd Pixel_9 -qt-hide-window HOME=/h').faustian);

  const hidden = [];
  const unhidden = [];
  const surfaced = [];
  const origins = { 202: 'q -avd Pixel_9 FAUSTIAN_CHAT=chat-9', 204: 'q -avd Studio_Phone HOME=/h' };
  let table = ps;
  const w = windows.create({ log: () => {}, platform: 'darwin', surface: (args, chat) => surfaced.push({ ...args, chat }), io: { ps: async () => table, origin: async (pid) => origins[pid] || '', hide: async (pid) => { hidden.push(pid); return 'hidden'; }, unhide: async (pid) => { unhidden.push(pid); return 'ok'; } } });
  process.env.FAUSTIAN_DEVICE_WINDOWS_MS = '100000';
  w.configure(true);
  await sleep(100);
  check('watch: Simulator.app is hidden (never quit)', hidden.includes(101));
  check('watch: a chat\'s emulator window is hidden and shown in that chat\'s preview', hidden.includes(202) && same(surfaced, [{ platform: 'android', device: 'Pixel_9', why: 'window', chat: 'chat-9' }]), JSON.stringify(surfaced));
  check('watch: an emulator Faustian did not start is left alone', !hidden.includes(204));
  hidden.length = 0;
  await w.tick();
  check('watch: a window just hidden is not looked at again at every tick (osascript is not free)', hidden.length === 0, JSON.stringify(hidden));
  await w.tick(true);
  check('watch: around a boot it is looked at again at once', hidden.includes(101) && hidden.includes(202));
  hidden.length = 0;
  await w.front();
  await w.tick();
  check('watch: after "Bring Simulator To Front" Simulator.app is shown and left alone', unhidden.includes(101) && !hidden.includes(101), JSON.stringify({ hidden, unhidden }));
  check('watch: an emulator is surfaced once, not at every look', surfaced.length === 1);
  table = ps.replace(/ {2}101 .*\n/, '');
  await w.tick();
  table = ps.replace(/ {2}101 /, '  111 ');
  await w.tick();
  check('watch: a new Simulator.app after the user\'s quit is hidden again', hidden.includes(111), JSON.stringify(hidden));
  w.configure(false);
  const before = hidden.length;
  await w.tick();
  check('watch: off does nothing', hidden.length === before);
  const lin = windows.create({ log: () => {}, platform: 'linux', surface: () => {}, io: { ps: async () => { throw new Error('not on Linux'); } } });
  lin.configure(true);
  check('watch: not on Linux (no window to hide there)', lin.state().on === false);
}

(async () => {
  testScripts();
  await testShims();
  await testAttribution();
  await testWindows();
  console.log(`\ndevice shims: ${passed} passed, ${failed} failed`);
  try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* ignore */ }
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error(err); process.exit(1); });
