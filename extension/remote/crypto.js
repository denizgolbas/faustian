// The computer's side of the phone link's encryption, with Node's own X25519, HKDF and
// ChaCha20-Poly1305 (or the page's own where Node lacks it). The phone page does the same in plain JavaScript (media/remote/crypto.js);
// both build the same keys and frames.
const crypto = require('crypto');

const INFO_P2H = Buffer.from('faustian-remote-1 phone->hub');
const INFO_H2P = Buffer.from('faustian-remote-1 hub->phone');
const INFO_PAIR = Buffer.from('faustian-remote-1 pair');

const b64 = (bytes) => Buffer.from(bytes).toString('base64url');
const unb64 = (text) => Buffer.from(String(text), 'base64url');

/** A new X25519 key pair, both halves as 32 raw bytes (base64url), ready to be saved as JSON. */
function newKeyPair() {
  const { privateKey, publicKey } = crypto.generateKeyPairSync('x25519');
  return { priv: privateKey.export({ format: 'jwk' }).d, pub: publicKey.export({ format: 'jwk' }).x };
}

/** A saved private key (32 raw bytes, base64url) as a Node key object. */
function privateKeyOf(privB64) {
  return crypto.createPrivateKey({ key: Buffer.concat([Buffer.from('302e020100300506032b656e04220420', 'hex'), unb64(privB64)]), format: 'der', type: 'pkcs8' });
}

/** The public half of a saved private key, base64url. */
function publicOf(privB64) {
  return crypto.createPublicKey(privateKeyOf(privB64)).export({ format: 'jwk' }).x;
}

/** The X25519 secret of a saved private key and another side's 32-byte public key. */
function sharedSecret(privB64, pubBytes) {
  const pub = Buffer.from(pubBytes);
  if (pub.length !== 32) { throw new Error('bad key'); }
  const publicKey = crypto.createPublicKey({ key: { kty: 'OKP', crv: 'X25519', x: b64(pub) }, format: 'jwk' });
  return crypto.diffieHellman({ privateKey: privateKeyOf(privB64), publicKey });
}

const hkdf = (ikm, salt, info, length) => Buffer.from(crypto.hkdfSync('sha256', ikm, salt.length ? salt : Buffer.alloc(32), info, length));

function nonceOf(n) { const out = Buffer.alloc(12); out.writeBigUInt64LE(BigInt(n), 4); return out; }

// The editor's own Node (Electron, on BoringSSL) has no ChaCha20-Poly1305 cipher, and the hub runs
// there; it then uses the phone page's JavaScript version, which gives the same bytes.
const NATIVE = crypto.getCiphers().includes('chacha20-poly1305');
const js = NATIVE ? null : require('../media/remote/crypto.js');

function seal(key, nonce, plain) {
  if (!NATIVE) { return Buffer.from(js.seal(new Uint8Array(key), new Uint8Array(nonce), new Uint8Array(plain))); }
  const cipher = crypto.createCipheriv('chacha20-poly1305', key, nonce, { authTagLength: 16 });
  const ct = Buffer.concat([cipher.update(plain), cipher.final()]);
  return Buffer.concat([ct, cipher.getAuthTag()]);
}

function open(key, nonce, sealed) {
  if (sealed.length < 16) { return null; }
  if (!NATIVE) { const plain = js.open(new Uint8Array(key), new Uint8Array(nonce), new Uint8Array(sealed)); return plain ? Buffer.from(plain) : null; }
  try {
    const decipher = crypto.createDecipheriv('chacha20-poly1305', key, nonce, { authTagLength: 16 });
    decipher.setAuthTag(sealed.subarray(sealed.length - 16));
    return Buffer.concat([decipher.update(sealed.subarray(0, sealed.length - 16)), decipher.final()]);
  } catch { return null; }
}

/** The two keys of one connection; the hub sends with the phone's receive key and the other way round. */
function sessionKeys(shared, phoneNonce, hubNonce) {
  const salt = Buffer.concat([phoneNonce, hubNonce]);
  return { send: hkdf(shared, salt, INFO_H2P, 32), receive: hkdf(shared, salt, INFO_P2H, 32) };
}

/** A connection's encrypter, the same as the phone's: JSON in, `{ c, d }` out; refuses replays and reordering. */
function channel(keys) {
  let sent = 0;
  let expected = 0;
  return {
    wrap(obj) { const n = sent++; return { c: n, d: b64(seal(keys.send, nonceOf(n), Buffer.from(JSON.stringify(obj)))) }; },
    unwrap(frame) {
      if (!frame || frame.c !== expected) { return null; }
      const plain = open(keys.receive, nonceOf(frame.c), unb64(frame.d));
      if (!plain) { return null; }
      expected++;
      try { return JSON.parse(plain.toString('utf8')); } catch { return null; }
    },
  };
}

/** Opens a pairing request: its body was sealed with a key only the holder of the QR code's computer key can rebuild. */
function openPairing(hubPriv, devicePub, phoneNonce, box) {
  const key = hkdf(sharedSecret(hubPriv, devicePub), phoneNonce, INFO_PAIR, 32);
  const plain = open(key, Buffer.alloc(12), box);
  if (!plain) { return null; }
  try { return JSON.parse(plain.toString('utf8')); } catch { return null; }
}

function compareCode(hubPub, devicePub) {
  const h = crypto.createHash('sha256').update(Buffer.concat([hubPub, devicePub])).digest();
  return String(((h[0] << 16) | (h[1] << 8) | h[2]) % 1000000).padStart(6, '0');
}

function fingerprint(pub) { return b64(crypto.createHash('sha256').update(pub).digest().subarray(0, 16)); }

module.exports = { b64, unb64, newKeyPair, publicOf, sharedSecret, sessionKeys, channel, openPairing, compareCode, fingerprint, nonceOf, seal, open, hkdf, INFO_PAIR };
