// Checks a crypto backend against the hub's bytes (extension/test/remote-vectors.json). The tests
// run it for @noble; development builds run it for CryptoKit at start (native.ts).
import vectors from '../../../extension/test/remote-vectors.json';
import { fromHex as H, hex } from './bytes';
import type { Backend } from './crypto';

/** The names of the checks that failed; empty when the backend makes the same bytes as the hub. */
export function checkBackend(b: Backend): string[] {
  const failed: string[] = [];
  const check = (name: string, fn: () => boolean) => { try { if (!fn()) { failed.push(name); } } catch { failed.push(name); } };
  const x = vectors.x25519;
  check('publicKey', () => hex(b.publicKey(H(x.hubPriv))) === x.hubPub && hex(b.publicKey(H(x.phonePriv))) === x.phonePub);
  check('sharedSecret', () => hex(b.sharedSecret(H(x.phonePriv), H(x.hubPub))) === x.shared && hex(b.sharedSecret(H(x.hubPriv), H(x.phonePub))) === x.shared);
  for (const v of vectors.hkdf) { check(`hkdf salt ${v.salt.length / 2}`, () => hex(b.hkdf(H(v.ikm), H(v.salt), H(v.info), v.length)) === v.okm); }
  for (const v of vectors.aead) {
    check(`seal ${v.plain.length / 2}`, () => hex(b.seal(H(v.key), H(v.nonce), H(v.plain))) === v.sealed);
    check(`open ${v.plain.length / 2}`, () => hex(b.open(H(v.key), H(v.nonce), H(v.sealed)) || new Uint8Array([1])) === v.plain);
    check(`open refuses a bad tag ${v.plain.length / 2}`, () => { const bad = H(v.sealed); bad[bad.length - 1] ^= 1; return b.open(H(v.key), H(v.nonce), bad) === null; });
  }
  check('sha256', () => hex(b.sha256(new TextEncoder().encode('abc'))) === 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
  return failed;
}
