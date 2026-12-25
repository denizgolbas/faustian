// HUB-10: "the NDJSON v2 Link hello is accepted", with v2's own client.
//
// v2's link/client.js (from FAUSTIAN_V2, an extension folder of v2) connects to
// examples/v2_link_hub.rs, a hub on this crate's codecs, sends its hello and two calls, and reads
// the hub's welcome, result and bye. Run from the repository root:
//
//   cargo build -p faustian-proto --example v2_link_hub
//   FAUSTIAN_V2=<v2>/extension node --test crates/faustian-proto/tests/v2-link.test.js
//
// FAUSTIAN_PROTO_HUB may name the example binary (default target/debug/examples/v2_link_hub).
'use strict';

const test = require('node:test');
const assert = require('node:assert');
const path = require('node:path');
const { spawn } = require('node:child_process');

const V2 = process.env.FAUSTIAN_V2;
const ROOT = path.join(__dirname, '..', '..', '..');
const HUB = process.env.FAUSTIAN_PROTO_HUB
  || path.join(ROOT, 'target', 'debug', 'examples', process.platform === 'win32' ? 'v2_link_hub.exe' : 'v2_link_hub');

function startHub(...args) {
  const hub = spawn(HUB, args, { stdio: ['ignore', 'pipe', 'inherit'] });
  const lines = [];
  let buf = '';
  const ready = new Promise((resolve, reject) => {
    hub.on('error', reject);
    hub.stdout.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const line = buf.slice(0, at).replace(/\r$/, '');
        buf = buf.slice(at + 1);
        lines.push(line);
        const m = /^READY (\d+)$/.exec(line);
        if (m) { resolve(Number(m[1])); }
      }
    });
  });
  const exited = new Promise((resolve) => hub.on('exit', (code) => resolve(code)));
  return { hub, lines, ready, exited };
}

test('v2 link/client.js: hello, welcome, calls and bye against the Rust codecs', { skip: !V2 && 'FAUSTIAN_V2 is not set' }, async () => {
  const { LinkClient } = require(path.join(V2, 'link', 'client.js'));
  const { lines, ready, exited } = startHub();
  const port = await ready;
  const c = new LinkClient({ name: 'faustian-cli', version: '2.2.0', socket: { host: '127.0.0.1', port }, reconnect: false, timeout: 10000 });
  await c.open();
  assert.strictEqual(c.id, 'c0ffee01', 'the welcome was read by v2');

  const status = await c.call('hub.status');
  assert.strictEqual(status.protocol, 4);

  await assert.rejects(c.call('no.such.op'), (e) => e.code === 'UNKNOWN_OP' && /unknown operation: no\.such\.op/.test(e.message));
  await assert.rejects(c.call('test.bye'), (e) => e.code === 'UNAUTHENTICATED' && /cookie/.test(e.message));
  c.close();
  assert.strictEqual(await exited, 0);

  // The hub read v2's hello as protocol 3 and it passed the strict validator.
  const hello = lines.find((l) => l.startsWith('HELLO '));
  assert.strictEqual(hello, 'HELLO role=client speaks=3 agreed=3 valid=yes', lines.join('\n'));
  const got = lines.filter((l) => l.startsWith('GOT ')).map((l) => JSON.parse(l.slice(4)));
  assert.deepStrictEqual(got[0], { t: 'hello', role: 'client', client: { name: 'faustian-cli', version: '2.2.0' } });
  assert.deepStrictEqual(got.slice(1).map((m) => m.op), ['hub.status', 'no.such.op', 'test.bye']);
  assert.ok(!lines.some((l) => /^(SKIPPED|FATAL|REFUSED)/.test(l)), lines.join('\n'));
});

// What v2's client does when a v3 hub that asks for the local cookie (CLI-0.5) refuses it: v2 has
// no cookie, reads the welcome (the nonce is an unknown field to it), sends its call, and gets
// `bye UNAUTHENTICATED`. It rejects the call with that code and the hub's text, drops the
// connection and says `disconnect`; the next call finds no hub (`NOT_RUNNING`).
test('v2 link/client.js refused by a hub that asks for the cookie: bye UNAUTHENTICATED', { skip: !V2 && 'FAUSTIAN_V2 is not set' }, async () => {
  const { LinkClient } = require(path.join(V2, 'link', 'client.js'));
  const { lines, ready, exited } = startHub('auth');
  const port = await ready;
  const c = new LinkClient({ name: 'faustian-cli', version: '2.2.0', socket: { host: '127.0.0.1', port }, reconnect: false, timeout: 10000 });
  await c.open();
  assert.strictEqual(c.id, 'c0ffee01', 'v2 reads a welcome with a nonce');
  let disconnected = false;
  c.on('disconnect', () => { disconnected = true; });
  await assert.rejects(c.call('hub.status'), (e) => {
    assert.strictEqual(e.code, 'UNAUTHENTICATED');
    assert.strictEqual(e.message, 'unauthenticated: the local cookie did not match');
    return true;
  });
  assert.strictEqual(await exited, 0);
  assert.ok(disconnected, 'v2 drops the connection on the bye');
  await assert.rejects(c.call('hub.status'), (e) => e.code === 'NOT_RUNNING');
  c.close();
  assert.ok(lines.includes('BYE'), lines.join('\n'));
  assert.strictEqual(lines.find((l) => l.startsWith('HELLO ')), 'HELLO role=client speaks=3 agreed=3 valid=yes');
});
