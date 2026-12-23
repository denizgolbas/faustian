// İşler as drawn (docs/plans/redesign/7-isler.html), in an isolated Faustian with the stand-in agent,
// for screenshots next to the mockup: several jobs, two weeks of their runs, one run waiting for a
// permission and one that fails.
//
// The jobs' prompts are what a person writes; what the stand-in agent does with them is in
// scenarios.json beside this file (test/stub-agent.js reads it through STUB_AGENT_SCENARIOS).
//
//   HOME=/tmp/x node scene.js setup <root>   before Faustian starts: neutral accounts, project folders
//                                            (git, on main), the jobs and their past runs
//   start Faustian with HOME=/tmp/x FAUSTIAN_TEST_AGENT=<extension>/test/stub-agent.js
//                       STUB_AGENT_SCENARIOS=<this folder>/scenarios.json
//   HOME=/tmp/x node scene.js play <root>    while it runs: "Sabah PR özeti" runs and waits for a
//                                            permission (gh pr comment); "Haftalık sürüm notu" runs and
//                                            fails (its model is not offered by the agent)
//
// Never point HOME at a real profile: setup replaces its accounts and jobs.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');

const [cmd, root = '/tmp/isler-scene'] = process.argv.slice(2);
const HOME = os.homedir();
const CLI = path.join(__dirname, '..', '..', '..', 'cli', 'faustian.js');
const ACCOUNTS = [['claude-is', 'claude', 'İş'], ['claude-kisisel', 'claude', 'Kişisel'], ['codex-is', 'codex', 'İş'], ['gemini', 'gemini', 'Default']];
const FOLDERS = ['makierp', 'faustian', 'destek'];

for (const k of Object.keys(process.env)) { if (/^FAUSTIAN_(CHAT|LINK|TOKEN)/.test(k)) { delete process.env[k]; } }
if (!['setup', 'play'].includes(cmd)) { console.error('usage: node scene.js setup|play <root>'); process.exit(2); }
if (!/^\/(tmp|private\/tmp|var\/folders)\//.test(HOME)) { console.error(`scene.js: HOME must be a throwaway folder, not ${HOME}`); process.exit(2); }

const DATA = path.join(HOME, '.faustian');
const JOBS = path.join(DATA, 'jobs');
const at = (folder) => path.join(root, folder);

function jobs() {
  return [
    { id: 'sabah-pr-ozeti', name: 'Sabah PR özeti', account: 'claude-is', fallbackAccounts: ['codex-is'], folder: at('makierp'), model: 'Opus',
      prompt: "Açık PR'ları gez. Her biri için durumunu, kimi beklediğini ve çakışma olup olmadığını tek satırda yaz. 2 günden uzun bekleyenleri en üste koy.",
      schedule: { cron: '0 9 * * 1-5' }, permissions: { allow: ['read', 'execute:git log *', 'execute:git status *', 'execute:gh pr list *', 'execute:gh pr view *', 'fetch'], otherwise: 'ask' },
      limits: { timeoutMinutes: 15, maxTurns: 40, maxCost: 2, runsPerDay: 2, minQuotaLeft: 15 } },
    { id: 'gece-testleri', name: 'Gece testleri', account: 'codex-is', folder: at('makierp'), prompt: 'Her gece bağımlılıkları güncelle ve testleri çalıştır.', schedule: { cron: '0 2 * * *' }, permissions: { allow: ['read', 'execute:npm test *', 'execute:npm update *'], otherwise: 'reject' } },
    { id: 'bagimlilik-guncelle', name: 'Bağımlılık güncelle', account: 'claude-is', folder: at('faustian'), prompt: 'Güncel olmayan paketleri bul, değişiklik notlarını özetle.', schedule: { cron: '0 14 * * 1,3' }, permissions: { allow: ['read'], otherwise: 'ask' } },
    { id: 'destek-kutusu', name: 'Destek kutusunu ayıkla', account: 'gemini', folder: at('destek'), prompt: 'Yeni destek iletilerini konuya göre ayır.', schedule: { cron: '30 9,17 * * 1-5' }, permissions: { allow: ['read', 'edit:inside'], otherwise: 'ask' } },
    { id: 'haftalik-surum-notu', name: 'Haftalık sürüm notu', account: 'claude-kisisel', folder: at('faustian'), model: 'Opus 5.5', prompt: "Bu haftanın commit'lerinden sürüm notu yaz.", schedule: { cron: '0 9 * * 5' }, permissions: { allow: ['read', 'execute:git log *'], otherwise: 'ask' } },
    { id: 'surum-cikar', name: 'Sürüm çıkar', account: 'claude-is', folder: at('faustian'), prompt: 'Sürümü hazırla.', permissions: { allow: ['read'], otherwise: 'ask' } },
    { id: 'rakip-fiyat', name: 'Rakip fiyat taraması', account: 'codex-is', folder: at('makierp'), prompt: 'Rakiplerin fiyatlarını topla, değişenleri yaz.', schedule: { cron: '0 8 * * 1' }, permissions: { allow: ['read', 'fetch'], otherwise: 'ask' } },
  ];
}

/** Two weeks of past runs: their lines in runs.jsonl and their records. */
function history() {
  const lines = [];
  let n = 0;
  const day = (offset, h, m) => { const d = new Date(); d.setHours(h, m, 0, 0); d.setDate(d.getDate() + offset); return d.getTime(); };
  const add = (job, account, off, h, m, outcome, mins, tokens, cost, extra = {}) => {
    const occ = day(off, h, m);
    const start = extra.start || occ + 4000;
    const d = new Date(start);
    const p = (x) => String(x).padStart(2, '0');
    const run = `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}-${(0xa00000 + n++).toString(16)}`;
    const skipped = outcome === 'skipped';
    const line = { run, job, name: jobs().find((j) => j.id === job).name, trigger: 'schedule', account, by: 'schedule', queued: occ, start: skipped ? null : start, end: skipped ? occ : start + mins * 60000, outcome, reason: extra.reason || '', turns: skipped ? 0 : 3, tokens, cost: cost ? { amount: cost, currency: 'USD' } : null, occurrence: occ, attended: false };
    lines.push(line);
    if (!skipped) {
      fs.mkdirSync(path.join(JOBS, 'runs', job), { recursive: true });
      fs.writeFileSync(path.join(JOBS, 'runs', job, `${run}.json`), JSON.stringify({ v: 1, ...line, folder: jobs().find((j) => j.id === job).folder, fallback: !!extra.fallback, reply: extra.reply || '', decisions: extra.decisions || [], definition: {} }));
    }
  };
  for (let off = -9; off < 0; off++) {
    const dow = new Date(day(off, 9, 0)).getDay();
    if (dow >= 1 && dow <= 5) {
      if (off === -6) { add('sabah-pr-ozeti', 'claude-is', off, 9, 0, 'done', 6, 49000, 0.52, { start: day(off, 9, 47), reply: '9 açık PR · 1 çakışma' }); }
      else if (off === -5) { add('sabah-pr-ozeti', 'codex-is', off, 9, 0, 'done', 5, 44000, 0.32, { fallback: true, reply: 'Claude İş limitteydi' }); }
      else if (off === -2) { add('sabah-pr-ozeti', 'claude-is', off, 9, 0, 'failed', 0.2, 0, 0, { reason: 'the agent exited (1): Not logged in · Please run /login' }); }
      else {
        add('sabah-pr-ozeti', 'claude-is', off, 9, 0, 'done', 7, 52000 + off * 1000, 0.58, {
          reply: off === -1 ? "7 açık PR · 2'si 3 gündür bekliyor · 1 çakışma" : '9 açık PR · hafta sonu gelen 3 inceleme',
          decisions: off === -1 ? [{ item: 'p1', what: 'execute: git push origin pr-1904', verdict: 'unlisted', answer: 'reject_once', by: 'editor', at: day(off, 9, 3) }] : [],
        });
      }
      add('destek-kutusu', 'gemini', off, 9, 30, off === -1 ? 'skipped' : 'done', 3, 21000, 0.12, off === -1 ? { reason: 'missed' } : { reply: '14 ileti ayrıldı' });
      add('destek-kutusu', 'gemini', off, 17, 30, 'done', 3, 18000, 0.1, { reply: '9 ileti ayrıldı' });
    }
    add('gece-testleri', 'codex-is', off, 2, 0, off === -1 ? 'failed' : 'done', 12, 81000, 0.9, off === -1 ? { reason: 'timeout: 30 min' } : { reply: '412 test geçti' });
    if (dow === 1 || dow === 3) { add('bagimlilik-guncelle', 'claude-is', off, 14, 0, 'done', 4, 30000, 0.3, { reply: '3 paket güncel değil' }); }
  }
  add('gece-testleri', 'codex-is', 0, 2, 0, 'done', 11, 79000, 0.88, { reply: '412 test geçti' });
  lines.sort((a, b) => (a.start || a.end) - (b.start || b.end));
  fs.writeFileSync(path.join(JOBS, 'runs.jsonl'), lines.map((l) => JSON.stringify(l)).join('\n') + '\n');
  return lines.length;
}

function setup() {
  fs.mkdirSync(DATA, { recursive: true });
  fs.writeFileSync(path.join(DATA, 'accounts.json'), JSON.stringify(ACCOUNTS.map(([id, t, label], i) => {
    const dir = path.join(HOME, 'accounts', id);
    fs.mkdirSync(dir, { recursive: true });
    return { id, tool: t, label, directory: dir, group: '', isDefault: i === 0 };
  }), null, 1));
  for (const f of FOLDERS) {
    const dir = at(f);
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, 'README.md'), `# ${f}\n`);
    if (!fs.existsSync(path.join(dir, '.git'))) {
      execFileSync('git', ['init', '-q', '-b', 'main'], { cwd: dir });
      execFileSync('git', ['-c', 'user.name=scene', '-c', 'user.email=scene@example.invalid', 'commit', '-q', '--allow-empty', '-m', 'start'], { cwd: dir });
    }
  }
  fs.rmSync(JOBS, { recursive: true, force: true });
  fs.mkdirSync(path.join(JOBS, 'runs'), { recursive: true });
  const created = Date.now() - 30 * 86400000;
  for (const j of jobs()) { fs.writeFileSync(path.join(JOBS, `${j.id}.json`), JSON.stringify({ v: 1, enabled: true, created, ...j }, null, 2)); }
  fs.writeFileSync(path.join(JOBS, 'state.json'), JSON.stringify({ jobs: { 'rakip-fiyat': { paused: true, since: created } }, confirmed: {}, pausedAll: false }, null, 2));
  console.log(`scene: ${jobs().length} jobs and ${history()} past runs under ${HOME}, folders under ${root}`);
}

function cli(...args) {
  let out;
  // A run that is skipped exits non-zero; its answer is still the JSON it printed.
  try { out = execFileSync(process.execPath, [CLI, ...args, '--json'], { env: process.env, encoding: 'utf8', timeout: 60000 }); } catch (err) { out = String(err.stdout || err.message); }
  try { return JSON.parse(out.trim().split('\n').pop()); } catch { return out; }
}

function play() {
  if (!process.env.STUB_AGENT_SCENARIOS) { console.log('scene: note: Faustian must run with STUB_AGENT_SCENARIOS for the jobs to do anything'); }
  // The scene's accounts have no sign-in, so the window reads them as signed out and a job would be
  // skipped; just before the runs they are written as signed in, with no usage known.
  const quota = path.join(JOBS, 'quota.json');
  let readings = {};
  try { readings = JSON.parse(fs.readFileSync(quota, 'utf8')); } catch { /* none yet */ }
  for (const [id] of ACCOUNTS) { readings[id] = { at: Date.now(), auth: 'ok', windows: [] }; }
  fs.writeFileSync(quota, JSON.stringify(readings));
  console.log('scene: Sabah PR özeti', JSON.stringify(cli('job', 'run', 'sabah-pr-ozeti')));
  console.log('scene: Haftalık sürüm notu', JSON.stringify(cli('job', 'run', 'haftalik-surum-notu')));
  console.log('scene: playing; pick İşler in the top bar.');
}

try { if (cmd === 'setup') { setup(); } else { play(); } process.exit(0); } catch (err) { console.error('scene:', err && err.message || err); process.exit(1); }
