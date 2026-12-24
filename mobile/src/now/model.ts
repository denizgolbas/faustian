// What Şimdi shows, from the computer's chats and accounts: who waits for the user, what failed,
// which account is full or signed out, who works, and where the user left off. No screen here, so
// the tests run it in Node.
import type { ChatSummary } from '../link/connection';
import type { AccountUsage, UsageWindow } from '../link/usage';
import type { Item } from '../chat/model';

export interface NowGroups {
  /** Waiting for a permission answer. */
  waiting: ChatSummary[];
  /** Stopped with an error. */
  failed: ChatSummary[];
  /** At work: running or starting. */
  running: ChatSummary[];
  /** Ready or asleep, the latest first: where the user left off. */
  rest: ChatSummary[];
  /**
   * At work, folded into `running`'s chat that started them (an agent's start, while that one is at
   * work too): counted on the live strip, not shown one by one. Waiting or failed ones are never folded.
   */
  helpers: ChatSummary[];
}

const byName = (a: ChatSummary, b: ChatSummary) => String(a.nickname).localeCompare(String(b.nickname));
const latest = (a: ChatSummary, b: ChatSummary) => (Number(b.lastActivity) || 0) - (Number(a.lastActivity) || 0) || byName(a, b);

const atWork = (c: ChatSummary | undefined) => !!c && (c.state === 'running' || c.state === 'starting');

/** The chat an agent's chat folds into: the top of its chain of starts, when that one is at work; else none. */
function foldedInto(c: ChatSummary, byKey: Map<string, ChatSummary>): ChatSummary | null {
  if (!c.startedByAgent || c.listFlat) { return null; }
  const seen = new Set<string>();
  let at: ChatSummary | undefined = c;
  while (at && at.startedByAgent && at.parentKey && !seen.has(at.key)) { seen.add(at.key); at = byKey.get(at.parentKey); }
  return at && at !== c && !at.startedByAgent && atWork(at) ? at : null;
}

export function nowGroups(chats: ChatSummary[]): NowGroups {
  const g: NowGroups = { waiting: [], failed: [], running: [], rest: [], helpers: [] };
  const byKey = new Map(chats.map((c) => [c.key, c]));
  for (const c of chats) {
    if (c.state === 'permission') { g.waiting.push(c); }
    else if (c.state === 'error') { g.failed.push(c); }
    else if (atWork(c)) { (foldedInto(c, byKey) ? g.helpers : g.running).push(c); }
    else if (c.state !== 'closed') { g.rest.push(c); }
  }
  g.waiting.sort(latest);
  g.failed.sort(latest);
  g.running.sort(latest);
  g.rest.sort(latest);
  return g;
}

/** An account's fullest window. */
export function fullest(a: AccountUsage): UsageWindow | null {
  return a.usage.reduce<UsageWindow | null>((top, w) => (!top || w.percent > top.percent ? w : top), null);
}

export interface AccountCard { kind: 'full' | 'out'; account: AccountUsage; window?: UsageWindow }

/**
 * The accounts that stop agents: signed out (the sign-in is missing or expired), or a limit at
 * 100%. One card per account, signed out first.
 */
export function accountCards(accounts: AccountUsage[]): AccountCard[] {
  const out: AccountCard[] = [];
  const full: AccountCard[] = [];
  for (const a of accounts) {
    if (!a.signedIn || a.note === 'signInExpired' || a.note === 'signInMissing') { out.push({ kind: 'out', account: a }); continue; }
    const w = fullest(a);
    if (w && w.percent >= 100) { full.push({ kind: 'full', account: a, window: w }); }
  }
  return [...out, ...full];
}

/** The accounts that have room, with how full each is: "Claude Work 41%". Signed-out and full ones are left out. */
export function roomOf(accounts: AccountUsage[]): { name: string; percent: number }[] {
  const stopped = new Set(accountCards(accounts).map((c) => c.account.id));
  return accounts
    .filter((a) => !stopped.has(a.id))
    .map((a) => ({ name: [a.toolName, a.label].filter(Boolean).join(' '), percent: Math.round(fullest(a)?.percent ?? -1) }))
    .filter((x) => x.percent >= 0)
    .sort((a, b) => a.percent - b.percent)
    .slice(0, 3);
}

/** "now", "5 min", "3 h", "yesterday", "4 d": how long ago, short. */
export function ago(ms: number, w: { justNow: string; min: string; hour: string; day: string; yesterday: string }, now = Date.now()): string {
  if (!ms) { return ''; }
  const s = Math.max(0, now - ms) / 1000;
  const fill = (t: string, n: number) => t.replace('{0}', String(n));
  if (s < 60) { return w.justNow; }
  if (s < 3600) { return fill(w.min, Math.floor(s / 60)); }
  if (s < 86400) { return fill(w.hour, Math.floor(s / 3600)); }
  if (s < 2 * 86400) { return w.yesterday; }
  return fill(w.day, Math.floor(s / 86400));
}

export interface Question {
  /** The permission item, to answer it. */
  item: Item;
  /** The command or the question, as the card shows it. */
  text: string;
  /** In code type (a command), or as a sentence (a question). */
  code: boolean;
  /** Deny and Allow side by side, or the choices one under the other. */
  pair: { deny: { id: string; label: string }; allow: { id: string; label: string } } | null;
  choices: { id: string; label: string }[];
}

/**
 * A waiting permission as Şimdi's card shows it: a command with Deny and Allow (the once-only
 * choices; "always" stays in the chat), or a question with its numbered choices.
 */
export function questionOf(item: Item | null): Question | null {
  if (!item) { return null; }
  const options: { id: string; label: string; kind: string }[] = Array.isArray(item.options) ? item.options.filter((o: any) => o && o.id) : [];
  const allow = options.find((o) => o.kind === 'allow_once') || options.find((o) => /^allow/.test(String(o.kind)));
  const deny = options.find((o) => o.kind === 'reject_once') || options.find((o) => /^reject/.test(String(o.kind)));
  const detail = String(item.detail || '').trim();
  const title = String(item.title || '').trim();
  // A one-line detail is the command only when there is something to allow: a question's detail
  // is what the agent adds under it.
  const command = allow && detail && !detail.includes('\n') && detail.length <= 200 ? detail : '';
  return {
    item,
    text: command || title || detail.split('\n')[0],
    code: !!command,
    pair: allow && deny ? { deny: { id: deny.id, label: deny.label }, allow: { id: allow.id, label: allow.label } } : null,
    choices: options.map((o) => ({ id: o.id, label: String(o.label || '') })),
  };
}

export type Route = 'lan' | 'tailscale' | 'tunnel' | 'local';

/** How an address of a computer is reached: the same network, Tailscale, a tunnel, or this machine. */
export function routeOf(address: string): Route {
  let host = '';
  let scheme = '';
  try { const u = new URL(address); host = u.hostname.replace(/^\[|\]$/g, ''); scheme = u.protocol; } catch { return 'lan'; }
  if (host === '127.0.0.1' || host === 'localhost' || host === '::1') { return 'local'; }
  if (/\.ts\.net$/i.test(host) || /^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\./.test(host) || /^fd7a:115c:a1e0:/i.test(host)) { return 'tailscale'; }
  if (scheme === 'https:' || scheme === 'wss:') { return 'tunnel'; }
  return 'lan';
}
