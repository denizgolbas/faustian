// What `node scripts/fake-computer.js --demo` adds to the fake computer's scratch home, so the app's
// İşler, job, Hesaplar and Geçmiş screens have something real to show: account groups, three
// accounts with limits, four jobs with a week of past runs, and a week of the token log. The hub's
// own jobs service runs the jobs, with the stub agent of the tests (extension/test/stub-agent.js)
// in place of a real one: nothing reaches a model. Two runs are started at once: one asks
// permission for a command (so a job "needs you"), one works for a long while.
// Every name here is made up.
const fs = require('fs');
const path = require('path');

const H = 3600000;
const DAY = 24 * H;

/** The accounts as the window's `accounts` answer gives them (usage.js shownStatus), with groups. */
function accounts(now = Date.now()) {
  const weekEnd = now + 38 * H;
  return [
    { id: 'acc-work', tool: 'claude', toolName: 'Claude Code', label: 'Work', color: '#a78bfa', group: 'İş', signedIn: true, plan: 'Max', note: '', updatedAt: now,
      usage: [{ name: 'win5h', percent: 41, resetsAt: now + 3 * H }, { name: 'winWeek', percent: 64, resetsAt: weekEnd }] },
    { id: 'acc-home', tool: 'codex', toolName: 'Codex', label: 'Home', color: '#2dd4bf', group: 'İş', signedIn: true, plan: 'Plus', note: '', updatedAt: now - 10 * 60000,
      usage: [{ name: 'winWeek', percent: 22, resetsAt: now + 110 * H }] },
    { id: 'acc-personal', tool: 'claude', toolName: 'Claude Code', label: 'Personal', color: '#f472b6', group: 'Kişisel', signedIn: true, plan: 'Pro', note: '', updatedAt: now,
      usage: [{ name: 'winWeek', percent: 100, resetsAt: now + 16 * H }] },
  ];
}

/** The zone of the demo's schedules: this computer's own (no city in screenshots). */
const ZONE = 'local';

/** The jobs, as ~/.faustian/jobs/<id>.json (extension/jobs/schema.json). */
function jobs(folder) {
  const base = { v: 1, folder, permissions: { allow: ['read'], otherwise: 'ask', askMinutes: 600, afterAsk: 'reject' } };
  return [
    { ...base, id: 'sabah-pr-ozeti', name: 'Sabah PR özeti', account: 'acc-work', fallbackAccounts: ['acc-home'],
      prompt: 'Açık PR\'ları gez; durumunu, kimi beklediğini ve çakışmayı tek satırda yaz. 2 günden uzun bekleyenler en üstte.',
      schedule: { cron: '0 9 * * 1-5', tz: ZONE }, limits: { timeoutMinutes: 15, maxCost: 2 },
      permissions: { allow: ['read', 'execute:git log *', 'execute:gh pr list *'], deny: ['execute:git push *'], otherwise: 'ask', askMinutes: 600, afterAsk: 'reject' } },
    { ...base, id: 'gece-testleri', name: 'Gece testleri', account: 'acc-home', prompt: 'Testleri çalıştır, kırılanları kısaca özetle.',
      schedule: { cron: '0 2 * * *', tz: ZONE }, limits: { timeoutMinutes: 60 } },
    { ...base, id: 'bagimlilik-guncelle', name: 'Bağımlılık güncelle', account: 'acc-work', prompt: 'Güncellenebilen paketleri listele; küçük sürümleri güncelle ve testleri çalıştır.',
      schedule: { cron: '0 14 * * *', tz: ZONE } },
    { ...base, id: 'destek-kutusu', name: 'Destek kutusu', account: 'acc-personal', prompt: 'Destek kutusundaki yeni mesajları oku, her birine kısa bir taslak cevap yaz.',
      schedule: { cron: '30 17 * * 1-5', tz: ZONE } },
  ];
}

/** What the stub agent does for each job's prompt ($STUB_AGENT_SCENARIOS). */
const SCENARIOS = {
  'Açık PR\'ları gez': [{ PERMIT: { title: 'gh pr comment 1904 --body "…"', kind: 'execute' } }, 'REPLY: 7 açık PR var; 1 çakışma.'],
  'Testleri çalıştır': ['REPLY: Testler çalışıyor…', 'SLEEP: 1500000', 'REPLY: 212 test geçti.'],
  'Güncellenebilen paketleri': ['REPLY: 3 paket güncellendi; testler geçti.'],
  'Destek kutusundaki': ['REPLY: 4 taslak hazır.'],
};

/** A week of past runs (runs.jsonl), oldest first: done, one failed, one on the fallback account. */
function runs(now = Date.now()) {
  const lines = [];
  // On the schedules' own clock, so a run sits at its job's time wherever this computer is.
  const cron = require('../../extension/jobs/cron');
  const day0 = Math.floor(cron.wallOf(now, ZONE) / DAY) * DAY;
  let n = 1;
  const at = (daysAgo, hour, min = 0) => cron.instantOf(day0 - daysAgo * DAY + hour * H + min * 60000, ZONE);
  const add = (job, name, account, start, minutes, outcome, cost, reason = '') => {
    if (start > now) { return; }
    lines.push({ run: `demo-${n++}`, job, name, trigger: 'schedule', account, start, end: start + minutes * 60000, outcome, reason, turns: 2, tokens: Math.round(cost * 90000), cost: { amount: cost, currency: 'USD' } });
  };
  for (let d = 7; d >= 1; d--) {
    const weekday = new Date(day0 - d * DAY).getUTCDay();
    add('gece-testleri', 'Gece testleri', 'acc-home', at(d, 2), 18, d === 5 ? 'failed' : 'done', 0.22, d === 5 ? '3 test kırık' : '');
    if (weekday >= 1 && weekday <= 5) {
      add('sabah-pr-ozeti', 'Sabah PR özeti', d === 3 ? 'acc-home' : 'acc-work', at(d, 9), 6, 'done', d === 3 ? 0.32 : 0.58);
      add('destek-kutusu', 'Destek kutusu', 'acc-personal', at(d, 17, 30), 4, 'done', 0.19);
    }
    add('bagimlilik-guncelle', 'Bağımlılık güncelle', 'acc-work', at(d, 14), 9, 'done', 0.44);
  }
  return lines.sort((a, b) => a.start - b.start);
}

/** A week of the token log (~/.faustian/usage/<month>.jsonl): a few turns per account a day. */
function turns(now = Date.now()) {
  const names = { 'acc-work': ['Claude Code · Work', 'claude'], 'acc-home': ['Codex · Home', 'codex'], 'acc-personal': ['Claude Code · Personal', 'claude'] };
  // Dollars per account for each of the last seven days, today last: fixed, so screenshots agree.
  const spend = { 'acc-work': [9.1, 11.4, 3.2, 1.4, 12.8, 14.2, 7.6], 'acc-home': [2.1, 3.4, 0.9, 0.6, 3.2, 4.1, 2.4], 'acc-personal': [4.6, 5.3, 4.1, 2.9, 4.4, 5.8, 0] };
  const out = [];
  const day0 = new Date(now); day0.setHours(0, 0, 0, 0);
  for (const [account, list] of Object.entries(spend)) {
    list.forEach((dollars, i) => {
      if (!dollars) { return; }
      const daysAgo = 6 - i;
      const at = Math.min(now - 60000, day0.getTime() - daysAgo * DAY + (10 + (i % 4)) * H);
      for (let k = 0; k < 3; k++) {
        out.push({ at: new Date(at + k * 600000).toISOString(), account, accountName: names[account][0], tool: names[account][1], chat: `demo-${account}-${i}-${k % 2}`, tokens: { total: Math.round(dollars * 30000) }, cost: { amount: Math.round((dollars / 3) * 100) / 100, currency: 'USD' } });
      }
    });
  }
  return out.sort((a, b) => a.at.localeCompare(b.at));
}

/**
 * Writes the demo into the scratch home before the hub starts; gives the environment the hub
 * needs to run the jobs with the stub agent.
 */
function prepare(home) {
  const data = path.join(home, '.faustian');
  const folder = path.join(home, 'shop');
  fs.mkdirSync(folder, { recursive: true });
  fs.mkdirSync(path.join(data, 'jobs'), { recursive: true });
  fs.mkdirSync(path.join(data, 'usage'), { recursive: true });
  fs.writeFileSync(path.join(data, 'accounts.json'), JSON.stringify(accounts().map(({ id, tool, label, color, group }) => ({ id, tool, label, color, group, directory: path.join(data, 'accounts', id) }))));
  fs.writeFileSync(path.join(data, 'jobs', 'settings.json'), JSON.stringify({ enabled: true, keepAwake: false, maxConcurrent: 3, perAccount: 1, minQuotaLeft: 0, agentsMayRun: false, dailyTokens: 20000000, lang: 'tr' }));
  for (const job of jobs(folder)) { fs.writeFileSync(path.join(data, 'jobs', `${job.id}.json`), JSON.stringify(job, null, 2)); }
  fs.writeFileSync(path.join(data, 'jobs', 'runs.jsonl'), runs().map((l) => JSON.stringify(l)).join('\n') + '\n');
  for (const t of turns()) {
    const d = new Date(t.at);
    fs.appendFileSync(path.join(data, 'usage', `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}.jsonl`), JSON.stringify(t) + '\n');
  }
  fs.writeFileSync(path.join(home, 'scenarios.json'), JSON.stringify(SCENARIOS));
  return envOf(home);
}

/** The hub's environment for the demo in a home `prepare` has already filled (the stub agent and its scenarios). */
function envOf(home) {
  return { FAUSTIAN_TEST_AGENT: path.join(__dirname, '..', '..', 'extension', 'test', 'stub-agent.js'), STUB_AGENT_SCENARIOS: path.join(home, 'scenarios.json') };
}

/** The runs started when the fake window joins: one that asks, one that works for a while. */
const START = ['sabah-pr-ozeti', 'gece-testleri'];

module.exports = { prepare, envOf, accounts, jobs, runs, turns, START };
