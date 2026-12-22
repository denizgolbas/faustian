// The tunnel's watch (remote/methods/cloudflare.js): a cloudflared that keeps running but has lost
// Cloudflare is ended and started again; one that holds a connection, or whose metrics server does
// not answer, is left alone. A stand-in cloudflared is used: a script that says what the real one
// says and answers /ready with the connections a file names.
// Run: node test/tunnel-watch.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

let failed = 0;
const check = (name, ok, extra) => { if (!ok) { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const until = async (test, ms = 8000) => { const end = Date.now() + ms; while (Date.now() < end) { if (test()) { return true; } await sleep(50); } return false; };

if (process.platform === 'win32') {
  // The stand-in is a script with a #! line, which Windows does not run.
  console.log('PASS skipped on Windows');
  process.exit(0);
}

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-tunnel-'));
const state = path.join(dir, 'connections');
const starts = path.join(dir, 'starts');
fs.writeFileSync(path.join(dir, 'cloudflared'), `#!${process.execPath}
const fs = require('fs');
const http = require('http');
fs.appendFileSync(${JSON.stringify(starts)}, 'x');
const server = http.createServer((req, res) => {
  const text = fs.readFileSync(${JSON.stringify(state)}, 'utf8').trim();
  if (text === 'silent') { req.socket.destroy(); return; }
  const n = Number(text);
  res.writeHead(n ? 200 : 503, { 'Content-Type': 'application/json' });
  res.end(JSON.stringify({ status: n ? 200 : 503, readyConnections: n }));
});
server.listen(0, '127.0.0.1', () => {
  console.error('INF Starting metrics server on 127.0.0.1:' + server.address().port + '/metrics');
  console.error('INF Registered tunnel connection connIndex=0');
});
process.on('SIGTERM', () => process.exit(0));
`, { mode: 0o755 });
process.env.PATH = `${dir}:${process.env.PATH}`;
const { tunnel } = require('../remote/methods/cloudflare');
const count = () => { try { return fs.readFileSync(starts, 'utf8').length; } catch { return 0; } };

(async () => {
  const updates = [];
  const logs = [];
  fs.writeFileSync(state, '1');
  const handle = tunnel('named', { port: 1, token: 't', hostname: 'pc.example.com', update: (u) => updates.push(u), log: (m) => logs.push(m), allowInstall: false, checkEvery: 100, deadAfter: 3 });
  check('the tunnel becomes ready', await until(() => updates.some((u) => u.state === 'ready' && u.url === 'https://pc.example.com')));

  await sleep(800);
  check('a connected tunnel is left running', count() === 1, `starts ${count()}`);

  fs.writeFileSync(state, 'silent');
  await sleep(800);
  check('no answer from the metrics server does not end it', count() === 1, `starts ${count()}`);

  fs.writeFileSync(state, '0');
  await sleep(150);
  fs.writeFileSync(state, '1');
  await sleep(600);
  check('a short loss does not end it', count() === 1, `starts ${count()}`);

  const before = updates.length;
  fs.writeFileSync(state, '0');
  check('a tunnel without connections is ended', await until(() => logs.includes('tunnel lost its connection; restarting')));
  fs.writeFileSync(state, '1');
  check('and started again', await until(() => count() === 2, 10000), `starts ${count()}`);
  check('ready again after the restart', await until(() => updates.slice(before).some((u) => u.state === 'ready')));

  handle.stop();
  const at = count();
  await sleep(2500);
  check('nothing starts after stop', count() === at, `starts ${count()}`);
  check('the last state is off', updates[updates.length - 1].state === 'off');

  fs.rmSync(dir, { recursive: true, force: true });
  console.log(failed ? `${failed} failed` : 'all passed');
  process.exit(failed ? 1 : 0);
})();
