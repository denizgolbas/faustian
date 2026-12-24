/** @jest-environment node */
// A link that does not drop (connection.ts) against a real hub (extension/remote/hub.js): all of
// the computer's addresses are tried at once, a change of network makes a new connection at once
// and carries the session on, what the chat sent meanwhile comes once and in order, a request lost
// with its connection is sent again and done once, and the outbox outlives the app (outbox.ts).
import * as net from 'net';
import { Connection, firstOpen, pair, retryDelay, type ClientInfo } from '../connection';
import { parsePairLink } from '../pairlink';
import type { OutboxStore } from '../../chat/outbox';

/** outbox.ts as a new run of the app finds it: nothing in memory, only what its store kept. */
// eslint-disable-next-line @typescript-eslint/no-require-imports
const fresh = (): typeof import('../../chat/outbox') => require('../../chat/outbox');

// outbox.ts's hook reads the app's state; only its plain functions are used here.
jest.mock('../../state', () => ({ useLink: () => ({}) }));

// eslint-disable-next-line @typescript-eslint/no-require-imports
const fakes = require('../../../../extension/test/machines-fakes.js');

jest.setTimeout(60000);

const client: ClientInfo = { kind: 'app', os: 'ios', version: '1.0.0' };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
async function until(fn: () => boolean, ms = 8000) {
  for (let i = 0; i < ms / 25; i++) { if (fn()) { return true; } await sleep(25); }
  return fn();
}

interface Win { id: string; send(m: object): void; got: any[]; posts: any[]; postDelay: number; close(): void }

/** An editor window with one chat: approves pairing, answers `full`, keeps what is posted (answered after `postDelay`). */
function window(sock: string): Promise<Win> {
  return new Promise((resolve) => {
    const s = net.connect(sock);
    const w: Win = { id: '', send: (m) => s.write(JSON.stringify(m) + '\n'), got: [], posts: [], postDelay: 0, close: () => s.destroy() };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at));
        buf = buf.slice(at + 1);
        w.got.push(m);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'approve') { setTimeout(() => w.send({ t: 'approveAnswer', id: m.id, ok: true }), 20); }
        if (m.t === 'request' && (m.kind === 'full' || m.kind === 'tail')) { w.send({ t: 'reply', id: m.id, ok: true, data: { type: 'update', full: true, meta: { nickname: 'Deli Recep', state: 'running' }, order: ['i0'], items: [{ id: 'i0', kind: 'user', text: 'start' }], before: 0 } }); }
        if (m.t === 'request' && m.kind === 'post') { w.posts.push(m); setTimeout(() => w.send({ t: 'reply', id: m.id, ok: true, data: {} }), w.postDelay); }
      }
    });
    s.on('error', () => {});
    s.on('connect', () => {
      w.send({ t: 'hello', role: 'window', label: 'shop' });
      w.send({ t: 'config', config: { methods: [], lanPort: 1, expiresAt: Date.now() + 3600000 } });
      w.send({ t: 'chats', list: [fakes.chat('c1', 'Deli Recep', { sessionId: 'sess-1' })] });
    });
  });
}

async function paired(comp: any) {
  const win = await window(comp.sock);
  const before = win.got.length;
  win.send({ t: 'pairStart' });
  await until(() => win.got.slice(before).some((m) => m.t === 'pairing'));
  const link = parsePairLink(win.got.slice(before).find((m) => m.t === 'pairing').link)!;
  const updates: { chat: string; msg: any }[] = [];
  const readies: boolean[] = [];
  const { computer, connection } = await pair(link, { name: 'iPhone', client, handlers: { update: (chat, msg) => updates.push({ chat, msg }), ready: (r) => readies.push(r.resumed) } });
  await until(() => connection.status === 'online');
  return { win, computer, connection, updates, readies, key: `${win.id}:c1` };
}

/** A round of the chat's changes: item `i<n>`. */
const change = (n: number) => ({ type: 'update', full: false, meta: { nickname: 'Deli Recep', state: 'running' }, order: [], items: [{ id: `i${n}`, kind: 'agent', text: `step ${n}` }] });
const numbers = (updates: { msg: any }[]) => updates.filter((u) => !u.msg.full).map((u) => Number(String(u.msg.items[0].id).slice(1)));

test('the wait after failures grows, and has a limit', () => {
  expect(retryDelay(0)).toBeLessThanOrEqual(1200);
  expect(retryDelay(3)).toBeGreaterThan(retryDelay(0));
  for (let n = 0; n < 40; n++) { expect(retryDelay(n)).toBeLessThanOrEqual(36000); }
});

test('all addresses are tried at once: one that hangs does not hold up one that answers', async () => {
  // An address that takes the connection and never answers (a Wi-Fi address seen from mobile data).
  const hang = net.createServer(() => { /* never answers */ });
  await new Promise<void>((r) => hang.listen(0, '127.0.0.1', () => r()));
  const comp = await fakes.computer('Race');
  try {
    const { win, connection, computer } = await paired(comp);
    const real = computer.addresses[0];
    const hangUrl = `http://127.0.0.1:${(hang.address() as net.AddressInfo).port}`;
    const started = Date.now();
    const got = await firstOpen(['http://127.0.0.1:1', hangUrl, real]);
    expect(got && got.url).toBe(real);
    expect(Date.now() - started).toBeLessThan(2000);
    got!.s.close();

    // The connection itself: the hanging address first, and still online at once.
    connection.close();
    const again = new Connection({ ...computer, addresses: [hangUrl, 'http://127.0.0.1:1', real] }, client, {});
    const t0 = Date.now();
    again.connect();
    expect(await until(() => again.status === 'online', 4000)).toBe(true);
    expect(Date.now() - t0).toBeLessThan(2500);
    expect(again.url).toBe(real);
    again.close();
    win.close();
  } finally {
    hang.close();
    comp.clean();
  }
});

test('a change of network: a new connection at once, the session carried on, nothing lost or twice', async () => {
  const comp = await fakes.computer('Resume');
  try {
    const { win, connection, updates, readies, key } = await paired(comp);
    expect(connection.features).toContain('resume');
    expect(connection.sid).not.toBe('');
    expect((await connection.request({ t: 'follow', chat: key })).ok).toBe(true);
    const sid = connection.sid;

    let n = 0;
    const streaming = (async () => { for (let i = 0; i < 60; i++) { win.send({ t: 'update', chat: 'c1', msg: change(++n) }); await sleep(3); } })();
    await sleep(40);
    // The phone moves from Wi-Fi to mobile data in the middle of the stream.
    connection.netChanged();
    await streaming;
    expect(await until(() => numbers(updates).includes(n))).toBe(true);
    await sleep(200);
    const got = numbers(updates);
    expect(got).toEqual(Array.from({ length: n }, (_, i) => i + 1));
    expect(connection.status).toBe('online');
    expect(connection.resumed).toBe(true);
    expect(connection.sid).toBe(sid);
    expect(readies[readies.length - 1]).toBe(true);

    // The connection closes under it (the computer slept, a tunnel restarted): made again at once.
    const dropped = Date.now();
    (connection as any).sock.close();
    await until(() => connection.status !== 'online', 2000);
    win.send({ t: 'update', chat: 'c1', msg: change(++n) });
    expect(await until(() => connection.status === 'online' && numbers(updates).includes(n), 4000)).toBe(true);
    expect(Date.now() - dropped).toBeLessThan(3000);
    expect(numbers(updates).filter((x) => x === n)).toHaveLength(1);

    // Closed again soon after it was up (two copies of the app taking the session from each
    // other): a failure, not a drop of a working connection, so the waits grow instead of a loop.
    expect((connection as any).failures).toBe(1);
    (connection as any).sock.close();
    await until(() => connection.status !== 'online', 2000);
    expect(await until(() => connection.status === 'online', 6000)).toBe(true);
    expect((connection as any).failures).toBe(2);
    expect(connection.cidFor).toBeGreaterThanOrEqual(10 * 60 * 1000);

    connection.close();
    win.close();
  } finally {
    comp.clean();
  }
});

test('a message whose connection is lost before its answer is sent again, and taken once', async () => {
  const comp = await fakes.computer('Once');
  try {
    const { win, connection, key } = await paired(comp);
    win.postDelay = 600;
    const sent = connection.requestOnce({ t: 'post', chat: key, msg: { type: 'send', text: 'only once' } }, 5000);
    await until(() => win.posts.length === 1);
    connection.netChanged();
    const r = await sent;
    expect(r.ok).toBe(true);
    await sleep(800);
    expect(win.posts.filter((p) => p.msg && p.msg.text === 'only once')).toHaveLength(1);
    connection.close();
    win.close();
  } finally {
    comp.clean();
  }
});

test('the outbox outlives the app, and a message in it goes once with its own id', async () => {
  let disk: string | null = null;
  const store: OutboxStore = { read: async () => disk, write: async (t) => { disk = t; } };
  const comp = await fakes.computer('Kept');
  try {
    const { win, connection, computer, key } = await paired(comp);
    let id = '';
    // The first run of the app: a message written while out of reach, then the app is closed.
    await jest.isolateModulesAsync(async () => {
      const { outbox, setOutboxStore } = fresh();
      await setOutboxStore(store);
      id = outbox.add(computer.fp, key, 'written offline', 'sess-1').id;
      await outbox.saved();
    });
    expect(JSON.parse(disk || '[]')).toEqual([expect.objectContaining({ id, text: 'written offline', chat: key })]);
    expect(id.length).toBeGreaterThan(10);

    // The next run: the message is read back and goes, once, even when sent twice.
    await jest.isolateModulesAsync(async () => {
      const { outbox, setOutboxStore, flush } = fresh();
      await setOutboxStore(store);
      expect(outbox.all().map((w) => w.id)).toEqual([id]);
      // The first try got there, but its answer was lost: the same id again is not a second message.
      expect((await connection.request({ t: 'post', cid: id, chat: key, msg: { type: 'send', text: 'written offline' } })).ok).toBe(true);
      await flush(connection, computer.fp, connection.chats);
      expect(outbox.all()).toHaveLength(0);
      await outbox.saved();
    });
    expect(win.posts.filter((p) => p.msg && p.msg.text === 'written offline')).toHaveLength(1);
    expect(JSON.parse(disk || '[]')).toEqual([]);

    // A damaged or too old store is not sent.
    disk = JSON.stringify([{ id: 'x', fp: computer.fp, chat: key, text: 'old', at: Date.now() - 30 * 24 * 3600e3 }, { nope: 1 }]);
    await jest.isolateModulesAsync(async () => {
      const { outbox, setOutboxStore } = fresh();
      await setOutboxStore(store);
      expect(outbox.all()).toHaveLength(0);
    });
    connection.close();
    win.close();
  } finally {
    comp.clean();
  }
});

test('a message sent once long ago is not sent again on its own; the user may send it again', async () => {
  const { outbox, flush, fitting } = fresh();
  outbox.clear();
  const posted: any[] = [];
  const conn = { cidFor: 10 * 60 * 1000, request: async (m: any) => { posted.push(m); return m.chat === 'w1:gone' ? { ok: false, error: 'no such chat' } : { ok: true }; } };
  const old = outbox.add('fp1', 'w1:c1', 'maybe there', '', 'cid-old', Date.now() - 20 * 60 * 1000);
  outbox.add('fp1', 'w1:c1', 'after it', '', 'cid-after');
  await flush(conn, 'fp1');
  // Neither goes: the first may be there already, and the chat's order is kept.
  expect(posted).toHaveLength(0);
  expect(outbox.all().find((w) => w.id === old.id)?.stale).toBe(true);
  // The user says send it again: a new id, and both go in order.
  outbox.resend(old.id);
  expect(outbox.all()[0].id).not.toBe('cid-old');
  await flush(conn, 'fp1');
  expect(posted.map((m) => m.msg.text)).toEqual(['maybe there', 'after it']);
  expect(posted[0].cid).not.toBe('cid-old');
  expect(outbox.all()).toHaveLength(0);

  // One refused (no such chat) was not taken: it is not marked as sent.
  const r = outbox.add('fp1', 'w1:gone', 'refused', '');
  await flush(conn, 'fp1');
  expect(outbox.all().find((w) => w.id === r.id)?.sent || 0).toBe(0);
  outbox.clear();

  // What is written to the phone has a limit: the newest that fit.
  const many = Array.from({ length: 50 }, (_, i) => ({ id: `m${i}`, fp: 'f', chat: 'c', text: 'x'.repeat(1000), at: i }));
  const kept = fitting(many, 10000);
  expect(kept.length).toBeLessThan(10);
  expect(kept[kept.length - 1].id).toBe('m49');
  expect(JSON.stringify(kept).length).toBeLessThanOrEqual(10000);
});
