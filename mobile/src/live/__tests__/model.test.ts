import type { ChatSummary } from '../../link/connection';
import type { AccountUsage } from '../../link/usage';
import type { InboxCard } from '../../now/inbox';
import { questionOf } from '../../now/model';
import { indexProject, projectOf } from '../../projects/model';
import { accountsProps, initialOf, liveProps, notifyEvents, percentText, urls, waitingProps, waitingTimeline } from '../model';
import { LIVE_WORDS } from '../words';

const T = LIVE_WORDS.tr;
const E = LIVE_WORDS.en;
const NOW = 1_000_000_000_000;
const chat = (key: string, state: string, more: Partial<ChatSummary> = {}): ChatSummary => ({ key, id: key, nickname: key, state, window: 'w', color: '#d97757', ...more });
const perm = (c: ChatSummary, item = 'p1'): InboxCard => ({
  kind: 'perm', key: `perm-${c.key}`, chat: c,
  q: questionOf({ id: item, kind: 'permission', title: 'Run npm install', detail: 'npm install zustand', options: [{ id: 'yes', label: 'Allow', kind: 'allow_once' }, { id: 'no', label: 'Deny', kind: 'reject_once' }] }),
});
const ask = (c: ChatSummary): InboxCard => ({
  kind: 'ask', key: `ask-${c.key}`, chat: c,
  q: questionOf({ id: 'q1', kind: 'permission', title: 'How should cents be rounded?', detail: '', options: [{ id: 'line', label: 'Every line', kind: 'choice' }, { id: 'total', label: 'The total', kind: 'choice' }] })!,
});
const account = (id: string, percents: number[], more: Partial<AccountUsage> = {}): AccountUsage => ({
  id, tool: 'claude', toolName: 'Claude', label: id, color: '#a78bfa', signedIn: true, plan: '', note: '', updatedAt: 0,
  usage: percents.map((percent, i) => ({ name: i ? 'winWeek' : 'win5h', percent, resetsAt: 0 })), ...more,
});
// A project in three steps: the first accepted, the second under way with two agents, one part in review.
const agent = (sessionId: string, live: string) => ({ sessionId, account: 'acc', nickname: sessionId, role: 'worker', started: 1, ended: null, live });
const shop = () => indexProject(projectOf({
  id: 'p', title: 'shop', rootId: 'r',
  items: [
    { id: 'r', title: 'shop', order: 'a' },
    { id: 's1', parent: 'r', order: 'b', title: 'Altyapı', status: 'accepted', blockedBy: [], blocked: [], criteria: [] },
    { id: 's2', parent: 'r', order: 'c', title: 'Özellikler', status: 'todo', blockedBy: ['s1'], blocked: [], criteria: [] },
    { id: 's3', parent: 'r', order: 'd', title: 'Yayın', status: 'todo', blockedBy: ['s2'], blocked: [], criteria: [] },
    { id: 'a', parent: 's2', order: 'a', title: 'A', status: 'running', blockedBy: [], blocked: [], criteria: [], runtime: { account: 'acc', chats: [agent('x', 'running')] } },
    { id: 'b', parent: 's2', order: 'b', title: 'B', status: 'running', blockedBy: [], blocked: [], criteria: [], runtime: { account: 'acc', chats: [agent('y', 'running')] } },
    { id: 'c', parent: 's2', order: 'c', title: 'C', status: 'toReview', updated: '2026-01-02', blockedBy: [], blocked: [], criteria: [] },
  ],
})!);

test('an initial is one letter, upper case in the phone\'s locale', () => {
  expect(initialOf('deli Recep')).toBe('D');
  expect(initialOf('  ')).toBe('?');
  expect(percentText(57.6, true)).toBe('%58');
  expect(percentText(57.6, false)).toBe('58%');
});

test('the Live Activity: an agent waiting comes first, with its command and how many wait', () => {
  const a = chat('Deli Recep', 'permission', { title: 'Dark mode' });
  const b = chat('Kalfa Nuri', 'permission');
  const run = chat('Uzun Hasan', 'running');
  const live = liveProps({ chats: [a, b, run], cards: [perm(a), ask(b)], projects: [shop()], computer: 'Mac mini', words: T, tr: true })!;
  expect(live.mode).toBe('wait');
  expect(live.title).toBe('Deli Recep izin istiyor');
  expect(live.sub).toBe('npm install zustand');
  expect(live.initial).toBe('D');
  expect(live.compact).toBe('2');
  expect(live.left).toBe('+1 bekleyen daha');
  expect(live.right).toBe('Mac mini');
  // A question says "asks", in English too.
  expect(liveProps({ chats: [b], cards: [ask(b)], projects: [], computer: '', words: E, tr: false })!.title).toBe('Kalfa Nuri asks');
});

test('the Live Activity: a project under way shows its step, its agents, its reviews and its segments', () => {
  const live = liveProps({ chats: [chat('x', 'running')], cards: [], projects: [shop()], computer: 'Mac mini', words: T, tr: true })!;
  expect(live.mode).toBe('project');
  expect(live.title).toBe('shop');
  expect(live.sub).toBe('Özellikler');
  expect(live.left).toBe('2. adım · 2 ajan birlikte');
  expect(live.right).toBe('1 inceleme');
  expect(live.segs).toHaveLength(3);
  expect(live.segs[0]).toBe(1);
  expect(live.big).toBe(live.compact);
  expect(live.big).toMatch(/^%\d+$/);
});

test('the Live Activity: agents at work, one by name or several by count; nothing ends it', () => {
  const one = liveProps({ chats: [chat('Kara Murat', 'running', { project: 'makierp', title: 'testler' }), chat('b', 'idle')], cards: [], projects: [], computer: 'Mac mini', words: T, tr: true })!;
  expect(one).toMatchObject({ mode: 'run', title: 'Kara Murat', sub: 'makierp · testler', initial: 'K', big: '1', small: 'ajan', compact: '1' });
  const many = liveProps({ chats: [chat('a', 'running', { lastActivity: 2, title: 'Tests' }), chat('b', 'starting', { lastActivity: 1 })], cards: [], projects: [], computer: '', words: T, tr: true })!;
  expect(many).toMatchObject({ mode: 'run', title: '2 ajan çalışıyor', sub: 'a · Tests', initial: '', compact: '2' });
  expect(liveProps({ chats: [chat('a', 'idle'), chat('b', 'error')], cards: [], projects: [], computer: '', words: T, tr: true })).toBeNull();
});

test('the waiting widget: one row per thing waiting, how long ago, and a link to each', () => {
  const a = chat('Deli Recep', 'permission', { lastActivity: NOW - 2 * 60000 });
  const b = chat('Kalfa Nuri', 'permission', { lastActivity: NOW - 5 * 60000 });
  const full: InboxCard = { kind: 'account', key: 'account-x', card: { kind: 'full', account: account('x', [100]) } };
  const p = waitingProps([perm(a), ask(b), full], T, NOW);
  expect(p.count).toBe(2);
  expect(p.rows.map((r) => [r.text, r.ago])).toEqual([['Deli Recep · izin', '2 dk'], ['Kalfa Nuri · soru', '5 dk']]);
  expect(p.rows[0].url).toBe(urls.chat('Deli Recep'));
  expect(p.inline).toBe('2 şey seni bekliyor');
  expect(waitingProps([], T, NOW)).toMatchObject({ count: 0, rows: [], inline: 'Bekleyen yok', empty: 'Bekleyen bir şey yok' });
  // The timeline counts on: an hour later the same row says an hour.
  const line = waitingTimeline([perm(a)], T, NOW);
  expect(line[0].date.getTime()).toBe(NOW);
  expect(line.find((e) => e.date.getTime() === NOW + 60 * 60000)!.props.rows[0].ago).toBe('1 sa');
  expect(waitingTimeline([], T, NOW)).toHaveLength(1);
});

test('the accounts widget: the fullest limit of each signed-in account, the fullest first', () => {
  const p = accountsProps([account('Home', [12, 47]), account('Work', [64, 31]), account('Out', [90], { signedIn: false }), account('None', [])], T, true);
  expect(p.rows.map((r) => [r.name, r.pct, r.window])).toEqual([['Claude Work', '%64', '5 saatlik'], ['Claude Home', '%47', 'haftalık']]);
  expect(p.url).toBe(urls.accounts);
});

test('notifications: nothing on the first look, then a permission once, a finished agent and a stopped one', () => {
  const prefs = { perm: true, done: true, error: true, now: true };
  const a = chat('Deli Recep', 'idle', { title: 'Dark mode' });
  const b = chat('Uzun Hasan', 'running', { title: 'Tests' });
  const c = chat('Varyemez', 'running');
  const first = notifyEvents(null, [a, b, c], [], prefs, 'Mac mini', T);
  expect(first.events).toEqual([]);

  const a2 = { ...a, state: 'permission' };
  const b2 = { ...b, state: 'idle' };
  const c2 = { ...c, state: 'error' };
  const next = notifyEvents(first.seen, [a2, b2, c2], [perm(a2)], prefs, 'Mac mini', T);
  expect(next.events.map((e) => [e.kind, e.title, e.body])).toEqual([
    ['perm', 'Deli Recep izin istiyor', 'npm install zustand · Mac mini'],
    ['done', 'Uzun Hasan bitirdi', 'Tests · Mac mini'],
    ['failed', 'Varyemez durdu', T.notify.failedText],
  ]);
  expect(next.events[0].answer).toEqual({ item: 'p1', allow: 'yes', deny: 'no' });
  expect(next.events[0].timeSensitive).toBe(true);

  // The same question is not told twice, even when the list comes late after a reconnection.
  expect(notifyEvents(next.seen, [a2, b2, c2], [perm(a2)], prefs, 'Mac mini', T).events).toEqual([]);
  const late = notifyEvents(next.seen, [], [], prefs, 'Mac mini', T);
  expect(notifyEvents(late.seen, [a2, b2, c2], [perm(a2)], prefs, 'Mac mini', T).events).toEqual([]);
  // A new question in the same chat is; an answered one is forgotten and its notification goes.
  expect(notifyEvents(next.seen, [a2], [perm(a2, 'p2')], prefs, '', T).events.map((e) => e.kind)).toEqual(['perm']);
  expect(notifyEvents(next.seen, [{ ...a2, state: 'running' }], [], prefs, '', T).answered).toEqual(['Deli Recep']);
});

test('notifications follow the settings: each kind can be turned off, and "show at once" too', () => {
  const off = { perm: false, done: false, error: false, now: false };
  const a = chat('a', 'running');
  const seen = notifyEvents(null, [a], [], off, '', T).seen;
  const a2 = { ...a, state: 'permission' };
  expect(notifyEvents(seen, [a2], [perm(a2)], off, '', T).events).toEqual([]);
  expect(notifyEvents(seen, [{ ...a, state: 'idle' }], [], off, '', T).events).toEqual([]);
  expect(notifyEvents(seen, [{ ...a, state: 'error' }], [], off, '', T).events).toEqual([]);
  const quiet = notifyEvents(seen, [a2], [perm(a2)], { ...off, perm: true }, '', T).events;
  expect(quiet.map((e) => [e.kind, e.timeSensitive])).toEqual([['perm', false]]);
  // A question has no Allow or Deny on its notification.
  const b2 = { ...a, state: 'permission' };
  expect(notifyEvents(seen, [b2], [ask(b2)], { ...off, perm: true }, '', T).events[0]).toMatchObject({ kind: 'ask', answer: null });
});

test('notifications: a question that waited before the app looked is not told when it arrives late', () => {
  const prefs = { perm: true, done: true, error: true, now: false };
  const a = chat('a', 'permission');
  const b = chat('b', 'idle');
  // The first look: a waits, but its question has not come yet.
  const first = notifyEvents(null, [a, b], [{ kind: 'perm', key: 'perm-a', chat: a, q: null }], prefs, '', T);
  const late = notifyEvents(first.seen, [a, b], [perm(a)], prefs, '', T);
  expect(late.events).toEqual([]);
  // b starts waiting after the first look: told once its question comes.
  const b2 = { ...b, state: 'permission' };
  const pending = notifyEvents(late.seen, [a, b2], [perm(a), { kind: 'perm', key: 'perm-b', chat: b2, q: null }], prefs, '', T);
  expect(pending.events).toEqual([]);
  expect(notifyEvents(pending.seen, [a, b2], [perm(a), perm(b2)], prefs, '', T).events.map((e) => e.chat)).toEqual(['b']);
});
