// The device service: the hub's owner of simulators, emulators, runs and screens. Every boot,
// shutdown, run and stream goes through here, so two windows never boot one device twice, a run
// survives a window reload, and the editor, Link clients and later the phone see one state.
// Windows reach it through the hub's socket (`dev` messages); Link clients through operations.
// No `vscode` here.
const fs = require('fs');
const os = require('os');
const path = require('path');
const ios = require('./ios');
const env = require('./env');
const budget = require('./budget');
const projects = require('./projects');
const { Runs } = require('./runs');
const { Screens, shotBuffer } = require('./screens');
const windowsWatch = require('./windows');

let android = null;
try { android = require('./android'); } catch { /* not built in this version */ }

const DIR = () => path.join(os.homedir(), '.faustian', 'devices');
const RECORD_MAX = 10 * 60 * 1000;
const LIST_EVERY = 5000;
/** How long a command's wish to see a device waits for it to boot (an emulator's first boot is slow). */
const SURFACE_WAIT = 5 * 60 * 1000;

/** The operations of the service, and whether each changes something. */
const OPERATIONS = new Set([
  'devices.list', 'runtimes.list', 'device.boot', 'device.shutdown', 'device.create', 'device.erase', 'device.delete',
  'device.screenshot', 'device.input', 'device.openUrl', 'device.push', 'device.location', 'device.appearance',
  'device.statusBar', 'device.privacy', 'device.record', 'device.apps', 'device.tools',
  'runs.configs', 'runs.list', 'run.start', 'run.status', 'run.stop', 'run.reload', 'run.save', 'app.logs',
  'app.install', 'app.launch', 'app.terminate', 'app.uninstall', 'device.surface',
]);

function readState() {
  try { return JSON.parse(fs.readFileSync(path.join(DIR(), 'state.json'), 'utf8')); } catch { return {}; }
}

/**
 * Finds a device by UDID, AVD name, or name with an optional runtime ("iPhone 17 / iOS 26.5").
 * Two matches is an error naming both.
 */
function resolve(list, handle) {
  const text = String(handle || '').trim();
  if (!text) { return { error: 'no device given' }; }
  let hits = list.filter((d) => d.id === text || d.id.toLowerCase() === text.toLowerCase());
  if (!hits.length) {
    const [name, runtime] = text.split(/\s+\/\s+/);
    hits = list.filter((d) => d.name.toLowerCase() === name.toLowerCase() && (!runtime || (d.runtime || '').toLowerCase() === runtime.toLowerCase()));
  }
  if (!hits.length) { return { error: `no device named ${text}` }; }
  if (hits.length > 1) {
    // Booted first: "iPhone 17" means the running one when only one of them runs.
    const running = hits.filter((d) => d.state === 'booted');
    if (running.length === 1) { return { device: running[0] }; }
    return { error: `${text} names ${hits.length} devices: ${hits.map((d) => `${d.name} / ${d.runtime} (${d.id})`).join(', ')}` };
  }
  return { device: hits[0] };
}

/**
 * @param {object} o
 * @param {(what: string, data?: object) => void} o.log
 * @param {(msg: object) => void} o.emit Sends an event to every window.
 * @param {(viewer: string, msg: object) => void} o.toViewer Sends a frame to one window.
 * @param {(text: object) => Promise<boolean>} o.confirm Asks the user in a window (for Link callers).
 * @param {object} [o.ios] The iOS functions; tests give fakes.
 * @param {boolean} [o.watchWindows] Hide Simulator.app and emulator windows (devices/windows.js); the hub's.
 * @param {object} [o.windowsIo] Fakes of that watch's processes and hiding, for tests.
 */
function create(o) {
  const plat = { ios: o.ios || ios, android: 'android' in o ? o.android : android };
  let state = readState();
  state.booted = state.booted || {};
  state.made = state.made || {};
  state.lastUsed = state.lastUsed || {};
  state.lastDevice = state.lastDevice || {};
  const save = () => {
    try {
      fs.mkdirSync(DIR(), { recursive: true });
      fs.writeFileSync(path.join(DIR(), 'state.json.tmp'), JSON.stringify(state, null, 2));
      fs.renameSync(path.join(DIR(), 'state.json.tmp'), path.join(DIR(), 'state.json'));
    } catch (err) { o.log('device state not saved', { error: err.message }); }
  };
  let settings = { idleMinutes: 20, memoryBudgetGB: 0, maxBooted: 3, keepOnExit: false, fps: 15, androidSdk: '', inPreview: false };
  let devices = [];
  let runtimes = [];
  let listMark = '';
  let listAt = 0;
  let listing = null;
  const listeners = new Set(); // windows that want the list kept fresh
  const recordings = new Map(); // device id -> { handle, file, timer, started }
  const busyBoots = new Map(); // device id -> promise, so one device is never booted twice at once

  const runs = new Runs({ state, save, log: o.log, ios: plat.ios, android: plat.android });
  runs.on('update', (run) => { o.emit({ t: 'devEvent', kind: 'run', run }); if (run.state === 'running' || run.state === 'stopped' || run.state === 'failed') { touch(run.device.id); refresh(true); } });

  const screens = new Screens((id) => {
    const d = devices.find((x) => x.id === id);
    const android = d && d.platform === 'android';
    const p = android ? plat.android : plat.ios;
    // A stream when there is one (idb on iOS; an emulator Faustian started, on Android), else screenshots.
    const stream = android ? (p.videoStream && p.canStream && p.canStream(id) ? () => p.videoStream(id, { fps: settings.fps }) : null)
      : (env.tools().idb ? () => p.videoStream(id, { fps: settings.fps }) : null);
    return { fps: settings.fps, log: o.log, stream, shot: () => shotBuffer((file) => p.screenshot(id, file, 'jpeg'), id) };
  });

  function touch(id) { state.lastUsed[id] = Date.now(); }

  // ---------------------------------------------------------------- devices in the preview

  /**
   * Commands that wanted a device on screen (the shims, and the window watch): each waits until its
   * device runs, then the windows are told to show it beside the chat that ran the command
   * (`chat`: its id; '' for a terminal, which the focused window takes).
   */
  const pending = [];
  let pendingTimer = null;
  const shownAt = new Map();
  /** The device each chat wanted last (`${platform}|${chat}` -> {handle, at}): "activate Simulator" means that one. */
  const lastWanted = new Map();

  function surface(args, chat) {
    const platform = args.platform === 'android' ? 'android' : 'ios';
    const device = String(args.device || '').trim();
    const mark = `${platform}|${chat || ''}`;
    // Simulator.app (and a window watch hiding it) may show up for any of these: look soon.
    watch.soon();
    if (device) { lastWanted.set(mark, { handle: device, at: Date.now() }); }
    // A command without a device (Expo's "activate Simulator") right after one with a device (its
    // boot) of the same chat means that device.
    const recent = !device && lastWanted.get(mark);
    if (!device && pending.some((p) => p.platform === platform && p.chat === String(chat || '') && p.device)) { return checkPending(); }
    pending.push({ platform, device: device || (recent && Date.now() - recent.at < 5 * 60 * 1000 ? recent.handle : ''), chat: String(chat || ''), why: String(args.why || ''), at: Date.now(), before: new Set(devices.filter((d) => d.state === 'booted').map((d) => d.id)) });
    o.log('device surface asked', { platform, device, why: args.why || '', chat: chat ? 'yes' : 'no' });
    return checkPending();
  }

  /** The device a wish names, once it runs: the one named; else one booted since; else the one booted last. */
  function pickFor(p) {
    const mine = devices.filter((d) => d.platform === p.platform);
    if (p.device) { const r = resolve(mine, p.device); return r.device && r.device.state === 'booted' ? r.device : null; }
    const booted = mine.filter((d) => d.state === 'booted');
    return booted.find((d) => !p.before.has(d.id)) || booted.sort((a, b) => String(b.lastBootedAt || '').localeCompare(String(a.lastBootedAt || '')))[0] || null;
  }

  async function checkPending() {
    clearTimeout(pendingTimer);
    pendingTimer = null;
    if (!pending.length) { return { shown: [] }; }
    await refresh(true);
    const shown = [];
    for (const p of [...pending]) {
      const d = pickFor(p);
      if (!d && Date.now() - p.at < SURFACE_WAIT) { continue; }
      pending.splice(pending.indexOf(p), 1);
      if (!d) { o.log('device surface gave up', { platform: p.platform, device: p.device }); continue; }
      const key = `${d.id}|${p.chat}`;
      if (Date.now() - (shownAt.get(key) || 0) < 10000) { continue; }
      shownAt.set(key, Date.now());
      touch(d.id);
      shown.push(d.id);
      o.log('device surfaced', { device: d.name, id: d.id, why: p.why, chat: p.chat ? 'yes' : 'no' });
      o.emit({ t: 'devEvent', kind: 'show', chat: p.chat, device: { id: d.id, name: d.name, runtime: d.runtime, platform: d.platform, state: 'booted' } });
    }
    if (pending.length) { pendingTimer = setTimeout(() => { checkPending().catch(() => {}); }, Number(process.env.FAUSTIAN_SURFACE_EVERY_MS) || 2000); pendingTimer.unref(); }
    return { shown, waiting: pending.length };
  }

  const watch = windowsWatch.create({ log: o.log, surface: (args, chat) => { surface(args, chat).catch(() => {}); }, ...(o.windowsIo ? { io: o.windowsIo, platform: 'darwin' } : {}) });

  /** Re-reads the device list (at most every second unless `force`); tells windows when it changed. */
  async function refresh(force) {
    if (listing) { return listing; }
    if (!force && Date.now() - listAt < 1000) { return devices; }
    listing = (async () => {
      const all = [];
      try { const l = await plat.ios.list(); all.push(...l.devices.map((d) => ({ ...d, id: d.udid }))); runtimes = l.runtimes; } catch (err) { o.log('simulator list failed', { error: err.message }); }
      if (plat.android) { try { all.push(...await plat.android.list()); } catch (err) { o.log('emulator list failed', { error: err.message }); } }
      // A device that was shut down elsewhere is no longer Faustian's to shut down.
      let changed = false;
      for (const id of Object.keys(state.booted)) {
        const d = all.find((x) => x.id === id);
        if (!d || d.state === 'shutdown') { delete state.booted[id]; changed = true; }
      }
      for (const id of Object.keys(state.made)) { if (!all.some((x) => x.id === id)) { delete state.made[id]; changed = true; } }
      if (changed) { save(); }
      devices = all.map((d) => decorate(d));
      listAt = Date.now();
      const mark = JSON.stringify(devices.map((d) => [d.id, d.name, d.state, d.bootedByUs, d.recording, d.runs]));
      if (mark !== listMark) { listMark = mark; o.emit({ t: 'devEvent', kind: 'list', list: devices }); }
      return devices;
    })();
    try { return await listing; } finally { listing = null; }
  }

  function decorate(d) {
    return { ...d, bootedByUs: !!state.booted[d.id], madeByUs: !!state.made[d.id], recording: recordings.has(d.id), runs: runs.activeOn(d.id).length, watched: screens.watched(d.id) };
  }

  async function find(handle) {
    let r = resolve(devices, handle);
    if (r.error) { await refresh(true); r = resolve(devices, handle); }
    if (r.error) { throw new Error(r.error); }
    touch(r.device.id);
    return r.device;
  }

  const platformOf = (d) => (d.platform === 'android' ? plat.android : plat.ios);

  /** The device's state after an operation: every answer carries it. */
  async function after(d) {
    await refresh(true);
    const now = devices.find((x) => x.id === d.id);
    return now ? { id: now.id, name: now.name, platform: now.platform, runtime: now.runtime, state: now.state, bootedByUs: now.bootedByUs } : { id: d.id, name: d.name, state: 'deleted' };
  }

  /** Memory use of the running devices, for the budget and the Devices list. */
  async function memory() {
    let m = { sims: new Map(), emulators: new Map() };
    try { m = await budget.measure(); } catch { /* ps failed: nothing measured */ }
    return devices.filter((d) => d.state === 'booted').map((d) => ({ id: d.id, name: d.name, platform: d.platform, bytes: (d.platform === 'android' ? m.emulators.get(d.avd || d.name) : m.sims.get(d.id.toUpperCase())) || 0, bootedByUs: d.bootedByUs, lastUsed: state.lastUsed[d.id] || 0 }));
  }

  /** Boots a device within the budget. `force` (the user agreed) skips the budget, not the pressure check. */
  async function boot(d, force) {
    if (d.state === 'booted') { return; }
    if (busyBoots.has(d.id)) { return busyBoots.get(d.id); }
    const running = await memory();
    const verdict = budget.canBoot({ running, platform: d.platform, budget: budget.budgetBytes(settings.memoryBudgetGB), maxBooted: settings.maxBooted, pressure: await budget.pressure() });
    if (!verdict.ok && (verdict.reason === 'pressure' || !force)) {
      const err = new Error(verdict.reason);
      err.data = { reason: verdict.reason, used: verdict.used, budget: verdict.budget, running: running.sort((a, b) => a.lastUsed - b.lastUsed) };
      throw err;
    }
    const p = (async () => {
      state.booted[d.id] = Date.now();
      touch(d.id);
      save();
      o.log('device boot', { device: d.name, id: d.id });
      // A Simulator.app already running opens a window for any device booted: hidden at once.
      watch.soon();
      try { await platformOf(d).boot(d.id, d); } catch (err) { delete state.booted[d.id]; save(); throw err; }
      watch.soon();
    })();
    busyBoots.set(d.id, p);
    o.emit({ t: 'devEvent', kind: 'booting', id: d.id });
    try { await p; } finally { busyBoots.delete(d.id); await refresh(true); }
  }

  async function shutdown(d) {
    screens.stop(d.id);
    for (const r of runs.activeOn(d.id)) { runs.stop(r.id); }
    await stopRecording(d.id).catch(() => {});
    await platformOf(d).shutdown(d.id, d);
    delete state.booted[d.id];
    save();
    o.log('device shutdown', { device: d.name, id: d.id });
  }

  async function stopRecording(id) {
    const rec = recordings.get(id);
    if (!rec) { return null; }
    recordings.delete(id);
    clearTimeout(rec.timer);
    const file = await rec.handle.stop();
    o.emit({ t: 'devEvent', kind: 'recorded', id, file });
    refresh(true);
    return file;
  }

  /** The run a call names, or the newest run (on a device, when one is given). */
  function findRun(id) {
    if (id) { const r = runs.get(id); if (!r) { throw new Error(`no run ${id}`); } return r; }
    const list = [...runs.runs.values()].sort((a, b) => b.startedAt - a.startedAt);
    if (!list.length) { throw new Error('no run yet'); }
    return list[0];
  }

  /** A configuration by name in a folder, or the first found one for the platform. */
  function findConfig(folder, name, platform) {
    const list = projects.configs(folder);
    if (!list.length) { throw new Error(`no run configuration found in ${folder}`); }
    if (name) {
      const hit = list.find((c) => c.name === name) || list.find((c) => c.name.toLowerCase() === String(name).toLowerCase());
      if (!hit) { throw new Error(`no configuration named ${name}; there are: ${list.map((c) => c.name).join(', ')}`); }
      return hit;
    }
    return list.find((c) => !platform || c.platform === platform) || list[0];
  }

  /** The device for a run: the one given, the last one used for the folder, else the newest iPhone. */
  async function deviceFor(config, handle) {
    await refresh(true);
    if (handle) { return find(handle); }
    const last = state.lastDevice[`${config.folder}|${config.platform}`];
    if (last) { const r = resolve(devices, last); if (r.device) { return r.device; } }
    if (config.device) { const r = resolve(devices, config.runtime ? `${config.device} / ${config.runtime}` : config.device); if (r.device) { return r.device; } }
    const list = devices.filter((d) => d.platform === config.platform && d.available !== false);
    const booted = list.find((d) => d.state === 'booted' && (d.family || 'iPhone') === 'iPhone');
    if (booted) { return booted; }
    // The newest iPhone: the highest model number, then the newest runtime.
    const num = (s) => Number((/(\d+)/.exec(s) || [])[1]) || 0;
    const phones = list.filter((d) => d.platform !== 'ios' || d.family === 'iPhone').sort((a, b) => num(b.deviceType) - num(a.deviceType) || num(b.runtime) - num(a.runtime) || a.name.length - b.name.length);
    if (!phones.length) { throw new Error(`no ${config.platform === 'ios' ? 'iOS simulator' : 'Android emulator'} to run on`); }
    return phones[0];
  }

  /**
   * Runs an operation. `ctx.from` is 'window' (the user, who has confirmed what needed it) or
   * 'client' (a Link caller: erase and delete are asked of the user in a window).
   */
  async function call(op, args = {}, ctx = { from: 'client' }) {
    switch (op) {
      case 'devices.list': {
        await refresh(true);
        let list = devices;
        if (args.platform) { list = list.filter((d) => d.platform === args.platform); }
        if (args.state) { list = list.filter((d) => d.state === args.state); }
        if (args.memory) {
          const m = await memory();
          list = list.map((d) => ({ ...d, memory: (m.find((x) => x.id === d.id) || {}).bytes || 0 }));
        }
        return list;
      }
      case 'runtimes.list': await refresh(true); return { runtimes, deviceTypes: [...new Map(runtimes.flatMap((r) => r.deviceTypes).map((t) => [t.id, t])).values()] };
      case 'device.boot': { const d = await find(args.device); await boot(d, ctx.from === 'window' && args.force); return after(d); }
      case 'device.shutdown': { const d = await find(args.device); await shutdown(d); return after(d); }
      case 'device.create': {
        if (!args.name) { throw new Error('a name is needed'); }
        let id;
        if (args.from) {
          const base = await find(args.from);
          if (base.platform !== 'ios') { throw new Error('only simulators can be cloned'); }
          if (base.state !== 'shutdown') { throw new Error(`${base.name} must be shut down to be cloned`); }
          id = await plat.ios.clone(base.id, args.name);
        } else if (args.platform === 'android') {
          if (!plat.android) { throw new Error('Android is not available'); }
          id = await plat.android.create(args.name, args);
        } else {
          await refresh(true);
          const rt = runtimes.find((r) => r.id === args.runtime || r.name === args.runtime) || runtimes.filter((r) => r.platform === 'iOS' && r.available).pop();
          if (!rt) { throw new Error('no iOS runtime is installed'); }
          const type = rt.deviceTypes.find((t) => t.id === args.deviceType || t.name === args.deviceType);
          if (!type) { throw new Error(`${rt.name} has no device type ${args.deviceType || ''}`.trim()); }
          id = await plat.ios.create(args.name, type.id, rt.id);
        }
        state.made[id] = { name: args.name, at: Date.now() };
        save();
        o.log('device created', { name: args.name, id });
        return after({ id, name: args.name });
      }
      case 'device.erase': case 'device.delete': {
        const d = await find(args.device);
        const what = op === 'device.erase' ? 'erase' : 'delete';
        // The user confirms in a window before the call; a Link caller's call is asked there.
        const mine = op === 'device.delete' && state.made[d.id];
        if (ctx.from !== 'window' && !mine && !(await o.confirm({ what, device: d.name, runtime: d.runtime, caller: ctx.caller || '' }))) { throw new Error(`the user did not allow ${what} of ${d.name}`); }
        if (ctx.from === 'window' && !ctx.confirmed) { throw new Error(`${what} needs a confirmation`); }
        if (d.state !== 'shutdown') { await shutdown(d); }
        if (op === 'device.erase') { await platformOf(d).erase(d.id, d); } else { await platformOf(d).remove(d.id, d); delete state.made[d.id]; delete state.lastUsed[d.id]; save(); }
        o.log(`device ${what}d`, { device: d.name, id: d.id });
        return after(d);
      }
      case 'device.screenshot': {
        const d = await find(args.device);
        const latest = screens.latest(d.id);
        const buf = latest || await shotBuffer((file) => platformOf(d).screenshot(d.id, file, 'jpeg'), d.id);
        const dir = path.join(DIR(), 'screenshots');
        fs.mkdirSync(dir, { recursive: true });
        const file = path.join(dir, `${d.name.replace(/[^\w.-]+/g, '-')}-${new Date().toISOString().replace(/[:.]/g, '-')}.jpg`);
        fs.writeFileSync(file, buf);
        return { file, bytes: buf.length, ...(args.inline ? { jpeg: buf.toString('base64') } : {}), device: await after(d) };
      }
      case 'device.input': {
        const d = await find(args.device);
        const p = platformOf(d);
        const a = args.action;
        if (a === 'tap') { await p.tap(d.id, Number(args.x), Number(args.y)); }
        else if (a === 'swipe') { await p.swipe(d.id, Number(args.x), Number(args.y), Number(args.x2), Number(args.y2)); }
        else if (a === 'text') { await p.type(d.id, String(args.text || '')); }
        else if (a === 'key') { await p.key(d.id, String(args.key || '')); }
        else if (a === 'home') { await p.home(d.id); }
        else { throw new Error(`unknown input: ${a}`); }
        return { ok: true };
      }
      case 'device.openUrl': {
        const d = await find(args.device);
        await platformOf(d).openUrl(d.id, args.url);
        // The caller asked for the link to open, so iOS's "Open in app?" question is answered for it.
        const answered = d.platform === 'ios' && plat.ios.confirmOpen ? await plat.ios.confirmOpen(d.id).catch(() => false) : false;
        return { ...(await after(d)), answeredPrompt: answered };
      }
      case 'device.push': {
        const d = await find(args.device);
        let payload = args.payload || '';
        try { JSON.parse(payload); } catch { payload = JSON.stringify({ aps: { alert: { title: 'Faustian', body: String(payload || 'Test notification') }, sound: 'default' } }); }
        await platformOf(d).push(d.id, args.bundle, payload);
        return after(d);
      }
      case 'device.location': {
        const d = await find(args.device);
        await platformOf(d).location(d.id, args.clear ? { clear: true } : { lat: args.lat, lon: args.lon });
        return after(d);
      }
      case 'device.appearance': {
        const d = await find(args.device);
        if (!['light', 'dark'].includes(args.mode)) { throw new Error('appearance is light or dark'); }
        await platformOf(d).appearance(d.id, args.mode);
        return after(d);
      }
      case 'device.statusBar': { const d = await find(args.device); await platformOf(d).statusBar(d.id, !!args.clear); return after(d); }
      case 'device.privacy': {
        const d = await find(args.device);
        if (args.action === 'reset' && ctx.from !== 'window') { throw new Error('privacy reset is only offered to the user'); }
        await platformOf(d).privacy(d.id, args.action, args.service, args.bundle);
        return after(d);
      }
      case 'device.record': {
        const d = await find(args.device);
        if (args.action === 'stop') { const file = await stopRecording(d.id); if (!file) { throw new Error('not recording'); } return { file, device: await after(d) }; }
        if (recordings.has(d.id)) { throw new Error('already recording'); }
        const dir = path.join(DIR(), 'recordings');
        const file = path.join(dir, `${d.name.replace(/[^\w.-]+/g, '-')}-${new Date().toISOString().replace(/[:.]/g, '-')}.mp4`);
        const handle = await platformOf(d).record(d.id, file);
        // Recordings over ten minutes stop by themselves.
        const timer = setTimeout(() => stopRecording(d.id).catch(() => {}), RECORD_MAX);
        recordings.set(d.id, { handle, file, timer, started: Date.now() });
        return { file, recording: true, device: await after(d) };
      }
      case 'device.apps': { const d = await find(args.device); return platformOf(d).apps(d.id); }
      case 'device.tools': return env.report({ androidSdk: settings.androidSdk });
      case 'runs.configs': {
        const folder = path.resolve(String(args.folder || ''));
        const list = projects.configs(folder);
        return list.map((c) => ({ ...c, lastDevice: state.lastDevice[`${c.folder}|${c.platform}`] || '' }));
      }
      case 'runs.list': return { runs: runs.list(), metro: runs.metroList() };
      case 'run.save': {
        if (!args.folder || !args.config) { throw new Error('a folder and a configuration are needed'); }
        return { file: projects.save(path.resolve(args.folder), typeof args.config === 'string' ? JSON.parse(args.config) : args.config) };
      }
      case 'run.start': {
        const folder = path.resolve(String(args.folder || ''));
        const config = typeof args.config === 'object' && args.config ? { ...args.config, folder: path.resolve(args.config.folder || folder) } : findConfig(folder, args.config, args.platform);
        const d = await deviceFor(config, args.device);
        if (d.platform !== config.platform) { throw new Error(`${config.name} runs on ${config.platform}, ${d.name} is ${d.platform}`); }
        state.lastDevice[`${config.folder}|${config.platform}`] = d.runtime ? `${d.name} / ${d.runtime}` : d.name;
        save();
        await boot(d, ctx.from === 'window' && args.force);
        return runs.start(config, d);
      }
      case 'run.status': return runs.summary(findRun(args.run));
      case 'run.stop': return runs.stop(findRun(args.run).id);
      case 'run.reload': return runs.reload(findRun(args.run).id);
      case 'app.logs': {
        const r = findRun(args.run);
        return { run: r.id, state: r.state, ...runs.logs(r.id, { since: args.since || 0, filter: args.filter || '', max: Math.min(args.maxLines || 200, 1000) }) };
      }
      case 'app.install': {
        const d = await find(args.device);
        const file = path.resolve(String(args.path || ''));
        if (!fs.existsSync(file)) { throw new Error(`no such app: ${file}`); }
        await platformOf(d).install(d.id, file);
        const info = d.platform === 'android' ? {} : await plat.ios.appInfo(file).catch(() => ({}));
        return { ...info, device: await after(d) };
      }
      case 'app.launch': { const d = await find(args.device); const pid = await platformOf(d).launch(d.id, args.bundle); return { pid, device: await after(d) }; }
      case 'app.terminate': { const d = await find(args.device); await platformOf(d).terminate(d.id, args.bundle); return after(d); }
      case 'app.uninstall': { const d = await find(args.device); await platformOf(d).uninstall(d.id, args.bundle); return after(d); }
      case 'device.surface': return surface(args, ctx.chat || '');
      default: throw new Error(`unknown device operation: ${op}`);
    }
  }

  // ---------------------------------------------------------------- windows

  /** A window's screen viewer: frames of one device, newest when the window is ready. */
  function watchScreen(viewer, id, on) {
    if (!on) { screens.unwatch(id, viewer); refresh(true); return; }
    touch(id);
    screens.watch(id, viewer, (frame, seq) => { touch(id); o.toViewer(viewer, { t: 'devFrame', device: id, seq, jpeg: frame.toString('base64') }); });
    refresh(true);
  }
  const ack = (viewer, id) => screens.ack(id, viewer);

  /** A window wants the list kept fresh (its preview is on screen) or no longer. */
  function listen(viewer, on) {
    if (on) { listeners.add(viewer); refresh(true).then((list) => o.toViewer(viewer, { t: 'devEvent', kind: 'list', list })); } else { listeners.delete(viewer); }
  }

  /** A window went away: it watches nothing any more. */
  function gone(viewer) { screens.unwatchAll(viewer); listeners.delete(viewer); }

  function configure(next) {
    if (!next) { return; }
    settings = { ...settings, ...next };
    // The window watch hides real windows: only the hub turns it on, once a window says the setting
    // is on (tests give fakes).
    if (o.watchWindows || o.windowsIo) { watch.configure(settings.inPreview === true); }
  }

  /** "Bring Simulator To Front": the one way Simulator.app's own window is opened on purpose. */
  async function front(udid) {
    await watch.front().catch(() => {});
    plat.ios.front(udid);
  }

  // The list is read every few seconds only while someone looks at it.
  const listTimer = setInterval(() => { if (listeners.size) { refresh(false); } }, LIST_EVERY);

  /** Idle shutdown: only devices Faustian booted, and only when nothing uses them. */
  async function idleCheck() {
    if (!Object.keys(state.booted).length) { return; }
    await refresh(true);
    const now = Date.now();
    const list = devices.map((d) => ({ id: d.id, running: d.state === 'booted', bootedByUs: !!state.booted[d.id], busy: screens.watched(d.id) || runs.activeOn(d.id).length > 0 || recordings.has(d.id) || busyBoots.has(d.id), lastUsed: Math.max(state.lastUsed[d.id] || 0, state.booted[d.id] || 0) }));
    for (const d of list) { if (d.busy) { touch(d.id); } }
    for (const id of budget.idle(list, now, settings.idleMinutes)) {
      const d = devices.find((x) => x.id === id);
      try {
        await shutdown(d);
        o.log('idle device shut down', { device: d.name, id });
        o.emit({ t: 'devEvent', kind: 'notice', key: 'devIdleShutdown', args: [d.name] });
      } catch (err) { o.log('idle shutdown failed', { device: d.name, error: err.message }); }
    }
    refresh(true);
  }
  const idleTimer = setInterval(() => { idleCheck().catch(() => {}); }, Number(process.env.FAUSTIAN_DEVICES_IDLE_CHECK_MS) || 60000);

  /**
   * The hub is ending. Runs, Metro, recordings and streams always stop; devices Faustian booted
   * are shut down when Faustian itself is closing (not when a newer hub takes over), unless the
   * user keeps them.
   */
  function close(shutDevices) {
    clearInterval(listTimer);
    clearInterval(idleTimer);
    clearTimeout(pendingTimer);
    watch.close();
    screens.stopAll();
    runs.close();
    for (const id of [...recordings.keys()]) { stopRecording(id).catch(() => {}); }
    if (shutDevices && !settings.keepOnExit) {
      for (const id of Object.keys(state.booted)) {
        const d = devices.find((x) => x.id === id) || { id, platform: 'ios' };
        // Started detached: the hub exits in a moment, the shutdown carries on.
        try { platformOf(d).shutdownDetached(id, d); } catch { /* ignore */ }
        delete state.booted[id];
      }
      save();
    }
  }

  return { call, watch: watchScreen, ack, listen, gone, configure, close, refresh, idleCheck, runs, screens, front, surface, windows: watch, state: () => state, handles: (op) => OPERATIONS.has(op) };
}

module.exports = { create, resolve, OPERATIONS };
