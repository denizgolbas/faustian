#!/usr/bin/env node
// CLI-0.1 harness: starts a hub in a scratch HOME and joins it with one fake window that owns a fixed
// list of chats, so `chats.list` and `hub.status` have something to say. Prints "READY <sock>" and
// stays up until killed.
//
//   node serve.js --home <dir> [--hub node|sea|<path to faustiand>] [--v2 <v2 extension dir>]
//
// --hub node (default): `node <v2>/remote/hub.js`, the code the SEA bundles.
// --hub sea|<path>: the packaged Node SEA hub from spikes/nbhdjh/sea (build.sh).
'use strict';
const fs = require('fs');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

function arg(name, dflt) { const i = process.argv.indexOf(`--${name}`); return i > 0 ? process.argv[i + 1] : dflt; }
const home = path.resolve(arg('home'));
const hubKind = arg('hub', 'node');
const v2 = path.resolve(arg('v2', path.join(__dirname, '..', '..', '..', 'v2', 'extension')));

fs.mkdirSync(path.join(home, '.faustian', 'remote'), { recursive: true, mode: 0o700 });
const sockOf = (h) => require(path.join(v2, 'platform')).hubSocket(h);
const SOCK = sockOf(home);

const chat = (id, nickname, state, extra = {}) => ({ id, nickname, tool: 'claude', toolName: 'Claude Code', accountLabel: 'Work', cwd: '/p/proj', project: 'proj', title: `about ${nickname}`, state, autoApprove: false, options: [], ...extra });
// Turkish nicknames on purpose: the Windows checks need non-ASCII text through the pipe and the console.
const CHATS = [
  chat('c1', 'Deli Recep', 'idle'),
  chat('c2', 'Şaşkın Ayşe', 'running', { title: 'Çalışıyor: öğle yemeği' }),
  chat('c3', 'Bekleyen Can', 'permission', { autoApprove: true, project: '', cwd: path.join(home, 'work') }),
];

const env = { ...process.env, HOME: home, USERPROFILE: home, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '0' };
let cmd; let args;
if (hubKind === 'node') { cmd = process.execPath; args = [path.join(v2, 'remote', 'hub.js')]; }
else {
  // SEA_DIR holds build.sh's output: Faustian.app/… on macOS, faustian/bin/faustiand(.exe) elsewhere.
  const seaDir = process.env.SEA_DIR || '/tmp/nf7/sea';
  const seaBin = process.platform === 'darwin' ? path.join(seaDir, 'Faustian.app/Contents/Resources/bin/faustiand') : path.join(seaDir, 'faustian', 'bin', process.platform === 'win32' ? 'faustiand.exe' : 'faustiand');
  cmd = hubKind === 'sea' ? seaBin : hubKind; args = [];
}
const hub = spawn(cmd, args, { env, stdio: ['ignore', 'inherit', 'inherit'] });
hub.on('exit', (code) => { console.error(`hub exited ${code}`); process.exit(1); });
process.on('SIGTERM', () => { hub.kill(); process.exit(0); });
process.on('SIGINT', () => { hub.kill(); process.exit(0); });

function joinWindow(tries = 0) {
  const s = net.connect(SOCK);
  s.on('error', () => { if (tries < 400) { setTimeout(() => joinWindow(tries + 1), 25); } else { console.error('hub socket never came up'); process.exit(1); } });
  s.on('connect', () => {
    const send = (m) => s.write(JSON.stringify(m) + '\n');
    send({ t: 'hello', role: 'window', label: 'One' });
    send({ t: 'chats', list: CHATS });
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { console.log(`READY ${SOCK}`); }
        if (m.t === 'request') { send({ t: 'reply', id: m.id, ok: false, error: 'unknown request' }); }
      }
    });
  });
}
joinWindow();
