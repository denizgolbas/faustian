// Writes test/remote-vectors.json: fixed inputs and the bytes the hub's crypto (remote/crypto.js)
// makes from them. The phone app (mobile/) checks its own crypto against this file, and
// remote-crypto.test.js checks that the hub still makes the same bytes, so neither side can drift.
// Run: node test/remote-vectors.make.js
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const c = require('../remote/crypto');

/** Bytes from a label, so the file is the same on every run. */
const bytes = (label, n) => { const out = Buffer.alloc(n); let at = 0; for (let i = 0; at < n; i++) { const h = crypto.createHash('sha256').update(`${label}:${i}`).digest(); h.copy(out, at); at += h.length; } return out; };
const hex = (b) => Buffer.from(b).toString('hex');

function make() {
  const hubPriv = bytes('hub', 32), phonePriv = bytes('phone', 32);
  const hubPrivB64 = c.b64(hubPriv), phonePrivB64 = c.b64(phonePriv);
  const hubPub = c.unb64(c.publicOf(hubPrivB64)), phonePub = c.unb64(c.publicOf(phonePrivB64));
  const shared = c.sharedSecret(hubPrivB64, phonePub);
  const phoneNonce = bytes('phone-nonce', 16), hubNonce = bytes('hub-nonce', 16);
  const keys = c.sessionKeys(shared, phoneNonce, hubNonce); // the hub's view: send = hub->phone
  const pairKey = c.hkdf(shared, phoneNonce, c.INFO_PAIR, 32);
  const pairBody = JSON.stringify({ code: 'pairing-code-123', name: 'iPhone' });
  const hubChannel = c.channel(keys);
  const frames = [{ t: 'ready', device: 'dev1' }, { t: 'chats', list: [] }].map((m) => ({ obj: m, frame: hubChannel.wrap(m) }));
  return {
    about: 'Made by test/remote-vectors.make.js from remote/crypto.js. Hex unless named b64.',
    x25519: { hubPriv: hex(hubPriv), hubPub: hex(hubPub), phonePriv: hex(phonePriv), phonePub: hex(phonePub), shared: hex(shared) },
    hkdf: [0, 7, 32].map((saltLen) => { const ikm = bytes(`ikm${saltLen}`, 32), salt = bytes(`salt${saltLen}`, saltLen), info = Buffer.from('faustian test'); return { ikm: hex(ikm), salt: hex(salt), info: hex(info), length: 64, okm: hex(c.hkdf(ikm, salt, info, 64)) }; }),
    aead: [0, 1, 64, 300].map((n) => { const key = bytes(`key${n}`, 32), nonce = c.nonceOf(n), plain = bytes(`plain${n}`, n); return { key: hex(key), nonce: hex(nonce), plain: hex(plain), sealed: hex(c.seal(key, nonce, plain)) }; }),
    session: { phoneNonce: hex(phoneNonce), hubNonce: hex(hubNonce), phoneToHub: hex(keys.receive), hubToPhone: hex(keys.send) },
    pairing: { key: hex(pairKey), body: pairBody, box: hex(c.seal(pairKey, Buffer.alloc(12), Buffer.from(pairBody))) },
    hubFrames: frames,
    compareCode: c.compareCode(hubPub, phonePub),
    fingerprintB64: c.fingerprint(hubPub),
  };
}

if (require.main === module) {
  fs.writeFileSync(path.join(__dirname, 'remote-vectors.json'), JSON.stringify(make(), null, 2) + '\n');
  console.log('wrote test/remote-vectors.json');
}
module.exports = { make };
