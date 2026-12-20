// Wires the link to the phone: secure random bytes from expo-crypto, and on iOS CryptoKit
// (modules/faustian-crypto) once it has made the hub's bytes for every vector. A CryptoKit that
// fails the check is not used; @noble stays, and the failure is logged.
import * as ExpoCrypto from 'expo-crypto';
import FaustianCrypto from '../../modules/faustian-crypto';
import { setBackend, type Backend } from './crypto';
import { setRandom } from './random';
import { checkBackend } from './selftest';

const u8 = (x: Uint8Array) => (x instanceof Uint8Array ? x : new Uint8Array(x));

let done = false;

export function setupNative(): { crypto: string } {
  if (done) { return { crypto: FaustianCrypto ? 'cryptokit' : 'noble' }; }
  done = true;
  setRandom((n) => ExpoCrypto.getRandomBytes(n));
  if (!FaustianCrypto) { return { crypto: 'noble' }; }
  const native = FaustianCrypto;
  const kit: Backend = {
    name: 'cryptokit',
    publicKey: (priv) => u8(native.publicKey(priv)),
    sharedSecret: (priv, pub) => u8(native.sharedSecret(priv, pub)),
    hkdf: (ikm, salt, info, length) => u8(native.hkdf(ikm, salt, info, length)),
    sha256: (data) => u8(native.sha256(data)),
    seal: (key, nonce, plain) => u8(native.seal(key, nonce, plain)),
    open: (key, nonce, sealed) => { const r = native.open(key, nonce, sealed); return r ? u8(r) : null; },
  };
  const failed = checkBackend(kit);
  if (failed.length) { console.error(`CryptoKit does not match the hub: ${failed.join(', ')}`); return { crypto: 'noble' }; }
  setBackend(kit);
  return { crypto: 'cryptokit' };
}
