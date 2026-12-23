// Pano as drawn (docs/plans/redesign/1-pano.html), played with the stand-in agent in an isolated
// Faustian, for screenshots next to the mockup. Ajanlar and Kod use the same scene.
//
// Each chat's first line is its task, as a person would write it (the chat's topic); the lines
// after it are the stand-in agent's script (test/stub-agent.js).
//
//   HOME=/tmp/x node scene.js setup <root>   before Faustian starts: neutral accounts, project folders
//   HOME=/tmp/x node scene.js play <root>    while it runs (FAUSTIAN_TEST_AGENT=test/stub-agent.js):
//     one agent asking for a permission (npm test -- pricing), one asking a question on a work item,
//     three at work (one editing a file), one done.
//
// Never point HOME at a real profile: setup replaces its accounts.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');

const [cmd, root = '/tmp/pano-scene'] = process.argv.slice(2);
const HOME = os.homedir();
const CLI = path.join(__dirname, '..', '..', '..', 'cli', 'faustian.js');
const FOLDERS = ['shop', 'makierp', 'faustian', 'Orbitmice'];
const BRANCHES = { shop: 'fix/rounding' };
const ACCOUNTS = [['claude-is', 'claude', 'İş'], ['claude-kisisel', 'claude', 'Kişisel'], ['codex-is', 'codex', 'İş'], ['gemini-is', 'gemini', 'Google'], ['grok-api', 'grok', 'Mac mini'], ['antigravity-default', 'antigravity', 'Default']];

// Run from inside an agent's chat, the chat's own token would speak for it: the scene speaks as the user.
for (const k of Object.keys(process.env)) { if (/^FAUSTIAN_(CHAT|LINK|TOKEN)/.test(k)) { delete process.env[k]; } }
if (!['setup', 'play'].includes(cmd)) { console.error('usage: node scene.js setup|play <root>'); process.exit(2); }
if (!/^\/(tmp|private\/tmp|var\/folders)\//.test(HOME)) { console.error(`scene.js: HOME must be a throwaway folder, not ${HOME}`); process.exit(2); }

const tool = (id, kind, title, status, extra = {}) => `UPDATE: ${JSON.stringify({ sessionUpdate: 'tool_call', toolCallId: id, title, kind, status, ...extra })}`;
const prompt = (...lines) => lines.join('\n');

function setup() {
  const data = path.join(HOME, '.faustian');
  fs.mkdirSync(data, { recursive: true });
  fs.writeFileSync(path.join(data, 'accounts.json'), JSON.stringify(ACCOUNTS.map(([id, t, label], i) => {
    const dir = path.join(HOME, 'accounts', id);
    fs.mkdirSync(dir, { recursive: true });
    return { id, tool: t, label, directory: dir, group: '', isDefault: i === 0 };
  }), null, 1));
  for (const f of FOLDERS) {
    const dir = path.join(root, f);
    fs.mkdirSync(path.join(dir, 'src'), { recursive: true });
    fs.writeFileSync(path.join(dir, 'README.md'), `# ${f}\n`);
    if (!fs.existsSync(path.join(dir, '.git'))) {
      execFileSync('git', ['init', '-q', '-b', 'main'], { cwd: dir });
      execFileSync('git', ['-c', 'user.name=scene', '-c', 'user.email=scene@example.invalid', 'commit', '-q', '--allow-empty', '-m', 'start'], { cwd: dir });
      // As drawn: shop's agent works on a branch of its own; the others on main.
      if (BRANCHES[f]) { execFileSync('git', ['checkout', '-q', '-b', BRANCHES[f]], { cwd: dir }); }
    }
  }
  console.log(`scene: accounts and folders ready under ${root}`);
}

function cli(...args) {
  const out = execFileSync(process.execPath, [CLI, ...args, '--json'], { env: process.env, encoding: 'utf8', timeout: 60000 });
  try { return JSON.parse(out.trim().split('\n').pop()); } catch { return out; }
}
const start = (account, folder, text) => cli('start', '--account', account, '--folder', path.join(root, folder), '--prompt', text);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function play() {
  // Waiting for a permission.
  start('claude-is', 'shop', prompt(
    'Satır toplamlarını roundMoney\'e taşı',
    tool('r1', 'read', 'Read src/pricing/lineTotal.js', 'completed'),
    tool('g1', 'search', 'grep Math.round', 'completed'),
    'REPLY: Satır toplamlarını roundMoney\'e taşıyorum; önce fiyat testlerini çalıştırmalıyım.',
    `PERMIT: ${JSON.stringify({ title: 'npm test -- pricing', kind: 'execute', rawInput: { command: 'npm test -- pricing' } })}`,
  ));
  // At work: editing a file, running a command, reading; the turns stay open.
  start('claude-kisisel', 'makierp', prompt('Analitik deposuna veri seti seçimi', tool('r2', 'read', 'Read src/TenantDatasets.tsx', 'completed'), tool('e2', 'edit', 'Edit src/TenantDatasets.tsx', 'in_progress', { locations: [{ path: path.join(root, 'makierp', 'src', 'TenantDatasets.tsx') }] }), 'HANG'));
  start('grok-api', 'faustian', prompt('Kullanılmayan Docker konteynerlerini listele', tool('x3', 'execute', 'docker ps -a', 'in_progress', { rawInput: { command: 'docker ps -a' } }), 'HANG'));
  start('gemini-is', 'Orbitmice', prompt('Box Blau kutu tasarımları', tool('r4', 'read', 'Read kutu-parlement.jpg', 'completed'), tool('w4', 'other', 'kutu-parlement.jpg', 'in_progress'), 'HANG'));
  // Done: a turn of work, then its summary.
  start('antigravity-default', 'faustian', prompt('beta.17 yayını', tool('b5', 'execute', 'npm run build', 'completed'), tool('t5', 'execute', 'npm test', 'completed'), 'REPLY: beta.17 yayınlandı: 6 derleme, mağaza ve site.'));
  // A question on a work item: a project in makierp, an item started with Codex, then its agent asks.
  const link = require('../../../link/client').connect({ name: 'pano-scene', reconnect: false, timeout: 30000 });
  const call = (op, args) => link.call(op, args);
  let p = await call('project.create', { folder: path.join(root, 'makierp'), title: 'makierp', goal: 'Saha satışı ve dağıtım için ERP' });
  p = p.data || p;
  const made = await call('items.create', { project: p.id, parent: p.rootId, items: [{ title: 'Eşle uygulamalarında ölü işleri yakala' }] });
  const items = (made.data || made).items || (made.data || made);
  const itemId = Array.isArray(items) ? (items[0].id || items[0]) : items.id;
  const started = await call('item.start', { project: p.id, item: itemId, account: 'codex-is', folder: 'main' });
  if (started && started.ok === false) { throw new Error(`item.start: ${started.error}`); }
  // The window opens the item's chat a moment later: the only Codex chat in makierp.
  let chat = null;
  for (let i = 0; i < 30 && !chat; i++) {
    await sleep(500);
    const chats = cli('chats');
    chat = (chats.chats || []).find((c) => c.tool === 'codex' && String(c.folder).endsWith(`${path.sep}makierp`) && c.state === 'idle') || null;
  }
  if (!chat) { throw new Error('the item chat did not open'); }
  cli('send', chat.key, prompt('Eşle işlerine bak', 'REPLY: ITEM: ask: Kur Onarımı işi B&B için durdurulsun mu? Her saat satırsız 60 faturayı sıfırlıyor.'));
  link.close && link.close();
  // Two scheduled jobs, for Sıradaki işler.
  cli('job', 'new', '--name', 'Gece test raporu', '--account', 'codex-is', '--folder', path.join(root, 'makierp'), '--prompt', 'REPLY: Testler geçti.', '--cron', '0 21 * * *');
  cli('job', 'new', '--name', 'Bağımlılık güncellemeleri', '--account', 'claude-is', '--folder', path.join(root, 'shop'), '--prompt', 'REPLY: Güncel.', '--cron', '30 23 * * 1-5');
  console.log('scene: playing');
  console.log('scene: the chat tabs it opened took the window to Ajanlar; pick Pano in the top bar for its screenshot.');
}

(cmd === 'setup' ? Promise.resolve(setup()) : play()).then(() => process.exit(0), (err) => { console.error('scene:', err && err.message || err); process.exit(1); });
