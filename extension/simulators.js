// The iOS simulators running on this Mac, for the preview panel: which are booted, a picture of a
// screen, and touches and typing sent to it. Pictures come from Xcode's own `simctl`; touches and
// typing need idb (with its companion), and without it a simulator can only be watched.
const os = require('os');
const path = require('path');
const fs = require('fs');
const { execFile } = require('child_process');

/** Where screen pictures are written; the preview panel may read from here. */
const DIR = path.join(os.tmpdir(), 'faustian-sim');

/** Runs a program and resolves with its output; rejects when it fails or takes too long. */
function run(cmd, args, timeout = 8000) {
  return new Promise((resolve, reject) => {
    execFile(cmd, args, { timeout, maxBuffer: 8 * 1024 * 1024 }, (err, stdout) => (err ? reject(err) : resolve(String(stdout))));
  });
}

/** "com.apple.CoreSimulator.SimRuntime.iOS-26-5" → "iOS 26.5". */
function runtimeName(id) {
  const m = /SimRuntime\.([A-Za-z]+)-([\d-]+)$/.exec(id || '');
  return m ? `${m[1]} ${m[2].replace(/-/g, '.')}` : '';
}

/**
 * The booted simulators, by name. Empty off macOS or without Xcode.
 * @returns {Promise<{udid: string, name: string, runtime: string}[]>}
 */
async function booted() {
  if (process.platform !== 'darwin') { return []; }
  try {
    const data = JSON.parse(await run('xcrun', ['simctl', 'list', 'devices', 'booted', '-j']));
    const out = [];
    for (const [runtime, devices] of Object.entries(data.devices || {})) {
      for (const d of devices) {
        if (d.state === 'Booted' && d.udid) { out.push({ udid: d.udid, name: d.name || d.udid, runtime: runtimeName(runtime) }); }
      }
    }
    return out.sort((a, b) => a.name.localeCompare(b.name));
  } catch {
    return [];
  }
}

let turn = 0;

/**
 * Takes a picture of a simulator's screen. Two files are used in turn, so the panel never reads one
 * that is still being written.
 * @returns {Promise<string>} The picture's path.
 */
async function shot(udid) {
  fs.mkdirSync(DIR, { recursive: true });
  turn = (turn + 1) % 2;
  const file = path.join(DIR, `${udid.replace(/[^\w-]/g, '')}-${turn}.jpg`);
  await run('xcrun', ['simctl', 'io', udid, 'screenshot', '--type=jpeg', file]);
  return file;
}

let idbChecked = 0;
let idbOk = false;

/** True when idb can drive simulators here (checked at most once a minute). */
async function canTouch() {
  if (process.platform !== 'darwin') { return false; }
  if (Date.now() - idbChecked < 60000) { return idbOk; }
  idbChecked = Date.now();
  try { await run('idb', ['list-targets'], 15000); idbOk = true; } catch { idbOk = false; }
  return idbOk;
}

/** Screen size in points per simulator, which is what idb's touches are given in. */
const sizes = new Map();

async function pointsOf(udid) {
  if (sizes.has(udid)) { return sizes.get(udid); }
  const text = await run('idb', ['describe', '--udid', udid, '--json'], 15000);
  const w = Number((/"width_points"\s*:\s*([\d.]+)/.exec(text) || [])[1]);
  const h = Number((/"height_points"\s*:\s*([\d.]+)/.exec(text) || [])[1]);
  if (!w || !h) { throw new Error('screen size not found'); }
  const size = { w, h };
  sizes.set(udid, size);
  return size;
}

const at = (size, fx, fy) => [String(Math.round(Math.min(1, Math.max(0, fx)) * size.w)), String(Math.round(Math.min(1, Math.max(0, fy)) * size.h))];

/** A touch at a point given as fractions of the screen's width and height. */
async function tap(udid, fx, fy) {
  const size = await pointsOf(udid);
  await run('idb', ['ui', 'tap', '--udid', udid, ...at(size, fx, fy)]);
}

/** A swipe between two points given as fractions of the screen. */
async function swipe(udid, fx1, fy1, fx2, fy2) {
  const size = await pointsOf(udid);
  await run('idb', ['ui', 'swipe', '--udid', udid, ...at(size, fx1, fy1), ...at(size, fx2, fy2), '--duration', '0.25']);
}

/** Types text into whatever has the focus in the simulator. */
async function type(udid, text) {
  await run('idb', ['ui', 'text', '--udid', udid, text]);
}

/** HID key codes of the keys passed on one by one. */
const KEYS = { return: '40', delete: '42', escape: '41', tab: '43' };

async function key(udid, name) {
  if (KEYS[name]) { await run('idb', ['ui', 'key', '--udid', udid, KEYS[name]]); }
}

/** The home button. */
async function home(udid) {
  await run('idb', ['ui', 'button', '--udid', udid, 'HOME']);
}

/** Brings the Simulator app to the front. */
function front() {
  execFile('open', ['-a', 'Simulator'], () => {});
}

module.exports = { DIR, booted, shot, canTouch, tap, swipe, type, key, home, front };
