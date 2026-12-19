// Runs: build, install and launch a project on a device, as a job of the hub with steps, a log and
// a state (building, installing, launching, running, stopped, failed). Metro is a job of its own,
// one per project folder on a port of its own, shared by the runs of that folder; an Expo run
// rebuilds the native app only when the project's native fingerprint changed, and otherwise just
// points the installed app at Metro, so most runs are reloads.
const fs = require('fs');
const os = require('os');
const net = require('net');
const http = require('http');
const path = require('path');
const crypto = require('crypto');
const { EventEmitter } = require('events');
const env = require('./env');
const { run: exec } = require('./exec');
const { job } = require('./jobs');

const DIR = () => path.join(os.homedir(), '.faustian', 'devices');
const KEEP_LINES = 5000;
const METRO_LINGER = 10 * 60 * 1000;
const EXPO_GO = 'host.exp.Exponent';

const hash = (text) => crypto.createHash('sha1').update(String(text)).digest('hex').slice(0, 16);

/** Pulls the errors out of xcodebuild (or clang, swiftc, Gradle) output, with file and line. */
function parseBuildErrors(text) {
  const out = [];
  const seen = new Set();
  for (const line of String(text).split('\n')) {
    let m = /^(\/[^:]+):(\d+):(?:(\d+):)?\s*(?:fatal )?error:\s*(.+)$/.exec(line.trim());
    let e = null;
    if (m) { e = { file: m[1], line: Number(m[2]), col: Number(m[3]) || 0, message: m[4].trim() }; }
    else if ((m = /^e: (?:file:\/\/)?(\/[^:]+):(\d+):(\d+)\s+(.+)$/.exec(line.trim()))) { e = { file: m[1], line: Number(m[2]), col: Number(m[3]), message: m[4].trim() }; }
    else if ((m = /^(?:xcodebuild: )?error:\s*(.+)$/.exec(line.trim()))) { e = { file: '', line: 0, col: 0, message: m[1].trim() }; }
    if (!e) { continue; }
    const key = `${e.file}:${e.line}:${e.message}`;
    if (seen.has(key)) { continue; }
    seen.add(key);
    out.push(e);
    if (out.length >= 30) { break; }
  }
  return out;
}

/** True when nothing listens on `port` (on any address, as Metro listens). */
function portFree(port) {
  return new Promise((resolve) => {
    const srv = net.createServer();
    srv.once('error', () => resolve(false));
    srv.listen(port, () => srv.close(() => resolve(true)));
  });
}

/** `port` when free, else the next free one after it. */
async function freePort(port, taken = new Set()) {
  for (let p = port; p < port + 200; p++) {
    if (!taken.has(p) && await portFree(p)) { return p; }
  }
  throw new Error('no free port for Metro');
}

/** A GET or POST to Metro; resolves with the body, or '' when it does not answer. */
function metroGet(port, pathname, method = 'GET') {
  return new Promise((resolve) => {
    const req = http.request({ host: '127.0.0.1', port, path: pathname, method, timeout: 3000 }, (res) => {
      let body = '';
      res.on('data', (d) => { body += d; });
      res.on('end', () => resolve(res.statusCode < 400 ? body || 'ok' : ''));
    });
    req.on('error', () => resolve(''));
    req.on('timeout', () => { req.destroy(); resolve(''); });
    req.end();
  });
}

/** The Expo SDK version a project uses, from its installed `expo` package ("58.0.0"). */
function expoSdk(folder) {
  try { return `${JSON.parse(fs.readFileSync(path.join(folder, 'node_modules', 'expo', 'package.json'), 'utf8')).version.split('.')[0]}.0.0`; } catch { return ''; }
}

/** The slug from app.json, for the development client's own `exp+<slug>` URL scheme. */
function expoSlug(folder) {
  try { const j = JSON.parse(fs.readFileSync(path.join(folder, 'app.json'), 'utf8')); return (j.expo && j.expo.slug) || ''; } catch { return ''; }
}

class Runs extends EventEmitter {
  /**
   * @param {object} o
   * @param {object} o.state The device service's saved state (fingerprints, Metro ports).
   * @param {() => void} o.save Saves that state.
   * @param {(what: string, data?: object) => void} o.log
   * @param {object} o.ios The iOS functions (devices/ios.js), replaceable in tests.
   * @param {object} [o.android] The Android functions (devices/android.js).
   */
  constructor(o) {
    super();
    this.o = o;
    this.runs = new Map();
    this.metros = new Map(); // folder -> metro
    this.buildQueue = new Map(); // derived data folder -> promise of the build in it
  }

  list() { return [...this.runs.values()].map((r) => this.summary(r)); }
  get(id) { return this.runs.get(id) || null; }

  /** What callers see of a run. */
  summary(r) {
    return { id: r.id, name: r.name, kind: r.kind, platform: r.platform, folder: r.folder, device: r.device, state: r.state, step: r.step, startedAt: r.startedAt, endedAt: r.endedAt, errors: r.errors, error: r.error, bundle: r.bundle, metroPort: r.metroPort, logFile: r.logFile, native: r.native };
  }

  /** The newest log lines of a run (`since` a line number given earlier), filtered by text. */
  logs(id, { since = 0, filter = '', max = 200 } = {}) {
    const r = this.runs.get(id);
    if (!r) { return null; }
    const first = r.lineCount - r.lines.length;
    let lines = r.lines.map((text, i) => ({ n: first + i + 1, text })).filter((x) => x.n > since);
    if (filter) { const f = filter.toLowerCase(); lines = lines.filter((x) => x.text.toLowerCase().includes(f)); }
    return { lines: lines.slice(-max), next: r.lineCount };
  }

  line(r, source, text) {
    const t = `[${source}] ${text}`;
    r.lines.push(t);
    r.lineCount++;
    if (r.lines.length > KEEP_LINES) { r.lines.splice(0, r.lines.length - KEEP_LINES); }
    try { fs.appendFileSync(r.logFile, t + '\n'); } catch { /* the log folder went away */ }
  }

  set(r, change) {
    Object.assign(r, change);
    if (['running', 'stopped', 'failed'].includes(r.state) && !r.endedAt && r.state !== 'running') { r.endedAt = Date.now(); }
    this.o.log('run', { id: r.id, state: r.state, step: r.step });
    this.emit('update', this.summary(r));
  }

  /**
   * Starts a run of a configuration on a device that is already booted.
   * @param {object} config A configuration (devices/projects.js).
   * @param {{id: string, name: string, platform: string}} device
   */
  start(config, device) {
    // One run per configuration and device: starting it again replaces the old one.
    for (const old of this.runs.values()) {
      if (old.name === config.name && old.device.id === device.id && old.folder === config.folder && !['stopped', 'failed'].includes(old.state)) { this.stop(old.id, true); }
    }
    const id = crypto.randomBytes(4).toString('hex');
    const dir = path.join(DIR(), 'runs');
    fs.mkdirSync(dir, { recursive: true });
    const r = {
      id, name: config.name, kind: config.kind, platform: config.platform, folder: config.folder, config,
      device: { id: device.id, name: device.name, platform: device.platform },
      state: 'starting', step: '', startedAt: Date.now(), endedAt: 0, errors: [], error: '', bundle: config.bundle || '', native: false,
      lines: [], lineCount: 0, logFile: path.join(dir, `${id}.log`), jobs: new Set(), stops: [], metroPort: 0, cancelled: false,
    };
    this.runs.set(id, r);
    // Old finished runs are forgotten; their log files stay until the folder is cleaned.
    const done = [...this.runs.values()].filter((x) => ['stopped', 'failed'].includes(x.state)).sort((a, b) => a.startedAt - b.startedAt);
    while (done.length > 20) { this.runs.delete(done.shift().id); }
    this.emit('update', this.summary(r));
    this.steps(r).catch((err) => {
      if (r.cancelled) { return; }
      this.line(r, 'faustian', `failed: ${err.message}`);
      this.set(r, { state: 'failed', error: err.message.slice(0, 500), step: '' });
      this.releaseMetro(r);
    });
    return this.summary(r);
  }

  /** Runs a command as a step of the run, its output in the run's log; rejects when it fails. */
  async step(r, label, cmd, args, opts = {}) {
    if (r.cancelled) { throw new Error('stopped'); }
    this.line(r, 'faustian', `$ ${[path.basename(cmd), ...args].join(' ')}`);
    let text = '';
    const j = job(cmd, args, { cwd: opts.cwd || r.folder, env: opts.env, onLine: (line) => { this.line(r, label, line); if (text.length < 4 * 1024 * 1024) { text += line + '\n'; } } });
    r.jobs.add(j);
    const code = await j.done;
    r.jobs.delete(j);
    if (r.cancelled) { throw new Error('stopped'); }
    if (code !== 0) {
      const errors = parseBuildErrors(text);
      if (errors.length) { r.errors = errors; }
      throw new Error(errors.length ? errors[0].message : `${path.basename(cmd)} ${args[0] || ''} ended with ${code}`);
    }
    return text;
  }

  async steps(r) {
    const c = r.config;
    if (r.platform === 'android') {
      if (!this.o.android) { throw new Error('Android runs are not available'); }
      return this.o.android.runSteps(this, r);
    }
    if (c.kind === 'xcode') { return this.xcodeRun(r); }
    if (c.kind === 'react-native') { await this.ensureMetro(r, 'react-native'); return this.xcodeRun(r); }
    if (c.kind === 'expo') { return c.build === 'expo-go' ? this.expoGoRun(r) : this.expoDevRun(r); }
    throw new Error(`unknown kind of run: ${c.kind}`);
  }

  // ---------------------------------------------------------------- Xcode

  /** The derived data folder of a project folder: per worktree, outside the project. */
  derivedData(folder) { return path.join(DIR(), 'derived', hash(folder)); }

  async xcodeRun(r) {
    const c = r.config;
    const t = env.tools();
    const xcodebuild = t.xcrun || 'xcrun';
    const where = c.workspace ? ['-workspace', c.workspace] : c.project ? ['-project', c.project] : [];
    let scheme = c.scheme;
    if (!scheme) {
      this.set(r, { state: 'building', step: 'schemes' });
      const info = JSON.parse(await exec(xcodebuild, ['xcodebuild', '-list', '-json', ...where], { cwd: r.folder, timeout: 60000 }));
      const list = (info.workspace || info.project || {}).schemes || [];
      scheme = list.find((s) => !/Tests?$|^Pods-/.test(s)) || list[0];
      if (!scheme) { throw new Error('no scheme to build'); }
    }
    const dd = this.derivedData(r.folder);
    // One build per derived data folder at a time; a second waits in line.
    const before = this.buildQueue.get(dd) || Promise.resolve();
    let release;
    const mine = new Promise((res) => { release = res; });
    this.buildQueue.set(dd, before.then(() => mine));
    if (await Promise.race([before.then(() => false), new Promise((res) => setTimeout(() => res(true), 50))])) { this.set(r, { state: 'building', step: 'waiting' }); }
    await before;
    try {
      this.set(r, { state: 'building', step: 'build' });
      const extra = r.metroPort ? { RCT_METRO_PORT: String(r.metroPort) } : {};
      await this.step(r, 'xcodebuild', xcodebuild, ['xcodebuild', ...where, '-scheme', scheme, '-configuration', c.configuration || 'Debug', '-destination', `platform=iOS Simulator,id=${r.device.id}`, '-derivedDataPath', dd, 'build'], { env: extra });
    } finally { release(); if (this.buildQueue.get(dd) === mine) { this.buildQueue.delete(dd); } }
    const products = path.join(dd, 'Build', 'Products', `${c.configuration || 'Debug'}-iphonesimulator`);
    const apps = (() => { try { return fs.readdirSync(products).filter((n) => n.endsWith('.app')); } catch { return []; } })();
    const appName = apps.find((n) => n === `${scheme}.app`) || apps[0];
    if (!appName) { throw new Error(`no app was built in ${products}`); }
    await this.installAndLaunch(r, path.join(products, appName));
  }

  async installAndLaunch(r, app) {
    const ios = this.o.ios;
    const info = await ios.appInfo(app);
    this.set(r, { state: 'installing', step: 'install', bundle: info.bundle });
    this.line(r, 'faustian', `installing ${app}`);
    await ios.install(r.device.id, app);
    await this.launch(r, info.bundle, info.executable);
  }

  async launch(r, bundle, executable) {
    this.set(r, { state: 'launching', step: 'launch', bundle });
    const pid = await this.o.ios.launch(r.device.id, bundle, [], r.config.env || {});
    this.line(r, 'faustian', `launched ${bundle} (${pid})`);
    this.followLogs(r, executable);
    if (r.config.launchUrl) { await this.openPath(r, r.config.launchUrl).catch(() => {}); }
    this.set(r, { state: 'running', step: '' });
  }

  /** The app's own log lines, into the run's log while it runs. */
  followLogs(r, executable) {
    if (!executable || r.logStream) { return; }
    r.logStream = this.o.ios.logStream(r.device.id, { process: executable }, (e) => this.line(r, 'app', `${e.level === 'default' ? '' : e.level + ': '}${e.text}`));
    r.stops.push(() => { if (r.logStream) { r.logStream.stop(); r.logStream = null; } });
  }

  /** Opens a link in the app: a full URL, or a path on the app's own scheme. */
  async openPath(r, link) {
    const scheme = r.config.scheme || '';
    const url = /^[a-z][\w+.-]*:/i.test(link) ? link : scheme ? `${scheme}://${String(link).replace(/^\//, '')}` : '';
    if (!url) { throw new Error('the app has no URL scheme; give a full link'); }
    if (r.platform === 'android') { return this.o.android.openUrl(r.device.id, url); }
    await this.o.ios.openUrl(r.device.id, url);
    return this.confirmOpen(r);
  }

  /** iOS asks before a link opens an app; the run answers for the user (see ios.confirmOpen). */
  async confirmOpen(r) {
    if (r.platform === 'ios' && this.o.ios.confirmOpen && await this.o.ios.confirmOpen(r.device.id).catch(() => false)) { this.line(r, 'faustian', 'answered iOS\'s "Open in app?" question'); }
  }

  // ---------------------------------------------------------------- Metro and Expo

  /**
   * The folder's Metro, started when it is not running. `mode` is 'dev-client', 'go' or
   * 'react-native'; a Metro started for another mode is restarted when no other run uses it.
   */
  async ensureMetro(r, mode) {
    const folder = r.folder;
    let m = this.metros.get(folder);
    if (m && m.mode !== mode && m.runs.size === 0) { this.stopMetro(folder); m = null; }
    if (m && m.job.proc.exitCode !== null) { this.stopMetro(folder); m = null; }
    if (!m) {
      this.set(r, { state: 'building', step: 'metro' });
      const state = this.o.state;
      state.metroPorts = state.metroPorts || {};
      const taken = new Set([...this.metros.values()].map((x) => x.port));
      const port = await freePort(state.metroPorts[folder] || 8081, taken);
      state.metroPorts[folder] = port;
      this.o.save();
      const npx = env.tools().npx || 'npx';
      // No CI=1: Expo turns file watching and Fast Refresh off with it. Without a terminal Expo
      // does not wait for keys anyway.
      const args = mode === 'react-native' ? ['react-native', 'start', '--port', String(port)]
        : ['expo', 'start', '--port', String(port), '--localhost', ...(mode === 'go' ? ['--go'] : ['--dev-client'])];
      const lines = [];
      m = { folder, port, mode, runs: new Set(), lines, stopTimer: null };
      m.job = job(npx, args, { cwd: folder, env: { EXPO_NO_TELEMETRY: '1', BROWSER: 'none' }, onLine: (line) => {
        lines.push(line);
        if (lines.length > 500) { lines.shift(); }
        for (const id of m.runs) { const x = this.runs.get(id); if (x) { this.line(x, 'metro', line); } }
      } });
      this.metros.set(folder, m);
      this.o.log('metro started', { folder, port, mode });
      m.job.done.then((code) => { this.o.log('metro ended', { folder, port, code }); if (this.metros.get(folder) === m) { this.metros.delete(folder); } });
    }
    clearTimeout(m.stopTimer);
    m.runs.add(r.id);
    r.metroPort = m.port;
    this.emit('update', this.summary(r));
    for (let i = 0; i < 180; i++) {
      if (/running/.test(await metroGet(m.port, '/status'))) { return m; }
      if (m.job.proc.exitCode !== null) { throw new Error(`Metro ended: ${m.lines.slice(-3).join(' ')}`); }
      if (r.cancelled) { throw new Error('stopped'); }
      await new Promise((res) => setTimeout(res, 500));
    }
    throw new Error('Metro did not start in time');
  }

  releaseMetro(r) {
    for (const m of this.metros.values()) {
      if (!m.runs.delete(r.id) || m.runs.size) { continue; }
      // Metro stays a while after the last run of its folder, so the next run starts at once.
      clearTimeout(m.stopTimer);
      m.stopTimer = setTimeout(() => { if (!m.runs.size) { this.stopMetro(m.folder); } }, this.o.metroLinger || METRO_LINGER);
    }
  }

  stopMetro(folder) {
    const m = this.metros.get(folder);
    if (!m) { return; }
    clearTimeout(m.stopTimer);
    m.job.kill();
    setTimeout(() => m.job.kill('SIGKILL'), 4000).unref();
    this.metros.delete(folder);
  }

  metroList() { return [...this.metros.values()].map((m) => ({ folder: m.folder, port: m.port, mode: m.mode, runs: m.runs.size })); }

  /** The project's native fingerprint (Expo's own tool), or '' when it cannot be had. */
  async fingerprint(r) {
    try {
      const out = await exec(env.tools().npx || 'npx', ['--no-install', 'fingerprint', 'fingerprint:generate', '--platform', r.platform], { cwd: r.folder, timeout: 120000 });
      return JSON.parse(out).hash || '';
    } catch (err) {
      this.line(r, 'faustian', `no fingerprint: ${err.message}`);
      return '';
    }
  }

  async installed(udid, bundle) {
    if (!bundle) { return false; }
    try { return (await this.o.ios.apps(udid)).some((a) => a.bundle === bundle); } catch { return false; }
  }

  /** Expo with a development build: Metro, then a native build only when the fingerprint changed. */
  async expoDevRun(r) {
    const m = await this.ensureMetro(r, 'dev-client');
    this.set(r, { state: 'building', step: 'fingerprint' });
    const print = await this.fingerprint(r);
    const key = `${r.folder}|${r.device.id}`;
    const state = this.o.state;
    state.fingerprints = state.fingerprints || {};
    const last = state.fingerprints[key];
    const bundle = r.config.bundle || (last && last.bundle) || '';
    const slug = expoSlug(r.folder);
    const scheme = r.config.scheme || (slug ? `exp+${slug}` : '');
    if (print && last && last.hash === print && await this.installed(r.device.id, bundle)) {
      this.line(r, 'faustian', 'native code unchanged: no build, the installed app is pointed at Metro');
      this.set(r, { native: false });
    } else {
      this.set(r, { state: 'building', step: 'build', native: true });
      const before = new Set((await this.o.ios.apps(r.device.id).catch(() => [])).map((a) => a.bundle));
      await this.step(r, 'expo', env.tools().npx || 'npx', ['expo', 'run:ios', '--device', r.device.id, '--port', String(m.port), '--no-bundler']);
      let found = bundle;
      if (!found) { found = ((await this.o.ios.apps(r.device.id).catch(() => [])).find((a) => !before.has(a.bundle)) || {}).bundle || ''; }
      if (print) { state.fingerprints[key] = { hash: print, bundle: found, at: Date.now() }; this.o.save(); }
      this.set(r, { bundle: found });
    }
    if (!scheme) { throw new Error('the app has no URL scheme to reach the development client'); }
    this.set(r, { state: 'launching', step: 'launch' });
    await this.o.ios.openUrl(r.device.id, `${scheme}://expo-development-client/?url=${encodeURIComponent(`http://127.0.0.1:${m.port}`)}`);
    await this.confirmOpen(r);
    if (r.config.launchUrl) { await this.openPath(r, r.config.launchUrl).catch(() => {}); }
    this.set(r, { state: 'running', step: '' });
  }

  /** Expo Go: Metro, Expo Go on the device (installed when missing), then the project's link. */
  async expoGoRun(r) {
    const m = await this.ensureMetro(r, 'go');
    if (!(await this.installed(r.device.id, EXPO_GO))) {
      this.set(r, { state: 'installing', step: 'expo-go' });
      const app = await this.expoGoApp(r);
      await this.o.ios.install(r.device.id, app);
    }
    this.set(r, { state: 'launching', step: 'launch', bundle: EXPO_GO });
    await this.o.ios.openUrl(r.device.id, `exp://127.0.0.1:${m.port}`);
    await this.confirmOpen(r);
    this.set(r, { state: 'running', step: '' });
  }

  /**
   * Expo Go for the simulator: from Expo CLI's own cache when it has one, else downloaded (the
   * address comes from Expo's version list, as Expo CLI gets it) into ~/.faustian/devices/expo-go.
   */
  async expoGoApp(r) {
    const sdk = expoSdk(r.folder);
    const home = env.realHome();
    const cache = path.join(home, '.expo', 'ios-simulator-app-cache');
    const cached = (() => { try { return fs.readdirSync(cache).filter((n) => n.endsWith('.app')).sort().reverse(); } catch { return []; } })();
    const versions = JSON.parse(await httpsGet('https://api.expo.dev/v2/versions/latest')).data;
    const entry = versions.sdkVersions[sdk] || {};
    const version = entry.iosClientVersion || versions.iosVersion;
    const hit = cached.find((n) => n.includes(version));
    if (hit) { return path.join(cache, hit); }
    const url = entry.iosClientUrl || versions.iosUrl;
    if (!url) { throw new Error(`no Expo Go for SDK ${sdk}`); }
    const dir = path.join(DIR(), 'expo-go', version);
    const app = path.join(dir, 'Expo Go.app');
    if (fs.existsSync(path.join(app, 'Info.plist'))) { return app; }
    fs.mkdirSync(app, { recursive: true });
    this.line(r, 'faustian', `downloading Expo Go ${version}`);
    const tgz = path.join(dir, 'expo-go.tar.gz');
    await this.step(r, 'download', 'curl', ['-fsSL', '-o', tgz, url]);
    await this.step(r, 'download', 'tar', ['-xzf', tgz, '-C', app]);
    fs.rmSync(tgz, { force: true });
    return app;
  }

  // ---------------------------------------------------------------- reload and stop

  /** A JavaScript app is reloaded through Metro; a native one is launched again. */
  async reload(id) {
    const r = this.runs.get(id);
    if (!r) { throw new Error('no such run'); }
    // Metro answers /reload by telling the connected apps to reload; any 2xx answer is a yes.
    if (r.metroPort && await metroGet(r.metroPort, '/reload', 'POST')) {
      this.line(r, 'faustian', 'reload sent to Metro');
      return this.summary(r);
    }
    if (!r.bundle) { throw new Error('nothing to reload yet'); }
    if (r.platform === 'android') { await this.o.android.launch(r.device.id, r.bundle); }
    else { await this.o.ios.launch(r.device.id, r.bundle, [], r.config.env || {}); }
    this.line(r, 'faustian', 'app launched again');
    return this.summary(r);
  }

  /** Stops a run: its jobs end and its app is terminated. Metro stays a while for the next run. */
  stop(id, replaced) {
    const r = this.runs.get(id);
    if (!r) { throw new Error('no such run'); }
    if (['stopped', 'failed'].includes(r.state)) { return this.summary(r); }
    r.cancelled = true;
    for (const j of r.jobs) { j.kill(); }
    for (const f of r.stops) { try { f(); } catch { /* already gone */ } }
    if (r.bundle) {
      if (r.platform === 'android') { if (this.o.android) { this.o.android.terminate(r.device.id, r.bundle).catch(() => {}); } }
      else { this.o.ios.terminate(r.device.id, r.bundle).catch(() => {}); }
    }
    this.releaseMetro(r);
    this.line(r, 'faustian', replaced ? 'replaced by a new run' : 'stopped');
    this.set(r, { state: 'stopped', step: '' });
    return this.summary(r);
  }

  /** Runs on a device, still going. */
  activeOn(deviceId) { return [...this.runs.values()].filter((r) => r.device.id === deviceId && !['stopped', 'failed'].includes(r.state)); }

  close() {
    for (const r of this.runs.values()) { if (!['stopped', 'failed'].includes(r.state)) { try { this.stop(r.id); } catch { /* ignore */ } } }
    for (const folder of [...this.metros.keys()]) { this.stopMetro(folder); }
  }
}

function httpsGet(url) {
  return new Promise((resolve, reject) => {
    require('https').get(url, { timeout: 15000 }, (res) => {
      let body = '';
      res.on('data', (d) => { body += d; });
      res.on('end', () => (res.statusCode < 400 ? resolve(body) : reject(new Error(`${url}: ${res.statusCode}`))));
    }).on('error', reject).on('timeout', function onTimeout() { this.destroy(new Error('timed out')); });
  });
}

module.exports = { Runs, parseBuildErrors, freePort, portFree, metroGet, expoSdk };
