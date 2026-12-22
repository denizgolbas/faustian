// The work item model, without files or the editor: ids, order keys, the tree, outline numbers,
// dependencies, roll-up, and the table of who may set what. The projects service (service.js)
// applies operations with it; the tests run it directly.
const crypto = require('crypto');

const STATUSES = ['todo', 'running', 'done', 'toReview', 'accepted', 'reopened', 'dropped'];
const ID_ALPHABET = '0123456789abcdefghjkmnpqrstvwxyz';

/** 6 random base32 characters; stable forever. */
function newId(taken) {
  for (;;) {
    const bytes = crypto.randomBytes(6);
    const id = [...bytes].map((b) => ID_ALPHABET[b % 32]).join('');
    if (!/^\d+$/.test(id) && !(taken && taken.has(id))) { return id; }
  }
}

// ---------------------------------------------------------------- order keys

const A = 'a'.charCodeAt(0);
const digit = (s, i, fallback) => (i < s.length ? s.charCodeAt(i) - A : fallback);

/**
 * A key that sorts strictly between `a` and `b` (either may be empty: no bound). Keys are a-z and
 * never end in `a`, so there is always room between two of them.
 */
function between(a, b) {
  a = a || '';
  b = b || '';
  if (b && a >= b) { return null; }
  let out = '';
  let upperOpen = !b;
  for (let i = 0; i < 64; i++) {
    const lo = digit(a, i, 0);
    const hi = upperOpen ? 26 : digit(b, i, 0);
    if (lo === hi) { out += String.fromCharCode(A + lo); continue; }
    const mid = Math.floor((lo + hi) / 2);
    if (mid > lo) { return out + String.fromCharCode(A + mid); }
    // hi is lo + 1: keep lo here, and anything after it is below b.
    out += String.fromCharCode(A + lo);
    upperOpen = true;
  }
  return null;
}

/** `n` evenly spread keys, for renumbering a list of siblings whose keys left no room. */
function spread(n) {
  const keys = [];
  let prev = '';
  for (let i = 0; i < n; i++) {
    // Two letters per key keeps room on both sides of each.
    const step = Math.max(1, Math.floor(26 * 26 / (n + 1)));
    const v = step * (i + 1);
    let key = String.fromCharCode(A + Math.floor(v / 26)) + String.fromCharCode(A + (v % 26));
    if (key.endsWith('a')) { key = key.slice(0, -1) + 'b'; }
    if (key <= prev) { key = between(prev, '') || prev + 'n'; }
    keys.push(key);
    prev = key;
  }
  return keys;
}

// ---------------------------------------------------------------- the tree

/**
 * Indexes a project's items: children by parent, sorted by order then id; outline numbers.
 * @param {Map<string, object>} items id -> item (an item with `error` has only `id` and `file`)
 * @param {string} rootId
 */
function index(items, rootId) {
  const children = new Map();
  for (const item of items.values()) {
    if (item.error || item.id === rootId) { continue; }
    const parent = items.has(item.parent) && !items.get(item.parent).error ? item.parent : rootId;
    if (!children.has(parent)) { children.set(parent, []); }
    children.get(parent).push(item);
  }
  for (const list of children.values()) { list.sort((x, y) => (x.order < y.order ? -1 : x.order > y.order ? 1 : x.id < y.id ? -1 : 1)); }
  const numbers = new Map();
  const walk = (id, prefix, seen) => {
    (children.get(id) || []).forEach((child, i) => {
      if (seen.has(child.id)) { return; }
      seen.add(child.id);
      const n = prefix ? `${prefix}.${i + 1}` : String(i + 1);
      numbers.set(child.id, n);
      walk(child.id, n, seen);
    });
  };
  walk(rootId, '', new Set([rootId]));
  return { children, numbers, childrenOf: (id) => children.get(id) || [] };
}

/** Ids of the ancestors of `id`, nearest first, stopping at the root (included). */
function ancestors(items, id, rootId) {
  const out = [];
  const seen = new Set([id]);
  let at = items.get(id);
  while (at && at.id !== rootId) {
    const next = items.has(at.parent) && !items.get(at.parent).error ? at.parent : rootId;
    if (seen.has(next)) { break; }
    seen.add(next);
    out.push(next);
    at = items.get(next);
  }
  return out;
}

/** True when `id` is `ancestor` or lies under it. */
function isUnder(items, id, ancestor, rootId) {
  return id === ancestor || ancestors(items, id, rootId).includes(ancestor);
}

// ---------------------------------------------------------------- dependencies

/** Whether a dependency counts as satisfied under the project's `depsNeed`. */
function satisfied(item, depsNeed) {
  if (!item || item.error) { return false; }
  if (item.status === 'accepted' || item.status === 'dropped') { return true; }
  return depsNeed === 'done' && (item.status === 'done' || item.status === 'toReview');
}

/** The ids in `blockedBy` that are not satisfied yet. */
function blockers(items, item, depsNeed) {
  return (item.blockedBy || []).filter((id) => items.has(id) && !satisfied(items.get(id), depsNeed));
}

/** True when giving `id` these `blockedBy` makes a cycle. */
function makesCycle(items, id, blockedBy) {
  const seen = new Set();
  const stack = [...blockedBy];
  while (stack.length) {
    const at = stack.pop();
    if (at === id) { return true; }
    if (seen.has(at)) { continue; }
    seen.add(at);
    const item = items.get(at);
    if (item && !item.error) { stack.push(...(item.blockedBy || [])); }
  }
  return false;
}

// ---------------------------------------------------------------- roll-up

/**
 * Progress of every item, computed fresh from the tree; never stored in the files.
 * - complete: every non-dropped child is complete, and the item itself is accepted when it has
 *   work of its own (a chat was started on it). A leaf is complete when accepted.
 * - count: complete direct children out of non-dropped direct children (drafts left out).
 * - bar: leaves under the item by state: accepted, done or to review, running, todo.
 * - needYou, toReview: how many items under it need the user, and wait for review.
 * @param {(id: string) => boolean} ownWork whether a chat was ever started on the item
 * @param {(id: string) => boolean} needsYou the item's chat waits for the user
 */
function rollup(items, rootId, ownWork = () => false, needsYou = () => false) {
  const { childrenOf } = index(items, rootId);
  const out = new Map();
  const visit = (id, seen) => {
    const item = items.get(id);
    const kids = childrenOf(id).filter((c) => !c.draft && !seen.has(c.id));
    const live = kids.filter((c) => c.status !== 'dropped');
    const r = { complete: false, done: 0, total: live.length, bar: { accepted: 0, review: 0, running: 0, todo: 0 }, leaves: 0, needYou: 0, toReview: 0 };
    let allComplete = true;
    for (const child of live) {
      const cr = visit(child.id, new Set([...seen, child.id]));
      if (cr.complete) { r.done++; } else { allComplete = false; }
      for (const k of Object.keys(r.bar)) { r.bar[k] += cr.bar[k]; }
      r.leaves += cr.leaves;
      r.needYou += cr.needYou + (needsYou(child.id) ? 1 : 0);
      r.toReview += cr.toReview + (child.status === 'done' || child.status === 'toReview' ? 1 : 0);
    }
    const status = item ? item.status : 'todo';
    if (!live.length) {
      // A leaf counts as itself in the bar.
      r.complete = status === 'accepted';
      if (item && id !== rootId && status !== 'dropped') {
        r.leaves = 1;
        if (status === 'accepted') { r.bar.accepted = 1; } else if (status === 'done' || status === 'toReview') { r.bar.review = 1; } else if (status === 'running' || status === 'reopened') { r.bar.running = 1; } else { r.bar.todo = 1; }
      }
      // A goal with no items yet is not complete.
      if (id === rootId && status !== 'accepted') { r.complete = false; }
    } else {
      r.complete = allComplete && (!ownWork(id) || status === 'accepted');
    }
    out.set(id, r);
    return r;
  };
  visit(rootId, new Set([rootId]));
  // Drafts and items outside the tree get an empty entry.
  for (const id of items.keys()) { if (!out.has(id)) { out.set(id, { complete: false, done: 0, total: 0, bar: { accepted: 0, review: 0, running: 0, todo: 0 }, leaves: 0, needYou: 0, toReview: 0 }); } }
  return out;
}

/** "3/5 ▰▰▰▱▱": the count and a text bar of `width` cells for the complete share. */
function progressText(r, width = 5) {
  if (!r || !r.total) { return ''; }
  const filled = Math.round((r.done / r.total) * width);
  return `${r.done}/${r.total} ${'▰'.repeat(filled)}${'▱'.repeat(width - filled)}`;
}

// ---------------------------------------------------------------- who may set what

/**
 * The caller of an operation, as the hub sees it:
 * - `{ kind: 'user' }`: a window, the phone, the CLI on a terminal;
 * - `{ kind: 'agent', item, role, mayAccept }`: a chat bound to `item` as `worker`, `planner` or
 *   `reviewer` (from the runtime); an agent with no item is `{ kind: 'agent' }`.
 *
 * Actions: create, edit, editAppend, criteria, move, delete, claim, status.<status>, flags,
 * attach, start, review, createProject (a new project of the agent's own; the service also checks
 * where and how often, see service.js).
 *
 * @returns {string} '' when allowed, otherwise the reason.
 */
function may(caller, action, target, ctx) {
  const { items, rootId, settings = {} } = ctx;
  if (!caller || caller.kind === 'user') { return ''; }
  if (caller.kind !== 'agent') { return 'unknown caller'; }
  const own = caller.item && target && target.id === caller.item;
  const under = caller.item && target && target.id !== caller.item && isUnder(items, target.id, caller.item, rootId);
  const role = caller.role || 'worker';
  const no = (why) => why || `an agent may not ${action.replace('status.', 'set status ')} here`;
  // Whatever the agent's item and role: only while the user lets agents create projects.
  if (action === 'createProject') { return settings.agentsMayCreate ? '' : no('agents may not create projects (faustian.projects.agentsMayCreate is off)'); }
  if (role === 'planner') {
    // The planner chat makes drafts anywhere under the item it plans, and changes only drafts.
    if (action === 'create') { return caller.item && target && (own || under) ? '' : no('a planner creates items only under the item it plans'); }
    if (['edit', 'criteria', 'move', 'delete', 'flags'].includes(action)) { return under && target.draft ? '' : no('a planner changes only its own drafts'); }
    return no();
  }
  if (role === 'reviewer') {
    if (!own) { return no('a reviewer acts only on the item it reviews'); }
    if (action === 'flags' || action === 'review' || action === 'attach') { return ''; }
    if (action === 'status.accepted' || action === 'status.reopened') { return caller.mayAccept ? '' : no('this reviewer may not accept or reopen; its verdict is a recommendation'); }
    return no();
  }
  // A worker on its own item, or an agent with no item.
  switch (action) {
    case 'create': return caller.item && target && (own || under) ? '' : no('an agent creates items only under its own item');
    case 'editAppend': return own ? '' : no('an agent adds only to its own item\'s description');
    case 'edit': return no('an agent may only add to its own item\'s description');
    case 'criteria': return no('an agent may only propose acceptance criteria');
    case 'move': case 'delete': return under && target.parent === caller.item && target.status === 'todo' ? '' : no('an agent moves or deletes only its own children while they are todo');
    case 'claim': return own || settings.agentsMayClaim ? '' : no('agents may not claim items (faustian.projects.agentsMayClaim is off)');
    case 'status.running': case 'status.done': case 'status.toReview': return own ? '' : no('an agent sets the status of its own item only');
    case 'status.accepted': return 'an agent can never accept an item';
    case 'status.reopened': case 'status.todo': return no();
    case 'status.dropped': return no('an agent may only propose dropping an item');
    case 'flags': return own || under ? '' : no('an agent sets flags on its own item and its children only');
    case 'attach': return own ? '' : no('an agent attaches results to its own item only');
    case 'start': return under && target.parent === caller.item ? '' : no('an agent starts only its own children');
    default: return no();
  }
}

module.exports = { STATUSES, newId, between, spread, index, ancestors, isUnder, satisfied, blockers, makesCycle, rollup, progressText, may };
