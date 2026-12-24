// Where a chat's work stands once its turn is over (chatoutcome.js): "Bitti" only for work that
// finished; sub-tasks still running, a turn cut off half way (also across a restart), or the
// account's limit are told as such, and the finished signal waits for the sub-tasks.
// Run: node test/chat-outcome.test.js
const fs = require('fs');
const path = require('path');
const o = require('../chatoutcome');
const phrases = require('../voice/phrases');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : JSON.stringify(extra)); };

const chat = (id, more = {}) => ({ id, state: 'idle', items: [{ kind: 'user', text: 'go' }], lastStop: { reason: 'end_turn' }, ...more });
const key = (s, ctx) => o.outcomeOf(s, ctx).key;

// ---- how a turn's end counts
{
  check('end_turn is done; a refusal is the agent\'s own answer', o.stopKind({ reason: 'end_turn' }) === 'done' && o.stopKind({ reason: 'refusal' }) === 'done');
  check('cancelled, cut off, an error, the agent died, Faustian quit: interrupted', ['cancelled', 'max_tokens', 'max_turn_requests', 'error', 'exited', 'quit'].every((r) => o.stopKind({ reason: r }) === 'interrupted'));
  check('an error in a limit\'s words is the limit', o.stopKind({ reason: 'error', why: 'Claude AI usage limit reached|1767250800' }) === 'limit' && o.stopKind({ reason: 'exited', why: '429 Too Many Requests' }) === 'limit' && o.stopKind({ reason: 'error', why: 'You have hit your limit · resets 7am' }) === 'limit');
  check('a network error is not the limit', o.stopKind({ reason: 'error', why: 'ECONNRESET socket hang up' }) === 'interrupted');
  check('no turn yet: nothing', o.stopKind(null) === '');
}

// ---- the outcome
{
  check('a turn running: working; a card in it: waiting', key(chat('a', { state: 'running' })) === 'working' && key(chat('a', { state: 'starting' })) === 'working' && key(chat('a', { state: 'permission' })) === 'waiting');
  check('a turn that ended normally with nothing under it: done', key(chat('a')) === 'done');
  check('...with sub-tasks still running: children, with the count', key(chat('a'), { children: 2 }) === 'children' && o.outcomeOf(chat('a'), { children: 2 }).children === 2);
  check('a cancelled turn: interrupted, never done', key(chat('a', { lastStop: { reason: 'cancelled' } })) === 'interrupted');
  check('the agent died: interrupted (state failed keeps its value)', key(chat('a', { state: 'failed', lastStop: { reason: 'exited' } })) === 'interrupted' && key(chat('a', { state: 'failed', lastStop: null, turnWasOpen: true })) === 'interrupted');
  check('the agent died while idle after a finished turn (or before any): an error, not "Yarım kaldı"', key(chat('a', { state: 'failed' })) === 'error' && key(chat('a', { state: 'ended' })) === 'error' && key(chat('a', { state: 'failed', lastStop: null })) === 'error' && o.words({ key: 'error' }) === 'Hata' && o.words({ key: 'error' }, 'en') === 'Error');
  check('the limit, with when it opens', key(chat('a', { lastStop: { reason: 'error', why: 'usage limit reached' } }), { resetsAt: 5 }) === 'limit' && o.outcomeOf(chat('a', { lastStop: { reason: 'error', why: 'usage limit reached' } }), { resetsAt: 5 }).resetsAt === 5);
  check('the agent died on the limit: the limit', key(chat('a', { state: 'failed', lastStop: { reason: 'exited', why: 'rate limit exceeded' } })) === 'limit');
  check('no turn yet: ready', key(chat('a', { lastStop: null })) === 'ready');
  check('a resetsAt is only said for the limit', o.outcomeOf(chat('a'), { resetsAt: 5 }).resetsAt === null);
}

// ---- restart: a chat whose turn was open when Faustian quit or crashed
{
  // markInterrupted (extension.js) sets this on a chat brought back with turnOpen.
  const back = chat('b', { lastStop: { reason: 'quit' }, turnWasOpen: true });
  check('brought back half way: interrupted, not done', key(back) === 'interrupted');
  back.lastStop = null; back.state = 'running';
  check('...until a new turn begins', key(back) === 'working');
  const ext = fs.readFileSync(path.join(__dirname, '..', 'extension.js'), 'utf8').replace(/\r\n/g, '\n');
  check('the open turn is kept with the open chats', /\['running', 'permission'\]\.includes\(x\.state\) \|\| \(x\.state === 'starting' && x\.turnWasOpen\) \? \{ turnOpen: true \}/.test(ext));
  check('both ways back mark it (Faustian\'s list and the editor\'s own tab)', /markInterrupted\(there\.session, e\); back\.push/.test(ext) && /session\.start\(undefined, e\.sessionId\);\n\s+markInterrupted\(session, e\);/.test(ext) && /session\.lastStop = \{ reason: 'quit', at: Date\.now\(\) \};/.test(ext));
  const ses = fs.readFileSync(path.join(__dirname, '..', 'session.js'), 'utf8').replace(/\r\n/g, '\n');
  check('a new turn clears the last end, an ended one keeps its reason', /this\.lastStop = null;\n\s+this\.turnWasOpen = false;/.test(ses) && /this\.lastStop = \{ reason, at: Date\.now\(\) \};/.test(ses) && /this\.lastStop = \{ reason: 'error', at: Date\.now\(\), why:/.test(ses));
  check('the agent dying mid-turn keeps its last words for the limit', /this\.lastStop = \{ reason: 'exited', at: Date\.now\(\), why: reason\.slice\(-300\) \};/.test(ses) && /const reason = stderr\.trim\(\)\.split\('\\n'\)\.pop\(\) \|\| '';/.test(ses));
}

// ---- what still runs under a chat
{
  const top = chat('top');
  const kid = chat('kid', { state: 'running' });
  const grand = chat('grand', { state: 'permission' });
  const idleKid = chat('idle');
  const busyIdle = chat('bg', { items: [{ kind: 'subagent', state: 'running' }] });
  const other = chat('other', { state: 'running' });
  const parents = { kid: 'top', grand: 'kid', idle: 'top', bg: 'top', other: '' };
  const parentOf = (s) => parents[s.id] || '';
  const all = [top, kid, grand, idleKid, busyIdle, other];
  check('the chats started under it at work (the chain too) and their background work count', o.childrenRunning(top, all, parentOf) === 3, o.childrenRunning(top, all, parentOf));
  check('a chat with nothing under it has none', o.childrenRunning(other, all, parentOf) === 0 && o.childrenRunning(idleKid, all, parentOf) === 0);
  check('its own background work counts: a subagent, a tool call still going', o.ownBackground(chat('x', { items: [{ kind: 'subagent', state: 'running' }, { kind: 'tool', status: 'in_progress' }, { kind: 'tool', status: 'completed' }] })) === 2);
  check('...only once its turn is over', o.ownBackground(chat('x', { state: 'running', items: [{ kind: 'subagent', state: 'running' }] })) === 0);
  const loopA = chat('la'); const loopB = chat('lb', { state: 'running' });
  check('a loop of starts does not hang', o.childrenRunning(loopA, [loopA, loopB], (s) => (s.id === 'la' ? 'lb' : 'la')) === 1);
}

// ---- what the review found: stale tool calls, the limit both ways
{
  const stale = { kind: 'tool', status: 'in_progress' };
  const hist = chat('h', { items: [{ kind: 'user', text: 'one' }, stale, { kind: 'user', text: 'two' }, { kind: 'agent', text: 'ok' }] });
  check('a tool call left pending in an older turn is not background work', o.ownBackground(hist) === 0 && key(hist) === 'done');
  const cut = chat('c', { lastStop: { reason: 'cancelled' }, items: [{ kind: 'user', text: 'go' }, { kind: 'tool', status: 'pending' }, { kind: 'subagent', state: 'running' }] });
  check('after a cancel, an error or a force-stop nothing counts as still running: "Yarım kaldı" shows', o.ownBackground(cut) === 0 && key(cut) === 'interrupted' && o.ownBackground({ ...cut, lastStop: { reason: 'error' } }) === 0);
  check('a restored chat whose turn was open: none either', o.ownBackground(chat('r', { turnWasOpen: true, lastStop: { reason: 'quit' }, items: [{ kind: 'user' }, { kind: 'tool', status: 'in_progress' }] })) === 0);
  check('the last turn\'s live tool call still counts', o.ownBackground(chat('l', { items: [{ kind: 'user' }, { kind: 'tool', status: 'in_progress' }] })) === 1);
  const ses = fs.readFileSync(path.join(__dirname, '..', 'session.js'), 'utf8').replace(/\r\n/g, '\n');
  check('cancel() and exited() end the tool calls still in flight', /endTools\(why\) \{\n\s*for \(const i of this\.items\) \{\n\s*if \(i\.kind === 'tool' && \(i\.status === 'pending' \|\| i\.status === 'in_progress'\)\) \{ i\.status = 'failed';/.test(ses) && /this\.endTools\('cancelled'\);/.test(ses) && /this\.endTools\('exited'\);/.test(ses));
  check('a force-stopped turn says how it ended', /this\.turn \+= 1;\n\s*this\.lastStop = \{ reason: 'cancelled', at: Date\.now\(\) \};/.test(ses));
  check('OpenAI\'s insufficient_quota is a balance, not a limit', o.stopKind({ reason: 'error', why: '{"error":{"code":"insufficient_quota","message":"You exceeded your current quota"}}' }) === 'interrupted' && o.stopKind({ reason: 'exited', why: 'Error: 402 Payment Required' }) === 'interrupted');
  check('retry noise before a crash is not the limit: only the last line counts', o.stopKind({ reason: 'exited', why: '429 Too Many Requests, retrying\nrate limit, retrying\nTypeError: cannot read x of undefined' }) === 'interrupted' && o.stopKind({ reason: 'exited', why: 'starting\nClaude AI usage limit reached|1767250800' }) === 'limit');
  check('a usage limit told as an ordinary answer is caught', o.limitAtEnd('Claude AI usage limit reached|1767250800', false) && o.limitAtEnd("You've hit your limit · resets 7am", false) && o.limitAtEnd('Short.', true));
  check('...and a normal answer is not', !o.limitAtEnd('All tests pass; I changed the rate limit handler in api.js.', false) && !o.limitAtEnd('x'.repeat(800), true));
}

// ---- the finished signal waits for the sub-tasks
{
  const fired = [];
  let kids = 2;
  const open = new Set();
  const sig = o.createSignals({ children: () => kids, fire: (s, reply, stop) => fired.push([s.id, stop]), isOpen: (s) => open.has(s) });
  const s = chat('p'); open.add(s);
  check('a turn that ended with sub-tasks running is not said yet', sig.turnEnded(s, 'ok', 'end_turn') === false && fired.length === 0 && sig.held().includes('p'));
  kids = 1; sig.changed();
  check('...nor while one still runs', fired.length === 0);
  kids = 0; sig.changed();
  check('...it is said once the last one is over', fired.length === 1 && fired[0][0] === 'p');
  sig.changed();
  check('...once', fired.length === 1);

  kids = 3;
  const t = chat('q'); open.add(t);
  sig.turnEnded(t, '', 'end_turn');
  t.items.push({ kind: 'user', text: 'and now this' }); t.state = 'running';
  kids = 0; sig.changed();
  check('a new turn began meanwhile: the old one is not said', fired.length === 1 && !sig.held().includes('q'));
  const u = chat('u'); open.add(u); kids = 1;
  sig.turnEnded(u, '', 'end_turn'); open.delete(u); kids = 0; sig.changed();
  check('a chat closed meanwhile is not said', fired.length === 1);

  kids = 0;
  sig.turnEnded(chat('r'), '', 'end_turn');
  check('nothing under it: said at once', fired.length === 2);
  kids = 2;
  sig.turnEnded(chat('c', { lastStop: { reason: 'cancelled' } }), '', 'cancelled');
  sig.turnEnded(chat('e'), '', 'error');
  check('an interrupted turn is told at once, sub-tasks or not', fired.length === 4 && fired[2][1] === 'cancelled' && fired[3][1] === 'error');
}

// ---- the words, and voice mode
{
  const now = new Date(2026, 11, 24, 3, 0).getTime();
  const seven = new Date(2026, 11, 24, 7, 0).getTime();
  const tomorrow = new Date(2026, 11, 25, 7, 0).getTime();
  check('"Alt işler yürütülüyor" with the count', o.words({ key: 'children', children: 2 }) === 'Alt işler yürütülüyor · 2' && o.words({ key: 'children', children: 2 }, 'en') === 'Sub-tasks running · 2');
  check('"Yarım kaldı" / "Interrupted"', o.words({ key: 'interrupted' }) === 'Yarım kaldı' && o.words({ key: 'interrupted' }, 'en') === 'Interrupted');
  check('"Limit doldu · 07:00\'de açılır"', o.words({ key: 'limit', resetsAt: seven }, 'tr', now) === "Limit doldu · 07:00'de açılır", o.words({ key: 'limit', resetsAt: seven }, 'tr', now));
  check('a reset tomorrow says so; none known says only the limit', o.words({ key: 'limit', resetsAt: tomorrow }, 'tr', now) === "Limit doldu · yarın 07:00'de açılır" && o.words({ key: 'limit' }) === 'Limit doldu');
  check('"Bitti" only for done', o.words({ key: 'done' }) === 'Bitti' && o.words({ key: 'ready' }) === 'Mesajını bekliyor');
  const lim = phrases.done({ nickname: 'Hasan', message: 'x', reply: '', stop: 'error', outcome: { key: 'limit', resetsAt: new Date().setHours(23, 59, 0, 0) } });
  check('voice: "X\'in limiti doldu, … açılır", never "bitirdi"', lim.kind === 'error' && /^Hasan'ın limiti doldu, 23:59'de açılır\.$/.test(lim.text), lim);
  const cut = phrases.done({ nickname: 'Ayşe', message: 'x', reply: 'half', stop: 'max_tokens', outcome: { key: 'interrupted' } });
  check('voice: "X yarım kaldı"', cut.text === 'Ayşe yarım kaldı.' && cut.kind === 'error');
  const fine = phrases.done({ nickname: 'Ayşe', message: 'giriş sayfasını yap', reply: 'Tamam.', stop: 'end_turn', outcome: { key: 'done' } });
  check('voice: a finished turn is still "bitirdi"', /^Ayşe bitirdi/.test(fine.text));
}

// ---- where it shows
{
  const read = (f) => fs.readFileSync(path.join(__dirname, '..', f), 'utf8').replace(/\r\n/g, '\n');
  const ext = read('extension.js');
  check('the shell\'s rows and the chat tab\'s meta carry it', /outcome: o\.key, childrenRunning: o\.children, resetsAt: o\.resetsAt, outcomeText: chatoutcome\.words\(o, 'tr'\)/.test(ext) && /update\.meta\.outcome = \{ key: o\.key, children: o\.children, resetsAt: o\.resetsAt, text: chatoutcome\.words\(o, i18n\.language\(\)\) \}/.test(ext));
  check('voice hears the turn\'s end through the held signal', /finishSignals\.turnEnded\(session, reply, stop\);/.test(ext) && !/if \(voice\) \{ voice\.turnEnded\(session, reply, stop\); \}/.test(ext));
  check('a child\'s change redraws its starters up the whole chain and lets a held signal go', /for \(let up = starterOf\(s\)\.parent; up && !seen\.has\(up\) && open\.has\(up\); up = starterOf\(open\.get\(up\)\.session\)\.parent\)/.test(ext) && /if \(session\.state !== lastState \|\| own !== lastOwn\) \{ redrawStarters\(session\); \}/.test(ext) && /finishSignals\.changed\(\);/.test(ext));
  check('...also when its own background work ends (the count, not only the state)', /const own = chatoutcome\.ownBackground\(session\);/.test(ext));
  check('a child closed while running: its starters are drawn again and the held signal looked at', /const above = startersAbove\(session\);[\s\S]{0,400}for \(const up of above\) \{ if \(open\.has\(up\.id\)\) \{ up\.onChange\(\); \} \}\n\s*finishSignals\.changed\(\);/.test(ext));
  check('a usage limit told as an ordinary answer stops the turn on the limit (the account at its full limit)', /if \(stop === 'end_turn' && chatoutcome\.limitAtEnd\(reply, resetsOf\(session\.account && session\.account\.id\) !== null\)\) \{\n\s*session\.lastStop = \{ reason: 'limit'/.test(ext));
  check('the phones and list_chats get outcome and childrenRunning; state keeps its values', /outcome: o\.key, \.\.\.\(o\.children \? \{ childrenRunning: o\.children \} : \{\}\)/.test(read('mcp-server/window.js')) && /\.\.\.\(x\.outcome \? \{ outcome: x\.outcome \} : \{\}\), \.\.\.\(x\.childrenRunning \? \{ childrenRunning: x\.childrenRunning \} : \{\}\)/.test(read('remote/hub.js')));
  const aj = read('media/shell/areas/ajanlar.js');
  check('Ajanlar: sub-tasks, half way with Devam et, the limit with another account', /c\.outcome === 'children'/.test(aj) && /'Yarım kaldı'\), outcomeBtn\('Devam et'/.test(aj) && /outcomeBtn\('Başka hesapla', \(\) => post\(\{ op: 'act', act: 'handover'/.test(aj) && /c\.outcome \? c\.outcome === 'done' : !!c\.title/.test(aj));
  check('Pano: no BİTTİ card for unfinished work', /const finished = \(c\) => \(c\.outcome \? c\.outcome === 'done' : true\);/.test(read('media/shell/shell.js')) && /OUTCOME_TAG = \{ children: \['run', 'ALT İŞLER'\], interrupted: \['wait', 'YARIM KALDI'\], limit: \['err', 'LİMİT DOLDU'\] \}/.test(read('media/shell/shell.js')));
  check('the chat page: its line with Devam et, or another account on the limit', /data-act="continueTurn"/.test(read('media/chat.js')) && /type: 'handover', account: a\.id, transcript: true/.test(read('media/chat.js')) && /case 'continueTurn': continueChat\(context, session\); break;/.test(ext));
  check('the phone page names the states', /children: 'alt işler yürütülüyor', interrupted: 'yarım kaldı', limit: 'limit doldu'/.test(read('media/remote/app.js')));
}

console.log(`\nchat outcome: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
