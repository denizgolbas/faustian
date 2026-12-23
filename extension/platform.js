// What differs between macOS, Linux and Windows, in one place, so the rest of the extension, the
// hub and the CLI stay the same everywhere: where the hub listens, finding and starting programs,
// ending them with everything they started, comparing paths, opening things, keeping files
// owner-only and keeping the computer awake. Nothing here needs `vscode`.
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');
const { spawn, execFileSync } = require('child_process');

const IS_WIN = process.platform === 'win32';

// ---------------------------------------------------------------- the hub's socket

/**
 * Where the hub listens. A socket file in the data folder on macOS and Linux (owner-only through
 * the folder). On Windows a named pipe, which lives outside the file system: its name carries the
 * user and a hash of the data folder, so a second data folder (a test, another HOME) has its own
 * hub, as a socket file in that folder would. Node's named pipes get Windows' default security
 * (full access for the user, SYSTEM and administrators, read-only for others), and every exchange
 * on the hub starts with the client writing, so other users cannot join.
 */
function hubSocket(home = os.homedir(), platform = process.platform) {
  const dir = path.join(home, '.faustian', 'remote');
  if (platform !== 'win32') { return path.join(dir, 'hub.sock'); }
  const user = String(safeUser() || 'user').replace(/[^\w.-]/g, '_');
  const hash = crypto.createHash('sha256').update(path.resolve(home).toLowerCase()).digest('hex').slice(0, 8);
  return `\\\\.\\pipe\\faustian-hub-${user}-${hash}`;
}

function safeUser() { try { return os.userInfo().username; } catch { return process.env.USERNAME || process.env.USER || ''; } }

/** Whether an address is a Windows named pipe rather than a file. */
const isPipe = (p) => /^[\\/]{2}[.?][\\/]pipe[\\/]/i.test(String(p || ''));

/** Whether the hub's socket (or pipe) is there: a hub listens, or left its socket file. */
const hubUp = (sock) => (isPipe(sock) ? pipeExists(sock, true) : fs.existsSync(sock));

/**
 * Removes a socket file left by a hub that crashed. A named pipe ends with its server, so there is
 * never one to remove.
 */
function clearStaleSocket(sock) {
  if (isPipe(sock)) { return; }
  try { fs.rmSync(sock, { force: true }); } catch { /* gone */ }
}

/** Keeps a freshly made socket owner-only (a pipe has its own security, see hubSocket). */
function protectSocket(sock) {
  if (isPipe(sock)) { return; }
  try { fs.chmodSync(sock, 0o600); } catch { /* ignore */ }
}

let pipeList = { at: 0, names: new Set() };
/**
 * Whether a named pipe is there, from the pipe list (opening it would use up one of its
 * instances). The list is read at most every two seconds unless `fresh`.
 */
function pipeExists(p, fresh = false) {
  if (!IS_WIN) { return false; }
  if (fresh || Date.now() - pipeList.at > 2000) {
    let names = [];
    try { names = fs.readdirSync('\\\\.\\pipe\\'); } catch { /* none listed */ }
    pipeList = { at: Date.now(), names: new Set(names.map((n) => n.toLowerCase())) };
  }
  return pipeList.names.has(String(p).replace(/^[\\/]{2}[.?][\\/]pipe[\\/]/i, '').toLowerCase());
}

// ---------------------------------------------------------------- owner-only files

const protectedDirs = new Set();
/**
 * Makes a folder readable by its owner only. Modes do that on macOS and Linux. On Windows they do
 * nothing, so the folder gets an explicit ACL, once: inheritance off, full control for the user and
 * SYSTEM, nobody else. Files and folders made in it later inherit that.
 */
function protectDir(dir) {
  try { fs.mkdirSync(dir, { recursive: true, mode: 0o700 }); } catch { /* reported by whoever writes there */ }
  if (!IS_WIN || protectedDirs.has(dir)) { return; }
  protectedDirs.add(dir);
  const marker = path.join(dir, '.owner-only');
  if (fs.existsSync(marker)) { return; }
  const who = process.env.USERDOMAIN ? `${process.env.USERDOMAIN}\\${safeUser()}` : safeUser();
  try {
    execFileSync('icacls', [dir, '/inheritance:r', '/grant:r', `${who}:(OI)(CI)F`, '/grant:r', '*S-1-5-18:(OI)(CI)F'], { stdio: 'ignore', windowsHide: true, timeout: 20000 });
    fs.writeFileSync(marker, 'This folder is readable by its owner only (icacls).\r\n');
  } catch { /* the profile's own ACL still keeps other users out */ }
}

// ---------------------------------------------------------------- finding programs

/** The folders programs are looked for in: the usual install folders and PATH. */
function searchPath(home = os.homedir(), env = process.env, platform = process.platform) {
  const pathVar = envValue(env, 'PATH');
  if (platform !== 'win32') {
    const p = path.posix;
    return [...new Set([
      p.join(home, '.local/bin'), p.join(home, '.local/share/mise/shims'), p.join(home, '.npm-global/bin'), p.join(home, '.bun/bin'), p.join(home, '.opencode/bin'),
      '/opt/homebrew/bin', '/usr/local/bin', '/snap/bin', ...pathVar.split(':').filter(Boolean), '/usr/bin', '/bin',
    ])];
  }
  const w = path.win32;
  const appData = env.APPDATA || w.join(home, 'AppData', 'Roaming');
  const local = env.LOCALAPPDATA || w.join(home, 'AppData', 'Local');
  const programs = env.ProgramFiles || 'C:\\Program Files';
  return uniqueCi([
    w.join(home, '.local', 'bin'), w.join(appData, 'npm'), w.join(home, '.bun', 'bin'), w.join(home, '.opencode', 'bin'),
    w.join(local, 'mise', 'shims'), w.join(home, 'scoop', 'shims'), w.join(local, 'Microsoft', 'WinGet', 'Links'),
    w.join(local, 'Programs', 'cloudflared'), w.join(programs, 'nodejs'), w.join(programs, 'Docker', 'Docker', 'resources', 'bin'),
    ...pathVar.split(';').filter(Boolean),
  ]);
}

function uniqueCi(list) {
  const seen = new Set();
  return list.filter((d) => { const k = d.toLowerCase().replace(/[\\/]+$/, ''); if (seen.has(k)) { return false; } seen.add(k); return true; });
}

/** A variable of an environment, whatever the case of its name (Windows has `Path`). */
function envValue(env, name) {
  if (env[name] !== undefined) { return String(env[name]); }
  const key = Object.keys(env).find((k) => k.toUpperCase() === name);
  return key ? String(env[key]) : '';
}

/** The extensions a program may have: none on macOS and Linux, PATHEXT's (and .ps1 last) on Windows. */
function programExts(env = process.env, platform = process.platform) {
  if (platform !== 'win32') { return ['']; }
  const listed = (envValue(env, 'PATHEXT') || '.COM;.EXE;.BAT;.CMD').split(';').filter(Boolean).map((e) => e.toLowerCase());
  return [...new Set([...listed.filter((e) => ['.exe', '.cmd', '.bat', '.com'].includes(e)), '.exe', '.cmd', '.bat', '.ps1'])];
}

/**
 * Finds the full path of a program in the given folders, or null. On Windows a name is tried with
 * each program extension, never bare: npm puts a shell script without one next to its `.cmd`.
 */
function which(name, dirs = searchPath(), { env = process.env, platform = process.platform } = {}) {
  const win = platform === 'win32';
  const exts = win && path.extname(name) ? [''] : programExts(env, platform);
  for (const dir of dirs) {
    for (const ext of exts) {
      const full = path.join(dir, name + ext);
      try {
        if (win) { if (fs.statSync(full).isFile()) { return full; } } else { fs.accessSync(full, fs.constants.X_OK); return full; }
      } catch { /* next */ }
    }
  }
  return null;
}

/**
 * An environment with PATH set to `dirs`, under the one name the system uses. On Windows the
 * variable is `Path`, and a child given both `Path` and `PATH` gets either one.
 */
function withPath(env, dirs) {
  const out = { ...env };
  const value = Array.isArray(dirs) ? dirs.join(path.delimiter) : dirs;
  if (!IS_WIN) { out.PATH = value; return out; }
  for (const k of Object.keys(out)) { if (k.toUpperCase() === 'PATH') { delete out[k]; } }
  out.Path = value;
  return out;
}

// ---------------------------------------------------------------- starting and ending programs

const CMD_META = /([()\][%!^"`<>&|;, *?])/g;

/** One argument for `cmd.exe /d /s /c "…"`, quoted and escaped (as cross-spawn does). */
function cmdArg(arg, twice = false) {
  let s = String(arg);
  s = s.replace(/(\\*)"/g, '$1$1\\"').replace(/(\\*)$/, '$1$1');
  s = `"${s}"`.replace(CMD_META, '^$1');
  return twice ? s.replace(CMD_META, '^$1') : s;
}

/**
 * The program an npm shim (`codex.cmd`) runs: its script and whether it is JavaScript. Running that
 * directly needs no shell and no quoting.
 */
function readShim(file) {
  let text = '';
  try { text = fs.readFileSync(file, 'utf8'); } catch { return null; }
  const all = [...text.matchAll(/"%~?dp0%?\\?([^"%]+)"\s+%\*/gi)];
  const m = all.length ? all[all.length - 1] : null;
  if (!m) { return null; }
  const target = path.join(path.dirname(file), ...m[1].split(/[\\/]/));
  if (!fs.existsSync(target)) { return null; }
  return { target, js: /\.(c|m)?js$/i.test(target) };
}

/**
 * How to start a program with arguments, as `{command, args, options}` for `spawn`. Nothing changes
 * on macOS and Linux. On Windows, where Node refuses to start `.cmd` files without a shell: an npm
 * shim runs its script on Node directly; another `.cmd`/`.bat` runs through `cmd.exe` with every
 * argument escaped; a `.ps1` through PowerShell. Console windows are hidden.
 */
function spawnSpec(executable, args = [], { env = process.env, nodePath = null } = {}) {
  if (!IS_WIN) { return { command: executable, args, options: {} }; }
  const options = { windowsHide: true };
  const ext = path.extname(executable).toLowerCase();
  if (ext === '.cmd' || ext === '.bat') {
    const shim = readShim(executable);
    if (shim && !shim.js) { return { command: shim.target, args, options }; }
    if (shim) {
      const beside = path.join(path.dirname(executable), 'node.exe');
      const node = fs.existsSync(beside) ? beside : nodePath || which('node', searchPath(os.homedir(), env), { env });
      if (node) { return { command: node, args: [shim.target, ...args], options }; }
    }
    const line = [String(executable).replace(CMD_META, '^$1'), ...args.map((a) => cmdArg(a))].join(' ');
    return { command: envValue(env, 'COMSPEC') || 'cmd.exe', args: ['/d', '/s', '/c', `"${line}"`], options: { ...options, windowsVerbatimArguments: true } };
  }
  if (ext === '.ps1') {
    return { command: 'powershell.exe', args: ['-NoLogo', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', executable, ...args], options };
  }
  return { command: executable, args, options };
}

/** `spawn`, through spawnSpec: the same call starts a program on every system. */
function spawnProgram(executable, args, options = {}) {
  const spec = spawnSpec(executable, args, { env: options.env || process.env });
  return spawn(spec.command, spec.args, { ...options, ...spec.options });
}

/**
 * Ends a child and what it started. On Windows a kill ends only the process itself (often a shim
 * or Node running an adapter), so `taskkill /T` ends the whole tree. Elsewhere the signal is sent
 * as before.
 */
function killTree(child, signal = 'SIGTERM') {
  if (!child || !child.pid) { return; }
  if (IS_WIN) {
    try {
      const k = spawn('taskkill', ['/pid', String(child.pid), '/T', '/F'], { stdio: 'ignore', windowsHide: true });
      k.on('error', () => { try { child.kill(); } catch { /* gone */ } });
    } catch { try { child.kill(); } catch { /* gone */ } }
    return;
  }
  try { child.kill(signal); } catch { /* gone */ }
}

/** Ends one process by its id, never what it started (on Windows `taskkill` without /T). */
function killOne(pid) {
  if (IS_WIN) {
    try { const k = spawn('taskkill', ['/pid', String(pid), '/F'], { stdio: 'ignore', windowsHide: true }); k.on('error', () => {}); } catch { /* gone */ }
    return;
  }
  try { process.kill(pid, 'SIGTERM'); } catch { /* gone */ }
}

/** Ends a process by its id, with what it started on Windows (see killTree). */
function killPid(pid, signal = 'SIGTERM') {
  if (IS_WIN) { killTree({ pid }); return; }
  process.kill(pid, signal);
}

/** Opens an address or a file with the system's usual program, detached. */
function openDefault(target) {
  // explorer.exe takes an address as it is, with no shell in between to read `&` in it.
  const [cmd, args] = IS_WIN ? ['explorer.exe', [target]] : process.platform === 'darwin' ? ['open', [target]] : ['xdg-open', [target]];
  try { const child = spawn(cmd, args, { detached: true, stdio: 'ignore' }); child.on('error', () => {}); child.unref(); } catch { /* nothing to open with */ }
}

/**
 * Keeps the computer from sleeping while `pid` runs (phone access). caffeinate on macOS,
 * systemd-inhibit on Linux, and on Windows PowerShell holding SetThreadExecutionState.
 * @returns {import('child_process').ChildProcess|null}
 */
function keepAwake(pid = process.pid) {
  let cmd;
  if (process.platform === 'darwin') { cmd = ['caffeinate', ['-i', '-w', String(pid)]]; }
  else if (IS_WIN) {
    const script = [
      "$k = Add-Type -Name P -Namespace FaustianAwake -PassThru -MemberDefinition '[DllImport(\"kernel32.dll\")] public static extern uint SetThreadExecutionState(uint f);'",
      '$null = $k::SetThreadExecutionState(0x80000001)',
      `while (Get-Process -Id ${Number(pid)} -ErrorAction SilentlyContinue) { Start-Sleep -Seconds 30 }`,
    ].join('; ');
    cmd = ['powershell.exe', ['-NoLogo', '-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(script, 'utf16le').toString('base64')]];
  } else { cmd = ['systemd-inhibit', ['--what=sleep:idle', '--who=Faustian', '--why=Phone access', 'sleep', 'infinity']]; }
  try { return spawn(cmd[0], cmd[1], { stdio: 'ignore', windowsHide: true }); } catch { return null; }
}

// ---------------------------------------------------------------- paths

/** A path as it is compared: resolved, and on Windows with one kind of slash and one case. */
function pathKey(p, platform = process.platform) {
  if (platform !== 'win32') { return path.posix.resolve(String(p || '')).replace(/(.)\/+$/, '$1'); }
  return path.win32.resolve(String(p || '')).replace(/(.)[\\/]+$/, '$1').toLowerCase();
}

/** Whether two paths name the same place (case and slashes do not matter on Windows). */
const samePath = (a, b, platform = process.platform) => !!a && !!b && pathKey(a, platform) === pathKey(b, platform);

/** Whether `child` is `parent` or inside it. */
function isInside(child, parent, platform = process.platform) {
  if (!child || !parent) { return false; }
  const c = pathKey(child, platform);
  const p = pathKey(parent, platform);
  const sep = platform === 'win32' ? '\\' : '/';
  return c === p || c.startsWith(p.endsWith(sep) ? p : p + sep);
}

/**
 * Whether two chats' folders say they work on the same thing: the same folder, or one inside the
 * other. The home folder and a disk's root are too wide to say so: a chat opened there would count
 * as working on everything under it.
 */
function sameWorkFolder(a, b, home = os.homedir(), platform = process.platform) {
  if (!a || !b) { return false; }
  const P = platform === 'win32' ? path.win32 : path.posix;
  const wide = (x) => samePath(x, home, platform) || samePath(x, P.parse(P.resolve(String(x))).root, platform);
  if (wide(a) || wide(b)) { return false; }
  return isInside(a, b, platform) || isInside(b, a, platform);
}

/** `~`, `~/x` and `~\x` with the home folder in place of the tilde. */
function expandHome(p, home = os.homedir()) {
  const s = String(p || '');
  if (s === '~') { return home; }
  return /^~[\\/]/.test(s) ? path.join(home, s.slice(2)) : s;
}

/** The home folder as `~` in a path shown to the user. */
function tildePath(p, home = os.homedir()) {
  if (!p) { return ''; }
  if (samePath(p, home)) { return '~'; }
  return isInside(p, home) ? '~' + p.slice(home.length) : p;
}

/** The last part of a path written with either slash (paths from another system, or a webview). */
const baseName = (p) => String(p || '').split(/[\\/]/).filter(Boolean).pop() || String(p || '');

/**
 * Links `target` to `source`. A folder is linked as a junction on Windows, which needs no
 * administrator rights; a file is linked when Windows allows it (developer mode) and copied when it
 * does not.
 */
function linkPath(source, target) {
  if (!IS_WIN) { fs.symlinkSync(source, target); return; }
  if (fs.statSync(source).isDirectory()) { fs.symlinkSync(source, target, 'junction'); return; }
  try { fs.symlinkSync(source, target, 'file'); } catch { fs.copyFileSync(source, target); }
}

module.exports = {
  IS_WIN, hubSocket, isPipe, hubUp, clearStaleSocket, protectSocket, pipeExists, protectDir,
  searchPath, envValue, programExts, which, withPath,
  cmdArg, readShim, spawnSpec, spawnProgram, killTree, killPid, killOne, openDefault, keepAwake,
  pathKey, samePath, isInside, sameWorkFolder, expandHome, tildePath, baseName, linkPath,
};
