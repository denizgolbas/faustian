// What direction B's chat timeline draws, worked out from the chat's items (no screen here, so the
// tests run it in Node): the steps between two messages folded into one row, a short change card
// after the words that explain it, and the line of what the agent does now.
import type { Item, Meta, Tool } from './model';

export type StepIcon = 'file' | 'pen' | 'term' | 'test' | 'search' | 'globe' | 'spark';

export interface Steps {
  /** Distinct files read, files changed (edited, moved or deleted), commands run, searches, the rest. */
  read: number; changed: number; ran: number; searched: number; other: number; thoughts: number; failed: number;
  icons: StepIcon[];
}

export type Row =
  | { kind: 'item'; id: string; item: Item }
  | { kind: 'steps'; id: string; items: Item[]; steps: Steps; running: boolean }
  | { kind: 'diff'; id: string; diffs: Tool['diffs'] };

const FOLDED = new Set(['tool', 'thought']);
const isTest = (t: Tool) => /\b(test|tests|jest|vitest|pytest|phpunit|spec|artisan test|go test|cargo test)\b/i.test(`${t.input || ''} ${t.title || ''} ${t.note || ''}`);

/** The counts and icons of a run of steps. */
export function stepsOf(items: Item[]): Steps {
  const read = new Set<string>();
  const changed = new Set<string>();
  const s: Steps = { read: 0, changed: 0, ran: 0, searched: 0, other: 0, thoughts: 0, failed: 0, icons: [] };
  const icons: StepIcon[] = [];
  const icon = (i: StepIcon) => { if (!icons.includes(i)) { icons.push(i); } };
  for (const it of items) {
    if (it.kind === 'thought') { s.thoughts++; icon('spark'); continue; }
    const t = it as unknown as Tool;
    const path = String(t.input || (t.locations && t.locations[0] && t.locations[0].path) || t.title || '');
    if (t.status === 'failed') { s.failed++; }
    switch (t.toolKind) {
      case 'read': read.add(path); icon('file'); break;
      case 'edit': case 'delete': case 'move':
        for (const d of t.diffs || []) { changed.add(d.path); }
        if (!(t.diffs || []).length) { changed.add(path); }
        icon('pen');
        break;
      case 'execute': s.ran++; icon(isTest(t) ? 'test' : 'term'); break;
      case 'search': s.searched++; icon('search'); break;
      case 'fetch': s.other++; icon('globe'); break;
      default: s.other++; icon('spark');
    }
  }
  s.read = read.size;
  s.changed = changed.size;
  s.icons = icons.slice(0, 3);
  return s;
}

/**
 * The rows of the timeline: steps (tool calls and thoughts) between two other items fold into one
 * row; the files a run of steps changed come as one card after the agent's next words (or right
 * after the steps when no words follow).
 */
export function rowsOf(items: Item[], meta: Meta | null): Row[] {
  const rows: Row[] = [];
  let run: Item[] = [];
  let pending: Tool['diffs'] = [];
  let pendingId = '';
  const busyNow = !!meta && ['starting', 'running', 'permission'].includes(meta.state);
  const flushDiff = () => {
    if (pending.length) { rows.push({ kind: 'diff', id: `diff-${pendingId}`, diffs: pending }); }
    pending = [];
  };
  const flushRun = (last: boolean) => {
    if (!run.length) { return; }
    const running = busyNow && last && run.some((it) => it.kind === 'tool' && !['completed', 'failed'].includes(String(it.status)));
    rows.push({ kind: 'steps', id: `steps-${run[0].id}`, items: run, steps: stepsOf(run), running });
    // The same file changed twice in a run counts once: its last version, from the first old text.
    const byPath = new Map<string, { path: string; oldText?: string | null; newText: string }>();
    for (const it of run) {
      for (const d of (it.kind === 'tool' && Array.isArray(it.diffs) ? it.diffs : []) as Tool['diffs']) {
        if (!d || typeof d.path !== 'string') { continue; }
        const had = byPath.get(d.path);
        byPath.set(d.path, { path: d.path, oldText: had ? had.oldText : d.oldText, newText: d.newText });
      }
    }
    if (byPath.size) { flushDiff(); pending = [...byPath.values()]; pendingId = run[0].id; }
    run = [];
  };
  items.forEach((it) => {
    if (FOLDED.has(it.kind)) { run.push(it); return; }
    flushRun(false);
    rows.push({ kind: 'item', id: it.id, item: it });
    if (it.kind === 'agent') { flushDiff(); } else if (pending.length) {
      // Not words that explain the change: the card goes before this item.
      const mine = rows.pop()!;
      flushDiff();
      rows.push(mine);
    }
  });
  flushRun(true);
  flushDiff();
  return rows;
}

/**
 * Whether a row draws the same as before: rowsOf makes new rows on every update, but an item that
 * did not change keeps its object (model.ts apply), so a row of unchanged items is not drawn
 * again while an answer streams in below it.
 */
export function sameRow(a: Row, b: Row): boolean {
  if (a === b) { return true; }
  if (a.kind !== b.kind || a.id !== b.id) { return false; }
  if (a.kind === 'item') { return a.item === (b as typeof a).item; }
  if (a.kind === 'steps') {
    const o = b as typeof a;
    return a.running === o.running && a.items.length === o.items.length && a.items.every((it, i) => it === o.items[i]);
  }
  const d = (b as typeof a).diffs;
  return a.diffs.length === d.length && a.diffs.every((x, i) => x.path === d[i].path && x.oldText === d[i].oldText && x.newText === d[i].newText);
}

/** The Turkish accusative ending of a number after an apostrophe: 1’ini, 2’sini, 3’ünü, 6’sını, 10’unu. */
export function trAccusative(n: number): string {
  const ones = ['', 'ini', 'sini', 'ünü', 'ünü', 'ini', 'sını', 'sini', 'ini', 'unu'];
  const tens = ['', 'unu', 'sini', 'unu', 'ını', 'sini', 'ını', 'ini', 'ini', 'ını'];
  if (n % 10) { return ones[n % 10]; }
  if (n % 100) { return tens[(n % 100) / 10]; }
  if (n % 1000) { return 'ünü'; }
  return 'ini';
}

/** The steps row's sentence: "5 dosya okudu, 1’ini değiştirdi" / "Read 5 files, changed 1". */
export function stepsText(s: Steps, w: Record<string, string>, tr: boolean): string {
  const f = (t: string, n: number) => t.replace('{0}', String(n));
  const parts: string[] = [];
  if (s.read) { parts.push(s.read === 1 ? w.readFile : f(w.readFiles, s.read)); }
  if (s.changed) {
    if (s.read) { parts.push(tr ? `${s.changed}’${trAccusative(s.changed)} değiştirdi` : s.changed === 1 ? w.changedFile : f(w.changedFiles, s.changed)); }
    else { parts.push(s.changed === 1 ? w.changedOnlyOne : f(w.changedOnly, s.changed)); }
  }
  if (s.ran) { parts.push(s.ran === 1 ? w.ranCommand : f(w.ranCommands, s.ran)); }
  if (s.searched) { parts.push(s.searched === 1 ? w.searchedOnce : f(w.searched, s.searched)); }
  if (s.other) { parts.push(s.other === 1 ? w.otherStep : f(w.otherSteps, s.other)); }
  if (!parts.length && s.thoughts) { parts.push(w.thought); }
  const text = parts.join(', ');
  return text.charAt(0).toLocaleUpperCase(tr ? 'tr-TR' : 'en-US') + text.slice(1);
}

/**
 * What the agent does now, for the line under the timeline: the running step's words, and the
 * plan's progress when the agent keeps one (done of all); null when it is not at work.
 */
export function liveOf(items: Item[], meta: Meta | null): { label: string; done: number; total: number } | null {
  if (!meta || !['starting', 'running'].includes(meta.state)) { return null; }
  let label = '';
  for (let i = items.length - 1; i >= 0; i--) {
    const it = items[i];
    if (it.kind === 'user') { break; }
    if (it.kind === 'tool' && !['completed', 'failed'].includes(String(it.status))) { label = String(it.note || it.title || ''); break; }
    if (it.kind === 'subagent' && it.state === 'running') { label = String(it.title || it.agentType || ''); break; }
  }
  let done = 0;
  let total = 0;
  for (let i = items.length - 1; i >= 0; i--) {
    const it = items[i];
    if (it.kind === 'plan' && Array.isArray(it.entries)) { total = it.entries.length; done = it.entries.filter((e: { done?: boolean }) => e && e.done).length; break; }
  }
  return { label, done, total };
}
