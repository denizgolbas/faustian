// The owner's marks on the computer's chats (extension/chatflags.js): followed (`starred`, the star:
// Şimdi keeps them in Takipte) and important (`important`, a flag: first in Takipte, and beside the
// chat's name). The computer keeps them; the phone shows them and sets them with
// `{ t: 'flag', chat, flag, on }` when the computer says it can (`flags` in `ready`). No screen
// here, so the tests run it in Node.
import type { ChatSummary } from '../link/connection';

export type Mark = 'starred' | 'important';

export const isStarred = (c: ChatSummary | undefined | null): boolean => !!c && c.starred === true;
export const isImportant = (c: ChatSummary | undefined | null): boolean => !!c && c.important === true;

const latest = (a: ChatSummary, b: ChatSummary) => (Number(b.lastActivity) || 0) - (Number(a.lastActivity) || 0) || String(a.nickname).localeCompare(String(b.nickname));

/**
 * Takipte: the followed chats that are open, important first, then the latest. A chat an agent
 * started (folded under its starter elsewhere) is here as well when it is followed.
 */
export function followedChats(chats: ChatSummary[]): ChatSummary[] {
  return chats.filter((c) => isStarred(c) && c.state !== 'closed').sort((a, b) => Number(isImportant(b)) - Number(isImportant(a)) || latest(a, b));
}

type Asker = { features: string[]; request(m: { t: string; [k: string]: unknown }, timeout?: number): Promise<{ ok: boolean; error?: string }> } | null | undefined;

/** Whether the computer takes the phone's marks (an older one only lists its chats). */
export const canMark = (conn: Asker): boolean => !!conn && conn.features.includes('flags');

/** Sets or clears a mark of a chat on the computer; gives whether it got there, and why not. */
export async function setMark(conn: Asker, chat: string, flag: Mark, on: boolean): Promise<{ ok: boolean; error?: string }> {
  if (!conn || !canMark(conn)) { return { ok: false, error: 'unsupported' }; }
  return conn.request({ t: 'flag', chat, flag, on }, 15000);
}
