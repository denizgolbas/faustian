// A smoke launch of a built Faustian on Windows (CI): starts Faustian.exe with a scratch profile,
// user-data folder and remote debugging, then checks over the DevTools protocol that the
// workbench loads and the Faustian extension activates, that the hub answers on its named pipe,
// and that `faustian status` (bin\faustian.cmd) sees the window. Then it closes the app and
// checks the hub goes too. Takes a screenshot on the way.
// With --command, the same checks for an installed MSIX package: everything goes through its
// `faustian` command (the app execution alias), which starts the editor inside the package, and
// the editor must run from the package's folder.
// Usage: node build/windows/smoke.js <built folder> <scratch folder> [port]
//        node build/windows/smoke.js --command <...\WindowsApps\faustian.exe> <scratch folder> [port]
// Needs Node 22 (its built-in WebSocket); no packages.
const fs = require('fs');
const net = require('net');
const path = require('path');
const { spawn, execFileSync } = require('child_process');

const argv = process.argv.slice(2);
const command = argv[0] === '--command' ? argv.splice(0, 2)[1] : null;
const [appDir, scratch, portArg] = command ? [null, ...argv] : argv;
const PORT = Number(portArg) || 9333;
const ROOT = path.join(__dirname, '..', '..');
const platform = require(path.join(ROOT, 'extension', 'platform.js'));
const home = path.join(scratch, 'home');
const userData = path.join(scratch, 'ud');
const extDir = path.join(scratch, 'ext');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : typeof extra === 'string' ? extra : JSON.stringify(extra))); };

async function waitFor(what, test, ms) {
  const until = Date.now() + ms;
  let last;
  while (Date.now() < until) {
    try { last = await test(); if (last) { return last; } } catch (err) { last = err.message; }
    await sleep(500);
  }
  throw new Error(`timed out waiting for ${what} (${typeof last === 'string' ? last : JSON.stringify(last)})`);
}

/** A tiny DevTools-protocol client over Node's own WebSocket. */
function cdp(url) {
  return new Promise((resolve, reject) => {
    const socket = new WebSocket(url);
    let next = 1;
    const pending = new Map();
    socket.onmessage = (e) => {
      const m = JSON.parse(e.data);
      if (m.id && pending.has(m.id)) { const p = pending.get(m.id); pending.delete(m.id); if (m.error) { p.reject(new Error(m.error.message)); } else { p.resolve(m.result); } }
    };
    socket.onerror = () => reject(new Error('DevTools connection failed'));
    socket.onopen = () => resolve({
      send: (method, params = {}) => new Promise((ok, no) => { const id = next++; pending.set(id, { resolve: ok, reject: no }); socket.send(JSON.stringify({ id, method, params })); }),
      close: () => socket.close(),
    });
  });
}

/** `faustian.cmd <args>` (or the package's `faustian` command) as a user in the scratch profile runs it. */
function faustian(args) {
  const env = { ...process.env, USERPROFILE: home, HOME: home };
  delete env.ELECTRON_RUN_AS_NODE;
  try {
    if (command) { return { code: 0, out: execFileSync(command, args, { env, encoding: 'utf8', timeout: 60000, windowsHide: true }) }; }
    return { code: 0, out: execFileSync('cmd.exe', ['/d', '/c', path.join(appDir, 'bin', 'faustian.cmd'), ...args], { env, encoding: 'utf8', timeout: 60000, windowsHide: true }) };
  } catch (err) { return { code: err.status, out: String(err.stdout || ''), err: String(err.stderr || err.message) }; }
}

/** The editor's main process started with this smoke's DevTools port (the package's command does not wait for it). */
function mainProcess() {
  try {
    const out = execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', `Get-CimInstance Win32_Process -Filter "Name='Faustian.exe'" | Where-Object { $_.CommandLine -match '--remote-debugging-port=${PORT}' -and $_.CommandLine -notmatch '--type=' } | Select-Object -First 1 ProcessId, ExecutablePath | ConvertTo-Json`], { encoding: 'utf8', timeout: 60000, windowsHide: true });
    return out.trim() ? JSON.parse(out) : null;
  } catch { return null; }
}

async function main() {
  for (const d of [home, extDir, path.join(userData, 'User')]) { fs.mkdirSync(d, { recursive: true }); }
  fs.writeFileSync(path.join(userData, 'User', 'settings.json'), JSON.stringify({ 'window.dialogStyle': 'custom', 'security.workspace.trust.enabled': false, 'faustian.checkForUpdates': false }));
  const sock = platform.hubSocket(home);
  check('nothing listens on the scratch hub pipe before the start', !platform.hubUp(sock));

  const versionOut = faustian(['--version']);
  check(`${command ? 'faustian' : 'faustian.cmd'} --version answers before the app runs`, versionOut.code === 0 && /\d+\.\d+/.test(versionOut.out), versionOut);
  const notRunning = faustian(['status', '--json']);
  check('faustian status says not running (exit 3)', notRunning.code === 3 && /"running":\s*false/.test(notRunning.out), notRunning);

  const env = { ...process.env, USERPROFILE: home, HOME: home, FAUSTIAN_HUB_IDLE_MS: '3000' };
  delete env.ELECTRON_RUN_AS_NODE;
  const flags = [`--user-data-dir=${userData}`, `--extensions-dir=${extDir}`, `--remote-debugging-port=${PORT}`, '--disable-gpu', '--skip-welcome', '--skip-release-notes', '--disable-workspace-trust', '--new-window'];
  // The package's command opens the editor through its out/cli.js, which starts it and returns.
  const app = command ? spawn(command, flags, { env, stdio: ['ignore', 'pipe', 'pipe'] }) : spawn(path.join(appDir, 'Faustian.exe'), flags, { env, stdio: ['ignore', 'pipe', 'pipe'] });
  let appLog = '';
  app.stdout.on('data', (d) => { appLog += d; });
  app.stderr.on('data', (d) => { appLog += d; });
  const ended = new Promise((r) => app.on('exit', r));
  try {
    await waitFor('DevTools', async () => (await fetch(`http://127.0.0.1:${PORT}/json/version`)).ok, 90000);
    check('Faustian.exe starts with remote debugging', true);
    if (command) {
      const main = mainProcess();
      check('the editor runs from the package (WindowsApps)', main && /\\WindowsApps\\/i.test(main.ExecutablePath || ''), main);
    }
    const page = await waitFor('the workbench page', async () => (await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()).find((t) => t.type === 'page' && /workbench/.test(t.url)), 60000);
    const c = await cdp(page.webSocketDebuggerUrl);
    const evaluate = async (expression) => (await c.send('Runtime.evaluate', { expression, returnByValue: true })).result.value;
    await waitFor('.monaco-workbench', () => evaluate("!!document.querySelector('.monaco-workbench')"), 90000);
    check('the workbench loads', true);
    const title = await evaluate('document.title');
    check('the window is Faustian\'s', /Faustian/.test(title), title);
    // The Faustian view container in the activity bar is there once the extension is known.
    const activity = await waitFor('the Faustian activity bar item', () => evaluate("[...document.querySelectorAll('.activitybar .action-item a, .activitybar .action-item')].map((a) => a.getAttribute('aria-label') || '').find((l) => /Faustian/.test(l)) || ''"), 60000).catch((e) => e.message);
    check('the Faustian activity bar item is there', /Faustian/.test(activity), activity);
    // The extension starts (or joins) the hub on activation: its named pipe appears.
    await waitFor('the hub\'s named pipe', () => platform.hubUp(sock), 90000).catch(() => {});
    check(`the hub listens on its named pipe (${sock})`, platform.hubUp(sock));
    const hubAnswer = await new Promise((resolve) => {
      const s = net.connect(sock);
      let buf = '';
      s.on('connect', () => s.write(JSON.stringify({ t: 'hello', role: 'client', client: { name: 'smoke' } }) + '\n'));
      s.on('data', (d) => { buf += d; if (buf.includes('\n')) { s.destroy(); resolve(buf.split('\n')[0]); } });
      s.on('error', (e) => resolve(e.message));
      setTimeout(() => { s.destroy(); resolve(buf || 'no answer'); }, 10000);
    });
    check('the hub welcomes a Link client on the pipe', /"t":"welcome"/.test(hubAnswer), hubAnswer);
    // `faustian status` sees the window: the extension activated and joined the hub.
    const status = await waitFor('faustian status with a window', () => { const r = faustian(['status', '--json']); try { const j = JSON.parse(r.out); return j.running && j.windows && j.windows.length ? j : null; } catch { return null; } }, 90000).catch((e) => ({ error: e.message, last: faustian(['status', '--json']) }));
    check('faustian status answers: running, with the window (the extension activated)', status.running === true && status.windows.length >= 1, status);
    const accounts = faustian(['accounts', '--json']);
    check('faustian accounts answers through the window', accounts.code === 0 && /"accounts"|\[/.test(accounts.out), accounts);
    const shot = await c.send('Page.captureScreenshot', { format: 'png' });
    fs.writeFileSync(path.join(scratch, 'smoke.png'), Buffer.from(shot.data, 'base64'));
    console.log(`screenshot: ${path.join(scratch, 'smoke.png')}`);
    c.close();
  } catch (err) {
    check('smoke launch', false, err.message);
  } finally {
    // Close the app: everything it started goes with it; the hub then stops by itself.
    platform.killTree(app);
    if (command) { const main = mainProcess(); if (main) { platform.killTree({ pid: main.ProcessId }); } }
    await Promise.race([ended, sleep(15000)]);
    fs.writeFileSync(path.join(scratch, 'app.log'), appLog);
  }
  const gone = await waitFor('the hub to stop', () => !platform.hubUp(sock), 30000).then(() => true, () => false);
  check('the hub stops after the window closed', gone);
  console.log(`\n${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
