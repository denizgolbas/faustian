// The chats kept in memory: opening one again shows it at once, only its last items are kept, and
// only the chats opened last.
import { cached, cacheKey, forgetCached, keep, MOST_CHATS, MOST_ITEMS } from '../cache';
import { addEarlier, apply, EMPTY, itemsOf, missing } from '../model';

const meta = { nickname: 'Uzun Hasan', account: { tool: 'claude', label: 'Work' }, state: 'idle', options: [], commands: [], queued: [] };
const LONG = Array.from({ length: 2000 }, (_, i) => ({ id: `i${i}`, kind: 'agent', text: `item ${i}` }));
const order = LONG.map((x) => x.id);

beforeEach(() => forgetCached());

test('a chat opened again is there at once, and the computer\'s end goes on top of it', () => {
  const key = cacheKey('fp1', 'w:long');
  let c = apply(EMPTY, { type: 'update', full: true, meta, order, items: LONG.slice(-80), before: 1920 });
  c = addEarlier(c, { items: LONG.slice(1820, 1920), before: 1820 });
  keep(key, c);
  const back = cached(key)!;
  expect(back).toBe(c);
  expect(missing(back)).toBe(1820);
  // Opened again: the cached chat, then the computer's end with a new item on top.
  const next = apply(back, { type: 'update', full: true, meta: { ...meta, state: 'running' }, order: [...order, 'new'], items: [...LONG.slice(-79), { id: 'new', kind: 'agent', text: 'new' }], before: 1921 });
  expect(itemsOf(next)).toHaveLength(181);
  expect(itemsOf(next).pop()!.id).toBe('new');
  expect(next.meta!.state).toBe('running');
});

test('only a chat\'s last items are given back, and only the chats opened last are kept', () => {
  const key = cacheKey('fp1', 'w:long');
  const all = apply(EMPTY, { type: 'update', full: true, meta, order, items: LONG });
  keep(key, all);
  const back = cached(key)!;
  expect(back.items.size).toBe(MOST_ITEMS);
  expect(missing(back)).toBe(2000 - MOST_ITEMS);
  expect(itemsOf(back).pop()!.id).toBe('i1999');
  // The same key from another computer is another chat.
  expect(cached(cacheKey('fp2', 'w:long'))).toBeNull();
  for (let i = 0; i < MOST_CHATS; i++) { keep(cacheKey('fp1', `w:${i}`), all); }
  expect(cached(key)).toBeNull();
  expect(cached(cacheKey('fp1', `w:${MOST_CHATS - 1}`))).not.toBeNull();
  // A chat with no header yet (nothing came) is not shown from memory.
  keep('empty', EMPTY);
  expect(cached('empty')).toBeNull();
});
