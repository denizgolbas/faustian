// Work items without the editor: front matter, order keys, roll-up, the permission table, the
// projects service (revisions, the watcher, starting in a worktree, committing) and the text
// protocols. Run: node test/workitems.test.js. WORKITEMS_TMP picks the scratch folder.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');

const TMP = fs.mkdtempSync(path.join(process.env.WORKITEMS_TMP || os.tmpdir(), 'faustian-items-'));
const fm = require('../workitems/frontmatter');
const model = require('../workitems/model');
const protocol = require('../workitems/protocol');
const prompts = require('../workitems/prompts');
const gitm = require('../workitems/git');
const { ProjectsService } = require('../workitems/service');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : extra)); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const git = (cwd, ...args) => execFileSync('git', args, { cwd, encoding: 'utf8', env: { ...process.env, GIT_AUTHOR_NAME: 'T', GIT_AUTHOR_EMAIL: 't@example.com', GIT_COMMITTER_NAME: 'T', GIT_COMMITTER_EMAIL: 't@example.com' } }).trim();
process.env.GIT_AUTHOR_NAME = 'T'; process.env.GIT_AUTHOR_EMAIL = 't@example.com'; process.env.GIT_COMMITTER_NAME = 'T'; process.env.GIT_COMMITTER_EMAIL = 't@example.com';

function frontMatter() {
  const data = { id: 'k3f9qa', parent: '7hd2mz', order: 'm', title: 'Giriş sayfası: "e-posta" ve şifre', status: 'running', flags: ['needs-design', 'risky'], owner: 'agent claude', branch: 'faustian/login-page-k3f9qa', blockedBy: ['p2xq8r'], created: '2026-12-19T10:02:00Z', rev: 7, draft: true };
  const body = fm.stringifyBody({ description: 'Email and password sign-in.\n\nSecond paragraph.', criteria: [{ text: 'Lands on the dashboard.', done: false }, { text: 'Error under the field: never a toast.', done: true }], result: 'Added LoginPage.' });
  const text = fm.stringify(data, body);
  const back = fm.parse(text);
  check('front matter: round trip of strange titles, lists, numbers, booleans', JSON.stringify(back.data) === JSON.stringify({ ...data }) || Object.keys(data).every((k) => JSON.stringify(back.data[k]) === JSON.stringify(data[k])), JSON.stringify(back.data));
  const b = fm.parseBody(back.body);
  check('front matter: body sections round trip', b.description === 'Email and password sign-in.\n\nSecond paragraph.' && b.criteria.length === 2 && b.criteria[1].done && b.criteria[1].text === 'Error under the field: never a toast.' && b.result === 'Added LoginPage.', JSON.stringify(b));
  for (const title of ['yes', '123', 'a: b', '- dash', '#hash', 'x # y', '[x]', 'a, b', ' padded ', '', 'null', 'Çalışma: ğüşiöç İ', "it's", 'tab\there', 'back\\slash', 'line\nbreak', '3.5', 'true']) {
    const t = fm.parse(fm.stringify({ id: 'x', title }, '')).data.title;
    if (t !== title) { check(`front matter: title ${JSON.stringify(title)} survives`, false, JSON.stringify(t)); }
  }
  check('front matter: every awkward title survives a round trip', true);
  const flags = fm.parse(fm.stringify({ id: 'x', flags: ['a,b', 'c]', 'ok'] }, '')).data.flags;
  check('front matter: list items with commas and brackets survive', JSON.stringify(flags) === JSON.stringify(['a,b', 'c]', 'ok']), JSON.stringify(flags));
  const refuse = (name, text) => { let ok = false; try { fm.parse(text); } catch (e) { ok = e instanceof fm.FrontMatterError; } check(`front matter: refuses ${name}`, ok); };
  refuse('a missing block', 'title: x\n');
  refuse('an unclosed block', '---\ntitle: x\n');
  refuse('nested maps', '---\ndefaults:\n  tool: claude\n---\n');
  refuse('block lists', '---\nflags:\n- a\n---\n');
  refuse('anchors', '---\ntitle: &a x\n---\n');
  refuse('multi-line strings', '---\ntitle: |\n  x\n---\n');
  refuse('unclosed quotes', '---\ntitle: "x\n---\n');
  refuse('a key twice', '---\ntitle: a\ntitle: b\n---\n');
  refuse('an unclosed list', '---\nflags: [a, b\n---\n');
  const hand = fm.parse("---\ntitle: 'single ''quoted'''\nflags: [a, \"b c\"]   # comment\nrev: 3\n---\nbody\n");
  check('front matter: single quotes, comments and plain numbers read', hand.data.title === "single 'quoted'" && hand.data.flags.join('|') === 'a|b c' && hand.data.rev === 3 && hand.body === 'body\n');
}

function orderKeys() {
  let ok = true;
  const keys = ['n'];
  // Insert many times at random places, then at the edges; order must stay strict.
  let seed = 7;
  const rand = (n) => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed % n; };
  for (let i = 0; i < 400; i++) {
    const at = rand(keys.length + 1);
    const k = model.between(at ? keys[at - 1] : '', at < keys.length ? keys[at] : '');
    if (!k || (at && !(k > keys[at - 1])) || (at < keys.length && !(k < keys[at]))) { ok = false; break; }
    keys.splice(at, 0, k);
  }
  check('order keys: 400 inserts at random places stay strictly ordered', ok && new Set(keys).size === keys.length);
  let a = 'm', b = 'n', deep = true;
  for (let i = 0; i < 60; i++) { const k = model.between(a, b); if (!k || !(k > a && k < b)) { deep = false; break; } b = k; }
  check('order keys: inserting between the same two again and again', deep);
  check('order keys: no room between hand-written keys is reported', model.between('a', 'a') === null && model.between('m', 'ma') === null);
  const s = model.spread(30);
  check('order keys: spread keys are ordered and leave room', s.every((k, i) => i === 0 || k > s[i - 1]) && s.every((k, i) => i === 0 || model.between(s[i - 1], k)));
}

function treeOf(spec) {
  // spec: [id, parent, status, extra?]
  const items = new Map();
  spec.forEach(([id, parent, status, extra], i) => items.set(id, { id, parent, order: String.fromCharCode(98 + i), title: id, status, flags: [], blockedBy: [], draft: false, ...(extra || {}) }));
  return items;
}

function rollup() {
  const items = treeOf([
    ['root', null, 'todo'],
    ['a', 'root', 'todo'], ['a1', 'a', 'accepted'], ['a2', 'a', 'accepted'], ['a3', 'a', 'dropped'],
    ['b', 'root', 'todo'], ['b1', 'b', 'accepted'], ['b2', 'b', 'accepted'], ['b3', 'b', 'accepted'], ['b4', 'b', 'done'], ['b5', 'b', 'running'],
    ['c', 'root', 'running'], ['c1', 'c', 'accepted'], ['c2', 'c', 'todo', { draft: true }],
    ['d', 'root', 'toReview'],
  ]);
  const r = model.rollup(items, 'root', (id) => id === 'c', (id) => id === 'b5');
  check('roll-up: a parent whose children are all accepted (one dropped) is complete', r.get('a').complete && r.get('a').done === 2 && r.get('a').total === 2);
  check('roll-up: "3/5" for three accepted of five', r.get('b').done === 3 && r.get('b').total === 5 && model.progressText(r.get('b')) === '3/5 ▰▰▰▱▱', model.progressText(r.get('b')));
  check('roll-up: the bar counts leaves by state', JSON.stringify(r.get('b').bar) === JSON.stringify({ accepted: 3, review: 1, running: 1, todo: 0 }), JSON.stringify(r.get('b').bar));
  check('roll-up: a parent with work of its own must itself be accepted', !r.get('c').complete && r.get('c').total === 1);
  check('roll-up: drafts are left out', r.get('c').total === 1);
  check('roll-up: needs-you and to-review bubble up', r.get('root').needYou === 1 && r.get('root').toReview === 2 && r.get('b').needYou === 1, JSON.stringify(r.get('root')));
  check('roll-up: the goal is not complete while a child is not', !r.get('root').complete && r.get('root').done === 1 && r.get('root').total === 4);
  items.get('c').status = 'accepted'; items.get('b4').status = 'accepted'; items.get('b5').status = 'dropped'; items.get('d').status = 'accepted';
  const r2 = model.rollup(items, 'root', (id) => id === 'c');
  check('roll-up: the goal turns complete once the last child is accepted', r2.get('root').complete && r2.get('b').complete);
  const idx = model.index(items, 'root');
  check('outline numbers from the order', idx.numbers.get('a') === '1' && idx.numbers.get('b3') === '2.3' && idx.numbers.get('d') === '4');
}

function dependencies() {
  const items = treeOf([['root', null, 'todo'], ['x', 'root', 'done'], ['y', 'root', 'todo', { blockedBy: ['x'] }], ['z', 'root', 'todo', { blockedBy: ['y'] }]]);
  check('dependencies: blocked until accepted', model.blockers(items, items.get('y'), 'accepted').join() === 'x');
  check('dependencies: depsNeed done counts done', model.blockers(items, items.get('y'), 'done').length === 0);
  check('dependencies: cycles found', model.makesCycle(items, 'x', ['z']) && !model.makesCycle(items, 'x', ['root']));
}

function permissions() {
  const items = treeOf([['root', null, 'todo'], ['w', 'root', 'running'], ['wc', 'w', 'todo'], ['wd', 'w', 'todo', { draft: true }], ['wcr', 'w', 'running'], ['o', 'root', 'todo'], ['od', 'o', 'todo', { draft: true }]]);
  const ctx = { items, rootId: 'root', settings: {} };
  const user = { kind: 'user' };
  const worker = { kind: 'agent', item: 'w', role: 'worker' };
  const planner = { kind: 'agent', item: 'o', role: 'planner' };
  const reviewer = { kind: 'agent', item: 'w', role: 'reviewer', mayAccept: false };
  const trusted = { ...reviewer, mayAccept: true };
  const other = { kind: 'agent' };
  const T = (id) => items.get(id);
  // [caller, action, target, allowed]
  const table = [
    // Create items: the user anywhere; a worker under its own item; nobody else.
    [user, 'create', 'o', true], [worker, 'create', 'w', true], [worker, 'create', 'wc', true], [worker, 'create', 'o', false], [other, 'create', 'w', false], [reviewer, 'create', 'w', false],
    [planner, 'create', 'o', true], [planner, 'create', 'od', true], [planner, 'create', 'w', false],
    // Edit title, description: the user; a worker only appends to its own; a planner its drafts.
    [user, 'edit', 'w', true], [worker, 'edit', 'w', false], [worker, 'editAppend', 'w', true], [worker, 'editAppend', 'wc', false], [other, 'edit', 'w', false], [planner, 'edit', 'od', true], [planner, 'edit', 'o', false],
    // Criteria: the user; agents only propose.
    [user, 'criteria', 'w', true], [worker, 'criteria', 'w', false], [reviewer, 'criteria', 'w', false], [planner, 'criteria', 'od', true],
    // Move, delete: the user; a worker its own todo children.
    [user, 'move', 'w', true], [worker, 'move', 'wc', true], [worker, 'move', 'wcr', false], [worker, 'delete', 'wc', true], [worker, 'delete', 'w', false], [other, 'move', 'wc', false], [reviewer, 'move', 'wc', false],
    // Claim: its own item; others only with agentsMayClaim.
    [user, 'claim', 'o', true], [worker, 'claim', 'w', true], [worker, 'claim', 'o', false], [other, 'claim', 'o', false], [reviewer, 'claim', 'w', false],
    // Status.
    [worker, 'status.done', 'w', true], [worker, 'status.toReview', 'w', true], [worker, 'status.done', 'o', false], [other, 'status.done', 'w', false], [reviewer, 'status.done', 'w', false],
    [user, 'status.accepted', 'w', true], [worker, 'status.accepted', 'w', false], [other, 'status.accepted', 'w', false], [reviewer, 'status.accepted', 'w', false], [trusted, 'status.accepted', 'w', true], [planner, 'status.accepted', 'o', false],
    [user, 'status.reopened', 'w', true], [worker, 'status.reopened', 'w', false], [reviewer, 'status.reopened', 'w', false], [trusted, 'status.reopened', 'w', true],
    [user, 'status.dropped', 'w', true], [worker, 'status.dropped', 'w', false], [reviewer, 'status.dropped', 'w', false],
    // Flags: a worker its own item and children; a reviewer its review item.
    [user, 'flags', 'o', true], [worker, 'flags', 'w', true], [worker, 'flags', 'wc', true], [worker, 'flags', 'o', false], [other, 'flags', 'w', false], [reviewer, 'flags', 'w', true], [reviewer, 'flags', 'wc', false],
    // Attach results.
    [user, 'attach', 'w', true], [worker, 'attach', 'w', true], [other, 'attach', 'w', false], [reviewer, 'attach', 'w', true], [worker, 'attach', 'o', false],
    // Start: a worker its own children only.
    [user, 'start', 'o', true], [worker, 'start', 'wc', true], [worker, 'start', 'w', false], [worker, 'start', 'o', false], [other, 'start', 'o', false], [reviewer, 'start', 'wc', false], [planner, 'start', 'od', false],
  ];
  const wrong = table.filter(([c, a, id, want]) => (model.may(c, a, T(id), ctx) === '') !== want);
  check(`permission table: ${table.length} caller and action pairs`, !wrong.length, wrong.map(([c, a, id, want]) => `${c.kind}/${c.role || ''} ${a} ${id}: want ${want}`).join('; '));
  check('permission table: agentsMayClaim lets an agent claim', model.may(other, 'claim', T('o'), { ...ctx, settings: { agentsMayClaim: true } }) === '');
  check('permission table: an agent can never accept, whatever the setting', /never accept/.test(model.may(worker, 'status.accepted', T('w'), { ...ctx, settings: { agentsMayClaim: true } })));
  // Creating a project: the user always; an agent (any role) only with agentsMayCreate.
  check('permission table: agents create projects only with agentsMayCreate', model.may(user, 'createProject', null, ctx) === ''
    && [worker, other, planner, reviewer].every((c) => /agentsMayCreate is off/.test(model.may(c, 'createProject', null, ctx)) && model.may(c, 'createProject', null, { ...ctx, settings: { agentsMayCreate: true } }) === ''));
}

function protocols() {
  const reply = [
    'Here is the plan.',
    '```faustian-items',
    '- Login page',
    '  Email and password sign-in.',
    '  More words.',
    '  - [ ] Lands on the dashboard.',
    '  - [ ] Error under the field.',
    '  after: Auth API',
    '  - Form validation',
    '    - [ ] Empty fields are refused.',
    '- Auth API',
    '  - [ ] Returns a token.',
    'stray: text',
    '```',
  ].join('\n');
  const b = protocol.itemsBlock(reply);
  check('faustian-items: items, descriptions, criteria, after, children', b.items.length === 2 && b.items[0].description === 'Email and password sign-in.\nMore words.' && b.items[0].criteria.length === 2 && b.items[0].after[0] === 'Auth API' && b.items[0].children[0].title === 'Form validation' && b.items[0].children[0].criteria[0] === 'Empty fields are refused.' && b.items[1].criteria.length === 1, JSON.stringify(b));
  check('faustian-items: no block is null', protocol.itemsBlock('nothing here') === null);
  const bad = protocol.itemsBlock('```faustian-items\n  - [ ] orphan\nwords\n- Ok\n```');
  check('faustian-items: malformed lines are left out with a notice', bad.items.length === 1 && bad.problems.length === 2, JSON.stringify(bad));
  const lines = protocol.itemLines('I finished.\nITEM: flag: +risky -needs-design\nITEM: done: Added the page and 14 tests.\n');
  check('ITEM: lines read at the end', lines.actions.length === 2 && lines.actions[0].add[0] === 'risky' && lines.actions[0].remove[0] === 'needs-design' && lines.actions[1].kind === 'done' && lines.actions[1].text === 'Added the page and 14 tests.');
  const mid = protocol.itemLines('Use ITEM: done: x to report.\nThen I stopped.');
  check('ITEM: lines in the middle of a reply are not read', mid.actions.length === 0);
  const rev = protocol.itemLines('Review.\nITEM: finding: high src/a.js:42 Shown as a toast.\nITEM: verdict: reopen: Show it under the field.\nITEM: nonsense\nITEM: done:');
  check('ITEM: findings and verdicts; malformed ones are problems', rev.actions.length === 2 && rev.actions[0].line === 42 && rev.actions[0].file === 'src/a.js' && rev.actions[1].verdict === 'reopen' && rev.actions[1].comment === 'Show it under the field.' && rev.problems.length === 2, JSON.stringify(rev));
}

function context() {
  const item = { title: 'Login', description: 'D'.repeat(200), criteria: [{ text: 'one' }, { text: 'two' }] };
  const p = prompts.workerPrompt({ project: { title: 'Shop' }, item, number: '1.2', ancestors: [{ number: '1', title: 'Web', description: 'A'.repeat(5000) }], deps: [{ number: '2', title: 'Auth', status: 'accepted', result: 'R'.repeat(9000) }], siblings: [{ number: '1.1', title: 'Header', status: 'done', result: 'S'.repeat(9000) }], branch: 'faustian/login-x', worktree: '/w', limit: 12000 });
  check('context: kept under 12,000 characters', p.length <= 12000, p.length);
  check('context: the item, numbered criteria, branch and the protocol always fit', p.includes('1. one') && p.includes('2. two') && p.includes('faustian/login-x') && p.includes('ITEM: done:') && p.includes('.faustian/project/'));
  check('context: ancestors and results are cut from the middle', p.includes('[…]') && p.includes('Web') && p.includes('Header'));
}

async function service() {
  const HOME = path.join(TMP, 'home');
  const repo = path.join(TMP, 'shop');
  fs.mkdirSync(repo, { recursive: true });
  git(repo, 'init', '-q', '-b', 'main');
  fs.writeFileSync(path.join(repo, 'README.md'), 'shop\n');
  git(repo, 'add', '.');
  git(repo, 'commit', '-q', '-m', 'first');
  const changes = [];
  const live = new Map();
  const svc = new ProjectsService({ home: HOME, onChange: (s) => changes.push(s), liveState: (id) => live.get(id) || null, pollMs: 300 });
  const user = { kind: 'user' };
  const run = async (caller, op, args) => svc.run(caller, op, args);
  const must = async (caller, op, args) => { const r = await run(caller, op, args); if (!r.ok) { throw new Error(`${op}: ${r.error}`); } return r.data; };

  const created = await must(user, 'project.create', { folder: repo, title: 'Shop app v2', goal: 'Sell shoes online.', baseBranch: 'main' });
  const pdir = path.join(repo, '.faustian', 'project');
  check('project: project.json, the goal item and .gitattributes in the repository', fs.existsSync(path.join(pdir, 'project.json')) && fs.readFileSync(path.join(pdir, '.gitattributes'), 'utf8').includes('*.jsonl merge=union') && fs.existsSync(path.join(pdir, 'items', `${created.rootId}.md`)));
  const runtimeFile = path.join(HOME, '.faustian', 'projects', created.id, 'runtime.json');
  check('project: runtime.json per computer, owner-only', fs.existsSync(runtimeFile) && (process.platform === 'win32' || (fs.statSync(runtimeFile).mode & 0o777) === 0o600) && JSON.parse(fs.readFileSync(runtimeFile, 'utf8')).folder === repo);
  const again = await run(user, 'project.create', { folder: repo, title: 'Again' });
  check('project: one project per folder', !again.ok && /already has a project/.test(again.error));

  // Three levels, fifteen items, by hand.
  const tree = await must(user, 'items.create', { project: created.id, items: [
    { title: 'Web', children: [{ title: 'Login page', criteria: ['Lands on the dashboard.'] }, { title: 'Cart' }, { title: 'Checkout', children: [{ title: 'Card form' }, { title: 'Receipt' }] }] },
    { title: 'API', children: [{ title: 'Auth' }, { title: 'Orders' }, { title: 'Stock' }, { title: 'Prices' }, { title: 'Search' }] },
    { title: 'Ops', children: [{ title: 'Deploy' }, { title: 'Backups', after: ['Deploy'] }] },
  ] });
  const ids = {};
  const walk = (list) => list.forEach((x) => { ids[x.title] = x.id; if (x.children) { walk(x.children); } });
  walk(tree.items);
  check('items: a nested batch of 15 with outline numbers', Object.keys(ids).length === 15 && tree.items[1].children[2].number === '2.3');
  const snap = () => svc.snapshot(svc.projects.get(created.id));
  const item = (title) => snap().items.find((x) => x.id === ids[title]);
  check('items: after: by title in the batch is a dependency', item('Backups').blockedBy[0] === ids.Deploy && item('Backups').blocked[0] === ids.Deploy);

  // Progress: three of the five API items accepted.
  for (const t of ['Auth', 'Orders', 'Stock']) { await must(user, 'item.setStatus', { item: ids[t], status: 'accepted' }); }
  check('progress: API shows 3/5', model.progressText(item('API').progress) === '3/5 ▰▰▰▱▱');
  await must(user, 'item.setStatus', { item: ids.Prices, status: 'accepted' });
  check('progress: not green before the last child is accepted', !item('API').progress.complete);
  const before = changes.length;
  await must(user, 'item.setStatus', { item: ids.Search, status: 'accepted' });
  check('progress: green once the last child is accepted, and windows are told', item('API').progress.complete && changes.length > before && changes[changes.length - 1].items.find((x) => x.id === ids.API).progress.complete);

  // Revisions: a stale edit is refused with the current text.
  const rev = item('Cart').rev;
  await must(user, 'item.edit', { item: ids.Cart, title: 'Shopping cart', expectRev: rev });
  const stale = await run(user, 'item.edit', { item: ids.Cart, title: 'Basket', expectRev: rev });
  check('revisions: rev rises at every write; a stale edit is refused with the current item', !stale.ok && /changed meanwhile/.test(stale.error) && stale.current && stale.current.title === 'Shopping cart' && item('Cart').rev === rev + 1);
  check('items: the log records changes', svc.readLog(svc.projects.get(created.id), ids.Cart).some((e) => e.kind === 'edit' && e.fields.includes('title')));
  const cycle = await run(user, 'item.edit', { item: ids.Deploy, blockedBy: [ids.Backups] });
  check('dependencies: a cycle is refused', !cycle.ok && /cycle/.test(cycle.error));
  const byNumber = await must(user, 'item.get', { item: '1.3.2' });
  check('names: an item by outline number', byNumber.id === ids.Receipt);
  const byTitle = await must(user, 'item.get', { item: 'shopping' });
  check('names: an item by a unique title prefix', byTitle.id === ids.Cart);

  // Moving and reordering.
  await must(user, 'item.move', { item: ids.Receipt, before: ids['Card form'] });
  check('move: reorder before a sibling', item('Receipt').number === '1.3.1' && item('Card form').number === '1.3.2');
  await must(user, 'item.move', { item: ids.Cart, parent: ids.Checkout });
  check('move: under another parent', item('Cart').parent === ids.Checkout && item('Cart').number === '1.2.3');
  const under = await run(user, 'item.move', { item: ids.Web, parent: ids.Receipt });
  check('move: never under itself', !under.ok);

  // The watcher: a hand edit, a broken file, a deleted file.
  const file = (id) => path.join(pdir, 'items', `${id}.md`);
  const n0 = changes.length;
  fs.writeFileSync(file(ids.Deploy), fs.readFileSync(file(ids.Deploy), 'utf8').replace('title: Deploy', 'title: Deploy to production'));
  for (let i = 0; i < 30 && !(item('Deploy') && item('Deploy').title === 'Deploy to production'); i++) { await sleep(100); }
  check('watcher: a hand edit appears without a reload', item('Deploy').title === 'Deploy to production' && changes.length > n0);
  const brokenText = '---\ntitle: [broken\n---\n';
  fs.writeFileSync(file(ids.Prices), brokenText);
  for (let i = 0; i < 30 && !(snap().items.find((x) => x.id === ids.Prices) || {}).error; i++) { await sleep(100); }
  check('watcher: a broken file shows as an error', !!(snap().items.find((x) => x.id === ids.Prices) || {}).error);
  const w = await run(user, 'item.setStatus', { item: ids.Prices, status: 'todo' });
  check('watcher: a broken file is never overwritten', !w.ok && fs.readFileSync(file(ids.Prices), 'utf8') === brokenText);
  fs.rmSync(file(ids.Search));
  for (let i = 0; i < 30 && snap().items.some((x) => x.id === ids.Search); i++) { await sleep(100); }
  check('watcher: a deleted file leaves the tree', !snap().items.some((x) => x.id === ids.Search));
  // An operation re-reads the file first, so a hand edit made just before it is kept.
  fs.writeFileSync(file(ids.Orders), fs.readFileSync(file(ids.Orders), 'utf8').replace('title: Orders', 'title: Orders by hand'));
  await must(user, 'item.flags', { item: ids.Orders, add: ['risky'] });
  const ordersText = fs.readFileSync(file(ids.Orders), 'utf8');
  check('watcher: an operation applies to what is on disk now', ordersText.includes('title: Orders by hand') && ordersText.includes('flags: [risky]'));

  // Two services on one home folder stand in for a restart: the files are the truth.
  const svc2 = new ProjectsService({ home: HOME, pollMs: 0 });
  svc2.discover([]);
  check('reload: a second service reads the same tree from the files', svc2.snapshot(svc2.projects.get(created.id)).items.find((x) => x.id === ids.Orders).title === 'Orders by hand');
  svc2.close();

  // Start: a worktree and branch per item, from the parent's branch.
  const s1 = await must(user, 'item.start', { item: ids.Web, account: 'claude-work' });
  check('start: a parent gets its own branch from the base branch', s1.branch === `faustian/web-${ids.Web}` && s1.base === 'main' && fs.existsSync(path.join(repo, '.faustian', 'worktrees', ids.Web)));
  const s2 = await must(user, 'item.start', { item: ids['Login page'], account: 'claude-work' });
  check('start: a child branches from its parent\'s branch', s2.base === s1.branch && s2.branch === `faustian/login-page-${ids['Login page']}` && git(s2.cwd, 'rev-parse', '--abbrev-ref', 'HEAD') === s2.branch);
  check('start: the context has the item, its criteria and the protocol', s2.prompt.includes('Login page') && s2.prompt.includes('1. Lands on the dashboard.') && s2.prompt.includes('ITEM: done:') && s2.label.startsWith('▣ 1.1 Login page'));
  check('start: the worktrees folder is ignored', fs.readFileSync(path.join(repo, '.faustian', 'worktrees', '.gitignore'), 'utf8').trim() === '*');
  const homeStatus = git(repo, 'status', '--porcelain', '--untracked-files=all').split('\n').filter(Boolean);
  check('start: git status in the home folder shows only .faustian/project/', homeStatus.length > 0 && homeStatus.every((l) => l.slice(3).startsWith('.faustian/project/')), homeStatus.join(' | '));
  const s3 = await must(user, 'item.start', { item: ids['Login page'], account: 'claude-work' });
  check('start: an existing worktree and branch are reused', s3.cwd === s2.cwd && s3.branch === s2.branch);
  const blocked = await run(user, 'item.start', { item: ids.Backups, account: 'claude-work' });
  check('start: a blocked item cannot be started', !blocked.ok && /blocked/.test(blocked.error));

  // The chat is bound; the agent reports as that chat.
  await must(user, 'item.bind', { item: ids['Login page'], sessionId: 'sess-worker', account: 'claude-work', nickname: 'Deli Recep', role: 'worker', tool: 'claude' });
  const agent = { kind: 'agent', sessionId: 'sess-worker' };
  const acc = await run(agent, 'item.setStatus', { status: 'accepted' });
  check('agent: may never accept its own item, and the refusal is logged', !acc.ok && /never accept/.test(acc.error) && svc.readLog(svc.projects.get(created.id), ids['Login page']).some((e) => e.kind === 'refused'));
  const crit = await must(agent, 'items.update', { items: [{ item: ids['Login page'], criteria: ['Anything goes.'] }] });
  check('agent: its own criteria are only proposed', crit.items[0].notes[0].includes('proposed') && item('Login page').criteria[0].text === 'Lands on the dashboard.');
  const outside = await run(agent, 'items.create', { parent: ids.API, items: [{ title: 'Sneaky' }] });
  check('agent: cannot create items outside its own subtree', !outside.ok);
  const kids = await must(agent, 'items.create', { items: [{ title: 'Remember me checkbox' }] });
  check('agent: creates children of its own item', item('Login page') && snap().items.find((x) => x.id === kids.items[0].id).parent === ids['Login page'] && snap().items.find((x) => x.id === kids.items[0].id).createdBy === 'agent');
  const many = await run(agent, 'items.create', { items: Array.from({ length: 51 }, (_, i) => ({ title: `x${i}` })) });
  check('agent: more than 50 items in one call is refused with nobody to ask', !many.ok && /50/.test(many.error));
  const asked = [];
  svc.askMore = async (who, what, n) => { asked.push([who.sessionId, what, n]); return asked.length > 1; };
  const manyDenied = await run(agent, 'items.create', { items: Array.from({ length: 51 }, (_, i) => ({ title: `y${i}` })) });
  check('agent: ...the user is asked, and no refuses', !manyDenied.ok && /did not allow/.test(manyDenied.error) && asked.length === 1 && asked[0][1] === 'call' && asked[0][2] === 51, [manyDenied.error, asked]);
  const before51 = snap().items.length;
  const manyAllowed = await run(agent, 'items.create', { items: Array.from({ length: 51 }, (_, i) => ({ title: `z${i}` })) });
  check('agent: ...and Allow creates them all', manyAllowed.ok && snap().items.length === before51 + 51, manyAllowed.error);
  svc.createdBy.set(agent.sessionId, 190);
  const pastChat = await run(agent, 'items.create', { items: Array.from({ length: 11 }, (_, i) => ({ title: `w${i}` })) });
  check('agent: past 200 items in a chat the user is asked, and Allow starts the count again', pastChat.ok && asked[asked.length - 1][1] === 'chat' && svc.createdBy.get(agent.sessionId) === 11, [pastChat.error, asked]);
  svc.askMore = null;
  const noSummary = await run(agent, 'item.setStatus', { status: 'done' });
  check('agent: done needs a summary', !noSummary.ok && /summary/.test(noSummary.error));
  live.set('sess-worker', 'permission');
  svc.chatsChanged();
  check('needs you: a bound chat waiting for permission shows on the item and bubbles up', item('Login page').needsYou && item('Web').progress.needYou === 1);
  live.set('sess-worker', 'running');
  svc.chatsChanged();
  await must(agent, 'item.ask', { question: 'Which font?' });
  check('needs you: a question asked by the agent', item('Login page').needsYou && item('Login page').runtime.question.text === 'Which font?');
  await must(agent, 'item.setStatus', { status: 'done', summary: 'Added LoginPage with 14 tests.', criteria: [{ met: true, evidence: 'e2e passes' }] });
  check('agent: done goes to review (review: always), with its summary as the result', item('Login page').status === 'toReview' && item('Login page').result === 'Added LoginPage with 14 tests.' && !item('Login page').needsYou);

  // Review: a reviewer without may-accept only recommends; reopen sends the comment back.
  const rs = await must(user, 'review.start', { item: ids['Login page'], account: 'codex-work', mayAccept: false });
  check('review: the reviewer starts in the item\'s worktree with its criteria and the claims', rs.cwd === s2.cwd && rs.prompt.includes('Lands on the dashboard.') && rs.prompt.includes('the agent says: met'));
  await must(user, 'item.bind', { item: ids['Login page'], sessionId: 'sess-reviewer', account: 'codex-work', nickname: 'Uzun Temel', role: 'reviewer', mayAccept: false });
  const reviewer = { kind: 'agent', sessionId: 'sess-reviewer' };
  const verdict = await must(reviewer, 'review.submit', { findings: [{ severity: 'high', file: 'src/login.js', line: 42, text: 'A toast.' }], verdict: 'accept' });
  check('review: without may-accept the verdict is a recommendation', !verdict.applied && verdict.recommendation === 'accept' && item('Login page').status === 'toReview');
  const reopened = await must(user, 'item.reopen', { item: ids['Login page'], comment: 'Show the error under the field.' });
  check('review: reopen goes to the worker\'s chat, labelled Review → its nickname', item('Login page').status === 'reopened' && reopened.deliver.sessionId === 'sess-worker' && reopened.deliver.label === 'Review → Deli Recep' && reopened.deliver.text === 'Show the error under the field.');
  const cont = await must(user, 'item.continue', { item: ids['Login page'] });
  check('continue: the last worker chat in its worktree', cont.sessionId === 'sess-worker' && cont.account === 'claude-work' && cont.cwd === s2.cwd);
  await must(user, 'item.bind', { item: ids['Login page'], sessionId: 'sess-trusted', account: 'codex-work', nickname: 'Hasan', role: 'reviewer', mayAccept: true });
  const ok2 = await must({ kind: 'agent', sessionId: 'sess-trusted' }, 'review.submit', { verdict: 'accept' });
  check('review: a reviewer the user let accept does accept', ok2.applied && item('Login page').status === 'accepted');

  // The planner: drafts, accept and discard.
  await must(user, 'item.bind', { item: ids.Ops, sessionId: 'sess-planner', account: 'claude-work', nickname: 'Planner', role: 'planner' });
  const planner = { kind: 'agent', sessionId: 'sess-planner' };
  const block = protocol.itemsBlock('```faustian-items\n- Monitoring\n  - [ ] Alerts reach the phone.\n  - Dashboards\n- Runbooks\n  after: Monitoring\n```');
  const drafts = await must(planner, 'items.create', { items: block.items });
  check('planner: a faustian-items block becomes drafts under the item it plans', drafts.items.length === 2 && item('Monitoring') === undefined && snap().items.filter((x) => x.draft).length === 3 && snap().items.find((x) => x.title === 'Runbooks').blockedBy.length === 1);
  check('planner: drafts are not counted in progress', item('Ops').progress.total === 2);
  const plannerOutside = await run(planner, 'items.create', { parent: ids.Web, items: [{ title: 'Nope' }] });
  check('planner: cannot create outside the item it plans', !plannerOutside.ok);
  const plannerEdit = await run(planner, 'items.update', { items: [{ item: ids.Deploy, title: 'Renamed' }] });
  check('planner: changes drafts only', !plannerEdit.ok);
  const ps = await must(user, 'plan.start', { item: ids.Ops, account: 'claude-work' });
  check('plan: the start says the account, so a window can open the chat (CLI, Link)', ps.account === 'claude-work' && ps.role === 'planner');
  await must(user, 'plan.accept', { item: ids.Ops });
  check('plan: accepting turns drafts into todo', snap().items.filter((x) => x.draft).length === 0 && snap().items.find((x) => x.title === 'Monitoring').status === 'todo' && item('Ops').progress.total === 4);
  // Sizes and draft versions (Planla, 4c).
  const sized = protocol.itemsBlock('```faustian-items\n- Sized\n  size: m\n```');
  check('protocol: a size line gives the item its size', sized.items[0].size === 'M' && !sized.problems.length);
  await must(planner, 'items.create', { items: [{ title: 'Small one', size: 's' }, { title: 'No size', size: 'huge' }] });
  check('size: S, M or L is kept; anything else is no size', snap().items.find((x) => x.title === 'Small one').size === 'S' && snap().items.find((x) => x.title === 'No size').size === '');
  await must(user, 'item.edit', { item: snap().items.find((x) => x.title === 'No size').id, size: 'L' });
  check('size: the user can set it', snap().items.find((x) => x.title === 'No size').size === 'L');
  const v1 = await must(user, 'plan.saveVersion', { item: ids.Ops, items: [{ key: 'a', title: 'Small one', criteria: ['x'], children: [] }] });
  const v1again = await must(user, 'plan.saveVersion', { item: ids.Ops, items: [{ key: 'a', title: 'Small one', criteria: ['x'], children: [] }] });
  const v2 = await must(user, 'plan.saveVersion', { item: ids.Ops, items: [{ key: 'a', title: 'Small one', criteria: ['x', 'y'], size: 'q' }] });
  check('versions: a draft the same as the last is not kept twice', v1.versions.length === 1 && v1again.versions.length === 1 && v2.versions.length === 2 && v2.versions[1].items[0].size === '');
  const notMine = await run(planner, 'plan.saveVersion', { item: ids.Ops, items: [] });
  check('versions: only the user keeps them', !notMine.ok);
  const back = await must(user, 'plan.dropVersion', { item: ids.Ops });
  check('versions: the last can be forgotten, and they are read back', back.versions.length === 1 && (await must(user, 'plan.versions', { item: ids.Ops })).versions.length === 1);
  check('versions: kept beside the runtime, not in the project folder', fs.existsSync(path.join(path.dirname(svc.projects.get(snap().id).runtimeFile), 'plans', `${ids.Ops}.json`)));
  await must(planner, 'items.create', { items: [{ title: 'Throwaway', children: [{ title: 'Child' }] }] });
  await must(user, 'plan.discard', { item: ids.Ops });
  check('plan: discarding removes the drafts and their files', !snap().items.some((x) => x.title === 'Throwaway' || x.title === 'Child'));

  // Personal projects keep their files outside the repository.
  const other = path.join(TMP, 'notes');
  fs.mkdirSync(other, { recursive: true });
  const personal = await must(user, 'project.create', { folder: other, title: 'Personal', personal: true });
  const personalDir = path.join(HOME, '.faustian', 'projects', personal.id);
  check('personal: files in ~/.faustian/projects/<id>, nothing in the folder', fs.existsSync(path.join(personalDir, 'project.json')) && fs.existsSync(path.join(personalDir, 'items', `${personal.rootId}.md`)) && !fs.existsSync(path.join(other, '.faustian')));
  const pc = await run(user, 'project.commit', { project: personal.id });
  check('personal: nothing to commit', !pc.ok);
  const svc3 = new ProjectsService({ home: HOME, pollMs: 0 });
  check('registry: both projects are found again from their runtime files', svc3.discover([]).length === 2);
  svc3.close();

  // Commit Project Changes: only .faustian/project/, with a message listing what changed.
  fs.writeFileSync(path.join(repo, 'unrelated.txt'), 'x');
  git(repo, 'add', 'unrelated.txt');
  // The broken file is put right first.
  fs.rmSync(file(ids.Prices));
  await sleep(50);
  const c1 = await must(user, 'project.commit', { project: created.id });
  const shown = git(repo, 'show', '--stat', '--format=%s', 'HEAD');
  check('commit: only the project\'s files, with a message', c1.committed && /items added/.test(c1.message) && shown.includes('.faustian/project/') && !shown.includes('unrelated.txt') && git(repo, 'diff', '--cached', '--name-only') === 'unrelated.txt', `${c1.message} | ${shown}`);
  await must(user, 'item.setStatus', { item: ids.Deploy, status: 'accepted' });
  const c2 = await must(user, 'project.commit', { project: created.id });
  check('commit: the message names status changes', /Deploy to production: accepted/.test(c2.message), c2.message);
  const c3 = await must(user, 'project.commit', { project: created.id });
  check('commit: nothing to commit is not an error', c3.committed === false);
  check('commit: Faustian made no commit on its own', git(repo, 'rev-list', '--count', 'HEAD') === '3');

  // Git facts for review.
  fs.writeFileSync(path.join(s2.cwd, 'login.js'), 'x\n');
  git(s2.cwd, 'add', '.');
  git(s2.cwd, 'commit', '-q', '-m', 'login page');
  const files = await gitm.changedFiles(repo, s2.base, s2.branch);
  const commits = await gitm.commits(repo, s2.base, s2.branch);
  check('git: files changed and commits on the item\'s branch', files.length === 1 && files[0].path === 'login.js' && commits.length === 1 && commits[0].subject === 'login page');
  check('git: branch names fold Turkish letters', gitm.slug('Giriş Sayfası: Şifre!') === 'giris-sayfasi-sifre');
  svc.close();
}

(async () => {
  try {
    frontMatter();
    orderKeys();
    rollup();
    dependencies();
    permissions();
    protocols();
    context();
    await service();
  } catch (err) {
    failed++;
    console.log('FAIL', 'unexpected error', err.stack);
  }
  console.log(`\nwork items: ${passed} passed, ${failed} failed`);
  if (!process.env.KEEP_TMP) { fs.rmSync(TMP, { recursive: true, force: true }); }
  process.exit(failed ? 1 : 0);
})();
