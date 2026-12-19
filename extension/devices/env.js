// Where the device tools are, and the environment jobs run with. The editor is a GUI app and its
// PATH is not the user's shell's: idb lives in ~/.local/bin, the Android SDK is often on no PATH at
// all. So the login shell's environment is read once, and the usual folders are added to it.
// No `vscode` here: this runs in the hub.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');
const platform = require('../platform');

/**
 * The user's real home, from the account database: tools are installed for the user, even when
 * Faustian runs with another HOME (as its test windows do).
 */
function realHome() {
  try { return os.userInfo().homedir || os.homedir(); } catch { return os.homedir(); }
}

let cached = null;
let overrides = {};

/** Sets fixed answers (the search path, the SDK) instead of asking the shell; used by tests. */
function configure(o) { overrides = { ...o }; cached = null; }

/** The login shell's environment, read once; the process's own when the shell does not answer. */
function shellEnv() {
  if (overrides.path) { return { ...process.env, PATH: overrides.path.join(path.delimiter) }; }
  if (process.platform === 'win32') { return { ...process.env }; }
  const shell = process.env.SHELL || '/bin/zsh';
  try {
    const out = execFileSync(shell, ['-ilc', 'env -0'], { timeout: 6000, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], maxBuffer: 4 * 1024 * 1024 });
    const env = {};
    for (const pair of out.split('\0')) {
      const at = pair.indexOf('=');
      if (at > 0) { env[pair.slice(0, at)] = pair.slice(at + 1); }
    }
    if (env.PATH) { return { ...process.env, PATH: env.PATH, ...(env.ANDROID_HOME ? { ANDROID_HOME: env.ANDROID_HOME } : {}), ...(env.ANDROID_SDK_ROOT ? { ANDROID_SDK_ROOT: env.ANDROID_SDK_ROOT } : {}), ...(env.JAVA_HOME ? { JAVA_HOME: env.JAVA_HOME } : {}) }; }
  } catch { /* the shell did not answer in time: the process's own environment */ }
  return { ...process.env };
}

function isFile(p) { try { return fs.statSync(p).isFile(); } catch { return false; } }
function isDir(p) { try { return fs.statSync(p).isDirectory(); } catch { return false; } }

/** The first folder of `dirs` that has `name` in it. */
function which(name, dirs) {
  // On Windows a tool has an extension (adb.exe, avdmanager.bat, npx.cmd).
  if (process.platform === 'win32') { return platform.which(name, dirs) || ''; }
  for (const dir of dirs) {
    const full = path.join(dir, name);
    if (isFile(full)) { return full; }
  }
  return '';
}

/** The Android SDK: the setting, ANDROID_HOME, ANDROID_SDK_ROOT, then where Android Studio puts it. */
function findSdk(env, setting) {
  const home = realHome();
  const list = [setting, overrides.androidSdk, env.ANDROID_HOME, env.ANDROID_SDK_ROOT,
    process.platform === 'darwin' ? path.join(home, 'Library', 'Android', 'sdk')
      : process.platform === 'win32' ? path.join(process.env.LOCALAPPDATA || path.join(home, 'AppData', 'Local'), 'Android', 'Sdk')
        : path.join(home, 'Android', 'Sdk')];
  return list.find((dir) => dir && isDir(path.join(dir, 'platform-tools'))) || '';
}

/**
 * Every tool, found once (`refresh` finds them again, after the user installed something).
 * @param {{androidSdk?: string, refresh?: boolean}} [opts]
 */
function tools(opts = {}) {
  if (cached && !opts.refresh && cached.setting === (opts.androidSdk || '')) { return cached; }
  const env = shellEnv();
  const home = realHome();
  const extra = overrides.path ? [] : process.platform === 'win32' ? platform.searchPath(home) : [path.join(home, '.local', 'bin'), '/opt/homebrew/bin', '/usr/local/bin', '/usr/bin', '/bin', '/usr/sbin'];
  const dirs = [...platform.envValue(env, 'PATH').split(path.delimiter).filter(Boolean), ...extra];
  const sdk = findSdk(env, opts.androidSdk);
  const t = {
    setting: opts.androidSdk || '',
    xcrun: which('xcrun', dirs),
    idb: which('idb', dirs),
    idbCompanion: '',
    npx: which('npx', dirs),
    node: which('node', dirs),
    sdk,
    adb: sdk ? which('adb', [path.join(sdk, 'platform-tools')]) : which('adb', dirs),
    emulator: sdk ? which('emulator', [path.join(sdk, 'emulator')]) : which('emulator', dirs),
    avdmanager: sdk ? which('avdmanager', [path.join(sdk, 'cmdline-tools', 'latest', 'bin'), path.join(sdk, 'tools', 'bin')]) : '',
    javaHome: env.JAVA_HOME || '',
    xcode: '',
  };
  // idb starts its companion by name, so the companion's folder goes on the jobs' PATH as well.
  if (t.idb) { t.idbCompanion = which('idb_companion', [path.dirname(t.idb), ...dirs]); }
  if (process.platform === 'darwin' && !overrides.path) {
    try { t.xcode = execFileSync('xcode-select', ['-p'], { encoding: 'utf8', timeout: 4000 }).trim(); } catch { /* no Xcode */ }
    if (!t.javaHome) { try { t.javaHome = execFileSync('/usr/libexec/java_home', ['-v', '17'], { encoding: 'utf8', timeout: 4000, stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { /* no JDK 17 */ } }
  }
  const pathDirs = [...new Set([
    ...(t.idbCompanion ? [path.dirname(t.idbCompanion)] : []),
    ...(t.npx ? [path.dirname(t.npx)] : []),
    ...(sdk ? [path.join(sdk, 'platform-tools'), path.join(sdk, 'emulator'), path.join(sdk, 'cmdline-tools', 'latest', 'bin')] : []),
    ...(t.javaHome ? [path.join(t.javaHome, 'bin')] : []),
    ...dirs,
  ])];
  // Every job (builds, Metro, idb, Gradle) gets this environment.
  t.env = {
    ...platform.withPath(env, pathDirs),
    ...(sdk ? { ANDROID_HOME: sdk, ANDROID_SDK_ROOT: sdk } : {}),
    ...(t.javaHome ? { JAVA_HOME: t.javaHome } : {}),
    ...(t.idbCompanion ? { IDB_COMPANION_PATH: t.idbCompanion } : {}),
  };
  // The hub itself runs as Node inside the editor; jobs must not inherit that.
  delete t.env.ELECTRON_RUN_AS_NODE;
  cached = t;
  return t;
}

/** What was found and what is missing, with a short note on how to get each missing tool. */
function report(opts) {
  const t = tools({ ...opts, refresh: true });
  const row = (name, found, note) => ({ name, found: found || '', note: found ? '' : note });
  // iOS simulators need a Mac: elsewhere only the Android tools are listed.
  const mac = process.platform === 'darwin';
  return [
    ...(mac ? [
      row('Xcode', t.xcode && t.xcrun ? t.xcode : '', 'Install Xcode from the App Store, then run `xcode-select --install`.'),
      row('idb', t.idb, 'Touches, typing and the fast live screen need idb: `brew install facebook/fb/idb-companion` and `pipx install fb-idb`.'),
      row('idb_companion', t.idbCompanion, 'Comes with idb-companion (Homebrew).'),
    ] : []),
    row('npx', t.npx, 'Expo and React Native runs need Node.js with npx.'),
    row('Android SDK', t.sdk, 'Install Android Studio, or set `faustian.devices.androidSdk` to the SDK folder.'),
    row('adb', t.adb, 'Part of the Android SDK (platform-tools).'),
    row('emulator', t.emulator, 'Part of the Android SDK (emulator).'),
    row('JDK 17', t.javaHome, 'Gradle needs a JDK, 17 or newer.'),
  ];
}

module.exports = { tools, report, configure, realHome, which };
