// A long chat in parts, for a phone: its end first, then pages of earlier items as the phone
// scrolls up to them. A window answers `tail` and `earlier` with these (remote/client.js, and a
// job's runner, jobs/runner.js); the hub cuts a window's whole chat with the same functions when
// the window is of a build that does not know them (remote/hub.js).

/** Items in a phone's first look at a chat. */
const TAIL = 80;
/** Items in a page of earlier ones. */
const PAGE = 100;
/** The most items a phone may ask for at once. */
const MOST = 200;
/** Characters of items in one part: a few long tool outputs fill it before the count does. */
const BUDGET = 512 * 1024;

/** How many items a phone asked for: a whole number from 1 to MOST, `fallback` when it said none. */
function count(n, fallback) {
  const v = Math.floor(Number(n));
  return Number.isFinite(v) && v > 0 ? Math.min(v, MOST) : fallback;
}

/**
 * Where a part that ends before `end` begins: at most `n` items back, and no more than BUDGET
 * characters of them, but always at least one. Only the items it takes are measured.
 */
function startOf(items, end, n) {
  let start = end;
  let size = 0;
  while (start > 0 && end - start < n) {
    const len = JSON.stringify(items[start - 1]).length;
    if (end - start > 0 && size + len > BUDGET) { break; }
    size += len;
    start--;
  }
  return start;
}

/**
 * The end of a chat (`snap`: session.snapshot(true), or a window's `full` answer): its header, the
 * whole order, and its last items. `before` is how many earlier items it leaves out: a phone asks
 * for them with `earlier` when it scrolls up to them.
 */
function tailOf(snap, n = TAIL) {
  const items = Array.isArray(snap.items) ? snap.items : [];
  const start = startOf(items, items.length, count(n, TAIL));
  return { ...snap, type: 'update', full: true, order: Array.isArray(snap.order) ? snap.order : items.map((i) => i.id), items: items.slice(start), before: start };
}

/**
 * A page of the items just before the item `before` (its id), oldest first, and how many come
 * before them still. Null when the chat has no such item any more.
 */
function pageBefore(items, before, n = PAGE) {
  let end = -1;
  for (let i = items.length - 1; i >= 0; i--) { if (items[i].id === before) { end = i; break; } }
  if (end < 0) { return null; }
  const start = startOf(items, end, count(n, PAGE));
  return { items: items.slice(start, end), before: start };
}

module.exports = { TAIL, PAGE, MOST, BUDGET, count, tailOf, pageBefore };
