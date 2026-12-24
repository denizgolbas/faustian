// A chat's own marks, set by the owner: followed ("Takip et", a star: the chat stays in the lists'
// Takipte group at the top) and important ("Önemli", a flag: it comes first in its group). Kept per
// chat by its agent's session id in ~/.faustian/chatflags.json, so they hold after a restart and in
// every window (each window reads the file again when another one wrote it). A chat that has no id
// yet (its agent is still starting) keeps its marks in memory until it gets one.
// Used by the shell (Ajanlar's list and head, the command bar), the classic chat tab, Link
// (list_chats, set_chat_flag, faustian chat star|flag) and the phones. No editor here, so the tests
// run it in Node.
const fs = require('fs');
const os = require('os');
const path = require('path');

/** The marks a chat can have. */
const FLAGS = ['starred', 'important'];
/** How many chats' marks are kept at most (the oldest go first). */
const MAX = 2000;

const file = () => path.join(os.homedir(), '.faustian', 'chatflags.json');

/** @type {{chats: Record<string, {starred?: boolean, important?: boolean, at: number}>}|null} */
let store = null;
let readAt = -1;

/** The kept marks, read again when the file changed since (another window wrote it). */
function load() {
  let mtime = 0;
  try { mtime = fs.statSync(file()).mtimeMs; } catch { mtime = 0; }
  if (!store || mtime !== readAt) {
    let read = null;
    try { read = JSON.parse(fs.readFileSync(file(), 'utf8')); } catch { read = null; }
    store = read && read.chats && typeof read.chats === 'object' && !Array.isArray(read.chats) ? read : { chats: {} };
    readAt = mtime;
  }
  return store;
}

function save() {
  try {
    fs.mkdirSync(path.dirname(file()), { recursive: true, mode: 0o700 });
    fs.writeFileSync(file(), JSON.stringify(store), { mode: 0o600 });
    try { readAt = fs.statSync(file()).mtimeMs; } catch { readAt = -1; }
  } catch { /* the marks are a convenience: failing to keep them must not break anything */ }
}

/** The id a chat's marks are kept by: its agent's session id (or the one it is being reopened with). */
const keyOf = (s) => String((s && (s.sessionId || s.reopening)) || '');

/** Writes a chat's marks under its id; a chat with no marks left is forgotten. */
function write(key, marks) {
  const s = load();
  delete s.chats[key];
  if (marks.starred || marks.important) {
    s.chats[key] = { ...(marks.starred ? { starred: true } : {}), ...(marks.important ? { important: true } : {}), at: Date.now() };
    const keys = Object.keys(s.chats);
    for (const k of keys.slice(0, Math.max(0, keys.length - MAX))) { delete s.chats[k]; }
  }
  save();
}

/**
 * A chat's marks: `{starred, important}`. A chat that was marked before it had an id gets them kept
 * under its id now.
 * @param {{sessionId?: string, reopening?: string, flagsPending?: {starred?: boolean, important?: boolean}}} session
 */
function of(session) {
  if (!session) { return { starred: false, important: false }; }
  const key = keyOf(session);
  if (key && session.flagsPending) { write(key, session.flagsPending); delete session.flagsPending; }
  const rec = key ? load().chats[key] : session.flagsPending;
  return { starred: !!(rec && rec.starred), important: !!(rec && rec.important) };
}

/**
 * Sets or clears one mark of a chat. Gives the chat's marks after it.
 * @param {object} session
 * @param {'starred'|'important'} flag
 * @param {boolean} on
 */
function set(session, flag, on) {
  if (!FLAGS.includes(flag)) { throw new Error(`no such mark: ${flag} (starred or important)`); }
  const next = { ...of(session), [flag]: !!on };
  const key = keyOf(session);
  if (key) { write(key, next); } else { session.flagsPending = next; }
  return next;
}

/** A mark's name as callers may give it: star/starred/follow, flag/important. */
function flagNamed(word) {
  const w = String(word || '').toLowerCase();
  if (['star', 'starred', 'follow', 'followed'].includes(w)) { return 'starred'; }
  if (['flag', 'flagged', 'important'].includes(w)) { return 'important'; }
  return '';
}

module.exports = { FLAGS, of, set, keyOf, flagNamed, file };
