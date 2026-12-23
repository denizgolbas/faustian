// The fallback of faustian.devices.inPreview on macOS, for what the shims (devices/shims.js) cannot
// catch: a login shell's PATH puts /usr/bin before them (macOS's path_helper), Expo and React Native
// run the SDK's own emulator when ANDROID_HOME is set, and a Simulator.app that is already running
// opens a window for every device booted anywhere (simctl boot included). So the hub looks every
// few seconds:
//
// - Simulator.app running and not asked for (the "Bring Simulator To Front" button asks for it):
//   it is hidden. It is never quit: other devices keep running, and on this Xcode quitting it may
//   shut devices down or ask.
// - An emulator with a window, started from a chat, a Faustian terminal or a Faustian run (its
//   environment says so): its window is hidden, and it is shown in the preview of the chat that
//   started it. Emulators started elsewhere (Android Studio) are left alone.
//
// Hiding uses NSRunningApplication (JavaScript for Automation), which needs no permission.
// No `vscode` here: this runs in the hub.
const { execFile } = require('child_process');

const TICK = 2000;
/** A window already hidden is looked at again this often (each look starts osascript); new ones at once. */
const RECHECK = 10000;

/** Simulator.app and the emulators with a window, from `ps -axww -o pid=,comm=`. */
function parseProcesses(text) {
  const out = { simulators: [], emulators: [] };
  for (const line of String(text).split('\n')) {
    const m = /^\s*(\d+)\s+(.+?)\s*$/.exec(line);
    if (!m) { continue; }
    const pid = Number(m[1]);
    const comm = m[2];
    if (/\/Simulator\.app\/Contents\/MacOS\/Simulator$/.test(comm)) { out.simulators.push(pid); }
    // A headless emulator runs qemu-system-…-headless: it has no window to hide.
    else if (/\/qemu-system-[\w-]+$/.test(comm) && !/-headless$/.test(comm)) { out.emulators.push(pid); }
  }
  return out;
}

/**
 * Who started an emulator, from `ps -E -o command=` (its arguments, then its environment): its AVD,
 * the chat (FAUSTIAN_CHAT), and whether Faustian started it at all (a chat, a Faustian terminal or
 * a Faustian run).
 */
function emulatorOrigin(text) {
  const s = String(text);
  const avd = (/(?:^|\s)-avd\s+(\S+)/.exec(s) || /(?:^|\s)@(\S+)/.exec(s) || [])[1] || '';
  const chat = (/(?:^|\s)FAUSTIAN_CHAT=(\S+)/.exec(s) || [])[1] || '';
  const faustian = !!chat || /(?:^|\s)(FAUSTIAN_TERMINAL|FAUSTIAN_SHIM_QUIET)=\S/.test(s);
  return { avd, chat, faustian, noWindow: /(?:^|\s)-no-window(?:\s|$)/.test(s) };
}

const HIDE = `ObjC.import('AppKit');
function run(argv) {
  const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier(Number(argv[0]));
  if (!app || app.isNil() || app.hidden) { return 'kept'; }
  app.hide;
  return 'hidden';
}`;
const UNHIDE = `ObjC.import('AppKit');
function run(argv) {
  const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier(Number(argv[0]));
  if (app && !app.isNil()) { app.unhide; }
  return 'ok';
}`;

const sh = (cmd, args) => new Promise((resolve) => { execFile(cmd, args, { timeout: 8000, maxBuffer: 8 * 1024 * 1024 }, (err, out) => resolve(err ? '' : String(out))); });

/**
 * @param {object} o
 * @param {(what: string, data?: object) => void} o.log
 * @param {(args: {platform: string, device?: string, why: string}, chat: string) => void} o.surface
 * @param {string} [o.platform] The system (tests).
 * @param {{ps?: () => Promise<string>, origin?: (pid: number) => Promise<string>, hide?: (pid: number) => Promise<string>, unhide?: (pid: number) => Promise<string>}} [o.io] Fakes for tests.
 */
function create(o) {
  const io = {
    ps: () => sh('/bin/ps', ['-axww', '-o', 'pid=,comm=']),
    origin: (pid) => sh('/bin/ps', ['-E', '-ww', '-p', String(pid), '-o', 'command=']),
    hide: (pid) => sh('/usr/bin/osascript', ['-l', 'JavaScript', '-e', HIDE, String(pid)]),
    unhide: (pid) => sh('/usr/bin/osascript', ['-l', 'JavaScript', '-e', UNHIDE, String(pid)]),
    ...(o.io || {}),
  };
  let on = false;
  let timer = null;
  let busy = false;
  /** Simulator.app's process the user asked for (the front button): not hidden until it quits. */
  let wanted = 0;
  let wantedAt = 0;
  /** Emulators looked at already: pid -> what was decided (so `ps -E` runs once per emulator). */
  const seen = new Map();
  /** When each process was last made sure to be hidden. */
  const checked = new Map();

  /** Hides a process's windows: a new one at once, a known one every RECHECK (or when `force`). */
  async function hide(pid, force) {
    if (!force && Date.now() - (checked.get(pid) || 0) < RECHECK) { return false; }
    checked.set(pid, Date.now());
    return (await io.hide(pid)).trim() === 'hidden';
  }

  async function tick(force) {
    if (!on || busy) { return; }
    busy = true;
    try {
      const p = parseProcesses(await io.ps());
      // The front button asked for Simulator.app before it was running: the first one is the user's.
      if (wantedAt && !wanted && p.simulators.length && Date.now() - wantedAt < 30000) { wanted = p.simulators[0]; }
      if (wanted && !p.simulators.includes(wanted)) { wanted = 0; wantedAt = 0; }
      for (const pid of p.simulators) {
        if (pid === wanted) { continue; }
        if (await hide(pid, force)) { o.log('simulator app hidden', { pid }); }
      }
      for (const pid of [...seen.keys()]) { if (!p.emulators.includes(pid)) { seen.delete(pid); } }
      for (const pid of [...checked.keys()]) { if (!p.emulators.includes(pid) && !p.simulators.includes(pid)) { checked.delete(pid); } }
      for (const pid of p.emulators) {
        let d = seen.get(pid);
        if (!d) {
          d = emulatorOrigin(await io.origin(pid));
          seen.set(pid, d);
          if (d.faustian) {
            o.log('emulator with a window', { pid, avd: d.avd, chat: d.chat ? 'yes' : 'no' });
            o.surface({ platform: 'android', ...(d.avd ? { device: d.avd } : {}), why: 'window' }, d.chat);
          }
        }
        if (d.faustian && await hide(pid, force)) { o.log('emulator window hidden', { pid, avd: d.avd }); }
      }
    } catch (err) {
      o.log('device windows check failed', { error: String(err && err.message || err).slice(0, 200) });
    } finally { busy = false; }
  }

  /** Turns the watch on or off (the setting, and macOS only). */
  function configure(next) {
    const want = !!next && (o.platform || process.platform) === 'darwin';
    if (want === on) { return; }
    on = want;
    clearInterval(timer);
    timer = null;
    if (on) { timer = setInterval(() => { tick(); }, Number(process.env.FAUSTIAN_DEVICE_WINDOWS_MS) || TICK); timer.unref(); tick(true); }
  }

  /** The user asked for Simulator.app (the front button): it is shown, and left alone until it quits. */
  async function front() {
    wantedAt = Date.now();
    const p = parseProcesses(await io.ps());
    wanted = p.simulators[0] || 0;
    if (wanted) { await io.unhide(wanted); }
  }

  /**
   * Something is about to bring a window up (a boot, a command the shims caught): a few looks in
   * the next seconds, so a window that does come up is hidden at once rather than at the next tick.
   */
  let soonTimers = [];
  function soon() {
    if (!on) { return; }
    for (const t of soonTimers) { clearTimeout(t); }
    soonTimers = [300, 1000, 2000, 3500].map((ms) => { const t = setTimeout(() => { tick(true); }, ms); t.unref(); return t; });
  }

  return { tick, configure, front, soon, close: () => configure(false), state: () => ({ on, wanted, seen: [...seen.entries()] }) };
}

module.exports = { create, parseProcesses, emulatorOrigin };
