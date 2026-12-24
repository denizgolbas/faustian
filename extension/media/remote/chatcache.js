// The chats this phone page opened, kept in memory while the page is open (never stored): opening
// one again shows what was there at once, and what the computer sends then goes on top of it. A
// chat is kept as its updates make it (the header, the order, the items by id), with its last
// items only, and only the chats opened last. Runs in the page (window.FaustianChatCache) and in
// the tests (module.exports).
(function (root) {
  'use strict';

  /**
   * @param {{chats?: number, items?: number}} [o] how many chats are kept, and how many of each
   *   one's last items.
   */
  function create(o) {
    const MOST_CHATS = (o && o.chats) || 6;
    const MOST_ITEMS = (o && o.items) || 400;
    /** key -> { meta, order, items: Map, ui }; the chat used last is last. */
    const kept = new Map();

    /** Drops the items before the chat's last MOST_ITEMS, and items its order no longer names. */
    function trim(c) {
      const live = new Set(c.order.slice(-MOST_ITEMS));
      for (const id of c.items.keys()) { if (!live.has(id)) { c.items.delete(id); } }
    }

    return {
      /**
       * Takes what came for a chat: an `update` (a whole chat, a chat's end with `before`, or a
       * round of changes) or a page of earlier items (`{ items }` alone).
       */
      take(key, msg) {
        if (!key || !msg || typeof msg !== 'object') { return; }
        let c = kept.get(key);
        // A whole chat replaces what was kept; a chat's end (`before`) keeps the earlier items already here.
        const whole = msg.full === true && typeof msg.before !== 'number';
        if (!c || whole) { c = { meta: null, order: [], items: new Map(), ui: 0 }; }
        kept.delete(key);
        kept.set(key, c);
        if (msg.meta && typeof msg.meta === 'object') { c.meta = msg.meta; }
        if (Array.isArray(msg.order)) { c.order = msg.order; }
        if (msg.ui) { c.ui = msg.ui; }
        for (const item of Array.isArray(msg.items) ? msg.items : []) { if (item && item.id !== undefined) { c.items.set(item.id, item); } }
        // Trimmed now and then, not on every round of a streaming answer.
        if (msg.full || c.items.size > MOST_ITEMS + 50) { trim(c); }
        while (kept.size > MOST_CHATS) { kept.delete(kept.keys().next().value); }
      },

      /**
       * The kept chat as one whole `update` for the chat screen (`cached: true`), or null. `before`
       * is how many of its earlier items are not kept: the screen asks for them when needed.
       */
      update(key) {
        const c = kept.get(key);
        if (!c || !c.meta) { return null; }
        const items = c.order.filter((id) => c.items.has(id)).map((id) => c.items.get(id));
        let before = 0;
        while (before < c.order.length && !c.items.has(c.order[before])) { before++; }
        return { type: 'update', full: true, meta: c.meta, order: c.order, items, before, ...(c.ui ? { ui: c.ui } : {}), cached: true };
      },

      has(key) { return kept.has(key); },
      forget(key) { kept.delete(key); },
      clear() { kept.clear(); },
      get size() { return kept.size; },
    };
  }

  const api = { create };
  if (typeof module === 'object' && module.exports) { module.exports = api; } else { root.FaustianChatCache = api; }
})(typeof self !== 'undefined' ? self : this);
