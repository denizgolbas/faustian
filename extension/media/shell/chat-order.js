// The owner's marks in a chat list (chatflags.js keeps them): the followed chats (`starred`) stand in
// a group of their own on top ("Takipte"), out of the groups below, and the important ones
// (`important`) come first in every group; otherwise each group keeps its order. A followed chat an
// agent started (one that folds under its starter) is in Takipte as well.
// Used by Ajanlar's list (media/shell/areas/ajanlar.js); the tests load it in Node.
(function (root) {
  'use strict';

  /** Important first; otherwise the order the list had (a stable sort). */
  function importantFirst(list) {
    return (Array.isArray(list) ? list : []).map((c, i) => [c, i]).sort((a, b) => (b[0].important ? 1 : 0) - (a[0].important ? 1 : 0) || a[1] - b[1]).map((x) => x[0]);
  }

  /**
   * The followed chats of a list that `match` keeps (a search), the latest first.
   * @param {Array<{starred?: boolean, last?: number, since?: number}>} chats every chat, folded ones too
   * @param {(c: object) => boolean} [match]
   */
  function followed(chats, match) {
    const at = (c) => c.last || c.since || 0;
    return (Array.isArray(chats) ? chats : []).filter((c) => c && c.starred && (!match || match(c))).sort((x, y) => at(y) - at(x));
  }

  /**
   * The list's groups (`[title, tone, chats]`, as Ajanlar draws them) with Takipte on top: the
   * followed chats leave the other groups, except the one waiting for the owner (tone `wait`, "Seni
   * bekliyor": a question or a permission must not be missed, nor its count be off); important
   * first in each. No Takipte when none is followed.
   * @param {Array<[string, string, object[]]>} groups
   * @param {object[]} starred the followed chats to show ({@link followed})
   * @param {string} [title]
   */
  function pinned(groups, starred, title) {
    const ids = new Set((starred || []).map((c) => c.id));
    const rest = (groups || []).map(([t, tone, items]) => [t, tone, importantFirst(tone === 'wait' ? items : items.filter((c) => !ids.has(c.id)))]);
    return ids.size ? [[title || 'Takipte', 'star', importantFirst(starred)], ...rest] : rest;
  }

  /**
   * An owner's chat as its fold counts it with its followed agents' chats taken out: they stand in
   * Takipte, so "N alt ajan" (and how many wait and work) leaves them out. `c` itself when none is followed.
   * @param {{id: string, kids?: number, kidsWaiting?: number, kidsRunning?: number}} c
   * @param {object[]} all every chat, folded ones too
   */
  function foldOf(c, all) {
    const out = (Array.isArray(all) ? all : []).filter((k) => k && k.under === c.id && k.starred);
    if (!out.length) { return c; }
    // As chattree.js counts them.
    const waits = (k) => !!(k.ask || k.asking || k.state === 'permission' || k.state === 'failed');
    const works = (k) => k.state === 'running' || k.state === 'starting';
    const less = (n, by) => Math.max(0, (n || 0) - by);
    return { ...c, kids: less(c.kids, out.length), kidsWaiting: less(c.kidsWaiting, out.filter(waits).length), kidsRunning: less(c.kidsRunning, out.filter(works).length) };
  }

  const api = { importantFirst, followed, pinned, foldOf };
  if (typeof module === 'object' && module.exports) { module.exports = api; } else { root.FaustianChatOrder = api; }
})(typeof window !== 'undefined' ? window : this);
