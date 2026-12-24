import { canMark, followedChats, isImportant, isStarred, setMark } from '../follow';
import { FOLLOW_WORDS } from '../followWords';
import type { ChatSummary } from '../../link/connection';

const chat = (key: string, lastActivity = 0, more: Partial<ChatSummary> = {}): ChatSummary => ({ key, id: key, nickname: key, state: 'idle', window: 'w', lastActivity, ...more });

test('Takipte: the followed chats, important first, then the latest; closed ones left out', () => {
  const list = followedChats([
    chat('plain', 9),
    chat('old', 1, { starred: true }),
    chat('new', 8, { starred: true }),
    chat('flagged', 2, { starred: true, important: true }),
    chat('onlyImportant', 7, { important: true }),
    chat('gone', 9, { starred: true, state: 'closed' }),
    // A chat an agent started is in Takipte too when it is followed.
    chat('kid', 5, { starred: true, startedByAgent: true, parentKey: 'plain' }),
  ]);
  expect(list.map((c) => c.key)).toEqual(['flagged', 'new', 'kid', 'old']);
});

test('the marks are read only when they are true', () => {
  expect(isStarred(chat('a', 0, { starred: true }))).toBe(true);
  expect(isStarred(chat('a', 0, { starred: 'yes' }))).toBe(false);
  expect(isImportant(chat('a', 0, { important: true }))).toBe(true);
  expect(isImportant(undefined)).toBe(false);
  expect(followedChats([chat('a'), chat('b', 0, { important: true })])).toEqual([]);
});

test('a mark goes to the computer as a flag request, only when it says it can', async () => {
  const sent: unknown[] = [];
  const conn = { features: ['resume', 'flags'], request: async (m: unknown) => { sent.push(m); return { ok: true }; } };
  expect(canMark(conn)).toBe(true);
  expect(await setMark(conn, 'w:c1', 'starred', true)).toEqual({ ok: true });
  expect(sent).toEqual([{ t: 'flag', chat: 'w:c1', flag: 'starred', on: true }]);
  const older = { features: ['resume'], request: async () => ({ ok: true }) };
  expect(canMark(older)).toBe(false);
  expect(await setMark(older, 'w:c1', 'important', true)).toEqual({ ok: false, error: 'unsupported' });
  expect(canMark(null)).toBe(false);
});

test('the words of the marks are there in both languages', () => {
  expect(Object.keys(FOLLOW_WORDS.tr)).toEqual(Object.keys(FOLLOW_WORDS.en));
  expect(FOLLOW_WORDS.tr.group).toBe('Takipte');
  expect(FOLLOW_WORDS.tr.follow).toBe('Takip et');
});
