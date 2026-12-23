// What the project screens of direction B show, worked out from the hub's snapshot (model.ts):
// a project's card, its steps, the state of each part, what accepting an item starts, and the
// review's criteria with their evidence. No drawing here, so the tests run it directly.
import { blockedNow, byOrder, draftTree, isLeaf, lastChat, modeOf, percentOf, planDiff, stateOf, waitingOn, type Indexed, type Item, type ItemChat, type VersionItem } from './model';

const doneOf = (it: Item) => !!(it.progress && it.progress.complete) || it.status === 'accepted';
const inReview = (it: Item) => it.status === 'done' || it.status === 'toReview';

/** Open chats at work on the project (running, asking, starting), one per session, newest first. */
export function liveAgents(P: Indexed, under?: string): ItemChat[] {
  const seen = new Map<string, ItemChat>();
  const items = under ? [P.byId.get(under), ...P.under(under)].filter((x): x is Item => !!x) : [P.root, ...P.under(P.rootId)];
  for (const it of items) {
    for (const c of it.runtime?.chats || []) {
      if (!c.ended && c.live && ['running', 'permission', 'starting'].includes(c.live) && !seen.has(c.sessionId)) { seen.set(c.sessionId, c); }
    }
  }
  return [...seen.values()].sort((a, b) => b.started - a.started);
}

export type CardPill = { kind: 'question' | 'permission' | 'review' | 'draft'; n: number } | null;
export type Where =
  | { kind: 'step'; n: number; total: number; title: string }
  | { kind: 'together'; n: number }
  | { kind: 'one'; title: string }
  | { kind: 'done' }
  | { kind: 'draft'; n: number }
  | { kind: 'empty' };

export interface CardView {
  pill: CardPill;
  where: Where;
  percent: number;
  /** One share per step (0 to 1), or none when the project has a single part or a draft only. */
  segs: number[];
  agents: ItemChat[];
  /** Nothing in it is moving or waiting: drawn quieter. */
  quiet: boolean;
  /** Only a planner's draft so far: the card offers to look at it. */
  draftOnly: boolean;
}

/** The leaves under an item waiting for you: in review, asking a question, asking for a permission. */
export function waiting(P: Indexed, at: string) {
  const all = P.under(at).filter((x) => isLeaf(P, x));
  return {
    reviews: all.filter(inReview).sort((a, b) => a.updated.localeCompare(b.updated)),
    questions: all.filter((x) => !!x.runtime?.question),
    permissions: all.filter((x) => x.needsYou && !x.runtime?.question && !inReview(x)),
  };
}

/** The top-level drafts under an item (a planner's proposal not accepted yet). */
export const topDrafts = (P: Indexed, id: string) => P.drafts(id);

/** A project's card on Projeler. */
export function cardOf(P: Indexed): CardView {
  const kids = P.children(P.rootId);
  const w = waiting(P, P.rootId);
  const drafts = topDrafts(P, P.rootId);
  const pill: CardPill = w.reviews.length ? { kind: 'review', n: w.reviews.length }
    : w.questions.length ? { kind: 'question', n: w.questions.length }
      : w.permissions.length ? { kind: 'permission', n: w.permissions.length }
        : drafts.length ? { kind: 'draft', n: drafts.length } : null;
  const complete = !!(P.root.progress && P.root.progress.complete) || P.root.status === 'accepted' || (kids.length > 0 && kids.every(doneOf));
  const draftOnly = !kids.length && drafts.length > 0;
  let where: Where;
  if (draftOnly) { where = { kind: 'draft', n: drafts.length }; }
  else if (!kids.length) { where = { kind: 'empty' }; }
  else if (complete) { where = { kind: 'done' }; }
  else if (kids.length === 1) { where = { kind: 'one', title: kids[0].title }; }
  else if (modeOf(P, P.root) === 'seq') {
    const at = kids.findIndex((k) => !doneOf(k));
    where = at < 0 ? { kind: 'done' } : { kind: 'step', n: at + 1, total: kids.length, title: kids[at].title };
  } else { where = { kind: 'together', n: kids.length }; }
  const agents = liveAgents(P);
  return {
    pill, where, agents, draftOnly,
    percent: complete ? 100 : percentOf(P, P.root),
    segs: kids.length > 1 && kids.length <= 12 ? kids.map((k) => (doneOf(k) ? 1 : percentOf(P, k) / 100)) : [],
    quiet: !pill && !agents.length,
  };
}

/** Projeler's order: waiting for you first, then a draft, then at work, then the rest, finished last. */
export function rankOf(P: Indexed): number {
  const c = cardOf(P);
  if (c.where.kind === 'done') { return 4; }
  if (c.pill && c.pill.kind !== 'draft') { return 0; }
  if (c.pill) { return 1; }
  return c.agents.length ? 2 : 3;
}

export type StepKind = 'done' | 'now' | 'later';
export interface Step { it: Item; n: number; kind: StepKind }

/**
 * The parts of an item as steps: in order, the first one not finished is now, those before it
 * are done and those after it later; together, every unfinished one is now.
 */
export function stepsOf(P: Indexed, at: string): { mode: 'seq' | 'par'; steps: Step[] } {
  const parent = P.byId.get(at) || P.root;
  const kids = P.children(parent.id);
  const mode = modeOf(P, parent) === 'seq' ? 'seq' : 'par';
  const first = kids.findIndex((k) => !doneOf(k));
  return {
    mode,
    steps: kids.map((it, i) => ({ it, n: i + 1, kind: doneOf(it) ? 'done' : mode === 'par' || i === first ? 'now' : i < first ? 'done' : 'later' })),
  };
}

export type PartState = 'question' | 'permission' | 'run' | 'rev' | 'ok' | 'lock' | 'todo' | 'drop' | 'draft';

/** What a part is doing, for its second line. */
export function partState(P: Indexed, it: Item): PartState {
  const s = stateOf(P, it);
  if (s === 'you') {
    const q = isLeaf(P, it) ? !!it.runtime?.question : P.under(it.id).some((x) => !!x.runtime?.question);
    return q ? 'question' : 'permission';
  }
  return s;
}

/** The step (1-based) of the project an item is in, when the project goes in order; else 0. */
export function stepNumber(P: Indexed, it: Item): number {
  if (modeOf(P, P.root) !== 'seq') { return 0; }
  const top = it.parent === P.rootId || !it.parent ? it : P.ancestors(it.id).find((a) => a.parent === P.rootId) || it;
  const i = P.children(P.rootId).findIndex((k) => k.id === top.id);
  return i < 0 ? 0 : i + 1;
}

/** What accepting an item starts: the items waiting for it, or the next step when it closes its step. */
export function afterAccept(P: Indexed, it: Item): { kind: 'items'; titles: string[] } | { kind: 'step'; n: number; title: string } | null {
  const waiters = waitingOn(P, it).filter((x) => x.status === 'todo').sort(byOrder);
  if (waiters.length) { return { kind: 'items', titles: waiters.map((x) => x.title) }; }
  if (modeOf(P, P.root) !== 'seq') { return null; }
  const kids = P.children(P.rootId);
  const n = stepNumber(P, it);
  if (!n || n >= kids.length) { return null; }
  const top = kids[n - 1];
  const open = (top.id === it.id ? [top] : P.under(top.id).filter((x) => isLeaf(P, x))).filter((x) => x.id !== it.id && x.status !== 'accepted');
  return open.length ? null : { kind: 'step', n: n + 1, title: kids[n].title };
}

/** A leaf that can start now (to do, nothing to wait for). */
export const canStart = (P: Indexed, it: Item) => isLeaf(P, it) && it.status === 'todo' && !blockedNow(P, it);

/** The chat that works on an item: its own worker, else the one of a heading above it. */
export function workerOf(P: Indexed, it: Item): ItemChat | null {
  const own = lastChat(it);
  if (own) { return own; }
  for (const a of [...P.ancestors(it.id)].reverse()) { const c = lastChat(a); if (c) { return c; } }
  return null;
}

// ------------------------------------------------------------------ the review

export interface Criterion { text: string; met: boolean | null; evidence: string }
export interface Finding { severity: string; file: string; line: number; text: string }
export interface ReviewNote { at: string; verdict: string; comment: string; findings: Finding[] }

/**
 * An item's criteria with what the agent and the reviewer said about each (the log's `claims`
 * and `review` entries): the newest word on whether it is met, and the newest evidence given.
 */
export function criteriaOf(it: Item, log: any[]): Criterion[] {
  const said = (Array.isArray(log) ? log : []).filter((e) => e && (e.kind === 'claims' || e.kind === 'review') && Array.isArray(e.criteria));
  return it.criteria.map((c, i) => {
    let met: boolean | null = null;
    let evidence = '';
    for (const e of said) {
      const x = e.criteria[i];
      if (!x || typeof x !== 'object') { continue; }
      met = !!x.met;
      if (typeof x.evidence === 'string' && x.evidence.trim()) { evidence = x.evidence.trim(); }
    }
    if (met === null && c.done) { met = true; }
    return { text: c.text, met, evidence };
  });
}

/** The reviewer's last word on an item, if one reviewed it. */
export function reviewNoteOf(log: any[]): ReviewNote | null {
  const e = [...(Array.isArray(log) ? log : [])].reverse().find((x) => x && x.kind === 'review');
  if (!e) { return null; }
  return {
    at: String(e.at || ''), verdict: String(e.verdict || ''), comment: String(e.comment || '').slice(0, 2000),
    findings: (Array.isArray(e.findings) ? e.findings : []).slice(0, 20).map((f: any) => ({ severity: String(f?.severity || ''), file: String(f?.file || ''), line: Number(f?.line) || 0, text: String(f?.text || '') })).filter((f: Finding) => f.text),
  };
}

export interface DiffFile { path: string; from: string; status: string; add: number; del: number; lines: { m: string; n: number | null; t: string }[]; more: number }

/** `item.diff`'s answer, checked. */
export function diffOf(data: any): { base: string; branch: string; files: DiffFile[]; why: string } {
  const files = (Array.isArray(data?.files) ? data.files : []).slice(0, 30).map((f: any): DiffFile => ({
    path: String(f?.path || ''), from: String(f?.from || ''), status: String(f?.status || 'M'), add: Number(f?.add) || 0, del: Number(f?.del) || 0,
    lines: (Array.isArray(f?.lines) ? f.lines : []).slice(0, 400).map((l: any) => ({ m: String(l?.m || ' '), n: typeof l?.n === 'number' ? l.n : null, t: String(l?.t ?? '') })), more: Number(f?.more) || 0,
  })).filter((f: DiffFile) => f.path);
  return { base: String(data?.base || ''), branch: String(data?.branch || ''), files, why: String(data?.why || '') };
}

// ------------------------------------------------------------------ a planner's draft

export interface DraftStep { item: VersionItem; n: number; mark: string }

/** The draft under an item as numbered steps, each marked with what changed since the planner's version before. */
export function draftView(P: Indexed, id: string, versions: { items: VersionItem[] }[]) {
  const cur = draftTree(P, id);
  const shape = (l: VersionItem[]): string => JSON.stringify(l.map((x) => [x.title, x.criteria, x.after, shape(x.children || [])]));
  const prev = [...versions].reverse().find((v) => shape(v.items) !== shape(cur)) || null;
  const marks = prev ? planDiff(prev.items, cur) : { marks: {}, removed: [] };
  const titles = new Set(cur.map((x) => x.title));
  const seq = cur.some((x) => x.after.some((a) => titles.has(a)));
  const count = (l: VersionItem[]): number => l.reduce((n, x) => n + 1 + count(x.children || []), 0);
  return {
    steps: cur.map((item, i): DraftStep => ({ item, n: i + 1, mark: marks.marks[item.title.trim().toLowerCase()] || '' })),
    marks: marks.marks,
    removed: marks.removed,
    mode: seq ? 'seq' as const : 'par' as const,
    total: count(cur),
    changedSince: prev ? 'prev' : '',
  };
}

/** The agent to show for a part: its own worker, else one at work under it, else the newest worker under it. */
export function agentOfPart(P: Indexed, it: Item): ItemChat | null {
  const own = lastChat(it);
  if (own) { return own; }
  const live = liveAgents(P, it.id).filter((c) => c.role === 'worker');
  if (live.length) { return live[0]; }
  return P.under(it.id).map((x) => lastChat(x)).filter((c): c is ItemChat => !!c).sort((a, b) => b.started - a.started)[0] || null;
}
