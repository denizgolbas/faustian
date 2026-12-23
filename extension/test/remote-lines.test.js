// Long messages on the hub's two kinds of connection, read in linear time: a window's answer on
// the local socket (newline-framed JSON, remote/lines.js) and a phone's or another computer's frame
// on a WebSocket (remote/ws.js). A whole chat is megabytes and comes in chunks of a few kilobytes;
// reading it by adding each chunk to what came before and searching all of it again took a window's
// answer for a long chat to 15-20 seconds.
// Run: node test/remote-lines.test.js
const net = require('net');
const { lineReader } = require('../remote/lines');
const { Connection } = require('../remote/ws');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };

/** About 9 MB of JSON with Turkish letters (two bytes each in UTF-8), as a long chat's answer is. */
const BIG = JSON.stringify({ t: 'reply', id: 'x', ok: true, data: { items: Array.from({ length: 1800 }, (_, i) => ({ id: `i${i}`, kind: 'tool', output: `çıktı satırı ${i} `.repeat(300) })) } });

function lines() {
  const got = [];
  const read = lineReader((line) => got.push(line));
  read('{"a":1}\n{"b"');
  read(':2}\n');
  check('lines: whole lines, and a line cut between chunks put together', got.length === 2 && got[1] === '{"b":2}');

  // A letter of two bytes cut between two chunks stays whole.
  const bytes = Buffer.from('{"t":"ş"}\n', 'utf8');
  const cut = bytes.indexOf(0xc5) + 1;
  const one = [];
  const r1 = lineReader((line) => one.push(line));
  r1(bytes.subarray(0, cut));
  r1(bytes.subarray(cut));
  check('lines: a character cut between two chunks stays whole', one[0] === '{"t":"ş"}', JSON.stringify(one));

  // 9 MB in 8 KB chunks, as the socket hands it over.
  const data = Buffer.from(BIG + '\n', 'utf8');
  let parsed = null;
  const r2 = lineReader((line) => { parsed = JSON.parse(line); });
  const started = process.hrtime.bigint();
  for (let i = 0; i < data.length; i += 8192) { r2(data.subarray(i, i + 8192)); }
  const ms = Number(process.hrtime.bigint() - started) / 1e6;
  console.log(`lines: ${Math.round(data.length / 1024)} KB in ${Math.ceil(data.length / 8192)} chunks read in ${ms.toFixed(0)} ms`);
  check('lines: a 9 MB answer in 8 KB chunks is read in well under a second', !!parsed && parsed.data.items.length === 1800 && ms < 1000, `${ms} ms`);

  const r3 = lineReader(() => {}, 1000);
  check('lines: more than the limit without a line\'s end is refused', r3(Buffer.alloc(999, 65)) === true && r3(Buffer.alloc(10, 65)) === false);
}

/** A real socket pair: a client side that masks, and a server side that reads, in small chunks. */
function websocket() {
  return new Promise((resolve) => {
    let client = null;
    const server = net.createServer((sock) => {
      const conn = new Connection(sock);
      const started = process.hrtime.bigint();
      conn.on('message', (text) => {
        const ms = Number(process.hrtime.bigint() - started) / 1e6;
        console.log(`websocket: ${Math.round(text.length / 1024)} KB frame read in ${ms.toFixed(0)} ms`);
        check('websocket: a 9 MB frame from a client is read whole', text === BIG);
        check('...in well under two seconds', ms < 2000, `${ms} ms`);
        conn.close();
        client.close();
        server.close();
        resolve();
      });
    }).listen(0, '127.0.0.1', () => {
      const sock = net.connect(server.address().port, '127.0.0.1');
      // Small writes, so the server gets the frame in many chunks.
      const write = sock.write.bind(sock);
      sock.write = (buf) => { for (let i = 0; i < buf.length; i += 16384) { write(buf.subarray(i, i + 16384)); } return true; };
      client = new Connection(sock, { client: true });
      sock.on('connect', () => client.send(BIG));
    });
  });
}

(async () => {
  lines();
  await websocket();
  console.log(`\nlong messages on the hub's connections: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error('FAIL', err); process.exit(1); });
