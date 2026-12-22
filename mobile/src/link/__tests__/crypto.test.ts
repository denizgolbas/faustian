/** @jest-environment node */
// The app's crypto against the hub's bytes (extension/test/remote-vectors.json, made from
// extension/remote/crypto.js). The iOS build checks CryptoKit against the same file at start in
// development builds (src/link/native.ts).
import vectors from '../../../../extension/test/remote-vectors.json';
import { fromHex, hex, unb64, b64, utf8 } from '../bytes';
import * as C from '../crypto';
import { checkBackend } from '../selftest';

const H = fromHex;

test('the @noble backend makes the hub\'s bytes', () => {
  expect(checkBackend(C.nobleBackend)).toEqual([]);
});

test('session keys, the phone\'s view', () => {
  const k = C.sessionKeys(H(vectors.x25519.shared), H(vectors.session.phoneNonce), H(vectors.session.hubNonce));
  expect(hex(k.send)).toBe(vectors.session.phoneToHub);
  expect(hex(k.receive)).toBe(vectors.session.hubToPhone);
});

test('frames from the hub open in order, and a replay or reordering is refused', () => {
  const keys = C.sessionKeys(H(vectors.x25519.shared), H(vectors.session.phoneNonce), H(vectors.session.hubNonce));
  const ch = C.channel(keys);
  const [f0, f1] = vectors.hubFrames;
  expect(ch.unwrap(f1.frame)).toBeNull();
  expect(ch.unwrap(f0.frame)).toEqual(f0.obj);
  expect(ch.unwrap(f0.frame)).toBeNull();
  expect(ch.unwrap(f1.frame)).toEqual(f1.obj);
});

test('a tampered frame is refused', () => {
  const keys = C.sessionKeys(H(vectors.x25519.shared), H(vectors.session.phoneNonce), H(vectors.session.hubNonce));
  const ch = C.channel(keys);
  const f = vectors.hubFrames[0].frame;
  const bad = unb64(f.d); bad[0] ^= 1;
  expect(ch.unwrap({ c: 0, d: b64(bad) })).toBeNull();
  expect(ch.unwrap({ c: 0, d: '***' })).toBeNull();
});

test('pairing box, compare code and fingerprint', () => {
  const box = C.sealPairing(H(vectors.x25519.shared), H(vectors.session.phoneNonce), JSON.parse(vectors.pairing.body));
  expect(hex(box)).toBe(vectors.pairing.box);
  expect(C.compareCode(H(vectors.x25519.hubPub), H(vectors.x25519.phonePub))).toBe(vectors.compareCode);
  expect(C.fingerprint(H(vectors.x25519.hubPub))).toBe(vectors.fingerprintB64);
});

test('base64url round trip, and plain base64 is read too', () => {
  for (let n = 0; n < 40; n++) {
    const b = utf8('x'.repeat(n) + 'ğü');
    expect(hex(unb64(b64(b)))).toBe(hex(b));
  }
  expect(hex(unb64('+/8='))).toBe('fbff');
  expect(() => unb64('a b')).toThrow();
});

test('nonces: the counter as 64-bit little-endian after four zero bytes', () => {
  expect(hex(C.nonceOf(0))).toBe('000000000000000000000000');
  expect(hex(C.nonceOf(258))).toBe('000000000201000000000000');
  expect(hex(C.nonceOf(2 ** 40 + 1))).toBe('000000000100000000010000');
});
