// Who started a chat, and where it stands in the lists: the owner's own chats are the list; a chat
// an agent started (start_agent, or an agent of an outside client or another computer) sits under
// the owner's chat its chain of starts goes back to, folded. One whose starter is gone goes to one
// folded group of its own. A chat that needs the owner (a permission or a question waiting, or it
// failed) still shows itself; its starter carries a count of it.
// Used by the shell (Ajanlar's list, Pano), the classic Chats panel and the phone's live strip
// payload. No editor here, so the tests run it in Node.

/** A chat that waits for the owner: a permission or a question open, or it stopped with an error. */
const needsOwner = (c) => !!(c && (c.ask || c.asking || c.state === 'permission' || c.state === 'failed'));
/** A chat whose agent is at work. */
const atWork = (c) => !!(c && (c.state === 'running' || c.state === 'starting'));

/**
 * Who started an open chat, read from what the session keeps and from the kept list of starts
 * (chats.js parents: child sessionId -> { parent: sessionId, name }), so it holds after a restart.
 * @param {{id: string, sessionId?: string, reopening?: string, startedBy?: {chat?: string, name?: string}|null}} s
 * @param {Array<typeof s>} sessions The open chats of this window.
 * @param {(sessionId: string) => ({parent: string, name?: string}|null)} [kept]
 * @returns {{agent: boolean, parent: string, name: string}} `agent`: started by an agent; `parent`:
 *   the open chat that started it ('' when it is not open here).
 */
function starterOf(s, sessions, kept) {
  const none = { agent: false, parent: '', name: '' };
  if (!s) { return none; }
  const by = s.startedBy && typeof s.startedBy === 'object' ? s.startedBy : null;
  if (by && by.chat && sessions.some((x) => x.id === by.chat && x !== s)) { return { agent: true, parent: by.chat, name: String(by.name || '') }; }
  const sid = s.sessionId || s.reopening || '';
  const rec = sid && kept ? kept(sid) : null;
  if (rec) {
    const up = rec.parent ? sessions.find((x) => x !== s && (x.sessionId || x.reopening) === rec.parent) : null;
    if (up) { return { agent: true, parent: up.id, name: String(rec.name || up.nickname || '') }; }
    return { agent: true, parent: '', name: String((by && by.name) || rec.name || '') };
  }
  if (by) { return { agent: true, parent: '', name: String(by.name || '') }; }
  return none;
}

/**
 * Places chat rows for a list. Each row is `{id, parent, agent, ...state}` (`parent`: the starter's
 * id among the rows, or ''; `agent`: started by an agent). Gives new rows with:
 *  - `under`: the owner's chat it folds under (its chain of starts goes back to it), or '';
 *  - `orphan`: started by an agent whose chain does not reach an owner's chat here;
 *  - on an owner's chat with chats under it: `kids` (how many), `kidsWaiting` (need the owner),
 *    `kidsRunning` (at work);
 *  - `starter`: the name of the chat that started it, when it is in the rows.
 * With `flat` every row stays a row of its own (the old way): no `under`, no `orphan`.
 * @template T
 * @param {Array<T & {id: string, parent?: string, agent?: boolean}>} rows
 * @param {{flat?: boolean}} [opts]
 */
function place(rows, opts = {}) {
  const list = Array.isArray(rows) ? rows : [];
  const byId = new Map(list.map((r) => [r.id, r]));
  const out = list.map((r) => {
    const row = { ...r, under: '', orphan: false };
    const up = r.parent && byId.get(r.parent);
    if (up && r.agent) { row.starter = String(up.name || ''); }
    return row;
  });
  if (opts.flat) { return out; }
  const outById = new Map(out.map((r) => [r.id, r]));
  /** The owner's chat a row's chain goes back to: '' for an owner's chat itself, null when none (orphan). */
  const rootOf = (r) => {
    const seen = new Set();
    let at = r;
    while (at && at.agent) {
      if (seen.has(at.id)) { return null; }
      seen.add(at.id);
      at = at.parent ? byId.get(at.parent) : null;
      if (!at) { return null; }
    }
    return at && at !== r ? at.id : '';
  };
  for (const row of out) {
    if (!row.agent) { continue; }
    const root = rootOf(byId.get(row.id));
    if (root) { row.under = root; } else { row.orphan = true; }
  }
  for (const row of out) {
    if (!row.under) { continue; }
    const top = outById.get(row.under);
    top.kids = (top.kids || 0) + 1;
    if (needsOwner(row)) { top.kidsWaiting = (top.kidsWaiting || 0) + 1; }
    if (atWork(row)) { top.kidsRunning = (top.kidsRunning || 0) + 1; }
  }
  return out;
}

/** True for a row that stands in the list itself: an owner's chat, or one placed but waiting for the owner. */
const listed = (r) => !(r.under || r.orphan) || needsOwner(r);

module.exports = { starterOf, place, needsOwner, atWork, listed };
