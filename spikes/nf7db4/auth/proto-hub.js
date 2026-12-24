#!/usr/bin/env node
// CLI-0.5: a Link hub prototype with the cookie challenge. It speaks enough of the protocol for the
// Rust client: hello -> welcome{nonce} -> auth{mac} -> call hub.status / chats.list -> result.
// Any call before a valid auth, a wrong MAC, or a late/absent auth ends with {t:"bye",code:"unauthenticated"}
// and a closed connection; every refusal is appended to <home>/.faustian/remote/audit.log.
//
//   node proto-hub.js --home <HOME> [--v2 <v2 extension dir>]   prints "READY <address>" and stays up
'use strict';
const fs = require('fs');
const net = require('net');
const path = require('path');
const { gate } = require('./link-auth');

function arg(name, dflt) { const i = process.argv.indexOf(`--${name}`); return i > 0 ? process.argv[i + 1] : dflt; }
const home = require('./scratch-home').assertScratchHome(arg('home'));
const v2 = arg('v2') && path.resolve(arg('v2'));
// Same address v2's hub uses (a Unix socket in the data folder, or the named pipe on Windows).
const address = v2 ? require(path.join(v2, 'platform')).hubSocket(home) : path.join(home, '.faustian', 'remote', 'hub.sock');
const g = gate(home);
g.rotate();
const audit = path.join(home, '.faustian', 'remote', 'audit.log');
const log = (what, extra) => fs.appendFileSync(audit, JSON.stringify({ at: new Date().toISOString(), what, ...extra }) + '\n');

const CHATS = [{ key: 'w:c1', window: 'w', windowLabel: 'One', nickname: 'Deli Recep', tool: 'claude', toolName: 'Claude Code', account: 'Work', folder: '/p/proj', project: 'proj', title: 'about the tests', state: 'idle', waitingPermission: false, autoApprove: false, options: [], lastActivity: 0 }];

const server = net.createServer((conn) => {
  let buf = ''; let nonce = null; let name = ''; let authed = false;
  const send = (m) => { try { conn.write(JSON.stringify(m) + '\n'); } catch { /* gone */ } };
  const refuse = (why) => { log('refused', { why, client: name }); send({ t: 'bye', code: 'unauthenticated', error: 'unauthenticated: the local cookie did not match' }); conn.end(); };
  const timer = setTimeout(() => { if (!authed) { refuse('no auth in time'); } }, 5000);
  conn.on('data', (d) => {
    buf += d;
    let at;
    while ((at = buf.indexOf('\n')) >= 0) {
      let m; try { m = JSON.parse(buf.slice(0, at)); } catch { buf = buf.slice(at + 1); continue; }
      buf = buf.slice(at + 1);
      if (m.t === 'hello' && !nonce) {
        name = String((m.client && m.client.name) || 'client').slice(0, 60);
        nonce = g.nonce();
        send({ t: 'welcome', protocol: 3, client: 'x', epoch: 1, nonce });
      } else if (m.t === 'auth' && nonce && !authed) {
        if (!g.verify(nonce, name, m.mac)) { clearTimeout(timer); return refuse('wrong mac'); }
        authed = true; clearTimeout(timer); log('accepted', { client: name });
      } else if (m.t === 'call') {
        if (!authed) { clearTimeout(timer); return refuse('call before auth'); }
        if (m.op === 'hub.status') { send({ t: 'result', id: m.id, ok: true, data: { protocol: 3, phone: false, windows: [{ id: 'w', label: 'One', chats: CHATS.length }] } }); }
        else if (m.op === 'chats.list') { send({ t: 'result', id: m.id, ok: true, data: CHATS }); }
        else { send({ t: 'result', id: m.id, ok: false, error: `unknown operation: ${m.op}` }); }
      } else if (!authed) { clearTimeout(timer); return refuse('message before auth'); }
    }
  });
  conn.on('error', () => {});
  conn.on('close', () => clearTimeout(timer));
});
try { fs.rmSync(address, { force: true }); } catch { /* a pipe has no file */ }
server.listen(address, () => { console.log(`READY ${address}`); });
