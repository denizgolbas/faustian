// The handshake between two computers (version 2; docs/plans/multi-machine.md, Transport). A
// phone's handshake derives its keys from the two long-term keys only; a link between computers
// lasts months, so this one adds a fresh key per connection (forward secrecy) and a proof from each
// side before anything else (the Noise KK pattern, by hand):
//
//   caller → target   { v: 2, t: 'mhello', link, n: nonce, e: ephemeral public key }
//   target → caller   { t: 'mhello', n, e }
//   both              { t: 'confirm', m: HMAC(own confirmation key, transcript) }
//
// The session keys come from HKDF over the four X25519 secrets (static-static, ephemeral-ephemeral
// and both mixed ones), salted with the transcript (both static keys, both ephemeral keys, both
// nonces). A recorded session replayed later meets a new nonce and a new ephemeral key and fails
// its confirmation; a wrong static key on either side does too. The frames after it are the same
// `channel` as the phone's (remote/crypto.js), so replays and reordering are refused the same way.
const crypto = require('crypto');
const c = require('./crypto');

const VERSION = 2;
const INFO = Buffer.from('faustian-machine-2 keys');
const LABEL = Buffer.from('faustian-machine-2');

/** One side's fresh part of a handshake: an ephemeral key pair and a nonce. */
function fresh() { return { eph: c.newKeyPair(), nonce: crypto.randomBytes(16) }; }

/** The transcript every key and proof is bound to: who is who, and this connection's fresh parts. */
function transcript({ callerStatic, targetStatic, callerEph, targetEph, callerNonce, targetNonce }) {
  return crypto.createHash('sha256').update(Buffer.concat([LABEL, ...[callerStatic, targetStatic, callerEph, targetEph, callerNonce, targetNonce].map((x) => Buffer.from(x))])).digest();
}

/**
 * The keys of one connection, for either side.
 * @param {{caller: boolean, myStaticPriv: string, myEphPriv: string, theirStatic: Buffer, theirEph: Buffer,
 *          myStatic: Buffer, myEph: Buffer, myNonce: Buffer, theirNonce: Buffer}} p
 * @returns {{channelKeys: {send: Buffer, receive: Buffer}, mine: Buffer, theirs: Buffer, th: Buffer}}
 *   `mine` is this side's confirmation, `theirs` the one expected from the other side.
 */
function derive(p) {
  for (const k of [p.theirStatic, p.theirEph]) { if (!k || k.length !== 32) { throw new Error('bad key'); } }
  for (const n of [p.myNonce, p.theirNonce]) { if (!n || n.length !== 16) { throw new Error('bad nonce'); } }
  const side = p.caller
    ? { callerStatic: p.myStatic, targetStatic: p.theirStatic, callerEph: p.myEph, targetEph: p.theirEph, callerNonce: p.myNonce, targetNonce: p.theirNonce }
    : { callerStatic: p.theirStatic, targetStatic: p.myStatic, callerEph: p.theirEph, targetEph: p.myEph, callerNonce: p.theirNonce, targetNonce: p.myNonce };
  const th = transcript(side);
  const ss = c.sharedSecret(p.myStaticPriv, p.theirStatic);
  const ee = c.sharedSecret(p.myEphPriv, p.theirEph);
  // es: the caller's ephemeral with the target's static; se: the caller's static with the target's ephemeral.
  const es = p.caller ? c.sharedSecret(p.myEphPriv, p.theirStatic) : c.sharedSecret(p.myStaticPriv, p.theirEph);
  const se = p.caller ? c.sharedSecret(p.myStaticPriv, p.theirEph) : c.sharedSecret(p.myEphPriv, p.theirStatic);
  const okm = c.hkdf(Buffer.concat([ss, ee, es, se]), th, INFO, 128);
  const callerToTarget = okm.subarray(0, 32), targetToCaller = okm.subarray(32, 64);
  const confirmCaller = crypto.createHmac('sha256', okm.subarray(64, 96)).update(th).digest();
  const confirmTarget = crypto.createHmac('sha256', okm.subarray(96, 128)).update(th).digest();
  return {
    th,
    channelKeys: p.caller ? { send: Buffer.from(callerToTarget), receive: Buffer.from(targetToCaller) } : { send: Buffer.from(targetToCaller), receive: Buffer.from(callerToTarget) },
    mine: p.caller ? confirmCaller : confirmTarget,
    theirs: p.caller ? confirmTarget : confirmCaller,
  };
}

/** Whether a confirmation sent by the other side is the one expected (in constant time). */
function confirmed(expected, given) {
  const got = c.unb64(String(given || ''));
  return got.length === expected.length && crypto.timingSafeEqual(got, expected);
}

/** A pairing request's sealed body: only the holder of the target's key can open it (as the phone's). */
function sealPairing(callerPriv, targetPub, nonce, body) {
  const key = c.hkdf(c.sharedSecret(callerPriv, targetPub), nonce, c.INFO_PAIR, 32);
  return c.seal(key, Buffer.alloc(12), Buffer.from(JSON.stringify(body)));
}

module.exports = { VERSION, fresh, derive, confirmed, sealPairing, transcript };
