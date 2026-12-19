// Android emulators through the SDK's own tools, run by full path (the SDK is often on no PATH):
// AVDs and their config.ini, starting them headless, `adb` for apps, links, input, appearance,
// location, screenshots, recordings and logcat; Gradle and Expo runs. An emulator is named by its
// AVD; its adb serial (emulator-5554) is found while it runs. No `vscode` here: this runs in the hub.
//
// The screen comes from `adb exec-out screencap` (a few frames a second). The plan's faster source,
// the emulator's gRPC stream, is not built yet (see docs/plans/simulators.md, phase 3).
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');
const env = require('./env');
const { run } = require('./exec');

const adbPath = () => env.tools().adb || 'adb';
const adb = (args, opts) => run(adbPath(), args, opts);

/** Where the AVDs are: ANDROID_AVD_HOME, else ~/.android/avd of the real user. */
function avdHome() {
  return process.env.ANDROID_AVD_HOME || path.join(env.realHome(), '.android', 'avd');
}
const avdEnv = () => ({ ANDROID_AVD_HOME: avdHome() });

/** An AVD's config.ini, as an object. */
function parseIni(text) {
  const out = {};
  for (const line of String(text).split('\n')) {
    const m = /^\s*([^#=][^=]*?)\s*=\s*(.*?)\s*$/.exec(line);
    if (m) { out[m[1]] = m[2]; }
  }
  return out;
}

/** "system-images/android-36/google_apis/arm64-v8a/" → "Android 36 (Google APIs)". */
function imageName(sysdir) {
  const m = /android-([\w.]+)\/([\w-]+)\//.exec(sysdir || '');
  if (!m) { return 'Android'; }
  const tag = { google_apis: 'Google APIs', google_apis_playstore: 'Google Play', default: '' }[m[2]] ?? m[2];
  return `Android ${m[1]}${tag ? ` (${tag})` : ''}`;
}

/** The AVDs with their device, RAM and system image. */
function avds() {
  const dir = avdHome();
  let names = [];
  try { names = fs.readdirSync(dir).filter((n) => n.endsWith('.ini')).map((n) => n.replace(/\.ini$/, '')); } catch { return []; }
  return names.map((name) => {
    let cfg = {};
    try {
      const pointer = parseIni(fs.readFileSync(path.join(dir, `${name}.ini`), 'utf8'));
      const avdDir = pointer.path && fs.existsSync(pointer.path) ? pointer.path : path.join(dir, `${name}.avd`);
      cfg = parseIni(fs.readFileSync(path.join(avdDir, 'config.ini'), 'utf8'));
    } catch { /* an AVD without its folder */ }
    return { name, display: cfg['avd.ini.displayname'] || name.replace(/_/g, ' '), deviceType: cfg['hw.device.name'] || '', ram: cfg['hw.ramSize'] || '', image: imageName(cfg['image.sysdir.1']), width: Number(cfg['hw.lcd.width']) || 0, height: Number(cfg['hw.lcd.height']) || 0 };
  });
}

/** Serials of running emulators from `adb devices -l`. */
function parseAdbDevices(text) {
  return String(text).split('\n').map((l) => /^(emulator-\d+)\s+(device|offline|authorizing|unauthorized)/.exec(l.trim())).filter(Boolean).map((m) => ({ serial: m[1], state: m[2] }));
}

/** AVD name → serial, for the emulators running now. */
async function running() {
  if (!env.tools().adb) { return new Map(); }
  // No emulator process, nothing to ask: asking adb would start its server for nothing.
  // (Windows has no `ps`: adb is asked.)
  if (process.platform !== 'win32') {
    try { if (!/qemu-system|emulator\b/.test(await run('ps', ['-axo', 'comm='], { timeout: 5000 }))) { return new Map(); } } catch { /* ask adb */ }
  }
  let text = '';
  try { text = await adb(['devices', '-l'], { timeout: 8000 }); } catch { return new Map(); }
  const out = new Map();
  for (const d of parseAdbDevices(text)) {
    try {
      const name = (await adb(['-s', d.serial, 'emu', 'avd', 'name'], { timeout: 5000 })).split('\n')[0].trim();
      if (name) { out.set(name, { serial: d.serial, online: d.state === 'device' }); }
    } catch { /* an emulator still starting */ }
  }
  return out;
}

/** Emulators Faustian started: AVD name → { proc, serial, grpc } (so it may stream and stop them). */
const started = new Map();
const serials = new Map();

/** Every AVD as a device of the service's list. */
async function list() {
  if (!env.tools().sdk && !env.tools().adb) { return []; }
  const live = await running();
  for (const [name, x] of live) { serials.set(name, x.serial); }
  return avds().map((a) => {
    const r = live.get(a.name);
    const starting = started.has(a.name) && !(r && r.online);
    return { id: a.name, avd: a.name, name: a.display, platform: 'android', kind: 'emulator', runtime: a.image, deviceType: a.deviceType, family: 'Android', state: r && r.online ? 'booted' : starting ? 'booting' : 'shutdown', available: true, serial: r ? r.serial : '', ram: a.ram, startedByUs: started.has(a.name) };
  });
}

async function serialOf(name) {
  if (serials.has(name)) { return serials.get(name); }
  const live = await running();
  const r = live.get(name);
  if (!r) { throw new Error(`${name} is not running`); }
  serials.set(name, r.serial);
  return r.serial;
}

const sh = async (name, args, opts) => adb(['-s', await serialOf(name), 'shell', ...args], opts);

/**
 * Starts an AVD without a window and waits until Android has booted. The console port is chosen
 * free, so the serial is known at once.
 */
async function boot(name) {
  const live = await running();
  if (live.has(name) && live.get(name).online) { return; }
  const used = new Set([...live.values()].map((x) => Number(x.serial.split('-')[1])));
  let port = 5554;
  while (used.has(port)) { port += 2; }
  const serial = `emulator-${port}`;
  const emulator = env.tools().emulator;
  if (!emulator) { throw new Error('the Android emulator was not found; set faustian.devices.androidSdk'); }
  const proc = spawn(emulator, ['-avd', name, '-port', String(port), '-no-window', '-no-boot-anim', '-no-audio', '-no-snapshot-save'], { env: { ...env.tools().env, ...avdEnv() }, stdio: 'ignore', detached: true, windowsHide: true });
  proc.unref();
  started.set(name, { proc, serial });
  serials.set(name, serial);
  proc.on('exit', () => { started.delete(name); serials.delete(name); });
  await adb(['-s', serial, 'wait-for-device'], { timeout: 180000 });
  for (let i = 0; i < 240; i++) {
    const done = await adb(['-s', serial, 'shell', 'getprop', 'sys.boot_completed'], { timeout: 5000 }).catch(() => '');
    if (done.trim() === '1') { return; }
    await new Promise((r) => setTimeout(r, 1000));
  }
  throw new Error(`${name} did not finish booting`);
}

async function shutdown(name) {
  const serial = await serialOf(name).catch(() => '');
  if (serial) { await adb(['-s', serial, 'emu', 'kill'], { timeout: 20000 }).catch(() => {}); }
  started.delete(name);
  serials.delete(name);
}
function shutdownDetached(name) {
  const serial = serials.get(name);
  if (serial) { spawn(adbPath(), ['-s', serial, 'emu', 'kill'], { stdio: 'ignore', detached: true, windowsHide: true }).unref(); }
}

/** Wipes an AVD's data: started once with -wipe-data and shut down again. */
async function erase(name) {
  const emulator = env.tools().emulator;
  const proc = spawn(emulator, ['-avd', name, '-no-window', '-no-boot-anim', '-no-audio', '-wipe-data'], { env: { ...env.tools().env, ...avdEnv() }, stdio: 'ignore', detached: true, windowsHide: true });
  proc.unref();
  await new Promise((r) => setTimeout(r, 8000));
  if (process.platform === 'win32') { require('../platform').killTree(proc); return; }
  try { process.kill(-proc.pid, 'SIGTERM'); } catch { /* gone */ }
}

async function remove(name) {
  const avdmanager = env.tools().avdmanager;
  if (!avdmanager) { throw new Error('avdmanager was not found (Android SDK command-line tools)'); }
  await run(avdmanager, ['delete', 'avd', '-n', name], { timeout: 60000, env: avdEnv() });
}

/** Creates an AVD from an installed system image; resolves with its name. */
async function create(name, opts = {}) {
  const avdmanager = env.tools().avdmanager;
  if (!avdmanager) { throw new Error('avdmanager was not found (Android SDK command-line tools)'); }
  const id = String(name).replace(/[^\w.-]+/g, '_');
  let image = opts.runtime;
  if (!image) {
    const base = path.join(env.tools().sdk, 'system-images');
    const found = [];
    for (const api of fs.readdirSync(base)) { for (const tag of fs.readdirSync(path.join(base, api))) { for (const abi of fs.readdirSync(path.join(base, api, tag))) { found.push(`system-images;${api};${tag};${abi}`); } } }
    image = found.sort().pop();
  }
  if (!image) { throw new Error('no Android system image is installed'); }
  await run(avdmanager, ['create', 'avd', '-n', id, '-k', image, '-d', opts.deviceType || 'pixel_7', '--force'], { input: 'no\n', timeout: 120000, env: avdEnv() });
  return id;
}

// ---------------------------------------------------------------- the screen and input

/** A picture of the screen (PNG: the emulator gives PNG), written to `file`. */
async function screenshot(name, file) {
  const serial = await serialOf(name);
  await new Promise((resolve, reject) => {
    const out = fs.createWriteStream(file);
    const p = spawn(adbPath(), ['-s', serial, 'exec-out', 'screencap', '-p'], { stdio: ['ignore', 'pipe', 'ignore'], windowsHide: true });
    p.stdout.pipe(out);
    p.on('error', reject);
    p.on('exit', (code) => out.end(() => (code === 0 ? resolve() : reject(new Error(`screencap failed (${code})`)))));
  });
}

/** No stream for Android yet: screenshots only (see the note at the top). */
const canStream = () => false;

const sizes = new Map();
/** The screen size in pixels, which `input` takes. */
async function sizeOf(name) {
  if (sizes.has(name)) { return sizes.get(name); }
  const m = /(\d+)x(\d+)\s*$/.exec((await sh(name, ['wm', 'size'])).trim().split('\n').pop());
  if (!m) { throw new Error('screen size not found'); }
  const size = { w: Number(m[1]), h: Number(m[2]) };
  sizes.set(name, size);
  return size;
}
const px = (size, fx, fy) => [String(Math.round(Math.min(1, Math.max(0, fx)) * size.w)), String(Math.round(Math.min(1, Math.max(0, fy)) * size.h))];

async function tap(name, fx, fy) { await sh(name, ['input', 'tap', ...px(await sizeOf(name), fx, fy)]); }
async function swipe(name, fx1, fy1, fx2, fy2) { const s = await sizeOf(name); await sh(name, ['input', 'swipe', ...px(s, fx1, fy1), ...px(s, fx2, fy2), '250']); }
/** Text for `input text`: spaces as %s, and the shell's special characters escaped. */
const inputText = (text) => String(text).replace(/([\\'"`$&|;<>()*?#~!{}[\]])/g, '\\$1').replace(/ /g, '%s');
async function type(name, text) { await sh(name, ['input', 'text', inputText(text)]); }
const KEYS = { return: '66', delete: '67', escape: '111', tab: '61' };
async function key(name, k) { if (KEYS[k]) { await sh(name, ['input', 'keyevent', KEYS[k]]); } }
async function home(name) { await sh(name, ['input', 'keyevent', '3']); }

// ---------------------------------------------------------------- apps

async function install(name, apk) { await adb(['-s', await serialOf(name), 'install', '-r', apk], { timeout: 300000 }); }
async function uninstall(name, pkg) { await adb(['-s', await serialOf(name), 'uninstall', pkg], { timeout: 60000 }); }
async function terminate(name, pkg) { await sh(name, ['am', 'force-stop', pkg]).catch(() => {}); }

/** Launches an app by its launcher activity; resolves with its process id when it shows. */
async function launch(name, pkg) {
  const activity = (await sh(name, ['cmd', 'package', 'resolve-activity', '--brief', pkg]).catch(() => '')).trim().split('\n').pop();
  if (activity && activity.includes('/')) { await sh(name, ['am', 'start', '-S', '-n', activity]); }
  else { await sh(name, ['monkey', '-p', pkg, '-c', 'android.intent.category.LAUNCHER', '1']); }
  const pid = await sh(name, ['pidof', pkg]).catch(() => '');
  return Number(pid.trim().split(/\s+/)[0]) || 0;
}

async function apps(name) {
  const text = await sh(name, ['pm', 'list', 'packages', '-3']);
  return text.split('\n').map((l) => l.replace(/^package:/, '').trim()).filter(Boolean).map((bundle) => ({ bundle, name: bundle }));
}

const openUrl = async (name, url) => sh(name, ['am', 'start', '-a', 'android.intent.action.VIEW', '-d', `'${String(url).replace(/'/g, '')}'`]);
const appearance = async (name, mode) => sh(name, ['cmd', 'uimode', 'night', mode === 'dark' ? 'yes' : 'no']);
async function location(name, how) {
  if (how.clear) { return null; }
  return adb(['-s', await serialOf(name), 'emu', 'geo', 'fix', String(Number(how.lon)), String(Number(how.lat))]);
}
async function push() { throw new Error('push notifications are not offered for Android emulators'); }
async function statusBar() { throw new Error('the status bar override is iOS only'); }
async function privacy(name, action, service, pkg) {
  if (!['grant', 'revoke'].includes(action)) { throw new Error('grant or revoke'); }
  await sh(name, ['pm', action, pkg, service.includes('.') ? service : `android.permission.${service.toUpperCase()}`]);
}

/** Records the screen (Android stops a recording after 3 minutes); `stop()` pulls the file. */
async function record(name, file) {
  const serial = await serialOf(name);
  const remote = `/sdcard/faustian-${Date.now()}.mp4`;
  const p = spawn(adbPath(), ['-s', serial, 'shell', 'screenrecord', '--time-limit', '180', remote], { stdio: 'ignore', windowsHide: true });
  await new Promise((r) => setTimeout(r, 800));
  return {
    file,
    stop: async () => {
      await adb(['-s', serial, 'shell', 'pkill', '-INT', 'screenrecord']).catch(() => {});
      await new Promise((r) => { p.on('exit', r); setTimeout(r, 5000); });
      await new Promise((r) => setTimeout(r, 800));
      fs.mkdirSync(path.dirname(file), { recursive: true });
      await adb(['-s', serial, 'pull', remote, file], { timeout: 60000 });
      await adb(['-s', serial, 'shell', 'rm', remote]).catch(() => {});
      return file;
    },
  };
}

/** Follows an app's logcat lines (by its process id), and React Native's JavaScript lines. */
function logStream(name, { pkg }, onLine) {
  let child = null;
  let stopped = false;
  (async () => {
    const serial = await serialOf(name);
    const pid = (await sh(name, ['pidof', pkg]).catch(() => '')).trim().split(/\s+/)[0];
    if (stopped) { return; }
    child = spawn(adbPath(), ['-s', serial, 'logcat', '-v', 'brief', '-T', '1', ...(pid ? [`--pid=${pid}`] : ['ReactNativeJS:V', '*:S'])], { stdio: ['ignore', 'pipe', 'ignore'], windowsHide: true });
    let buf = '';
    child.stdout.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) { const line = buf.slice(0, at).trim(); buf = buf.slice(at + 1); if (line) { onLine({ level: 'default', text: line }); } }
    });
  })().catch(() => {});
  return { stop: () => { stopped = true; if (child) { child.kill(); } } };
}

// ---------------------------------------------------------------- runs

/** The steps of an Android run (Gradle, React Native, Expo), in the Runs job (runs.js). */
async function runSteps(runs, r) {
  const c = r.config;
  const serial = await serialOf(r.device.id);
  const extra = { ANDROID_SERIAL: serial };
  if (c.kind === 'gradle' || c.kind === 'react-native') {
    if (c.kind === 'react-native') { await runs.ensureMetro(r, 'react-native'); await adb(['-s', serial, 'reverse', `tcp:${r.metroPort}`, `tcp:${r.metroPort}`]); }
    const dir = c.kind === 'react-native' ? path.join(r.folder, 'android') : r.folder;
    runs.set(r, { state: 'building', step: 'build' });
    const gradlew = path.join(dir, os.platform() === 'win32' ? 'gradlew.bat' : 'gradlew');
    await runs.step(r, 'gradle', gradlew, [`:${c.module || 'app'}:installDebug`], { cwd: dir, env: { ...extra, ...(r.metroPort ? { RCT_METRO_PORT: String(r.metroPort) } : {}) } });
    const pkg = c.bundle;
    if (!pkg) { throw new Error('the application id was not found; set "bundle" in runs.json'); }
    runs.set(r, { state: 'launching', step: 'launch', bundle: pkg });
    await launch(r.device.id, pkg);
    r.logStream = logStream(r.device.id, { pkg }, (e) => runs.line(r, 'app', e.text));
    r.stops.push(() => { if (r.logStream) { r.logStream.stop(); } });
    runs.set(r, { state: 'running', step: '' });
    return;
  }
  if (c.kind === 'expo') {
    const m = await runs.ensureMetro(r, c.build === 'expo-go' ? 'go' : 'dev-client');
    await adb(['-s', serial, 'reverse', `tcp:${m.port}`, `tcp:${m.port}`]);
    if (c.build === 'expo-go') {
      runs.set(r, { state: 'launching', step: 'launch', bundle: 'host.exp.exponent' });
      const has = (await apps(r.device.id).catch(() => [])).some((a) => a.bundle === 'host.exp.exponent');
      if (!has) { throw new Error('Expo Go is not installed on this emulator; install it once with `npx expo start --android`'); }
      await openUrl(r.device.id, `exp://127.0.0.1:${m.port}`);
      runs.set(r, { state: 'running', step: '' });
      return;
    }
    runs.set(r, { state: 'building', step: 'fingerprint' });
    const print = await runs.fingerprint(r);
    const key = `${r.folder}|${r.device.id}`;
    const state = runs.o.state;
    state.fingerprints = state.fingerprints || {};
    const last = state.fingerprints[key];
    const pkg = c.bundle || (last && last.bundle) || '';
    const installed = pkg && (await apps(r.device.id).catch(() => [])).some((a) => a.bundle === pkg);
    if (!(print && last && last.hash === print && installed)) {
      runs.set(r, { state: 'building', step: 'build', native: true });
      await runs.step(r, 'expo', env.tools().npx || 'npx', ['expo', 'run:android', '--device', r.device.id, '--port', String(m.port), '--no-bundler'], { env: extra });
      if (print) { state.fingerprints[key] = { hash: print, bundle: pkg, at: Date.now() }; runs.o.save(); }
    } else { runs.set(r, { native: false }); }
    const slug = (() => { try { return JSON.parse(fs.readFileSync(path.join(r.folder, 'app.json'), 'utf8')).expo.slug; } catch { return ''; } })();
    const scheme = c.scheme || (slug ? `exp+${slug}` : '');
    runs.set(r, { state: 'launching', step: 'launch', bundle: pkg });
    await openUrl(r.device.id, `${scheme}://expo-development-client/?url=${encodeURIComponent(`http://127.0.0.1:${m.port}`)}`);
    runs.set(r, { state: 'running', step: '' });
    return;
  }
  throw new Error(`${c.kind} does not run on Android`);
}

module.exports = {
  parseIni, imageName, parseAdbDevices, inputText, avds, avdHome, list, boot, shutdown, shutdownDetached, erase, remove, create,
  screenshot, canStream, tap, swipe, type, key, home, install, uninstall, terminate, launch, apps, openUrl, appearance,
  location, push, statusBar, privacy, record, logStream, runSteps,
};
