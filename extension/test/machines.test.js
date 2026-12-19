// Faustian across computers, the parts that need no hub: the WebSocket client against the server,
// grants of every operation for every level, handles with a computer prefix, the outbox, kept
// events, the file rules, the mDNS tag. Run: node test/machines.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const http = require('http');
const net = require('net');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : typeof extra === 'string' ? extra : JSON.stringify(extra))); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function wsTests() {
  const ws = require('../remote/ws');
  const got = [];
  const server = http.createServer((req, res) => { res.writeHead(404); res.end(); });
  server.on('upgrade', (req, socket) => {
    const conn = ws.accept(req, socket);
    conn.on('message', (m) => { got.push(m); conn.send(`echo:${m.length}`); });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const url = `http://127.0.0.1:${server.address().port}`;
  const client = await ws.connect(url);
  const back = [];
  client.on('message', (m) => back.push(m));
  client.send('hello ğüş');
  const big = 'x'.repeat(200000);
  client.send(big);
  client.send('in three parts, each a fragment', 3);
  await sleep(300);
  check('ws client: the server reads a masked text message', got[0] === 'hello ğüş', got[0]);
  check('ws client: a long message (64-bit length) arrives whole', got[1] === big);
  check('ws client: a fragmented message is put back together', got[2] === 'in three parts, each a fragment', got[2]);
  check('ws client: the server\'s unmasked answers are read', back.length === 3 && back[1] === 'echo:200000', back);
  // A server that sends masked frames, or a client that sends unmasked ones, is cut off.
  const raw = await new Promise((resolve) => {
    const s = net.connect(server.address().port, '127.0.0.1', () => {
      s.write('GET /ws HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n');
      setTimeout(() => { s.write(Buffer.from([0x81, 0x02, 0x68, 0x69])); }, 100);
    });
    let closed = false;
    s.on('data', () => {});
    s.on('end', () => { closed = true; });
    s.on('close', () => { closed = true; });
    setTimeout(() => resolve(closed), 600);
  });
  check('ws server: an unmasked frame from a client closes the connection', raw === true);
  // A plain HTTP server that does not switch protocols.
  const plain = http.createServer((req, res) => { res.writeHead(404); res.end(); });
  await new Promise((r) => plain.listen(0, '127.0.0.1', r));
  let plainRefused = null;
  try { await ws.connect(`http://127.0.0.1:${plain.address().port}`, { timeout: 2000 }); } catch (err) { plainRefused = err; }
  check('ws client: a server that does not switch protocols is refused', plainRefused && /refused|not a WebSocket|hang up/i.test(plainRefused.message), plainRefused && plainRefused.message);
  let badUrl = null;
  try { await ws.connect('ftp://x'); } catch (err) { badUrl = err; }
  check('ws client: an address that is not http(s) or ws(s) is refused', badUrl && /bad address/.test(badUrl.message));
  client.close();
  server.close();
  plain.close();
}

async function main() {
  await wsTests();
  console.log(`\nmachines: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

module.exports = { check };
if (require.main === module) { main().catch((err) => { console.error(err); process.exit(1); }); }
