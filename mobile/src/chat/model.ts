// A chat as the computer sends it (`update` messages: session.js snapshot), and what the timeline
// needs to draw each item. No screen here, so the tests run it in Node. extension/media/chat.js and
// media/steps.js are the reference for what each item kind means.
import words from './words.json';

export interface Option {
  id: string;
  name: string;
  category?: string;
  current: string;
  currentName?: string;
  choices: { value: string; name: string }[];
}

export interface Meta {
  nickname: string;
  account: { id?: string; tool: string; label: string; color?: string | null };
  cwd?: string;
  project?: string;
  state: string;
  options: Option[];
  commands: { name: string; description: string }[];
  queued: string[];
  canSteer?: boolean;
  steerable?: boolean[];
  usage?: { used: number; size: number } | null;
  autoApprove?: boolean;
  sleeping?: boolean;
  waking?: boolean;
  restartable?: boolean;
  /** Where its work stands once its turn is over (the computer's chatoutcome.js), with its words. */
  outcome?: { key: string; children?: number; resetsAt?: number | null; text?: string } | null;
}

export interface Tool {
  id: string;
  kind: 'tool';
  title: string;
  toolKind: string;
  status: string;
  input: string;
  output: string;
  note?: string;
  locations: { path: string; line?: number | null }[];
  diffs: { path: string; oldText?: string | null; newText: string }[];
}

/** One item of the timeline. Fields are those of session.js; unknown kinds are drawn as a notice. */
export interface Item {
  id: string;
  kind: string;
  text?: string;
  label?: string | null;
  time?: number;
  [field: string]: any;
}

export interface Chat {
  order: string[];
  items: Map<string, Item>;
  meta: Meta | null;
  /** The version of the item kinds the computer sends (`ui` in an update; hub.js PHONE_UI). */
  ui: number;
}

export const EMPTY: Chat = { order: [], items: new Map(), meta: null, ui: 1 };

/** The newest version of the item kinds this timeline draws in full (hub.js PHONE_UI). */
export const KNOWN_UI = 1;
/** The computer sends kinds newer than the app knows: what it cannot draw shows as plain text. */
export const ahead = (c: Chat) => c.ui > KNOWN_UI;

/**
 * Applies an `update`: a whole chat (`full`) or the items that changed, with the whole order and
 * the header each time. Items the order no longer names are dropped. A long chat comes as its end
 * only (`full` with `before`, the count of earlier items left out; hub.js `page`): the earlier
 * items already here are kept, and the rest are asked for page by page (`addEarlier`).
 */
export function apply(prev: Chat, msg: any): Chat {
  if (!msg || typeof msg !== 'object') { return prev; }
  const whole = !!msg.full && typeof msg.before !== 'number';
  const items = whole ? new Map<string, Item>() : new Map(prev.items);
  for (const it of Array.isArray(msg.items) ? msg.items : []) {
    if (it && typeof it === 'object' && it.id !== undefined && typeof it.kind === 'string') { items.set(String(it.id), { ...it, id: String(it.id) }); }
  }
  const order: string[] = Array.isArray(msg.order) ? msg.order.map(String) : msg.full ? [...items.keys()] : prev.order;
  if (Array.isArray(msg.order)) {
    const keep = new Set(order);
    for (const id of [...items.keys()]) { if (!keep.has(id)) { items.delete(id); } }
  }
  const meta = msg.meta && typeof msg.meta === 'object' ? normalMeta(msg.meta) : prev.meta;
  return { order, items, meta, ui: Number(msg.ui) || prev.ui };
}

function normalMeta(m: any): Meta {
  return {
    ...m,
    nickname: String(m.nickname || ''),
    account: { tool: '', label: '', ...(m.account || {}) },
    state: String(m.state || 'idle'),
    options: Array.isArray(m.options) ? m.options.filter((o: any) => o && Array.isArray(o.choices)) : [],
    commands: Array.isArray(m.commands) ? m.commands : [],
    queued: Array.isArray(m.queued) ? m.queued.map(String) : [],
  };
}

/** How many of the chat's first items are not here yet: they are on the computer, a page away. */
export function missing(c: Chat): number {
  let i = 0;
  while (i < c.order.length && !c.items.has(c.order[i])) { i++; }
  return i;
}

/** Items in a page of earlier ones asked for at a time. */
export const PAGE = 100;

/** The request for the page before the earliest item here, or null when every item is here. */
export function earlierRequest(c: Chat, chat: string, n = PAGE): { t: 'earlier'; chat: string; before: string; n: number } | null {
  const at = missing(c);
  return at > 0 && at < c.order.length ? { t: 'earlier', chat, before: c.order[at], n } : null;
}

/** A page of earlier items (the reply to `earlierRequest`) put in; items the order does not name are left out. */
export function addEarlier(prev: Chat, page: any): Chat {
  const list = page && Array.isArray(page.items) ? page.items : [];
  const named = new Set(prev.order);
  const items = new Map(prev.items);
  let added = 0;
  for (const it of list) {
    if (it && typeof it === 'object' && it.id !== undefined && typeof it.kind === 'string' && named.has(String(it.id)) && !items.has(String(it.id))) { items.set(String(it.id), { ...it, id: String(it.id) }); added++; }
  }
  return added ? { ...prev, items } : prev;
}

/** The items in order. */
export const itemsOf = (c: Chat): Item[] => c.order.map((id) => c.items.get(id)).filter((x): x is Item => !!x);

/** The agent is at work: a turn runs, or it waits for a permission answer. */
export const busy = (m: Meta | null) => !!m && ['starting', 'running', 'permission'].includes(m.state);
export const running = (m: Meta | null) => !!m && (m.state === 'running' || m.state === 'permission');

/** The permission question that waits for an answer: the latest one without a decision. */
export function waitingPermission(c: Chat): Item | null {
  if (!c.meta || c.meta.state !== 'permission') { return null; }
  for (let i = c.order.length - 1; i >= 0; i--) {
    const it = c.items.get(c.order[i]);
    if (it && it.kind === 'permission' && !it.decision && Array.isArray(it.options) && it.options.length) { return it; }
  }
  return null;
}

// ---- Words ----

export type Words = Record<string, string>;
/** The words in the phone's language (`tr` or `en`), from the editor's (scripts/words.js). */
export const wordsFor = (lang: string): Words => ((words as Record<string, Words>)[lang] || words.en);
/** `{0}`, `{1}`… filled in. */
export function say(w: Words, key: string, ...args: (string | number)[]): string {
  const text = w[key] ?? (words.en as Words)[key] ?? key;
  return args.reduce<string>((s, a, i) => s.split(`{${i}}`).join(String(a)), text);
}

// ---- Tool calls (media/steps.js) ----

const VERBS: Record<string, string> = { read: 'vRead', edit: 'vEdit', delete: 'vDelete', move: 'vMove', search: 'vSearch', execute: 'vExecute', think: 'vThink', fetch: 'vFetch' };
const FILE_KINDS = ['read', 'edit', 'delete', 'move'];

/** A long path shortened to its last two parts. */
export function shortPath(p: string): string {
  const parts = String(p || '').split(/[\\/]/).filter(Boolean);
  return parts.length > 3 ? '…/' + parts.slice(-2).join('/') : p;
}

export type StepState = 'ok' | 'bad' | 'run';
export const stepState = (status: string): StepState => (status === 'completed' ? 'ok' : status === 'failed' ? 'bad' : 'run');

/** What a tool call shows: its verb, what it acted on, and which box goes under it. */
export function toolView(t: Tool): { verb: string; target: string; isFile: boolean; path: string; body: 'io' | 'diffs' | 'out' | null; state: StepState } {
  const isFile = FILE_KINDS.includes(t.toolKind);
  const loc = (t.locations || [])[0];
  const path = isFile ? String(t.input || (loc && loc.path) || '') : '';
  const target = isFile ? shortPath(t.input || (loc && loc.path) || t.title) : t.toolKind === 'execute' ? (t.note || t.title) : (t.input || t.title);
  const body = t.toolKind === 'execute' ? (t.input || t.output ? 'io' : null)
    : (t.diffs || []).length ? 'diffs'
      : t.toolKind !== 'read' && t.output ? 'out' : null;
  return { verb: VERBS[t.toolKind] || 'vOther', target: String(target || ''), isFile, path, body, state: stepState(t.status) };
}

export interface DiffLine { mark: ' ' | '+' | '-' | '⋯'; text: string }

/** Line diff of two texts (longest common subsequence); null for very long files. */
export function diffLines(oldText: string | null | undefined, newText: string): DiffLine[] | null {
  const a = oldText ? oldText.split('\n') : [];
  const b = String(newText ?? '').split('\n');
  if (a.length * b.length > 400000) { return null; }
  const n = a.length, m = b.length;
  const t = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1));
  for (let i = n - 1; i >= 0; i--) { for (let j = m - 1; j >= 0; j--) { t[i][j] = a[i] === b[j] ? t[i + 1][j + 1] + 1 : Math.max(t[i + 1][j], t[i][j + 1]); } }
  const all: DiffLine[] = [];
  let i = 0, j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) { all.push({ mark: ' ', text: a[i] }); i++; j++; }
    else if (t[i + 1][j] >= t[i][j + 1]) { all.push({ mark: '-', text: a[i++] }); }
    else { all.push({ mark: '+', text: b[j++] }); }
  }
  while (i < n) { all.push({ mark: '-', text: a[i++] }); }
  while (j < m) { all.push({ mark: '+', text: b[j++] }); }
  return all;
}

/** A file's change as the diff box shows it: counts, and the changed lines with two of context. */
export function diffBox(d: { path: string; oldText?: string | null; newText: string }): { name: string; added: number; removed: number; lines: DiffLine[] | null } {
  const name = String(d.path || '').split(/[\\/]/).pop() || '';
  const all = diffLines(d.oldText, d.newText);
  if (!all) { return { name, added: 0, removed: 0, lines: null }; }
  const keep = new Set<number>();
  all.forEach((l, k) => { if (l.mark !== ' ') { for (let x = k - 2; x <= k + 2; x++) { keep.add(x); } } });
  const lines: DiffLine[] = [];
  let prev = -1;
  all.forEach((l, k) => {
    if (!keep.has(k)) { return; }
    if (prev >= 0 && k > prev + 1) { lines.push({ mark: '⋯', text: '' }); }
    prev = k;
    lines.push(l);
  });
  return { name, added: all.filter((l) => l.mark === '+').length, removed: all.filter((l) => l.mark === '-').length, lines };
}

// ---- Options ----

/** Choosing this lets the agent act without asking: the page asks first (media/remote/app.js isAutomatic). */
export function isAutomatic(options: Option[], id: string, value: string): boolean {
  const opt = options.find((o) => o.id === id);
  // `mode` as a word of the id (`mode`, `session_mode`), not inside `model`.
  if (!opt || !(opt.category === 'mode' || /(^|[^a-z])mode($|[^a-z])|approval|permission/i.test(opt.id))) { return false; }
  const choice = opt.choices.find((x) => x.value === value) || { value, name: '' };
  return /bypass|yolo|full|auto|accept|dont.?ask|never|danger/i.test(`${choice.value} ${choice.name}`);
}

export const modeOption = (m: Meta) => m.options.find((o) => o.category === 'mode') || null;
export const settingOptions = (m: Meta) => m.options.filter((o) => o.category !== 'mode');

/** The names a tool goes by (chat.js toolName). */
export const TOOL_NAMES: Record<string, string> = { claude: 'Claude Code', codex: 'Codex', gemini: 'Gemini CLI', antigravity: 'Antigravity', grok: 'Grok', opencode: 'OpenCode' };
export const TOOL_COLORS: Record<string, string> = { claude: '#d97757', codex: '#10a37f', gemini: '#4f8cfa', antigravity: '#9a7bf7', grok: '#c2c8d0', opencode: '#fab283' };
