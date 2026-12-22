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
// The handshake between computers (version 2, remote/handshake.js): fixed vectors, both sides
// agreeing, a wrong static key on either side, a replayed handshake.
{
  const hs = require('../remote/handshake.js');
  const k = (n) => Buffer.alloc(32, n).toString('base64url');
  const P = (x) => hub.unb64(hub.publicOf(x));
  const side = (caller, my, eph, their, theirEph, myNonce, theirNonce) => hs.derive({ caller, myStaticPriv: my, myEphPriv: eph, myStatic: P(my), myEph: P(eph), theirStatic: P(their), theirEph: P(theirEph), myNonce, theirNonce });
  const nA = Buffer.alloc(16, 5), nB = Buffer.alloc(16, 6);
  const a = side(true, k(1), k(3), k(2), k(4), nA, nB);
  const b = side(false, k(2), k(4), k(1), k(3), nB, nA);
  ok(a.channelKeys.send.toString('hex') === 'a3bc6fe334939f78fb47dfdd639a205f2fd7bc740a4f3b98513392a54bbd8890', 'v2 vector: caller key');
  ok(a.mine.toString('hex') === '0b11f6d74a028be9cba1976dfd2405096a70437acb863757289e491ded016004', 'v2 vector: caller confirmation');
  ok(a.th.toString('hex') === '4d31878d49cc837d333ad1f07ccd8c0eccdd24702ed569f25377478e5bd1264e', 'v2 vector: transcript');
  ok(a.channelKeys.send.equals(b.channelKeys.receive) && a.channelKeys.receive.equals(b.channelKeys.send), 'v2: both sides make the same keys');
  ok(hs.confirmed(b.theirs, hub.b64(a.mine)) && hs.confirmed(a.theirs, hub.b64(b.mine)), 'v2: confirmations accepted');
  ok(!a.mine.equals(b.mine), 'v2: each side proves with its own key');
  const ca = hub.channel(a.channelKeys), cb = hub.channel(b.channelKeys);
  ok(cb.unwrap(ca.wrap({ t: 'x', s: 'ğ' })).s === 'ğ' && ca.unwrap(cb.wrap({ t: 'y' })).t === 'y', 'v2: the channel works both ways');
  // A caller with the wrong static key (the target expects k(1)): its proof fails.
  const wrongCaller = side(true, k(9), k(3), k(2), k(4), nA, nB);
  ok(!hs.confirmed(b.theirs, hub.b64(wrongCaller.mine)), 'v2: a wrong caller key is refused');
  // A target with the wrong static key (the caller expects k(2)).
  const wrongTarget = side(false, k(8), k(4), k(1), k(3), nB, nA);
  ok(!hs.confirmed(a.theirs, hub.b64(wrongTarget.mine)), 'v2: a wrong target key is refused');
  // A recorded handshake replayed later: the target's nonce and ephemeral key are new.
  const later = side(false, k(2), k(7), k(1), k(3), crypto.randomBytes(16), nA);
  ok(!hs.confirmed(later.theirs, hub.b64(a.mine)), 'v2: a replayed handshake is refused');
  ok(!hs.confirmed(b.theirs, 'short') && !hs.confirmed(b.theirs, ''), 'v2: a malformed confirmation is refused');
  let threw = false; try { hs.derive({ caller: true, myStaticPriv: k(1), myEphPriv: k(3), myStatic: P(k(1)), myEph: P(k(3)), theirStatic: Buffer.alloc(5), theirEph: P(k(4)), myNonce: nA, theirNonce: nB }); } catch { threw = true; }
  ok(threw, 'v2: a short key throws');
  // The pairing box a computer seals for another.
  const box = hs.sealPairing(k(1), P(k(2)), nA, { code: 'c0de', name: 'Laptop' });
  ok(hub.openPairing(k(2), P(k(1)), nA, box).name === 'Laptop', 'v2: pairing box opens on the target');
}
// The vectors the phone app checks itself against (mobile/): the hub must still make the same bytes,
// and the page's JavaScript must agree with them.
{
  const saved = JSON.parse(require('fs').readFileSync(require('path').join(__dirname, 'remote-vectors.json'), 'utf8'));
  const made = require('./remote-vectors.make').make();
  ok(JSON.stringify(saved) === JSON.stringify(made), 'remote-vectors.json is what remote/crypto.js makes (run node test/remote-vectors.make.js after a deliberate change)');
  const H = (x) => Buffer.from(x, 'hex');
  ok(Buffer.from(phone.x25519(H(saved.x25519.phonePriv), H(saved.x25519.hubPub))).toString('hex') === saved.x25519.shared, 'vectors: the page agrees on x25519');
  for (const v of saved.aead) { ok(Buffer.from(phone.seal(H(v.key), H(v.nonce), H(v.plain))).toString('hex') === v.sealed, `vectors: the page agrees on seal ${v.plain.length / 2}`); }
  const pk = phone.sessionKeys(H(saved.x25519.shared), H(saved.session.phoneNonce), H(saved.session.hubNonce));
  ok(Buffer.from(pk.send).toString('hex') === saved.session.phoneToHub && Buffer.from(pk.receive).toString('hex') === saved.session.hubToPhone, 'vectors: the page agrees on session keys');
}
console.log(`remote crypto: ${checks} checks passed`);
