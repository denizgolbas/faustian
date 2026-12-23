// What a chat page needs to come back exactly after its tab was hidden (docs/plans/memory.md).
// Chat tabs no longer keep their page alive while hidden: the page is dropped and made again when
// the tab shows. The extension keeps what the page would lose: the chat itself (the session, or a
// mirror of what another computer or a job's run sent) and the page's own view (where it was
// scrolled to, the draft in the message box, the boxes opened). When the new page says `ready`, it
// gets one full update with that view, and draws the chat as it was, updates that came meanwhile
// included.

/** The most of a draft and of opened boxes kept per chat. */
const DRAFT_MAX = 100000;
const OPENED_MAX = 500;

/**
 * A view as the page reported it, checked: anything else is dropped.
 * @param {any} m The page's `view` message.
 * @returns {{draft: string, scrollTop: number, atBottom: boolean, anchor: string, offset: number, opened: string[], first: number}}
 */
function cleanView(m) {
  const num = (x) => (Number.isFinite(Number(x)) ? Math.max(-1e7, Math.min(1e7, Number(x))) : 0);
  const id = (x) => (typeof x === 'string' && x.length <= 80 ? x : '');
  return {
    draft: typeof (m && m.draft) === 'string' ? m.draft.slice(0, DRAFT_MAX) : '',
    scrollTop: num(m && m.scrollTop),
    atBottom: !!(m && m.atBottom),
    anchor: id(m && m.anchor),
    offset: num(m && m.offset),
    opened: Array.isArray(m && m.opened) ? m.opened.map(id).filter(Boolean).slice(-OPENED_MAX) : [],
    first: Math.max(0, Math.floor(num(m && m.first))),
  };
}

/**
 * The chat as the page last had it, built from the updates sent to it: for pages whose chat is not
 * a session of this window (a job's run). A full update replaces it; a partial one changes the
 * items it carries.
 */
class ChatMirror {
  constructor() {
    this.meta = null;
    this.order = [];
    /** @type {Map<string, object>} */
    this.items = new Map();
  }

  /** Takes in an update as sent to the page. */
  apply(msg) {
    if (!msg || msg.type !== 'update') { return; }
    if (msg.full) { this.items.clear(); }
    if (msg.meta) { this.meta = msg.meta; }
    if (Array.isArray(msg.order)) { this.order = msg.order.slice(); }
    for (const item of msg.items || []) { if (item && item.id) { this.items.set(item.id, item); } }
    // Items no longer in the transcript are forgotten.
    if (this.items.size > this.order.length) {
      const keep = new Set(this.order);
      for (const id of [...this.items.keys()]) { if (!keep.has(id)) { this.items.delete(id); } }
    }
  }

  /** The update that draws the whole chat again, with the page's view when there is one. */
  full(view) {
    return { type: 'update', full: true, meta: this.meta, order: this.order.slice(), items: this.order.map((id) => this.items.get(id)).filter(Boolean), ...(view ? { view } : {}) };
  }
}

/**
 * A tab's view with text put in its composer: before what is typed (`prepend`, messages that could
 * not be sent), or only when the box is empty (a draft kept from before a restart). Null when
 * nothing changes.
 */
function withDraft(view, text, prepend = false) {
  if (!text) { return null; }
  const had = (view && view.draft) || '';
  if (had && !prepend) { return null; }
  return cleanView({ ...(view || { atBottom: true }), draft: prepend && had ? `${text}\n\n${had}` : text });
}

/**
 * The kept list of open chats with each chat's current draft written in (`draftOf(sessionId)`:
 * the draft, '' for none, null when the chat is not open here). Chats are neither added nor
 * removed. Returns null when nothing changed.
 * @param {{sessionId: string, draft?: string}[]} list
 * @param {(sessionId: string) => string|null} draftOf
 */
function mergeDrafts(list, draftOf) {
  if (!Array.isArray(list)) { return null; }
  let changed = false;
  const out = list.map((e) => {
    const draft = e && e.sessionId ? draftOf(e.sessionId) : null;
    if (draft === null || draft === undefined || (e.draft || '') === draft) { return e; }
    changed = true;
    const { draft: _old, ...rest } = e;
    return draft ? { ...rest, draft } : rest;
  });
  return changed ? out : null;
}

module.exports = { cleanView, ChatMirror, DRAFT_MAX, withDraft, mergeDrafts };
