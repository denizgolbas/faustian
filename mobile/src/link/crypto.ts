// The phone link's encryption, the same bytes as the hub's (extension/remote/crypto.js):
// X25519, HKDF-SHA256 and ChaCha20-Poly1305. On iOS it is Apple's CryptoKit (the local module
// modules/faustian-crypto), so all encryption is the operating system's (docs/plans/mobile-app.md,
// "Encryption export compliance"); elsewhere, and in tests, the audited @noble libraries.
// Both are checked against extension/test/remote-vectors.json.
import { x25519 as nobleX25519 } from '@noble/curves/ed25519.js';
import { hkdf as nobleHkdf } from '@noble/hashes/hkdf.js';
import { sha256 as nobleSha256 } from '@noble/hashes/sha2.js';
import { chacha20poly1305 } from '@noble/ciphers/chacha.js';
import { b64, concat, unb64, utf8 } from './bytes';

export interface Backend {
  name: string;
  /** The public key of a 32-byte private key. */
  publicKey(priv: Uint8Array): Uint8Array;
  sharedSecret(priv: Uint8Array, pub: Uint8Array): Uint8Array;
  hkdf(ikm: Uint8Array, salt: Uint8Array, info: Uint8Array, length: number): Uint8Array;
  sha256(data: Uint8Array): Uint8Array;
  /** Ciphertext with its 16-byte tag at the end, as the hub's `seal`. */
  seal(key: Uint8Array, nonce: Uint8Array, plain: Uint8Array): Uint8Array;
  /** The plaintext, or null when the tag does not match. */
  open(key: Uint8Array, nonce: Uint8Array, sealed: Uint8Array): Uint8Array | null;
}

export const nobleBackend: Backend = {
  name: 'noble',
  publicKey: (priv) => nobleX25519.getPublicKey(priv),
  sharedSecret: (priv, pub) => nobleX25519.getSharedSecret(priv, pub),
  // RFC 5869: an empty salt is a hash-length block of zeros, as the hub passes explicitly.
  hkdf: (ikm, salt, info, length) => nobleHkdf(nobleSha256, ikm, salt.length ? salt : new Uint8Array(32), info, length),
  sha256: (data) => nobleSha256(data),
  seal: (key, nonce, plain) => chacha20poly1305(key, nonce).encrypt(plain),
  open: (key, nonce, sealed) => {
    if (sealed.length < 16) { return null; }
    try { return chacha20poly1305(key, nonce).decrypt(sealed); } catch { return null; }
  },
};

let backend: Backend = nobleBackend;

/** Chooses the implementation; the app does it once at start (native.ts), tests may too. */
export function setBackend(next: Backend): void { backend = next; }
export function currentBackend(): Backend { return backend; }

export const publicKey = (priv: Uint8Array) => backend.publicKey(priv);
export const sharedSecret = (priv: Uint8Array, pub: Uint8Array) => {
  if (pub.length !== 32) { throw new Error('bad key'); }
  return backend.sharedSecret(priv, pub);
};
export const hkdf = (ikm: Uint8Array, salt: Uint8Array, info: Uint8Array, length: number) => backend.hkdf(ikm, salt, info, length);
export const sha256 = (data: Uint8Array) => backend.sha256(data);
export const seal = (key: Uint8Array, nonce: Uint8Array, plain: Uint8Array) => backend.seal(key, nonce, plain);
export const open = (key: Uint8Array, nonce: Uint8Array, sealed: Uint8Array) => backend.open(key, nonce, sealed);

// ---- The protocol's pieces, as remote/crypto.js and media/remote/crypto.js have them ----

export const INFO_P2H = utf8('faustian-remote-1 phone->hub');
export const INFO_H2P = utf8('faustian-remote-1 hub->phone');
export const INFO_PAIR = utf8('faustian-remote-1 pair');

/** The 12-byte nonce of message number `n`: four zero bytes, then `n` as 64-bit little-endian. */
export function nonceOf(n: number): Uint8Array {
  const out = new Uint8Array(12);
  let v = n;
  for (let i = 4; i < 12; i++) { out[i] = v % 256; v = Math.floor(v / 256); }
  return out;
}

export interface SessionKeys { send: Uint8Array; receive: Uint8Array }

/** The phone's two keys of one connection, from the paired keys and both sides' fresh nonces. */
export function sessionKeys(shared: Uint8Array, phoneNonce: Uint8Array, hubNonce: Uint8Array): SessionKeys {
  const salt = concat(phoneNonce, hubNonce);
  return { send: hkdf(shared, salt, INFO_P2H, 32), receive: hkdf(shared, salt, INFO_H2P, 32) };
}

export interface Frame { c: number; d: string }

/** A connection's encrypter: JSON in, `{ c, d }` out, and back; refuses replays and reordering. */
export function channel(keys: SessionKeys) {
  let sent = 0;
  let expected = 0;
  return {
    wrap(obj: unknown): Frame { const n = sent++; return { c: n, d: b64(seal(keys.send, nonceOf(n), utf8(JSON.stringify(obj)))) }; },
    unwrap(frame: unknown): any {
      const f = frame as Frame;
      if (!f || f.c !== expected || typeof f.d !== 'string') { return null; }
      let sealed: Uint8Array;
      try { sealed = unb64(f.d); } catch { return null; }
      const plain = open(keys.receive, nonceOf(f.c), sealed);
      if (!plain) { return null; }
      expected++;
      try { return JSON.parse(new TextDecoder().decode(plain)); } catch { return null; }
    },
  };
}
export type Channel = ReturnType<typeof channel>;

/** The six digits both screens show while pairing. */
export function compareCode(hubPub: Uint8Array, devicePub: Uint8Array): string {
  const h = sha256(concat(hubPub, devicePub));
  return String(((h[0] << 16) | (h[1] << 8) | h[2]) % 1000000).padStart(6, '0');
}

/** The short fingerprint of the computer's key that the QR code carries. */
export function fingerprint(pub: Uint8Array): string { return b64(sha256(pub).subarray(0, 16)); }

/** The sealed body of a pairing request: only the holder of the computer's key can open it. */
export function sealPairing(shared: Uint8Array, phoneNonce: Uint8Array, body: object): Uint8Array {
  return seal(hkdf(shared, phoneNonce, INFO_PAIR, 32), new Uint8Array(12), utf8(JSON.stringify(body)));
}
