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
//   error      its agent died or the chat ended with its last turn finished (or none): "Hata"
//   done       the last turn ended normally, nothing runs under it   "Bitti"
//   ready      no turn yet                                 "Mesajını bekliyor"
// The chat's `state` keeps its values; this is told beside it (`outcome`, `childrenRunning`).
// And the signal that a chat finished (voice mode's "bitirdi") waits for its sub-tasks: it is given
// once, when the last one is over. No editor here, so the tests run it in Node.

const balance = require('./balance');

/** A usage limit in an agent's words (429, "usage limit reached", quota); a balance is not one (balance.js). */
const LIMIT_RE = /usage limit|rate.?limit|limit reached|reached (your|the) (usage )?limit|hit (your|the) limit|limit (will )?resets?|\bquota\b|\b429\b|too many requests/i;

/** The last line of an error: the stderr before it is often retry noise (429s that later passed). */
const lastLine = (text) => String(text || '').trim().split('\n').map((l) => l.trim()).filter(Boolean).pop() || '';

/** How a turn's end counts: 'done', 'interrupted' or 'limit'. */
function stopKind(stop) {
  if (!stop) { return ''; }
  const reason = String(stop.reason || '');
  if (reason === 'limit') { return 'limit'; }
  // A refusal is the agent's own finished answer.
  if (reason === 'end_turn' || reason === 'refusal') { return 'done'; }
  const why = lastLine(stop.why);
  // Out of balance or credit (OpenAI's insufficient_quota, a 402) is balance.js's card, not a limit that opens again.
  if (balance.isBalanceError(why)) { return 'interrupted'; }
  return LIMIT_RE.test(why) ? 'limit' : 'interrupted';
}

/** Words an agent ends a turn with when its account's usage limit stops it (Claude says it as an ordinary answer). */
const LIMIT_REPLY_RE = /usage limit reached|you'?ve (hit|reached) your (usage )?limit|limit reached\s*[|·∙]|limit (will )?resets? (at|in)\b/i;

/**
 * A turn that ended as an ordinary answer but was the usage limit: the account is at its full limit
 * now (usage.js, `accountFull`), with a short answer; or the answer is just the limit's words.
 */
function limitAtEnd(reply, accountFull) {
  const text = String(reply || '').trim();
  if (accountFull && text.length < 600) { return true; }
  return text.length < 300 && LIMIT_REPLY_RE.test(text);
}

const atWork = (s) => !!s && ['running', 'starting', 'permission'].includes(s.state);

/**
 * The agent's own work going on after its turn: running subagents and tool calls not yet over, of
 * its last turn only (older ones the agent never closed are not work). None after a turn that was
 * stopped, failed or cut off: what it had going stopped with it.
 */
function ownBackground(s) {
  if (!s || s.state !== 'idle' || s.turnWasOpen) { return 0; }
  if (s.lastStop && stopKind(s.lastStop) !== 'done') { return 0; }
  const items = s.items || [];
  let from = 0;
  for (let k = items.length - 1; k >= 0; k--) { if (items[k].kind === 'user') { from = k; break; } }
  const live = (t) => t && (t.status === 'pending' || t.status === 'in_progress');
  let n = 0;
  for (const i of items.slice(from)) {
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
  // Its agent died (or the chat closed): half way when a turn was cut, on the limit when that is
  // why; with its last turn finished (or none) it is an error, and finished work is not "continued".
  if (s.state === 'failed' || s.state === 'ended') {
    if (kind === 'limit') { return out('limit'); }
    return out(kind === 'interrupted' || s.turnWasOpen ? 'interrupted' : 'error');
  }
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
    case 'error': return tr ? 'Hata' : 'Error';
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

module.exports = { LIMIT_RE, LIMIT_REPLY_RE, lastLine, limitAtEnd, stopKind, ownBackground, childrenRunning, outcomeOf, opensAt, words, createSignals };
