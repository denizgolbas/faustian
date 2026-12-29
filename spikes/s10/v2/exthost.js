// The v2 chain for one simulator stream, measured: hub process → extension host → webview <img>.
//
//   hub.js (child process)          JSON lines with base64 JPEGs, like the hub's devFrame messages
//   this process (the "exthost")    JSON.parse, builds the data: URL and posts { type: 'frame', src }
//                                   to the page, like extension/preview.js onFrame()
//   headless Chrome, page.html      img.src = data URL, onload → frameShown → ack back to the hub,
//                                   like media/previewview.js
//
// Chrome is the engine Electron (and so v2) embeds; here it runs headless over
// --remote-debugging-pipe, so no window ever appears. The page gets the message through CDP
// (Runtime.callFunctionOn with a JSON argument), standing in for VS Code's webview postMessage.
//
// usage: node exthost.js <frames dir> [--fps 15] [--secs 30] [--warmup 3] [--w 400] [--h 870]
// prints one JSON line: CPU of every process in the chain over the measured window.
'use strict';
const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const dir = process.argv[2];
const opt = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? Number(process.argv[i + 1]) : d; };
const FPS = opt('--fps', 15); const SECS = opt('--secs', 30); const WARMUP = opt('--warmup', 3);
const W = opt('--w', 400); const H = opt('--h', 870);
const CHROME = process.env.FAUSTIAN_CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';

// ---------- CDP over the pipe (fd 3 in, fd 4 out, NUL-framed JSON) ----------
const profile = fs.mkdtempSync(path.join(os.tmpdir(), 's10-v2-'));
const chrome = spawn(CHROME, [
  '--headless', '--remote-debugging-pipe', '--no-first-run', '--no-default-browser-check',
  '--use-mock-keychain', '--password-store=basic', '--disable-extensions', '--mute-audio',
  '--hide-scrollbars', `--window-size=${W},${H}`, '--force-device-scale-factor=2',
  `--user-data-dir=${profile}`, 'about:blank',
], { stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] });
const toChrome = chrome.stdio[3]; const fromChrome = chrome.stdio[4];
let nextId = 1; const pending = new Map(); const listeners = [];
let inBuf = Buffer.alloc(0);
fromChrome.on('data', (d) => {
  inBuf = Buffer.concat([inBuf, d]);
  let i;
  while ((i = inBuf.indexOf(0)) >= 0) {
    const msg = JSON.parse(inBuf.subarray(0, i).toString()); inBuf = inBuf.subarray(i + 1);
    if (msg.id && pending.has(msg.id)) {
      const p = pending.get(msg.id); pending.delete(msg.id);
      if (msg.error) { p.reject(new Error(`${p.method}: ${msg.error.message}`)); } else { p.resolve(msg.result); }
    } else if (msg.method) { for (const l of listeners) { l(msg); } }
  }
});
function send(method, params = {}, sessionId) {
  const id = nextId++;
  const m = { id, method, params }; if (sessionId) { m.sessionId = sessionId; }
  toChrome.write(JSON.stringify(m) + '\0');
  return new Promise((resolve, reject) => pending.set(id, { resolve, reject, method }));
}
const once = (method) => new Promise((r) => { const l = (m) => { if (m.method === method) { listeners.splice(listeners.indexOf(l), 1); r(m); } }; listeners.push(l); });

// ---------- CPU of the whole process tree, by role ----------
function snapshot() {
  const out = execFileSync('ps', ['-A', '-o', 'pid=,ppid=,time=,command='], { encoding: 'utf8', maxBuffer: 1 << 26 });
  const rows = out.split('\n').filter(Boolean).map((l) => {
    const m = l.trim().match(/^(\d+)\s+(\d+)\s+(\S+)\s+(.*)$/);
    if (!m) { return null; }
    const parts = m[3].split(':').map(Number); // [h:]m:s.ss
    const secs = parts.reduce((a, x) => a * 60 + x, 0);
    return { pid: +m[1], ppid: +m[2], secs, cmd: m[4] };
  }).filter(Boolean);
  const tree = new Set([process.pid]);
  for (let grew = true; grew;) { grew = false; for (const r of rows) { if (!tree.has(r.pid) && tree.has(r.ppid)) { tree.add(r.pid); grew = true; } } }
  const by = new Map();
  for (const r of rows) {
    if (!tree.has(r.pid)) { continue; }
    by.set(r.pid, { secs: r.secs, role: role(r) });
  }
  return by;
}
function role(r) {
  if (r.pid === process.pid) { return 'exthost (node)'; }
  if (r.cmd.includes('hub.js')) { return 'hub (node)'; }
  const t = (r.cmd.match(/--type=([a-z-]+)/) || [])[1];
  if (!t) { return 'chrome browser'; }
  if (t === 'gpu-process') { return 'chrome gpu'; }
  if (t === 'renderer') { return 'chrome renderer'; }
  return `chrome ${t}`;
}
function diff(a, b) {
  const roles = {};
  for (const [pid, x] of b) {
    const before = a.get(pid); const d = x.secs - (before ? before.secs : 0);
    roles[x.role] = Math.round(((roles[x.role] || 0) + d) * 100) / 100;
  }
  return roles;
}

// ---------- the run ----------
(async () => {
  await send('Browser.getVersion');
  const gpu = await send('SystemInfo.getInfo').catch(() => null);
  const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
  const s = (m, p) => send(m, p, sessionId);
  await s('Page.enable'); await s('Runtime.enable');
  await s('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 2, mobile: false });
  await s('Runtime.addBinding', { name: 'frameShown' });
  const loaded = once('Page.loadEventFired');
  await s('Page.navigate', { url: 'file://' + path.join(__dirname, 'page.html') });
  await loaded;
  const win = (await s('Runtime.evaluate', { expression: 'window' })).result.objectId;

  const hub = spawn(process.execPath, [path.join(__dirname, 'hub.js'), dir, String(FPS)], { stdio: ['pipe', 'pipe', 'inherit'] });
  let shown = 0; let posted = 0;
  listeners.push((m) => { if (m.method === 'Runtime.bindingCalled' && m.params.name === 'frameShown') { shown++; hub.stdin.write('ack\n'); } });
  let buf = '';
  hub.stdout.on('data', (d) => {
    buf += d;
    let i;
    while ((i = buf.indexOf('\n')) >= 0) {
      const line = buf.slice(0, i); buf = buf.slice(i + 1);
      const m = JSON.parse(line);
      if (m.t !== 'devFrame') { continue; }
      posted++;
      const msg = { type: 'frame', device: m.device, src: `data:image/${m.jpeg.startsWith('iVBOR') ? 'png' : 'jpeg'};base64,${m.jpeg}` };
      s('Runtime.callFunctionOn', { objectId: win, functionDeclaration: 'function (m) { this.postMessage(m, "*"); }', arguments: [{ value: msg }] }).catch(() => {});
    }
  });

  await new Promise((r) => setTimeout(r, WARMUP * 1000));
  const a = snapshot(); const t0 = process.hrtime.bigint(); const shown0 = shown;
  await new Promise((r) => setTimeout(r, SECS * 1000));
  const b = snapshot(); const wall = Number(process.hrtime.bigint() - t0) / 1e9; const frames = shown - shown0;
  const roles = diff(a, b);
  const total = Object.values(roles).reduce((x, y) => x + y, 0);
  const draw = Object.entries(roles).filter(([k]) => k.startsWith('chrome')).reduce((x, [, y]) => x + y, 0);
  const pct = (x) => Math.round(x / wall * 1000) / 10;
  console.log(JSON.stringify({
    side: 'v2-chain', chrome: (await send('Browser.getVersion')).product,
    gpu_compositing: gpu ? (gpu.gpu.featureStatus || {}).gpu_compositing : null,
    fps_target: FPS, window_pt: [W, H], scale: 2, wall_s: Math.round(wall * 100) / 100,
    frames_shown: frames, fps_achieved: Math.round(frames / wall * 10) / 10, posted,
    cpu_s_by_role: roles, cpu_s: Math.round(total * 100) / 100,
    cpu_pct_of_core: pct(total), cpu_pct_drawing_side_chrome: pct(draw),
  }));
  const shotAt = process.argv.indexOf('--shot');
  if (shotAt > 0) { fs.writeFileSync(process.argv[shotAt + 1], Buffer.from((await s('Page.captureScreenshot', { format: 'png' })).data, 'base64')); }
  hub.stdin.end(); hub.kill();
  await send('Browser.close').catch(() => {});
  setTimeout(() => { chrome.kill(); fs.rmSync(profile, { recursive: true, force: true }); process.exit(0); }, 1000);
})().catch((e) => { console.error(e); chrome.kill(); process.exit(1); });
