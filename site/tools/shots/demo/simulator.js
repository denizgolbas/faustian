// The simulator of the website's captures: a device of its own, made for the capture and deleted
// after it, and a stand-in for `xcrun` that shows Faustian that device only.
//
// - The device is named "Faustian Shots". Only a device of that name is ever booted, shut down or
//   deleted here; the simulators that are already there (and any that is running) are left alone.
// - This computer's other simulators may be named after real projects, so the scratch Faustian
//   must not list them (nor ever boot or shut one down). It finds `xcrun` on its PATH: a folder
//   with the stand-in is put first.
//   `xcrun simctl list` then answers with the capture's device alone, under a plain name
//   ("iPhone 17"); every other command goes to the real xcrun unchanged.
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const NAME = 'Faustian Shots';
const SHOWN = 'iPhone 17';
const XCRUN = '/usr/bin/xcrun';
const simctl = (args, opts = {}) => execFileSync(XCRUN, ['simctl', ...args], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], timeout: 300000, ...opts });

/** The devices named "Faustian Shots" (one left behind by a capture that was stopped, usually none). */
function mine() {
  const all = JSON.parse(simctl(['list', 'devices', '-j'])).devices;
  return Object.values(all).flat().filter((d) => d.name === NAME);
}

/** Deletes every device named "Faustian Shots". */
function remove() {
  for (const d of mine()) {
    try { simctl(['shutdown', d.udid]); } catch { /* not booted */ }
    simctl(['delete', d.udid]);
  }
}

/** Makes the device (an iPhone 17 on the newest iOS here), boots it and tidies its status bar. */
function create() {
  remove();
  const runtimes = JSON.parse(simctl(['list', 'runtimes', '-j'])).runtimes.filter((r) => r.isAvailable !== false && /iOS/.test(r.name));
  const runtime = runtimes.sort((a, b) => String(b.version).localeCompare(String(a.version), undefined, { numeric: true }))[0];
  if (!runtime) { throw new Error('no iOS simulator runtime is installed (Xcode > Settings > Components)'); }
  const type = (runtime.supportedDeviceTypes || []).find((t) => t.name === SHOWN) || (runtime.supportedDeviceTypes || []).find((t) => /^iPhone/.test(t.name));
  if (!type) { throw new Error(`${runtime.name} has no iPhone to make`); }
  const udid = simctl(['create', NAME, type.identifier, runtime.identifier]).trim();
  simctl(['boot', udid]);
  simctl(['bootstatus', udid, '-b']);
  simctl(['ui', udid, 'appearance', 'dark']);
  simctl(['status_bar', udid, 'override', '--time', '9:41', '--batteryState', 'charged', '--batteryLevel', '100', '--cellularMode', 'active', '--cellularBars', '4', '--wifiBars', '3', '--dataNetwork', 'wifi']);
  return { udid, name: SHOWN, runtime: runtime.name };
}

/** Writes the stand-ins into `dir` and returns the environment (PATH, SHELL) that puts them first. */
function shim(dir, udid) {
  fs.mkdirSync(dir, { recursive: true });
  const js = path.join(dir, 'xcrun.js');
  fs.writeFileSync(js, `// Made by site/tools/shots/demo/simulator.js: shows one simulator only.
const { spawn, execFileSync } = require('child_process');
const args = process.argv.slice(2);
if (args[0] === 'simctl' && args[1] === 'list' && args.includes('-j')) {
  const data = JSON.parse(execFileSync(${JSON.stringify(XCRUN)}, args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 }));
  for (const [runtime, devices] of Object.entries(data.devices || {})) {
    data.devices[runtime] = devices.filter((d) => d.udid === ${JSON.stringify(udid)}).map((d) => ({ ...d, name: ${JSON.stringify(SHOWN)} }));
  }
  process.stdout.write(JSON.stringify(data));
} else {
  const child = spawn(${JSON.stringify(XCRUN)}, args, { stdio: 'inherit' });
  for (const s of ['SIGINT', 'SIGTERM', 'SIGHUP']) { process.on(s, () => child.kill(s)); }
  child.on('exit', (code, signal) => process.exit(signal ? 1 : code));
}
`);
  const sh = path.join(dir, 'xcrun');
  fs.writeFileSync(sh, `#!/bin/sh\nexec ${JSON.stringify(process.execPath)} ${JSON.stringify(js)} "$@"\n`);
  fs.chmodSync(sh, 0o755);
  // Faustian asks the login shell for its PATH, and macOS's login shells put /usr/bin first: a
  // stand-in for the shell answers with the environment it was given, the stand-in xcrun first.
  const shell = path.join(dir, 'shell');
  fs.writeFileSync(shell, '#!/bin/sh\nexec /usr/bin/env -0\n');
  fs.chmodSync(shell, 0o755);
  return { PATH: `${dir}${path.delimiter}${process.env.PATH}`, SHELL: shell };
}

module.exports = { NAME, SHOWN, create, remove, shim };
