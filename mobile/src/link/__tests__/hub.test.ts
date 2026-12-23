/** @jest-environment node */
// The app's link against a real hub (extension/remote/hub.js) in a scratch home, with a window
// that speaks the window protocol by hand: pairing with the compare code, the handshake, chats,
// following a chat, posting, the client kind on the computer's side, reconnecting, and revoking.
import * as net from 'net';
import { Connection, pair, PairError, type ChatSummary, type ClientInfo, type Status } from '../connection';
import { parsePairLink } from '../pairlink';
import { accountsOf } from '../usage';
import { addEarlier, apply, earlierRequest, EMPTY, itemsOf, KNOWN_UI, missing } from '../../chat/model';
import { cardsOf, fileView, foldersOf } from '../../files/model';

// eslint-disable-next-line @typescript-eslint/no-require-imports
const fakes = require('../../../../extension/test/machines-fakes.js');

jest.setTimeout(60000);

/** A picture's bytes in base64, past the hub's 512 KB chunk: it comes in three parts. */
const BIG = 'QUJD'.repeat(350000);

const client: ClientInfo = { kind: 'app', os: 'ios', version: '1.0.0' };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
async function until(fn: () => boolean | Promise<boolean>, ms = 8000) {
  for (let i = 0; i < ms / 50; i++) { if (await fn()) { return true; } await sleep(50); }
  return !!(await fn());
}

interface Win {
  id: string | null;
  send(m: object): void;
  got: any[];
  approve: boolean | null;
  posts: any[];
}

/** A window on the hub: registers chats, answers requests, approves (or not) pairing. */
function window(sock: string, chats: object[]): Promise<Win> {
  return new Promise((resolve) => {
    const s = net.connect(sock);
    const w: Win = { id: null, send: (m) => s.write(JSON.stringify(m) + '\n'), got: [], approve: true, posts: [] };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at));
        buf = buf.slice(at + 1);
        w.got.push(m);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'approve' && w.approve !== null) { setTimeout(() => w.send({ t: 'approveAnswer', id: m.id, ok: w.approve }), 20); }
        if (m.t === 'request') {
          let reply: object = { ok: false, error: 'unknown' };
          if (m.kind === 'full') { reply = { ok: true, data: { type: 'update', full: true, meta: { nickname: 'Deli Recep', state: 'idle' }, order: ['i1'], items: [{ id: 'i1', kind: 'user', text: 'hello' }] } }; }
          // A long chat: 200 items of text, far past what the hub sends in one plain message.
          if (m.kind === 'full' && m.chat === 'c2') { const items = Array.from({ length: 200 }, (_, i) => ({ id: `l${i}`, kind: 'agent', text: `Line ${i}. ` + 'The same words again and again. '.repeat(20) })); reply = { ok: true, data: { type: 'update', full: true, meta: { nickname: 'Uzun Hasan', state: 'idle' }, order: items.map((x) => x.id), items } }; }
          if (m.kind === 'post') { w.posts.push(m); reply = { ok: true, data: {} }; }
          if (m.kind === 'upload') { w.posts.push(m); reply = { ok: true, data: { insert: `@.faustian/dropped/${m.name} ` } }; }
          if (m.kind === 'accounts') { reply = { ok: true, data: [{ id: 'acc-work', tool: 'claude', toolName: 'Claude Code', label: 'Work', color: '#d97757', signedIn: true, plan: 'Max', note: '', updatedAt: 1, usage: [{ name: 'win5h', percent: 64, resetsAt: 1767225600000 }] }] }; }
          // A new agent: the folders to start in, and the start itself.
          if (m.kind === 'folders') { reply = { ok: true, data: { path: m.path || '/Users/me', display: m.path ? '~/shop' : '~', parent: m.path ? '/Users/me' : '/Users', folders: m.path ? [] : [{ name: 'shop', path: '/Users/me/shop' }], projects: m.path ? [] : [{ name: 'shop', path: '/Users/me/shop', display: '~/shop' }] } }; }
          if (m.kind === 'start') { w.posts.push(m); reply = m.account === 'acc-work' ? { ok: true, data: { chat: 'c9' } } : { ok: false, error: 'no such account' }; }
          // A chat's files: the list, a text, and a picture large enough to come in chunks.
          if (m.kind === 'previews') { reply = { ok: true, data: { chat: { id: m.chat, title: 'Dark mode', color: '', cwd: '/Users/me/shop' }, files: [{ path: '/Users/me/shop/README.md', name: 'README.md', ext: '.md', where: '~/shop', kind: 'markdown', source: 'chat' }] } }; }
          if (m.kind === 'file') {
            w.posts.push(m);
            if (m.path === 'README.md') { reply = { ok: true, data: { kind: 'markdown', name: 'README.md', size: 6, text: '# Shop', path: '/Users/me/shop/README.md', real: '/Users/me/shop/README.md' } }; }
            else if (m.path === 'big.png') { reply = { ok: true, data: { kind: 'image', name: 'big.png', mime: 'image/png', size: BIG.length, data: BIG, path: '/Users/me/shop/big.png', real: '/Users/me/shop/big.png' } }; }
            else { reply = { ok: false, error: 'outside', code: 'outside' }; }
          }
          w.send({ t: 'reply', id: m.id, ...reply });
        }
      }
    });
    s.on('error', () => {});
    s.on('connect', () => {
      w.send({ t: 'hello', role: 'window', label: 'shop' });
      // Phone access on, with no connection method: the hub's own server on 127.0.0.1 is the address.
      w.send({ t: 'config', config: { methods: [], lanPort: 1, expiresAt: Date.now() + 3600000 } });
      w.send({ t: 'chats', list: chats });
    });
  });
}

async function pairingLink(w: Win): Promise<string> {
  const before = w.got.length;
  w.send({ t: 'pairStart' });
  await until(() => w.got.slice(before).some((m) => m.t === 'pairing'));
  return w.got.slice(before).find((m) => m.t === 'pairing').link;
}

let comp: any;
let win: Win;

beforeAll(async () => {
  comp = await fakes.computer('Phone');
  win = await window(comp.sock, [fakes.chat('c1', 'Deli Recep', { state: 'permission' }), fakes.chat('c2', 'Uzun Hasan')]);
});
afterAll(() => { comp?.clean(); });

test('a link to a computer with another key is refused before anything is sent', async () => {
  const link = parsePairLink(await pairingLink(win))!;
  await expect(pair({ ...link, fingerprint: 'AAAAAAAAAAAAAAAAAAAAAA' }, { name: 'iPhone', client })).rejects.toMatchObject({ reason: 'wrong-key' });
});

test('the computer says no', async () => {
  win.approve = false;
  const link = parsePairLink(await pairingLink(win))!;
  await expect(pair(link, { name: 'iPhone', client })).rejects.toBeInstanceOf(PairError);
  win.approve = true;
});

test('pairing, the handshake, chats, following, posting, reconnecting and revoking', async () => {
  const link = parsePairLink(await pairingLink(win))!;
  let compare = '';
  const statuses: Status[] = [];
  let chats: ChatSummary[] = [];
  const updates: any[] = [];
  const { computer, connection } = await pair(link, {
    name: 'iPhone 17',
    client,
    onCompare: (c) => { compare = c; },
    handlers: { status: (s) => statuses.push(s), chats: (l) => { chats = l; }, update: (chat, msg) => updates.push({ chat, msg }) },
  });
  const asked = win.got.find((m) => m.t === 'approve' && m.name === 'iPhone 17');
  expect(compare).toMatch(/^\d{6}$/);
  expect(asked.compare).toBe(compare);
  expect(computer.device).toMatch(/^[\w-]+$/);

  await until(() => connection.status === 'online');
  expect(connection.api).toBe(2);
  expect(connection.features).toContain('client');
  expect(connection.features).toContain('usage');

  // The accounts and their limits, through the hub.
  const accounts = accountsOf((await connection.request({ t: 'accounts' })).data);
  expect(accounts).toHaveLength(1);
  expect(accounts[0]).toMatchObject({ label: 'Work', plan: 'Max', usage: [{ name: 'win5h', percent: 64, resetsAt: 1767225600000 }] });
  await until(() => chats.length === 2);
  expect(chats.map((c) => c.nickname).sort()).toEqual(['Deli Recep', 'Uzun Hasan']);
  expect(chats[0].key).toBe(`${win.id}:${chats[0].id}`);

  // The computer lists the phone as an iPhone app.
  win.send({ t: 'devices' });
  await until(() => win.got.some((m) => m.t === 'devices'));
  const listed = win.got.filter((m) => m.t === 'devices').pop().list;
  expect(listed).toHaveLength(1);
  expect(listed[0].client).toEqual({ kind: 'app', os: 'ios', version: '1.0.0' });
  expect(listed[0].online).toBe(true);

  // Following a chat: the whole chat first, then the window's updates.
  const key = `${win.id}:c1`;
  const f = await connection.request({ t: 'follow', chat: key });
  expect(f.ok).toBe(true);
  await until(() => updates.some((u) => u.chat === key && u.msg.full));
  win.send({ t: 'update', chat: 'c1', msg: { type: 'update', items: [{ id: 'i2', kind: 'agent', text: 'done' }] } });
  await until(() => updates.some((u) => u.msg.items && u.msg.items[0].id === 'i2'));

  // Every update says which version of the item kinds it carries: the one this app draws.
  expect(updates.every((u) => u.msg.ui === KNOWN_UI)).toBe(true);

  // A long chat comes compressed, as its end only; the earlier items come in pages when asked
  // for (this window is of a build without `tail` and `earlier`: the hub cuts its whole chat).
  expect(connection.features).toContain('earlier');
  const long = `${win.id}:c2`;
  const packedBefore = connection.packed;
  expect((await connection.request({ t: 'follow', chat: long })).ok).toBe(true);
  const parts = updates.filter((u) => u.chat === long).map((u) => u.msg);
  expect(parts).toHaveLength(1);
  expect(connection.packed - packedBefore).toBe(1);
  expect(parts[0].full).toBe(true);
  expect(parts[0].items).toHaveLength(80);
  expect(parts[0].items[79].id).toBe('l199');
  expect(parts[0].before).toBe(120);
  let longChat = apply(EMPTY, parts[0]);
  expect(missing(longChat)).toBe(120);
  for (let ask = earlierRequest(longChat, long); ask; ask = earlierRequest(longChat, long)) {
    const page = await connection.request(ask);
    expect(page.ok).toBe(true);
    longChat = addEarlier(longChat, page.data);
  }
  await sleep(200);
  expect(updates.filter((u) => u.chat === long)).toHaveLength(1);
  const whole = itemsOf(longChat);
  expect(whole.map((x) => x.id)).toEqual(Array.from({ length: 200 }, (_, i) => `l${i}`));
  expect(whole[0].text).toContain('Line 0. The same words');
  connection.send({ t: 'unfollow', chat: long });

  // Posting: allowed kinds reach the window; others are refused by the hub.
  const sent = await connection.request({ t: 'post', chat: key, msg: { type: 'send', text: 'go on' } });
  expect(sent.ok).toBe(true);
  expect(win.posts.some((p) => p.msg.type === 'send' && p.msg.text === 'go on')).toBe(true);
  const refused = await connection.request({ t: 'post', chat: key, msg: { type: 'openFile', path: '/etc/passwd' } });
  expect(refused.ok).toBe(false);

  // A photo: the window keeps it in the chat's folder and gives the text to put in the message.
  const photo = await connection.request({ t: 'upload', chat: key, name: 'shot.jpg', mime: 'image/jpeg', data: 'aGVsbG8=' });
  expect(photo).toMatchObject({ ok: true, data: { insert: '@.faustian/dropped/shot.jpg ' } });
  expect(win.posts.some((p) => p.kind === 'upload' && p.name === 'shot.jpg' && p.data === 'aGVsbG8=')).toBe(true);
  // The answers of the timeline go through too: a permission option, a model, auto-approve.
  for (const msg of [{ type: 'decide', item: 'p1', option: 'allow' }, { type: 'option', id: 'model', value: 'sonnet' }, { type: 'autoApprove' }, { type: 'unqueue', index: 0 }, { type: 'steerQueued', index: 0 }, { type: 'cancel' }]) {
    expect((await connection.request({ t: 'post', chat: key, msg })).ok).toBe(true);
  }
  expect(win.posts.filter((p) => p.kind === 'post').map((p) => p.msg.type)).toEqual(expect.arrayContaining(['decide', 'option', 'autoApprove', 'unqueue', 'steerQueued', 'cancel']));

  // A new agent: the folders, then the start, which answers with the new chat's key.
  const home = foldersOf((await connection.request({ t: 'folders', path: null })).data)!;
  expect(home.projects).toEqual([{ name: 'shop', path: '/Users/me/shop', display: '~/shop' }]);
  expect(home.folders[0].path).toBe('/Users/me/shop');
  expect(foldersOf((await connection.request({ t: 'folders', path: '/Users/me/shop' })).data)).toMatchObject({ parent: '/Users/me', folders: [] });
  const started = await connection.request({ t: 'start', account: 'acc-work', folder: '/Users/me/shop' });
  expect(started).toMatchObject({ ok: true, data: { chat: 'c9', key: `${win.id}:c9` } });
  expect(win.posts.some((p) => p.kind === 'start' && p.account === 'acc-work' && p.folder === '/Users/me/shop')).toBe(true);
  expect((await connection.request({ t: 'start', account: 'nobody', folder: '/Users/me/shop' })).ok).toBe(false);

  // A chat's files: the list, a text, a picture that comes in chunks, and what is refused.
  expect(cardsOf((await connection.request({ t: 'previews', chat: key })).data)).toEqual([{ path: '/Users/me/shop/README.md', name: 'README.md', where: '~/shop', kind: 'markdown', source: 'chat' }]);
  expect(fileView(await connection.request({ t: 'file', chat: key, path: 'README.md' }))).toEqual({ kind: 'markdown', name: 'README.md', text: '# Shop', cut: undefined });
  const picture = fileView(await connection.request({ t: 'file', chat: key, path: 'big.png' }));
  expect(picture.kind).toBe('image');
  expect(picture.kind === 'image' && picture.uri === `data:image/png;base64,${BIG}`).toBe(true);
  expect(fileView(await connection.request({ t: 'file', chat: key, path: '/etc/hosts' }))).toMatchObject({ kind: 'message', why: 'outside' });
  // The hub itself refuses a key or a password file, before the window is asked.
  const fileAsks = win.posts.filter((p) => p.kind === 'file').length;
  expect(fileView(await connection.request({ t: 'file', chat: key, path: '.env' }))).toMatchObject({ kind: 'message', why: 'denied' });
  expect(win.posts.filter((p) => p.kind === 'file').length).toBe(fileAsks);

  // The connection drops: a fresh handshake with the saved keys brings it back.
  const again = new Connection(computer, client, {});
  await again.connect();
  await until(() => again.status === 'online');
  expect(again.status).toBe('online');
  again.close();

  // Revoked on the computer: the phone learns it is no longer paired.
  win.send({ t: 'revoke', device: computer.device });
  await until(() => connection.status === 'offline' || connection.status === 'connecting');
  const after = new Connection(computer, client, {});
  await after.connect();
  await until(() => after.status === 'forgotten');
  expect(after.status).toBe('forgotten');
  after.close();
  connection.close();
});
