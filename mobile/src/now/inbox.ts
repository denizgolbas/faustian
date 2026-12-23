// Şimdi's inbox: what needs the user, one card each, the most urgent first. A permission for a
// command, a question with choices, a project item waiting for a look, an agent that stopped with
// an error, an account that is full or signed out.
import { waitingPermission } from '../chat/model';
import type { ChatSummary } from '../link/connection';
import type { AccountUsage } from '../link/usage';
import { useProjects } from '../projects/data';
import { lastChat, reviewQueue, type Indexed, type Item } from '../projects/model';
import { useLink } from '../state';
import { usePendingCount } from './decide';
import { useAccounts, useFollowed } from './hooks';
import { accountCards, nowGroups, questionOf, type AccountCard, type Question } from './model';

export type InboxCard =
  /** A permission: a command (or another action) with Deny and Allow; `q` is null until the chat arrives. */
  | { kind: 'perm'; key: string; chat: ChatSummary; q: Question | null }
  /** A question with its choices. */
  | { kind: 'ask'; key: string; chat: ChatSummary; q: Question }
  /** A project item done and waiting for the user's look. */
  | { kind: 'review'; key: string; P: Indexed; it: Item; who: { name: string; color?: string; tool?: string } }
  /** An agent that stopped with an error. */
  | { kind: 'crashed'; key: string; chat: ChatSummary }
  /** An account that stops its agents: full or signed out. */
  | { kind: 'account'; key: string; card: AccountCard };

/** The project items in review, with who did each (the worker's chat, open or not). */
export function reviewCards(projects: Indexed[], chats: ChatSummary[], accounts: { id: string; tool: string; color: string }[]): InboxCard[] {
  return reviewQueue(projects).map(({ P, it }) => {
    const worker = lastChat(it, 'worker');
    const open = worker ? chats.find((c) => c.sessionId === worker.sessionId) : undefined;
    const acc = worker ? accounts.find((a) => a.id === worker.account) : undefined;
    return {
      kind: 'review' as const,
      key: `review-${P.id}-${it.id}`,
      P,
      it,
      who: { name: open?.nickname || worker?.nickname || P.title, color: open?.color || acc?.color, tool: open?.tool || acc?.tool },
    };
  });
}

/** Puts the inbox in order from what the computer said (no hooks: the tests call it). */
export function inboxOf(chats: ChatSummary[], followed: Map<string, any>, reviews: InboxCard[], accounts: AccountUsage[]): InboxCard[] {
  const g = nowGroups(chats);
  const perms: InboxCard[] = [];
  const asks: InboxCard[] = [];
  for (const chat of g.waiting) {
    const full = followed.get(chat.key);
    const q = questionOf(full ? waitingPermission(full) : null);
    if (q && !q.pair && q.choices.length) { asks.push({ kind: 'ask', key: `ask-${chat.key}`, chat, q }); }
    else { perms.push({ kind: 'perm', key: `perm-${chat.key}`, chat, q }); }
  }
  const crashed: InboxCard[] = g.failed.map((chat) => ({ kind: 'crashed', key: `crashed-${chat.key}`, chat }));
  const acc: InboxCard[] = accountCards(accounts).map((card) => ({ kind: 'account', key: `account-${card.account.id}`, card }));
  return [...perms, ...asks, ...reviews, ...crashed, ...acc];
}

/** Şimdi's cards, live: the waiting chats are followed while `active` (Şimdi on screen). */
export function useInbox(active: boolean): { cards: InboxCard[]; accounts: AccountUsage[] } {
  const link = useLink();
  const projects = useProjects();
  const accounts = useAccounts(active);
  const g = nowGroups(link.chats);
  const followed = useFollowed(g.waiting.map((c) => c.key), active);
  const online = link.status === 'online';
  const reviews = reviewCards(projects.projects, link.chats, projects.accounts);
  return { cards: inboxOf(link.chats, followed, reviews, online ? accounts : []), accounts };
}

/** How many things wait for the user, for the tab's badge: permissions, questions, reviews, stopped agents. */
export function useInboxCount(): number {
  const link = useLink();
  const { projects } = useProjects();
  const g = nowGroups(link.chats);
  const answered = usePendingCount();
  return Math.max(0, g.waiting.length - answered) + g.failed.length + reviewQueue(projects).length;
}

/**
 * The command a permission is for, to show in code type: the one-line command, or the title of a
 * command whose detail is longer (a tool of kind `execute`); '' when it is not a command.
 */
export function commandOf(q: Question | null): string {
  if (!q) { return ''; }
  if (q.code) { return q.text; }
  return q.item.toolKind === 'execute' ? String(q.item.title || '').trim() : '';
}
