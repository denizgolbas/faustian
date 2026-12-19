// iOS simulators through Xcode's `simctl`, and touches and typing through idb. Grown out of the old
// simulators.js: listing, booting, creating and erasing devices, installing and launching apps,
// links, pushes, location, appearance, the status bar, privacy, screenshots, video and app logs.
// No `vscode` here: this runs in the hub.
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const env = require('./env');
const { run } = require('./exec');

const xcrun = () => env.tools().xcrun || 'xcrun';
const simctl = (args, opts) => run(xcrun(), ['simctl', ...args], opts);

/** "com.apple.CoreSimulator.SimRuntime.iOS-26-5" → "iOS 26.5". */
function runtimeName(id) {
  const m = /SimRuntime\.([A-Za-z]+)-([\d-]+)$/.exec(id || '');
  return m ? `${m[1]} ${m[2].replace(/-/g, '.')}` : '';
}

/** simctl's states, in Faustian's words. */
const STATES = { Booted: 'booted', Shutdown: 'shutdown', Booting: 'booting', 'Shutting Down': 'shutting-down', Creating: 'creating' };

/**
 * The runtimes from `simctl list runtimes -j`.
 * @returns {{id: string, name: string, version: string, platform: string, available: boolean, deviceTypes: {id: string, name: string, family: string}[]}[]}
 */
function parseRuntimes(json) {
  const data = typeof json === 'string' ? JSON.parse(json) : json;
  return (data.runtimes || []).map((r) => ({
    id: r.identifier,
    name: r.name || runtimeName(r.identifier),
    version: r.version || '',
    platform: r.platform || (runtimeName(r.identifier).split(' ')[0] || ''),
    available: r.isAvailable !== false,
    deviceTypes: (r.supportedDeviceTypes || []).map((d) => ({ id: d.identifier, name: d.name, family: d.productFamily || '' })),
  }));
}

/**
 * The devices from `simctl list devices -j`, with their runtimes' names and device types'.
 * @returns {{udid: string, name: string, platform: 'ios', kind: 'simulator', runtime: string, runtimeId: string, deviceType: string, deviceTypeId: string, family: string, state: string, available: boolean, lastBootedAt: string, dataPath: string}[]}
 */
function parseDevices(json, runtimes = []) {
  const data = typeof json === 'string' ? JSON.parse(json) : json;
  const typeNames = new Map();
  for (const r of runtimes) { for (const d of r.deviceTypes) { typeNames.set(d.id, d); } }
  const out = [];
  for (const [runtimeId, devices] of Object.entries(data.devices || {})) {
    const rt = runtimes.find((r) => r.id === runtimeId);
    for (const d of devices || []) {
      if (!d.udid) { continue; }
      const type = typeNames.get(d.deviceTypeIdentifier);
      const typeName = type ? type.name : String(d.deviceTypeIdentifier || '').replace(/^.*SimDeviceType\./, '').replace(/-/g, ' ');
      out.push({
        udid: d.udid,
        name: d.name || d.udid,
        platform: 'ios',
        kind: 'simulator',
        runtime: rt ? rt.name : runtimeName(runtimeId),
        runtimeId,
        os: (rt ? rt.platform : runtimeName(runtimeId).split(' ')[0]) || 'iOS',
        deviceType: typeName,
        deviceTypeId: d.deviceTypeIdentifier || '',
        family: type ? type.family : (/iPad/.test(typeName) ? 'iPad' : /iPhone/.test(typeName) ? 'iPhone' : ''),
        state: STATES[d.state] || String(d.state || '').toLowerCase(),
        available: d.isAvailable !== false,
        lastBootedAt: d.lastBootedAt || '',
        dataPath: d.dataPath || '',
      });
    }
  }
  return out.sort((a, b) => a.name.localeCompare(b.name) || a.runtime.localeCompare(b.runtime));
}

/** Every simulator with its runtime, and the runtimes. Empty off macOS or without Xcode. */
async function list() {
  if (process.platform !== 'darwin') { return { devices: [], runtimes: [] }; }
  const [d, r] = await Promise.all([simctl(['list', 'devices', '-j']), simctl(['list', 'runtimes', '-j'])]);
  const runtimes = parseRuntimes(r);
  return { devices: parseDevices(d, runtimes), runtimes };
}

/** The booted simulators only, quickly (the preview checks this often). */
async function booted() {
  if (process.platform !== 'darwin') { return []; }
  try { return parseDevices(await simctl(['list', 'devices', 'booted', '-j'])).filter((d) => d.state === 'booted'); } catch { return []; }
}

/** Boots a simulator and waits until it is usable. The Simulator app is not opened. */
async function boot(udid) {
  try { await simctl(['boot', udid], { timeout: 60000 }); }
  catch (err) { if (!/current state: Booted/i.test(err.message)) { throw err; } }
  await simctl(['bootstatus', udid, '-b'], { timeout: 240000 });
}

const shutdown = (udid) => simctl(['shutdown', udid], { timeout: 60000 }).catch((err) => { if (!/current state: Shutdown/i.test(err.message)) { throw err; } });
/** A shutdown that carries on after the hub has exited. */
function shutdownDetached(udid) { spawn(xcrun(), ['simctl', 'shutdown', udid], { env: env.tools().env, stdio: 'ignore', detached: true }).unref(); }
/** Makes a device; resolves with its UDID. */
async function create(name, deviceTypeId, runtimeId) { return (await simctl(['create', name, deviceTypeId, runtimeId], { timeout: 60000 })).trim(); }
/** Copies a shut-down device with its apps and settings; resolves with the copy's UDID. */
async function clone(udid, name) { return (await simctl(['clone', udid, name], { timeout: 300000 })).trim(); }
const erase = (udid) => simctl(['erase', udid], { timeout: 120000 });
const remove = (udid) => simctl(['delete', udid], { timeout: 120000 });

const install = (udid, app) => simctl(['install', udid, app], { timeout: 300000 });
const uninstall = (udid, bundle) => simctl(['uninstall', udid, bundle], { timeout: 60000 });
const terminate = (udid, bundle) => simctl(['terminate', udid, bundle], { timeout: 20000 }).catch(() => {});

/** "dev.faustian.tiny: 12345" → 12345. */
function parseLaunch(text) { const m = /:\s*(\d+)\s*$/.exec(String(text).trim()); return m ? Number(m[1]) : 0; }

/** Launches an app, ending a copy already running; resolves with its process id. */
async function launch(udid, bundle, args = [], extraEnv = {}) {
  // simctl passes SIMCTL_CHILD_* variables on to the app.
  const childEnv = Object.fromEntries(Object.entries(extraEnv).map(([k, v]) => [`SIMCTL_CHILD_${k}`, String(v)]));
  return parseLaunch(await simctl(['launch', '--terminate-running-process', udid, bundle, ...args], { timeout: 60000, env: childEnv }));
}

const openUrl = (udid, url) => simctl(['openurl', udid, url], { timeout: 20000 });
/** A push notification; `payload` is the JSON text (with `aps`). */
const push = (udid, bundle, payload) => simctl(['push', udid, bundle, '-'], { input: payload, timeout: 20000 });
const appearance = (udid, mode) => simctl(['ui', udid, 'appearance', mode], { timeout: 20000 });

/** Location: a point, a route of points at a speed, or cleared. */
async function location(udid, how) {
  if (how.clear) { return simctl(['location', udid, 'clear']); }
  if (how.route && how.route.length > 1) {
    return simctl(['location', udid, 'start', `--speed=${Number(how.speed) || 20}`, ...how.route.map((p) => `${p.lat},${p.lon}`)]);
  }
  return simctl(['location', udid, 'set', `${Number(how.lat)},${Number(how.lon)}`]);
}

/** A clean status bar for screenshots (9:41, full battery and signal), or back to the real one. */
function statusBar(udid, clear) {
  if (clear) { return simctl(['status_bar', udid, 'clear']); }
  return simctl(['status_bar', udid, 'override', '--time', '9:41', '--batteryState', 'charged', '--batteryLevel', '100', '--cellularMode', 'active', '--cellularBars', '4', '--wifiBars', '3', '--dataNetwork', 'wifi']);
}

const PRIVACY = new Set(['all', 'calendar', 'contacts-limited', 'contacts', 'location', 'location-always', 'photos-add', 'photos', 'media-library', 'microphone', 'motion', 'reminders', 'siri']);
function privacy(udid, action, service, bundle) {
  if (!['grant', 'revoke', 'reset'].includes(action) || !PRIVACY.has(service)) { throw new Error(`unknown privacy change: ${action} ${service}`); }
  return simctl(['privacy', udid, action, service, ...(bundle ? [bundle] : [])]);
}

/** A picture of the screen, as JPEG or PNG, written to `file`. */
const screenshot = (udid, file, type = 'jpeg') => simctl(['io', udid, 'screenshot', `--type=${type}`, file], { timeout: 20000 });

/**
 * Records the screen to an H.264 file. Resolves once recording has started, with a handle whose
 * `stop()` ends it properly (SIGINT, so the file is finished) and resolves with the file.
 */
function record(udid, file) {
  return new Promise((resolve, reject) => {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    const child = spawn(xcrun(), ['simctl', 'io', udid, 'recordVideo', '--codec=h264', '--force', file], { env: env.tools().env, stdio: ['ignore', 'ignore', 'pipe'] });
    let err = '';
    let started = false;
    let ended = null;
    const done = new Promise((r) => { ended = r; });
    child.on('exit', (code) => { ended(code); if (!started) { reject(new Error(err.trim().split('\n').pop() || `recording failed (${code})`)); } });
    child.on('error', (e) => { if (!started) { reject(e); } });
    child.stderr.on('data', (d) => {
      err += d;
      if (!started && /Recording started/i.test(err)) {
        started = true;
        resolve({ file, child, stop: async () => { child.kill('SIGINT'); await Promise.race([done, new Promise((r) => setTimeout(r, 8000))]); return file; } });
      }
    });
  });
}

/**
 * Follows an app's log lines (`log stream` inside the simulator). `onLine` gets
 * `{time, level, process, subsystem, text}`; resolves with a handle to stop it.
 */
function logStream(udid, { process: proc, subsystem, level }, onLine) {
  const parts = [];
  if (proc) { parts.push(`process == "${String(proc).replace(/"/g, '')}"`); }
  if (subsystem) { parts.push(`subsystem == "${String(subsystem).replace(/"/g, '')}"`); }
  const predicate = parts.join(' OR ') || 'TRUEPREDICATE';
  const child = spawn(xcrun(), ['simctl', 'spawn', udid, 'log', 'stream', '--style', 'ndjson', '--level', level || 'info', '--predicate', predicate], { env: env.tools().env, stdio: ['ignore', 'pipe', 'ignore'] });
  let buf = '';
  child.stdout.on('data', (d) => {
    buf += d;
    let at;
    while ((at = buf.indexOf('\n')) >= 0) {
      const line = buf.slice(0, at);
      buf = buf.slice(at + 1);
      const entry = parseLogLine(line);
      if (entry) { onLine(entry); }
    }
  });
  child.on('error', () => {});
  return { stop: () => child.kill() };
}

/** One line of `log stream --style ndjson`, or null for the header and anything else. */
function parseLogLine(line) {
  let j;
  try { j = JSON.parse(line); } catch { return null; }
  if (!j || typeof j.eventMessage !== 'string') { return null; }
  return {
    time: j.timestamp || '',
    level: String(j.messageType || 'Default').toLowerCase(),
    process: path.basename(j.processImagePath || ''),
    subsystem: j.subsystem || '',
    text: j.eventMessage,
  };
}

/** An app bundle's identifier, executable and URL schemes, from its Info.plist. */
async function appInfo(app) {
  const plist = path.join(app, 'Info.plist');
  const json = JSON.parse(await run('plutil', ['-convert', 'json', '-o', '-', plist]));
  const schemes = [];
  for (const t of json.CFBundleURLTypes || []) { schemes.push(...(t.CFBundleURLSchemes || [])); }
  return { bundle: json.CFBundleIdentifier || '', executable: json.CFBundleExecutable || '', name: json.CFBundleDisplayName || json.CFBundleName || '', schemes };
}

/** The apps installed on a device, user apps only, as `{bundle, name, path}`. */
async function apps(udid) {
  const text = await simctl(['listapps', udid], { timeout: 20000 });
  // listapps prints an old-style plist; plutil turns it into JSON.
  const json = JSON.parse(await run('plutil', ['-convert', 'json', '-o', '-', '-'], { input: text }));
  return Object.entries(json).filter(([, a]) => a.ApplicationType === 'User').map(([bundle, a]) => ({ bundle, name: a.CFBundleDisplayName || a.CFBundleName || bundle, path: a.Path || '' }));
}

// ---------------------------------------------------------------- idb: touches and typing

let idbChecked = 0;
let idbOk = false;

/** True when idb can drive simulators here (checked at most once a minute). */
async function canTouch() {
  if (process.platform !== 'darwin' || !env.tools().idb) { return false; }
  if (Date.now() - idbChecked < 60000) { return idbOk; }
  idbChecked = Date.now();
  try { await run(env.tools().idb, ['list-targets'], { timeout: 15000 }); idbOk = true; } catch { idbOk = false; }
  return idbOk;
}

const idb = (args, timeout = 15000) => run(env.tools().idb || 'idb', args, { timeout });

/** Screen size in points per simulator, which is what idb's touches are given in. */
const sizes = new Map();

async function pointsOf(udid) {
  if (sizes.has(udid)) { return sizes.get(udid); }
  const text = await idb(['describe', '--udid', udid, '--json']);
  const w = Number((/"width_points"\s*:\s*([\d.]+)/.exec(text) || [])[1]);
  const h = Number((/"height_points"\s*:\s*([\d.]+)/.exec(text) || [])[1]);
  if (!w || !h) { throw new Error('screen size not found'); }
  const size = { w, h };
  sizes.set(udid, size);
  return size;
}

const at = (size, fx, fy) => [String(Math.round(Math.min(1, Math.max(0, fx)) * size.w)), String(Math.round(Math.min(1, Math.max(0, fy)) * size.h))];

/** A touch at a point given as fractions of the screen's width and height. */
async function tap(udid, fx, fy) { await idb(['ui', 'tap', '--udid', udid, ...at(await pointsOf(udid), fx, fy)]); }

/** A swipe between two points given as fractions of the screen. */
async function swipe(udid, fx1, fy1, fx2, fy2) {
  const size = await pointsOf(udid);
  await idb(['ui', 'swipe', '--udid', udid, ...at(size, fx1, fy1), ...at(size, fx2, fy2), '--duration', '0.25']);
}

/** Types text into whatever has the focus in the simulator. */
const type = (udid, text) => idb(['ui', 'text', '--udid', udid, text]);

/** HID key codes of the keys passed on one by one. */
const KEYS = { return: '40', delete: '42', escape: '41', tab: '43' };
async function key(udid, name) { if (KEYS[name]) { await idb(['ui', 'key', '--udid', udid, KEYS[name]]); } }

/** The home button. */
const home = (udid) => idb(['ui', 'button', '--udid', udid, 'HOME']);

/** The idb MJPEG stream of a simulator's screen: a long-running process writing JPEGs to stdout. */
function videoStream(udid, { fps = 15, scale = 0.5, quality = 0.6 } = {}) {
  return spawn(env.tools().idb || 'idb', ['video-stream', '--udid', udid, '--format', 'mjpeg', '--fps', String(fps), '--scale-factor', String(scale), '--compression-quality', String(quality)], { env: env.tools().env, stdio: ['ignore', 'pipe', 'ignore'] });
}

/**
 * iOS asks "Open in “App”?" when a link opens an app from outside (simctl openurl included).
 * Faustian opened the link on the user's or an agent's behalf, so with idb it answers the question
 * itself: an alert naming an app in quotes, with two buttons, gets its second (Open) tapped. The
 * check is by shape, not by words, so it works in every language. Resolves true when it tapped.
 */
async function confirmOpen(udid, { wait = 3000 } = {}) {
  if (!env.tools().idb) { return false; }
  // The question takes a moment to appear; once it has, it is answered until it is gone (a tap
  // while it is still sliding in can miss).
  let until = Date.now() + wait;
  let tapped = false;
  while (Date.now() < until) {
    let items = [];
    try { items = JSON.parse(await idb(['ui', 'describe-all', '--udid', udid], 10000)); } catch { return tapped; }
    const quoted = items.some((e) => e.type === 'StaticText' && /^[“"].+[”"]/.test(e.AXLabel || ''));
    const buttons = items.filter((e) => e.type === 'Button' && e.frame);
    if (!(quoted && buttons.length === 2)) {
      if (tapped) { return true; }
      await new Promise((r) => setTimeout(r, 300));
      continue;
    }
    if (!tapped) { until = Math.max(until, Date.now() + 5000); await new Promise((r) => setTimeout(r, 500)); }
    const b = buttons.sort((x, y) => x.frame.x - y.frame.x)[1];
    await idb(['ui', 'tap', '--udid', udid, String(Math.round(b.frame.x + b.frame.width / 2)), String(Math.round(b.frame.y + b.frame.height / 2))]);
    tapped = true;
    await new Promise((r) => setTimeout(r, 700));
  }
  return tapped;
}

/** Brings the Simulator app to the front, showing this device. */
function front(udid) {
  const args = ['-a', 'Simulator', ...(udid ? ['--args', '-CurrentDeviceUDID', udid] : [])];
  spawn('open', args, { stdio: 'ignore', detached: true }).unref();
}

module.exports = {
  runtimeName, parseRuntimes, parseDevices, parseLaunch, parseLogLine,
  list, booted, boot, shutdown, shutdownDetached, create, clone, erase, remove, install, uninstall, launch, terminate,
  openUrl, push, appearance, location, statusBar, privacy, screenshot, record, logStream, appInfo, apps,
  canTouch, tap, swipe, type, key, home, videoStream, front, confirmOpen,
};
