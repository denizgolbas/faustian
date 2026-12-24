// A chat handed over to another agent (extension.js handOver, handOverTranscript): the old chat is
// closed by itself once the new one is at work (its first turn ended well, or runs tool calls), so
// the list keeps one chat for the work. Not before, never when the new one failed (the old one
// stays and says so), and not while the old one still has something for the user: a turn running
// (the agent writing the handover), a permission or sign-in card open, choices waiting, a message
// queued, sub-tasks running under it, another agent awaiting its reply, a message typed in its
// box; it is closed when that ends. A message the user
// writes to the old chat after the handover keeps it. Its transcript stays with its agent: the new
// chat links to it ("Devralınan sohbet", Sohbeti aç) and the Chats panel lists it.
// No editor here, so the tests run it in Node.

/** Kept a moment after the last change, so the last words are seen before the chat goes. */
const CLOSE_AFTER_MS = 1500;

/**
 * What keeps the old chat open now: '' when nothing does. `children`: its sub-tasks still running
 * (chatoutcome.js childrenRunning: chats it started, its own subagents), whose results would be
 * lost; `draft`: a message typed in its box and not sent.
 * @param {{state: string, queued?: object[], items: object[], mcpIncoming?: Map<string, unknown>}} old
 * @param {{children?: number, draft?: boolean}} [more]
 */
function keepsOpen(old, more = {}) {
  // A failed or ended agent has nothing running: the work went on in the new chat.
  if (!['idle', 'failed', 'ended'].includes(old.state)) { return old.state; }
  if ((old.queued || []).length) { return 'queued'; }
  if ((old.items || []).some((i) => (i.kind === 'permission' && !i.decision) || (i.kind === 'signin' && i.state === 'ask'))) { return 'asks'; }
  const last = [...(old.items || [])].reverse().find((i) => i.kind === 'agent');
  if (last && /```faustian-choices/.test(last.text || '')) { return 'choices'; }
  // Another agent waits for this chat's reply (send_message): it would never come.
  if (old.mcpIncoming && old.mcpIncoming.size) { return 'awaited'; }
  if (more.children > 0) { return 'children'; }
  if (more.draft) { return 'draft'; }
  return '';
}

/**
 * Where the new chat stands: 'started' once it has shown it works (its first turn ended normally,
 * or is under way with a tool call or a permission asked), 'failed' (it could not start, or its
 * first turn failed), or 'waiting'. A chat opened and given its prompt has not yet proved anything.
 */
function nextState(next) {
  if (!next || next.gone || next.state === 'failed' || next.state === 'ended') { return 'failed'; }
  if (!next.sessionId || next.state === 'starting') { return 'waiting'; }
  const items = next.items || [];
  const first = items.findIndex((i) => i.kind === 'user');
  if (first < 0) { return 'waiting'; }
  if (next.state === 'running' || next.state === 'permission') {
    return next.state === 'permission' || items.slice(first + 1).some((i) => i.kind === 'tool' || i.kind === 'permission') ? 'started' : 'waiting';
  }
  // Idle: its first turn is over; how it ended says (session.js lastStop).
  const stop = next.lastStop;
  if (!stop) { return 'waiting'; }
  return ['end_turn', 'refusal'].includes(stop.reason) ? 'started' : 'failed';
}

/**
 * @param {{ isOpen: (s: object) => boolean, close: (s: object) => void, log?: (what: string, data?: object) => void,
 *   children?: (s: object) => number, draft?: (s: object) => boolean, failed?: (old: object, next: object) => void,
 *   enabled?: () => boolean, delay?: number, timers?: { set: Function, clear: Function } }} deps
 */
function create(deps) {
  const log = deps.log || (() => {});
  const delay = deps.delay == null ? CLOSE_AFTER_MS : deps.delay;
  const timers = deps.timers || { set: (fn, ms) => setTimeout(fn, ms), clear: (t) => clearTimeout(t) };
  /** old chat's id -> { old, next, seen: how many items the old chat had at the handover } */
  const pending = new Map();
  const waits = new Map();
  const keeps = (old) => keepsOpen(old, { children: deps.children ? deps.children(old) : 0, draft: deps.draft ? deps.draft(old) : false });

  /** The old chat was handed over to `next`: the two know of each other, and the old one is to close. */
  function handedOver(old, next) {
    if (!old || !next || old === next) { return; }
    next.handedFrom = { chat: old.id, sessionId: old.sessionId || old.reopening || '', accountId: (old.account && old.account.id) || '', cwd: old.cwd || '', name: String(old.nickname || '').slice(0, 40), title: String((old.topic && old.topic()) || '').slice(0, 120) };
    old.handedTo = { chat: next.id, name: String(next.nickname || '').slice(0, 40) };
    pending.set(old.id, { old, next, seen: (old.items || []).length });
    log('handover: old chat to close', { from: old.nickname, to: next.nickname });
    check(old);
  }

  /** The user wrote to the old chat after the handover (a message of theirs, not Faustian's labelled one). */
  function userWrote(p) {
    if ((p.old.queued || []).some((q) => !q.label)) { return true; }
    return (p.old.items || []).slice(p.seen).some((i) => i.kind === 'user' && !i.label);
  }

  /** Something changed in a chat (its state, its items, its id): an old chat waiting to close is looked at again. */
  function changed(session) {
    if (!session) { return; }
    if (pending.has(session.id)) { check(session); return; }
    for (const p of pending.values()) { if (p.next === session) { check(p.old); } }
  }

  function check(old) {
    const p = pending.get(old.id);
    if (!p) { return; }
    const drop = (why) => { pending.delete(old.id); timers.clear(waits.get(old.id)); waits.delete(old.id); log('handover: old chat kept', { chat: old.nickname, why }); };
    if (!deps.isOpen(old)) { drop('closed'); return; }
    if (deps.enabled && !deps.enabled()) { drop('setting'); return; }
    const n = deps.isOpen(p.next) ? nextState(p.next) : 'failed';
    // The new chat did not get going: the old one stays, and says so.
    if (n === 'failed') { drop('new chat failed'); if (deps.failed) { deps.failed(old, p.next); } return; }
    if (userWrote(p)) { drop('user wrote'); return; }
    if (n === 'waiting' || keeps(old)) { return; }
    timers.clear(waits.get(old.id));
    waits.set(old.id, timers.set(() => {
      waits.delete(old.id);
      // Looked at once more: a turn may have begun meanwhile.
      if (!pending.has(old.id) || !deps.isOpen(old) || !deps.isOpen(p.next) || keeps(old) || nextState(p.next) !== 'started' || userWrote(p)) { if (pending.has(old.id)) { check(old); } return; }
      pending.delete(old.id);
      log('handover: old chat closed', { from: old.nickname, to: p.next.nickname });
      deps.close(old);
    }, delay));
  }

  return { handedOver, changed, pending: () => [...pending.keys()] };
}

module.exports = { create, keepsOpen, nextState, CLOSE_AFTER_MS };
