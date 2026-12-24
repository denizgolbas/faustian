// Where a chat's work stands once its own turn is over, so "Bitti" is said only of work that did
// finish. From the chat's state, how its last turn ended (session.js lastStop) and what still runs
// under it:
//   working    a turn is running (or starting)            "Çalışıyor"
//   waiting    a permission card waits in the turn         "İzin bekliyor"
//   children   its turn ended, but chats its agent started (chattree.js), or its own background
//              work (a subagent, a tool call still going), still run   "Alt işler yürütülüyor · 2"
//   interrupted the turn ended without the agent finishing: cancelled, cut off (tokens, turn
//              requests), an error, the agent's process died, or Faustian quit mid-turn
//                                                         "Yarım kaldı"
//   limit      the turn stopped on the account's usage limit   "Limit doldu · 07:00'de açılır"
//   done       the last turn ended normally, nothing runs under it   "Bitti"
//   ready      no turn yet                                 "Mesajını bekliyor"
// The chat's `state` keeps its values; this is told beside it (`outcome`, `childrenRunning`).
// And the signal that a chat finished (voice mode's "bitirdi") waits for its sub-tasks: it is given
// once, when the last one is over. No editor here, so the tests run it in Node.

/** A usage limit in an agent's words (429, "usage limit reached", quota); a balance is not one (balance.js). */
const LIMIT_RE = /usage limit|rate.?limit|limit reached|reached (your|the) (usage )?limit|hit (your|the) limit|limit (will )?resets?|\bquota\b|\b429\b|too many requests/i;

/** How a turn's end counts: 'done', 'interrupted' or 'limit'. */
function stopKind(stop) {
  if (!stop) { return ''; }
  const reason = String(stop.reason || '');
  if (reason === 'limit' || (reason !== 'end_turn' && LIMIT_RE.test(String(stop.why || '')))) { return 'limit'; }
  // A refusal is the agent's own finished answer.
  if (reason === 'end_turn' || reason === 'refusal') { return 'done'; }
  return 'interrupted';
}

const atWork = (s) => !!s && ['running', 'starting', 'permission'].includes(s.state);

/** The agent's own work going on after its turn: running subagents and tool calls not yet over. */
function ownBackground(s) {
  if (!s || s.state !== 'idle') { return 0; }
  const live = (t) => t && (t.status === 'pending' || t.status === 'in_progress');
  let n = 0;
  for (const i of s.items || []) {
    if (i.kind === 'subagent' && i.state === 'running') { n++; } else if (i.kind === 'tool' && live(i)) { n++; }
  }
  return n;
}

/**
 * How many sub-tasks of a chat still run: the chats started under it (its chain of starts, by
 * `parentOf`: a session -> the id of the open chat that started it, or '') at work, and its own
 * background work.
 * @param {object} s
 * @param {object[]} sessions The open chats.
 * @param {(s: object) => string} parentOf
 */
function childrenRunning(s, sessions, parentOf) {
  if (!s) { return 0; }
  const kids = new Map();
  for (const x of sessions || []) { const p = parentOf(x); if (p && x !== s) { if (!kids.has(p)) { kids.set(p, []); } kids.get(p).push(x); } }
  let n = 0;
  const seen = new Set([s.id]);
  const walk = (id) => {
    for (const k of kids.get(id) || []) {
      if (seen.has(k.id)) { continue; }
      seen.add(k.id);
      if (atWork(k) || ownBackground(k)) { n++; }
      walk(k.id);
    }
  };
  walk(s.id);
  return n + ownBackground(s);
}

/**
 * A chat's outcome. `children`: what childrenRunning gave; `resetsAt`: when the account's full
 * limit opens again (ms), for the limit's words.
 * @returns {{key: string, children: number, resetsAt: number|null}}
 */
function outcomeOf(s, { children = 0, resetsAt = null } = {}) {
  const out = (key) => ({ key, children, resetsAt: key === 'limit' ? resetsAt || null : null });
  if (!s) { return out('ready'); }
  if (s.state === 'running' || s.state === 'starting') { return out('working'); }
  if (s.state === 'permission') { return out('waiting'); }
  const kind = stopKind(s.lastStop);
  // Its agent died (or the chat closed): never finished; on the limit when that is why.
  if (s.state === 'failed' || s.state === 'ended') { return out(kind === 'limit' ? 'limit' : 'interrupted'); }
  if (children > 0) { return out('children'); }
  if (!kind) { return out('ready'); }
  return out(kind);
}

const pad = (n) => String(n).padStart(2, '0');
/** "07:00" today, "yarın 07:00", or a day and an hour further off. */
function opensAt(ms, now = Date.now(), lang = 'tr') {
  if (!ms) { return ''; }
  const d = new Date(ms);
  const hm = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  const day = (x) => { const y = new Date(x); y.setHours(0, 0, 0, 0); return y.getTime(); };
  const days = Math.round((day(ms) - day(now)) / 86400000);
  if (days <= 0) { return hm; }
  if (days === 1) { return lang === 'tr' ? `yarın ${hm}` : `tomorrow ${hm}`; }
  return `${d.toLocaleDateString(lang === 'tr' ? 'tr-TR' : 'en-GB', { day: 'numeric', month: 'short' })} ${hm}`;
}

/** The outcome in words, for a list's line. */
function words(o, lang = 'tr', now = Date.now()) {
  const tr = lang === 'tr';
  switch (o && o.key) {
    case 'working': return tr ? 'Çalışıyor' : 'Working';
    case 'waiting': return tr ? 'İzin bekliyor' : 'Waiting for permission';
    case 'children': return `${tr ? 'Alt işler yürütülüyor' : 'Sub-tasks running'} · ${o.children}`;
    case 'interrupted': return tr ? 'Yarım kaldı' : 'Interrupted';
    case 'limit': return o.resetsAt ? (tr ? `Limit doldu · ${opensAt(o.resetsAt, now, lang)}'de açılır` : `Limit reached · opens ${opensAt(o.resetsAt, now, lang)}`) : (tr ? 'Limit doldu' : 'Limit reached');
    case 'done': return tr ? 'Bitti' : 'Done';
    default: return tr ? 'Mesajını bekliyor' : 'Waiting for your message';
  }
}

/**
 * The finished signal, held while sub-tasks run. `turnEnded` is called when a chat's turn ends;
 * when it ends with sub-tasks running the signal waits, and `changed` (any chat changed) gives it
 * once they are over, unless a new turn began meanwhile. `fire(session, reply, stop)` is the signal.
 * @param {{ children: (s: object) => number, fire: (s: object, reply: string, stop: string) => void, isOpen?: (s: object) => boolean }} deps
 */
function createSignals(deps) {
  /** session id -> { s, reply, stop, turn } */
  const held = new Map();
  const turnOf = (s) => (s.items || []).filter((i) => i.kind === 'user').length;
  function turnEnded(s, reply, stop) {
    held.delete(s.id);
    // Only a turn that finished waits for its sub-tasks; an interrupted or limited one is told at once.
    if (stopKind({ reason: stop }) === 'done' && s.state === 'idle' && deps.children(s) > 0) {
      held.set(s.id, { s, reply, stop, turn: turnOf(s) });
      return false;
    }
    deps.fire(s, reply, stop);
    return true;
  }
  function changed() {
    for (const [id, h] of [...held]) {
      const s = h.s;
      if ((deps.isOpen && !deps.isOpen(s)) || turnOf(s) !== h.turn || s.state !== 'idle') { held.delete(id); continue; }
      if (deps.children(s) > 0) { continue; }
      held.delete(id);
      deps.fire(s, h.reply, h.stop);
    }
  }
  return { turnEnded, changed, held: () => [...held.keys()] };
}

module.exports = { LIMIT_RE, stopKind, ownBackground, childrenRunning, outcomeOf, opensAt, words, createSignals };
