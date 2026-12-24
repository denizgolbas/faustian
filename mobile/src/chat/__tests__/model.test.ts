// The chat model: applying updates, tool views, diffs, the waiting permission, automatic modes, words.
import { addEarlier, ahead, apply, diffBox, diffLines, earlierRequest, EMPTY, isAutomatic, itemsOf, missing, PAGE, say, shortPath, toolView, waitingPermission, wordsFor, type Tool } from '../model';

const meta = (state = 'idle') => ({ nickname: 'Deli Recep', account: { tool: 'claude', label: 'Work' }, state, options: [], commands: [], queued: [] });

test('a whole chat, then the items that changed, in the order given', () => {
  let c = apply(EMPTY, { type: 'update', full: true, meta: meta(), order: ['a', 'b'], items: [{ id: 'a', kind: 'user', text: 'hi' }, { id: 'b', kind: 'agent', text: 'Hel' }] });
  expect(itemsOf(c).map((i) => i.text)).toEqual(['hi', 'Hel']);
  c = apply(c, { type: 'update', meta: meta('running'), order: ['a', 'b', 'c'], items: [{ id: 'b', kind: 'agent', text: 'Hello' }, { id: 'c', kind: 'tool', title: 'ls' }] });
  expect(itemsOf(c).map((i) => i.id)).toEqual(['a', 'b', 'c']);
  expect(c.items.get('b')!.text).toBe('Hello');
  expect(c.meta!.state).toBe('running');
  // An item the order no longer names is gone; a new whole chat replaces everything.
  c = apply(c, { type: 'update', meta: meta(), order: ['a', 'c'], items: [] });
  expect([...c.items.keys()]).toEqual(['a', 'c']);
  c = apply(c, { type: 'update', full: true, meta: meta(), order: ['z'], items: [{ id: 'z', kind: 'notice', text: 'x' }] });
  expect(itemsOf(c).map((i) => i.id)).toEqual(['z']);
});

/** A long chat on the computer, and its parts as the hub sends them (remote/pages.js). */
const LONG = Array.from({ length: 2000 }, (_, i) => ({ id: `i${i}`, kind: i % 2 ? 'tool' : 'agent', text: `item ${i}` }));
const tailOf = (n: number) => ({ type: 'update', full: true, meta: meta(), order: LONG.map((x) => x.id), items: LONG.slice(-n), before: LONG.length - n });
const pageBefore = (id: string, n: number) => { const end = LONG.findIndex((x) => x.id === id); const start = Math.max(0, end - n); return { items: LONG.slice(start, end), before: start }; };

test('a long chat: its end first, then pages of earlier items back to its start', () => {
  let c = apply(EMPTY, tailOf(80));
  expect(itemsOf(c).map((i) => i.id)).toEqual(LONG.slice(-80).map((x) => x.id));
  expect(missing(c)).toBe(1920);
  let ask = earlierRequest(c, 'w:long');
  expect(ask).toEqual({ t: 'earlier', chat: 'w:long', before: 'i1920', n: PAGE });
  let pages = 0;
  while (ask) { c = addEarlier(c, pageBefore(ask.before, ask.n)); ask = earlierRequest(c, 'w:long'); pages++; }
  expect(pages).toBe(20);
  expect(missing(c)).toBe(0);
  expect(itemsOf(c).map((i) => i.id)).toEqual(LONG.map((x) => x.id));
});

test('paging: what comes later goes on top, nothing is lost or doubled', () => {
  let c = apply(EMPTY, tailOf(80));
  c = addEarlier(c, pageBefore('i1920', 100));
  // A round of changes: a new item and a changed one; the earlier items stay.
  c = apply(c, { type: 'update', meta: meta('running'), order: [...LONG.map((x) => x.id), 'new'], items: [{ id: 'new', kind: 'agent', text: 'more' }, { id: 'i1999', kind: 'tool', text: 'changed' }] });
  expect(missing(c)).toBe(1820);
  expect(c.items.get('i1999')!.text).toBe('changed');
  // The chat's end again (after a reconnect): the earlier items already here are kept.
  const again = apply(c, { ...tailOf(80), order: [...LONG.map((x) => x.id), 'new'], items: [...LONG.slice(-79), { id: 'new', kind: 'agent', text: 'more' }] });
  expect(missing(again)).toBe(1820);
  expect(itemsOf(again)).toHaveLength(181);
  // A whole chat (an older computer) replaces everything.
  expect(itemsOf(apply(again, { type: 'update', full: true, meta: meta(), order: ['x'], items: [{ id: 'x', kind: 'user', text: 'hi' }] })).map((i) => i.id)).toEqual(['x']);
  // A page with odd items, or items the chat no longer names, or ones already here, changes nothing.
  expect(addEarlier(c, { items: [{ id: 'gone', kind: 'agent' }, { id: 'i1999', kind: 'tool', text: 'old' }, 'x', null] })).toBe(c);
  expect(addEarlier(c, null)).toBe(c);
  // Every item here: nothing to ask for. A chat with no item yet: nothing either.
  expect(earlierRequest(apply(EMPTY, { full: true, meta: meta(), order: ['a'], items: [{ id: 'a', kind: 'user' }] }), 'k')).toBeNull();
  expect(earlierRequest(EMPTY, 'k')).toBeNull();
});

test('odd updates change nothing they should not', () => {
  const c = apply(EMPTY, { full: true, meta: meta(), order: ['a'], items: [{ id: 'a', kind: 'user', text: 'hi' }] });
  expect(apply(c, null)).toBe(c);
  const d = apply(c, { items: [{ id: 'b' }, { kind: 'agent' }, 'x'] });
  expect(itemsOf(d).map((i) => i.id)).toEqual(['a']);
  expect(d.meta).toBe(c.meta);
});

test('the permission that waits: the latest without a decision, only while the chat waits', () => {
  const perm = (id: string, decision: string | null) => ({ id, kind: 'permission', title: 'Run ls', detail: 'ls', options: [{ id: 'y', label: 'Allow', kind: 'allow_once' }], decision });
  const c = apply(EMPTY, { full: true, meta: meta('permission'), order: ['p1', 'p2'], items: [perm('p1', 'Allow'), perm('p2', null)] });
  expect(waitingPermission(c)!.id).toBe('p2');
  expect(waitingPermission(apply(c, { meta: meta('running'), order: c.order, items: [] }))).toBeNull();
});

const tool = (over: Partial<Tool>): Tool => ({ id: 't', kind: 'tool', title: '', toolKind: 'other', status: 'pending', input: '', output: '', note: '', locations: [], diffs: [], ...over });

test('tool calls: verb, target and box, as steps.js draws them', () => {
  expect(toolView(tool({ toolKind: 'read', input: '/Users/me/shop/src/app/page.tsx', status: 'completed' }))).toMatchObject({ verb: 'vRead', target: '…/app/page.tsx', isFile: true, body: null, state: 'ok' });
  expect(toolView(tool({ toolKind: 'execute', title: 'npm test', input: 'npm test', output: 'ok', status: 'failed' }))).toMatchObject({ verb: 'vExecute', target: 'npm test', body: 'io', state: 'bad' });
  expect(toolView(tool({ toolKind: 'edit', locations: [{ path: 'a/b.ts' }], diffs: [{ path: 'a/b.ts', oldText: 'x', newText: 'y' }] }))).toMatchObject({ target: 'a/b.ts', body: 'diffs', state: 'run' });
  expect(toolView(tool({ toolKind: 'search', title: 'grep foo', output: '3 files' }))).toMatchObject({ verb: 'vSearch', target: 'grep foo', body: 'out' });
  expect(toolView(tool({ toolKind: 'mystery', title: 'x' })).verb).toBe('vOther');
  expect(shortPath('a/b')).toBe('a/b');
});

test('diffs: counts, changed lines with two of context, a gap between far changes', () => {
  const old = Array.from({ length: 20 }, (_, i) => `line ${i}`).join('\n');
  const now = old.replace('line 2', 'LINE 2').replace('line 17', 'LINE 17');
  const box = diffBox({ path: '/x/y/file.ts', oldText: old, newText: now });
  expect(box).toMatchObject({ name: 'file.ts', added: 2, removed: 2 });
  expect(box.lines!.filter((l) => l.mark === '⋯')).toHaveLength(1);
  expect(box.lines!.find((l) => l.mark === '+')!.text).toBe('LINE 2');
  expect(diffLines(null, 'a\nb')).toEqual([{ mark: '+', text: 'a' }, { mark: '+', text: 'b' }]);
  const huge = Array.from({ length: 700 }, (_, i) => String(i)).join('\n');
  expect(diffBox({ path: 'h', oldText: huge, newText: huge + '\nx' }).lines).toBeNull();
});

test('a mode that lets the agent act without asking is told apart', () => {
  const options = [
    { id: 'mode', name: 'Mode', category: 'mode', current: 'default', choices: [{ value: 'default', name: 'Ask' }, { value: 'acceptEdits', name: 'Accept edits' }, { value: 'bypassPermissions', name: 'Bypass' }, { value: 'plan', name: 'Plan' }] },
    { id: 'model', name: 'Model', category: 'model', current: 'opus', choices: [{ value: 'auto', name: 'Auto' }] },
  ];
  expect(isAutomatic(options, 'mode', 'bypassPermissions')).toBe(true);
  expect(isAutomatic(options, 'mode', 'acceptEdits')).toBe(true);
  expect(isAutomatic(options, 'mode', 'plan')).toBe(false);
  expect(isAutomatic(options, 'model', 'auto')).toBe(false);
  expect(isAutomatic([{ ...options[0], id: 'session_mode', category: undefined }], 'session_mode', 'bypassPermissions')).toBe(true);
});

test('words in both languages, with their places filled', () => {
  expect(say(wordsFor('en'), 'working', 'Deli Recep')).toBe('Deli Recep is working…');
  expect(say(wordsFor('tr'), 'decision', 'İzin ver')).toBe('Karar: İzin ver');
  expect(say(wordsFor('xx'), 'vRead')).toBe('Read');
  expect(say(wordsFor('en'), 'no-such-key')).toBe('no-such-key');
});

test('the words file is what the editor says now (node scripts/words.js makes it again)', () => {
  // eslint-disable-next-line @typescript-eslint/no-require-imports
  const { make } = require('../../../scripts/words.js');
  expect(make()).toEqual(require('../words.json'));
});

test('the end of a chat first, then what came before it', () => {
  const item = (id: string) => ({ id, kind: 'agent', text: id });
  let c = apply(EMPTY, { type: 'update', full: true, meta: meta(), order: ['c', 'd'], items: [item('c'), item('d')] });
  expect(itemsOf(c).map((i) => i.id)).toEqual(['c', 'd']);
  c = apply(c, { type: 'update', full: false, meta: meta(), order: ['a', 'b', 'c', 'd'], items: [item('a'), item('b')], earlier: 2 });
  expect(itemsOf(c).map((i) => i.id)).toEqual(['a', 'b', 'c', 'd']);
});

test('a computer ahead of the app is noticed from the version in its updates', () => {
  const c = apply(EMPTY, { type: 'update', full: true, ui: 1, meta: meta(), order: [], items: [] });
  expect(ahead(c)).toBe(false);
  expect(ahead(apply(c, { type: 'update', ui: 2, items: [] }))).toBe(true);
  // An older computer says no version: nothing is claimed.
  expect(ahead(apply(EMPTY, { type: 'update', full: true, meta: meta(), order: [], items: [] }))).toBe(false);
});
