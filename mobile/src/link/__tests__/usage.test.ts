// The accounts' limits as the app takes them from a computer (usage.ts).
import { accountsOf, levelOf, resetText } from '../usage';

test('an answer is checked: odd fields dropped, numbers made numbers', () => {
  const got = accountsOf([
    { id: 'a', tool: 'claude', toolName: 'Claude Code', label: 'Work', color: '#d97757', signedIn: true, plan: 'Max', note: '', updatedAt: 5, email: 'me@example.com',
      usage: [{ name: 'win5h', percent: 30.4, resetsAt: 100 }, { name: 'winWeek', group: 'Fable', percent: -3, resetsAt: null }, { percent: 9 }] },
  ]);
  expect(got).toEqual([{
    id: 'a', tool: 'claude', toolName: 'Claude Code', label: 'Work', color: '#d97757', signedIn: true, plan: 'Max', note: '', updatedAt: 5,
    usage: [{ name: 'win5h', percent: 30.4, resetsAt: 100 }, { name: 'winWeek', group: 'Fable', percent: 0, resetsAt: 0 }],
  }]);
});

test('an older computer, which sends no limits, shows none', () => {
  expect(accountsOf([{ id: 'a', toolName: 'Claude Code', label: 'Work', color: '#d97757' }])).toEqual([]);
  expect(accountsOf(null)).toEqual([]);
  expect(accountsOf({ accounts: [] })).toEqual([]);
});

test('colours as the accounts panel: amber from 60%, red from 80%', () => {
  expect([0, 59.9, 60, 79, 80, 100].map(levelOf)).toEqual(['ok', 'ok', 'warn', 'warn', 'bad', 'bad']);
});

test('when a limit resets: today, tomorrow, or the weekday', () => {
  const words = { today: 'today', tomorrow: 'tomorrow' };
  const now = new Date(2026, 11, 21, 10, 0);
  expect(resetText(new Date(2026, 11, 21, 14, 30).getTime(), words, 'en-GB', now)).toBe('today 14:30');
  expect(resetText(new Date(2026, 11, 22, 9, 0).getTime(), words, 'en-GB', now)).toBe('tomorrow 09:00');
  expect(resetText(new Date(2026, 11, 25, 9, 0).getTime(), words, 'en-GB', now)).toBe('Friday 09:00');
});
