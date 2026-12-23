// The first start in the shell (shell/welcome.js): what it finds, and that its buttons do only what
// they say, with accounts and folders named by the ids it gave. Run: node test/shell-welcome.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { WelcomePage, findRepos, SEEN_KEY } = require('../shell/welcome');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };

const home = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'fs-welcome-')));
for (const r of ['shop', 'site', 'notes']) { fs.mkdirSync(path.join(home, 'Projects', r, '.git'), { recursive: true }); }
fs.mkdirSync(path.join(home, 'Projects', 'plain'), { recursive: true });

const TOOLS = { claude: { name: 'Claude Code' }, codex: { name: 'Codex' }, gemini: { name: 'Gemini CLI' }, antigravity: { name: 'Antigravity', binary: 'agy' }, grok: { name: 'Grok' } };
const store = new Map();
const did = [];
const deps = {
  state: { get: (k) => store.get(k), update: async (k, v) => { store.set(k, v); } },
  tools: TOOLS,
  which: (bin) => (['claude', 'codex', 'agy', 'tailscale'].includes(bin) ? `/usr/bin/${bin}` : null),
  binaryOf: (t) => TOOLS[t].binary || t,
  accounts: () => [{ id: 'c1', tool: 'claude', label: 'İş', color: '#a78bfa' }, { id: 'c2', tool: 'claude', label: 'Kişisel', color: '#f472b6' }, { id: 'x1', tool: 'codex', label: 'İş', color: '#2dd4bf' }, { id: 'a1', tool: 'antigravity', label: 'Default' }],
  status: (id) => ({ c1: { auth: 'ok', plan: 'Max' }, c2: { auth: 'ok', plan: 'Max' }, x1: { auth: 'ok', plan: 'Pro' }, a1: { auth: 'missing' } }[id]),
  machines: () => [{ name: 'mac-mini', online: true }],
  folders: () => [],
  start: (account, cwd, prompt) => { did.push(['start', account, cwd, prompt]); return true; },
  signIn: (id) => did.push(['signIn', id]), addAccount: () => did.push(['add']), pair: () => did.push(['pair']),
  openExternal: (url) => did.push(['open', url]), close: () => did.push(['close']), refresh: () => {}, log: () => {}, home,
};

(async () => {
  const repos = findRepos(home);
  check('git repositories under ~/Projects, not plain folders', repos.root === '~/Projects' && repos.repos.length === 3, repos);
  const page = new WelcomePage(deps);
  check('not seen at first', !page.seen());
  const d = page.data();
  const row = (name) => d.found.find((r) => r.name === name);
  check('Claude: two accounts, both signed in', row('Claude Code').ok && /2 hesap, ikisinde de oturum açık/.test(row('Claude Code').sub), row('Claude Code'));
  check('Codex: one account and its plan', row('Codex').sub === '1 hesap · Pro');
  check('Antigravity: installed, not signed in, a button to sign in', row('Antigravity').action && row('Antigravity').action.op === 'signIn' && row('Antigravity').action.account === 'a1');
  check('Gemini: not installed, a button to get it', row('Gemini CLI').action && row('Gemini CLI').action.op === 'get');
  check('Grok, neither installed nor known, is left out', !row('Grok'));
  check('Tailscale and the other Faustian it sees', /kurulu/.test(row('Tailscale').sub) && /mac-mini/.test(row('Tailscale').sub));
  check('the projects found', row('Projeler').sub === '~/Projects altında 3 git deposu');
  check('folders are offered by id, newest repositories', d.folders.length === 3 && d.folders.every((f) => /^f\d$/.test(f.id)));

  await page.onMessage({ op: 'signIn', account: 'nope' });
  await page.onMessage({ op: 'signIn', account: 'a1' });
  await page.onMessage({ op: 'get', tool: 'grok' });
  await page.onMessage({ op: 'get', tool: 'gemini' });
  check('sign in only a known account; get only a known tool', JSON.stringify(did) === JSON.stringify([['signIn', 'a1'], ['open', 'https://github.com/google-gemini/gemini-cli']]), did);
  did.length = 0;
  await page.onMessage({ op: 'step', step: 9 });
  await page.onMessage({ op: 'step', step: 3 });
  check('steps are 1 to 3', page.data().step === 3);
  await page.onMessage({ op: 'start', account: 'evil', folder: 'f0', text: 'x' });
  await page.onMessage({ op: 'start', account: 'c1', folder: 'f0', text: '   ' });
  await page.onMessage({ op: 'start', account: 'c1', folder: '../../', text: 'Bu klasörü bana anlat', pair: 'yes' });
  const starts = did.filter((x) => x[0] === 'start');
  check('an unknown account or an empty task starts nothing; an unknown folder is the home folder', starts.length === 1 && starts[0][2] === os.homedir() && starts[0][3] === 'Bu klasörü bana anlat', did);
  check('a path never comes from the page, and pairing only on true', !did.some((x) => x[0] === 'pair'));
  check('once started, the first start is done and the page goes', store.get(SEEN_KEY) === true && page.seen());
  did.length = 0;
  store.clear();
  await page.onMessage({ op: 'start', account: 'x1', folder: d.folders[0].id, text: 'Testleri çalıştır', pair: true });
  check('the folder by its id, and the phone pairing asked for', did[0][2] === path.join(home, 'Projects', d.folders[0].name) && did.some((x) => x[0] === 'pair'), did);
  store.clear();
  await page.onMessage({ op: 'skip' });
  check('skipping also counts as seen', store.get(SEEN_KEY) === true);

  // ---- step 2, Gruplar: a proposal from the e-mail's domain, kept on this computer
  {
    const accs = [{ id: 'w1', tool: 'claude', label: 'İş' }, { id: 'w2', tool: 'codex', label: 'İş' }, { id: 'p1', tool: 'claude', label: 'Altay' }, { id: 'g1', tool: 'grok', label: 'Ekip', group: 'Müşteri' }, { id: 'n1', tool: 'gemini', label: 'Google' }];
    const mails = { w1: 'someone@example.com', w2: 'other@example.com', p1: 'person@gmail.com' };
    const put = [];
    const gstore = new Map();
    const gp = new WelcomePage({ ...deps, state: { get: (k) => gstore.get(k), update: async (k, v) => { gstore.set(k, v); } }, accounts: () => accs, status: (id) => ({ auth: 'ok', email: mails[id] || null }), putInGroup: (id, g) => put.push([id, g]), ask: async () => 'Yan proje' });
    const g = gp.data().groups;
    check('İş and Kişisel are proposed from the domains; a group in use stays', g.planOf.w1 === 'İş' && g.planOf.w2 === 'İş' && g.planOf.p1 === 'Kişisel' && g.planOf.g1 === 'Müşteri' && g.planOf.n1 === '', g.planOf);
    check('İş comes first, then Kişisel', g.names[0] === 'İş' && g.names[1] === 'Kişisel', g.names);
    check('the reason gives counts only', /2 hesabın e-postası şirket alan adında/.test(g.why) && !/example|gmail|@/.test(JSON.stringify(gp.data())), g.why);
    await gp.onMessage({ op: 'group', account: 'w2', group: 'Kişisel' });
    await gp.onMessage({ op: 'group', account: 'w1', group: 'Uydurma' });
    check('a drag moves an account to a group shown, nothing else', gp.data().groups.planOf.w2 === 'Kişisel' && gp.data().groups.planOf.w1 === 'İş');
    await gp.onMessage({ op: 'newGroup', account: 'n1' });
    check('a new group is named in the editor', gp.data().groups.planOf.n1 === 'Yan proje' && gp.data().groups.names.includes('Yan proje'));
    await gp.onMessage({ op: 'switchOnFull', on: false });
    check('the switch is the one of Hesaplar', require('../shell/groups').read({ get: (k) => gstore.get(k) }).switchOnFull === false && gp.data().groups.switchOnFull === false);
    await gp.onMessage({ op: 'step', step: 2 });
    check('nothing is written before Devam', put.length === 0);
    await gp.onMessage({ op: 'step', step: 3, apply: true });
    check('Devam puts the accounts in their groups', JSON.stringify(put) === JSON.stringify([['w1', 'İş'], ['w2', 'Kişisel'], ['p1', 'Kişisel'], ['n1', 'Yan proje']]), put);
    put.length = 0;
    await gp.onMessage({ op: 'oneGroup', on: true });
    await gp.onMessage({ op: 'step', step: 2 });
    await gp.onMessage({ op: 'step', step: 3, apply: true });
    check('with one group nothing is written', put.length === 0 && gp.data().groups.oneGroup === true);
  }

  fs.rmSync(home, { recursive: true, force: true });
  console.log(`\nshell-welcome: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error(err); process.exit(1); });
