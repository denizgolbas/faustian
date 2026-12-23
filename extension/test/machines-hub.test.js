// Faustian across computers, end to end: two real hubs on this computer (two scratch homes, two
// sockets), linked over 127.0.0.1. Pairing with both screens, seeing and following the other
// computer's chats, steering them within the grants, revoking both ways, access expiry, and what
// travels on the wire (ciphertext only; a recorded session replayed later is refused).
// Run: node test/machines-hub.test.js
const fs = require('fs');
const net = require('net');
const path = require('path');
const { sleep, until, check, counts, computer, window, chat, pair } = require('./machines-fakes');
const link = require('../link/client');

const SECRET = 'SECRET-NICK-5521';

/** A TCP proxy that records both directions, for the ciphertext and replay checks. */
function recorder(port) {
  const rec = { toTarget: [], toCaller: [] };
  const server = net.createServer((client) => {
    const up = net.connect(port, '127.0.0.1');
    const firstToTarget = [];
    client.on('data', (d) => { firstToTarget.push(d); rec.toTarget.push(d); up.write(d); });
    up.on('data', (d) => { rec.toCaller.push(d); client.write(d); });
    client.on('close', () => up.destroy());
    up.on('close', () => client.destroy());
    client.on('error', () => {}); up.on('error', () => {});
  });
  return new Promise((r) => server.listen(0, '127.0.0.1', () => { rec.port = server.address().port; rec.server = server; r(rec); }));
}

async function main() {
  const A = await computer('Laptop');
  const B = await computer('Desktop');
  process.on('exit', () => { A.clean(); B.clean(); });
  const wa = await window(A, 'LaptopWin', [chat('a1', 'Deli Recep')]);
  const wb = await window(B, 'DesktopWin', [chat('b1', 'Varyemez Temel', { title: `Release ${SECRET}`, items: [{ id: 'i1', kind: 'user', text: 'hello' }] }), chat('b2', 'Uzun Hasan', { state: 'permission' })]);
  await wa.machine('settings', { settings: { name: 'Laptop' } });
  await wb.machine('settings', { settings: { name: 'Desktop' } });

  // ---- pairing
  // Nothing accepted yet: a made-up link is refused.
  const bogus = await wa.machine('add', { link: 'faustian-pair:http%3A%2F%2F127.0.0.1%3A1#c=x&h=y' });
  check('a link to nowhere fails', !bogus.ok, bogus);
  // The desktop says no: no link on either side.
  wb.pairAnswer = false;
  const no = await pair(wa, wb);
  check('pairing needs the target\'s yes', no.accepted.ok && !no.added.ok && /said no|refused/i.test(no.added.error), no.added);
  check('the target asked with the compare code', wb.asked.length === 1 && /^\d{6}$/.test(wb.asked[0].compare) && wb.asked[0].side === 'target' && wb.asked[0].name === 'Laptop', wb.asked);
  check('the caller asked too, with the same code', wa.asked.length === 1 && wa.asked[0].compare === wb.asked[0].compare && wa.asked[0].side === 'caller', wa.asked);
  const noList = await wa.machine('list');
  check('a refused pairing leaves no link', noList.data.list.length === 0 && (await wb.machine('list')).data.list.length === 0);
  // The same link again: used already.
  const reused = await wa.machine('add', { link: no.link });
  check('a pairing link used once is refused', !reused.ok && /used already|expired|wrong/.test(reused.error), reused);
  // The laptop says no.
  wb.pairAnswer = true;
  wa.pairAnswer = false;
  const no2 = await pair(wa, wb);
  check('pairing needs the caller\'s yes too', !no2.added.ok && (await wb.machine('list')).data.list.length === 0, no2.added);
  wa.pairAnswer = true;
  // Both say yes.
  const yes = await pair(wa, wb);
  check('both confirm: paired', yes.added.ok && yes.added.data.name === 'Desktop', yes.added);
  check('the pairing link has the hub\'s fingerprint and a one-time code', /^faustian-pair:http%3A%2F%2F127\.0\.0\.1%3A\d+#c=[\w-]{20,}&h=[\w-]{20,}$/.test(yes.link), yes.link);
  await until(async () => (await wa.machine('list')).data.list.some((l) => l.online) && (await wb.machine('list')).data.list.some((l) => l.online));
  const la = (await wa.machine('list')).data.list;
  const lb = (await wb.machine('list')).data.list;
  check('the link is on both sides, online', la.length === 1 && lb.length === 1 && la[0].online && lb[0].online && la[0].id === lb[0].id, [la, lb]);
  check('the desktop gives the laptop Steer by default; the laptop gives the desktop nothing', lb[0].grants.level === 'steer' && la[0].grants.level === 'none' && la[0].theirGrants.level === 'steer', [la[0].grants, lb[0].grants]);
  check('machines.json is owner-only and holds no private key', (() => { const f = path.join(B.home, '.faustian', 'remote', 'machines.json'); const t = fs.readFileSync(f, 'utf8'); return !/priv/.test(t) && (process.platform === 'win32' || (fs.statSync(f).mode & 0o077) === 0); })());
  const id = la[0].id;
  // An expired link: a short-lived pairing.
  check('the link is a computer of mine', lb[0].owner === 'self' && la[0].owner === 'self');

  // ---- seeing
  await until(async () => (await wa.machine('list')).data.list[0].chats.length === 2);
  const seen = (await wa.machine('list')).data.list[0].chats;
  check('the laptop sees the desktop\'s chats under it', seen.length === 2 && seen.every((x) => x.key.startsWith(`${id}:`) && x.machine.name === 'Desktop'), seen);
  const keyB1 = `${wb.id}:b1`;
  // A Link client on the laptop: the desktop's chats by machine, and by a handle with its prefix.
  const cli = link.connect({ name: 'test-cli', reconnect: false, socket: A.sock });
  const listed = await cli.call('chats.list', { machine: 'desktop' });
  check('chats.list with machine', listed.length === 2 && listed[0].key.startsWith(`${id}:`) && listed[0].machine.name === 'Desktop', listed);
  const all = await cli.call('chats.list', { machine: '*' });
  check('chats.list for every computer has a computer for each', all.length === 3 && all.filter((x) => x.machine).length === 2, all.map((x) => x.key));
  const read = await cli.call('chat.read', { chat: 'Desktop:Temel' });
  check('chat.read with a computer prefix', read.chat === `${id}:${keyB1}` && read.items[0].text === 'hello', read);
  const readFull = await cli.call('chat.read', { chat: `${id}:${keyB1}` });
  check('chat.read by the full key', readFull.chat === `${id}:${keyB1}`);
  const byName = await cli.call('chat.read', { chat: 'Hasan' });
  check('a nickname only the other computer has finds its chat', byName.chat === `${id}:${wb.id}:b2`, byName);
  const ml = await cli.call('machines.list');
  check('machines.list', ml.length === 1 && ml[0].name === 'Desktop' && ml[0].online && ml[0].canThere === 'steer' && ml[0].canHere === 'none', ml);

  // ---- following, live, with no missed or doubled item
  const f = await wa.machine('follow', { key: `${id}:${keyB1}`, on: true });
  check('a window follows a remote chat', f.ok, f);
  await until(() => wa.events.some((e) => e.event === 'update' && e.msg.full));
  check('it gets a full snapshot first', wa.events.find((e) => e.event === 'update').msg.order.join() === 'i1');
  for (let i = 2; i <= 30; i++) { wb.update('b1', { type: 'update', full: false, meta: { state: 'running' }, order: Array.from({ length: i }, (_, n) => `i${n + 1}`), items: [{ id: `i${i}`, kind: 'agent', text: `part ${i}` }] }); }
  await until(() => wa.events.filter((e) => e.event === 'update' && !e.msg.full).length >= 29);
  const parts = wa.events.filter((e) => e.event === 'update' && !e.msg.full).map((e) => e.msg.items[0].id);
  check('every round arrives once, in order', parts.length === 29 && parts.every((x, n) => x === `i${n + 2}`), parts.slice(0, 5));
  // A Link follower on the laptop gets the Link events of the same chat.
  const events = [];
  cli.on('event', (e) => events.push(e));
  await cli.call('chat.follow', { chat: 'Desktop:Temel' });
  wb.update('b1', { type: 'update', full: false, meta: { state: 'idle', nickname: 'Varyemez Temel' }, order: ['i1', 'i2', 'i3'], items: [{ id: 'i3', kind: 'agent', text: 'done' }] });
  await until(() => events.some((e) => e.event === 'chat.update' && !e.full));
  const ev = events.find((e) => e.event === 'chat.update' && !e.full);
  check('Link followers get chat.update events with the computer in the key', ev && ev.chat === `${id}:${keyB1}` && ev.items[0].text === 'done', ev);

  // ---- steering
  const sent = await wa.machine('post', { key: `${id}:${keyB1}`, msg: { type: 'send', text: 'run the tests' } });
  const postReq = wb.requests.find((r) => r.kind === 'post');
  check('a message from the laptop\'s tab reaches the desktop\'s window with the laptop\'s name', sent.ok && postReq && postReq.msg.text === 'run the tests' && postReq.device === 'Laptop' && postReq.machine.name === 'Laptop', postReq);
  const auto = await wa.machine('post', { key: `${id}:${keyB1}`, msg: { type: 'autoApprove' } });
  check('automatic approval is not sent from another computer', !auto.ok && /not allowed/.test(auto.error), auto);
  const signin = await wa.machine('post', { key: `${id}:${keyB1}`, msg: { type: 'signin', item: 'x', accept: true } });
  check('signing in is not sent from another computer', !signin.ok);
  const decided = await cli.call('permission.answer', { chat: 'Desktop:Hasan', item: 'p1', option: 'o1' });
  const decideReq = wb.requests.find((r) => r.kind === 'decide');
  check('a card answered from the laptop: as allow once or reject only, with its name', decided.kind === 'allow_once' && decideReq.from.kind === 'client' && /Laptop/.test(decideReq.from.label), decideReq);
  const msg = await cli.call('chat.send', { chat: 'Desktop:Temel', text: 'hi from the terminal' });
  const msgReq = wb.requests.find((r) => r.kind === 'message');
  check('chat.send from the laptop\'s terminal is the user\'s own message there', msg.status === 'delivered' && msgReq.from.kind === 'terminal' && msgReq.text === 'hi from the terminal' && msg.machine.name === 'Desktop', [msg, msgReq && msgReq.from]);
  await sleep(200);
  const logB = B.log();
  check('the desktop\'s log names the laptop, the operation and the chat; never the text', /computer call.*"name":"Laptop".*"op":"post".*"kind":"send"/.test(logB) && /"op":"chat.send"/.test(logB) && !/run the tests|hi from the terminal/.test(logB));
  check('the laptop\'s log names what it sent where', /computer call out.*"op":"chat.send"/.test(A.log()));

  // ---- See only
  await wb.machine('grants', { machine: 'Laptop', grants: { level: 'see' } });
  await until(async () => (await wa.machine('list')).data.list[0].theirGrants.level === 'see');
  check('the laptop learns its grants changed', (await wa.machine('list')).data.list[0].theirGrants.level === 'see');
  const refused = await cli.call('chat.send', { chat: 'Desktop:Temel', text: 'x' }).catch((e) => e);
  check('with See only, chat.send is refused by the desktop', refused instanceof Error && /does not let Laptop/.test(refused.message), String(refused.message));
  const refusedPost = await wa.machine('post', { key: `${id}:${keyB1}`, msg: { type: 'send', text: 'x' } });
  check('with See only, the tab\'s message is refused too', !refusedPost.ok, refusedPost);
  const stillRead = await cli.call('chat.read', { chat: 'Desktop:Temel' });
  check('with See only, reading still works', stillRead.items.length >= 1);
  // Nothing the laptop sends changes the desktop's grants: there is no such operation on the wire.
  const widen = await wa.machine('call', { machine: 'Desktop', callOp: 'machine.grants', args: { machine: 'Laptop' } });
  check('grants cannot be changed over the link', !widen.ok && /unknown operation/.test(widen.error), widen);
  await wb.machine('grants', { machine: 'Laptop', grants: { level: 'steer' } });

  // ---- ciphertext only, and a replayed session refused
  const port = Number(/127\.0\.0\.1%3A(\d+)/.exec(yes.link)[1]);
  const rec = await recorder(port);
  // The laptop dials through the recorder from now on: a reconnect link with that address.
  const relink = await wb.machine('reconnectLink', { machine: 'Laptop' });
  const viaRecorder = relink.data.link.replace(/^faustian-pair:[^#]*/, `faustian-pair:${encodeURIComponent(`http://127.0.0.1:${rec.port}`)}`);
  // Drop the current connection from the desktop's side by switching access off and on (the laptop dialled it).
  await wb.machine('access', { on: false });
  await until(async () => !(await wa.machine('list')).data.list[0].online);
  await wb.machine('access', { on: true });
  const reco = await wa.machine('reconnect', { link: viaRecorder });
  check('a reconnect link brings the computer back without a new approval', reco.ok && reco.data.name === 'Desktop', reco);
  await until(async () => (await wa.machine('list')).data.list[0].online);
  await wa.machine('follow', { key: `${id}:${keyB1}`, on: true });
  await sleep(400);
  const wire = Buffer.concat([...rec.toTarget, ...rec.toCaller]).toString('latin1');
  check('the wire carries ciphertext only: no nickname, no message', wire.length > 200 && !wire.includes(SECRET) && !wire.includes('Varyemez') && !wire.includes('"ready"'), wire.length);
  // Replay what the laptop sent, to the desktop, on a new connection.
  const before = (B.log().match(/handshake refused|computer message refused/g) || []).length;
  // As it went: the upgrade, then the handshake and the frames, each a moment apart.
  check('the recorder saw the laptop dial through it', rec.toTarget.length >= 3, rec.toTarget.length);
  const replay = net.connect(port, '127.0.0.1', async () => { for (const chunk of rec.toTarget) { replay.write(chunk); await sleep(150); } });
  replay.on('error', () => {});
  await sleep(rec.toTarget.length * 150 + 800);
  const afterLog = B.log();
  check('a recorded session replayed later is refused', (afterLog.match(/handshake refused|computer message refused/g) || []).length > before, afterLog.split('\n').slice(-6).join('\n'));
  replay.destroy();
  rec.server.close();

  // ---- revoke, from either side, cuts the connection within a second
  const t0 = Date.now();
  await wb.machine('revoke', { machine: 'Laptop' });
  const gone = await until(async () => (await wa.machine('list')).data.list.length === 0, 1000);
  check('revoked on the desktop: the laptop drops the link within a second', gone && Date.now() - t0 <= 1500, Date.now() - t0);
  check('the laptop is told the desktop removed the link', wa.events.some((e) => e.event === 'removed' && e.why === 'by-them'));
  const afterRevoke = await cli.call('chats.list', { machine: 'Desktop' }).catch((e) => e);
  check('after revoke the computer is unknown', afterRevoke instanceof Error && /no computer named/.test(afterRevoke.message));
  // Pair again, then revoke from the laptop.
  const again = await pair(wa, wb);
  check('paired again', again.added.ok, again.added);
  await until(async () => (await wb.machine('list')).data.list.some((l) => l.online));
  const t1 = Date.now();
  await wa.machine('revoke', { machine: 'Desktop' });
  const gone2 = await until(async () => (await wb.machine('list')).data.list.length === 0, 1000);
  check('revoked on the laptop: the desktop drops it within a second', gone2 && Date.now() - t1 <= 1500, Date.now() - t1);

  // ---- expiry: accepting computers turns itself off
  await wb.machine('access', { on: true, ms: 1200 });
  check('access is on', (await wb.machine('list')).data.access.on);
  await sleep(1500);
  const acc = await wb.machine('accept', { owner: 'self' });
  // Accepting again turns access on again; the expiry itself is what is checked here.
  check('the pairing link can be made again after expiry (it turns access back on)', acc.ok);
  await wb.machine('access', { on: true, ms: 800 });
  await sleep(1100);
  const expired = await wa.machine('add', { link: acc.data.link });
  check('after expiry the desktop accepts no computer', !expired.ok, expired);
  check('the expiry is logged', /computer access off.*expired/.test(B.log()));
  // With whenExpired 'pairing' the time's end closes only the taking of new computers: a paired one stays.
  await wb.machine('settings', { settings: { whenExpired: 'pairing' } });
  const kept = await pair(wa, wb);
  check('paired for the kept-access check', kept.added && kept.added.ok, kept.added);
  await until(async () => (await wb.machine('list')).data.list.some((l) => l.online));
  await wb.machine('access', { on: true, ms: 800 });
  const pending = await wb.machine('accept', { owner: 'self' });
  await sleep(1100);
  check('a pairing was under way', pending.ok && (await wb.machine('list')).data.access.pairing === true);
  // The time is looked at when something knocks on the hub's port (listening()).
  await new Promise((r) => { const sock = net.connect(port, '127.0.0.1', () => { sock.write('GET /ws HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n'); setTimeout(() => { sock.destroy(); r(); }, 300); }); sock.on('error', r); });
  check('after the time no new computer is taken: the pairing is closed', (await wb.machine('list')).data.access.pairing === false && !(await wb.machine('list')).data.access.on);
  check('the expiry with whenExpired pairing is logged as kept', /computer access off.*"kept":true/.test(B.log()), B.log().split('\n').slice(-4).join('\n'));
  await sleep(300);
  check('the paired computer stays connected', (await wa.machine('list')).data.list.some((l) => l.online));
  await wb.machine('access', { on: false });
  await until(async () => !(await wa.machine('list')).data.list.some((l) => l.online), 3000);
  check('turned off by hand, the kept computer goes too', !(await wa.machine('list')).data.list.some((l) => l.online));
  await wb.machine('settings', { settings: { whenExpired: 'all' } });
  // An expired pairing link (shorter in this hub? no: refuse by time is covered with a short-lived hub below).
  const C = await computer('Server', { FAUSTIAN_MACHINES_PAIR_MS: '500' });
  process.on('exit', () => C.clean());
  const wc = await window(C, 'ServerWin', []);
  const short = await wc.machine('accept', { owner: 'self' });
  await sleep(800);
  const late = await wa.machine('add', { link: short.data.link });
  check('an expired pairing link is refused', !late.ok && /expired|used already|wrong/.test(late.error), late);

  cli.close();
  const { passed, failed } = counts();
  console.log(`\nmachines hub: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
