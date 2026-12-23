// The projects as the hub sends them (workitems/service.js snapshot), read the way the desktop's
// Projeler area reads them (extension/media/shell/areas/projeler.js): the tree, Sırayla / Birlikte,
// each item's state, its staff, what is ready to start, and the review queue. No screen here, so
// the tests run it directly.

export type Status = 'todo' | 'running' | 'done' | 'toReview' | 'accepted' | 'reopened' | 'dropped';
export type Role = 'worker' | 'planner' | 'reviewer';

export interface ItemChat {
  sessionId: string;
  account: string;
  nickname: string;
  role: Role;
  started: number;
  ended: number | null;
  mayAccept?: boolean;
  /** The chat's state on the computer now (running, permission, idle…), or null when it is closed. */
  live: string | null;
}

export interface Progress {
  complete: boolean;
  done: number;
  total: number;
  bar: { accepted: number; review: number; running: number; todo: number };
  leaves: number;
  needYou: number;
  toReview: number;
}

export interface Item {
  id: string;
  parent: string | null;
  order: string;
  title: string;
  status: Status;
  number: string;
  draft: boolean;
  blockedBy: string[];
  blocked: string[];
  needsYou: boolean;
  criteria: { text: string; done: boolean }[];
  description: string;
  result: string;
  branch: string;
  pr: string;
  updated: string;
  created: string;
  progress: Progress | null;
  runtime: { account: string; worktree: string; base: string; question: { text: string; at: number } | null; chats: ItemChat[] } | null;
  error?: string;
}

export interface Project {
  id: string;
  title: string;
  folder: string;
  personal: boolean;
  rootId: string;
  config: { depsNeed?: string; baseBranch?: string; defaults?: { tool?: string; mode?: string } };
  items: Item[];
}

const STATUSES: Status[] = ['todo', 'running', 'done', 'toReview', 'accepted', 'reopened', 'dropped'];
const str = (v: unknown, max = 400) => (typeof v === 'string' ? v.slice(0, max) : '');
const num = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? v : 0);
const ids = (v: unknown) => (Array.isArray(v) ? v.filter((x) => typeof x === 'string').slice(0, 100) : []);

function progressOf(v: any): Progress | null {
  if (!v || typeof v !== 'object') { return null; }
  const bar = v.bar || {};
  return { complete: !!v.complete, done: num(v.done), total: num(v.total), bar: { accepted: num(bar.accepted), review: num(bar.review), running: num(bar.running), todo: num(bar.todo) }, leaves: num(v.leaves), needYou: num(v.needYou), toReview: num(v.toReview) };
}

/** One project of the hub's answer, checked: what is missing or of the wrong kind is left empty. */
export function projectOf(v: any): Project | null {
  if (!v || typeof v !== 'object' || typeof v.id !== 'string' || !Array.isArray(v.items)) { return null; }
  const items: Item[] = v.items.filter((i: any) => i && typeof i.id === 'string').slice(0, 2000).map((i: any): Item => {
    const rt = i.runtime && typeof i.runtime === 'object' ? i.runtime : null;
    return {
      id: i.id, parent: typeof i.parent === 'string' ? i.parent : null, order: str(i.order, 80) || 'n', title: str(i.title, 200) || i.id,
      status: STATUSES.includes(i.status) ? i.status : 'todo', number: str(i.number, 40), draft: !!i.draft,
      blockedBy: ids(i.blockedBy), blocked: ids(i.blocked), needsYou: !!i.needsYou,
      criteria: (Array.isArray(i.criteria) ? i.criteria : []).slice(0, 50).map((c: any) => ({ text: str(c && c.text, 1000), done: !!(c && c.done) })).filter((c: { text: string }) => c.text),
      description: str(i.description, 4000), result: str(i.result, 2000), branch: str(i.branch, 200), pr: /^https?:\/\//.test(str(i.pr)) ? str(i.pr, 500) : '',
      updated: str(i.updated, 40), created: str(i.created, 40), progress: progressOf(i.progress),
      runtime: rt ? {
        account: str(rt.account, 200), worktree: str(rt.worktree, 500), base: str(rt.base, 200),
        question: rt.question && typeof rt.question.text === 'string' ? { text: str(rt.question.text, 4000), at: num(rt.question.at) } : null,
        chats: (Array.isArray(rt.chats) ? rt.chats : []).slice(-12).map((c: any): ItemChat => ({
          sessionId: str(c && c.sessionId, 200), account: str(c && c.account, 200), nickname: str(c && c.nickname, 60),
          role: c && ['worker', 'planner', 'reviewer'].includes(c.role) ? c.role : 'worker', started: num(c && c.started), ended: c && c.ended ? num(c.ended) : null,
          mayAccept: !!(c && c.mayAccept), live: c && typeof c.live === 'string' ? c.live : null,
        })),
      } : null,
      ...(i.error ? { error: str(i.error, 200) } : {}),
    };
  });
  const cfg = v.config && typeof v.config === 'object' ? v.config : {};
  return {
    id: v.id, title: str(v.title, 200) || v.id, folder: str(v.folder, 500), personal: !!v.personal, rootId: str(v.rootId, 40),
    config: { depsNeed: cfg.depsNeed === 'done' ? 'done' : 'accepted', baseBranch: str(cfg.baseBranch, 200) || 'main', defaults: { tool: str(cfg.defaults && cfg.defaults.tool, 40), mode: str(cfg.defaults && cfg.defaults.mode, 40) } },
    items,
  };
}

export const byOrder = (a: Item, b: Item) => (a.order < b.order ? -1 : a.order > b.order ? 1 : a.id < b.id ? -1 : 1);

export interface Indexed extends Project {
  byId: Map<string, Item>;
  root: Item;
  /** The children of an item in their order, without dropped ones and drafts (unless asked). */
  children(id: string, opts?: { drafts?: boolean; dropped?: boolean }): Item[];
  /** The drafts right under an item (a plan not accepted yet). */
  drafts(id: string): Item[];
  /** The ancestors of an item, the root first. */
  ancestors(id: string): Item[];
  /** Everything under an item, depth first, without drafts and dropped ones. */
  under(id: string): Item[];
}

export function indexProject(p: Project): Indexed {
  const byId = new Map(p.items.map((i) => [i.id, i]));
  const kids = new Map<string, Item[]>();
  for (const it of p.items) {
    if (it.id === p.rootId) { continue; }
    const parent = it.parent && byId.has(it.parent) ? it.parent : p.rootId;
    if (!kids.has(parent)) { kids.set(parent, []); }
    kids.get(parent)!.push(it);
  }
  for (const l of kids.values()) { l.sort(byOrder); }
  const children = (id: string, opts: { drafts?: boolean; dropped?: boolean } = {}) => (kids.get(id) || []).filter((c) => (opts.dropped || c.status !== 'dropped') && (opts.drafts || !c.draft) && !c.error);
  const drafts = (id: string) => (kids.get(id) || []).filter((c) => c.draft && !c.error);
  const root: Item = byId.get(p.rootId) || { id: p.rootId, parent: null, order: 'n', title: p.title, status: 'todo', number: '', draft: false, blockedBy: [], blocked: [], needsYou: false, criteria: [], description: '', result: '', branch: '', pr: '', updated: '', created: '', progress: null, runtime: null };
  const ancestors = (id: string) => {
    const out: Item[] = [];
    let at = byId.get(id);
    const seen = new Set<string>();
    while (at && at.parent && byId.has(at.parent) && !seen.has(at.parent)) { seen.add(at.parent); at = byId.get(at.parent)!; out.unshift(at); }
    return out;
  };
  const under = (id: string) => {
    const out: Item[] = [];
    const seen = new Set<string>([id]);
    const walk = (x: string) => { for (const c of children(x)) { if (seen.has(c.id)) { continue; } seen.add(c.id); out.push(c); walk(c.id); } };
    walk(id);
    return out;
  };
  return { ...p, byId, root, children, drafts, ancestors, under };
}

export const isLeaf = (P: Indexed, it: Item) => !P.children(it.id).length;

/** Sırayla when a child waits for a sibling, Birlikte when two or more start together; null with fewer than two. */
export function modeOf(P: Indexed, it: Item): 'seq' | 'par' | null {
  const kids = P.children(it.id);
  if (kids.length < 2) { return null; }
  const set = new Set(kids.map((k) => k.id));
  return kids.some((k) => k.blockedBy.some((x) => set.has(x))) ? 'seq' : 'par';
}

export type StateKind = 'you' | 'run' | 'rev' | 'ok' | 'lock' | 'todo' | 'drop' | 'draft';

/** What an item is doing: its own status for a leaf, and what is under it for a heading. */
export function stateOf(P: Indexed, it: Item): StateKind {
  if (it.status === 'dropped') { return 'drop'; }
  if (it.draft) { return 'draft'; }
  if (isLeaf(P, it)) {
    if (it.needsYou) { return 'you'; }
    if (it.status === 'running' || it.status === 'reopened') { return 'run'; }
    if (it.status === 'done' || it.status === 'toReview') { return 'rev'; }
    if (it.status === 'accepted') { return 'ok'; }
    return blockedNow(P, it) ? 'lock' : 'todo';
  }
  const all = [it, ...P.under(it.id)];
  if (it.progress && it.progress.complete) { return 'ok'; }
  if (all.some((x) => x.needsYou)) { return 'you'; }
  if (all.some((x) => x.status === 'running' || x.status === 'reopened')) { return 'run'; }
  if (all.some((x) => x.status === 'done' || x.status === 'toReview')) { return 'rev'; }
  return blockedNow(P, it) ? 'lock' : 'todo';
}

/** True when the item or one above it still waits for something. */
export function blockedNow(P: Indexed, it: Item): boolean {
  return it.blocked.length > 0 || P.ancestors(it.id).some((a) => a.id !== P.rootId && a.blocked.length > 0);
}

/** The items an item waits for now: its own, or else the nearest heading's above it. */
export function waitsFor(P: Indexed, it: Item): Item[] {
  const own = it.blocked.map((id) => P.byId.get(id)).filter((x): x is Item => !!x);
  if (own.length) { return own; }
  for (const a of [...P.ancestors(it.id)].reverse()) {
    const w = a.blocked.map((id) => P.byId.get(id)).filter((x): x is Item => !!x);
    if (w.length) { return w; }
  }
  return [];
}

/** The parts of an item's bar, as shares of its leaves: accepted, in review, at work, waiting for you, to do. */
export function shares(P: Indexed, it: Item) {
  const pr = it.progress || { bar: { accepted: 0, review: 0, running: 0, todo: 0 }, leaves: 0, needYou: 0 } as Progress;
  const leaf = isLeaf(P, it);
  const n = pr.leaves || (leaf ? 1 : 0);
  const bar = pr.leaves ? pr.bar : { accepted: it.status === 'accepted' ? 1 : 0, review: ['done', 'toReview'].includes(it.status) ? 1 : 0, running: ['running', 'reopened'].includes(it.status) ? 1 : 0, todo: it.status === 'todo' ? 1 : 0 };
  const you = Math.min(pr.needYou || (it.needsYou ? 1 : 0), bar.running + bar.todo);
  const youRun = Math.min(you, bar.running);
  return { n, ok: bar.accepted, rv: bar.review, rn: bar.running - youRun, yu: you, td: Math.max(0, bar.todo - (you - youRun)) };
}

/** Accepted leaves as a share of all leaves, 0 to 100. */
export function percentOf(P: Indexed, it: Item): number {
  const sh = shares(P, it);
  return sh.n ? Math.round((sh.ok / sh.n) * 100) : it.status === 'accepted' ? 100 : 0;
}

/** An item's last chat of a role. */
export function lastChat(it: Item, role: Role = 'worker'): ItemChat | null {
  const l = (it.runtime?.chats || []).filter((c) => c.role === role);
  return l.reduce<ItemChat | null>((a, c) => (!a || c.started >= a.started ? c : a), null);
}

/** Who works on an item: its own chat and account, or the nearest one above it (`own: false`, ↑). */
export function staffOf(P: Indexed, it: Item): { chat: ItemChat | null; account: string; own: boolean; from: Item | null } | null {
  const own = lastChat(it);
  if (own) { return { chat: own, account: own.account || it.runtime?.account || '', own: true, from: null }; }
  if (it.runtime?.account) { return { chat: null, account: it.runtime.account, own: true, from: null }; }
  for (const a of [...P.ancestors(it.id)].reverse()) {
    const c = lastChat(a);
    if (c || a.runtime?.account) { return { chat: c, account: c?.account || a.runtime?.account || '', own: false, from: a }; }
  }
  return null;
}

/** The reviewer of an item, its own or the nearest one above it. */
export function reviewerOf(P: Indexed, it: Item): { chat: ItemChat; own: boolean; from: Item | null } | null {
  const own = lastChat(it, 'reviewer');
  if (own) { return { chat: own, own: true, from: null }; }
  for (const a of [...P.ancestors(it.id)].reverse()) { const c = lastChat(a, 'reviewer'); if (c) { return { chat: c, own: false, from: a }; } }
  return null;
}

/** Leaves that can start now: to do, not a draft, and nothing they or a heading above them wait for. */
export function readyItems(P: Indexed): Item[] {
  return P.under(P.rootId).filter((it) => isLeaf(P, it) && it.status === 'todo' && !blockedNow(P, it));
}

/** Agents at work on the project now: its chats that are open and not idle. */
export function agentsAtWork(P: Indexed): number {
  const live = new Set<string>();
  for (const it of [P.root, ...P.under(P.rootId)]) {
    for (const c of it.runtime?.chats || []) { if (!c.ended && c.live && ['running', 'permission', 'starting'].includes(c.live)) { live.add(c.sessionId); } }
  }
  return live.size;
}

/** The step a project in order is at: the first top-level part that is not complete, 1-based; 0 when not in order. */
export function stepOf(P: Indexed): number {
  if (modeOf(P, P.root) !== 'seq') { return 0; }
  const kids = P.children(P.rootId);
  const at = kids.findIndex((k) => !(k.progress && k.progress.complete) && k.status !== 'accepted');
  return at < 0 ? 0 : at + 1;
}

/** Counts for a project's card: items waiting for you and items in review. */
export function countsOf(P: Indexed) {
  const all = P.under(P.rootId);
  return {
    you: all.filter((x) => x.needsYou).length,
    review: all.filter((x) => isLeaf(P, x) && (x.status === 'done' || x.status === 'toReview')).length,
    drafts: P.items.filter((x) => x.draft && !x.error).length,
  };
}

/** Items waiting for a look (done or in review) in every project, the longest waiting first. */
export function reviewQueue(projects: Indexed[]): { P: Indexed; it: Item }[] {
  const out: { P: Indexed; it: Item }[] = [];
  for (const P of projects) { for (const it of P.items) { if (!it.error && !it.draft && (it.status === 'done' || it.status === 'toReview')) { out.push({ P, it }); } } }
  return out.sort((a, b) => a.it.updated.localeCompare(b.it.updated));
}

/** The items that wait for this one (they start when it is accepted, or done). */
export function waitingOn(P: Indexed, it: Item): Item[] {
  return P.items.filter((x) => !x.error && !x.draft && x.blockedBy.includes(it.id));
}

/**
 * Akış's sentence for an item with children (media/shell/areas/projeler.js storyOf): parts, the
 * bold ones marked. `words` gives the sentence's words in the phone's language.
 */
export function storyOf(P: Indexed, f: Item, words: StoryWords): { t: string; b?: boolean }[] {
  const kids = P.children(f.id);
  if (!kids.length) { return [{ t: words.none }]; }
  const gate = P.config.depsNeed === 'done' ? words.whenDone : words.whenAccepted;
  const m = modeOf(P, f) || 'par';
  const name = (k: Item) => k.title;
  const started = (k: Item) => ['running', 'reopened', 'done', 'toReview', 'accepted'].includes(k.status) || P.under(k.id).some((x) => x.status !== 'todo');
  if (m === 'par') {
    const out: { t: string; b?: boolean }[] = [{ t: words.projectPar }];
    kids.slice(0, 4).forEach((k, n) => { if (n) { out.push({ t: n === Math.min(kids.length, 4) - 1 && kids.length <= 4 ? words.and : ', ' }); } out.push({ t: name(k), b: true }); });
    if (kids.length > 4) { out.push({ t: words.more.replace('{0}', String(kids.length - 4)) }); }
    out.push({ t: kids.some(started) ? words.parStarted : words.parStarts });
    return out;
  }
  const out: { t: string; b?: boolean }[] = [{ t: words.projectSeq }];
  const doneKids = kids.filter((k) => k.progress?.complete || k.status === 'accepted');
  const at = kids.findIndex((k) => !(k.progress?.complete || k.status === 'accepted'));
  if (doneKids.length && at > 0) { out.push({ t: doneKids.map(name).join(', '), b: true }, { t: words.finished }); }
  if (at < 0) { out.push({ t: words.allDone }); return out; }
  const cur = kids[at];
  const inner = P.children(cur.id);
  const busy = started(cur) ? words.working : words.waiting;
  if (inner.length > 1) {
    const im = modeOf(P, cur) || 'par';
    out.push({ t: words.now }, { t: `${inner.length} ${im === 'par' ? words.partsTogether : words.partsInOrder}`, b: true }, { t: busy });
  } else {
    out.push({ t: words.now }, { t: name(cur), b: true }, { t: busy });
  }
  const next = kids[at + 1];
  if (next) { out.push({ t: (inner.length > 1 ? words.thenAll : words.thenOne).replace('{0}', gate) }, { t: name(next), b: true }, { t: words.starts }); }
  // A part that opens a sentence starts with a capital letter.
  return out.map((x, i) => (i && /[.:]\s*$/.test(out[i - 1].t) && !x.b ? { ...x, t: x.t.charAt(0).toLocaleUpperCase(words.locale) + x.t.slice(1) } : x));
}

export interface StoryWords {
  none: string; whenDone: string; whenAccepted: string; projectPar: string; projectSeq: string; and: string; more: string;
  parStarted: string; parStarts: string; finished: string; allDone: string; now: string; partsTogether: string; partsInOrder: string;
  working: string; waiting: string; thenAll: string; thenOne: string; starts: string; locale: string;
}

// ------------------------------------------------------------------ a planner's draft (4c, 10c)

export interface VersionItem { key?: string; title: string; description?: string; size?: string; criteria: string[]; after: string[]; children: VersionItem[] }

/** The drafts under an item as a version stores them: nested, in order, dependencies by title. */
export function draftTree(P: Indexed, id: string): VersionItem[] {
  const walk = (pid: string): VersionItem[] => P.items.filter((i) => !i.error && i.draft && i.parent === pid).sort(byOrder).map((i) => ({
    key: i.id, title: i.title, description: i.description, size: '',
    criteria: i.criteria.map((c) => c.text),
    after: i.blockedBy.map((b) => P.byId.get(b)).filter((b): b is Item => !!b).map((b) => b.title),
    children: walk(i.id),
  }));
  return walk(id);
}

function flatVersion(items: VersionItem[]) {
  const out = new Map<string, { item: VersionItem; parent: string; index: number }>();
  const walk = (list: VersionItem[], parent: string) => list.forEach((x, index) => { const k = x.title.trim().toLowerCase(); out.set(k, { item: x, parent, index }); walk(x.children || [], k); });
  walk(items || [], '');
  return out;
}

/**
 * What changed from version `prev` to `cur` (shell/areas/projeler.js planDiff): per title a mark,
 * `new`, `moved`, `changed` or `+N` (only criteria added), and the items taken out.
 */
export function planDiff(prev: VersionItem[] | null | undefined, cur: VersionItem[]): { marks: Record<string, string>; removed: { title: string; parent: string }[] } {
  if (!prev) { return { marks: {}, removed: [] }; }
  const a = flatVersion(prev);
  const b = flatVersion(cur);
  const marks: Record<string, string> = {};
  const stayed = new Set<string>();
  for (const parent of new Set([...b.values()].map((y) => y.parent))) {
    const kids = [...b].filter(([k, y]) => y.parent === parent && a.has(k) && a.get(k)!.parent === parent).map(([k]) => k);
    const seq = kids.map((k) => a.get(k)!.index);
    const tails: number[] = [];
    const prevOf: number[] = [];
    seq.forEach((v, i) => {
      let lo = 0, hi = tails.length;
      while (lo < hi) { const mid = (lo + hi) >> 1; if (seq[tails[mid]] < v) { lo = mid + 1; } else { hi = mid; } }
      prevOf[i] = lo ? tails[lo - 1] : -1;
      tails[lo] = i;
    });
    for (let i = tails.length ? tails[tails.length - 1] : -1; i >= 0; i = prevOf[i]) { stayed.add(kids[i]); }
  }
  for (const [t, x] of b) {
    const old = a.get(t);
    if (!old) { marks[t] = 'new'; continue; }
    const moved = old.parent !== x.parent || !stayed.has(t);
    const ca = old.item.criteria || [];
    const cb = x.item.criteria || [];
    const gone = ca.filter((c) => !cb.includes(c));
    const added = cb.filter((c) => !ca.includes(c));
    const other = (old.item.description || '') !== (x.item.description || '') || (old.item.size || '') !== (x.item.size || '') || (old.item.after || []).join('\n') !== (x.item.after || []).join('\n');
    if (moved) { marks[t] = 'moved'; } else if (gone.length || other) { marks[t] = 'changed'; } else if (added.length) { marks[t] = `+${added.length}`; }
  }
  const removed = [...a].filter(([t]) => !b.has(t)).map(([, x]) => ({ title: x.item.title, parent: x.parent }));
  return { marks, removed };
}

// ------------------------------------------------------------------ small helpers for the screens

/** Minutes, hours or days since a time, short: "47 dk", "3 sa", "2 g". */
export function since(ms: number, now: number, units: { min: string; hour: string; day: string }): string {
  const m = Math.max(1, Math.round((now - ms) / 60000));
  if (m < 60) { return `${m} ${units.min}`; }
  const h = Math.round(m / 60);
  if (h < 48) { return `${h} ${units.hour}`; }
  return `${Math.round(h / 24)} ${units.day}`;
}

/** Two letters for an agent's badge: "Lucky Jack" -> "LJ". */
export function initials(name: string): string {
  const parts = String(name || '').trim().split(/\s+/).filter(Boolean);
  if (!parts.length) { return '?'; }
  return (parts.length > 1 ? parts[0][0] + parts[1][0] : parts[0].slice(0, 2)).toLocaleUpperCase('tr-TR');
}
