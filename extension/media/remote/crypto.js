// End-to-end encryption for the phone page, in plain JavaScript: browsers turn WebCrypto off on
// pages served over plain HTTP (the Same Wi-Fi method), so nothing here relies on it.
// X25519 (RFC 7748) for key agreement, HKDF-SHA256 (RFC 5869) for keys, ChaCha20-Poly1305
// (RFC 8439) for messages. The computer's side (remote/crypto.js) uses Node's own versions of the
// same algorithms, and the tests check the two against each other.
// Not constant-time: BigInt arithmetic in a browser; acceptable for a phone talking to its own computer.
(function (root) {
  'use strict';

  // ---- SHA-256, HMAC, HKDF ----
  const K = new Uint32Array([
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
  ]);

  function sha256(data) {
    const h = new Uint32Array([0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19]);
    const bits = data.length * 8;
    const padded = new Uint8Array(((data.length + 9 + 63) >> 6) << 6);
    padded.set(data);
    padded[data.length] = 0x80;
    const view = new DataView(padded.buffer);
    view.setUint32(padded.length - 8, Math.floor(bits / 0x100000000));
    view.setUint32(padded.length - 4, bits >>> 0);
    const w = new Uint32Array(64);
    for (let off = 0; off < padded.length; off += 64) {
      for (let i = 0; i < 16; i++) { w[i] = view.getUint32(off + i * 4); }
      for (let i = 16; i < 64; i++) {
        const a = w[i - 15], b = w[i - 2];
        const s0 = ((a >>> 7) | (a << 25)) ^ ((a >>> 18) | (a << 14)) ^ (a >>> 3);
        const s1 = ((b >>> 17) | (b << 15)) ^ ((b >>> 19) | (b << 13)) ^ (b >>> 10);
        w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
      }
      let [a, b, c, d, e, f, g, hh] = h;
      for (let i = 0; i < 64; i++) {
        const S1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7));
        const ch = (e & f) ^ (~e & g);
        const t1 = (hh + S1 + ch + K[i] + w[i]) >>> 0;
        const S0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10));
        const maj = (a & b) ^ (a & c) ^ (b & c);
        const t2 = (S0 + maj) >>> 0;
        hh = g; g = f; f = e; e = (d + t1) >>> 0; d = c; c = b; b = a; a = (t1 + t2) >>> 0;
      }
      h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e; h[5] += f; h[6] += g; h[7] += hh;
    }
    const out = new Uint8Array(32);
    const ov = new DataView(out.buffer);
    for (let i = 0; i < 8; i++) { ov.setUint32(i * 4, h[i]); }
    return out;
  }

  function concat(...parts) {
    const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
    let at = 0;
    for (const p of parts) { out.set(p, at); at += p.length; }
    return out;
  }

  function hmac(key, data) {
    let k = key.length > 64 ? sha256(key) : key;
    const block = new Uint8Array(64);
    block.set(k);
    const ipad = block.map((x) => x ^ 0x36);
    const opad = block.map((x) => x ^ 0x5c);
    return sha256(concat(opad, sha256(concat(ipad, data))));
  }

  function hkdf(ikm, salt, info, length) {
    const prk = hmac(salt.length ? salt : new Uint8Array(32), ikm);
    const out = new Uint8Array(length);
    let t = new Uint8Array(0);
    for (let i = 0, at = 0; at < length; i++) {
      t = hmac(prk, concat(t, info, new Uint8Array([i + 1])));
      out.set(t.subarray(0, Math.min(32, length - at)), at);
      at += 32;
    }
    return out;
  }

  // ---- X25519 ----
  const P = (1n << 255n) - 19n;
  const A24 = 121665n;
  const mod = (a) => { const r = a % P; return r >= 0n ? r : r + P; };
  function powmod(b, e) { let r = 1n; b = mod(b); while (e > 0n) { if (e & 1n) { r = (r * b) % P; } b = (b * b) % P; e >>= 1n; } return r; }
  function fromLE(bytes) { let n = 0n; for (let i = bytes.length - 1; i >= 0; i--) { n = (n << 8n) | BigInt(bytes[i]); } return n; }
  function toLE(n, length) { const out = new Uint8Array(length); for (let i = 0; i < length; i++) { out[i] = Number(n & 0xffn); n >>= 8n; } return out; }

  function x25519(scalar, u) {
    const s = scalar.slice();
    s[0] &= 248; s[31] &= 127; s[31] |= 64;
    const k = fromLE(s);
    const ub = u.slice();
    ub[31] &= 127;
    const x1 = fromLE(ub) % P;
    let x2 = 1n, z2 = 0n, x3 = x1, z3 = 1n, swap = 0n;
    for (let t = 254n; t >= 0n; t--) {
      const kt = (k >> t) & 1n;
      swap ^= kt;
      if (swap) { [x2, x3] = [x3, x2]; [z2, z3] = [z3, z2]; }
      swap = kt;
      const A = mod(x2 + z2), AA = (A * A) % P, B = mod(x2 - z2), BB = (B * B) % P, E = mod(AA - BB);
      const C = mod(x3 + z3), D = mod(x3 - z3), DA = (D * A) % P, CB = (C * B) % P;
      x3 = mod((DA + CB) * (DA + CB));
      z3 = mod(x1 * mod((DA - CB) * (DA - CB)));
      x2 = (AA * BB) % P;
      z2 = mod(E * mod(AA + A24 * E));
    }
    if (swap) { [x2, x3] = [x3, x2]; [z2, z3] = [z3, z2]; }
    return toLE((x2 * powmod(z2, P - 2n)) % P, 32);
  }
  const BASE = (() => { const b = new Uint8Array(32); b[0] = 9; return b; })();

  // ---- ChaCha20-Poly1305 ----
  function chachaBlock(key, counter, nonce) {
    const s = new Uint32Array(16);
    s[0] = 0x61707865; s[1] = 0x3320646e; s[2] = 0x79622d32; s[3] = 0x6b206574;
    const kv = new DataView(key.buffer, key.byteOffset, 32);
    for (let i = 0; i < 8; i++) { s[4 + i] = kv.getUint32(i * 4, true); }
    s[12] = counter >>> 0;
    const nv = new DataView(nonce.buffer, nonce.byteOffset, 12);
    for (let i = 0; i < 3; i++) { s[13 + i] = nv.getUint32(i * 4, true); }
    const x = s.slice();
    const rotl = (v, n) => (v << n) | (v >>> (32 - n));
    const qr = (a, b, c, d) => {
      x[a] = (x[a] + x[b]) >>> 0; x[d] = rotl(x[d] ^ x[a], 16);
      x[c] = (x[c] + x[d]) >>> 0; x[b] = rotl(x[b] ^ x[c], 12);
      x[a] = (x[a] + x[b]) >>> 0; x[d] = rotl(x[d] ^ x[a], 8);
      x[c] = (x[c] + x[d]) >>> 0; x[b] = rotl(x[b] ^ x[c], 7);
    };
    for (let i = 0; i < 10; i++) {
      qr(0, 4, 8, 12); qr(1, 5, 9, 13); qr(2, 6, 10, 14); qr(3, 7, 11, 15);
      qr(0, 5, 10, 15); qr(1, 6, 11, 12); qr(2, 7, 8, 13); qr(3, 4, 9, 14);
    }
    const out = new Uint8Array(64);
    const ov = new DataView(out.buffer);
    for (let i = 0; i < 16; i++) { ov.setUint32(i * 4, (x[i] + s[i]) >>> 0, true); }
    return out;
  }

  function chacha20(key, nonce, counter, data) {
    const out = new Uint8Array(data.length);
    for (let off = 0, c = counter; off < data.length; off += 64, c++) {
      const block = chachaBlock(key, c, nonce);
      for (let i = 0; i < 64 && off + i < data.length; i++) { out[off + i] = data[off + i] ^ block[i]; }
    }
    return out;
  }

  const P130 = (1n << 130n) - 5n;
  function poly1305(key, msg) {
    const rb = key.slice(0, 16);
    rb[3] &= 15; rb[7] &= 15; rb[11] &= 15; rb[15] &= 15; rb[4] &= 252; rb[8] &= 252; rb[12] &= 252;
    const r = fromLE(rb);
    const s = fromLE(key.subarray(16, 32));
    let acc = 0n;
    for (let off = 0; off < msg.length; off += 16) {
      const chunk = msg.subarray(off, Math.min(off + 16, msg.length));
      const n = fromLE(concat(chunk, new Uint8Array([1])));
      acc = ((acc + n) * r) % P130;
    }
    return toLE((acc + s) & ((1n << 128n) - 1n), 16);
  }

  const pad16 = (n) => new Uint8Array((16 - (n % 16)) % 16);
  const le64 = (n) => toLE(BigInt(n), 8);
  function macData(aad, ct) { return concat(aad, pad16(aad.length), ct, pad16(ct.length), le64(aad.length), le64(ct.length)); }

  /** Encrypts `plain` (bytes); returns ciphertext with its 16-byte tag at the end. */
  function seal(key, nonce, plain, aad = new Uint8Array(0)) {
    const polyKey = chachaBlock(key, 0, nonce).subarray(0, 32);
    const ct = chacha20(key, nonce, 1, plain);
    return concat(ct, poly1305(polyKey, macData(aad, ct)));
  }

  /** Decrypts what `seal` made, or returns null when it was tampered with or the key is wrong. */
  function open(key, nonce, sealed, aad = new Uint8Array(0)) {
    if (sealed.length < 16) { return null; }
    const ct = sealed.subarray(0, sealed.length - 16);
    const tag = sealed.subarray(sealed.length - 16);
    const polyKey = chachaBlock(key, 0, nonce).subarray(0, 32);
    const want = poly1305(polyKey, macData(aad, ct));
    let diff = 0;
    for (let i = 0; i < 16; i++) { diff |= want[i] ^ tag[i]; }
    return diff ? null : chacha20(key, nonce, 1, ct);
  }

  // ---- Encoding ----
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  function b64(bytes) {
    let s = '';
    for (let i = 0; i < bytes.length; i++) { s += String.fromCharCode(bytes[i]); }
    return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  }
  function unb64(text) {
    const s = atob(String(text).replace(/-/g, '+').replace(/_/g, '/') + '==='.slice((text.length + 3) % 4));
    const out = new Uint8Array(s.length);
    for (let i = 0; i < s.length; i++) { out[i] = s.charCodeAt(i); }
    return out;
  }
  function random(n) {
    const out = new Uint8Array(n);
    root.crypto.getRandomValues(out);
    return out;
  }

  /** The 12-byte nonce of message number `n` (each direction has its own key, so counters can repeat across directions). */
  function nonceOf(n) { const out = new Uint8Array(12); out.set(toLE(BigInt(n), 8), 4); return out; }

  // ---- The protocol's pieces, shared with remote/crypto.js ----
  const INFO_P2H = enc.encode('faustian-remote-1 phone->hub');
  const INFO_H2P = enc.encode('faustian-remote-1 hub->phone');
  const INFO_PAIR = enc.encode('faustian-remote-1 pair');

  function keyPair() {
    const priv = random(32);
    return { priv, pub: x25519(priv, BASE) };
  }

  /** The two keys of one connection, from the paired keys and both sides' fresh nonces. */
  function sessionKeys(shared, phoneNonce, hubNonce) {
    const salt = concat(phoneNonce, hubNonce);
    return { send: hkdf(shared, salt, INFO_P2H, 32), receive: hkdf(shared, salt, INFO_H2P, 32) };
  }

  /** A connection's encrypter: JSON in, `{ c, d }` out, and back; refuses replays and reordering. */
  function channel(keys) {
    let sent = 0;
    let expected = 0;
    return {
      wrap(obj) { const n = sent++; return { c: n, d: b64(seal(keys.send, nonceOf(n), enc.encode(JSON.stringify(obj)))) }; },
      unwrap(frame) {
        if (!frame || frame.c !== expected) { return null; }
        const plain = open(keys.receive, nonceOf(frame.c), unb64(frame.d));
        if (!plain) { return null; }
        expected++;
        return JSON.parse(dec.decode(plain));
      },
    };
  }

  /** The six digits both screens show while pairing, from the two public keys. */
  function compareCode(hubPub, devicePub) {
    const h = sha256(concat(hubPub, devicePub));
    return String(((h[0] << 16) | (h[1] << 8) | h[2]) % 1000000).padStart(6, '0');
  }

  /** The short fingerprint of the computer's key that the QR code carries. */
  function fingerprint(pub) { return b64(sha256(pub).subarray(0, 16)); }

  const api = { sha256, hmac, hkdf, x25519, BASE, seal, open, b64, unb64, random, concat, nonceOf, keyPair, sessionKeys, channel, compareCode, fingerprint, INFO_PAIR, encode: (s) => enc.encode(s), decode: (b) => dec.decode(b) };
  if (typeof module !== 'undefined' && module.exports) { module.exports = api; } else { root.FaustianCrypto = api; }
})(typeof globalThis !== 'undefined' ? globalThis : this);
