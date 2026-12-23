// Work items through the hub: a real hub in a scratch home, two fake windows calling operations and
// receiving the project as it changes, and a Link client. Run: node test/workitems-hub.test.js
// (WORKITEMS_TMP picks the scratch folder; HUB_NODE the hub's Node).
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn, execFileSync } = require('child_process');

const HOME = fs.mkdtempSync(path.join(process.env.WORKITEMS_TMP || os.tmpdir(), 'h-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const link = require('../link/client');
const SOCK = require('../platform').hubSocket(HOME);

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : extra)); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const gitEnv = { ...process.env, GIT_AUTHOR_NAME: 'T', GIT_AUTHOR_EMAIL: 't@example.com', GIT_COMMITTER_NAME: 'T', GIT_COMMITTER_EMAIL: 't@example.com' };
const git = (cwd, ...args) => execFileSync('git', args, { cwd, encoding: 'utf8', env: gitEnv }).trim();

/** A window on the hub's socket: calls operations, keeps the projects it is sent, answers requests. */
function fakeWindow(label) {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, label, projects: new Map(), pending: new Map(), requests: [], next: 1, updates: 0 };
    w.call = (op, args, as) => new Promise((done) => { const id = w.next++; w.pending.set(id, done); s.write(JSON.stringify({ t: 'op', id, op, args, ...(as ? { as } : {}) }) + '\n'); });
    w.chats = (list) => s.write(JSON.stringify({ t: 'chats', list }) + '\n');
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'opResult') { const done = w.pending.get(m.id); w.pending.delete(m.id); if (done) { done(m); } }
        if (m.t === 'project') { w.projects.set(m.project.id, m.project); w.updates++; }
        if (m.t === 'request') {
          w.requests.push(m);
          let reply = { ok: false, error: 'no' };
          if (m.kind === 'itemChat') { reply = { ok: true, data: { chat: 'c9' } }; }
          if (m.kind === 'itemDeliver') { reply = { ok: true }; }
          if (m.kind === 'moreItems') { reply = { ok: true, data: { allowed: !!w.allowMore } }; }
          s.write(JSON.stringify({ t: 'reply', id: m.id, ...reply }) + '\n');
        }
      }
    });
    s.on('connect', () => s.write(JSON.stringify({ t: 'hello', role: 'window', label }) + '\n'));
  });
}

async function waitFor(fn, ms = 1500) {
  const end = Date.now() + ms;
  while (Date.now() < end) { if (fn()) { return true; } await sleep(25); }
  return !!fn();
}

async function main() {
  const repo = path.join(HOME, 'shop');
  fs.mkdirSync(repo);
  git(repo, 'init', '-q', '-b', 'main');
  fs.writeFileSync(path.join(repo, 'README.md'), 'x\n');
  git(repo, 'add', '.');
  git(repo, 'commit', '-q', '-m', 'first');

  const hubPath = path.join(__dirname, '..', 'remote', 'hub.js');
  const hub = spawn(process.env.HUB_NODE || process.execPath, [hubPath], { env: { ...gitEnv, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '1500' }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } if (!process.env.KEEP_TMP) { try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing as it stopped */ } } });
  for (let i = 0; i < 50 && !require('../platform').hubUp(SOCK); i++) { await sleep(100); }
  check('hub socket is up', require('../platform').hubUp(SOCK));

  const w1 = await fakeWindow('One');
  const w2 = await fakeWindow('Two');
  const made = await w1.call('project.create', { folder: repo, title: 'Shop', goal: 'Sell shoes.' });
  check('a window creates a project through the hub', made.ok && made.data.id && fs.existsSync(path.join(repo, '.faustian', 'project', 'project.json')), made.error);
  const pid = made.data.id;
  check('the other window is sent the new project', await waitFor(() => w2.projects.has(pid)));

  const c = await w1.call('items.create', { project: pid, items: [{ title: 'Web', children: [{ title: 'Login' }, { title: 'Cart' }, { title: 'Search' }, { title: 'Profile' }, { title: 'Footer' }] }] });
  const web = c.data.items[0];
  const kid = (t) => web.children.find((x) => x.title === t).id;
  const t0 = Date.now();
  await w1.call('item.setStatus', { project: pid, item: kid('Login'), status: 'accepted' });
  check('a change in one window reaches the other within a second', await waitFor(() => { const p = w2.projects.get(pid); const it = p && p.items.find((x) => x.id === kid('Login')); return it && it.status === 'accepted'; }, 1000), `${Date.now() - t0} ms`);
  for (const t of ['Cart', 'Search']) { await w2.call('item.setStatus', { project: pid, item: kid(t), status: 'accepted' }); }
  await waitFor(() => w1.projects.get(pid).items.find((x) => x.id === web.id).progress.done === 3);
  const webNow = () => w1.projects.get(pid).items.find((x) => x.id === web.id);
  check('progress arrives with the tree: 3/5', webNow().progress.done === 3 && webNow().progress.total === 5);

  // Two windows edit the same title from the same revision: the second is refused and shown the current text.
  const rev = w1.projects.get(pid).items.find((x) => x.id === kid('Cart')).rev;
  const [e1, e2] = [await w1.call('item.edit', { project: pid, item: kid('Cart'), title: 'Basket', expectRev: rev }), await w2.call('item.edit', { project: pid, item: kid('Cart'), title: 'Bag', expectRev: rev })];
  check('a stale title edit is refused with the current item', e1.ok && !e2.ok && e2.current && e2.current.title === 'Basket', JSON.stringify(e2).slice(0, 200));

  // A hand edit in the home folder reaches both windows without a reload.
  const file = path.join(repo, '.faustian', 'project', 'items', `${kid('Footer')}.md`);
  fs.writeFileSync(file, fs.readFileSync(file, 'utf8').replace('title: Footer', 'title: Page footer'));
  check('a hand edit reaches the windows', await waitFor(() => (w2.projects.get(pid).items.find((x) => x.id === kid('Footer')) || {}).title === 'Page footer', 4000));

  // Start through the hub: the worktree is made there; the window binds its chat.
  const st = await w1.call('item.start', { project: pid, item: kid('Profile'), account: 'claude-a' });
  check('item.start makes the worktree and gives the context', st.ok && fs.existsSync(st.data.cwd) && st.data.prompt.includes('Profile'), st.error);
  const bound = await w1.call('item.bind', { project: pid, item: kid('Profile'), sessionId: 'S1', account: 'claude-a', nickname: 'Deli Recep', role: 'worker' });
  check('the window binds the chat to the item', bound.ok);

  // The chat waits for permission: the item needs you, in every window.
  w1.chats([{ id: 'c1', sessionId: 'S1', nickname: 'Deli Recep', state: 'permission', tool: 'claude', accountLabel: 'A', cwd: st.data.cwd, title: '', options: [] }]);
  check('a chat waiting for permission makes its item need you', await waitFor(() => (w2.projects.get(pid).items.find((x) => x.id === kid('Profile')) || {}).needsYou === true));

  // The text protocol: the window reports a reply's ITEM: lines as that chat; the hub checks them as the agent.
  const asAgent = await w1.call('item.setStatus', { project: pid, item: kid('Profile'), status: 'accepted' }, 'S1');
  check('as the agent: accepting is refused', !asAgent.ok && /never accept/.test(asAgent.error));
  const done = await w1.call('item.setStatus', { status: 'done', summary: 'Profile page.' }, 'S1');
  check('as the agent: done on its own item, found from its chat', done.ok && done.data.status === 'toReview', done.error);

  // Link clients, by role (remote/agents.js). A command run where no chat is any more reads only.
  const stale = link.connect({ name: 'test', chat: 'gone', reconnect: false });
  const list = await stale.call('project.list');
  check('Link: project.list', list.length === 1 && list[0].title === 'Shop' && list[0].progress === '0/1 ▱▱▱▱▱', JSON.stringify(list));
  const ov = await stale.call('project.overview', { project: pid });
  check('Link: project.overview gives numbers, statuses and progress', ov.tree.children[0].number === '1' && ov.tree.children[0].progress === '3/5 ▰▰▰▱▱' && ov.tree.children[0].children.length === 5, JSON.stringify(ov).slice(0, 300));
  const get = await stale.call('item.get', { project: pid, item: '1.4' });
  check('Link: item.get by outline number', get.title === 'Profile' && get.result === 'Profile page.');
  const refused = await stale.call('item.setStatus', { project: pid, item: kid('Footer'), status: 'accepted' }).catch((e) => e);
  check('Link: changing needs the items grant', refused instanceof Error && /items grant/.test(refused.message));
  const editRefused = await stale.call('item.edit', { project: pid, item: kid('Footer'), title: 'x' }).catch((e) => e);
  check('Link: user operations need the projects grant', editRefused instanceof Error && /projects grant/.test(editRefused.message));
  stale.close();
  // An agent: a command run in chat c1, which works on Profile. Its own item only, and never accept.
  const agent = link.connect({ name: 'test', chat: `${w1.id}:c1`, reconnect: false });
  const who = await agent.call('whoami');
  check('Link: an agent has the items grant, not projects', who.grants.includes('items') && !who.grants.includes('projects'), JSON.stringify(who.grants));
  const ownFlags = await agent.call('item.flags', { add: ['risky'] }).catch((e) => e);
  check('Link: an agent flags its own item', !(ownFlags instanceof Error) && ownFlags.flags.includes('risky'), String(ownFlags.message || ''));
  const otherFlags = await agent.call('item.flags', { project: pid, item: kid('Footer'), add: ['risky'] }).catch((e) => e);
  check('Link: an agent cannot flag an item that is not its own', otherFlags instanceof Error && /not allowed/.test(otherFlags.message));
  const agentAccept = await agent.call('item.setStatus', { project: pid, item: kid('Footer'), status: 'accepted' }).catch((e) => e);
  check('Link: an agent never accepts', agentAccept instanceof Error && /never accept/.test(agentAccept.message));
  const agentStart = await agent.call('item.start', { project: pid, item: kid('Footer') }).catch((e) => e);
  check('Link: an agent does not start items through Link', agentStart instanceof Error && /agents cannot do this/.test(agentStart.message));
  const badArgs = await agent.call('items.create', { project: pid, items: 'nope' }).catch((e) => e);
  check('Link: argument types are checked (lists)', badArgs instanceof Error && /must be a list/.test(badArgs.message));
  // More items than usual in one call: the user is asked in the window of the agent's chat.
  const lots = () => agent.call('items.create', { items: Array.from({ length: 51 }, (_, i) => ({ title: `Part ${i}` })) }).catch((e) => e);
  const lotsDenied = await lots();
  const askedMore = w1.requests.filter((r) => r.kind === 'moreItems');
  check('51 items in one call: the chat\'s window is asked, and Deny refuses', lotsDenied instanceof Error && /did not allow/.test(lotsDenied.message) && askedMore.length === 1 && askedMore[0].chat === 'c1' && askedMore[0].what === 'call' && askedMore[0].count === 51 && !w2.requests.some((r) => r.kind === 'moreItems'), [String(lotsDenied.message || ''), askedMore]);
  w1.allowMore = true;
  const lotsAllowed = await lots();
  check('...and Allow creates them', !(lotsAllowed instanceof Error) && lotsAllowed.items.length === 51, String(lotsAllowed.message || ''));
  agent.close();
  // The user's terminal (no token, no chat) acts as the user.
  const terminal = link.connect({ name: 'test', reconnect: false });
  const flagged = await terminal.call('item.flags', { project: pid, item: kid('Footer'), add: ['later'] }).catch((e) => e);
  check('Link: the terminal acts as the user', !(flagged instanceof Error) && flagged.flags.includes('later'), String(flagged.message || ''));
  terminal.close();

  // Commit Project Changes, from a window.
  const cm = await w1.call('project.commit', { project: pid });
  check('commit from a window: only the project files', cm.ok && cm.data.committed && git(repo, 'show', '--stat', '--format=', 'HEAD').split('\n').every((l) => !l.trim() || l.includes('.faustian/project/') || /changed/.test(l)), cm.error);

  w1.s.destroy();
  w2.s.destroy();
  for (let i = 0; i < 40 && hub.exitCode === null; i++) { await sleep(100); }
  check('the hub still ends once nothing is connected', hub.exitCode === 0);
  console.log(`\nwork items through the hub: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
