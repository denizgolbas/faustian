// What the parts outside the app show, worked out from what the computer said: the Live Activity's
// mood and words, the widgets' rows (with a timeline, so "2 dk" keeps counting after the app
// sleeps), and which notifications a change in the chats calls for. No native code here, so the
// tests run it directly.
import type { ChatSummary } from '../link/connection';
import type { AccountUsage } from '../link/usage';
import type { InboxCard } from '../now/inbox';
import { ago, fullest, nowGroups, type Question } from '../now/model';
import type { Indexed } from '../projects/model';
import { cardOf } from '../projects/view';
import type { AccountRow, AccountsProps } from './AccountsWidget';
import type { LiveProps } from './LiveActivity';
import type { WaitingProps, WaitingRow } from './WaitingWidget';
import type { LWords } from './words';

const fill = (text: string, ...args: (string | number)[]) => text.replace(/\{(\d)\}/g, (_, i) => String(args[Number(i)] ?? ''));

/** The first letter of a name, in the phone's locale (i → İ in Turkish), as the app's avatars show it. */
export function initialOf(name: string): string {
  const ch = Array.from(String(name || '?').trim())[0] || '?';
  return ch.toLocaleUpperCase();
}

/** A colour the widgets can draw: the account's own when it is a plain hex colour. */
export const colorOf = (c: unknown) => (typeof c === 'string' && /^#[0-9a-f]{6}$/i.test(c) ? c : '#a78bfa');

/** "%58" in Turkish, "58%" in English. */
export const percentText = (n: number, tr: boolean) => (tr ? `%${Math.round(n)}` : `${Math.round(n)}%`);

/** The app's links (Expo Router paths under the faustian:// scheme). */
export const urls = {
  now: 'faustian:///',
  accounts: 'faustian:///hesaplar',
  chat: (key: string) => `faustian:///chat/${encodeURIComponent(key)}`,
  project: (id: string) => `faustian:///project/${encodeURIComponent(id)}`,
  item: (project: string, item: string) => `faustian:///project/${encodeURIComponent(project)}/item/${encodeURIComponent(item)}`,
};

/** The command a permission is for, else its question or title (the inbox's commandOf, without the hooks). */
function whatOf(q: Question | null): string {
  if (!q) { return ''; }
  if (q.code) { return q.text; }
  if (q.item.toolKind === 'execute' && q.item.title) { return String(q.item.title).trim(); }
  return q.text;
}

export interface LiveInput {
  chats: ChatSummary[];
  cards: InboxCard[];
  projects: Indexed[];
  /** The computer's name: "Mac mini". */
  computer: string;
  words: LWords;
  tr: boolean;
}

/**
 * The Live Activity's content, or null when nothing runs and nothing waits (the activity ends).
 * An agent waiting for the user comes first, then a project under way, then the agents at work.
 */
export function liveProps({ chats, cards, projects, computer, words, tr }: LiveInput): LiveProps | null {
  const W = words.live;
  const running = nowGroups(chats).running;
  const runText = running.length === 0 ? '' : running.length === 1 ? W.one : fill(W.many, running.length);
  const base = { percent: -1, segs: [] as number[], left: '', right: '', small: '', stale: W.stale };

  const waits = cards.filter((c): c is Extract<InboxCard, { kind: 'perm' | 'ask' }> => c.kind === 'perm' || c.kind === 'ask');
  if (waits.length) {
    const first = waits[0];
    const chat = first.chat;
    return {
      ...base,
      mode: 'wait',
      initial: initialOf(chat.nickname),
      color: colorOf(chat.color),
      title: fill(first.kind === 'ask' ? W.question : W.asks, chat.nickname),
      sub: whatOf(first.q) || String(chat.title || ''),
      big: String(waits.length),
      left: waits.length > 1 ? fill(W.waitingMore, waits.length - 1) : runText,
      right: computer,
      compact: String(waits.length),
      url: urls.chat(chat.key),
    };
  }

  // A project with agents at work on it, the busiest first.
  const busy = projects
    .map((P) => ({ P, c: cardOf(P) }))
    .filter((x) => x.c.agents.length > 0 && x.c.where.kind !== 'done')
    .sort((a, b) => b.c.agents.length - a.c.agents.length || b.c.percent - a.c.percent);
  if (busy.length) {
    const { P, c } = busy[0];
    const w = c.where;
    const step = w.kind === 'step' ? fill(W.step, w.n) : '';
    const agents = c.agents.length === 1 ? W.oneAgent : fill(W.together, c.agents.length);
    const reviews = c.pill && c.pill.kind === 'review' ? (c.pill.n === 1 ? W.review1 : fill(W.reviews, c.pill.n)) : '';
    const pct = percentText(c.percent, tr);
    return {
      ...base,
      mode: 'project',
      initial: '',
      color: '',
      title: P.title,
      sub: w.kind === 'step' || w.kind === 'one' ? w.title : computer,
      big: pct,
      percent: c.percent,
      segs: c.segs,
      left: [step, agents].filter(Boolean).join(' · '),
      right: reviews,
      compact: pct,
      url: urls.project(P.id),
    };
  }

  if (running.length) {
    const first = running[0];
    const what = [first.project, first.title].filter(Boolean).join(' · ');
    const one = running.length === 1;
    return {
      ...base,
      mode: 'run',
      initial: one ? initialOf(first.nickname) : '',
      color: one ? colorOf(first.color) : '',
      title: one ? first.nickname : runText,
      sub: one ? what : [first.nickname, first.title].filter(Boolean).join(' · '),
      big: String(running.length),
      small: W.agents,
      left: one ? '' : what && first.project ? String(first.project) : '',
      right: computer,
      compact: String(running.length),
      url: one ? urls.chat(first.key) : urls.now,
    };
  }
  return null;
}

/** When a card started waiting, ms: the chat's last activity, a review's last change. */
export function sinceOf(card: InboxCard): number {
  if (card.kind === 'review') { return Date.parse(card.it.updated) || 0; }
  if (card.kind === 'account') { return 0; }
  return Number(card.chat.lastActivity) || 0;
}

/** One row of the waiting widget, or null for a card it does not count (a full account). */
function rowOf(card: InboxCard, words: LWords, now: number): WaitingRow | null {
  const K = words.widget.kinds;
  if (card.kind === 'account') { return null; }
  if (card.kind === 'review') {
    return { initial: initialOf(card.who.name), name: card.who.name, color: colorOf(card.who.color), text: `${card.who.name} · ${K.review}`, ago: ago(sinceOf(card), words.ago, now), url: urls.item(card.P.id, card.it.id) };
  }
  return { initial: initialOf(card.chat.nickname), name: card.chat.nickname, color: colorOf(card.chat.color), text: `${card.chat.nickname} · ${K[card.kind]}`, ago: ago(sinceOf(card), words.ago, now), url: urls.chat(card.chat.key) };
}

/** The waiting widget's content at a moment. */
export function waitingProps(cards: InboxCard[], words: LWords, now = Date.now()): WaitingProps {
  const rows = cards.map((c) => rowOf(c, words, now)).filter((r): r is WaitingRow => !!r);
  return {
    title: words.widget.waiting,
    count: rows.length,
    rows: rows.slice(0, 3),
    empty: words.widget.nothing,
    inline: rows.length ? fill(words.widget.inline, rows.length) : words.widget.inline0,
    url: urls.now,
  };
}

/**
 * The waiting widget's timeline: the same rows with their "2 dk" worked out for each of the next
 * minutes, then more sparsely up to a day, so the times keep counting while the app sleeps.
 */
export function waitingTimeline(cards: InboxCard[], words: LWords, now = Date.now()): { date: Date; props: WaitingProps }[] {
  const mins = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240, 360, 720, 1440];
  // Without anything waiting there is nothing to count: one entry is enough.
  const steps = cards.some((c) => c.kind !== 'account') ? mins : [0];
  return steps.map((m) => {
    const at = now + m * 60000;
    return { date: new Date(at), props: waitingProps(cards, words, at) };
  });
}

/** The accounts widget's content: each account with a reading, the fullest first. */
export function accountsProps(accounts: AccountUsage[], words: LWords, tr: boolean): AccountsProps {
  const rows: AccountRow[] = [];
  for (const a of accounts) {
    if (!a.signedIn) { continue; }
    const w = fullest(a);
    if (!w) { continue; }
    rows.push({
      // "Claude Work": the tool's short name, as the widget has little room.
      name: [String(a.toolName || '').replace(/\s+(Code|CLI)$/i, ''), a.label].filter(Boolean).join(' '),
      color: colorOf(a.color),
      percent: Math.max(0, w.percent),
      pct: percentText(w.percent, tr),
      window: [words.widget.windows[w.name] || '', w.group || ''].filter(Boolean).join(' · '),
    });
  }
  rows.sort((x, y) => y.percent - x.percent);
  return { title: words.widget.accounts, rows, empty: words.widget.noAccounts, url: urls.accounts };
}

// ---- Notifications ----

export interface NotifyPrefs { perm: boolean; done: boolean; error: boolean; now: boolean }

export interface NotifyEvent {
  kind: 'perm' | 'ask' | 'done' | 'failed';
  /** Replaces an older one for the same chat and kind. */
  id: string;
  chat: string;
  title: string;
  body: string;
  /** Breaks through Focus ("Hemen göster"). */
  timeSensitive: boolean;
  /** For Allow and Deny on the notification: the permission item and its two once-only options. */
  answer: { item: string; allow: string; deny: string } | null;
  url: string;
}

/**
 * What the last look at the chats saw: each chat's state, the questions already told, and the
 * chats that already waited at the first look but whose question had not come yet (`quiet`).
 */
export interface NotifySeen { states: Record<string, string>; told: string[]; quiet: string[] }

const AT_WORK = new Set(['running', 'starting']);
const AT_REST = new Set(['idle', 'ready', 'sleeping']);

/**
 * The notifications a change in the chats calls for, and what is seen now. The first look tells
 * nothing (what waited before the app opened is on Şimdi). A permission or a question is told once
 * its question is known; an agent is done when it goes from working to ready; one that stopped
 * with an error is told once.
 */
export function notifyEvents(prev: NotifySeen | null, chats: ChatSummary[], cards: InboxCard[], prefs: NotifyPrefs, computer: string, words: LWords): { events: NotifyEvent[]; seen: NotifySeen; answered: string[] } {
  const N = words.notify;
  const states: Record<string, string> = {};
  for (const c of chats) { states[c.key] = c.state; }
  const waits = cards.filter((c): c is Extract<InboxCard, { kind: 'perm' | 'ask' }> => (c.kind === 'perm' || c.kind === 'ask') && !!c.q);
  const toldNow = waits.map((c) => `${c.chat.key}\n${c.q!.item.id}`);
  const chatOfTold = (t: string) => t.slice(0, t.indexOf('\n'));
  // A question still waiting stays told, and so does one whose chat is not in the list (a list
  // that comes late after a reconnection); one answered is forgotten, and its notification goes.
  const gone = (prev?.told || []).filter((t) => !toldNow.includes(t) && chatOfTold(t) in states);
  const told = [...new Set([...(prev?.told || []).filter((t) => !gone.includes(t)), ...toldNow])];
  const answered = [...new Set(gone.map(chatOfTold))].filter((k) => !toldNow.some((t) => chatOfTold(t) === k));
  // What waited before the first look is on Şimdi already: it is not told, even when its question
  // comes a moment later.
  const unknown = chats.filter((c) => c.state === 'permission' && !waits.some((w) => w.chat.key === c.key)).map((c) => c.key);
  if (!prev) { return { events: [], seen: { states, told, quiet: unknown }, answered: [] }; }
  const quiet = (prev.quiet || []).filter((k) => unknown.includes(k));
  const seen = { states, told, quiet };

  const events: NotifyEvent[] = [];
  const where = (text: string) => [text, computer].filter(Boolean).join(' · ');
  if (prefs.perm) {
    for (const c of waits) {
      if (prev.told.includes(`${c.chat.key}\n${c.q!.item.id}`) || (prev.quiet || []).includes(c.chat.key)) { continue; }
      const q = c.q!;
      const ask = c.kind === 'ask';
      events.push({
        kind: ask ? 'ask' : 'perm',
        id: `wait\n${c.chat.key}`,
        chat: c.chat.key,
        title: fill(ask ? N.question : N.asks, c.chat.nickname),
        body: where(whatOf(q) || String(c.chat.title || '')),
        timeSensitive: prefs.now,
        answer: !ask && q.pair ? { item: q.item.id, allow: q.pair.allow.id, deny: q.pair.deny.id } : null,
        url: urls.chat(c.chat.key),
      });
    }
  }
  for (const c of chats) {
    const was = prev.states[c.key];
    if (!was || was === c.state) { continue; }
    if (prefs.done && AT_WORK.has(was) && AT_REST.has(c.state)) {
      events.push({ kind: 'done', id: `done\n${c.key}`, chat: c.key, title: fill(N.done, c.nickname), body: where(String(c.title || '')), timeSensitive: false, answer: null, url: urls.chat(c.key) });
    }
    if (prefs.error && c.state === 'error') {
      events.push({ kind: 'failed', id: `failed\n${c.key}`, chat: c.key, title: fill(N.failed, c.nickname), body: N.failedText, timeSensitive: false, answer: null, url: urls.chat(c.key) });
    }
  }
  return { events, seen, answered };
}
