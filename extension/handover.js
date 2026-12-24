// A chat handed over to another agent (extension.js handOver, handOverTranscript): the old chat is
// closed by itself once the new one has started, so the list keeps one chat for the work. Not while
// the new one has not started, never when it failed to start, and not while the old one still has
// something for the user: a turn running (the agent writing the handover), a permission or sign-in
// card open, choices waiting, a message queued; it is closed when that ends. A message the user
// writes to the old chat after the handover keeps it. Its transcript stays with its agent: the new
// chat links to it ("Devralınan sohbet", Sohbeti aç) and the Chats panel lists it.
// No editor here, so the tests run it in Node.

/** Kept a moment after the last change, so the last words are seen before the chat goes. */
const CLOSE_AFTER_MS = 1500;

/**
 * What keeps the old chat open now: '' when nothing does.
 * @param {{state: string, queued?: object[], items: object[]}} old
 */
function keepsOpen(old) {
  // A failed or ended agent has nothing running: the work went on in the new chat.
  if (!['idle', 'failed', 'ended'].includes(old.state)) { return old.state; }
  if ((old.queued || []).length) { return 'queued'; }
  if ((old.items || []).some((i) => (i.kind === 'permission' && !i.decision) || (i.kind === 'signin' && i.state === 'ask'))) { return 'asks'; }
  const last = [...(old.items || [])].reverse().find((i) => i.kind === 'agent');
  if (last && /```faustian-choices/.test(last.text || '')) { return 'choices'; }
  return '';
}

/** Where the new chat stands: 'started' (its agent took the chat), 'failed', or 'waiting'. */
function nextState(next) {
  if (!next || next.gone || next.state === 'failed' || next.state === 'ended') { return 'failed'; }
  return next.sessionId && next.state !== 'starting' ? 'started' : 'waiting';
}

/**
 * @param {{ isOpen: (s: object) => boolean, close: (s: object) => void, log?: (what: string, data?: object) => void,
 *   enabled?: () => boolean, delay?: number, timers?: { set: Function, clear: Function } }} deps
 */
function create(deps) {
  const log = deps.log || (() => {});
  const delay = deps.delay == null ? CLOSE_AFTER_MS : deps.delay;
  const timers = deps.timers || { set: (fn, ms) => setTimeout(fn, ms), clear: (t) => clearTimeout(t) };
  /** old chat's id -> { old, next, seen: how many items the old chat had at the handover } */
  const pending = new Map();
  const waits = new Map();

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
    if (n === 'failed') { drop('new chat failed'); return; }
    if (userWrote(p)) { drop('user wrote'); return; }
    if (n === 'waiting' || keepsOpen(old)) { return; }
    timers.clear(waits.get(old.id));
    waits.set(old.id, timers.set(() => {
      waits.delete(old.id);
      // Looked at once more: a turn may have begun meanwhile.
      if (!pending.has(old.id) || !deps.isOpen(old) || !deps.isOpen(p.next) || keepsOpen(old) || nextState(p.next) !== 'started' || userWrote(p)) { if (pending.has(old.id)) { check(old); } return; }
      pending.delete(old.id);
      log('handover: old chat closed', { from: old.nickname, to: p.next.nickname });
      deps.close(old);
    }, delay));
  }

  return { handedOver, changed, pending: () => [...pending.keys()] };
}

module.exports = { create, keepsOpen, nextState, CLOSE_AFTER_MS };
