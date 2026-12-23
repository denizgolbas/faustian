// A quick tunnel whose address reaches nothing (remote/methods/cloudflare.js): Cloudflare gave a
// name but never published it, or refused to make the tunnel (429). The address is not given out;
// the panel is told why, and the next tunnel is tried later, not at once. A stand-in cloudflared
// is used: a script that says what the real one says, as a file tells it to.
// Run: node test/tunnel-publish.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const until = async (test, ms = 8000) => { const end = Date.now() + ms; while (Date.now() < end) { if (test()) { return true; } await sleep(40); } return false; };

if (process.platform === 'win32') {
  // The stand-in is a script with a #! line, which Windows does not run.
  console.log('PASS skipped on Windows');
  process.exit(0);
}

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-tunnel-publish-'));
const mode = path.join(dir, 'mode');
const starts = path.join(dir, 'starts');
fs.writeFileSync(path.join(dir, 'cloudflared'), `#!${process.execPath}
const fs = require('fs');
const n = (() => { try { return fs.readFileSync(${JSON.stringify(starts)}, 'utf8').length; } catch { return 0; } })() + 1;
fs.appendFileSync(${JSON.stringify(starts)}, 'x');
if (fs.readFileSync(${JSON.stringify(mode)}, 'utf8').trim() === 'refuse') {
  console.error('INF Requesting new quick Tunnel on trycloudflare.com...');
  console.error('quick tunnel provisioning failed with status 429: [10000] Tunnelstore request failed');
  process.exit(1);
}
console.error('INF Starting metrics server on 127.0.0.1:1/metrics');
console.error('INF |  https://tunnel-number-' + n + '.trycloudflare.com  |');
process.on('SIGTERM', () => process.exit(0));
setInterval(() => {}, 1000);
`, { mode: 0o755 });
process.env.PATH = `${dir}:${process.env.PATH}`;
const cf = require('../remote/methods/cloudflare');
const count = () => { try { return fs.readFileSync(starts, 'utf8').length; } catch { return 0; } };

(async () => {
  // ---- the wait itself
  let asked = 0;
  check('a name that gets an address: yes', (await cf.whenResolvable('https://a.trycloudflare.com', () => true, { within: 2000, every: 20, lookup: async () => ++asked >= 3 })) === 'yes' && asked === 3, `asked ${asked}`);
  check('a name that never gets one: no', (await cf.whenResolvable('https://a.trycloudflare.com', () => true, { within: 200, every: 20, lookup: async () => false })) === 'no');
  check('a name that could not be asked about: unknown', (await cf.whenResolvable('https://a.trycloudflare.com', () => true, { within: 5000, blindFor: 200, every: 20, lookup: async () => null })) === 'unknown');
  let told = 0;
  let n = 0;
  check('a slow name: said once that it is waited for, then yes', (await cf.whenResolvable('https://a.trycloudflare.com', () => true, { within: 5000, sayAfter: 100, every: 20, lookup: async () => ++n > 15, waiting: () => { told++; } })) === 'yes' && told === 1, `told ${told}`);
  let alive = true;
  setTimeout(() => { alive = false; }, 60);
  check('a tunnel that ended meanwhile: nothing', (await cf.whenResolvable('https://a.trycloudflare.com', () => alive, { within: 2000, every: 20, lookup: async () => false })) === null);

  // ---- a tunnel Cloudflare never publishes, then one it does
  fs.writeFileSync(mode, 'run');
  const updates = [];
  const logs = [];
  const lookups = [];
  const lookup = async (host) => { lookups.push(host); return host === 'tunnel-number-2.trycloudflare.com'; };
  const handle = cf.tunnel('quick', { port: 1, update: (u) => updates.push(u), log: (m) => logs.push(m), allowInstall: false, checkEvery: 60000, resolve: { within: 300, every: 30, lookup }, retryPause: 150, slowPause: 60000, slowMax: 60000 });
  check('the tunnel whose name never resolves is ended', await until(() => logs.includes('tunnel address was not published; starting a new one')), JSON.stringify(logs));
  check('its address was never given out', !updates.some((u) => u.state === 'ready'), JSON.stringify(updates));
  check('the panel is told why', await until(() => updates.some((u) => u.state === 'starting' && u.error === cf.NOT_PUBLISHED)), JSON.stringify(updates));
  const endedAt = Date.now();
  check('a new tunnel is started', await until(() => count() === 2), `starts ${count()}`);
  check('...after a short pause, not at once and not the refusal\'s long one', Date.now() - endedAt >= 100, `${Date.now() - endedAt} ms`);
  check('the one that resolves is given out', await until(() => updates.some((u) => u.state === 'ready' && u.url === 'https://tunnel-number-2.trycloudflare.com')), JSON.stringify(updates));
  await sleep(700);
  check('and left running', count() === 2, `starts ${count()}`);
  handle.stop();

  // ---- a tunnel Cloudflare publishes late: waited for, not ended
  fs.writeFileSync(starts, '');
  const updates3 = [];
  const from = Date.now();
  const handle3 = cf.tunnel('quick', { port: 1, update: (u) => updates3.push(u), log: () => {}, allowInstall: false, checkEvery: 60000, resolve: { within: 5000, sayAfter: 150, every: 30, lookup: async () => Date.now() - from > 700 }, slowPause: 400, slowMax: 800 });
  check('while the name is late the panel says it is waited for', await until(() => updates3.some((u) => u.state === 'starting' && u.error === cf.NOT_YET)), JSON.stringify(updates3));
  check('...and the address is not given out yet', !updates3.some((u) => u.state === 'ready'));
  check('once it resolves it is given out, from the same tunnel', await until(() => updates3.some((u) => u.state === 'ready' && u.url === 'https://tunnel-number-1.trycloudflare.com')) && count() === 1, `starts ${count()} ${JSON.stringify(updates3.slice(-2))}`);
  handle3.stop();

  // ---- Cloudflare refuses to make the tunnel (429)
  fs.writeFileSync(starts, '');
  fs.writeFileSync(mode, 'refuse');
  const updates2 = [];
  const logs2 = [];
  const handle2 = cf.tunnel('quick', { port: 1, update: (u) => updates2.push(u), log: (m) => logs2.push(m), allowInstall: false, checkEvery: 60000, resolve: { within: 300, every: 30, lookup: async () => true }, slowPause: 500, slowMax: 2000 });
  check('a refusal is told to the panel in its own words', await until(() => updates2.some((u) => u.state === 'starting' && u.error === cf.REFUSED)), JSON.stringify(updates2));
  check('and logged', logs2.includes('cloudflare refused a quick tunnel (429)'), JSON.stringify(logs2));
  await sleep(300);
  check('a refusal waits longer than an unpublished address: one start in the first 300 ms', count() === 1, `starts ${count()}`);
  check('then it is tried again', await until(() => count() === 2, 3000), `starts ${count()}`);
  await sleep(700);
  check('and the wait grows: no third start 700 ms later', count() === 2, `starts ${count()}`);
  fs.writeFileSync(mode, 'run');
  check('once Cloudflare allows it, the tunnel is given out', await until(() => updates2.some((u) => u.state === 'ready'), 6000), JSON.stringify(updates2.slice(-3)));
  handle2.stop();
  const at = count();
  await sleep(1200);
  check('nothing starts after stop', count() === at, `starts ${count()}`);

  fs.rmSync(dir, { recursive: true, force: true });
  console.log(`\ntunnel publish: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error('FAIL', err); process.exit(1); });
