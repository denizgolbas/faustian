// The plan/09 §4 scenarios against Faustian v2, over the Chrome DevTools Protocol, writing the same
// result files as `faustian-bench --bench` (schema faustian-bench/1, bench/README.md).
//
//   node bench/v2/bench.mjs <scenario|all> [--out DIR] [--runs N] [--quick]
//   scenarios: start-cold first-launch type-200 scroll-100k open-1gb chats-5 idle-cpu scroll-chat-5000
//
// Safety (owner rules, /tmp/spike/RULES.md UPDATE 2):
// - only a COPY of the app runs, with LSUIElement set (prepare.sh), launched by `open -g -j -n`:
//   no Dock icon, never activated, never in front; driven and read only through CDP;
// - it gets a clean environment (`env -i`) and its own HOME, --user-data-dir and --extensions-dir,
//   so it never sees the real ~/.faustian or a parent Faustian's VSCODE_* / ELECTRON_RUN_AS_NODE;
// - every chat runs v2's stand-in agent (FAUSTIAN_TEST_AGENT): no account, no network, no model.
//
// On 24 Dec 2026 the copy became the frontmost app for about 6 s, and the cause is NOT confirmed:
// v2 reveals its shell and chat panels with preserveFocus=false (shell/window.js 254, 357), and
// `faustian start`, a click on a chat row and `faustian reveal` all reach that code. So the driver
// runs on its own only on a GitHub-hosted runner (v2-baseline.yml), where no one's screen is in
// front. Anywhere else it refuses unless FAUSTIAN_BENCH_FOCUS_TESTED=1, which may be set only after
// an isolated focus test done with the owner at the machine (bench/README.md).
import { targets, connect } from './cdp.mjs';
import { cleanLeftovers, onRunner } from './leftovers.mjs';
import { execFileSync, spawn } from 'child_process';
import fs from 'fs';
import os from 'os';
import path from 'path';

const RUNNER = onRunner();
if (!RUNNER && process.env.FAUSTIAN_BENCH_FOCUS_TESTED !== '1') {
  console.error('bench.mjs: refused. The v2 copy came to the front once and the cause is not confirmed.\n' +
    'It runs on a GitHub-hosted runner (v2-baseline.yml). Elsewhere, set FAUSTIAN_BENCH_FOCUS_TESTED=1 only after the isolated focus test with the owner at the machine (bench/README.md).');
  process.exit(4);
}

const here = path.dirname(new URL(import.meta.url).pathname);
const APP = process.env.V2_APP || '/tmp/s12/v2/Faustian.app';
const BUNDLE = 'dev.faustian.s12bench';
// Only the copy prepare.sh made may run or be killed: never anything under /Applications, never a
// bundle without the bench id and LSUIElement (pkill -f below uses this path as its pattern).
(() => {
  const plist = (k) => { try { return execFileSync('/usr/libexec/PlistBuddy', ['-c', `Print :${k}`, path.join(APP, 'Contents/Info.plist')]).toString().trim(); } catch { return ''; } };
  let real = '';
  try { real = fs.realpathSync(APP); } catch { /* missing */ }
  const why = !real ? 'it does not exist'
    : /^\/(System\/)?Applications\//.test(real) || real.startsWith(path.join(os.homedir(), 'Applications')) ? 'it is an installed app'
      : plist('CFBundleIdentifier') !== BUNDLE ? `its bundle id is not ${BUNDLE}`
        : plist('LSUIElement') !== 'true' ? 'LSUIElement is not set' : '';
  if (why) { console.error(`bench.mjs: refused V2_APP=${APP}: ${why}. Make the copy with bench/v2/prepare.sh.`); process.exit(4); }
})();
const APP_REAL = fs.realpathSync(APP);
// The pattern every kill uses: the copy's own executables, nothing else.
const KILL_PATTERN = `${APP_REAL}/Contents/`;
const ROOT = process.env.V2_ROOT || '/tmp/s12/v2/run';
const PROBE = process.env.FBENCH_PROBE || path.join(here, '../../target/release/fbench-probe');
const BIG_LOG = process.env.BIG_LOG || '/tmp/s12/data/log-1073741824.log';
const NEEDLE = 'NEEDLE-S12-END';
const PORT = 9341;
// Each scenario gets its own HOME (chats are kept there and would be restored by the next launch).
let HOME = path.join(ROOT, 'home');
const EXT = path.join(APP, 'Contents/Resources/app/extensions/faustian');
const STUB = path.join(EXT, 'test/stub-agent.js');
const BIN = path.join(APP, 'Contents/MacOS/Faustian');
const clean = () => ({ HOME, PATH: '/usr/bin:/bin:/usr/sbin:/sbin', LANG: 'en_US.UTF-8', TMPDIR: '/tmp/' });

const args = process.argv.slice(2);
const opt = (k, d) => { const i = args.indexOf(k); return i >= 0 ? args[i + 1] : d; };
const QUICK = args.includes('--quick');
const OUT = opt('--out', '/tmp/s12/out');
const RUNS = Number(opt('--runs', QUICK ? 2 : 5));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const log = (...a) => console.error('[v2]', ...a);

// ---------- results (mirrors crates/faustian-bench/src/{stats,budgets,result}.rs) ----------
const GATES = { B1: 300, B2: 500, B3: 600, B4b: 10, B5b: 10, B6: 16, 'B7:dropped_frames': 0, 'B7:frame_ms': 8.33, 'B8:dropped_frames': 0, B9: 500, 'B10:jump_last_ms': 300, 'B10:search_ms': 2000, B11: 100, B13: 150, B14: 400, B15: 2300, 'B16:cpu_pct': 0.5, 'B16:wakeups_per_s': 10 };
const pct = (s, p) => (s.length ? s[Math.min(s.length - 1, Math.floor(s.length * p))] : null);
function metric(id, budget, unit, samples) {
  const s = samples.filter(Number.isFinite).sort((a, b) => a - b);
  const gate = GATES[`${budget}:${id}`] ?? GATES[budget];
  const m = { id, budget, unit, n: s.length, p50: pct(s, 0.5), p95: pct(s, 0.95), max: s.length ? s[s.length - 1] : null };
  if (samples.length <= 1000) { m.samples = samples.map((v) => Math.round(v * 1000) / 1000); }
  if (gate !== undefined && s.length) { m.gate = gate; m.pass = m.p95 <= gate; }
  return m;
}
const version = () => execFileSync('/usr/libexec/PlistBuddy', ['-c', 'Print :CFBundleShortVersionString', path.join(APP, 'Contents/Info.plist')]).toString().trim();
function result(scenario, metrics, notes = []) {
  const r = {
    schema: 'faustian-bench/1', scenario, target: 'v2', version: version(),
    machine: { os: 'macos', arch: process.arch === 'arm64' ? 'aarch64' : process.arch, cpu: os.cpus()[0].model, mem_gb: os.totalmem() / 2 ** 30, reference: process.env.FAUSTIAN_REF_MACHINE || '' },
    started: Math.floor(Date.now() / 1000), metrics, notes,
  };
  if (RUNNER) { r.notes.push(frontNote(scenario)); }
  fs.mkdirSync(OUT, { recursive: true });
  fs.writeFileSync(path.join(OUT, `v2-${scenario}.json`), JSON.stringify(r, null, 2) + '\n');
  for (const m of metrics) { log(scenario.padEnd(16), m.id.padEnd(26), (m.budget || '').padEnd(4), 'p50', m.p50?.toFixed(2), 'p95', m.p95?.toFixed(2), 'max', m.max?.toFixed(2), m.unit, m.gate !== undefined ? `gate ${m.gate} ${m.pass ? 'ok' : 'MISSED'}` : ''); }
  return r;
}

// ---------- front-app guard (a separate process: guard.mjs) ----------
// It runs outside this event loop, so it keeps watching while the driver blocks in execFileSync
// (cli start, the idle probe, wc on the big log). It kills the copy when it is frontmost, when this
// driver dies, or when told to stop; an abort leaves ABORT_FILE behind and the driver stops.
// On a GitHub-hosted runner it only reports: each time the copy comes to the front it writes the
// scenario then running (SCENARIO_FILE) to FRONT_LOG, and the run goes on; every result says how
// often it happened in its scenario.
const ABORT_FILE = path.join(ROOT, 'guard-abort');
const FRONT_LOG = path.join(OUT, 'guard-front.log');
const SCENARIO_FILE = path.join(ROOT, 'guard-scenario');
let guard = null;
function startGuard() {
  if (guard) { return; }
  fs.mkdirSync(ROOT, { recursive: true });
  fs.rmSync(ABORT_FILE, { force: true });
  const report = RUNNER ? ['--report', FRONT_LOG, SCENARIO_FILE] : [];
  guard = spawn(process.execPath, [path.join(here, 'guard.mjs'), BUNDLE, KILL_PATTERN, String(process.pid), ABORT_FILE, ...report], { stdio: ['ignore', 'inherit', 'inherit'] });
}
function frontNote(scenario) {
  let n = 0;
  try { n = fs.readFileSync(FRONT_LOG, 'utf8').split('\n').filter((l) => l.split(' ')[1] === scenario).length; } catch { /* none */ }
  return `guard (GitHub runner, report only): the copy came to the front ${n} time(s) in this scenario`;
}
function stopGuard() {
  if (guard) { try { guard.kill('SIGTERM'); } catch { /* gone */ } guard = null; }
}
function checkAbort() {
  if (fs.existsSync(ABORT_FILE)) { console.error('[v2] ABORT: the guard saw the copy in front and killed it.'); teardown(); process.exit(3); }
}
function killCopy() { try { execFileSync('/usr/bin/pkill', ['-9', '-f', KILL_PATTERN]); } catch { /* none */ } }
/**
 * Kills the copy and the guard. What the copy wrote under ~/Library for its bundle id is removed only
 * on a GitHub-hosted runner (leftovers.mjs); on any other machine it is only listed.
 */
function teardown() {
  killCopy();
  stopGuard();
  const r = cleanLeftovers();
  for (const p of r.kept) { log(`left in place (not a GitHub runner): ${p}`); }
}
for (const sig of ['SIGINT', 'SIGTERM', 'SIGHUP']) { process.on(sig, () => { console.error(`[v2] ${sig}: killing the copy and the guard`); teardown(); process.exit(130); }); }
process.on('exit', () => { killCopy(); stopGuard(); });

// ---------- processes ----------
const probe = (...a) => JSON.parse(execFileSync(PROBE, a.map(String)).toString());
const psRows = () => execFileSync('/bin/ps', ['-axo', 'pid=,ppid=,command=']).toString().split('\n').filter(Boolean).map((l) => /^\s*(\d+)\s+(\d+)\s*(.*)$/.exec(l)).filter(Boolean).map((m) => ({ pid: +m[1], ppid: +m[2], cmd: m[3] }));
const mainPid = (ud) => psRows().find((r) => r.cmd.startsWith(fs.realpathSync(BIN)) && r.cmd.includes(`--user-data-dir=${ud}`) && !r.cmd.includes('--type='))?.pid;
const stubPids = () => psRows().filter((r) => r.cmd.includes(STUB) || r.cmd.includes('stub-agent.js')).map((r) => r.pid);
async function killAll() {
  killCopy();
  for (let i = 0; i < 50; i++) { if (!psRows().some((r) => r.cmd.includes(KILL_PATTERN))) { return; } await sleep(100); }
}

function settings(ud, extra = {}) {
  fs.mkdirSync(path.join(ud, 'User'), { recursive: true });
  fs.writeFileSync(path.join(ud, 'User/settings.json'), JSON.stringify({
    'workbench.editorLargeFileConfirmation': 4096, 'workbench.startupEditor': 'none', 'update.mode': 'none', 'telemetry.telemetryLevel': 'off',
    'extensions.autoCheckUpdates': false, 'extensions.autoUpdate': false, 'faustian.checkForUpdates': false,
    'window.restoreWindows': 'none', 'window.dialogStyle': 'custom', 'workbench.enableExperiments': false, 'security.workspace.trust.enabled': false, ...extra,
  }, null, 1));
}

/** Launches the hidden copy; returns its CDP connection, main pid and process start time (epoch ms). */
/** Chromium flags that keep a hidden window's renderer and timers at full speed (all scenarios but idle-cpu). */
const UNTHROTTLED = ['--disable-backgrounding-occluded-windows', '--disable-renderer-backgrounding', '--disable-background-timer-throttling'];
async function launch({ home = 'home', ud = path.join(ROOT, 'ud'), shell = true, files = [path.join(ROOT, 'ws')], env = {}, fresh = false, chats = false, throttled = false } = {}) {
  startGuard();
  await killAll();
  HOME = path.join(ROOT, home);
  if (fresh) { fs.rmSync(ud, { recursive: true, force: true }); }
  // A clean HOME each launch: no chats from an earlier scenario come back.
  fs.rmSync(HOME, { recursive: true, force: true });
  fs.mkdirSync(HOME, { recursive: true });
  if (chats) { setupAccounts(); }
  settings(ud, { 'faustian.shell.enabled': shell });
  fs.mkdirSync(path.join(ROOT, 'ext'), { recursive: true });
  const envs = Object.entries({ HOME, FAUSTIAN_TEST_AGENT: STUB, ...env }).flatMap(([k, v]) => ['--env', `${k}=${v}`]);
  const t0 = Date.now();
  // No `-ApplePersistenceIgnoreState YES`: v2's argument parser reads it as short flags, `-s` among
  // them (--status), and the copy exits at once ("The --status argument can only be used if
  // Faustian is already running"). window.restoreWindows: none keeps the windows from coming back.
  const appLog = path.join(ROOT, `app-${path.basename(ud)}.log`);
  fs.rmSync(appLog, { force: true });
  execFileSync('/usr/bin/open', ['-g', '-j', '-n', '--stdout', appLog, '--stderr', appLog, '-a', APP, ...envs, '--args', `--user-data-dir=${ud}`, `--extensions-dir=${path.join(ROOT, 'ext')}`, `--remote-debugging-port=${PORT}`,
    '--use-mock-keychain', '--disable-crash-reporter', ...(throttled ? [] : UNTHROTTLED), '--skip-release-notes', '--skip-welcome', '--disable-workspace-trust', ...files], { env: clean() });
  let pid;
  for (let i = 0; i < 200 && !pid; i++) { pid = mainPid(ud); if (!pid) { await sleep(20); } }
  if (!pid) { throw new Error('v2 did not start'); }
  // The start time matters only to start-cold; a copy that already exited is caught below.
  let startMs = NaN;
  try { startMs = probe('start', pid).start_us / 1000; } catch (e) { log(`no start time for pid ${pid}: ${String(e.message).split('\n')[0]}`); }
  let t, last = '';
  for (let i = 0; i < 3000 && !t; i++) {
    try { const all = await targets(PORT); t = all.find((x) => x.type === 'page' && x.url.includes('workbench.html')); last = JSON.stringify(all.map((x) => [x.type, x.url.slice(0, 80)])); } catch (e) { last = String(e.message || e); }
    if (!t) { await sleep(10); }
  }
  if (!t) {
    const alive = psRows().filter((r) => r.cmd.includes(KILL_PATTERN)).map((r) => `${r.pid} ${r.cmd.slice(0, 120)}`);
    let out = '';
    try { out = fs.readFileSync(appLog, 'utf8').split('\n').filter((l) => !/XPC error|is not in the list of known options/.test(l)).slice(-25).join('\n'); } catch { /* none */ }
    throw new Error(`no workbench page on CDP port ${PORT}; last answer: ${last}; copy processes: ${alive.length ? alive.join(' | ') : 'none'}; the copy's output:\n${out}`);
  }
  const c = connect(t.webSocketDebuggerUrl); await c.ready;
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true });
  return { c, pid, startMs, openMs: t0, ud };
}
async function poll(fn, timeout = 120000, every = 5) {
  const s = Date.now();
  for (;;) { checkAbort(); let v = null; try { v = await Promise.race([fn(), sleep(3000).then(() => null)]); } catch { /* not yet */ } if (v) { return v; } if (Date.now() - s > timeout) { return null; } await sleep(every); }
}
const cli = (...a) => {
  let out;
  try { out = execFileSync(BIN, [path.join(EXT, 'cli/faustian.js'), ...a, '--json'], { env: { ...clean(), ELECTRON_RUN_AS_NODE: '1' }, encoding: 'utf8', timeout: 60000 }); } catch (e) {
    // The command line alone says nothing; the CLI's own words say why it refused.
    const tail = (x) => String(x || '').trim().split('\n').slice(-15).join('\n');
    throw new Error(`faustian ${a[0]} failed (exit ${e.status ?? e.signal}):\nstdout: ${tail(e.stdout)}\nstderr: ${tail(e.stderr)}`);
  }
  try { return JSON.parse(out.trim().split('\n').pop()); } catch { return out; } };

function setupAccounts() {
  const dir = path.join(HOME, 'accounts', 'claude-bench');
  fs.mkdirSync(dir, { recursive: true });
  fs.mkdirSync(path.join(HOME, '.faustian'), { recursive: true });
  fs.writeFileSync(path.join(HOME, '.faustian/accounts.json'), JSON.stringify([{ id: 'claude-bench', tool: 'claude', label: 'Bench', directory: dir, group: '', isDefault: true }], null, 1));
}

// ---------- frames: v2's shell is a webview (outer iframe target, inner #active-frame); a chat in it
// is a sandboxed srcdoc iframe (.a-chatframe) with its own CDP target holding #log and #input ----------
async function chatFrame(timeout = 60000) {
  return poll(async () => {
    for (const t of (await targets(PORT)).filter((x) => x.type === 'iframe' && x.url === 'about:srcdoc')) {
      const c = connect(t.webSocketDebuggerUrl); await c.ready;
      const ok = await c.evalJs(`!!(document.getElementById('input')&&document.getElementById('log'))`).catch(() => false);
      if (ok) { return c; }
      c.close();
    }
    return null;
  }, timeout, 200);
}
const IN = 'document';
const INW = 'window';
/** Where the chat log's centre is in workbench page coordinates. */
async function chatLogCentre(L, f) {
  const shell = (await targets(PORT)).find((x) => x.type === 'iframe' && x.url.startsWith('vscode-webview://') && x.url.includes('index.html'));
  const sc = connect(shell.webSocketDebuggerUrl); await sc.ready;
  const a = await L.c.evalJs(`(()=>{const fr=[...document.querySelectorAll('iframe.webview')].find(x=>x.getBoundingClientRect().width>0);const b=fr.getBoundingClientRect();return {x:b.x,y:b.y}})()`);
  const b = await sc.evalJs(`(()=>{const o=document.getElementById('active-frame');const ob=o.getBoundingClientRect();const cf=o.contentDocument.querySelector('iframe.a-chatframe');const cb=cf.getBoundingClientRect();return {x:ob.x+cb.x,y:ob.y+cb.y}})()`);
  sc.close();
  const c = await f.evalJs(`(()=>{const b=document.getElementById('log').getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2}})()`);
  return { x: a.x + b.x + c.x, y: a.y + b.y + c.y };
}
async function clickChatRow(nickname) {
  const ok = await poll(async () => {
    const shell = (await targets(PORT)).find((x) => x.type === 'iframe' && x.url.startsWith('vscode-webview://') && x.url.includes('index.html'));
    if (!shell) { return null; }
    const sc = connect(shell.webSocketDebuggerUrl); await sc.ready;
    const hit = await sc.evalJs(`(()=>{const d=document.getElementById('active-frame').contentDocument;const el=[...d.querySelectorAll('button,a,[role=button],li,div')].reverse().find(e=>e.children.length<8&&e.textContent.includes(${JSON.stringify(nickname)}));if(!el)return false;el.click();return true})()`).catch(() => false);
    sc.close();
    return hit;
  }, 30000, 300);
  if (!ok) { throw new Error(`no row for chat ${nickname} in the shell`); }
}
/**
 * Waits until the copy's hub answers with a window (`faustian status`), so `start` does not find
 * "not running": on a loaded runner the hub comes up well after the workbench page.
 */
async function waitHub(timeout = 120000) {
  let last = '';
  const up = await poll(async () => { try { const s = cli('status'); last = JSON.stringify(s).slice(0, 200); return s && s.running ? s : null; } catch (e) { last = String(e.message).slice(0, 300); return null; } }, timeout, 500);
  if (!up) { throw new Error(`the copy's hub did not answer in ${timeout / 1000} s (${path.join(HOME, '.faustian/remote/hub.sock')} ${fs.existsSync(path.join(HOME, '.faustian/remote/hub.sock')) ? 'is there' : 'is missing'}); last: ${last}`); }
  return up;
}
/** Starts a stand-in chat and brings its tab forward; returns the chat page's CDP connection. */
async function openChat(...startArgs) {
  await waitHub();
  const r = cli('start', '--account', 'claude-bench', '--folder', path.join(ROOT, 'ws'), ...startArgs);
  if (!r || !r.key) { throw new Error(`faustian start: ${JSON.stringify(r).slice(0, 300)}`); }
  // Not `faustian reveal`: it reveals the webview with focus, and the app activated itself.
  // Instead the chat's row in the shell is clicked through the DOM (no OS focus involved).
  // UNTESTED as of 24 Dec 2026 (no launches allowed after the focus incident).
  await clickChatRow(r.nickname);
  const f = await chatFrame(120000);
  if (!f) { throw new Error('no chat page appeared'); }
  return f;
}

// ---------- editor helpers (workbench, shell off) ----------
async function openAndFocus(L, marker) {
  await poll(() => L.c.evalJs(`(()=>{const v=document.querySelector('.editor-instance .view-lines');return v&&v.textContent.includes(${JSON.stringify(marker)})})()`));
  await sleep(QUICK ? 1500 : 4000);
  if (process.env.BENCH_SHOT) { fs.writeFileSync(process.env.BENCH_SHOT, Buffer.from((await L.c.send('Page.captureScreenshot', { format: 'png' })).result.data, 'base64')); }
  const r = await L.c.evalJs(`(()=>{const b=document.querySelector('.editor-instance .monaco-editor').getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2}})()`);
  for (const type of ['mousePressed', 'mouseReleased']) { await L.c.send('Input.dispatchMouseEvent', { type, x: r.x, y: r.y, button: 'left', clickCount: 1 }); }
  return r;
}
const key = (c, ch, extra = {}) => Promise.all(['keyDown', 'keyUp'].map((type) => c.send('Input.dispatchKeyEvent', { type, key: ch, code: 'Key' + ch.toUpperCase(), windowsVirtualKeyCode: ch.toUpperCase().charCodeAt(0), ...(type === 'keyDown' ? { text: ch } : {}), ...extra })));
/** Key → next frame in a document: keydown timestamp → after the next rAF (MessageChannel), as v2's 09 §1 runs did. */
const RECORD = (doc, win, only = '') => `(()=>{const w=${win};w.__lat=[];${doc}.addEventListener('keydown',e=>{if(${JSON.stringify(only)}&&!(e.target.matches&&e.target.matches(${JSON.stringify(only)})))return;const t=e.timeStamp;w.requestAnimationFrame(()=>{const ch=new w.MessageChannel();ch.port1.onmessage=()=>w.__lat.push(w.performance.now()-t);ch.port2.postMessage(0);});},true);return 1})()`;
/** Where the chat page's keys went while B6 types: the focused element per keydown, the composer's input events and blurs; after a blur it gives the composer its focus back. */
const COMPOSER_WATCH = `(()=>{const d=document,t0=performance.now(),log0=(d.getElementById('log')||{textContent:''}).textContent.length,i=d.getElementById('input'),cw=window.__cw={keys:{},inputs:0,blurs:0,emptied:0};let last=i.value.length;i.addEventListener('input',()=>{cw.inputs++;if(i.value.length<last)cw.emptied++;last=i.value.length});i.addEventListener('blur',(e)=>{cw.blurs++;setTimeout(()=>i.focus(),0);const at={ms:Math.round(performance.now()-t0),pageFocus:d.hasFocus(),shown:!!i.offsetParent,vis:d.visibilityState,stack:String(new Error().stack).split('\\n').slice(1,6).join(' | '),to:e.relatedTarget?(e.relatedTarget.id||e.relatedTarget.tagName.toLowerCase()):null,log:(d.getElementById('log')||{textContent:''}).textContent.length,log0};setTimeout(()=>{at.after=d.activeElement?(d.activeElement.id||d.activeElement.tagName.toLowerCase()):'none';(cw.at=cw.at||[]).push(at)},0)});d.addEventListener('keydown',()=>{const a=d.activeElement;const k=a?(a.id||a.tagName.toLowerCase()):'none';cw.keys[k]=(cw.keys[k]||0)+1},true);return 1})()`;
async function typeKeys(c, n) {
  for (let i = 0; i < n; i++) { await key(c, 'abcdefghij'[i % 10]); await sleep(40); }
  await sleep(500);
}
/** rAF frame intervals, and each frame's main-thread work (rAF callback → the task after the frame). */
const FRAMES_ON = (win) => `(()=>{const w=${win};w.__f=[];w.__w=[];w.__run=true;let last=w.performance.now();const tick=(t)=>{w.__f.push(t-last);last=t;const s=w.performance.now();const ch=new w.MessageChannel();ch.port1.onmessage=()=>w.__w.push(w.performance.now()-s);ch.port2.postMessage(0);if(w.__run)w.requestAnimationFrame(tick)};w.requestAnimationFrame(tick);return 1})()`;
const FRAMES_OFF = (win) => `(()=>{const w=${win};w.__run=false;return {f:w.__f.slice(2),w:w.__w.slice(2)}})()`;
/**
 * The hidden copy's window is never in front, so macOS paces its frames below the panel's 120 Hz
 * (about 75 Hz here). Dropped frames are counted against the pace actually seen (the median
 * interval): an interval of k paces drops k−1 frames. Frames over 16.7 ms are counted too.
 */
function frameMetrics(budget, { f, w }) {
  const pace = [...f].sort((a, b) => a - b)[Math.floor(f.length / 2)];
  const dropped = f.reduce((n, x) => n + Math.max(0, Math.round(x / pace) - 1), 0);
  const span = f.reduce((a, b) => a + b, 0) / 1000;
  return [
    metric('frame_interval_ms', '', 'ms', f),
    metric('frame_work_ms', budget, 'ms', w),
    metric('dropped_frames', budget, 'frames', [dropped]),
    metric('frames_over_16ms', '', 'frames', [f.filter((x) => x > 1000 / 60).length]),
    metric('fps', '', 'fps', [f.length / span]),
  ];
}

// ---------- scenarios ----------
const S = {};

S['start-cold'] = async () => {
  const runs = { renderer: [], workbench: [], shell: [], fromOpen: [] };
  let mem = null, L;
  for (let i = 0; i < RUNS; i++) {
    L = await launch({ shell: true });
    const wb = await poll(() => L.c.evalJs(`(()=>{const m=performance.getEntriesByName('code/didStartWorkbench')[0];return m&&performance.timeOrigin+m.startTime})()`));
    const ren = await L.c.evalJs(`performance.timeOrigin+performance.getEntriesByName('code/didStartRenderer')[0].startTime`);
    // The Faustian shell (v2's own UI, a webview) drawn with its top bar.
    const shellAt = await poll(async () => {
      for (const t of (await targets(PORT)).filter((x) => x.type === 'iframe')) {
        const c = connect(t.webSocketDebuggerUrl); await c.ready;
        const v = await c.evalJs(`(()=>{const f=document.getElementById('active-frame');const d=f&&f.contentDocument;return !!(d&&d.body&&d.body.innerText.trim().length>40)})()`).catch(() => null);
        c.close(); if (v) { return Date.now(); }
      }
      return null;
    }, 60000, 20);
    runs.renderer.push(ren - L.startMs); runs.workbench.push(wb - L.startMs); runs.shell.push(shellAt - L.startMs); runs.fromOpen.push(shellAt - L.openMs);
    log('start run', i, Math.round(ren - L.startMs), Math.round(wb - L.startMs), Math.round(shellAt - L.startMs));
    if (i === RUNS - 1) {
      await sleep(QUICK ? 3000 : 15000);
      mem = probe('tree', L.pid);
    }
    L.c.close();
  }
  await killAll();
  return result('start-cold', [
    metric('renderer_ms', '', 'ms', runs.renderer),
    metric('workbench_ms', 'B1', 'ms', runs.workbench),
    metric('agent_ui_ms', 'B1', 'ms', runs.shell),
    metric('agent_ui_from_open_ms', '', 'ms', runs.fromOpen),
    metric('idle_mem_mb', 'B13', 'MB', [mem.mem_mb]),
    metric('idle_procs', '', 'count', [mem.procs.length]),
  ], ['times from the main process start time (kernel), to the workbench mark and to the Faustian shell page drawn with text (the welcome or the last area)', 'warm disk cache; restored profile; shell on (default)', 'idle memory: phys_footprint summed over the process tree, 15 s after start, no chats']);
};

S['first-launch'] = async () => {
  const t = [];
  for (let i = 0; i < Math.min(RUNS, 3); i++) {
    const L = await launch({ shell: true, ud: path.join(ROOT, 'ud-first'), fresh: true });
    const wb = await poll(() => L.c.evalJs(`(()=>{const m=performance.getEntriesByName('code/didStartWorkbench')[0];return m&&performance.timeOrigin+m.startTime})()`));
    t.push(wb - L.startMs); L.c.close();
  }
  await killAll();
  return result('first-launch', [metric('workbench_ms', 'B3', 'ms', t)], ['empty --user-data-dir each run; to code/didStartWorkbench']);
};

S['type-200'] = async () => {
  const ms = [];
  for (const [id, budget, file, marker] of [['key_to_frame_small_ms', 'B4b', path.join(ROOT, 'ws/type.ts'), 'let x'], ['key_to_frame_100k_ms', 'B5b', path.join(ROOT, 'big100k.ts'), 'export function fn0']]) {
    const L = await launch({ shell: false, home: 'home-editor', ud: path.join(ROOT, 'ud-editor'), files: [path.join(ROOT, 'ws'), file] });
    await openAndFocus(L, marker);
    await L.c.evalJs(RECORD('document', 'window'));
    await typeKeys(L.c, QUICK ? 40 : 200);
    ms.push(metric(id, budget, 'ms', await L.c.evalJs('window.__lat')));
    L.c.close();
  }
  // B6: the chat composer (a webview).
  const L = await launch({ shell: true, chats: true, ud: path.join(ROOT, 'ud-chat') });
  const f = await openChat('--prompt', 'REPLY: hazır');
  // The opening prompt's turn first ends. Typing while it ended, the composer lost focus once to
  // the page's body, and only 9–39 of 200 keys reached it (29 Dec, runs 52444629543 and after).
  // v2's chat page says when it is over: while the chat is busy (starting, running, asking), the
  // log's last element is `.tail.working` (media/chat.js); once the turn is over it is a `.tail`
  // without it, and not the empty chat's `.tail.empty`.
  const over = await poll(() => f.evalJs(`!!${IN}.querySelector('#log .tail:not(.working):not(.empty)')`), 60000, 100);
  if (!over) { throw new Error('B6: the chat\'s opening turn did not end in 60 s'); }
  // The chat page is a target of its own: it gets focus emulation as the workbench page does, so
  // in the never-shown window it counts as focused too.
  const fe = await f.send('Emulation.setFocusEmulationEnabled', { enabled: true });
  await f.evalJs(`${IN}.getElementById('input').focus();1`);
  // B6 counts only the keys the composer itself got; where the others went is told apart.
  await f.evalJs(RECORD(IN, INW, '#input'));
  await f.evalJs(COMPOSER_WATCH);
  // Now and then (2 of 3 Intel runs, 29 Dec) the composer still lost focus once, about a second
  // after the turn was over, with nothing in chat.js blurring it. A user clicks back into it; so
  // does the page here (COMPOSER_WATCH), and keys go on in tens until the composer holds all of
  // them, at most twice as many keys as wanted. A key that went elsewhere is no B6 sample.
  const keys = QUICK ? 40 : 200;
  let sent = 0;
  for (;;) {
    const n = await f.evalJs(`${IN}.getElementById('input').value.length`);
    if (n >= keys || sent >= 2 * keys) { break; }
    for (let k = Math.min(10, keys - n); k > 0; k--) { await key(L.c, 'abcdefghij'[sent % 10]); sent++; await sleep(40); }
  }
  await sleep(500);
  const typed = await f.evalJs(`${IN}.getElementById('input').value.length`);
  const watch = await f.evalJs(`JSON.stringify(${INW}.__cw)`);
  ms.push(metric('key_to_frame_composer_ms', 'B6', 'ms', await f.evalJs(`${INW}.__lat`)));
  f.close(); L.c.close(); await killAll();
  const r = result('type-200', ms, ['keydown event timestamp → after the next requestAnimationFrame (frame produced, not presented); 40 ms between keys',
    `composer: ${typed} of ${keys} characters in it at the end, ${sent} keys sent (focus given back after each blur); keys by where focus was, input events, blurs, times it was emptied: ${watch}; focus emulation on the chat page: ${fe.error ? fe.error.message : 'on'}`]);
  // A key the composer did not get is no B6 sample: the run fails rather than measure fewer keys.
  if (typed !== keys) { throw new Error(`B6: the composer got ${typed} of ${keys} characters (${watch}); this run's B6 is not a measurement`); }
  return r;
};

S['scroll-100k'] = async () => {
  const L = await launch({ shell: false, home: 'home-editor', ud: path.join(ROOT, 'ud-editor'), files: [path.join(ROOT, 'ws'), path.join(ROOT, 'big100k.ts')] });
  const at = await openAndFocus(L, 'export function fn0');
  await L.c.evalJs(FRAMES_ON('window'));
  for (let i = 0; i < 600; i++) { L.c.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: at.x, y: at.y, deltaX: 0, deltaY: 300 }); await sleep(8); }
  await sleep(300);
  const fr = await L.c.evalJs(FRAMES_OFF('window'));
  const top = await L.c.evalJs(`Math.min(...[...document.querySelectorAll('.editor-instance .line-numbers')].map(x=>+x.textContent).filter(Boolean))`);
  L.c.close(); await killAll();
  return result('scroll-100k', frameMetrics('B7', fr), [`600 wheel events of 300 px, 8 ms apart; reached line ${top}`, 'frame_work_ms: rAF callback → the next task after the frame (main-thread work of the frame, against B7\'s CPU-frame gate); dropped frames against the pace actually seen, see bench/README.md']);
};

S['scroll-chat-5000'] = async () => {
  const L = await launch({ shell: true, chats: true, ud: path.join(ROOT, 'ud-chat'), env: { STUB_AGENT_RESUME: 'load' } });
  await sleep(3000);
  const t0 = Date.now();
  const f = await openChat('--continue', 'stub-long-5000');
  const items = await poll(() => f.evalJs(`(()=>{const n=document.getElementById('log').querySelectorAll('*').length;return n>1000&&n})()`), 120000, 200);
  const openMs = Date.now() - t0;
  await sleep(3000);
  const { x, y } = await chatLogCentre(L, f);
  // Start at the top, then scroll down through the whole chat.
  await f.evalJs(`${IN}.getElementById('log').scrollTop=0;1`); await sleep(500);
  await f.evalJs(FRAMES_ON(INW));
  for (let i = 0; i < 600; i++) { L.c.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x, y, deltaX: 0, deltaY: 300 }); await sleep(8); }
  await sleep(300);
  const fr = await f.evalJs(FRAMES_OFF(INW));
  const moved = await f.evalJs(`${IN}.getElementById('log').scrollTop`);
  f.close(); L.c.close(); await killAll();
  return result('scroll-chat-5000', [...frameMetrics('B8', fr), metric('chat_open_ms', '', 'ms', [openMs]), metric('log_elements', '', 'count', [items])],
    [`stub chat stub-long-5000 (session/load plays 5000 items); scrolled ${moved} px; rAF intervals inside the chat page`]);
};

async function openOnce(shot) {
  if (!fs.existsSync(BIG_LOG)) { throw new Error(`no ${BIG_LOG}: run faustian-bench --bench open-1gb --data-dir /tmp/s12/data first`); }
  // A fresh profile: a restored session would reopen the log from the run before.
  const L = await launch({ shell: false, home: 'home-editor', ud: path.join(ROOT, 'ud-open'), fresh: true });
  await sleep(QUICK ? 3000 : 8000);
  const before = probe('tree', L.pid).mem_mb;
  const t0 = Date.now();
  // Not `cli.js --reuse-window`: a CLI open makes VS Code focus (and macOS activate) the window.
  // Quick Open (Cmd+P) typed through CDP stays inside the renderer. UNTESTED as of 24 Dec 2026.
  await L.c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'p', code: 'KeyP', windowsVirtualKeyCode: 80, modifiers: 4 });
  await L.c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'p', code: 'KeyP', windowsVirtualKeyCode: 80, modifiers: 4 });
  await poll(() => L.c.evalJs(`!!document.querySelector('.quick-input-widget:not([style*="display: none"]) input')`), 10000);
  await L.c.send('Input.insertText', { text: BIG_LOG });
  await sleep(500);
  await L.c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
  await L.c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
  const ok = await poll(() => L.c.evalJs(`(()=>{const v=document.querySelector('.editor-instance .view-lines');return v&&v.textContent.includes('id=00000000')})()`), 600000, 20);
  const first = Date.now() - t0;
  await sleep(3000);
  const after = probe('tree', L.pid).mem_mb;
  const r = await L.c.evalJs(`(()=>{const b=document.querySelector('.editor-instance .monaco-editor').getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2}})()`);
  for (const type of ['mousePressed', 'mouseReleased']) { await L.c.send('Input.dispatchMouseEvent', { type, x: r.x, y: r.y, button: 'left', clickCount: 1 }); }
  // B10a: Cmd+Down (macOS "go to end of file") → the file's last line number drawn.
  const lastLine = Number(execFileSync('/usr/bin/wc', ['-l', BIG_LOG]).toString().trim().split(/\s+/)[0]);
  const t1 = Date.now();
  await L.c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40, modifiers: 4 });
  await L.c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40, modifiers: 4 });
  const jumped = await poll(() => L.c.evalJs(`[...document.querySelectorAll('.editor-instance .line-numbers')].some(x=>+x.textContent>=${lastLine})`), 120000, 5);
  const jump = Date.now() - t1;
  // B10b: Cmd+F, type the marker, until the find widget counts a match.
  await L.c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'f', code: 'KeyF', windowsVirtualKeyCode: 70, modifiers: 4 });
  await L.c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'f', code: 'KeyF', windowsVirtualKeyCode: 70, modifiers: 4 });
  await poll(() => L.c.evalJs(`!!document.querySelector('.find-widget.visible textarea, .find-widget.visible input')`), 10000);
  // The find box starts with the word at the cursor: select it, so the marker replaces it.
  await L.c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'a', code: 'KeyA', windowsVirtualKeyCode: 65, modifiers: 4 });
  await L.c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'a', code: 'KeyA', windowsVirtualKeyCode: 65, modifiers: 4 });
  await sleep(300);
  const t2 = Date.now();
  await L.c.send('Input.insertText', { text: NEEDLE });
  const found = await poll(() => L.c.evalJs(`(()=>{const m=document.querySelector('.find-widget.visible .matchesCount');return m&&/^\\s*1 of 1\\s*$/.test(m.textContent)&&m.textContent})()`), 120000, 5);
  const search = Date.now() - t2;
  const peak = probe('tree', L.pid).mem_mb;
  if (shot) { fs.mkdirSync(OUT, { recursive: true }); }
  if (shot) fs.writeFileSync(path.join(OUT, 'v2-open-1gb.png'), Buffer.from((await L.c.send('Page.captureScreenshot', { format: 'png' })).result.data, 'base64'));
  L.c.close(); await killAll();
  return { first: ok ? first : NaN, jump: jumped ? jump : NaN, search: found ? search : NaN, added: after - before, addedSearch: peak - before, found };
}
S['open-1gb'] = async () => {
  const runs = [];
  for (let i = 0; i < Math.max(1, Math.min(RUNS, 3)); i++) { runs.push(await openOnce(i === 0)); log('open-1gb run', i, JSON.stringify(runs[i])); }
  const col = (k) => runs.map((r) => r[k]);
  return result('open-1gb', [
    metric('first_screen_ms', 'B9', 'ms', col('first')),
    metric('jump_last_ms', 'B10', 'ms', col('jump')),
    metric('search_ms', 'B10', 'ms', col('search')),
    metric('mem_added_mb', 'B11', 'MB', col('added')),
    metric('mem_added_after_search_mb', '', 'MB', col('addedSearch')),
  ], [`${fs.statSync(BIG_LOG).size} bytes (the same file the v3 harness generates); warm page cache`, `find widget said: ${runs.map((r) => r.found).join(' / ')}`, 'workbench.editorLargeFileConfirmation raised so VS Code does not ask first']);
};

/**
 * Five stand-in chats, steady after 30 s: memory (chats-5) and idle CPU with the window hidden
 * (idle-cpu). For idle-cpu the copy runs as a background window normally does: without
 * UNTHROTTLED, so macOS and Chromium may slow its hidden renderer and timers.
 */
async function fiveChats(throttled = false) {
  const L = await launch({ shell: true, chats: true, ud: path.join(ROOT, 'ud-chat'), env: { STUB_AGENT_MCP: '1' }, throttled });
  await waitHub();
  for (let i = 0; i < 5; i++) {
    cli('start', '--account', 'claude-bench', '--folder', path.join(ROOT, 'ws'), '--prompt', `chat ${i}\nREPLY: Merhaba, buradayım.\nREPLY: ${'Uzun bir cevap satırı. '.repeat(40)}`);
  }
  await sleep(QUICK ? 5000 : 30000);
  return L;
}
let five = null;
S['chats-5'] = async () => {
  five = await fiveChats();
  const stubs = stubPids();
  const all = probe('tree', five.pid);
  const editor = probe('tree', five.pid, '--exclude', stubs.join(',') || '0');
  const chats = cli('chats');
  return result('chats-5', [
    metric('editor_mem_mb', 'B14', 'MB', [editor.mem_mb]),
    metric('tree_mem_mb', 'B15', 'MB', [all.mem_mb]),
    metric('agents_mem_mb', '', 'MB', [all.mem_mb - editor.mem_mb]),
    metric('procs', '', 'count', [all.procs.length]),
    metric('chats_open', '', 'count', [(chats.chats || []).length]),
  ], ['5 chats on the stand-in agent with STUB_AGENT_MCP=1 (each starts its MCP servers, as Claude Code does); 30 s after the last start', 'editor-owned = the whole tree minus the stub agent processes; B15 here counts stub agents (Node), not real claude CLI + adapter (~5 × 0.36 GB more)']);
};
S['idle-cpu'] = async () => {
  // Its own launch, not chats-5's: chats-5 runs unthrottled.
  if (five) { five.c.close(); await killAll(); five = null; }
  five = await fiveChats(true);
  const stubs = stubPids();
  const secs = QUICK ? 3 : 20;
  const editor = probe('idle', five.pid, secs, '--exclude', stubs.join(',') || '0');
  five.c.close(); await killAll(); five = null;
  return result('idle-cpu', [
    metric('cpu_pct', 'B16', '% of one core', [editor.cpu_pct]),
    metric('wakeups_per_s', 'B16', '1/s', [editor.wakeups_per_s]),
    metric('tree_cpu_pct', '', '% of one core', [editor.all_cpu_pct]),
    metric('tree_wakeups_per_s', '', '1/s', [editor.all_wakeups_per_s]),
  ], ['5 idle stand-in chats; window hidden (LSUIElement copy, never shown); editor-owned processes; macOS package-idle + interrupt wakeups',
    `launched without ${UNTHROTTLED.join(' ')} (a background window as it normally runs)`]);
};

const ORDER = ['start-cold', 'first-launch', 'type-200', 'scroll-100k', 'scroll-chat-5000', 'open-1gb', 'chats-5', 'idle-cpu'];
const want = args[0] === 'all' ? ORDER : [args[0]];
if (!want[0] || !want.every((w) => S[w])) { console.error(`usage: node bench.mjs <${ORDER.join('|')}|all> [--out DIR] [--runs N] [--quick]`); process.exit(2); }
let failed = false;
for (const w of want) {
  fs.mkdirSync(ROOT, { recursive: true });
  fs.writeFileSync(SCENARIO_FILE, w);
  try { await S[w](); } catch (e) { failed = true; log(w, 'FAILED', e.stack || e); await killAll(); }
  checkAbort();
}
teardown();
process.exit(failed ? 1 : 0);
