// Checks the phone's plain-JavaScript crypto against Node's, and the protocol pieces built on it.
// Run: node extension/test/remote-crypto.test.js
const assert = require('assert');
const crypto = require('crypto');
const phone = require('../media/remote/crypto.js');
const hub = require('../remote/crypto.js');

let checks = 0;
const ok = (cond, what) => { assert.ok(cond, what); checks++; };

// SHA-256 and HMAC against Node, for many lengths around the block size.
for (let n = 0; n < 300; n += 7) {
  const data = crypto.randomBytes(n);
  ok(Buffer.from(phone.sha256(data)).equals(crypto.createHash('sha256').update(data).digest()), `sha256 ${n}`);
  const key = crypto.randomBytes((n % 90) + 1);
  ok(Buffer.from(phone.hmac(key, data)).equals(crypto.createHmac('sha256', key).update(data).digest()), `hmac ${n}`);
}
// HKDF against Node.
for (let i = 0; i < 20; i++) {
  const ikm = crypto.randomBytes(32), salt = crypto.randomBytes(i % 3 ? 32 : 0), info = crypto.randomBytes(i);
  ok(Buffer.from(phone.hkdf(ikm, salt, info, 32)).equals(hub.hkdf(ikm, salt, info, 32)), `hkdf ${i}`);
}
// RFC 7748 X25519 test vector.
{
  const k = Buffer.from('a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4', 'hex');
  const u = Buffer.from('e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c', 'hex');
  ok(Buffer.from(phone.x25519(k, u)).toString('hex') === 'c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552', 'rfc7748 vector');
}
// X25519 agreement between the phone's code and Node's, both ways.
for (let i = 0; i < 10; i++) {
  const p = phone.keyPair();
  const h = hub.newKeyPair();
  ok(phone.b64(p.pub) === phone.b64(phone.x25519(p.priv, phone.BASE)), 'pub');
  const fromPhone = phone.x25519(p.priv, phone.unb64(h.pub));
  const fromHub = hub.sharedSecret(h.priv, p.pub);
  ok(Buffer.from(fromPhone).equals(fromHub), `x25519 agreement ${i}`);
  ok(hub.publicOf(h.priv) === h.pub, 'publicOf');
}
// ChaCha20-Poly1305 against Node, both ways, many lengths.
for (let n = 0; n < 400; n += 13) {
  const key = crypto.randomBytes(32), nonce = crypto.randomBytes(12), plain = crypto.randomBytes(n);
  const a = phone.seal(key, nonce, plain);
  ok(Buffer.from(a).equals(hub.seal(key, nonce, plain)), `seal ${n}`);
  ok(Buffer.from(hub.open(key, nonce, Buffer.from(a))).equals(plain), `node opens phone ${n}`);
  ok(Buffer.from(phone.open(key, nonce, hub.seal(key, nonce, plain))).equals(plain), `phone opens node ${n}`);
  const bad = Buffer.from(a); if (bad.length) { bad[0] ^= 1; ok(phone.open(key, nonce, bad) === null && hub.open(key, nonce, bad) === null, 'tamper'); }
}
// A connection: both directions, replays and reordering refused.
{
  const p = phone.keyPair(), h = hub.newKeyPair();
  const pn = crypto.randomBytes(16), hn = crypto.randomBytes(16);
  const phoneSide = phone.channel(phone.sessionKeys(phone.x25519(p.priv, phone.unb64(h.pub)), pn, hn));
  const hubSide = hub.channel(hub.sessionKeys(hub.sharedSecret(h.priv, p.pub), pn, hn));
  const f1 = phoneSide.wrap({ t: 'auth', x: 'ğüşİ' });
  const f2 = phoneSide.wrap({ t: 'two' });
  ok(hubSide.unwrap(f2) === null, 'out of order refused');
  ok(hubSide.unwrap(f1).x === 'ğüşİ', 'hub reads phone');
  ok(hubSide.unwrap(f1) === null, 'replay refused');
  ok(hubSide.unwrap(f2).t === 'two', 'next accepted');
  const back = hubSide.wrap({ t: 'ready', n: 1 });
  ok(phoneSide.unwrap(back).n === 1, 'phone reads hub');
  ok(phoneSide.unwrap({ c: 1, d: back.d }) === null, 'wrong counter refused');
  // Pairing box.
  const box = phone.seal(phone.hkdf(phone.x25519(p.priv, phone.unb64(h.pub)), pn, phone.INFO_PAIR, 32), new Uint8Array(12), phone.encode(JSON.stringify({ code: 'abc', name: 'iPhone' })));
  ok(hub.openPairing(h.priv, p.pub, pn, Buffer.from(box)).code === 'abc', 'pairing box');
  ok(hub.openPairing(hub.newKeyPair().priv, p.pub, pn, Buffer.from(box)) === null, 'pairing box for another computer refused');
  ok(phone.compareCode(phone.unb64(h.pub), p.pub) === hub.compareCode(hub.unb64(h.pub), Buffer.from(p.pub)), 'compare code');
  ok(phone.fingerprint(phone.unb64(h.pub)) === hub.fingerprint(hub.unb64(h.pub)), 'fingerprint');
}
console.log(`remote crypto: ${checks} checks passed`);
