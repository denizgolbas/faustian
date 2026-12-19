// What differs between systems (platform.js): the hub's address, finding and starting programs,
// ending process trees, comparing paths, line endings. The pure parts are checked for Windows and
// for macOS/Linux wherever this runs; the parts that start programs run on the system at hand.
// Run: node test/platform.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn, execFileSync } = require('child_process');
const platform = require('../platform');
const { ACPConnection } = require('../acp');

const WIN = process.platform === 'win32';
const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-platform-'));
process.on('exit', () => { try { fs.rmSync(TMP, { recursive: true, force: true }); } catch { /* still in use */ } });

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : typeof extra === 'string' ? extra : JSON.stringify(extra))); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Whether a process runs. */
function alive(pid) {
  if (WIN) {
    try { return execFileSync('tasklist', ['/FI', `PID eq ${pid}`, '/NH'], { encoding: 'utf8', windowsHide: true }).includes(String(pid)); } catch { return false; }
  }
  try { process.kill(pid, 0); return true; } catch { return false; }
}

async function main() {
  // ------------------------------------------------------------ the hub's address
  const pipe = platform.hubSocket('C:\\Users\\Ada', 'win32');
  check('Windows: the hub is a named pipe with the user and a hash of the home', /^\\\\\.\\pipe\\faustian-hub-[\w.-]+-[0-9a-f]{8}$/.test(pipe), pipe);
  check('Windows: the same home in another case is the same pipe', platform.hubSocket('c:\\users\\ada', 'win32') === pipe);
  check('Windows: another home is another pipe', platform.hubSocket('C:\\Users\\Ada\\scratch', 'win32') !== pipe);
  check('macOS and Linux: the socket file in the data folder', platform.hubSocket('/home/ada', 'linux') === path.join('/home/ada', '.faustian', 'remote', 'hub.sock'));
  check('a pipe is told from a file', platform.isPipe(pipe) && platform.isPipe('//./pipe/docker_engine') && !platform.isPipe('/home/ada/.faustian/remote/hub.sock'));

  // ------------------------------------------------------------ paths
  check('Windows paths: case and slashes do not matter', platform.samePath('C:\\Users\\Ada\\Proj', 'c:/users/ada/proj/', 'win32'));
  check('Windows paths: inside, across slash styles', platform.isInside('C:/Users/Ada/Proj/src/a.js', 'c:\\users\\ada\\proj', 'win32'));
  check('Windows paths: a sibling with the same start is not inside', !platform.isInside('C:\\Users\\Ada\\Project2', 'C:\\Users\\Ada\\Proj', 'win32'));
  check('Windows paths: another drive is not inside', !platform.isInside('D:\\Users\\Ada\\Proj', 'C:\\Users\\Ada\\Proj', 'win32'));
  check('POSIX paths: case matters', !platform.samePath('/Users/ada/Proj', '/users/ada/proj', 'linux') && platform.isInside('/a/b/c', '/a/b', 'linux') && !platform.isInside('/a/bc', '/a/b', 'linux'));
  check('a folder is inside itself', platform.isInside('/a/b', '/a/b/', 'linux') && platform.isInside('C:\\a', 'c:\\A\\', 'win32'));
  const home = os.homedir();
  check('~ and ~/x and ~\\x expand', platform.expandHome('~', home) === home && platform.expandHome('~/x', home) === path.join(home, 'x') && platform.expandHome('~\\x', home) === path.join(home, 'x') && platform.expandHome('~x', home) === '~x');
  check('the home folder shows as ~', platform.tildePath(home, home) === '~' && platform.tildePath(path.join(home, 'p'), home) === `~${path.sep}p` && platform.tildePath('/elsewhere', home) === '/elsewhere');
  check('base names with either slash', platform.baseName('C:\\Users\\Ada\\proj') === 'proj' && platform.baseName('/home/ada/proj/') === 'proj');

  // ------------------------------------------------------------ finding programs
  const dirs = platform.searchPath('C:\\Users\\Ada', { APPDATA: 'C:\\Users\\Ada\\AppData\\Roaming', LOCALAPPDATA: 'C:\\Users\\Ada\\AppData\\Local', Path: 'C:\\Windows\\system32;C:\\Tools' }, 'win32');
  check('Windows search path: npm, Claude\'s installer, WinGet and PATH (split at ;)', dirs.includes('C:\\Users\\Ada\\AppData\\Roaming\\npm') && dirs.includes('C:\\Users\\Ada\\.local\\bin') && dirs.includes('C:\\Users\\Ada\\AppData\\Local\\Microsoft\\WinGet\\Links') && dirs.includes('C:\\Tools'), dirs);
  check('Windows search path: no folder twice, whatever its case', new Set(dirs.map((d) => d.toLowerCase())).size === dirs.length);
  const unixDirs = platform.searchPath('/home/ada', { PATH: '/x/bin:/y/bin' }, 'linux');
  check('macOS/Linux search path: PATH split at :', unixDirs.includes('/x/bin') && unixDirs.includes('/y/bin') && unixDirs.includes('/home/ada/.local/bin'));
  check('PATH read whatever the case of its name', platform.envValue({ Path: 'a' }, 'PATH') === 'a' && platform.envValue({ PATH: 'b' }, 'PATH') === 'b');
  check('program extensions on Windows: .exe and .cmd before .ps1; none elsewhere', (() => { const e = platform.programExts({ PATHEXT: '.COM;.EXE;.BAT;.CMD;.VBS' }, 'win32'); return e.includes('.exe') && e.includes('.cmd') && e.indexOf('.ps1') === e.length - 1 && !e.includes('.vbs'); })() && platform.programExts({}, 'linux').join() === '');

  // A folder with an npm-style install: `tool` (a shell script), `tool.cmd` and `tool.ps1`.
  const bin = path.join(TMP, 'bin');
  fs.mkdirSync(path.join(bin, 'node_modules', 'tool', 'bin'), { recursive: true });
  const script = path.join(bin, 'node_modules', 'tool', 'bin', 'tool.js');
  fs.writeFileSync(script, "process.stdout.write(JSON.stringify(process.argv.slice(2)) + '\\n');\n");
  fs.writeFileSync(path.join(bin, 'tool'), '#!/bin/sh\nexec node "$(dirname "$0")/node_modules/tool/bin/tool.js" "$@"\n', { mode: 0o755 });
  // As cmd-shim writes it.
  fs.writeFileSync(path.join(bin, 'tool.cmd'), [
    '@ECHO off', 'GOTO start', ':find_dp0', 'SET dp0=%~dp0', 'EXIT /b', ':start', 'SETLOCAL', 'CALL :find_dp0', '',
    'IF EXIST "%dp0%\\node.exe" (', '  SET "_prog=%dp0%\\node.exe"', ') ELSE (', '  SET "_prog=node"', '  SET PATHEXT=%PATHEXT:;.JS;=;%', ')', '',
    'endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & "%_prog%"  "%dp0%\\node_modules\\tool\\bin\\tool.js" %*', '',
  ].join('\r\n'));
  fs.writeFileSync(path.join(bin, 'tool.ps1'), '#!/usr/bin/env pwsh\r\n');
  const found = platform.which('tool', [path.join(TMP, 'nothing'), bin], { env: { PATHEXT: '.EXE;.CMD' }, platform: 'win32' });
  check('Windows: `tool` is found as tool.cmd, never the bare shell script', found && path.basename(found) === 'tool.cmd', found);
  check('macOS/Linux: `tool` is the executable itself', WIN || platform.which('tool', [bin]) === path.join(bin, 'tool'));
  const shim = platform.readShim(path.join(bin, 'tool.cmd'));
  check('an npm shim is read: its script, as JavaScript', shim && shim.js && path.normalize(shim.target).toLowerCase() === path.normalize(script).toLowerCase(), shim);

  // cmd.exe quoting, as cross-spawn does it.
  check('cmd quoting: a plain word', platform.cmdArg('acp') === '^"acp^"');
  check('cmd quoting: spaces, & and quotes are escaped', platform.cmdArg('a b&c"d') === '^"a^ b^&c\\^"d^"', platform.cmdArg('a b&c"d'));
  check('cmd quoting: trailing backslashes are doubled before the closing quote', platform.cmdArg('C:\\dir\\') === '^"C:\\dir\\\\^"', platform.cmdArg('C:\\dir\\'));
  check('spawnSpec changes nothing off Windows', WIN || JSON.stringify(platform.spawnSpec('/bin/echo', ['a'])) === JSON.stringify({ command: '/bin/echo', args: ['a'], options: {} }));

  // ------------------------------------------------------------ starting programs (this system)
  const runSpec = (exe, args) => new Promise((resolve) => {
    const child = platform.spawnProgram(exe, args, { env: process.env, stdio: ['ignore', 'pipe', 'pipe'] });
    let out = ''; let err = '';
    child.stdout.on('data', (d) => { out += d; });
    child.stderr.on('data', (d) => { err += d; });
    child.on('error', (e) => resolve({ code: -1, out, err: e.message }));
    child.on('close', (code) => resolve({ code, out, err }));
  });
  const tricky = ['plain', 'with space', 'a&b', 'quote"inside', 'pct%PATH%', 'caret^x', 'C:\\trail\\'];
  if (WIN) {
    const spec = platform.spawnSpec(path.join(bin, 'tool.cmd'), ['x']);
    check('Windows: an npm shim runs its script on Node, no shell', /node(\.exe)?$/i.test(spec.command) && spec.args[0].toLowerCase().endsWith('tool.js') && !spec.options.windowsVerbatimArguments, spec);
    const viaShim = await runSpec(path.join(bin, 'tool.cmd'), tricky);
    check('Windows: an npm shim gets its arguments exactly', viaShim.code === 0 && JSON.stringify(JSON.parse(viaShim.out)) === JSON.stringify(tricky), viaShim);
    // A batch file that is not a shim goes through cmd.exe, quoted.
    const echoBat = path.join(TMP, 'echo args.cmd');
    fs.writeFileSync(echoBat, `@echo off\r\n"${process.execPath}" "${script}" %*\r\n`);
    // cmd.exe reads the line twice here (once for `cmd /c`, again for the batch file's `%*`), and
    // a quote inside an argument flips its quoting for the arguments after it; so that argument
    // goes last. (cross-spawn has the same limit.)
    const forCmd = [...tricky.filter((a) => !a.includes('"')), 'quote"inside'];
    const viaCmd = await runSpec(echoBat, forCmd);
    check('Windows: another .cmd runs through cmd.exe with its arguments intact', viaCmd.code === 0 && JSON.stringify(JSON.parse(viaCmd.out)) === JSON.stringify(forCmd), viaCmd);
    // A plain .exe (node itself).
    const viaExe = await runSpec(process.execPath, ['-e', 'console.log(JSON.stringify(process.argv.slice(1)))', 'a b', 'c"d']);
    check('Windows: an .exe starts directly', viaExe.code === 0 && viaExe.out.trim() === JSON.stringify(['a b', 'c"d']), viaExe);
    // PATH under one name.
    const env = platform.withPath({ Path: 'old', PATH: 'older', Other: '1' }, ['C:\\a', 'C:\\b']);
    check('Windows: one PATH key in a child\'s environment', Object.keys(env).filter((k) => k.toUpperCase() === 'PATH').length === 1 && env.Path === 'C:\\a;C:\\b' && env.Other === '1', env);
  } else {
    const viaSh = await runSpec(path.join(bin, 'tool'), tricky);
    check('macOS/Linux: a script gets its arguments exactly', viaSh.code === 0 && JSON.stringify(JSON.parse(viaSh.out)) === JSON.stringify(tricky), viaSh);
    const env = platform.withPath({ PATH: 'old', Other: '1' }, ['/a', '/b']);
    check('macOS/Linux: PATH joined with :', env.PATH === '/a:/b' && env.Other === '1');
  }

  // Ending a tree: a Node parent that starts a Node child; both must end.
  const tree = spawn(process.execPath, ['-e', `const c = require('child_process').spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { stdio: 'ignore' }); console.log(c.pid); setInterval(() => {}, 1000);`], { stdio: ['ignore', 'pipe', 'ignore'], windowsHide: true });
  const grandchild = await new Promise((resolve) => { tree.stdout.once('data', (d) => resolve(Number(String(d).trim()))); });
  check('the tree is running', alive(tree.pid) && alive(grandchild));
  platform.killTree(tree);
  for (let i = 0; i < 40 && (alive(tree.pid) || (WIN && alive(grandchild))); i++) { await sleep(100); }
  check('killTree ends the process', !alive(tree.pid));
  if (WIN) { check('Windows: killTree ends what it started too (taskkill /T)', !alive(grandchild)); } else { try { process.kill(grandchild); } catch { /* gone */ } }

  // ------------------------------------------------------------ line endings
  const acp = new ACPConnection('x', [], {}, TMP);
  const seen = [];
  acp.onNotification = (method, params) => seen.push([method, params]);
  acp.consume('{"jsonrpc":"2.0","method":"a","params":{"n":1}}\r\n{"jsonrpc":"2.0","method":"b","params":{}}\r');
  acp.consume('\n');
  check('ACP: lines ending in CRLF are read (Windows agents)', seen.length === 2 && seen[0][0] === 'a' && seen[1][0] === 'b', seen);

  // ------------------------------------------------------------ the hub's socket, for real
  const sock = WIN ? `\\\\.\\pipe\\faustian-test-${process.pid}` : path.join(TMP, 'test.sock');
  const server = net.createServer((c) => c.on('data', (d) => c.end(`echo ${d}`)));
  await new Promise((r) => server.listen(sock, r));
  platform.protectSocket(sock);
  check('the socket (named pipe on Windows) is seen as up', platform.hubUp(sock));
  const reply = await new Promise((resolve) => { const c = net.connect(sock, () => c.write('hi')); let got = ''; c.on('data', (d) => { got += d; }); c.on('end', () => resolve(got)); c.on('error', (e) => resolve(e.message)); });
  check('a client talks to it', reply === 'echo hi', reply);
  if (!WIN) { check('the socket file is owner-only', (fs.statSync(sock).mode & 0o777) === 0o600); }
  await new Promise((r) => server.close(r));
  check('once closed, it is not seen as up (a pipe leaves nothing behind)', WIN ? !platform.hubUp(sock) : true);

  // ------------------------------------------------------------ owner-only folders
  const secret = path.join(TMP, 'secret');
  platform.protectDir(secret);
  if (WIN) {
    const acl = execFileSync('icacls', [secret], { encoding: 'utf8', windowsHide: true });
    const lines = acl.split(/\r?\n/).slice(0, -1).map((l) => l.replace(secret, '').trim()).filter((l) => l && !/^Successfully/i.test(l));
    const user = os.userInfo().username.toLowerCase();
    // Administrators may show up when the folder was made by an elevated process (as on CI); they
    // can read any file anyway. Other users, Users, Everyone and Authenticated Users must not.
    check('Windows: the folder\'s ACL has only the user, SYSTEM and Administrators, not inherited', lines.length >= 2 && lines.every((l) => l.toLowerCase().includes(user) || /SYSTEM|Administrators/i.test(l)) && !lines.some((l) => /\(I\)/.test(l)) && !lines.some((l) => /BUILTIN\\Users|Everyone|Authenticated Users/i.test(l)), lines);
    check('Windows: the ACL is set once (a marker remembers it)', fs.existsSync(path.join(secret, '.owner-only')));
  } else {
    check('macOS/Linux: the folder is 0700', (fs.statSync(secret).mode & 0o777) === 0o700);
  }

  console.log(`\n${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
