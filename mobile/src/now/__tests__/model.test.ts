import { accountCards, ago, nowGroups, questionOf, roomOf, routeOf } from '../model';
import type { ChatSummary } from '../../link/connection';
import type { AccountUsage } from '../../link/usage';

const chat = (key: string, state: string, lastActivity = 0, more: Partial<ChatSummary> = {}): ChatSummary => ({ key, id: key, nickname: key, state, window: 'w', lastActivity, ...more });
const account = (id: string, percents: number[], more: Partial<AccountUsage> = {}): AccountUsage => ({
  id, tool: 'claude', toolName: 'Claude', label: id, color: '', signedIn: true, plan: '', note: '', updatedAt: 0,
  usage: percents.map((percent) => ({ name: 'win5h', percent, resetsAt: 0 })), ...more,
});

test('Şimdi puts waiting, failed, working and the rest apart, the latest first', () => {
  const g = nowGroups([chat('a', 'idle', 5), chat('b', 'permission', 1), chat('c', 'running', 1), chat('d', 'starting', 9), chat('e', 'error'), chat('f', 'idle', 7, { sleeping: true }), chat('g', 'closed')]);
  expect(g.waiting.map((c) => c.key)).toEqual(['b']);
  expect(g.failed.map((c) => c.key)).toEqual(['e']);
  expect(g.running.map((c) => c.key)).toEqual(['d', 'c']);
  expect(g.rest.map((c) => c.key)).toEqual(['f', 'a']);
});

test('an agent\'s chats at work fold into the chat that started them while it works too', () => {
  const g = nowGroups([
    chat('mine', 'running', 5),
    chat('kid', 'running', 9, { startedByAgent: true, parentKey: 'mine' }),
    chat('grandkid', 'starting', 8, { startedByAgent: true, parentKey: 'kid' }),
    chat('asks', 'permission', 7, { startedByAgent: true, parentKey: 'mine' }),
    chat('idleTop', 'idle', 1),
    chat('alone', 'running', 3, { startedByAgent: true, parentKey: 'idleTop' }),
    chat('lost', 'running', 2, { startedByAgent: true }),
  ]);
  expect(g.running.map((c) => c.key)).toEqual(['mine', 'alone', 'lost']);
  expect(g.helpers.map((c) => c.key).sort()).toEqual(['grandkid', 'kid']);
  expect(g.waiting.map((c) => c.key)).toEqual(['asks']);
  // The user wants them flat (faustian.chats.flatList): none is folded.
  const flat = nowGroups([chat('mine', 'running', 5), chat('kid', 'running', 9, { startedByAgent: true, parentKey: 'mine', listFlat: true })]);
  expect(flat.running.map((c) => c.key)).toEqual(['kid', 'mine']);
  expect(flat.helpers).toEqual([]);
});

test('an account that is signed out or at 100% gets a card; the others count as room', () => {
  const accounts = [account('full', [40, 100]), account('ok', [41]), account('out', [10], { signedIn: false }), account('expired', [5], { note: 'signInExpired' }), account('low', [10])];
  expect(accountCards(accounts).map((c) => [c.kind, c.account.id])).toEqual([['out', 'out'], ['out', 'expired'], ['full', 'full']]);
  expect(accountCards(accounts).find((c) => c.kind === 'full')!.window!.percent).toBe(100);
  expect(roomOf(accounts)).toEqual([{ name: 'Claude low', percent: 10 }, { name: 'Claude ok', percent: 41 }]);
  expect(roomOf([account('none', [])])).toEqual([]);
});

test('how long ago, short', () => {
  const w = { justNow: 'now', min: '{0} min', hour: '{0} h', day: '{0} d', yesterday: 'yesterday' };
  const now = 1_000_000_000_000;
  expect(ago(0, w, now)).toBe('');
  expect(ago(now - 20_000, w, now)).toBe('now');
  expect(ago(now - 14 * 60_000, w, now)).toBe('14 min');
  expect(ago(now - 2 * 3600_000, w, now)).toBe('2 h');
  expect(ago(now - 30 * 3600_000, w, now)).toBe('yesterday');
  expect(ago(now - 5 * 86400_000, w, now)).toBe('5 d');
});

test('a waiting permission becomes a command with Deny and Allow, or a question with its choices', () => {
  const command = questionOf({ id: 'p', kind: 'permission', title: 'Run npm install', detail: 'npm install --save zustand', options: [
    { id: 'allow', label: 'Allow', kind: 'allow_once' }, { id: 'always', label: 'Always', kind: 'allow_always' }, { id: 'deny', label: 'Deny', kind: 'reject_once' }] })!;
  expect(command.code).toBe(true);
  expect(command.text).toBe('npm install --save zustand');
  expect(command.pair).toEqual({ deny: { id: 'deny', label: 'Deny' }, allow: { id: 'allow', label: 'Allow' } });
  const question = questionOf({ id: 'q', kind: 'permission', title: 'Keep 2.3 in the personal group?', options: [{ id: '1', label: 'Keep it', kind: 'other' }, { id: '2', label: 'Move it', kind: 'other' }] })!;
  expect(question.code).toBe(false);
  expect(question.pair).toBeNull();
  expect(question.choices.map((c) => c.label)).toEqual(['Keep it', 'Move it']);
  const asked = questionOf({ id: 'r', kind: 'permission', title: 'How should cents be rounded?', detail: 'Rounding each line can move the total.', options: [{ id: 'a', label: 'Each line', kind: 'choice' }, { id: 'b', label: 'The total', kind: 'choice' }] })!;
  expect(asked.code).toBe(false);
  expect(asked.text).toBe('How should cents be rounded?');
  expect(questionOf(null)).toBeNull();
});

test('which way an address goes', () => {
  expect(routeOf('http://192.168.1.20:8719')).toBe('lan');
  expect(routeOf('http://100.101.5.6:8719')).toBe('tailscale');
  expect(routeOf('https://mac.tail1234.ts.net')).toBe('tailscale');
  expect(routeOf('https://abc.trycloudflare.com')).toBe('tunnel');
  expect(routeOf('http://127.0.0.1:50197')).toBe('local');
  expect(routeOf('not a url')).toBe('lan');
});
