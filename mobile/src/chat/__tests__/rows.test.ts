// Direction B's timeline rows: steps folded into one row with its sentence, the change card after
// the words that explain it, the line of what the agent does now, and the hand-over's transcript.
import fixture from '../fixtures/all-kinds.json';
import { handoverTargets, transcriptOf } from '../handover';
import { apply, EMPTY, itemsOf, type Item, type Meta } from '../model';
import { liveOf, rowsOf, sameRow, stepsOf, stepsText, trAccusative } from '../rows';
import { words } from '../text';

const chat = apply(EMPTY, fixture);
const items = itemsOf(chat);
const meta = (state: string): Meta => ({ ...chat.meta!, state });
const tool = (id: string, toolKind: string, extra: Partial<Item> = {}): Item => ({ id, kind: 'tool', title: id, toolKind, status: 'completed', diffs: [], locations: [], input: `/a/${id}`, output: '', ...extra });

test('steps between two messages fold into one row; the change comes after the words that follow', () => {
  const list: Item[] = [
    { id: 'u', kind: 'user', text: 'Fix it' },
    tool('r1', 'read'), tool('r2', 'read'), tool('r1b', 'read', { input: '/a/r1' }),
    tool('e1', 'edit', { diffs: [{ path: '/a/x.php', oldText: 'a\n', newText: 'b\n' }] }),
    tool('t', 'execute', { input: 'php artisan test' }),
    { id: 'a', kind: 'agent', text: 'Done.' },
  ];
  const rows = rowsOf(list, meta('idle'));
  expect(rows.map((r) => r.kind)).toEqual(['item', 'steps', 'item', 'diff']);
  const steps = rows[1].kind === 'steps' ? rows[1].steps : null;
  expect(steps).toMatchObject({ read: 2, changed: 1, ran: 1, icons: ['file', 'pen', 'test'] });
  expect(stepsText(steps!, words.tr, true)).toBe('2 dosya okudu, 1’ini değiştirdi, bir komut çalıştırdı');
  expect(stepsText(steps!, words.en, false)).toBe('Read 2 files, changed 1, ran a command');
});

test('a change with no words after it comes before the next item', () => {
  const rows = rowsOf([tool('e1', 'edit', { diffs: [{ path: '/a/x', oldText: '', newText: 'b' }] }), { id: 'p', kind: 'permission', title: 'x', options: [] }], meta('permission'));
  expect(rows.map((r) => r.kind)).toEqual(['steps', 'diff', 'item']);
});

test('the fixture draws as rows, every item once', () => {
  const rows = rowsOf(items, chat.meta);
  const seen = rows.flatMap((r) => (r.kind === 'steps' ? r.items.map((i) => i.id) : r.kind === 'item' ? [r.item.id] : []));
  expect(seen.sort()).toEqual(items.map((i) => i.id).sort());
});

test('Turkish endings of numbers', () => {
  expect([1, 2, 3, 5, 6, 9, 10, 20, 40, 100].map((n) => `${n}’${trAccusative(n)}`)).toEqual(['1’ini', '2’sini', '3’ünü', '5’ini', '6’sını', '9’unu', '10’unu', '20’sini', '40’ını', '100’ünü']);
});

test('what the agent does now: the running step, and the plan\'s progress', () => {
  const list: Item[] = [{ id: 'pl', kind: 'plan', entries: [{ text: 'a', done: true }, { text: 'b', done: false }] }, tool('t', 'execute', { status: 'in_progress', note: 'Run the tests' })];
  expect(liveOf(list, meta('running'))).toEqual({ label: 'Run the tests', done: 1, total: 2 });
  expect(liveOf(list, meta('idle'))).toBeNull();
  expect(stepsOf([tool('s', 'search'), tool('s2', 'search')]).searched).toBe(2);
});

test('the hand-over: the words of the chat and the files changed; signed-in other accounts with room', () => {
  const text = transcriptOf(items);
  expect(text).toMatch(/^USER: Add a dark mode toggle/);
  expect(text).toMatch(/AGENT: /);
  expect(text).toMatch(/FILES CHANGED:\n- \/Users\/me\/shop\/src\/Settings\.tsx/);
  const a = (id: string, percent: number, signedIn = true) => ({ id, tool: 'claude', toolName: 'Claude Code', label: id, color: '', signedIn, usage: [{ percent }] });
  expect(handoverTargets([a('own', 10), a('full', 100), a('out', 5, false), a('ok', 40)], 'own').map((x) => x.id)).toEqual(['ok']);
});

test('a row of items that did not change draws the same after an update', () => {
  const before = rowsOf(itemsOf(chat), chat.meta);
  // A new answer streams in at the end: the items before it keep their objects.
  const later = apply(chat, { type: 'update', meta: chat.meta, order: [...chat.order, 'zz'], items: [{ id: 'zz', kind: 'agent', text: 'more' }] });
  const after = rowsOf(itemsOf(later), later.meta);
  const old = new Map(before.map((r) => [r.id, r]));
  const unchanged = after.filter((r) => old.has(r.id) && sameRow(old.get(r.id)!, r));
  expect(unchanged.length).toBeGreaterThanOrEqual(before.length - 2);
  expect(after.some((r) => r.id === 'zz' && !old.has('zz'))).toBe(true);
  // A changed item makes its row draw again; so does a steps row whose run changed.
  const firstItem = after.find((r) => r.kind === 'item')!;
  const changed = apply(later, { type: 'update', meta: chat.meta, order: later.order, items: [{ ...later.items.get(firstItem.id)!, text: 'edited' }] });
  const again = rowsOf(itemsOf(changed), changed.meta).find((r) => r.id === firstItem.id)!;
  expect(sameRow(firstItem, again)).toBe(false);
  const steps = after.find((r) => r.kind === 'steps');
  if (steps && steps.kind === 'steps') {
    expect(sameRow(steps, { ...steps, items: [...steps.items] })).toBe(true);
    expect(sameRow(steps, { ...steps, running: !steps.running })).toBe(false);
    expect(sameRow(steps, { ...steps, items: [...steps.items, steps.items[0]] })).toBe(false);
  }
  const diff = after.find((r) => r.kind === 'diff');
  if (diff && diff.kind === 'diff') {
    expect(sameRow(diff, { ...diff, diffs: diff.diffs.map((d) => ({ ...d })) })).toBe(true);
    expect(sameRow(diff, { ...diff, diffs: diff.diffs.map((d) => ({ ...d, newText: d.newText + 'x' })) })).toBe(false);
  }
  expect(sameRow(firstItem, { ...firstItem, id: 'other' })).toBe(false);
});
