// A chat handed over to another agent closes by itself once the new chat has started (handover.js),
// and only then: not when the new one failed, not while the old one still has something for the
// user, not after the user wrote to it. Run: node test/handover-close.test.js
const fs = require('fs');
const path = require('path');
const handover = require('../handover');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : JSON.stringify(extra)); };

let n = 0;
const chat = (more = {}) => ({ id: `c${++n}`, nickname: `Agent ${n}`, sessionId: '', state: 'idle', items: [], queued: [], account: { id: 'acc' }, cwd: '/tmp/p', topic: () => 'Fix the tests', ...more });

/** A window: the open chats, closing, and timers run by hand. */
function world(enabled = true) {
  const open = new Set();
  const closed = [];
  const due = [];
  const timers = { set: (fn) => { due.push(fn); return fn; }, clear: (fn) => { const i = due.indexOf(fn); if (i >= 0) { due.splice(i, 1); } } };
  const h = handover.create({ isOpen: (s) => open.has(s), close: (s) => { closed.push(s); open.delete(s); }, enabled: () => enabled, timers });
  const run = () => { while (due.length) { due.shift()(); } };
  return { open, closed, h, run, add: (s) => { open.add(s); return s; } };
}

// ---- the plain case: the new chat starts, the old one is idle
{
  const w = world();
  const old = w.add(chat({ sessionId: 'old-1' }));
  const next = w.add(chat({ state: 'starting' }));
  w.h.handedOver(old, next);
  check('the two know of each other', next.handedFrom.sessionId === 'old-1' && next.handedFrom.name === old.nickname && next.handedFrom.title === 'Fix the tests' && old.handedTo.chat === next.id);
  w.run();
  check('nothing closes before the new chat has started', w.closed.length === 0);
  next.sessionId = 'new-1'; next.state = 'running';
  w.h.changed(next);
  w.run();
  check('the old chat closes once the new one has started', w.closed.length === 1 && w.closed[0] === old);
  check('...and is no longer waited for', w.h.pending().length === 0);
}

// ---- the new chat fails to start
{
  const w = world();
  const old = w.add(chat({ sessionId: 'old-2' }));
  const next = w.add(chat({ state: 'starting' }));
  w.h.handedOver(old, next);
  next.state = 'failed';
  w.h.changed(next);
  w.run();
  check('the new chat failed to start: the old one stays', w.closed.length === 0 && w.h.pending().length === 0);
  next.sessionId = 'late'; next.state = 'idle';
  w.h.changed(next); w.run();
  check('...and stays after that too', w.closed.length === 0);
  const old2 = w.add(chat({ sessionId: 'old-2b' }));
  const next2 = w.add(chat({ state: 'starting' }));
  w.h.handedOver(old2, next2);
  w.open.delete(next2);
  w.h.changed(old2); w.run();
  check('the new chat closed before it started: the old one stays', w.closed.length === 0);
}

// ---- the old chat still has something for the user
{
  const w = world();
  const old = w.add(chat({ sessionId: 'old-3', state: 'running' }));
  const next = w.add(chat({ sessionId: 'new-3', state: 'running' }));
  w.h.handedOver(old, next);
  w.run();
  check('a turn running in the old chat (writing the handover) keeps it', w.closed.length === 0);
  old.state = 'permission';
  old.items.push({ kind: 'permission', id: 'p', decision: null });
  w.h.changed(old); w.run();
  check('a permission waiting keeps it', w.closed.length === 0);
  old.state = 'idle';
  w.h.changed(old); w.run();
  check('...also once the turn is over while the card is open', w.closed.length === 0);
  old.items[0].decision = 'allow_once';
  old.items.push({ kind: 'agent', text: 'Which one?\n```faustian-choices\n- a\n- b\n```' });
  w.h.changed(old); w.run();
  check('choices for the user keep it', w.closed.length === 0);
  old.items.push({ kind: 'agent', text: 'Done.' });
  w.h.changed(old); w.run();
  check('it closes when that has ended', w.closed.length === 1 && w.closed[0] === old);

  const w2 = world();
  const o = w2.add(chat({ sessionId: 'o', items: [{ kind: 'signin', state: 'ask' }] }));
  const x = w2.add(chat({ sessionId: 'x', state: 'running' }));
  w2.h.handedOver(o, x); w2.run();
  check('a sign-in card open keeps it', w2.closed.length === 0);
  o.items[0].state = 'done'; o.queued.push({ text: 'later', label: 'Devir' });
  w2.h.changed(o); w2.run();
  check('a message queued keeps it', w2.closed.length === 0);
  o.queued = [];
  w2.h.changed(x); w2.run();
  check('a change in the new chat looks at the old one again', w2.closed.length === 1);
}

// ---- a turn begins while the close waits its moment
{
  const w = world();
  const old = w.add(chat({ sessionId: 'old-4' }));
  const next = w.add(chat({ sessionId: 'new-4', state: 'running' }));
  w.h.handedOver(old, next);
  old.state = 'running';
  w.run();
  check('a turn begun meanwhile keeps it', w.closed.length === 0 && w.h.pending().length === 1);
  old.state = 'idle';
  w.h.changed(old); w.run();
  check('...until it ends', w.closed.length === 1);
}

// ---- the user's own message after the handover
{
  const w = world();
  const old = w.add(chat({ sessionId: 'old-5', state: 'running', items: [{ kind: 'user', text: 'first' }] }));
  const next = w.add(chat({ sessionId: 'new-5', state: 'running' }));
  w.h.handedOver(old, next);
  old.items.push({ kind: 'user', text: 'Write the handover', label: 'Devir' });
  old.state = 'idle';
  w.h.changed(old); w.run();
  check('Faustian\'s own labelled message (the handover request) does not count as the user\'s', w.closed.length === 1);

  const w2 = world();
  const o = w2.add(chat({ sessionId: 'o5', state: 'running' }));
  const x = w2.add(chat({ sessionId: 'x5', state: 'running' }));
  w2.h.handedOver(o, x);
  o.items.push({ kind: 'user', text: 'no wait, keep going here' });
  o.state = 'idle';
  w2.h.changed(o); w2.run();
  check('the user wrote to the old chat after the handover: it is theirs, it stays', w2.closed.length === 0 && w2.h.pending().length === 0);
}

// ---- a failed old chat (its balance ran out) and the setting
{
  const w = world();
  const old = w.add(chat({ sessionId: 'old-6', state: 'failed' }));
  const next = w.add(chat({ sessionId: 'new-6', state: 'running' }));
  w.h.handedOver(old, next); w.run();
  check('an old chat whose agent failed closes too: the work went on in the new one', w.closed.length === 1);
  const off = world(false);
  const o = off.add(chat({ sessionId: 'o7' }));
  const x = off.add(chat({ sessionId: 'x7', state: 'running' }));
  off.h.handedOver(o, x); off.run();
  check('with faustian.chats.closeHandedOver off it stays', off.closed.length === 0);
  const w3 = world();
  const o3 = w3.add(chat({ sessionId: 'o8' }));
  const x3 = w3.add(chat({ state: 'starting' }));
  w3.h.handedOver(o3, x3);
  w3.open.delete(o3);
  x3.sessionId = 'x8'; x3.state = 'running';
  w3.h.changed(x3); w3.run();
  check('closed by the user meanwhile: nothing more is done', w3.closed.length === 0 && w3.h.pending().length === 0);
}

// ---- the wiring in the window
{
  const ext = fs.readFileSync(path.join(__dirname, '..', 'extension.js'), 'utf8').replace(/\r\n/g, '\n');
  check('both handovers (summary, transcript) mark the old chat to close', (ext.match(/handedOver\(session, next\)/g) || []).length === 2);
  check('the new chat links to the old one at its top', /kind: 'notice', text: t\('handedFrom', from\.name, from\.title \|\| '—'\), handedFrom:/.test(ext));
  check('Sohbeti aç reopens the old chat from its id', /case 'openHandedFrom': \{ const f = session\.handedFrom; if \(f && f\.sessionId\) \{ resumeChat\(context, f\.accountId, f\.sessionId, f\.cwd\); \}/.test(ext));
  check('every round of changes and a new id look again', /handovers\.changed\(session\);[\s\S]{0,40}\n/.test(ext) && (ext.match(/handovers\.changed\(session\)/g) || []).length === 2);
  const page = fs.readFileSync(path.join(__dirname, '..', 'media', 'chat.js'), 'utf8').replace(/\r\n/g, '\n');
  check('the chat page draws the link with its button', /item\.handedFrom\) \{/.test(page) && /dataset\.act = 'openHandedFrom'/.test(page) && /case 'openHandedFrom': vscode\.postMessage\(\{ type: 'openHandedFrom' \}\)/.test(page));
  const ok = /openHandedFrom: \(\) => true/.test(fs.readFileSync(path.join(__dirname, '..', 'shell', 'areas', 'ajanlar.js'), 'utf8').replace(/\r\n/g, '\n'));
  check('the shell passes it on from a chat\'s frame', ok && /'openHandedFrom'/.test(fs.readFileSync(path.join(__dirname, '..', 'media', 'shell', 'areas', 'ajanlar.js'), 'utf8').replace(/\r\n/g, '\n')));
}

console.log(`\nhandover close: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
