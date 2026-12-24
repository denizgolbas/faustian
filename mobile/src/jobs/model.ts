// What the jobs, accounts, history and code screens show, worked out from what the computer sends:
// no screen here, so the tests run it in Node. The computer's side: jobs/service.js (jobs.list,
// jobs.get, jobs.history), remote/client.js (accounts, with usage.js shownStatus and the account's
// group, accountgroups.js), remote/phonehistory.js (history), and the chat items' diffs.
import { diffLines } from '../chat/model';

const DAY = 86400000;
const WEEK = 7 * DAY;
const str = (v: unknown, max = 200) => (typeof v === 'string' ? v.slice(0, max) : '');
const num = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? v : 0);

// ---- Accounts ----

export interface Limit { name: string; group?: string; percent: number; resetsAt: number }
export interface Account {
  id: string; tool: string; toolName: string; label: string; color: string; group: string;
  signedIn: boolean; plan: string; note: string; usage: Limit[];
  /** The balance is used up (DeepSeek's `0.00 USD`, in `balance`): information, not a block; it still runs free models. */
  noCredit: boolean; balance: string;
}

/** The computer's `accounts` answer, checked; an account without limits keeps an empty list. */
export function accountsFrom(data: unknown): Account[] {
  if (!Array.isArray(data)) { return []; }
  return data.filter((a) => a && typeof a === 'object' && str(a.id)).slice(0, 30).map((a) => ({
    id: str(a.id), tool: str(a.tool || a.toolName, 30), toolName: str(a.toolName || a.tool, 40), label: str(a.label, 60), color: str(a.color, 30),
    group: str(a.group, 40).replace(/\s+/g, ' ').trim(), signedIn: a.signedIn !== false, plan: str(a.plan, 40), note: str(a.note, 40),
    noCredit: a.balanceEmpty === true, balance: a.balanceEmpty === true ? str(a.balance, 60) : '',
    usage: (Array.isArray(a.usage) ? a.usage : []).slice(0, 8).filter((w: any) => w && typeof w.name === 'string').map((w: any) => ({
      name: str(w.name, 40), ...(w.group ? { group: str(w.group, 40) } : {}), percent: Math.max(0, num(w.percent)), resetsAt: num(w.resetsAt),
    })),
  }));
}

const SHORT: Record<string, string> = { claude: 'Claude', codex: 'Codex', gemini: 'Gemini', antigravity: 'Antigravity', grok: 'Grok', opencode: 'OpenCode', deepseek: 'DeepSeek' };
/** "Claude Work": the tool's short name and the account's label, as the drawings name an account. */
export const accountName = (a: { tool: string; toolName: string; label: string }) => `${SHORT[a.tool] || a.toolName || a.tool} ${a.label}`.trim();

const WEEKLY = ['winWeek', 'win7d', 'weekly'];
/** The account's own weekly window (not a model's), or null. */
export const weeklyOf = (a: Account) => a.usage.find((w) => WEEKLY.includes(w.name) && !w.group) || null;
/**
 * What a usage row shows of an account: its 5-hour and its weekly window when the computer reads
 * them, else its fullest one (a tool with only a daily limit); none when there is no reading.
 */
export function readingsOf(usage: { name: string; group?: string; percent: number }[]): { name: string; percent: number }[] {
  const own = usage.filter((w) => !w.group);
  const five = own.find((w) => w.name === 'win5h');
  const week = own.find((w) => WEEKLY.includes(w.name));
  const both = [five, week].filter((w): w is { name: string; percent: number } => !!w);
  if (both.length) { return both.map((w) => ({ name: w.name, percent: w.percent })); }
  const top = usage.reduce<{ name: string; percent: number } | null>((m, w) => (!m || w.percent > m.percent ? w : m), null);
  return top ? [{ name: top.name, percent: top.percent }] : [];
}
export const isFull = (a: Account) => a.usage.some((w) => w.percent >= 100);
export const usedOf = (a: Account) => a.usage.reduce((m, w) => Math.max(m, w.percent), 0);
/** The emptiest first; an account with a zero balance stays in the list, after those with credit (it is never "full"). */
const creditFirst = (x: Account, y: Account) => Number(!!x.noCredit) - Number(!!y.noCredit) || usedOf(x) - usedOf(y);

/** The signed-in account with the most room, when there is a choice: the drawings' "EN BOŞ". */
export function emptiest(list: Account[]): string | null {
  const ready = list.filter((a) => a.signedIn && !isFull(a));
  if (ready.length < 2) { return null; }
  return ready.slice().sort(creditFirst)[0].id;
}

/**
 * When the weekly window fills at the pace it has had since it started (the desktop accounts
 * panel's forecast, shell/panels/accounts.js): null when it will not fill before it starts again.
 */
export function fillsAt(a: Account, now = Date.now()): number | null {
  const w = weeklyOf(a);
  if (!w || !w.resetsAt || w.resetsAt <= now || w.percent >= 100) { return null; }
  const start = w.resetsAt - WEEK;
  if (start >= now || w.percent <= 0) { return null; }
  const at = now + (100 - w.percent) / (w.percent / (now - start));
  return at < w.resetsAt ? Math.round(at) : null;
}

/** The account that fills first at this pace, and the emptiest other one of its group. */
export function firstToFill(list: Account[], now = Date.now()): { account: Account; at: number; other: Account | null } | null {
  let best: { account: Account; at: number } | null = null;
  for (const a of list) { const at = fillsAt(a, now); if (at && (!best || at < best.at)) { best = { account: a, at }; } }
  if (!best) { return null; }
  const key = groupKey(best.account.group);
  const others = list.filter((a) => a.id !== best!.account.id && a.signedIn && !isFull(a) && groupKey(a.group) === key).sort((x, y) => usedOf(x) - usedOf(y));
  return { ...best, other: others[0] || null };
}

/** Group names are compared as accountgroups.js does: case does not matter ("İş" is "iş"). */
export const groupKey = (name: string) => name.replace(/\s+/g, ' ').trim().toLocaleLowerCase('tr-TR');

export interface ChatLike { toolName?: string; accountLabel?: string; state: string; [k: string]: unknown }
export interface AccountRow { account: Account; agents: number; waiting: number }
export interface GroupRow { name: string; accounts: AccountRow[]; agents: number; waiting: number }

/** The accounts by group, named groups first (sorted), then the accounts without one. */
export function byGroup(list: Account[], chats: ChatLike[]): GroupRow[] {
  const rowOf = (a: Account): AccountRow => {
    const mine = chats.filter((c) => c.toolName === a.toolName && c.accountLabel === a.label);
    return { account: a, agents: mine.length, waiting: mine.filter((c) => c.state === 'permission').length };
  };
  const names = new Map<string, string>();
  for (const a of list) { if (a.group && !names.has(groupKey(a.group))) { names.set(groupKey(a.group), a.group); } }
  const groups = [...names.entries()].sort((x, y) => x[1].localeCompare(y[1], 'tr')).map(([key, name]) => ({ name, rows: list.filter((a) => a.group && groupKey(a.group) === key).map(rowOf) }));
  const loose = list.filter((a) => !a.group).map(rowOf);
  if (loose.length) { groups.push({ name: '', rows: loose }); }
  return groups.map((g) => ({ name: g.name, accounts: g.rows, agents: g.rows.reduce((n, r) => n + r.agents, 0), waiting: g.rows.reduce((n, r) => n + r.waiting, 0) }));
}

// ---- Jobs ----

export interface JobSummary {
  id: string; name: string; account: string; folder: string; schedule: string; scheduleTr: string;
  enabled: boolean; paused: boolean; next: number | null; needsYou: boolean; problems: string[];
  last: { run: string; outcome: string; reason: string; end: number } | null;
  running: { run: string; needsYou: boolean; chat: string | null }[];
  queued: string[];
}

/** The computer's `jobs.list` answer, checked. */
export function jobsFrom(data: unknown): JobSummary[] {
  if (!Array.isArray(data)) { return []; }
  return data.filter((j) => j && typeof j === 'object' && str(j.id)).slice(0, 100).map((j) => ({
    id: str(j.id, 80), name: str(j.name, 80) || str(j.id, 80), account: str(j.account), folder: str(j.folder, 1000),
    schedule: str(j.schedule), scheduleTr: str(j.scheduleTr), enabled: j.enabled !== false, paused: !!j.paused,
    next: num(j.next) || null, needsYou: !!j.needsYou, problems: Array.isArray(j.problems) ? j.problems.map((p: unknown) => str(p, 300)) : [],
    last: j.last && typeof j.last === 'object' ? { run: str(j.last.run), outcome: str(j.last.outcome, 30), reason: str(j.last.reason, 300), end: num(j.last.end) } : null,
    running: (Array.isArray(j.running) ? j.running : []).map((r: any) => ({ run: str(r && r.run), needsYou: !!(r && r.needsYou), chat: r && typeof r.chat === 'string' && !r.chat.endsWith(':') ? r.chat : null })),
    queued: Array.isArray(j.queued) ? j.queued.map((q: unknown) => str(q)) : [],
  }));
}

export interface RunLine {
  run: string; job: string; name: string; account: string; outcome: string; reason: string;
  start: number; end: number; queued: number; cost: number | null;
  /** The run's last words, when the computer keeps them. */
  reply: string;
}

/** The computer's `jobs.history` answer, checked; newest first as it comes. */
export function runsFrom(data: unknown): RunLine[] {
  if (!Array.isArray(data)) { return []; }
  return data.filter((r) => r && typeof r === 'object' && str(r.run)).slice(0, 300).map((r) => ({
    run: str(r.run), job: str(r.job, 80), name: str(r.name, 80), account: str(r.account), outcome: str(r.outcome, 30), reason: str(r.reason, 300),
    start: num(r.start), end: num(r.end), queued: num(r.queued), reply: str(r.reply, 400),
    cost: r.cost && typeof r.cost === 'object' && r.cost.currency === 'USD' && Number.isFinite(r.cost.amount) ? r.cost.amount : typeof r.cost === 'number' ? r.cost : null,
  }));
}

/** When a run happened, for the lists: its start, or when it was queued, or when it ended. */
export const whenOf = (r: RunLine) => r.start || r.queued || r.end;

export type Mark = 'ok' | 'bad' | 'you' | 'run' | 'next';
/** A run's square: done, failed, waiting for you, working. Skipped runs are not drawn. */
export function markOf(outcome: string): Mark | null {
  if (outcome === 'done') { return 'ok'; }
  if (outcome === 'failed' || outcome === 'cancelled') { return 'bad'; }
  if (outcome === 'needsYou') { return 'you'; }
  if (outcome === 'running' || outcome === 'queued') { return 'run'; }
  return null;
}

const dayStart = (t: number) => { const d = new Date(t); d.setHours(0, 0, 0, 0); return d.getTime(); };

export interface DayCell { start: number; weekday: number; today: boolean; marks: Mark[] }

/** This week, Monday to Sunday: each day's runs as squares, then the runs still to come as outlines. */
export function weekStrip(now: number, runs: RunLine[], upcoming: number[]): DayCell[] {
  const today = dayStart(now);
  const monday = today - ((new Date(today).getDay() + 6) % 7) * DAY;
  const cells: DayCell[] = [];
  for (let i = 0; i < 7; i++) {
    const d = new Date(monday); d.setDate(d.getDate() + i);
    cells.push({ start: d.getTime(), weekday: d.getDay(), today: d.getTime() === today, marks: [] });
  }
  const cellOf = (t: number) => cells.find((c, i) => t >= c.start && t < (cells[i + 1] ? cells[i + 1].start : c.start + DAY));
  for (const r of runs.slice().sort((a, b) => whenOf(a) - whenOf(b))) {
    const mark = markOf(r.outcome);
    const cell = mark ? cellOf(whenOf(r)) : null;
    if (cell && mark) { cell.marks.push(mark); }
  }
  for (const t of upcoming.slice().sort((a, b) => a - b)) { const cell = t > now ? cellOf(t) : null; if (cell) { cell.marks.push('next'); } }
  for (const c of cells) { c.marks = c.marks.slice(0, 6); }
  return cells;
}

export interface TodayRow { job: JobSummary; kind: 'running' | 'waiting' | 'queued' | 'next'; at: number }

/** Today's list: the jobs working or waiting now, then the runs still to come today, by time. */
export function todayRows(jobs: JobSummary[], runs: RunLine[], upcoming: Map<string, number[]>, now: number): TodayRow[] {
  const end = dayStart(now) + DAY;
  const rows: TodayRow[] = [];
  for (const j of jobs) {
    if (j.running.length) {
      const live = runs.find((r) => r.run === j.running[0].run);
      rows.push({ job: j, kind: j.needsYou ? 'waiting' : 'running', at: live ? whenOf(live) : now });
    } else if (j.queued.length) {
      rows.push({ job: j, kind: 'queued', at: now });
    }
    for (const t of upcoming.get(j.id) || (j.next ? [j.next] : [])) {
      if (t > now && t < end) { rows.push({ job: j, kind: 'next', at: t }); }
    }
  }
  const rank = { waiting: 0, running: 1, queued: 2, next: 3 };
  return rows.sort((a, b) => rank[a.kind] - rank[b.kind] || a.at - b.at);
}

/** The share of ended runs that went well, in whole percent; null with none ended. */
export function okShare(runs: RunLine[]): number | null {
  const ended = runs.filter((r) => r.outcome === 'done' || r.outcome === 'failed' || r.outcome === 'cancelled');
  if (!ended.length) { return null; }
  return Math.round((ended.filter((r) => r.outcome === 'done').length / ended.length) * 100);
}

/** A permission rule of a job as the drawing's chip says it: "git log", "dosya okur". */
export function ruleText(rule: string, words: { readsFiles: string; editsFiles: string; runsCommands: string }): string {
  const r = String(rule || '').trim();
  if (r === 'read') { return words.readsFiles; }
  if (r === 'edit') { return words.editsFiles; }
  if (r === 'execute') { return words.runsCommands; }
  const m = /^(?:execute|exec|bash):(.+)$/i.exec(r);
  if (m) { return m[1].replace(/\s*\*\s*$/, '').trim(); }
  return r.replace(/^(\w+):/, '$1 ').replace(/\s*\*\s*$/, '').trim();
}

// ---- Words for times and money ----

/** "09:00": the 24-hour clock, as the drawings write times. */
export const clock = (t: number) => { const d = new Date(t); return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`; };

/** "Bugün" for today, else the short weekday. */
export const dayWord = (t: number, now: number, words: { todayShort: string; days: string[] }) => (dayStart(t) === dayStart(now) ? words.todayShort : words.days[new Date(t).getDay()]);

/** "5 sa sonra", "12 dk sonra". */
export function untilText(t: number, now: number, words: { inMin: string; inHours: string }): string {
  const min = Math.max(1, Math.round((t - now) / 60000));
  return min < 60 ? words.inMin.replace('{0}', String(min)) : words.inHours.replace('{0}', String(Math.round(min / 60)));
}

/** "12 dk", "2 sa": how long since. */
export function sinceText(t: number, now: number, words: { agoMin: string; agoHours: string }): string {
  const min = Math.max(1, Math.round((now - t) / 60000));
  return min < 60 ? words.agoMin.replace('{0}', String(min)) : words.agoHours.replace('{0}', String(Math.round(min / 60)));
}

/** "$0,41" (Turkish) or "$0.41"; whole dollars from 100 up. */
export function money(v: number, tr: boolean): string {
  const text = v >= 100 ? String(Math.round(v)) : v.toFixed(2);
  return `$${tr ? text.replace('.', ',') : text}`;
}

// ---- History ----

export interface History {
  span: number;
  days: { day: string; accounts: { account: string; cost: number; tokens: number; turns: number }[] }[];
  accounts: { id: string; name: string; tool: string }[];
  total: { cost: number; tokens: number; turns: number; chats: number };
}

/** The computer's `history` answer, checked. */
export function historyFrom(data: any): History | null {
  if (!data || typeof data !== 'object' || !Array.isArray(data.days)) { return null; }
  return {
    span: num(data.span) || data.days.length,
    days: data.days.slice(0, 31).map((d: any) => ({ day: str(d && d.day, 10), accounts: (Array.isArray(d && d.accounts) ? d.accounts : []).map((a: any) => ({ account: str(a.account), cost: num(a.cost), tokens: num(a.tokens), turns: num(a.turns) })) })),
    accounts: (Array.isArray(data.accounts) ? data.accounts : []).map((a: any) => ({ id: str(a.id), name: str(a.name, 80), tool: str(a.tool, 30) })),
    total: { cost: num(data.total && data.total.cost), tokens: num(data.total && data.total.tokens), turns: num(data.total && data.total.turns), chats: num(data.total && data.total.chats) },
  };
}

/** Each day's spending as stacked parts in the accounts' order, and the tallest day's total. */
export function bars(h: History): { day: string; parts: { account: string; cost: number }[]; total: number }[] {
  const order = h.accounts.map((a) => a.id);
  return h.days.map((d) => {
    const parts = order.map((id) => ({ account: id, cost: (d.accounts.find((a) => a.account === id) || { cost: 0 }).cost })).filter((p) => p.cost > 0);
    return { day: d.day, parts, total: parts.reduce((s, p) => s + p.cost, 0) };
  });
}

// ---- Code: a chat's changed files ----

export interface FileChange { path: string; name: string; oldText: string | null; newText: string }

/**
 * The files a chat's agent changed, newest change first: for each file, the text before its first
 * change and after its last one, from the tool calls' diffs (the editor's Kod shows the same).
 */
export function fileChanges(items: { kind: string; diffs?: { path: string; oldText?: string | null; newText: string }[] }[]): FileChange[] {
  const byPath = new Map<string, FileChange>();
  const order: string[] = [];
  for (const it of items) {
    if (it.kind !== 'tool' || !Array.isArray(it.diffs)) { continue; }
    for (const d of it.diffs) {
      if (!d || typeof d.path !== 'string' || typeof d.newText !== 'string') { continue; }
      const had = byPath.get(d.path);
      byPath.set(d.path, { path: d.path, name: d.path.split(/[\\/]/).pop() || d.path, oldText: had ? had.oldText : d.oldText ?? null, newText: d.newText });
      const at = order.indexOf(d.path);
      if (at >= 0) { order.splice(at, 1); }
      order.unshift(d.path);
    }
  }
  return order.map((p) => byPath.get(p)!);
}

export interface CodeLine { mark: ' ' | '+' | '-' | '⋯'; text: string; no: number | null }

/** A file's change with its line numbers (the new file's; a removed line has the old one), two lines of context. */
export function numbered(c: FileChange, context = 3): CodeLine[] | null {
  const all = diffLines(c.oldText, c.newText);
  if (!all) { return null; }
  let oldNo = 0;
  let newNo = 0;
  const lines: CodeLine[] = all.map((l) => {
    if (l.mark === '-') { oldNo++; return { mark: '-', text: l.text, no: oldNo }; }
    if (l.mark === '+') { newNo++; return { mark: '+', text: l.text, no: newNo }; }
    oldNo++; newNo++;
    return { mark: ' ', text: l.text, no: newNo };
  });
  const keep = new Set<number>();
  lines.forEach((l, k) => { if (l.mark !== ' ') { for (let x = k - context; x <= k + context; x++) { keep.add(x); } } });
  if (!keep.size) { return lines; }
  const out: CodeLine[] = [];
  let prev = -1;
  lines.forEach((l, k) => {
    if (!keep.has(k)) { return; }
    if (prev >= 0 && k > prev + 1) { out.push({ mark: '⋯', text: '', no: null }); }
    prev = k;
    out.push(l);
  });
  return out;
}

/** The message that asks the agent about chosen lines: where they are, the lines, the question. */
export function askText(path: string, lines: CodeLine[], question: string): string {
  const nos = lines.map((l) => l.no).filter((n): n is number => n !== null);
  const where = nos.length ? `${path}:${Math.min(...nos)}${nos.length > 1 ? `-${Math.max(...nos)}` : ''}` : path;
  const body = lines.filter((l) => l.mark !== '⋯').map((l) => `${l.mark === ' ' ? ' ' : l.mark} ${l.text}`).join('\n');
  return `${where}\n\`\`\`\n${body}\n\`\`\`\n${question.trim()}`;
}

// ---- Direction B: schedules, the next runs, Turkish endings ----

export interface ScheduleWords {
  everyDay: string; weekdays: string; everyMinutes: string; everyHours: string; everyDayAt: string; weekdaysAt: string;
  onDaysAt: string; once: string; daysLong: string[];
}

const pad2 = (n: number | string) => String(n).padStart(2, '0');

/**
 * A job's schedule from its cron line (jobs.get `definition.schedule.cron`): a short form for the
 * lists ("Hafta içi", "Cuma") and a long one with the time ("Hafta içi her gün 09:00"). Lines the
 * phone does not word fall back to the computer's own words.
 */
export function describeCron(cron: string, w: ScheduleWords, fallback = ''): { short: string; long: string } {
  const f = String(cron || '').trim().split(/\s+/);
  if (f.length !== 5) { return { short: fallback, long: fallback }; }
  const [mi, h, d, mo, wd] = f;
  const fill = (t: string, ...a: string[]) => t.replace(/\{(\d)\}/g, (_, i) => a[Number(i)] ?? '');
  if (/^\*\/\d+$/.test(mi) && h === '*' && d === '*' && mo === '*' && wd === '*') { const t = fill(w.everyMinutes, mi.slice(2)); return { short: t, long: t }; }
  if (/^\d+$/.test(mi) && /^\*\/\d+$/.test(h) && d === '*' && mo === '*' && wd === '*') { const t = fill(w.everyHours, h.slice(2)); return { short: t, long: t }; }
  if (/^\d+$/.test(mi) && /^\d+$/.test(h) && d === '*' && mo === '*') {
    const time = `${pad2(h)}:${pad2(mi)}`;
    if (wd === '*' || wd === '0-6' || wd === '1-7') { return { short: w.everyDay, long: fill(w.everyDayAt, time) }; }
    if (wd === '1-5' || wd === 'MON-FRI') { return { short: w.weekdays, long: fill(w.weekdaysAt, time) }; }
    const days = daysOf(wd);
    if (days) {
      const names = days.map((x) => w.daysLong[x]);
      const short = names.join(', ');
      return { short, long: fill(w.onDaysAt, short, time) };
    }
  }
  return { short: fallback, long: fallback };
}

/** A zone's offset from UTC at `t`, in minutes (Intl); null for a zone this phone does not know. */
export function zoneOffset(tz: string, t: number): number | null {
  try {
    const p: Record<string, number> = {};
    for (const part of new Intl.DateTimeFormat('en-US', { timeZone: tz, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric' }).formatToParts(new Date(t))) { p[part.type] = Number(part.value); }
    const wall = Date.UTC(p.year, p.month - 1, p.day, p.hour % 24, p.minute);
    if (!Number.isFinite(wall)) { return null; }
    return Math.round((wall - Math.floor(t / 60000) * 60000) / 60000);
  } catch {
    return null;
  }
}

/** This phone's offset from UTC at `t`, in minutes. */
const phoneOffset = (t: number) => -new Date(t).getTimezoneOffset();

/**
 * How many minutes this phone's clock is ahead of a schedule's zone (jobs.get `definition.schedule`):
 * from the zone's offset when it is a named zone, else (`local`, the computer's own clock, which
 * the phone cannot name) from `at`, a run the computer worked out, against the cron's time of day.
 * 0 when they agree or nothing tells.
 */
export function zoneGap(cron: string, tz: string, at: number | null, now = Date.now(), local: (t: number) => number = phoneOffset): number {
  if (tz && tz !== 'local') {
    const t = at || now;
    const zone = zoneOffset(tz, t);
    if (zone !== null) { return local(t) - zone; }
  }
  const [mi, h] = String(cron || '').trim().split(/\s+/);
  if (!at || !/^\d+$/.test(mi || '') || !/^\d+$/.test(h || '')) { return 0; }
  const wall = Math.floor(at / 60000) + local(at);
  const gap = ((wall - (Number(h) * 60 + Number(mi))) % 1440 + 1440) % 1440;
  return gap > 720 ? gap - 1440 : gap;
}

/**
 * A cron line moved by `gap` minutes onto this phone's clock: the time of day, and the weekdays
 * when the move crosses midnight. Lines with no single time of day (every 15 minutes) stay.
 */
export function shiftCron(cron: string, gap: number): string {
  const f = String(cron || '').trim().split(/\s+/);
  if (!gap || f.length !== 5) { return cron; }
  const [mi, h, d, mo, wd] = f;
  if (!/^\d+$/.test(mi) || !/^\d+$/.test(h) || d !== '*' || mo !== '*') { return cron; }
  const at = Number(h) * 60 + Number(mi) + gap;
  const day = Math.floor(at / 1440);
  const m = ((at % 1440) + 1440) % 1440;
  let days = wd;
  if (day && !['*', '0-6', '1-7'].includes(wd)) {
    const list = daysOf(wd === 'MON-FRI' ? '1-5' : wd);
    if (!list) { return cron; }
    days = list.map((x) => (((x + day) % 7) + 7) % 7).sort((a, b) => a - b).join(',');
  }
  return `${m % 60} ${Math.floor(m / 60)} * * ${days}`;
}

/**
 * The long schedule of a job on this phone's clock, as the lists show its runs; when the schedule's
 * own zone keeps another time, that time and the zone's name follow (`zoneAt`: "{0} saatiyle {1}").
 */
export function localSchedule(cron: string, tz: string, at: number | null, w: ScheduleWords & { zoneAt: string }, opts: { fallback?: string; computer?: string; now?: number; local?: (t: number) => number } = {}): string {
  const gap = zoneGap(cron, tz, at, opts.now, opts.local);
  const own = describeCron(cron, w, opts.fallback || '').long;
  if (!gap) { return own; }
  const here = describeCron(shiftCron(cron, gap), w, '').long;
  const [mi, h] = cron.trim().split(/\s+/);
  if (!here) { return own; }
  const zone = tz && tz !== 'local' ? tz.split('/').pop()!.replace(/_/g, ' ') : opts.computer || '';
  const fill = (t: string, ...a: string[]) => t.replace(/\{(\d)\}/g, (_, i) => a[Number(i)] ?? '');
  return zone ? `${here} · ${fill(w.zoneAt, zone, `${pad2(h)}:${pad2(mi)}`)}` : here;
}

/** The weekdays of a cron field ("5", "1,3", "1-3"), Sunday 0; null when it is something else. */
function daysOf(field: string): number[] | null {
  const out: number[] = [];
  for (const part of field.split(',')) {
    const m = /^(\d)(?:-(\d))?$/.exec(part);
    if (!m) { return null; }
    const a = Number(m[1]) % 7;
    const b = m[2] === undefined ? a : Number(m[2]) % 7;
    for (let x = a; ; x = (x + 1) % 7) { if (!out.includes(x)) { out.push(x); } if (x === b) { break; } }
  }
  return out.length ? out : null;
}

/** The short schedule of a job in the list, from the words the computer sends with it. */
export function shortSchedule(j: { schedule: string; scheduleTr: string }, tr: boolean, w: ScheduleWords): string {
  if (tr) {
    const s = j.scheduleTr.trim();
    if (s === 'her gün') { return w.everyDay; }
    if (s === 'Pzt-Cum') { return w.weekdays; }
    if (s === 'bir kez') { return w.once; }
    const short = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];
    const days = s.split(', ').map((x) => short.indexOf(x));
    if (s && days.every((x) => x >= 0)) { return days.map((x) => w.daysLong[x]).join(', '); }
    return s ? s.charAt(0).toLocaleUpperCase('tr-TR') + s.slice(1) : '';
  }
  const s = j.schedule.replace(/\s*\(.*\)$/, '').trim();
  if (/^every day at /.test(s)) { return w.everyDay; }
  if (/^every weekday at /.test(s)) { return w.weekdays; }
  const on = /^at \d\d:\d\d on (.+)$/.exec(s);
  if (on) { return on[1]; }
  return s ? s.charAt(0).toUpperCase() + s.slice(1) : '';
}

export interface NextRow { job: JobSummary; at: number }

/** The runs to come, the soonest first: each job's next time (from jobs.get when read, else jobs.list's). */
export function nextRows(jobs: JobSummary[], upcoming: Map<string, number[]>, now: number): NextRow[] {
  const rows: NextRow[] = [];
  for (const j of jobs) {
    if (j.paused || !j.enabled) { continue; }
    const at = (upcoming.get(j.id) || []).find((t) => t > now) || (j.next && j.next > now ? j.next : 0);
    if (at) { rows.push({ job: j, at }); }
  }
  return rows.sort((a, b) => a.at - b.at);
}

/** "bugün", "yarın", or the weekday, for the small line under a run's time. */
export function dayLabel(t: number, now: number, w: { todayLower: string; tomorrowLower: string; daysLower: string[] }): string {
  const days = Math.round((dayStart(t) - dayStart(now)) / DAY);
  if (days === 0) { return w.todayLower; }
  if (days === 1) { return w.tomorrowLower; }
  return w.daysLower[new Date(t).getDay()];
}

const FRONT = /[eiöüEİÖÜ]/;
const VOWEL = /[aeıioöuüAEIİOÖUÜ]/;
const HARD = /[çfhkpsştÇFHKPSŞT]$/;

/** The Turkish locative ending of a name after an apostrophe: Mac mini’de, MacBook’ta. */
export function trLocative(name: string): string {
  const letters = String(name || '').replace(/[^A-Za-zÇĞİÖŞÜçğıöşü]/g, '');
  const vowels = letters.split('').filter((c) => VOWEL.test(c));
  const last = vowels[vowels.length - 1] || 'e';
  return `’${HARD.test(letters) ? 't' : 'd'}${FRONT.test(last) ? 'e' : 'a'}`;
}

/** The Turkish locative ending of a clock time as it is read aloud: 15:00’te, 09:00’da, 08:02’de. */
export function trAtTime(clockText: string): string {
  const [h, m] = clockText.split(':').map(Number);
  const n = m || h;
  const ones = ['da', 'de', 'de', 'te', 'te', 'te', 'da', 'de', 'de', 'da'];
  const tens = ['', 'da', 'de', 'da', 'ta', 'de'];
  const end = n % 10 ? ones[n % 10] : n ? tens[Math.floor(n / 10)] : 'da';
  return `${clockText}’${end}`;
}

/** The order to try a group's accounts in when one fills up: the most free first, full ones left out. */
export function freeOrder(list: Account[]): Account[] {
  return list.filter((a) => a.signedIn && !isFull(a)).sort(creditFirst);
}
