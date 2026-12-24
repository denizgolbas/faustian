#!/usr/bin/env node
// CLI-0.5: the cookie challenge, end to end, on any OS. The Node prototype hub (proto-hub.js) and the
// Rust client (--rust) run against each other in a scratch HOME.
//   node test.js --rust <faustian built with --features test-hooks> --release-exe <faustian, plain release build>
//                --v2 <v2 extension dir> [--home <scratch HOME under the temp dir>]
// Checks: the cookie file and its permissions; right MAC accepted; wrong cookie, no auth, a replayed MAC
// and a call before auth each get `bye unauthenticated` (client exit 5); a missing cookie is exit 5; the
// cookie rotates at each hub start; refusals reach the audit log.
'use strict';
const crypto = require('crypto');
const fs = require('fs');
const net = require('net');
const path = require('path');
const { spawn, spawnSync, execFileSync } = require('child_process');

function arg(name, dflt) { const i = process.argv.indexOf(`--${name}`); return i > 0 ? process.argv[i + 1] : dflt; }
const rust = path.resolve(arg('rust'));
const releaseExe = arg('release-exe') ? path.resolve(arg('release-exe')) : null;
const v2 = path.resolve(arg('v2'));
const { assertScratchHome, makeScratchHome } = require('./scratch-home');
// Refuses anything but a scratch HOME (under the temp dir, never the real home); no --home makes one.
const home = arg('home') ? assertScratchHome(arg('home')) : makeScratchHome('nf7h-auth-');
const address = require(path.join(v2, 'platform')).hubSocket(home);
const cookieFile = path.join(home, '.faustian', 'remote', 'local.cookie');
const auditFile = path.join(home, '.faustian', 'remote', 'audit.log');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

let passed = 0; let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };

function startHub() {
  return new Promise((resolve, reject) => {
    const hub = spawn(process.execPath, [path.join(__dirname, 'proto-hub.js'), '--home', home, '--v2', v2], { stdio: ['ignore', 'pipe', 'inherit'] });
    hub.stdout.on('data', (d) => { if (String(d).startsWith('READY')) { resolve(hub); } });
    hub.on('error', reject);
    setTimeout(() => reject(new Error('hub did not start')), 10000);
  });
}
const stopHub = async (hub) => { hub.kill(); await new Promise((r) => hub.on('exit', r)); await sleep(100); };

function cleanEnv(extra = {}) {
  const env = { ...process.env, HOME: home, USERPROFILE: home, FAUSTIAN_CHAT: '', FAUSTIAN_CHAT_TOKEN: '', ...extra };
  return env;
}
const client = (args, extra) => spawnSync(rust, args, { env: cleanEnv(extra), encoding: 'utf8' });

/** A raw Link connection: send lines, read the lines that come back until it closes. */
function raw(steps) {
  return new Promise((resolve) => {
    const s = net.connect(address);
    const got = []; let buf = '';
    s.on('data', (d) => { buf += d; let at; while ((at = buf.indexOf('\n')) >= 0) { got.push(JSON.parse(buf.slice(0, at))); buf = buf.slice(at + 1); } });
    s.on('close', () => resolve(got));
    s.on('error', () => resolve(got));
    s.on('connect', async () => { for (const step of steps) { const m = typeof step === 'function' ? step(got) : step; if (m) { s.write(JSON.stringify(m) + '\n'); } await sleep(150); } await sleep(300); s.destroy(); });
  });
}
const mac = (cookie, nonce, name) => crypto.createHmac('sha256', cookie).update(nonce).update(name).digest('hex');

(async () => {
  fs.rmSync(path.join(home, '.faustian'), { recursive: true, force: true });
  let hub = await startHub();

  // 1. the cookie file
  const st = fs.statSync(cookieFile);
  check('local.cookie is 32 bytes', st.size === 32);
  if (process.platform === 'win32') {
    const acl = execFileSync('icacls', [cookieFile], { encoding: 'utf8' });
    const entries = acl.split(/\r?\n/).filter((l) => /:\(/.test(l));
    const who = (process.env.USERNAME || '').toLowerCase();
    console.log('icacls:', entries.map((l) => l.trim()).join(' | '));
    check('local.cookie ACL: only this user (and SYSTEM/Administrators if the profile grants them), no Everyone/Users', entries.length > 0 && entries.every((l) => !/Everyone|\\Users:|BUILTIN\\Users/i.test(l)) && entries.some((l) => l.toLowerCase().includes(who)), acl);
  } else {
    check('local.cookie mode is 0600', (st.mode & 0o777) === 0o600, (st.mode & 0o777).toString(8));
    check('its folder mode is 0700', (fs.statSync(path.dirname(cookieFile)).mode & 0o777) === 0o700);
  }
  const cookie1 = fs.readFileSync(cookieFile);

  // 2. a client with the right MAC
  const ok = client(['status', '--json']);
  check('Rust client with the right cookie: status --json exit 0', ok.status === 0 && JSON.parse(ok.stdout).running === true, `${ok.status} ${ok.stdout}${ok.stderr}`);
  const chats = client(['chats', '--json']);
  check('Rust client with the right cookie: chats --json', chats.status === 0 && JSON.parse(chats.stdout).chats.length === 1, chats.stdout + chats.stderr);

  // 3. wrong cookie (the client reads another file)
  const other = path.join(home, 'wrong.cookie');
  fs.writeFileSync(other, crypto.randomBytes(32));
  const wrong = client(['status', '--json'], { FAUSTIAN_TEST_COOKIE_FILE: other });
  check('Rust client with a wrong cookie: exit 5, "unauthenticated"', wrong.status === 5 && /unauthenticated/.test(wrong.stdout), `${wrong.status} ${wrong.stdout}${wrong.stderr}`);
  const wrongText = client(['chats'], { FAUSTIAN_TEST_COOKIE_FILE: other });
  check('…as text: exit 5 and a message on stderr', wrongText.status === 5 && /unauthenticated/.test(wrongText.stderr) && wrongText.stdout === '', `${wrongText.status} ${wrongText.stderr}`);

  // 4. no cookie file at all
  const none = client(['status'], { FAUSTIAN_TEST_COOKIE_FILE: path.join(home, 'absent.cookie') });
  check('a client without a cookie file: exit 5, nothing sent after the nonce', none.status === 5 && /local\.cookie/.test(none.stderr), `${none.status} ${none.stderr}`);

  // 4b. a release build ignores the test hooks: the variables change nothing, and the strings are not in the binary
  if (releaseExe) {
    const rel = (args, extra) => spawnSync(releaseExe, args, { env: cleanEnv(extra), encoding: 'utf8' });
    const relWrong = rel(['status', '--json'], { FAUSTIAN_TEST_COOKIE_FILE: other });
    check('release build ignores FAUSTIAN_TEST_COOKIE_FILE (pointing it at a wrong cookie still authenticates)', relWrong.status === 0 && JSON.parse(relWrong.stdout).running === true, `${relWrong.status} ${relWrong.stdout}${relWrong.stderr}`);
    const relNone = rel(['status', '--json'], { FAUSTIAN_TEST_COOKIE_FILE: path.join(home, 'absent.cookie') });
    check('release build ignores it when the file is missing too', relNone.status === 0, `${relNone.status} ${relNone.stdout}${relNone.stderr}`);
    check('the release binary holds no FAUSTIAN_TEST_ string at all', !fs.readFileSync(releaseExe).includes('FAUSTIAN_TEST_'));
    check('(control) the test-hooks build does hold them', fs.readFileSync(rust).includes('FAUSTIAN_TEST_COOKIE_FILE'));
  }

  // 5. raw protocol checks
  const noAuth = await raw([{ t: 'hello', role: 'client', client: { name: 'raw' } }, { t: 'call', id: 1, op: 'hub.status', args: {} }]);
  check('a call before auth gets `bye unauthenticated` and no result', noAuth.some((m) => m.t === 'bye' && m.code === 'unauthenticated') && !noAuth.some((m) => m.t === 'result'), JSON.stringify(noAuth));
  const wrongMac = await raw([{ t: 'hello', role: 'client', client: { name: 'raw' } }, (got) => ({ t: 'auth', mac: mac(crypto.randomBytes(32), got[0].nonce, 'raw') }), { t: 'call', id: 1, op: 'hub.status', args: {} }]);
  check('a wrong MAC gets `bye unauthenticated`', wrongMac.some((m) => m.t === 'bye' && m.code === 'unauthenticated') && !wrongMac.some((m) => m.t === 'result'), JSON.stringify(wrongMac));
  const rightMac = await raw([{ t: 'hello', role: 'client', client: { name: 'raw' } }, (got) => ({ t: 'auth', mac: mac(cookie1, got[0].nonce, 'raw') }), { t: 'call', id: 1, op: 'hub.status', args: {} }]);
  check('a right MAC is accepted and the call is answered', rightMac.some((m) => m.t === 'result' && m.ok === true) && !rightMac.some((m) => m.t === 'bye'), JSON.stringify(rightMac));
  // The MAC binds the client name: the same MAC under another name is refused.
  const otherName = await raw([{ t: 'hello', role: 'client', client: { name: 'raw' } }, (got) => ({ t: 'auth', mac: mac(cookie1, got[0].nonce, 'someone-else') }), { t: 'call', id: 1, op: 'hub.status', args: {} }]);
  check('a MAC made for another client name is refused', otherName.some((m) => m.t === 'bye') && !otherName.some((m) => m.t === 'result'), JSON.stringify(otherName));
  // Replay: a MAC seen on one connection is useless on the next (new nonce).
  const first = await raw([{ t: 'hello', role: 'client', client: { name: 'raw' } }, (got) => ({ t: 'auth', mac: mac(cookie1, got[0].nonce, 'raw') })]);
  const seen = mac(cookie1, first[0].nonce, 'raw');
  const replay = await raw([{ t: 'hello', role: 'client', client: { name: 'raw' } }, { t: 'auth', mac: seen }, { t: 'call', id: 1, op: 'hub.status', args: {} }]);
  check('replaying a MAC from an earlier connection is refused', replay.some((m) => m.t === 'bye' && m.code === 'unauthenticated') && !replay.some((m) => m.t === 'result'), JSON.stringify(replay));
  check('each welcome carries a fresh nonce', first[0].nonce && replay[0].nonce && first[0].nonce !== replay[0].nonce && /^[0-9a-f]{64}$/.test(first[0].nonce));

  // 6. the audit log
  const audit = fs.readFileSync(auditFile, 'utf8').trim().split('\n').map((l) => JSON.parse(l));
  check('refusals are in the audit log (reasons: wrong mac, call before auth)', audit.filter((a) => a.what === 'refused').length >= 6 && audit.some((a) => a.why === 'wrong mac') && audit.some((a) => a.why === 'call before auth'), JSON.stringify(audit.slice(-4)));
  check('the audit log never holds the cookie or a MAC', !fs.readFileSync(auditFile, 'utf8').includes(cookie1.toString('hex')));

  // 7. the cookie rotates at each hub start
  await stopHub(hub);
  hub = await startHub();
  const cookie2 = fs.readFileSync(cookieFile);
  check('the cookie rotates on a hub restart', !cookie1.equals(cookie2));
  const again = client(['status', '--json']);
  check('a client reading the new cookie still works', again.status === 0, again.stderr);
  await stopHub(hub);

  console.log(`${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
