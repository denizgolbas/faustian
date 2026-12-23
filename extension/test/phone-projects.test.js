// Projects on the phone (remote/projects.js PHONE_OPS): a real hub (scratch home), a fake window
// that makes a project as the editor does, and a phone that speaks the page's protocol with the
// page's own crypto. The phone reads projects, sets how an item's children start, answers, accepts
// a plan and an item, starts an item (its chat opens in the window), and is told when a project
// changes. What the table leaves out (creating, deleting, editing texts) is refused.
// Run: node test/phone-projects.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-phoneprojects-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const platform = require('../platform');
const C = require('../media/remote/crypto.js');
const SOCK = platform.hubSocket(HOME);
const PORT = 45000 + ((process.pid + 457) % 900);
let base = '';

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A window on the hub's socket: makes projects with `op`, and opens an item's chat when asked. */
function fakeWindow() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, link: null, id: '', results: new Map(), opened: [] };
    let buf = '';
    let next = 1;
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'status') { w.status = m; }
        if (m.t === 'pairing') { w.link = m.link; }
        if (m.t === 'approve') { w.send({ t: 'approveAnswer', id: m.id, ok: true }); }
        if (m.t === 'opResult') { const done = w.results.get(m.id); if (done) { w.results.delete(m.id); done(m); } }
        if (m.t === 'request' && m.kind === 'itemChat') { w.opened.push(m.start); w.send({ t: 'reply', id: m.id, ok: true, data: { chat: 'c9' } }); }
        if (m.t === 'request' && m.kind === 'itemDeliver') { w.send({ t: 'reply', id: m.id, ok: true, data: {} }); }
      }
    });
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    w.op = (op, args) => new Promise((done) => { const id = next++; w.results.set(id, done); w.send({ t: 'op', id, op, args }); });
    s.on('connect', () => w.send({ t: 'hello', role: 'window', label: 'Test' }));
  });
}

/** A phone's socket whose frames are kept as they come, so none is missed between two reads. */
function open() {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(base.replace(/^http/, 'ws') + '/ws');
    const got = [];
    const waiting = [];
    ws.addEventListener('message', (e) => { const f = JSON.parse(e.data); if (waiting.length) { waiting.shift()(f); } else { got.push(f); } });
    ws.next = (timeout = 8000) => new Promise((done) => {
      if (got.length) { done(got.shift()); return; }
      const timer = setTimeout(() => { waiting.splice(waiting.indexOf(take), 1); done(null); }, timeout);
      const take = (f) => { clearTimeout(timer); done(f); };
      waiting.push(take);
    });
    ws.addEventListener('open', () => resolve(ws), { once: true });
    ws.addEventListener('error', () => reject(new Error('the hub did not take the connection')), { once: true });
  });
}

async function pair(link) {
  const hash = new URLSearchParams(link.split('#')[1]);
  base = hash.get('a').split(',')[0].replace(/\/$/, '');
  const k = await (await fetch(base + '/k')).json();
  const hubPub = C.unb64(k.pub);
  const me = C.keyPair();
  const n = C.random(16);
  const shared = C.x25519(me.priv, hubPub);
  const box = C.seal(C.hkdf(shared, n, C.INFO_PAIR, 32), new Uint8Array(12), C.encode(JSON.stringify({ code: hash.get('c'), name: 'Test phone' })));
  const ws = await open();
  ws.send(JSON.stringify({ t: 'pair', v: 1, pub: C.b64(me.pub), n: C.b64(n), box: C.b64(box) }));
  let f = await ws.next();
  if (f && f.t === 'pairWait') { f = await ws.next(); }
  if (!f || f.t !== 'hello') { throw new Error(`pairing failed: ${JSON.stringify(f)}`); }
  ws.close();
  return { device: f.device, priv: me.priv, hubPub };
}

/** A paired phone: `op(name, args)` gives the reply; `seen` keeps the project change notices. */
async function connect(phone) {
  const ws = await open();
  const n = C.random(16);
  ws.send(JSON.stringify({ t: 'hello', v: 1, device: phone.device, n: C.b64(n) }));
  const f = await ws.next();
  if (!f || f.t !== 'hello') { throw new Error(`hello failed: ${JSON.stringify(f)}`); }
  const channel = C.channel(C.sessionKeys(C.x25519(phone.priv, phone.hubPub), n, C.unb64(f.n)));
  const replies = new Map();
  const seen = [];
  let ready = null;
  let next = 1;
  (async () => {
    for (;;) {
      const frame = await ws.next(60000);
      if (!frame) { return; }
      const m = channel.unwrap(frame);
      if (!m) { continue; }
      if (m.t === 'ready') { ready = m; }
      if (m.t === 'projectChanged') { seen.push(m); }
      if (m.t === 'reply' && replies.has(m.id)) { replies.get(m.id)(m); replies.delete(m.id); }
    }
  })();
  const say = (m) => ws.send(JSON.stringify(channel.wrap(m)));
  say({ t: 'auth' });
  for (let i = 0; i < 50 && !ready; i++) { await sleep(50); }
  const op = (name, args) => new Promise((done) => { const id = next++; replies.set(id, done); say({ t: 'op', id, name, args }); setTimeout(() => { if (replies.delete(id)) { done({ ok: false, error: 'no answer' }); } }, 8000); });
  return { ws, ready, op, seen };
}

async function main() {
  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '60000' }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing */ } });
  for (let i = 0; i < 50 && !platform.hubUp(SOCK); i++) { await sleep(100); }

  const w = await fakeWindow();
  w.send({ t: 'config', config: { methods: ['lan'], lanPort: PORT, pageUrl: '', expiresAt: Date.now() + 3600e3 } });
  for (let i = 0; i < 100 && !(w.status && w.status.addresses && w.status.addresses.length); i++) { await sleep(100); }
  w.send({ t: 'pairStart' });
  for (let i = 0; i < 50 && !w.link; i++) { await sleep(100); }
  const phone = await pair(w.link);
  const a = await connect(phone);
  check('the hub says it knows projects', !!a.ready && (a.ready.features || []).includes('projects'), JSON.stringify(a.ready && a.ready.features));

  // The window makes a project with three steps under its goal, and two items under the second.
  const folder = path.join(HOME, 'shop');
  fs.mkdirSync(folder);
  // A repository, so starting an item makes its branch and worktree, and its diff can be read.
  const git = (...args) => require('child_process').execFileSync('git', args, { cwd: folder, stdio: 'pipe', env: { ...process.env, GIT_AUTHOR_NAME: 'T', GIT_AUTHOR_EMAIL: 't@example.invalid', GIT_COMMITTER_NAME: 'T', GIT_COMMITTER_EMAIL: 't@example.invalid' } }).toString();
  git('init', '-q', '-b', 'main');
  fs.writeFileSync(path.join(folder, 'cart.js'), 'module.exports = [];\n');
  git('add', '.');
  git('commit', '-q', '-m', 'first');
  const made = await w.op('project.create', { folder, title: 'Shop', personal: true });
  check('the window makes a project', made.ok, JSON.stringify(made));
  const pid = made.data.id;
  const items = await w.op('items.create', { project: pid, items: [{ title: 'Base' }, { title: 'Features', children: [{ title: 'Cart', criteria: ['Adds an item'] }, { title: 'Pay' }] }, { title: 'Release' }] });
  check('...with items', items.ok && items.data.items.length === 3, JSON.stringify(items));
  const [baseId, featId, relId] = items.data.items.map((x) => x.id);
  const [cartId, payId] = items.data.items[1].children.map((x) => x.id);

  // Reading.
  const list = await a.op('project.list', { folders: ['/etc'] });
  const shop = list.ok && list.data.find((p) => p.id === pid);
  check('the phone reads the projects, whole', !!shop && shop.items.length === 6 && shop.items.some((x) => x.id === cartId && x.number === '2.1'), JSON.stringify(list).slice(0, 300));
  const snap = await a.op('project.snapshot', { project: pid });
  check('...and one project', snap.ok && snap.data.id === pid && snap.data.rootId, JSON.stringify(snap).slice(0, 200));
  const got = await a.op('item.get', { project: pid, item: cartId });
  check('...and one item with its log', got.ok && got.data.title === 'Cart' && Array.isArray(got.data.log), JSON.stringify(got).slice(0, 200));
  const versions = await a.op('plan.versions', { project: pid, item: featId });
  check('...and a plan\'s versions', versions.ok && Array.isArray(versions.data.versions));
  const diff = await a.op('item.diff', { project: pid, item: cartId });
  check('an item with no branch has no diff, and says why', diff.ok && diff.data.files.length === 0 && diff.data.why === 'noBranch', JSON.stringify(diff));
  let many = 0;
  for (let i = 0; i < 40; i++) { if ((await a.op('project.snapshot', { project: pid })).ok) { many++; } }
  check('reading is not held to the limit of actions', many === 40, String(many));

  // Sırayla / Birlikte: one operation rewrites the waits among the children.
  a.seen.length = 0;
  const seq = await a.op('item.mode', { project: pid, item: featId, mode: 'seq' });
  const afterSeq = (await a.op('project.snapshot', { project: pid })).data;
  const byId = (s, id) => s.items.find((x) => x.id === id);
  check('Sırayla: each child waits for the one before it', seq.ok && byId(afterSeq, payId).blockedBy.join() === cartId && byId(afterSeq, cartId).blockedBy.length === 0, JSON.stringify(seq));
  for (let i = 0; i < 30 && !a.seen.length; i++) { await sleep(50); }
  check('the phone is told the project changed, by its id only', a.seen.length > 0 && a.seen[0].id === pid && Object.keys(a.seen[0]).sort().join() === 'id,t', JSON.stringify(a.seen));
  await w.op('item.edit', { project: pid, item: payId, blockedBy: [cartId, baseId] });
  const par = await a.op('item.mode', { project: pid, item: featId, mode: 'par' });
  const afterPar = (await a.op('project.snapshot', { project: pid })).data;
  check('Birlikte: no child waits for a sibling; other waits stay', par.ok && byId(afterPar, payId).blockedBy.join() === baseId, JSON.stringify(byId(afterPar, payId).blockedBy));
  check('a mode that is not one is refused', !(await a.op('item.mode', { project: pid, item: featId, mode: 'x' })).ok);

  // What stays on the desktop.
  for (const [name, args] of [['project.create', { folder, title: 'X' }], ['project.delete', { project: pid }], ['item.delete', { project: pid, item: relId }], ['item.edit', { project: pid, item: relId, title: 'Renamed' }], ['items.create', { project: pid, items: [{ title: 'More' }] }], ['plan.saveVersion', { project: pid, item: featId, items: [] }], ['nope', {}]]) {
    const r = await a.op(name, args);
    check(`${name} is refused from a phone`, !r.ok && /not allowed from a phone/.test(r.error), JSON.stringify(r));
  }
  const still = (await a.op('project.snapshot', { project: pid })).data;
  check('...and changed nothing', byId(still, relId).title === 'Release' && still.items.length === 6);

  // A question on an item, answered from the phone.
  await w.op('item.ask', { project: pid, item: cartId, question: 'Which currency?' });
  const answered = await a.op('item.answer', { project: pid, item: cartId, answer: 'Euro' });
  const detail = (await a.op('item.get', { project: pid, item: cartId })).data;
  check('the phone answers an item\'s question', answered.ok && detail.question === null, JSON.stringify(answered));
  check('...as the phone', detail.log.some((e) => e.kind === 'answer' && e.by === 'phone Test phone'), JSON.stringify(detail.log.slice(-2)));

  // A plan: drafts under Release, accepted from the phone.
  await w.op('items.create', { project: pid, parent: relId, draft: true, items: [{ title: 'Notes' }, { title: 'Tag' }] });
  const accepted = await a.op('plan.accept', { project: pid, item: relId });
  const afterPlan = (await a.op('project.snapshot', { project: pid })).data;
  check('the phone accepts a plan', accepted.ok && accepted.data.items === 2 && afterPlan.items.filter((x) => x.parent === relId && !x.draft).length === 2, JSON.stringify(accepted));

  // Accept and reopen: reopening needs words for the agent.
  await w.op('item.setStatus', { project: pid, item: baseId, status: 'toReview' });
  check('reopening needs a comment', !(await a.op('item.reopen', { project: pid, item: baseId })).ok);
  const ok = await a.op('item.accept', { project: pid, item: baseId });
  check('the phone accepts an item', ok.ok && byId((await a.op('project.snapshot', { project: pid })).data, baseId).status === 'accepted', JSON.stringify(ok));

  // Starting: the chat opens in the window; the phone gets its key. An argument the table does
  // not list (a folder of its own) never reaches the service.
  const noAccount = await a.op('item.start', { project: pid, item: cartId });
  check('starting needs an account', !noAccount.ok && /account/.test(noAccount.error), JSON.stringify(noAccount));
  const started = await a.op('item.start', { project: pid, item: cartId, account: 'acc-work', folder: '/etc' });
  check('the phone starts an item; its chat opens in the window', started.ok && started.data.chat === `${w.id}:c9` && w.opened.length === 1 && w.opened[0].account === 'acc-work', JSON.stringify(started));
  const tree = w.opened[0] && w.opened[0].cwd;
  check('...in its own worktree, not a folder the phone named', !!tree && tree !== '/etc' && fs.existsSync(path.join(tree, 'cart.js')), JSON.stringify(tree));

  // The item's diff: what its branch changed against its base.
  if (tree) {
    fs.writeFileSync(path.join(tree, 'cart.js'), 'module.exports = [];\nmodule.exports.add = (x) => x;\n');
    require('child_process').execFileSync('git', ['commit', '-q', '-am', 'add'], { cwd: tree, stdio: 'pipe', env: { ...process.env, GIT_AUTHOR_NAME: 'T', GIT_AUTHOR_EMAIL: 't@example.invalid', GIT_COMMITTER_NAME: 'T', GIT_COMMITTER_EMAIL: 't@example.invalid' } });
  }
  const changed = await a.op('item.diff', { project: pid, item: cartId });
  const file = changed.ok && changed.data.files[0];
  check('the phone reads an item\'s diff as numbered lines', !!file && file.path === 'cart.js' && file.add === 1 && file.lines.some((l) => l.m === '+' && l.n === 2 && /add/.test(l.t)) && changed.data.base === 'main', JSON.stringify(changed).slice(0, 400));

  const logText = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  check('the hub logs the phone\'s actions, not its reads', /phone project action.*item\.accept/.test(logText) && !/phone project action.*project\.list/.test(logText));
  check('...and never the answer\'s words', !/Euro/.test(logText));

  a.ws.close();
  console.log(`\nprojects on the phone: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
