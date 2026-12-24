// The window's own writes while Faustian 3 owns the data folder (remote/owner.js says so).
// The hub steps aside by exiting; a window cannot, it keeps running and would go on writing files
// that Faustian 3 converted, rewrites or owns. Every such write asks here first:
//
//   if (!guard.allow('accounts')) { return; }   // refused: nothing is written, the user is told
//
// A refusal is never silent: the listeners (extension.js shows a message) hear of it, once per kind
// until the folder is Faustian 2's again, or on every try when the caller says `always` (a command
// the user just ran). `quiet` is for caches and bookkeeping that nobody typed: they are skipped and
// only logged.
//
// What this does not stop, and why it is safe, is written down in docs/ and the pull request; the
// warning text (managedByV3 in i18n.js) says it to the user in plain words.
const os = require('os');
const path = require('path');
const owner = require('./remote/owner');

/** How long a look at owner.json is kept (writes come in bursts; a cutover is not that fast). */
const TTL_MS = 1000;
const seen = new Map();
const noted = new Set();
const listeners = new Set();

const dataDir = () => path.join(os.homedir(), '.faustian');

/** What owner.json says about the folder now (kept for TTL_MS). */
function found(dir = dataDir()) {
  const now = Date.now();
  const kept = seen.get(dir);
  if (kept && now - kept.at < TTL_MS) { return kept.found; }
  const fresh = owner.read(dir);
  seen.set(dir, { at: now, found: fresh });
  return fresh;
}

/** Whether the folder is Faustian 3's (or cannot be told): the window must not write converted files. */
const blocked = (dir = dataDir()) => owner.standsDown(found(dir));

/**
 * @param {string} kind what would have been written ('accounts', 'openChats', …; i18n `managedK_<kind>`)
 * @param {{quiet?: boolean, always?: boolean}} [how]
 * @returns {boolean} true: go ahead and write. false: do not.
 */
function allow(kind, how = {}) {
  const now = found();
  if (!owner.standsDown(now)) { noted.clear(); return true; }
  if (!how.quiet && (how.always || !noted.has(kind))) {
    noted.add(kind);
    for (const listener of listeners) {
      try { listener({ kind, state: now.state, always: !!how.always }); } catch { /* a listener must not break a write that is refused anyway */ }
    }
  }
  return false;
}

/** Hears of each refusal that is not quiet. Returns the way to stop listening. */
function onRefuse(listener) { listeners.add(listener); return () => listeners.delete(listener); }

/** Forgets what was looked at and said (tests, and a window that is told the owner changed). */
function reset() { seen.clear(); noted.clear(); }

module.exports = { allow, blocked, found, onRefuse, reset, TTL_MS };
