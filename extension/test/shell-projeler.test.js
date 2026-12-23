// The shell's Projeler area (shell/areas/projeler.js) over a stand-in for the editor's API and the
// work items: what it sends the page, which messages from the page it drops, and what each button
// asks of the work items. Run: node test/shell-projeler.test.js
const fs = require('fs');
const path = require('path');
const Module = require('module');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };

const warnings = [];
const infos = [];
const opened = [];
const copied = [];
const vscode = {
  window: { showWarningMessage: (m) => { warnings.push(m); }, showInformationMessage: (m) => { infos.push(m); }, setStatusBarMessage: () => {} },
  env: { openExternal: (u) => { opened.push(u); }, clipboard: { writeText: (t) => { copied.push(t); } } },
  window2: null,
  Uri: { parse: (s) => s },
};
const resolve = Module._resolveFilename;
const FAKE = path.join(__dirname, '__vscode_projeler__.js');
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolve.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: vscode };

const { register, ProjelerArea, itemOut, projectOut, messagesOut, parseDiff, numstat, choicesOf, planDiff, draftTree, refusal, TELL, ACTS, VIEWS } = require('../shell/areas/projeler');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ------------------------------------------------------------ a project and the work items

const item = (id, parent, extra = {}) => ({ id, parent, order: extra.order || id, title: `Öğe ${id}`, status: 'todo', blockedBy: [], blocked: [], ...extra });
function project() {
  return {
    id: 'p1', title: 'Demo', folder: '/tmp/demo', rootId: 'r', config: { baseBranch: 'main', depsNeed: 'done' },
    items: [
      item('r', null), item('a', 'r', { order: 'a' }), item('b', 'r', { order: 'b' }),
      item('a1', 'a', { order: 'a', status: 'running', runtime: { account: 'acc1', worktree: '/tmp/w', chats: [{ sessionId: 's1', account: 'acc1', nickname: 'Ajan', role: 'worker', started: 1 }] } }),
      item('a2', 'a', { order: 'b' }), item('a3', 'a', { order: 'c', blockedBy: ['x9'] }),
    ],
  };
}

function setup() {
  const p = project();
  const calls = [];
  const workitems = {
    projects: new Map([[p.id, p]]),
    act: (name, node) => { calls.push(['act', name, node.p.id, node.it && node.it.id, node.text, node.comment]); },
    call: async (op, args) => { calls.push(['call', op, args]); return { ok: true, data: { log: [{ at: '2026-01-01T10:00:00Z', by: 'user', kind: 'status', from: 'todo', to: 'running' }] } }; },
    startMany: async (pp, list) => { calls.push(['startMany', pp.id, list.map((x) => [x.it.id, x.account])]); },
    openRoleChat: async (pp, it, role) => { calls.push(['openRoleChat', it.id, role]); },
    newProject: async () => { calls.push(['newProject']); },
  };
  const decided = [];
  const session = { id: 'c1', sessionId: 's1', nickname: 'Ajan', state: 'permission', account: { tool: 'claude', label: 'İş', color: '' }, modelName: () => 'Sonnet', items: [{ kind: 'user', label: 'Merhaba' }, { kind: 'agent', text: 'Tamam' }, { kind: 'agent', text: 'bitti' }, { kind: 'permission', id: 'k1', title: 'Dosya yaz' }], send: (t) => { calls.push(['send', t]); } };
  let refreshed = 0;
  const shell = { area: 'projeler', areas: new Map(), registerArea(name, a) { this.areas.set(name, a); return true; }, refresh: () => { refreshed++; } };
  const deps = {
    workitems, sessions: () => [session], accounts: () => [{ id: 'acc1', label: 'İş', tool: 'claude', group: '  İş  ekibi ' }, { id: 'acc2', label: 'Ekip', tool: 'mystery' }],
    usage: () => [{ used: 3, h5: 20, week: 40 }], decide: (chat, ask, kind) => decided.push([chat, ask, kind]), toolName: (t) => (t === 'claude' ? 'Claude Code' : t), log: () => {},
  };
  const area = register(shell, deps);
  return { p, calls, decided, shell, area, deps, refreshed: () => refreshed };
}

async function main() {
  // ---------------------------------------------------------- shaping what the page gets
  {
    const out = itemOut({ id: 'x', title: 'T'.repeat(500), status: 'weird', pr: 'javascript:alert(1)', blockedBy: [], runtime: { chats: [{ sessionId: 's', role: 'worker' }] } });
    check('item: the title is cut to 200', out.title.length === 200);
    check('item: an unknown status reads as todo', out.status === 'todo');
    check('item: a PR that is not a web address is dropped', out.pr === '');
    check('item: chats keep their role', out.runtime.chats[0].role === 'worker');
    const finished = itemOut({ id: 'z', title: 'Z', status: 'toReview', blockedBy: [], runtime: { chats: [{ sessionId: 's', role: 'worker', closed: 1700000000000 }, { sessionId: 't', role: 'worker' }] } });
    check('item: a chat closed when its work was finished says so (Sohbeti aç)', finished.runtime.chats[0].closed === 1700000000000 && finished.runtime.chats[1].closed === null);
    const bad = itemOut({ id: 'y', error: 'broken file' });
    check('item: a broken item keeps its error and empty lists', bad.error === 'broken file' && Array.isArray(bad.blocked) && bad.blocked.length === 0);
    const po = projectOut(project());
    check('project: config words come through', po.baseBranch === 'main' && po.depsNeed === 'done' && po.branching === 'nested');
    check('project: every item is sent', po.items.length === 6);
    const msgs = messagesOut({ items: [{ kind: 'user', label: 'Böl' }, { kind: 'agent', text: 'Bir' }, { kind: 'agent', text: 'iki\n```faustian-items\n- a\n```' }, { kind: 'tool', title: 'create_items', status: 'completed' }] });
    check('messages: agent chunks are joined', msgs.length === 3 && msgs[1].text === 'Bir\n\niki');
    check('messages: the items block is hidden and marked', !msgs[1].text.includes('faustian-items') && msgs[1].items === true);
  }

  // ---------------------------------------------------------- registration and data()
  {
    const t = setup();
    check('register: the area is registered as projeler', t.shell.areas.has('projeler') && t.area instanceof ProjelerArea);
    const d = t.shell.areas.get('projeler').data();
    check('data: the first project is selected, its root as the node', d.sel.project === 'p1' && d.sel.node === 'r');
    check('data: the chats are keyed by session', d.chats.s1 && d.chats.s1.ask && d.chats.s1.ask.title === 'Dosya yaz');
    check('data: a chat says its model and account', d.chats.s1.model === 'Sonnet' && d.chats.s1.account === 'İş');
    check('data: an unknown tool does not break the accounts', d.accounts[1].toolName === 'mystery' && /^var\(--/.test(d.accounts[1].color));
    check('data: usage is zipped onto the accounts', d.accounts[0].week === 40 && d.accounts[0].h5 === 20);
    check('views: the eight views are known', VIEWS.length === 8 && VIEWS[0] === 'agac' && VIEWS.includes('inceleme'));
  }

  // ---------------------------------------------------------- messages the page may send
  {
    const t = setup();
    const send = (m) => t.shell.areas.get('projeler').onMessage(m);
    send(null); send('x'); send({ op: 'nope', project: 'p1' });
    send({ op: 'act', project: 'p1', item: 'a1', name: 'rm -rf' });
    send({ op: 'act', project: '../p1', item: 'a1', name: 'open' });
    send({ op: 'act', project: 'p1', item: 'A1;', name: 'open' });
    send({ op: 'act', project: 'p1', item: 'a1', name: 'answer', text: '   ' });
    send({ op: 'ui', view: 'evil' });
    await sleep(10);
    check('messages: bad ids, unknown ops and unknown acts are dropped', t.calls.length === 0, t.calls);
    check('messages: an unknown view is not taken', t.area.sel.view === undefined || VIEWS.includes(t.area.sel.view));
    const before = t.refreshed();
    send({ op: 'ui', project: 'p1', node: 'a', view: 'pano' });
    check('ui: the selection moves and the shell redraws', t.area.sel.node === 'a' && t.area.sel.view === 'pano' && t.refreshed() === before + 1);
    for (const name of ['start', 'accept', 'reopen', 'review']) { send({ op: 'act', project: 'p1', item: 'a1', name }); }
    send({ op: 'act', project: 'p1', item: 'a1', name: 'answer', text: 'Haftalık' });
    await sleep(10);
    check('act: every known act reaches workitems.act', ['start', 'accept', 'reopen', 'review', 'answer'].every((n) => t.calls.some((c) => c[0] === 'act' && c[1] === n && c[3] === 'a1')), t.calls);
    check('act: an answer carries its text', t.calls.some((c) => c[1] === 'answer' && c[4] === 'Haftalık'));
    check('acts: the whitelist has the right column buttons', ['accept', 'reopen', 'start', 'answer', 'askReviewer'].every((n) => ACTS.includes(n)));
  }

  // ---------------------------------------------------------- the buttons that do more
  {
    const t = setup();
    const send = (m) => t.shell.areas.get('projeler').onMessage(m);
    send({ op: 'startMany', project: 'p1', items: [{ item: 'a2' }, { item: 'a3', account: 'acc2' }, { item: 'zz' }, { item: 'a2', account: 'stranger' }] });
    await sleep(10);
    const sm = t.calls.find((c) => c[0] === 'startMany');
    check('startMany: unknown items are dropped, unknown accounts left for the picker', sm && JSON.stringify(sm[2]) === JSON.stringify([['a2', ''], ['a3', 'acc2'], ['a2', '']]), sm);

    t.calls.length = 0;
    send({ op: 'mode', project: 'p1', item: 'a', mode: 'seq' });
    await sleep(10);
    const edits = t.calls.filter((c) => c[1] === 'item.edit').map((c) => [c[2].item, c[2].blockedBy]);
    check('mode seq: each child waits for the one before, outside waits kept', JSON.stringify(edits) === JSON.stringify([['a2', ['a1']], ['a3', ['x9', 'a2']]]), edits);

    t.calls.length = 0;
    t.p.items.find((i) => i.id === 'a2').blockedBy = ['a1'];
    t.p.items.find((i) => i.id === 'a3').blockedBy = ['x9', 'a2'];
    send({ op: 'mode', project: 'p1', item: 'a', mode: 'par' });
    await sleep(10);
    const edits2 = t.calls.filter((c) => c[1] === 'item.edit').map((c) => [c[2].item, c[2].blockedBy]);
    check('mode par: sibling waits are taken off, others kept', JSON.stringify(edits2) === JSON.stringify([['a2', []], ['a3', ['x9']]]), edits2);
    send({ op: 'mode', project: 'p1', item: 'a', mode: 'both' });

    t.calls.length = 0;
    send({ op: 'move', project: 'p1', item: 'a2', dir: -1 });
    send({ op: 'move', project: 'p1', item: 'a2', dir: 1 });
    send({ op: 'move', project: 'p1', item: 'a1', dir: -1 });
    send({ op: 'move', project: 'p1', item: 'a2', dir: 5 });
    await sleep(10);
    const moves = t.calls.filter((c) => c[1] === 'item.move').map((c) => c[2]);
    check('move: up goes before the sibling above, down after the one below', moves.length === 2 && moves[0].before === 'a1' && moves[1].after === 'a3', moves);

    t.calls.length = 0;
    t.p.items.find((i) => i.id === 'a2').blockedBy = ['a1'];
    t.p.items.find((i) => i.id === 'a3').blockedBy = ['x9', 'a2'];
    send({ op: 'move', project: 'p1', item: 'a3', dir: -1 });
    await sleep(10);
    const rechain = t.calls.filter((c) => c[1] === 'item.edit').map((c) => [c[2].item, c[2].blockedBy]);
    check('move in Sırayla: the waits follow the new order', JSON.stringify(rechain) === JSON.stringify([['a3', ['x9', 'a1']], ['a2', ['a3']]]), rechain);

    t.calls.length = 0;
    send({ op: 'unblock', project: 'p1', item: 'a3', blocker: 'x9' });
    await sleep(10);
    const ub = t.calls.find((c) => c[1] === 'item.edit');
    check('unblock: the one wait is taken off', ub && JSON.stringify(ub[2].blockedBy) === JSON.stringify(['a2']), ub);

    send({ op: 'decide', project: 'p1', item: 'a1', kind: 'allow_always' });
    send({ op: 'decide', project: 'p1', item: 'a1', kind: 'drop_tables' });
    check('decide: the waiting card of the item\'s chat is answered, unknown kinds dropped', t.decided.length === 1 && t.decided[0].join() === 'c1,k1,allow_always', t.decided);

    t.calls.length = 0;
    send({ op: 'openChat', project: 'p1', item: 'a1', role: 'worker' });
    send({ op: 'openChat', project: 'p1', item: 'a1', role: 'root' });
    send({ op: 'newProject' });
    await sleep(10);
    check('openChat: only known roles; newProject goes to the work items', t.calls.filter((c) => c[0] === 'openRoleChat').length === 1 && t.calls.some((c) => c[0] === 'newProject'));

    t.p.items.find((i) => i.id === 'a1').pr = 'http://example.test/pr/1';
    send({ op: 'openPr', project: 'p1', item: 'a1' });
    t.p.items.find((i) => i.id === 'a1').pr = 'https://example.test/pr/1';
    send({ op: 'openPr', project: 'p1', item: 'a1' });
    check('openPr: only https addresses are opened', opened.length === 1 && opened[0] === 'https://example.test/pr/1', opened);
  }

  // ---------------------------------------------------------- Pano's first item and its log
  {
    const t = setup();
    const send = (m) => t.shell.areas.get('projeler').onMessage(m);
    send({ op: 'ui', view: 'pano' });
    t.shell.areas.get('projeler').data();
    await sleep(10);
    const get = t.calls.find((c) => c[1] === 'item.get');
    check('pano: with nothing picked, the log of the first running item is asked for', get && get[2].item === 'a1', get);
    const d = t.shell.areas.get('projeler').data();
    check('pano: the log comes back in words the page knows', d.log && d.log.item === 'a1' && d.log.lines[0].text === 'todo→running', d.log);
  }

  // ---------------------------------------------------------- İnceleme: a work item's review
  {
    const diff = [
      'diff --git a/src/a.js b/src/a.js', 'index 1..2 100644', '--- a/src/a.js', '+++ b/src/a.js', '@@ -10,3 +10,4 @@ function f() {',
      ' const x = 1;', '-const y = 2;', '+const y = 3;', '+const z = 4;', ' return x;',
      'diff --git a/new.txt b/new.txt', 'new file mode 100644', '--- /dev/null', '+++ b/new.txt', '@@ -0,0 +1 @@', '+hello',
      'diff --git a/old.js b/moved.js', 'similarity index 100%', 'rename from old.js', 'rename to moved.js',
    ].join('\n');
    const files = parseDiff(diff);
    check('diff: three files are read', files.length === 3, files.map((f) => f.path));
    const a = files[0];
    check('diff: counts and new-side line numbers', a.add === 2 && a.del === 1 && a.lines.find((l) => l.t === 'const z = 4;').n === 12 && !a.lines.find((l) => l.m === '-').n, a.lines);
    check('diff: a new file and a rename are told apart', files[1].status === 'A' && files[2].status === 'R' && files[2].from === 'old.js' && files[2].path === 'moved.js');
    const long = parseDiff(['diff --git a/b b/b', '--- a/b', '+++ b/b', '@@ -1 +1,9 @@', ...Array.from({ length: 9 }, (_, i) => `+l${i}`)].join('\n'), 30, 5);
    check('diff: long files are cut with a count of the rest', long[0].lines.length === 5 && long[0].more === 5 && long[0].add === 9, long[0]);

    const t = setup();
    const send = (m) => t.shell.areas.get('projeler').onMessage(m);
    send({ op: 'ui', view: 'inceleme' });
    let d = t.shell.areas.get('projeler').data();
    check('inceleme: with nothing to review there is no review and an empty queue', d.review === null && d.queue.length === 0, [d.review, d.queue]);
    const it = t.p.items.find((i) => i.id === 'a2');
    it.status = 'done'; it.criteria = [{ text: 'Çalışır', done: false }];
    t.calls.length = 0;
    d = t.shell.areas.get('projeler').data();
    check('inceleme: a done item is in the queue and picked', d.queue.length === 1 && d.queue[0].item === 'a2' && d.review && d.review.item === 'a2', d.queue);
    await sleep(20);
    check('inceleme: the item log is read for its claims and review', t.calls.some((c) => c[1] === 'item.get' && c[2].item === 'a2'));
    d = t.shell.areas.get('projeler').data();
    check('inceleme: no branch yet is said plainly', d.review.diffError && d.review.files.length === 0, d.review);
    send({ op: 'act', project: 'p1', item: 'a2', name: 'reopen', text: 'src/a.js:12 z gereksiz' });
    send({ op: 'act', project: 'p1', item: 'a2', name: 'reopen', text: 42 });
    await sleep(10);
    const re = t.calls.filter((c) => c[0] === 'act' && c[1] === 'reopen');
    check('inceleme: Yeniden aç carries the comments; a non-text comment is not passed', re.length === 2 && re[0][5] === 'src/a.js:12 z gereksiz' && re[1][5] === undefined, re);
  }

  // ---------------------------------------------------------- Pano, Planla, Kadro (reviewer notes)
  {
    check('numstat: lines added and removed; binary files count nothing', JSON.stringify(numstat('3\t1\ta.js\n-\t-\timg.png\n10\t0\tb.js\n')) === JSON.stringify({ add: 13, del: 1 }));
    const ch = choicesOf('Önce iki şey:\n```faustian-choices\n1. Kart nasıl? | POS cihazı | Ödeme linki | İkisi de\n2. Tek seçenek | yok\n```');
    check('choices: a question with its options; a line with one option is not a question', ch && ch.length === 1 && ch[0].q === 'Kart nasıl?' && ch[0].options.join() === 'POS cihazı,Ödeme linki,İkisi de');
    const msgs = messagesOut({ items: [{ kind: 'agent', text: 'Soru:\n```faustian-choices\n1. A mı B mi? | A | B\n```' }] });
    check('choices: the block is hidden from the text and comes as choices', !msgs[0].text.includes('faustian-choices') && msgs[0].choices.length === 1);
    const prev = [{ key: 'x', title: 'Kasa', criteria: ['a'], after: [], children: [{ key: 'y', title: 'Fiş', criteria: ['b', 'c'], after: [], children: [] }, { key: 'z', title: 'Rapor', criteria: [], after: [], children: [] }] }, { key: 'w', title: 'Eski', criteria: [], after: [], children: [] }];
    const cur = [{ key: 'x', title: 'Kasa', criteria: ['a', 'n'], after: [], children: [{ key: 'z', title: 'Rapor', criteria: [], after: [], children: [] }, { key: 'y', title: 'Fiş', criteria: ['b'], after: [], children: [] }] }, { key: 'q', title: 'Yeni', criteria: [], after: [], children: [] }];
    const df = planDiff(prev, cur);
    check('plan diff: added criteria, the item put above marked as moved, a change, a new item and a removed one', df.marks.kasa === '+1' && df.marks.rapor === 'moved' && df.marks['fiş'] === 'changed' && df.dropped['fiş'][0] === 'c' && df.marks.yeni === 'new' && df.removed.length === 1 && df.removed[0].title === 'Eski', df);
    check('plan diff: nothing to compare with, no marks', Object.keys(planDiff(null, cur).marks).length === 0);

    const t = setup();
    const send = (m) => t.shell.areas.get('projeler').onMessage(m);
    const a = t.p.items.find((i) => i.id === 'a');
    a.draft = true; a.criteria = [{ text: 'Bir', done: false }, { text: 'İki', done: false }];
    t.p.items.find((i) => i.id === 'b').draft = true;
    t.p.items.find((i) => i.id === 'b').criteria = [{ text: 'Üç', done: false }];
    send({ op: 'crit', project: 'p1', item: 'a', index: 1 });
    send({ op: 'crit', project: 'p1', item: 'a', index: 7 });
    send({ op: 'tell', project: 'p1', item: 'a1', what: 'tests' });
    send({ op: 'tell', project: 'p1', item: 'a1', what: 'rm -rf' });
    send({ op: 'mergeUp', project: 'p1', item: 'b' });
    send({ op: 'copy', text: '| a |' });
    send({ op: 'copy', text: 42 });
    await sleep(20);
    const edits = t.calls.filter((c) => c[0] === 'call' && c[1] === 'item.edit');
    check('crit: a tick flips that criterion only; a wrong index is dropped', edits[0] && edits[0][2].item === 'a' && edits[0][2].criteria[1].done === true && edits[0][2].criteria[0].done === false, edits);
    check('tell: Testleri çalıştır sends the fixed words to the item\'s own agent; unknown asks are dropped', t.calls.filter((c) => c[0] === 'send').length === 1 && t.calls.find((c) => c[0] === 'send')[1] === TELL.tests);
    const merge = edits.find((c) => c[2].item === 'a' && c[2].criteria.length === 3);
    check('mergeUp: the draft goes into the one above, then is deleted', merge && t.calls.some((c) => c[1] === 'item.delete' && c[2].item === 'b'), t.calls);
    check('copy: only text goes to the clipboard', copied.length === 1 && copied[0] === '| a |');
    check('draft tree: drafts nested with their criteria', draftTree(t.p, 'r').length === 2 && draftTree(t.p, 'r')[0].criteria.length === 2);

    // Planla draws only drafts: its "+ Öğe ekle" asks for a draft, or the new item would never show there.
    const added = [];
    const plainAct = t.deps.workitems.act;
    t.deps.workitems.act = (name, node) => { if (name === 'addChild') { added.push(node.draft); } };
    send({ op: 'act', project: 'p1', item: 'r', name: 'addChild', draft: true });
    send({ op: 'act', project: 'p1', item: 'r', name: 'addChild', draft: 'yes' });
    send({ op: 'act', project: 'p1', item: 'r', name: 'addChild' });
    await sleep(10);
    t.deps.workitems.act = plainAct;
    check('planla: + Öğe ekle adds a draft; elsewhere (or with a wrong flag) a plain item', added.length === 3 && added[0] === true && !added[1] && !added[2], added);
    const planPage = require('fs').readFileSync(path.join(__dirname, '..', 'media', 'shell', 'areas', 'projeler.js'), 'utf8');
    check('planla: its add row asks for a draft', /act\('addChild', f, \{ draft: true \}\)/.test(planPage));
    check('planla: an answer to the planner is kept by its message, not by its place in the sliding list', /const key = `\$\{it\.id\}:\$\{m\.time \|\| n\}/.test(planPage));

    // Gruplar ve limitler: each account's group, and a click opens the extension's group picker.
    const grouped = [];
    t.deps.setGroup = async (id) => { grouped.push(id); };
    const gd = t.shell.areas.get('projeler').data();
    check('kadro: each account comes with its group, as Hesaplar keeps it', gd.accounts[0].group === 'İş ekibi' && gd.accounts[1].group === '', gd.accounts);
    send({ op: 'group', account: 'acc2' });
    send({ op: 'group', account: 'nobody' });
    send({ op: 'group', account: 7 });
    await sleep(10);
    check('group: only a known account opens the picker', grouped.length === 1 && grouped[0] === 'acc2', grouped);

    // A handover noted in an item's chat shows in Kadro.
    const t2 = setup();
    t2.deps.sessions()[0].items.push({ kind: 'notice', time: 5, text: 'Claude Code · Kişisel hesabına devredildi (Uyanık Rıza). Bu sohbet olduğu gibi kalır.' });
    t2.shell.areas.get('projeler').onMessage({ op: 'ui', view: 'kadro' });
    const d2 = t2.shell.areas.get('projeler').data();
    check('kadro: the handover and the assignments', d2.staffing.handover && d2.staffing.handover.to === 'Claude Code · Kişisel' && d2.staffing.handover.toNickname === 'Uyanık Rıza' && d2.staffing.changes[0].item === 'a1', d2.staffing);
    check('chats: the last steps for the board\'s bars', Array.isArray(d2.chats.s1.steps));
  }

  // ---------------------------------------------------------- audit: Planla keeps the window, counts, chat names
  {
    // Planla draws the planner's chat itself: starting it does not take the window to Ajanlar.
    const t = setup();
    const quiet = [];
    t.shell.quietly = (fn) => { quiet.push('on'); const out = fn(); Promise.resolve(out).finally(() => quiet.push('off')); return out; };
    const acted = [];
    t.deps.workitems.act = async (name, node) => { acted.push([name, quiet.length, node.it && node.it.id]); };
    const send = (m) => t.shell.areas.get('projeler').onMessage(m);
    send({ op: 'plan', project: 'p1', item: 'b' });
    await sleep(10);
    check('planla: the planner starts quietly, the window stays in Projeler', acted.length === 1 && acted[0][0] === 'breakDown' && acted[0][1] === 1 && quiet.join() === 'on,off', { acted, quiet });
    send({ op: 'act', project: 'p1', item: 'b', name: 'breakDown' });
    await sleep(10);
    check('planla: its own "Planlayıcı başlat" too', acted.length === 2 && acted[1][1] === 3, acted);
    send({ op: 'ui', view: 'agac' });
    send({ op: 'act', project: 'p1', item: 'a2', name: 'start' });
    await sleep(10);
    check('other acts (Başlat) are not made quiet', acted.length === 3 && acted[2][0] === 'start' && quiet.length === 4, { acted, quiet });
    const wsrc = require('fs').readFileSync(path.join(__dirname, '..', 'workitems', 'window.js'), 'utf8');
    check('breakDown waits for the planner to start (so the quiet lasts through the account picker)', /case 'breakDown': await plan\(/.test(wsrc));

    // Pano and the review read git again on their own pace, but only when drawn: they are redrawn on a timer.
    const tt = setup();
    const ar = tt.shell.areas.get('projeler');
    tt.area.sel.view = 'inceleme';
    check('timer: no panel, no redraw', tt.area.ticks() === false);
    tt.shell.panel = {};
    check('timer: the review shown is redrawn on a timer', tt.area.ticks() === true && typeof tt.area.timer === 'object');
    tt.area.sel.view = 'agac';
    check('timer: Ağaç (no git reads) is not', tt.area.ticks() === false);
    tt.area.sel.view = 'pano';
    tt.shell.area = 'ajanlar';
    check('timer: nor Pano while another area is shown', tt.area.ticks() === false && !!ar);
    clearInterval(tt.area.timer);

    // A project without items has nothing to do: its bar and legend do not count the goal as "1 yapılacak".
    const page = require('fs').readFileSync(path.join(__dirname, '..', 'media', 'shell', 'areas', 'projeler.js'), 'utf8');
    check('legend: the goal of an empty project is not counted as an item', /if \(!pr\.leaves && it\.id === P\.rootId\) \{ return \{ n: 0,/.test(page));

    // The review page had no way back: its path kept the view on the review, and it had no views.
    check('review: its path leads back to the view it was opened from, and it shows the views', /crumb\(it, false, \{ item: '', view: backView \}\)/.test(page) && /views\(''\)\), d\('row', h\('h1'/.test(page) && /if \(view !== 'inceleme'\) \{ backView = view; \}/.test(page));

    // A work item's chat is named by its item, not "Henüz mesaj yok" (its first message is Faustian's, labelled).
    const { AgentSession } = require('../session');
    const ss = new AgentSession({ account: { id: 'a', tool: 'claude', label: 'İş' }, nickname: 'Ajan', cwd: process.cwd(), command: {} });
    ss.items.push({ kind: 'user', label: '▣ 1 Giriş ekranı', text: 'You are working on item 1 "Giriş ekranı"…' });
    check('topic: an item chat is named by its item', ss.topic() === '1 Giriş ekranı', ss.topic());
    ss.items.push({ kind: 'user', text: 'Şunu da ekle' });
    check('topic: and stays so after the user writes in it', ss.topic() === '1 Giriş ekranı', ss.topic());
    const plain = new AgentSession({ account: { id: 'a', tool: 'claude', label: 'İş' }, nickname: 'Ajan', cwd: process.cwd(), command: {} });
    plain.items.push({ kind: 'user', label: 'Hasan → Recep', text: 'relay' }, { kind: 'user', text: 'Testleri düzelt\nayrıntı' });
    check('topic: other chats go by the first message typed, as before', plain.topic() === 'Testleri düzelt', plain.topic());
  }

  // Audit follow-ups: the review page after a decision, a parent's tag, the left nav's count.
  {
    const page = require('fs').readFileSync(path.join(__dirname, '..', 'media', 'shell', 'areas', 'projeler.js'), 'utf8');
    check('review: a decided item says what happened, not "Kabul edilince…"', /if \(!can\) \{ nx\.append\(DECIDED\[it\.status\]/.test(page) && /accepted: 'Kabul edildi;/.test(page));
    check('review: "Yeniden açılırsa" only while it can still be reopened', /if \(can\) \{ nx\.append\(h\('br'\), s\('faint', `Yeniden açılırsa/.test(page));
    check('review: no "İnceleyen ajan başlat" once the item is not waiting for review', /\} else if \(!\['done', 'toReview'\]\.includes\(it\.status\)\) \{\s*blk\.append\(d\('rvbox', d\('sum', it\.status === 'accepted'/.test(page));
    const body = page.slice(page.indexOf('function groupTag(pr)'), page.indexOf('function detailColumn(it)'));
    const COLUMN_TAG = { todo: ['idle', 'PLANLANDI'], running: ['run', 'AJANDA'], toReview: ['wait', 'İNCELEMEDE'], accepted: ['run', 'BİTTİ'] };
    // eslint-disable-next-line no-new-func
    const groupTag = new Function('COLUMN_TAG', `${body}; return groupTag;`)(COLUMN_TAG);
    check('parent tag: a child in review shows İNCELEMEDE, not PLANLANDI', groupTag({ leaves: 2, bar: { accepted: 1, review: 1, running: 0, todo: 0 } })[1] === 'İNCELEMEDE');
    check('parent tag: a child with an agent shows AJANDA', groupTag({ leaves: 2, bar: { accepted: 0, review: 0, running: 1, todo: 1 } })[1] === 'AJANDA');
    check('parent tag: all accepted shows BİTTİ, nothing started PLANLANDI', groupTag({ leaves: 2, bar: { accepted: 2 } })[1] === 'BİTTİ' && groupTag({ leaves: 2, bar: { todo: 2 } })[1] === 'PLANLANDI');
    check('parent tag: the detail column uses it for a parent', /const \[tone, word\] = kids\.length \? groupTag\(pr\)/.test(page));
    check('left nav: only children with children count as sub-projects', /const groups = subs\.filter\(\(x\) => q\.children\(x\.id\)\.length\)\.length;/.test(page) && /groups \? `\$\{groups\} alt proje/.test(page));
  }

  // ---------------------------------------------------------- Projeyi kaldır: off the list, files only when ticked
  {
    const t = setup();
    const removed = [];
    let answer = { ok: true, data: { id: 'p1', kept: true } };
    t.deps.workitems.removeProject = async (id, files) => { removed.push([id, files]); if (answer.ok) { t.deps.workitems.projects.delete(id); } return answer; };
    const send = (m) => t.shell.areas.get('projeler').onMessage(m);
    send({ op: 'removeProject', project: 'nope' });
    send({ op: 'removeProject', project: '../p1' });
    await sleep(5);
    check('remove: an unknown project or a bad id is dropped', removed.length === 0, removed);
    send({ op: 'removeProject', project: 'p1', files: 'true' });
    await sleep(5);
    check('remove: anything but files: true keeps the files (off the list only)', JSON.stringify(removed) === '[["p1",false]]', removed);
    check('remove: the user is told the files stay and how to bring it back', infos.some((m) => /Demo listeden kaldırıldı\. Dosyaları yerinde; aynı klasörde yeni proje açarsan geri gelir\./.test(m)), infos);
    check('remove: the area is drawn again without the project', t.refreshed() > 0 && t.shell.areas.get('projeler').data().projects.length === 0);
    const u = setup();
    u.deps.workitems.removeProject = async (id, files) => { removed.push([id, files]); return { ok: true, data: { id } }; };
    u.shell.areas.get('projeler').onMessage({ op: 'removeProject', project: 'p1', files: true });
    await sleep(5);
    check('remove: files: true (the ticked box) deletes the item files too', JSON.stringify(removed[removed.length - 1]) === '["p1",true]');
    check('remove: … and says the code in the folder stays', infos.some((m) => /iş dosyaları silindi\. Klasördeki kod yerinde\./.test(m)), infos);
    const v = setup();
    v.deps.workitems.removeProject = async () => ({ ok: false, error: 'not allowed: only the user removes projects from the list' });
    warnings.length = 0;
    v.shell.areas.get('projeler').onMessage({ op: 'removeProject', project: 'p1' });
    await sleep(5);
    check('remove: a refusal is said in Turkish', warnings.length === 1 && warnings[0] === 'Buna izin yok.', warnings);
    // The page: a button on each project row, asked in the page first.
    const page = fs.readFileSync(path.join(__dirname, '..', 'media', 'shell', 'areas', 'projeler.js'), 'utf8').replace(/\r\n/g, '\n');
    check('remove: both project lists have the button', (page.match(/d\('s', [^\n]*\), removeBtn\(p0\)\);/g) || []).length === 2);
    const body = /async function askRemove\(p0\) \{[\s\S]*?\n  \}\n/.exec(page)[0];
    const asked = [];
    const posts = [];
    const run = async (reply) => { const fn = new Function('F', 'post', `${body}; return askRemove;`)({ states: { confirm: async (o) => { asked.push(o); return reply; } } }, (m) => posts.push(m)); await fn({ id: 'p1', title: 'Demo', personal: false }); };
    await run(null);
    check('remove page: Vazgeç sends nothing', posts.length === 0 && asked.length === 1);
    check('remove page: the question names the project, keeps the box unticked by default and says the code stays', asked[0].title === 'Demo projesi kaldırılsın mı?' && asked[0].check.label === 'Dosyaları da sil' && /Kod dosyalarına dokunulmaz/.test(asked[0].check.hint) && /\.faustian\/project/.test(asked[0].check.hint) && asked[0].yes.text === 'Projeyi kaldır' && asked[0].no === 'Vazgeç');
    await run({ checked: false });
    await run({ checked: true });
    check('remove page: yes sends files as the box was', JSON.stringify(posts) === '[{"op":"removeProject","project":"p1","files":false},{"op":"removeProject","project":"p1","files":true}]', posts);
    // The service's English refusals, in Turkish.
    check('refusal: known ones are worded', refusal('these dependencies would make a cycle') === 'Bu bağlantı bir döngü kurar: öğeler birbirini bekler.' && refusal('the item is blocked by A, B') === 'Bu öğe bekliyor: önce beklediği öğeler bitmeli.' && refusal('no project x9') === 'Proje bulunamadı; listeden kaldırılmış olabilir.');
    check('refusal: an unknown one keeps its text after a Turkish word', refusal('disk full') === 'Olmadı: disk full' && refusal('') === 'Olmadı.');
    const ext = fs.readFileSync(path.join(__dirname, '..', 'shell', 'areas', 'projeler.js'), 'utf8').replace(/\r\n/g, '\n');
    check('refusal: no English error is shown as it is any more', !/showWarningMessage\(r\.error\)/.test(ext));
  }

  console.log(`\nshell-projeler: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
