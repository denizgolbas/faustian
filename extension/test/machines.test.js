// Faustian across computers, the parts that need no hub: the WebSocket client against the server,
// grants of every operation for every level, handles with a computer prefix, the outbox, kept
// events, the file rules, the mDNS tag. Run: node test/machines.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const http = require('http');
const net = require('net');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : typeof extra === 'string' ? extra : JSON.stringify(extra))); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function wsTests() {
  const ws = require('../remote/ws');
  const got = [];
  const server = http.createServer((req, res) => { res.writeHead(404); res.end(); });
  server.on('upgrade', (req, socket) => {
    const conn = ws.accept(req, socket);
    conn.on('message', (m) => { got.push(m); conn.send(`echo:${m.length}`); });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const url = `http://127.0.0.1:${server.address().port}`;
  const client = await ws.connect(url);
  const back = [];
  client.on('message', (m) => back.push(m));
  client.send('hello ğüş');
  const big = 'x'.repeat(200000);
  client.send(big);
  client.send('in three parts, each a fragment', 3);
  await sleep(300);
  check('ws client: the server reads a masked text message', got[0] === 'hello ğüş', got[0]);
  check('ws client: a long message (64-bit length) arrives whole', got[1] === big);
  check('ws client: a fragmented message is put back together', got[2] === 'in three parts, each a fragment', got[2]);
  check('ws client: the server\'s unmasked answers are read', back.length === 3 && back[1] === 'echo:200000', back);
  // A server that sends masked frames, or a client that sends unmasked ones, is cut off.
  const raw = await new Promise((resolve) => {
    const s = net.connect(server.address().port, '127.0.0.1', () => {
      s.write('GET /ws HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n');
      setTimeout(() => { s.write(Buffer.from([0x81, 0x02, 0x68, 0x69])); }, 100);
    });
    let closed = false;
    s.on('data', () => {});
    s.on('end', () => { closed = true; });
    s.on('close', () => { closed = true; });
    setTimeout(() => resolve(closed), 600);
  });
  check('ws server: an unmasked frame from a client closes the connection', raw === true);
  // A plain HTTP server that does not switch protocols.
  const plain = http.createServer((req, res) => { res.writeHead(404); res.end(); });
  await new Promise((r) => plain.listen(0, '127.0.0.1', r));
  let plainRefused = null;
  try { await ws.connect(`http://127.0.0.1:${plain.address().port}`, { timeout: 2000 }); } catch (err) { plainRefused = err; }
  check('ws client: a server that does not switch protocols is refused', plainRefused && /refused|not a WebSocket|hang up/i.test(plainRefused.message), plainRefused && plainRefused.message);
  let badUrl = null;
  try { await ws.connect('ftp://x'); } catch (err) { badUrl = err; }
  check('ws client: an address that is not http(s) or ws(s) is refused', badUrl && /bad address/.test(badUrl.message));
  client.close();
  server.close();
  plain.close();
}

/** Every operation another computer may ask for, at every level: the target's table. */
function grantTests() {
  const g = require('../link/machines');
  const ops = require('../link/ops');
  const want = { see: ['chats.list', 'chat.read', 'chat.follow', 'chat.unfollow', 'projects.list', 'file.read', 'file.list', 'hub.status'], steer: ['chat.send', 'chat.stop', 'permission.answer', 'post', 'upload'], start: ['accounts.list', 'agent.start', 'folders'] };
  let all = true;
  for (const [need, names] of Object.entries(want)) {
    for (const op of names) {
      for (const level of g.LEVELS) {
        const ok = g.allows({ level }, op) === (g.rank(level) >= g.rank(need));
        if (!ok) { all = false; console.log('  wrong:', op, level); }
      }
    }
  }
  check('grants: every operation at every level (none, see, steer, start) as the plan\'s table says', all);
  check('grants: an operation not in the table is never allowed, even with start', !g.allows({ level: 'start' }, 'chat.autoApprove') && !g.allows({ level: 'start' }, 'chat.option') && !g.allows({ level: 'start' }, 'machine.setGrants'));
  check('grants: none allows nothing', Object.keys(g.OP_GRANT).every((op) => !g.allows({ level: 'none' }, op)));
  const cleaned = g.clean({ level: 'start', auto: true, accounts: ['acc-1', 7], folders: 'any', phones: true, extra: 1 });
  check('grants: a new link lets no agent across, mine or another\'s; nothing lets none', g.defaults('self').agents === false && g.defaults('other').agents === false && g.NOTHING.agents === false && !g.agentsAllowed(g.defaults('self')) && !g.agentsAllowed(undefined));
  check('grants: agents is turned on by itself, and kept when the level changes', g.agentsAllowed(g.clean({ agents: true }, g.defaults('self'))) && g.clean({ agents: true }, g.defaults('self')).level === 'steer' && g.clean({ level: 'start' }, g.clean({ agents: true })).agents === true && g.clean({ agents: 'yes' }).agents === false);
  check('grants: the accounts and their usage need start, not see or steer', !g.allows({ level: 'see' }, 'accounts.list') && !g.allows({ level: 'steer' }, 'accounts.list') && g.allows({ level: 'start' }, 'accounts.list'));
  check('grants: clean keeps known fields only, and never auto (set in the editor, phase 4)', cleaned.level === 'start' && !('auto' in cleaned) && !('extra' in cleaned) && cleaned.accounts.join() === 'acc-1' && cleaned.folders === 'any');
  check('grants: clean keeps the current level for an unknown one', g.clean({ level: 'root' }, { level: 'see' }).level === 'see');
  check('grants: a new link is Steer on my computer and gives nothing the other way', g.defaults('self').level === 'steer' && g.NOTHING.level === 'none');
  check('grants: accounts for starting agents', g.accountAllowed({ level: 'start', accounts: ['*'] }, 'x') && g.accountAllowed({ level: 'start', accounts: ['a'] }, 'a') && !g.accountAllowed({ level: 'start', accounts: ['a'] }, 'b') && !g.accountAllowed({ level: 'steer', accounts: ['*'] }, 'a'));
  check('routing: post, upload and folders go only through the window\'s requests, reply.wait stays here', !g.ROUTABLE.has('post') && !g.ROUTABLE.has('upload') && g.ROUTABLE.has('chat.send') && g.ROUTABLE.has('reply.wait'));
  const manage = [...g.MANAGE].filter((n) => n.startsWith('machine.') && n !== 'machine.grants').map((n) => ops.byName[n]);
  check('Link: pairing and managing computers is the terminal\'s (control), never an agent\'s, never an MCP tool', manage.length === 7 && manage.every((op) => op.grant === 'control' && op.agents === false && !op.tool));
  check('Link: no management operation takes `machine`, which would send it to that computer', manage.every((op) => !op.args.machine) && !g.ROUTABLE.has('machine.setGrants'));
}

/** Today's mDNS name: only a paired computer can work it out. */
function mdnsTests() {
  const mdns = require('../remote/mdns');
  const crypto = require('crypto');
  const pub = crypto.randomBytes(32);
  const other = crypto.randomBytes(32);
  const day = new Date('2026-12-20T10:00:00Z');
  const t1 = mdns.tag(pub, day);
  check('mdns: the name is 16 hex digits', /^[0-9a-f]{16}$/.test(t1), t1);
  check('mdns: the same key and day give the same name (base64 or bytes)', mdns.tag(pub.toString('base64'), new Date('2026-12-20T23:59:00Z')) === t1);
  check('mdns: it changes every day', mdns.tag(pub, new Date('2026-12-21T00:00:01Z')) !== t1);
  check('mdns: another computer\'s key gives another name', mdns.tag(other, day) !== t1);
  check('mdns: the name is not the key\'s fingerprint, nor in it', !pub.toString('hex').includes(t1) && !require('../remote/crypto').fingerprint(pub).includes(t1));
  check('mdns: a dns-sd browse line', mdns.parseBrowse(`10:00:01.123  Add        3   4 local.               _faustian._tcp.      ${t1}`) === t1 && mdns.parseBrowse('10:00:01.123  Rmv  0 4 local. _faustian._tcp. 0123456789abcdef') === null && mdns.parseBrowse('Add 3 4 local. _faustian._tcp. Deniz MacBook') === null);
  const r = mdns.parseResolve(`10:00:01.500  ${t1}._faustian._tcp.local. can be reached at desktop.local.:47321 (interface 4)`);
  check('mdns: a dns-sd resolve line', r && r.host === 'desktop.local' && r.port === 47321, r);
  const a = mdns.parseAvahi(`=;eth0;IPv4;${t1};_faustian._tcp;local;desktop.local;192.168.1.20;47321;`);
  check('mdns: an avahi line', a && a.name === t1 && a.host === '192.168.1.20' && a.port === 47321, a);
  check('mdns: avahi lines of other services or names are skipped', mdns.parseAvahi('=;eth0;IPv4;printer;_ipp._tcp;local;p.local;192.168.1.9;631;') === null && mdns.parseAvahi('+;eth0;IPv4;abc;_faustian._tcp;local') === null);
}

async function main() {
  grantTests();
  mdnsTests();
  await wsTests();
  console.log(`\nmachines: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

module.exports = { check };
if (require.main === module) { main().catch((err) => { console.error(err); process.exit(1); }); }
