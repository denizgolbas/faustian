/** @jest-environment node */
// The offline queue against a real hub (extension/remote/hub.js) that stops and starts again in
// the same home: the phone keeps its pairing, connects again by itself, and a message written
// while the computer was away goes to its chat, whose key changed with the window's new id.
import * as net from 'net';
import * as path from 'path';
import { spawn } from 'child_process';
import { pair, type ChatSummary, type ClientInfo } from '../connection';
import { parsePairLink } from '../pairlink';
import { chatNow, flush, outbox } from '../../chat/outbox';

// outbox.ts's hook reads the app's state; only its plain functions are used here.
jest.mock('../../state', () => ({ useLink: () => ({}) }));

// eslint-disable-next-line @typescript-eslint/no-require-imports
const fakes = require('../../../../extension/test/machines-fakes.js');
// eslint-disable-next-line @typescript-eslint/no-require-imports
const platform = require('../../../../extension/platform');

jest.setTimeout(60000);

const client: ClientInfo = { kind: 'app', os: 'ios', version: '1.0.0' };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
async function until(fn: () => boolean, ms = 15000) {
  for (let i = 0; i < ms / 50; i++) { if (fn()) { return true; } await sleep(50); }
  return fn();
}

interface Win { id: string; send(m: object): void; got: any[]; posts: any[]; close(): void }

/** An editor window on the hub: one chat, approves pairing, keeps what the phone posts. */
function window(sock: string): Promise<Win> {
  return new Promise((resolve) => {
    const s = net.connect(sock);
    const w: Win = { id: '', send: (m) => s.write(JSON.stringify(m) + '\n'), got: [], posts: [], close: () => s.destroy() };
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
        if (m.t === 'request') {
          if (m.kind === 'post') { w.posts.push(m); }
          w.send({ t: 'reply', id: m.id, ...(m.kind === 'post' ? { ok: true, data: {} } : { ok: false, error: 'unknown' }) });
        }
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

async function pairingLink(w: Win): Promise<string> {
  const before = w.got.length;
  w.send({ t: 'pairStart' });
  await until(() => w.got.slice(before).some((m) => m.t === 'pairing'));
  return w.got.slice(before).find((m) => m.t === 'pairing').link;
}

test('which chat a waiting message goes to after the window came back', () => {
  const chats = [{ key: 'w2:c1', id: 'c1', sessionId: 'sess-1' }, { key: 'w2:c2', id: 'c2', sessionId: 'sess-2' }];
  expect(chatNow({ chat: 'w1:c1' }, [])).toBe('w1:c1');
  expect(chatNow({ chat: 'w2:c2' }, chats)).toBe('w2:c2');
  expect(chatNow({ chat: 'w1:c1', session: 'sess-1' }, chats)).toBe('w2:c1');
  expect(chatNow({ chat: 'w1:c1' }, chats)).toBe('w2:c1');
  // The editor reloaded: a new chat id, the same agent session.
  expect(chatNow({ chat: 'w1:old', session: 'sess-2' }, chats)).toBe('w2:c2');
  // Another agent under the same id, or a chat that is gone: it waits.
  expect(chatNow({ chat: 'w1:c1', session: 'sess-9' }, chats)).toBeNull();
  expect(chatNow({ chat: 'w1:c7' }, chats)).toBeNull();
});

test('a flush asked for while one runs goes again after it, with the newer chats', async () => {
  const posted: string[] = [];
  let release = () => {};
  const conn = {
    request: (m: { t: string; [k: string]: unknown }) => {
      // The first try (to the old key) hangs a while and fails, as a request to a window that is gone.
      if (m.chat === 'w1:c1') { return new Promise<{ ok: boolean }>((done) => { release = () => done({ ok: false }); }); }
      posted.push(String(m.chat));
      return Promise.resolve({ ok: true });
    },
  };
  outbox.add('fp1', 'w1:c1', 'hello', 'sess-1');
  const first = flush(conn, 'fp1', [{ key: 'w1:c1', id: 'c1', sessionId: 'sess-1' }]);
  // The chats come while the first try waits.
  const second = flush(conn, 'fp1', [{ key: 'w2:c1', id: 'c1', sessionId: 'sess-1' }]);
  release();
  await Promise.all([first, second]);
  expect(posted).toEqual(['w2:c1']);
  expect(outbox.all()).toHaveLength(0);
});

test('a message queued while the computer is away goes once it is back', async () => {
  const comp = await fakes.computer('Outbox');
  let hub = comp.hub;
  try {
    const win = await window(comp.sock);
    const link = parsePairLink(await pairingLink(win))!;
    let chats: ChatSummary[] = [];
    const { computer, connection } = await pair(link, { name: 'iPhone', client, handlers: { chats: (l) => { chats = l; } } });
    await until(() => connection.status === 'online' && chats.length === 1);
    const before = chats[0].key;

    // The computer goes away; a message is written meanwhile.
    win.close();
    hub.kill();
    await until(() => connection.status !== 'online');
    outbox.add(computer.fp, before, 'while you were away', String(chats[0].sessionId || ''));
    await flush(connection, computer.fp, chats);
    expect(outbox.all()).toHaveLength(1);

    // It comes back in the same home: the same keys, the phone still paired; the window has a new id.
    hub = spawn(process.execPath, [path.join(__dirname, '..', '..', '..', '..', 'extension', 'remote', 'hub.js')], { env: comp.env, stdio: 'inherit' });
    for (let i = 0; i < 100 && !platform.hubUp(comp.sock); i++) { await sleep(100); }
    const again = await window(comp.sock);
    expect(again.id).not.toBe(win.id);
    // Its own server has a new port on 127.0.0.1 (a real computer keeps its LAN port or tunnel).
    const fresh = parsePairLink(await pairingLink(again))!;
    connection.computer = { ...connection.computer, addresses: fresh.addresses };
    await until(() => connection.status === 'online' && chats.length === 1 && chats[0].key !== before);
    expect(connection.status).toBe('online');

    // With the list from before the restart the old key is refused; the message keeps waiting.
    await flush(connection, computer.fp, [{ key: before, id: 'c1' }]);
    expect(outbox.all()).toHaveLength(1);
    // With the chats the computer sends now, it goes to the same chat under its new key.
    await flush(connection, computer.fp, chats);
    expect(outbox.all()).toHaveLength(0);
    expect(again.posts).toEqual([expect.objectContaining({ kind: 'post', chat: 'c1', msg: { type: 'send', text: 'while you were away' } })]);
    connection.close();
    again.close();
  } finally {
    outbox.clear();
    try { hub.kill(); } catch { /* gone */ }
    comp.clean();
  }
});
