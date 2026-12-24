// What `welcome.built` a hub sends a window (hello role 'window', as devices-hub.test.js does),
// next to the two mtimes it could be (RAPOR §5 item 2).
//   node oracle/built.js [--hub=<faustiand>] [--v2=<ext dir>]
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const opt = Object.fromEntries(process.argv.slice(2).map((a) => { const b = a.replace(/^--/, ''); const at = b.indexOf('='); return at < 0 ? [b, 'true'] : [b.slice(0, at), b.slice(at + 1)]; }));
const ext = path.resolve(opt.v2 || path.join(os.homedir(), 'Projects/faustian/extension'));
const exe = opt.hub ? path.resolve(opt.hub) : process.execPath;
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'nbhdjh-built-'));
const SOCK = path.join(HOME, '.faustian/remote/hub.sock');
const hub = spawn(exe, [path.join(ext, 'remote/hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '3000' }, stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  let welcome = null;
  for (let i = 0; i < 200 && !welcome; i++) {
    welcome = await new Promise((resolve) => {
      const s = net.connect(SOCK); let buf = '';
      s.on('error', () => resolve(null));
      s.on('connect', () => s.write(JSON.stringify({ t: 'hello', role: 'window', label: 'Test' }) + '\n'));
      s.on('data', (d) => { buf += d; const at = buf.indexOf('\n'); if (at >= 0) { const m = JSON.parse(buf.slice(0, at)); if (m.t === 'welcome') { s.destroy(); resolve(m); } } });
    });
    if (!welcome) { await sleep(50); }
  }
  const hubJs = fs.statSync(path.join(ext, 'remote/hub.js')).mtimeMs;
  const exeM = fs.statSync(exe).mtimeMs;
  console.log(JSON.stringify({ hub: opt.hub ? 'sea' : 'node', welcomeBuilt: welcome && welcome.built, v2HubJsMtime: hubJs, hubExecutableMtime: exeM, equalsV2HubJs: !!welcome && welcome.built === hubJs, equalsExecutable: !!welcome && welcome.built === exeM }));
  hub.kill();
  await sleep(500);
  fs.rmSync(HOME, { recursive: true, force: true });
})();
