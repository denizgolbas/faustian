// Devices and runs without a simulator: parsing simctl, idb's MJPEG stream, ps and xcodebuild output;
// finding run configurations in sample folders; the frame source's one-frame-in-flight rule; the
// budget and idle rules; the device service with a fake iOS; and Expo runs with a fake npx (Metro
// ports per folder, and no native build when the fingerprint is unchanged).
// Run: node test/devices.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-devices-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME; // the service keeps its state under ~/.faustian/devices
const env = require('../devices/env');
const ios = require('../devices/ios');
const projects = require('../devices/projects');
const budget = require('../devices/budget');
const { MjpegCutter, FrameSource } = require('../devices/screens');
const { Runs, parseBuildErrors, freePort } = require('../devices/runs');
const service = require('../devices/service');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** Waits until `fn` gives something true, looking every 20 ms; false once `ms` have passed. */
const waitFor = async (fn, ms = 10000) => { const end = Date.now() + ms; for (;;) { const v = await fn(); if (v || Date.now() > end) { return v; } await sleep(20); } };
const write = (file, text) => { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text); };

const RUNTIMES = {
  runtimes: [
    { identifier: 'com.apple.CoreSimulator.SimRuntime.iOS-26-5', name: 'iOS 26.5', version: '26.5', platform: 'iOS', isAvailable: true, supportedDeviceTypes: [
      { identifier: 'com.apple.CoreSimulator.SimDeviceType.iPhone-17', name: 'iPhone 17', productFamily: 'iPhone' },
      { identifier: 'com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro', name: 'iPhone 17 Pro', productFamily: 'iPhone' },
      { identifier: 'com.apple.CoreSimulator.SimDeviceType.iPad-Air-11-inch-M4', name: 'iPad Air 11-inch (M4)', productFamily: 'iPad' },
    ] },
  ],
};
const DEVICES = {
  devices: {
    'com.apple.CoreSimulator.SimRuntime.iOS-26-5': [
      { udid: 'AAAA0000-0000-0000-0000-000000000001', name: 'iPhone 17 Pro', state: 'Booted', isAvailable: true, deviceTypeIdentifier: 'com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro', lastBootedAt: '2026-12-19T10:00:00Z' },
      { udid: 'AAAA0000-0000-0000-0000-000000000002', name: 'iPhone 17', state: 'Shutdown', isAvailable: true, deviceTypeIdentifier: 'com.apple.CoreSimulator.SimDeviceType.iPhone-17' },
      { udid: 'AAAA0000-0000-0000-0000-000000000003', name: 'iPhone 17 (orders)', state: 'Shutdown', isAvailable: true, deviceTypeIdentifier: 'com.apple.CoreSimulator.SimDeviceType.iPhone-17' },
      { udid: 'AAAA0000-0000-0000-0000-000000000004', name: 'iPad Air 11-inch (M4)', state: 'Shutting Down', isAvailable: true, deviceTypeIdentifier: 'com.apple.CoreSimulator.SimDeviceType.iPad-Air-11-inch-M4' },
    ],
    'com.apple.CoreSimulator.SimRuntime.iOS-18-0': [
      { udid: 'AAAA0000-0000-0000-0000-000000000005', name: 'iPhone 17', state: 'Shutdown', isAvailable: false, deviceTypeIdentifier: 'com.apple.CoreSimulator.SimDeviceType.iPhone-17' },
    ],
  },
};

function testParsing() {
  const rts = ios.parseRuntimes(JSON.stringify(RUNTIMES));
  check('runtimes: name, platform and device types', rts.length === 1 && rts[0].name === 'iOS 26.5' && rts[0].platform === 'iOS' && rts[0].deviceTypes.length === 3);
  const list = ios.parseDevices(JSON.stringify(DEVICES), rts);
  check('devices: every device listed', list.length === 5, String(list.length));
  const pro = list.find((d) => d.name === 'iPhone 17 Pro');
  check('devices: state in Faustian\'s words', pro.state === 'booted' && list.find((d) => d.name.startsWith('iPad')).state === 'shutting-down');
  check('devices: runtime and device type names', pro.runtime === 'iOS 26.5' && pro.deviceType === 'iPhone 17 Pro' && pro.family === 'iPhone');
  const old = list.find((d) => d.udid.endsWith('5'));
  check('devices: a runtime that is not installed is named from its id', old.runtime === 'iOS 18.0' && old.available === false);
  check('runtime names from ids', ios.runtimeName('com.apple.CoreSimulator.SimRuntime.watchOS-11-2') === 'watchOS 11.2');
  check('launch output gives the process id', ios.parseLaunch('dev.faustian.tiny: 91511\n') === 91511 && ios.parseLaunch('nothing') === 0);
  const line = ios.parseLogLine(JSON.stringify({ timestamp: '2026-12-19 18:49:09.49+0200', messageType: 'Error', processImagePath: '/x/Tiny.app/Tiny', subsystem: 'dev.faustian', eventMessage: 'boom' }));
  check('log lines from ndjson', line && line.level === 'error' && line.process === 'Tiny' && line.text === 'boom');
  check('the log stream\'s header is not a line', ios.parseLogLine('Filtering the log data using "process == \\"Tiny\\""') === null);

  // Device handles: UDID, name, name with runtime; two matches is an error naming both.
  const devs = list.map((d) => ({ ...d, id: d.udid }));
  check('resolve by UDID', service.resolve(devs, 'aaaa0000-0000-0000-0000-000000000002').device.name === 'iPhone 17');
  check('resolve by name and runtime', service.resolve(devs, 'iPhone 17 / iOS 26.5').device.udid.endsWith('2'));
  const two = service.resolve(devs, 'iPhone 17');
  check('a name two devices share is an error naming both', /2 devices/.test(two.error || '') && /iOS 18\.0/.test(two.error), JSON.stringify(two));
  check('an unknown device is an error', /no device named/.test(service.resolve(devs, 'Pixel 9').error));
}

function testCutter() {
  const jpeg = (n) => Buffer.concat([Buffer.from([0xff, 0xd8, 0xff, 0xdb]), Buffer.alloc(n, n % 200), Buffer.from([0xff, 0x00, 0x12]), Buffer.from([0xff, 0xd9])]);
  const frames = [];
  const cut = new MjpegCutter((f) => frames.push(f));
  const stream = Buffer.concat([Buffer.from('junk'), jpeg(100), jpeg(300), jpeg(50)]);
  // Fed in awkward pieces: markers split between chunks.
  for (let i = 0; i < stream.length; i += 7) { cut.push(stream.subarray(i, i + 7)); }
  check('MJPEG: frames cut at their markers', frames.length === 3 && frames[0].length === jpeg(100).length && frames[2].equals(jpeg(50)), frames.map((f) => f.length).join(','));
  cut.push(jpeg(10).subarray(0, 8));
  check('MJPEG: a partial frame waits for its end', frames.length === 3);
  const small = new MjpegCutter(() => {}, 1000);
  small.push(Buffer.concat([Buffer.from([0xff, 0xd8]), Buffer.alloc(2000)]));
  check('MJPEG: a frame that grows without end is dropped', small.buf.length === 0);
}

async function testFrameSource() {
  const shots = [];
  let shotN = 0;
  const src = new FrameSource({ id: 'X', fps: 50, linger: 100, shot: async () => { shotN++; shots.push(shotN); return Buffer.from([1, 2, shotN % 3]); } });
  const fast = [];
  const slow = [];
  src.watch('fast', (f, seq) => { fast.push(seq); setImmediate(() => src.ack('fast')); });
  src.watch('slow', (f, seq) => { slow.push(seq); });
  // However slow the timers of a busy machine, three new frames come; the slow viewer saw only the first.
  check('frames: a viewer that acknowledges gets many', await waitFor(() => fast.length >= 3), String(fast.length));
  check('frames: a viewer that does not gets one, never a backlog', slow.length === 1, String(slow.length));
  src.ack('slow');
  check('frames: an acknowledgement brings the newest at once', slow.length === 2 && slow[1] === src.seq, `${slow} ${src.seq}`);
  check('frames: equal frames are not sent again', src.stats.dropped > 0 || src.stats.frames === src.seq);
  src.unwatch('fast');
  src.unwatch('slow');
  const stopped = await waitFor(() => !src.running);
  const n = shotN;
  // Stopped: no screenshot comes in the time of a few more (one each 150 ms while running).
  await sleep(500);
  check('frames: the source stops after its last viewer leaves', stopped && shotN === n, `${stopped} ${n} ${shotN}`);
}

function sampleProjects() {
  const root = path.join(HOME, 'work');
  // A native Xcode app with a shared scheme, beside its project; a workspace hides its project.
  write(path.join(root, 'native', 'Shop.xcodeproj', 'project.pbxproj'), '// x');
  write(path.join(root, 'native', 'Shop.xcodeproj', 'xcshareddata', 'xcschemes', 'Shop.xcscheme'), '<x/>');
  write(path.join(root, 'native', 'Shop.xcodeproj', 'xcshareddata', 'xcschemes', 'Shop Staging.xcscheme'), '<x/>');
  write(path.join(root, 'ws', 'App.xcworkspace', 'contents.xcworkspacedata'), '<x/>');
  write(path.join(root, 'ws', 'App.xcodeproj', 'project.pbxproj'), '// x');
  // Expo with a development build (its ios/ folder must not count as an Xcode app of its own).
  write(path.join(root, 'mobile', 'package.json'), JSON.stringify({ name: 'mobile', dependencies: { expo: '~58.0.0', 'expo-dev-client': '~6.0.0', 'react-native': '0.88.0' } }));
  write(path.join(root, 'mobile', 'app.json'), JSON.stringify({ expo: { name: 'Maki', slug: 'maki', scheme: 'maki', ios: { bundleIdentifier: 'com.maki.app' }, android: { package: 'com.maki.app' } } }));
  write(path.join(root, 'mobile', 'ios', 'Maki.xcworkspace', 'contents.xcworkspacedata'), '<x/>');
  // Expo Go: no development client, no native folders.
  write(path.join(root, 'go', 'package.json'), JSON.stringify({ name: 'go', dependencies: { expo: '~58.0.0' } }));
  write(path.join(root, 'go', 'app.json'), JSON.stringify({ expo: { name: 'Go App', slug: 'go-app' } }));
  // Bare React Native.
  write(path.join(root, 'rn', 'package.json'), JSON.stringify({ name: 'bare', dependencies: { 'react-native': '0.88.0' } }));
  write(path.join(root, 'rn', 'ios', 'Bare.xcworkspace', 'contents.xcworkspacedata'), '<x/>');
  write(path.join(root, 'rn', 'android', 'app', 'build.gradle'), 'apply plugin: "com.android.application"\nandroid { defaultConfig { applicationId "com.bare" } }');
  // Gradle with an application module.
  write(path.join(root, 'droid', 'settings.gradle.kts'), 'include(":app")');
  write(path.join(root, 'droid', 'app', 'build.gradle.kts'), 'plugins { id("com.android.application") }\nandroid { defaultConfig { applicationId = "com.droid.app" } }');
  // What is skipped: dependencies and Pods.
  write(path.join(root, 'mobile', 'node_modules', 'x', 'X.xcodeproj', 'project.pbxproj'), '// x');
  write(path.join(root, 'native', 'Pods', 'Pods.xcodeproj', 'project.pbxproj'), '// x');
  return root;
}

function testProjects() {
  const root = sampleProjects();
  const found = projects.detect(root);
  const names = found.map((c) => c.name).sort();
  const by = (name) => found.find((c) => c.name === name);
  check('Xcode: one configuration per shared scheme', by('Shop · Xcode') && by('Shop Staging · Xcode') && by('Shop · Xcode').project === 'Shop.xcodeproj', names.join(' | '));
  check('Xcode: a workspace hides its own project', by('App · Xcode') && by('App · Xcode').workspace === 'App.xcworkspace' && found.filter((c) => c.name.startsWith('App ·')).length === 1);
  const expoIos = by('Maki · Expo iOS');
  check('Expo with a development build, iOS and Android', expoIos && expoIos.build === 'dev-client' && expoIos.scheme === 'maki' && expoIos.bundle === 'com.maki.app' && by('Maki · Expo Android'));
  check('Expo\'s ios/ folder is not an Xcode app of its own', !found.some((c) => c.kind === 'xcode' && c.folder.includes(`${path.sep}mobile`)));
  check('Expo without a development client runs in Expo Go', by('Go App · Expo iOS') && by('Go App · Expo iOS').build === 'expo-go');
  check('bare React Native: iOS workspace and Android', by('bare · React Native iOS') && by('bare · React Native iOS').workspace === path.join('ios', 'Bare.xcworkspace') && by('bare · React Native Android').bundle === 'com.bare');
  check('Gradle with an application module and its id', by('droid · Gradle') && by('droid · Gradle').bundle === 'com.droid.app' && by('droid · Gradle').module === 'app');
  check('node_modules and Pods are skipped', !found.some((c) => /node_modules|Pods/.test(c.folder) || c.name.startsWith('X ') || c.name.startsWith('Pods')));

  // Saved configurations: by name, relative folders, saved first.
  const mobile = path.join(root, 'mobile');
  const file = projects.save(mobile, { ...expoIos, name: 'Run on iPhone 17', device: 'iPhone 17', runtime: 'iOS 26.5', env: { API_URL: 'http://127.0.0.1:8000' } });
  const saved = JSON.parse(fs.readFileSync(file, 'utf8'));
  check('runs.json: version, name, no absolute folder', saved.v === 1 && saved.runs[0].name === 'Run on iPhone 17' && !saved.runs[0].folder && !saved.runs[0].saved);
  projects.save(mobile, { ...expoIos, name: 'Run on iPhone 17', device: 'iPhone 17 Pro' });
  check('runs.json: saving a name again replaces it', JSON.parse(fs.readFileSync(file, 'utf8')).runs.length === 1);
  const all = projects.configs(mobile);
  check('saved configurations come first, with their folder', all[0].name === 'Run on iPhone 17' && all[0].saved && all[0].folder === mobile && all[0].device === 'iPhone 17 Pro' && all.some((c) => c.name === 'Maki · Expo Android'));
  write(path.join(root, 'broken', '.faustian', 'runs.json'), '{ not json');
  check('a broken runs.json reads as none', projects.readSaved(path.join(root, 'broken')).length === 0);
}

function testBuildErrors() {
  const out = [
    'CompileSwift normal arm64 /p/App/Orders.swift',
    '/p/App/Orders.swift:42:17: error: cannot find \'saveButton\' in scope',
    '/p/App/Orders.swift:42:17: error: cannot find \'saveButton\' in scope',
    '/p/App/Cart.m:7: error: expected \';\' after expression',
    'warning: something harmless',
    'xcodebuild: error: Unable to find a destination matching the provided destination specifier:',
    'e: file:///p/android/app/src/main/java/Main.kt:12:5 Unresolved reference: foo',
    '** BUILD FAILED **',
  ].join('\n');
  const errs = parseBuildErrors(out);
  check('build errors: file, line, column and message', errs[0].file === '/p/App/Orders.swift' && errs[0].line === 42 && errs[0].col === 17 && /saveButton/.test(errs[0].message));
  check('build errors: repeated ones once', errs.filter((e) => e.line === 42).length === 1);
  check('build errors: without a column, without a file, and Kotlin\'s', errs.some((e) => e.file === '/p/App/Cart.m' && e.line === 7) && errs.some((e) => !e.file && /destination/.test(e.message)) && errs.some((e) => e.file.endsWith('Main.kt') && e.line === 12));
  check('build errors: warnings are not errors', !errs.some((e) => /harmless/.test(e.message)));
}

function testBudget() {
  const ps = [
    '  100     1  10240 launchd_sim /Users/x/Library/Developer/CoreSimulator/Devices/AAAA0000-0000-0000-0000-000000000001/data/var/run/launchd_bootstrap.plist',
    '  101   100 512000 /Library/Developer/CoreSimulator/Volumes/iOS_23F77/usr/libexec/backboardd',
    '  102   101 102400 /Users/x/Library/Developer/CoreSimulator/Devices/AAAA0000-0000-0000-0000-000000000001/data/Containers/Bundle/Application/X/Tiny.app/Tiny',
    '  200     1  20480 launchd_sim /Users/x/Library/Developer/CoreSimulator/Devices/BBBB0000-0000-0000-0000-000000000002/data/var/run/launchd_bootstrap.plist',
    '  300     1 2048000 /Users/x/Library/Android/sdk/emulator/qemu/darwin-aarch64/qemu-system-aarch64 -avd maki_test -no-window',
    '  400     1  99999 /usr/bin/unrelated',
  ].join('\n');
  const sims = budget.simMemory(ps);
  check('memory: a simulator and everything below its launchd_sim', sims.get('AAAA0000-0000-0000-0000-000000000001') === (10240 + 512000 + 102400) * 1024);
  check('memory: each simulator on its own', sims.get('BBBB0000-0000-0000-0000-000000000002') === 20480 * 1024 && sims.size === 2);
  check('memory: emulators by AVD name', budget.emulatorMemory(ps).get('maki_test') === 2048000 * 1024);
  const GB = 1024 ** 3;
  const running = [{ id: 'a', bytes: 2 * GB }, { id: 'b', bytes: 2 * GB }];
  check('budget: a boot that fits', budget.canBoot({ running, platform: 'ios', budget: 8 * GB, maxBooted: 3, pressure: 'normal' }).ok);
  check('budget: over the budget', budget.canBoot({ running, platform: 'android', budget: 6 * GB, maxBooted: 3, pressure: 'normal' }).reason === 'over-budget');
  check('budget: at the most devices', budget.canBoot({ running, platform: 'ios', budget: 80 * GB, maxBooted: 2, pressure: 'normal' }).reason === 'max-booted');
  check('budget: never under critical memory pressure', budget.canBoot({ running: [], platform: 'ios', budget: 80 * GB, maxBooted: 0, pressure: 'critical' }).reason === 'pressure');
  check('budget: a quarter of the memory by default', budget.budgetBytes(0) === Math.round(os.totalmem() / 4) && budget.budgetBytes(6) === 6 * GB);
  const now = 10 * 3600 * 1000;
  const idle = budget.idle([
    { id: 'ours-idle', running: true, bootedByUs: true, busy: false, lastUsed: now - 25 * 60000 },
    { id: 'ours-recent', running: true, bootedByUs: true, busy: false, lastUsed: now - 5 * 60000 },
    { id: 'ours-watched', running: true, bootedByUs: true, busy: true, lastUsed: now - 60 * 60000 },
    { id: 'users', running: true, bootedByUs: false, busy: false, lastUsed: 0 },
    { id: 'ours-off', running: false, bootedByUs: true, busy: false, lastUsed: 0 },
  ], now, 20);
  check('idle: only devices Faustian booted, idle long enough, unused', idle.length === 1 && idle[0] === 'ours-idle', idle.join(','));
  check('idle: 0 minutes means never', budget.idle([{ id: 'x', running: true, bootedByUs: true, busy: false, lastUsed: 0 }], now, 0).length === 0);
}

/** A fake iOS for the service: devices in memory, every call recorded. */
function fakeIos() {
  const calls = [];
  const rts = ios.parseRuntimes(RUNTIMES);
  const devs = ios.parseDevices(DEVICES, rts).filter((d) => d.available);
  const apps = new Map();
  const f = {
    calls,
    devs,
    list: async () => ({ devices: devs.map((d) => ({ ...d })), runtimes: rts }),
    boot: async (id) => { calls.push(['boot', id]); devs.find((d) => d.udid === id).state = 'booted'; },
    shutdown: async (id) => { calls.push(['shutdown', id]); devs.find((d) => d.udid === id).state = 'shutdown'; },
    shutdownDetached: (id) => { calls.push(['shutdownDetached', id]); },
    erase: async (id) => { calls.push(['erase', id]); },
    remove: async (id) => { calls.push(['delete', id]); devs.splice(devs.findIndex((d) => d.udid === id), 1); },
    create: async (name, type, rt) => { const udid = `CCCC0000-0000-0000-0000-00000000000${devs.length}`; devs.push({ ...devs[1], udid, name, state: 'shutdown', deviceTypeId: type, runtimeId: rt }); calls.push(['create', name]); return udid; },
    clone: async (id, name) => f.create(name),
    openUrl: async (id, url) => { calls.push(['openurl', id, url]); },
    install: async (id, app) => { calls.push(['install', id, app]); },
    launch: async (id, bundle) => { calls.push(['launch', id, bundle]); return 4242; },
    terminate: async (id, bundle) => { calls.push(['terminate', id, bundle]); },
    apps: async (id) => [...(apps.get(id) || [])].map((bundle) => ({ bundle, name: bundle })),
    appInfo: async () => ({ bundle: 'com.x', executable: 'X', schemes: [] }),
    logStream: () => ({ stop() {} }),
    screenshot: async (id, file) => { fs.writeFileSync(file, Buffer.from([0xff, 0xd8, 0xff, 0xd9])); },
    appearance: async (id, mode) => { calls.push(['appearance', id, mode]); },
    videoStream: () => null,
    installApp: (id, bundle) => { if (!apps.has(id)) { apps.set(id, new Set()); } apps.get(id).add(bundle); },
  };
  return f;
}

async function testService() {
  const fake = fakeIos();
  const confirms = [];
  let allow = false;
  const events = [];
  const svc = service.create({ log: () => {}, emit: (m) => events.push(m), toViewer: () => {}, confirm: async (what) => { confirms.push(what); return allow; }, ios: fake, android: null });
  svc.configure({ memoryBudgetGB: 100, maxBooted: 5, idleMinutes: 20 });
  const list = await svc.call('devices.list', {}, { from: 'window' });
  check('service: the list, with Faustian\'s marks', list.length === 4 && list.every((d) => d.bootedByUs === false && d.id === d.udid));
  check('service: windows are told the list', events.some((e) => e.kind === 'list'));
  const booted = await svc.call('device.boot', { device: 'iPhone 17 (orders)' }, { from: 'window' });
  check('service: boot answers with the device\'s state', booted.state === 'booted' && booted.bootedByUs === true, JSON.stringify(booted));
  check('service: Faustian remembers what it booted', !!svc.state().booted['AAAA0000-0000-0000-0000-000000000003'] && fs.existsSync(path.join(HOME, '.faustian', 'devices', 'state.json')));

  // Erase from a Link caller asks the user; a no refuses. From a window, only after its own modal.
  let refused = null;
  try { await svc.call('device.erase', { device: 'iPhone 17 Pro' }, { from: 'client', caller: 'agent' }); } catch (err) { refused = err; }
  check('erase from a Link caller asks the user', confirms.length === 1 && confirms[0].what === 'erase' && confirms[0].device === 'iPhone 17 Pro');
  check('erase refused when the user says no; nothing erased or shut down', refused && /did not allow/.test(refused.message) && !fake.calls.some((c) => c[0] === 'erase' || (c[0] === 'shutdown' && c[1].endsWith('1'))));
  let unconfirmed = null;
  try { await svc.call('device.erase', { device: 'iPhone 17 Pro' }, { from: 'window' }); } catch (err) { unconfirmed = err; }
  check('erase from a window without its confirmation is refused', unconfirmed && /confirmation/.test(unconfirmed.message));
  allow = true;
  await svc.call('device.erase', { device: 'iPhone 17 / iOS 26.5' }, { from: 'client' });
  check('erase when the user says yes', fake.calls.some((c) => c[0] === 'erase' && c[1].endsWith('2')));

  // Delete: a device Faustian made goes without asking; another asks.
  const made = await svc.call('device.create', { name: 'iPhone 17 (Faustian · Test)', deviceType: 'iPhone 17', runtime: 'iOS 26.5' }, { from: 'client' });
  check('create: made from a device type and runtime, marked as Faustian\'s', made.state === 'shutdown' && svc.state().made[made.id]);
  const before = confirms.length;
  await svc.call('device.delete', { device: made.id }, { from: 'client' });
  check('delete of Faustian\'s own device does not ask', confirms.length === before && fake.calls.some((c) => c[0] === 'delete' && c[1] === made.id) && !svc.state().made[made.id]);

  // Idle shutdown: only the device Faustian booted, once its idle time has passed.
  const ours = 'AAAA0000-0000-0000-0000-000000000003';
  svc.state().lastUsed[ours] = Date.now() - 30 * 60000;
  svc.state().booted[ours] = Date.now() - 30 * 60000;
  await svc.idleCheck();
  check('idle: Faustian\'s idle device is shut down', fake.calls.some((c) => c[0] === 'shutdown' && c[1] === ours) && !svc.state().booted[ours]);
  check('idle: the user\'s booted device is left alone', !fake.calls.some((c) => c[0] === 'shutdown' && c[1].endsWith('1')));
  check('idle: a notice says what was shut down', events.some((e) => e.kind === 'notice' && e.key === 'devIdleShutdown'));

  // A boot over the budget fails with the running devices.
  svc.configure({ memoryBudgetGB: 0.001, maxBooted: 5 });
  let over = null;
  try { await svc.call('device.boot', { device: 'iPhone 17 / iOS 26.5' }, { from: 'client' }); } catch (err) { over = err; }
  check('boot over the budget fails with the running devices', over && over.message === 'over-budget' && Array.isArray(over.data.running));
  svc.configure({ memoryBudgetGB: 100 });
  const shot = await svc.call('device.screenshot', { device: 'iPhone 17 Pro', inline: true }, { from: 'client' });
  check('screenshot: a file and the picture', fs.existsSync(shot.file) && shot.jpeg === Buffer.from([0xff, 0xd8, 0xff, 0xd9]).toString('base64'));
  let reset = null;
  try { await svc.call('device.privacy', { device: 'iPhone 17 Pro', action: 'reset', service: 'all' }, { from: 'client' }); } catch (err) { reset = err; }
  check('privacy reset is not offered to Link callers', reset && /only offered to the user/.test(reset.message));
  svc.close(false);
  check('closing the hub on a hand-over does not shut devices down', !fake.calls.some((c) => c[0] === 'shutdownDetached'));
}

/** A fake npx: Metro (answers /status and /reload), Expo's fingerprint, and `expo run:ios`. */
function fakeNpx(dir) {
  const script = path.join(dir, 'npx');
  write(script, `#!/usr/bin/env node
const args = process.argv.slice(2).filter((a) => a !== '--no-install');
const fs = require('fs');
const log = (x) => fs.appendFileSync(process.env.FAKE_LOG, JSON.stringify({ cwd: process.cwd(), args: x }) + '\\n');
log(args);
if (args[0] === 'expo' && args[1] === 'start') {
  const port = Number(args[args.indexOf('--port') + 1]);
  require('http').createServer((req, res) => res.end(req.url === '/status' ? 'packager-status:running' : 'ok')).listen(port, () => console.log('Waiting on http://localhost:' + port));
} else if (args[0] === 'fingerprint') {
  let hash = 'h1';
  try { hash = fs.readFileSync(process.cwd() + '/native.txt', 'utf8').trim(); } catch {}
  console.log(JSON.stringify({ sources: [], hash }));
} else if (args[0] === 'expo' && args[1] === 'run:ios') {
  console.log('› Building'); console.log('› Installing'); process.exit(0);
} else { process.exit(2); }
`);
  fs.chmodSync(script, 0o755);
  if (process.platform === 'win32') {
    // Windows finds programs by extension: an npm-style shim that runs the script with node.
    fs.copyFileSync(script, script + '.js');
    fs.writeFileSync(script + '.cmd', '@"%~dp0\\node.exe" "%~dp0\\npx.js" %*\r\n');
    return script + '.cmd';
  }
  return script;
}

async function testRuns() {
  const bin = path.join(HOME, 'bin');
  const npx = fakeNpx(bin);
  const npmLog = path.join(HOME, 'npx.log');
  process.env.FAKE_LOG = npmLog;
  env.configure({ path: [bin, path.dirname(process.execPath), '/usr/bin', '/bin'] });
  check('tools: found on the given path', env.tools().npx === npx, env.tools().npx);
  const fake = fakeIos();
  const state = {};
  const metroLog = [];
  const runs = new Runs({ state, save: () => {}, log: (what, data) => { if (/^metro/.test(what)) { metroLog.push(`${what} ${data.port}${data.code !== undefined ? ` ${data.code}` : ''}`); } }, ios: fake, metroLinger: 200 });
  // Metro runs in a process group of its own: however this test ends, it is stopped, never left
  // holding its port for the next run of the test.
  process.on('exit', () => runs.close());
  const root = path.join(HOME, 'work');
  const appA = path.join(root, 'mobile');
  // A second worktree of the same app.
  const appB = path.join(HOME, 'work-b', 'mobile');
  fs.mkdirSync(path.dirname(appB), { recursive: true });
  fs.cpSync(appA, appB, { recursive: true });
  const cfg = (folder) => ({ ...projects.detect(folder).find((c) => c.kind === 'expo' && c.platform === 'ios'), folder });
  const dev = (n) => ({ id: fake.devs[n].udid, name: fake.devs[n].name, platform: 'ios' });
  // Waits by the clock, as long as a slow machine may need: the first run starts Node three times
  // (Metro, the fingerprint, the build), and a Windows runner has been seen to take over ten
  // seconds for that. What is checked once it is there stays the same.
  const until = async (id, states, ms = 60000) => { const end = Date.now() + ms; while (Date.now() < end) { const r = runs.get(id); if (states.includes(r.state)) { return r; } await sleep(50); } return runs.get(id); };
  /** Where a run stands, for a check that fails: its state, step, error and last lines. */
  const where = (r) => `${r.state} ${r.step} ${r.error} | ${(runs.logs(r.id) || { lines: [] }).lines.slice(-5).map((l) => l.text).join(' | ')}`;
  /** The fake npx's calls so far; none when it has not run yet. */
  const npxCalls = () => (fs.existsSync(npmLog) ? fs.readFileSync(npmLog, 'utf8') : '');
  const busy = await freePort(8081);
  const r1 = runs.start(cfg(appA), dev(0));
  const done1 = await until(r1.id, ['running', 'failed']);
  check('Expo run: Metro, a native build, then the development client opened', done1.state === 'running' && done1.native === true, where(done1));
  const calls = npxCalls().split('\n').filter(Boolean).map((l) => JSON.parse(l));
  check('Expo run: expo run:ios on the device and Metro\'s port, without its own bundler', calls.some((c) => c.args[1] === 'run:ios' && c.args.includes(dev(0).id) && c.args.includes('--no-bundler') && c.args.includes(String(done1.metroPort))));
  check('Expo run: Metro on 8081, or the next free port', done1.metroPort === busy);
  check('Expo run: the app is pointed at Metro through its scheme', fake.calls.some((c) => c[0] === 'openurl' && c[2] === `maki://expo-development-client/?url=${encodeURIComponent(`http://127.0.0.1:${done1.metroPort}`)}`));
  // The second run with unchanged native code: no build, just the link.
  fake.installApp(dev(0).id, 'com.maki.app');
  const builds = () => npxCalls().split('\n').filter((l) => l.includes('run:ios')).length;
  const b1 = builds();
  const t0 = Date.now();
  const r2 = runs.start(cfg(appA), dev(0));
  const done2 = await until(r2.id, ['running', 'failed']);
  check('second run, same fingerprint: no native build', done2.state === 'running' && builds() === b1 && done2.native === false, `${done2.state} ${builds()} ${b1}`);
  check('second run: the old run of the same configuration was replaced', runs.get(r1.id).state === 'stopped');
  check('second run: quick (under 5 seconds)', Date.now() - t0 < 5000, String(Date.now() - t0));
  check('second run: the same Metro', done2.metroPort === done1.metroPort && runs.metroList().length === 1, `${done1.metroPort} ${done2.metroPort} ${JSON.stringify(runs.metroList())} ${metroLog.join(', ')}`);
  fs.writeFileSync(path.join(appA, 'native.txt'), 'h2');
  const r3 = runs.start(cfg(appA), dev(0));
  const done3 = await until(r3.id, ['running', 'failed']);
  check('native code changed: built again', done3.state === 'running' && builds() === b1 + 1 && done3.native === true);
  // Another worktree at the same time: its own Metro on its own port.
  const r4 = runs.start(cfg(appB), dev(1));
  const done4 = await until(r4.id, ['running', 'failed']);
  check('two worktrees: two Metro servers on two ports', done4.state === 'running' && done4.metroPort !== done3.metroPort && runs.metroList().length === 2, JSON.stringify(runs.metroList()));
  check('two worktrees: two derived data folders', runs.derivedData(appA) !== runs.derivedData(appB));
  check('Metro ports are kept per folder', state.metroPorts[appA] === done1.metroPort && state.metroPorts[appB] === done4.metroPort, `${JSON.stringify(state.metroPorts)} ${done1.metroPort} ${done4.metroPort}`);
  const reloaded = await runs.reload(r4.id);
  check('reload goes through Metro', reloaded && runs.logs(r4.id).lines.some((l) => /reload sent to Metro/.test(l.text)));
  const logs = runs.logs(r3.id, { filter: 'building' });
  check('logs: filtered, with their source and a mark for the next call', logs.lines.length >= 1 && logs.lines.every((l) => /\[expo\]/.test(l.text)) && logs.next > 0);
  runs.stop(r3.id);
  runs.stop(r4.id);
  check('stop: the app is terminated', fake.calls.some((c) => c[0] === 'terminate' && c[2] === 'com.maki.app'));
  const metroGone = await waitFor(() => runs.metroList().length === 0);
  check('Metro stops a while after the last run of its folder', metroGone, JSON.stringify(runs.metroList()));
  // A run that fails: the error is kept.
  fake.openUrl = async () => { throw new Error('Simulator device failed to open maki://'); };
  fs.writeFileSync(path.join(appA, 'native.txt'), 'h2');
  const r5 = runs.start(cfg(appA), dev(0));
  const done5 = await until(r5.id, ['running', 'failed']);
  check('a failing step fails the run with its reason', done5.state === 'failed' && /failed to open/.test(done5.error));
  runs.close();
}

async function main() {
  testParsing();
  testCutter();
  await testFrameSource();
  testProjects();
  testBuildErrors();
  testBudget();
  await testService();
  await testRuns();
  console.log(`\n${passed} passed, ${failed} failed`);
  // Windows keeps a folder busy for a moment after the process that ran in it is ended.
  try { fs.rmSync(HOME, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 }); } catch (err) { console.log('note: the scratch folder was left:', err.code); }
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
// Ended from outside (test/run.js's time limit): the exit handlers still stop what was started.
process.on('SIGTERM', () => process.exit(1));
