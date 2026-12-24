// Devices in the preview, not in windows of their own (faustian.devices.inPreview): a folder of small
// shell programs put first on the PATH of the agents' sessions, Faustian's terminals and Faustian's
// own runs. Each stands in for a tool that brings up a Simulator.app or emulator window:
//
// - `open` swallows `open -a Simulator` (Expo, `open <Xcode>/…/Simulator.app` (React Native) and
//   `open -b com.apple.iphonesimulator`, and asks the hub to show the device in the preview instead;
// - `osascript` answers Expo's "is Simulator running?" with yes, and swallows its `tell application
//   "Simulator" to activate` and its "bring the emulator's window to the front";
// - `xcrun` passes everything on, and after `xcrun simctl boot <device>` asks the hub to show it;
// - `emulator` starts an AVD with -no-window (Expo and React Native find it on the PATH when
//   ANDROID_HOME is not set; with ANDROID_HOME they run the SDK's own, which the hub's watcher
//   handles, see devices/windows.js).
//
// Everything else goes to the real tool unchanged. The folder stays on the PATH of sessions already
// running when the setting is turned off, so each program checks a marker (`.off`) first and is
// then the real tool. Linux gets `emulator` only; Windows none. No `vscode` here.
const fs = require('fs');
const os = require('os');
const path = require('path');

/** The shims' folder, in Faustian's data folder of the current home. */
const DIR = () => path.join(os.homedir(), '.faustian', 'devices', 'shims');
const OFF = '.off';

/** A value as one single-quoted sh word. */
const q = (s) => `'${String(s).replace(/'/g, '\'\\\'\'')}'`;

/** What every shim starts with: where things are, `surface` (ask the hub), and the off switch. */
function head(name, o) {
  return `#!/bin/sh
# Faustian's ${name} (faustian.devices.inPreview): devices show in Faustian's preview instead of
# windows of their own. Written by Faustian at every start; changes here are lost.
DIR=${q(o.dir)}
REAL=${q(o.real || '')}
NODE=${q(o.node)}
SURFACE=${q(o.surface)}
surface() {
  [ -n "$FAUSTIAN_SHIM_QUIET" ] && return 0
  ( ELECTRON_RUN_AS_NODE=1 "$NODE" "$SURFACE" "$@" </dev/null >/dev/null 2>&1 & )
}
`;
}

const OPEN = `[ -e "$DIR/${OFF}" ] && exec "$REAL" "$@"
want=''; udid=''; prev=''; after=''
for a in "$@"; do
  if [ -n "$after" ]; then
    [ "$prev" = "-CurrentDeviceUDID" ] && udid="$a"
  else
    case "$prev" in
      -a) case "$a" in Simulator|Simulator.app|*/Simulator.app|*/Simulator.app/) want=1 ;; esac ;;
      -b) [ "$a" = com.apple.iphonesimulator ] && want=1 ;;
      *) case "$a" in
           --args) after=1 ;;
           -*) ;;
           *Simulator.app|*Simulator.app/) want=1 ;;
         esac ;;
    esac
  fi
  prev="$a"
done
[ -z "$want" ] && exec "$REAL" "$@"
if [ -n "$udid" ]; then surface --platform ios --why open --device "$udid"; else surface --platform ios --why open; fi
exit 0
`;

const OSASCRIPT = `[ -e "$DIR/${OFF}" ] && exec "$REAL" "$@"
script=''; prev=''
for a in "$@"; do
  [ "$prev" = "-e" ] && script="$script
$a"
  prev="$a"
done
case "$script" in
  *'count processes whose name is "Simulator"'*) echo 1; exit 0 ;;
  *'"Simulator"'*)
    case "$script" in
      *quit*) ;;
      *activate*|*launch*|*reopen*) surface --platform ios --why activate; exit 0 ;;
    esac ;;
  *'set frontmost of the first process whose unix id is '*)
    pid=$(printf '%s' "$script" | sed -n 's/.*unix id is \\([0-9][0-9]*\\).*/\\1/p' | head -n 1)
    case "$(ps -p "$pid" -o comm= 2>/dev/null)" in *qemu-system*) exit 0 ;; esac ;;
esac
exec "$REAL" "$@"
`;

const XCRUN = `[ -e "$DIR/${OFF}" ] && exec "$REAL" "$@"
if [ "$1" = simctl ] && [ "$2" = boot ] && [ -n "$3" ]; then
  "$REAL" "$@"
  code=$?
  [ "$code" = 0 ] && surface --platform ios --why boot --device "$3"
  exit "$code"
fi
exec "$REAL" "$@"
`;

const EMULATOR = `for d in "$ANDROID_HOME" "$ANDROID_SDK_ROOT"; do
  if [ -n "$d" ] && [ -x "$d/emulator/emulator" ] && [ "$d/emulator/emulator" != "$0" ]; then REAL="$d/emulator/emulator"; break; fi
done
[ -x "$REAL" ] || { echo "emulator: the Android emulator was not found (set ANDROID_HOME)" >&2; exit 127; }
[ -e "$DIR/${OFF}" ] && exec "$REAL" "$@"
launch=''; nowin=''; avd=''; prev=''
for a in "$@"; do
  [ "$a" = -qemu ] && break
  case "$a" in
    @*) launch=1; avd="\${a#@}" ;;
    -avd) launch=1 ;;
    -no-window) nowin=1 ;;
  esac
  [ "$prev" = -avd ] && avd="$a"
  prev="$a"
done
[ -z "$launch" ] && exec "$REAL" "$@"
if [ -n "$avd" ]; then surface --platform android --why emulator --device "$avd"; else surface --platform android --why emulator; fi
[ -n "$nowin" ] && exec "$REAL" "$@"
exec "$REAL" -no-window "$@"
`;

/**
 * The shims for a system, as `{name: text}`.
 * @param {{dir: string, node: string, surface: string, emulator?: string, real?: object}} o
 *   `node`: a Node (Faustian's own, run with ELECTRON_RUN_AS_NODE); `surface`: devices/surface.js;
 *   `emulator`: the SDK's emulator; `real`: other tools' real paths (tests give fakes).
 */
function scripts(o, platform = process.platform) {
  const real = { open: '/usr/bin/open', osascript: '/usr/bin/osascript', xcrun: '/usr/bin/xcrun', ...(o.real || {}) };
  const out = {};
  if (platform === 'darwin') {
    out.open = head('open', { ...o, real: real.open }) + OPEN;
    out.osascript = head('osascript', { ...o, real: real.osascript }) + OSASCRIPT;
    out.xcrun = head('xcrun', { ...o, real: real.xcrun }) + XCRUN;
  }
  if (platform !== 'win32' && (o.emulator || real.emulator)) { out.emulator = head('emulator', { ...o, real: o.emulator || real.emulator }) + EMULATOR; }
  return out;
}

/**
 * Writes the shims (only what changed) and the off marker. Returns the folder, or '' when there is
 * nothing to put on a PATH (Windows, or the setting is off).
 * @param {{on: boolean, node: string, surface: string, emulator?: string, real?: object, dir?: string}} o
 */
function install(o) {
  if (process.platform === 'win32') { return ''; }
  const dir = o.dir || DIR();
  // Faustian 3 regenerates these: this window leaves what is there as it is.
  if (!o.dir && !require('../ownerguard').allow('shims', { quiet: true })) { return o.on && fs.existsSync(dir) ? dir : ''; }
  fs.mkdirSync(dir, { recursive: true });
  const want = scripts({ ...o, dir });
  for (const [name, text] of Object.entries(want)) {
    const file = path.join(dir, name);
    let now = '';
    try { now = fs.readFileSync(file, 'utf8'); } catch { /* new */ }
    if (now !== text) {
      // Several windows may write at once: each through a file of its own, renamed into place.
      const tmp = `${file}.${process.pid}.tmp`;
      fs.writeFileSync(tmp, text, { mode: 0o755 });
      fs.renameSync(tmp, file);
    }
  }
  // A shim no longer wanted (the SDK went away) is removed, so the PATH finds the real tool again.
  for (const name of ['open', 'osascript', 'xcrun', 'emulator']) {
    if (!want[name]) { try { fs.unlinkSync(path.join(dir, name)); } catch { /* not there */ } }
  }
  const off = path.join(dir, OFF);
  if (o.on) { try { fs.unlinkSync(off); } catch { /* not there */ } } else { fs.writeFileSync(off, ''); }
  return o.on ? dir : '';
}

/**
 * The Android SDK's emulator, found quickly (no login shell): the setting, ANDROID_HOME,
 * ANDROID_SDK_ROOT, then where Android Studio puts the SDK. '' when there is none.
 */
function findEmulator(setting = '', home = require('./env').realHome(), e = process.env, platform = process.platform) {
  const sdks = [setting, e.ANDROID_HOME, e.ANDROID_SDK_ROOT,
    platform === 'darwin' ? path.join(home, 'Library', 'Android', 'sdk') : path.join(home, 'Android', 'Sdk')];
  for (const sdk of sdks) {
    if (!sdk) { continue; }
    const file = path.join(sdk, 'emulator', 'emulator');
    try { if (fs.statSync(file).isFile()) { return file; } } catch { /* next */ }
  }
  return '';
}

/** The shims' folder when they are on (for a new session's PATH), else ''. */
function pathDir(dir = DIR()) {
  if (process.platform === 'win32') { return ''; }
  try { return fs.readdirSync(dir).some((n) => !n.startsWith('.') && !n.endsWith('.tmp')) && !fs.existsSync(path.join(dir, OFF)) ? dir : ''; } catch { return ''; }
}

/** A PATH value with the shims' folder first (when they are on), once. */
function prependTo(value, dir = pathDir()) {
  const parts = String(value || '').split(path.delimiter).filter((p) => p && p !== dir);
  return (dir ? [dir, ...parts] : parts).join(path.delimiter);
}

module.exports = { DIR, OFF, scripts, install, pathDir, prependTo, findEmulator };
