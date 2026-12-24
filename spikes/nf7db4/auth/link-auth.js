// CLI-0.5: the local identity cookie and the nonce challenge of plan/11 §6.1, as a module the Node hub
// can take over (it uses only `crypto`, `fs` and `child_process`).
//
//   hub start:   const gate = require('./link-auth').gate(home);  gate.rotate();   // new local.cookie
//   on hello:    const nonce = gate.nonce();   send welcome{…, nonce}
//   on auth:     gate.verify(nonce, clientName, msg.mac)  -> true | false   (constant time)
//
// mac = hex(HMAC-SHA256(cookie, nonce || client.name)); nonce = 32 random bytes as 64 hex characters;
// cookie = 32 random bytes in <home>/.faustian/remote/local.cookie, 0600 in a 0700 folder (Unix), or an
// ACL for the current user only (Windows: inheritance removed, one grant).
'use strict';
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

function gate(home) {
  const dir = path.join(home, '.faustian', 'remote');
  const file = path.join(dir, 'local.cookie');
  let cookie = null;

  function restrict(target, isDir) {
    if (process.platform !== 'win32') { fs.chmodSync(target, isDir ? 0o700 : 0o600); return; }
    // Windows: drop inherited rights, then grant the current user alone (SYSTEM keeps access by design,
    // as it does to the whole profile; Everyone and Users are gone).
    const who = `${process.env.USERDOMAIN ? process.env.USERDOMAIN + '\\' : ''}${process.env.USERNAME}`;
    execFileSync('icacls', [target, '/inheritance:r', '/grant:r', `${who}:${isDir ? '(OI)(CI)F' : 'F'}`], { stdio: 'ignore' });
  }

  return {
    file,
    /** A fresh cookie at each hub start. The file is created 0600 from the first byte (no wide window). */
    rotate() {
      fs.mkdirSync(dir, { recursive: true, mode: 0o700 });
      restrict(dir, true);
      cookie = crypto.randomBytes(32);
      const tmp = `${file}.${process.pid}.tmp`;
      fs.writeFileSync(tmp, cookie, { mode: 0o600 });
      restrict(tmp, false);
      fs.renameSync(tmp, file);
      return cookie;
    },
    nonce: () => crypto.randomBytes(32).toString('hex'),
    mac: (nonce, name) => crypto.createHmac('sha256', cookie).update(nonce).update(name).digest('hex'),
    verify(nonce, name, mac) {
      if (!cookie || typeof mac !== 'string' || !/^[0-9a-f]{64}$/.test(mac)) { return false; }
      const want = crypto.createHmac('sha256', cookie).update(nonce).update(String(name)).digest();
      return crypto.timingSafeEqual(want, Buffer.from(mac, 'hex'));
    },
  };
}

module.exports = { gate };
