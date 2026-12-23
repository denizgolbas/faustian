// Same Wi-Fi when its port is taken (remote/methods/lan.js): another Faustian with its own home, or
// another app, already listens on the port. The phone page moves to the next free port on every
// address together, says so once, and reports the new addresses; it does not fail again every
// half minute. When every port it may try is taken, it says which.
// Run: node test/lan-port.test.js
const http = require('http');
const lan = require('../remote/methods/lan');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Listens on `port` at every LAN address, as another program would; gives the servers. */
async function occupy(port) {
  const out = [];
  for (const address of lan.lanAddresses()) {
    const s = http.createServer((q, r) => r.end('other'));
    await new Promise((resolve, reject) => { s.once('error', reject); s.listen(port, address, resolve); });
    out.push(s);
  }
  return out;
}

async function main() {
  const addresses = lan.lanAddresses();
  if (!addresses.length) { console.log('PASS no local network here: nothing to test'); return; }
  // Kept below 47001, which Windows keeps for WinRM.
  const PORT = 46000 + (process.pid % 450) * 2;

  // The port is taken on every address: the next one is used.
  const others = await occupy(PORT);
  const updates = [];
  const logs = [];
  const served = lan.serve({ port: PORT, handle: (q, r) => r.end('faustian'), upgrade: () => {}, update: (u) => updates.push(u), log: (what, data) => logs.push([what, data]) });
  for (let i = 0; i < 50 && !(updates.length && updates[updates.length - 1].state === 'ready'); i++) { await sleep(50); }
  const last = updates[updates.length - 1] || {};
  check('Same Wi-Fi is up on the next port', last.state === 'ready' && served.port() === PORT + 1, JSON.stringify(updates));
  check('...every address it gives has that port', (last.urls || []).length > 0 && last.urls.every((u) => u.endsWith(`:${PORT + 1}`)), JSON.stringify(last.urls));
  check('...with no error left over', !last.error, last.error);
  check('...and no address of the taken port was ever given as ready', !updates.some((u) => u.state === 'ready' && (u.urls || []).some((x) => x.endsWith(`:${PORT}`))), JSON.stringify(updates));
  const body = await new Promise((resolve) => http.get(`http://${addresses[0]}:${PORT + 1}/`, (r) => { let b = ''; r.on('data', (d) => { b += d; }); r.on('end', () => resolve(b)); }).on('error', () => resolve('')));
  check('...where the page answers', body === 'faustian', body);
  check('the log says the port moved', logs.some(([w, d]) => w === 'lan port in use, trying the next' && d.from === PORT && d.to === PORT + 1), JSON.stringify(logs));
  served.stop();
  check('stopping says off', updates[updates.length - 1].state === 'off');
  for (const s of others) { s.close(); }

  // Every port it may try is taken: it says so, once, and serves nothing.
  const BASE = PORT + 40;
  const taken = [];
  for (let p = BASE; p < BASE + 10; p++) { taken.push(...await occupy(p)); }
  const u2 = [];
  const l2 = [];
  const all = lan.serve({ port: BASE, handle: () => {}, upgrade: () => {}, update: (u) => u2.push(u), log: (what, data) => l2.push([what, data]) });
  for (let i = 0; i < 60 && !(u2.length && u2[u2.length - 1].state === 'failed'); i++) { await sleep(50); }
  const end = u2[u2.length - 1] || {};
  check('every port taken: failed, naming the ports', end.state === 'failed' && /in use/.test(end.error || '') && end.error.includes(String(BASE)), JSON.stringify(end));
  await sleep(300);
  check('...and it does not go on trying on its own', u2[u2.length - 1].state === 'failed' && all.port() === BASE, JSON.stringify(u2.slice(-3)));
  all.stop();
  for (const s of taken) { s.close(); }

  console.log(`\nlan port: ${passed} passed, ${failed} failed`);
}

main().then(() => process.exit(failed ? 1 : 0), (err) => { console.error('FAIL', err); process.exit(1); });
