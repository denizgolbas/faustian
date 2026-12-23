// İşler in the shell (shell/areas/isler.js): how the hub's jobs and runs become the page's data, which
// messages from the page are let through, and that the actions go to the jobs commands.
// Run: node test/shell-isler.test.js
const fs = require('fs');
const path = require('path');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
const REPO = path.join(ROOT, '..');

const isler = require('../shell/areas/isler');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// A Wednesday, 12:00 local time: the week is Monday 21 to Sunday 27 December.
const NOW = new Date(2026, 11, 23, 12, 0, 0).getTime();
const at = (day, h, m = 0) => new Date(2026, 11, day, h, m, 0).getTime();
const ACCOUNTS = [
  { id: 'claude-is', tool: 'claude', label: 'İş' },
  { id: 'codex-is', tool: 'codex', label: 'İş' },
  { id: 'gemini', tool: 'gemini', label: 'Default' },
];
const toolName = (t) => ({ claude: 'Claude', codex: 'Codex', gemini: 'Gemini' }[t] || t);

const summary = (id, over = {}) => ({ id, name: id, problems: [], enabled: true, paused: false, account: 'claude-is', folder: `/w/${id}`, schedule: '', next: null, whenClosed: true, autoApprove: false, autoConfirmed: true, last: null, running: [], queued: [], needsYou: false, ...over });
const OVERVIEW = {
  jobs: [
    summary('sabah', { name: 'Sabah PR özeti', folder: '/w/makierp', needsYou: true, running: [{ run: 'r-you', needsYou: true, chat: 'w1:c1' }], next: at(24, 9) }),
    summary('gece', { name: 'Gece testleri', account: 'codex-is', next: at(24, 2) }),
    summary('bugun', { name: 'Bağımlılık', next: at(23, 14) }),
    summary('cuma', { name: 'Sürüm notu', next: at(25, 9) }),
    summary('elle', { name: 'Sürüm çıkar' }),
    summary('durdu', { name: 'Rakip fiyat', paused: true }),
    summary('bozuk', { name: 'Bozuk', problems: ['account: no such account'] }),
  ],
  alarm: { installed: true, active: true, note: '' },
  settings: { enabled: true, agentsMayRun: false, minQuotaLeft: 25 },
  pausedAll: false,
};
const line = (run, job, outcome, start, over = {}) => ({ run, job, name: job, trigger: 'schedule', account: 'claude-is', queued: start, start, end: start + 6 * 60000, outcome, reason: '', turns: 3, tokens: 52000, cost: { amount: 0.58, currency: 'USD' }, occurrence: start, attended: false, ...over });
const HISTORY = [
  { run: 'r-you', job: 'sabah', name: 'sabah', account: 'claude-is', start: at(23, 9), outcome: 'needsYou' },
  line('r-tue', 'sabah', 'done', at(22, 9)),
  line('r-mon', 'sabah', 'done', at(21, 9)),
  line('r-fri', 'sabah', 'done', at(18, 9), { account: 'codex-is' }),
  line('r-thu', 'sabah', 'done', at(17, 9, 47), { occurrence: at(17, 9) }),
  line('r-wed', 'sabah', 'failed', at(16, 9), { reason: 'the agent: tests failed' }),
  { run: 'r-skip', job: 'gece', name: 'gece', trigger: 'schedule', account: null, queued: at(22, 2), start: null, end: at(22, 2), outcome: 'skipped', reason: 'missed', tokens: 0 },
  line('r-gece', 'gece', 'done', at(21, 2)),
];
const DEFS = new Map([
  ['sabah', { definition: { schedule: { cron: '0 9 * * 1-5' }, prompt: "Açık PR'ları gez.", permissions: { allow: ['read', 'execute:git log *', 'fetch'], deny: ['delete'], otherwise: 'ask' }, limits: { timeoutMinutes: 15, maxTurns: 40, maxCost: 2, runsPerDay: 2, minQuotaLeft: 15 }, fallbackAccounts: ['codex-is'], model: 'Opus' }, nextRuns: [at(24, 9), at(25, 9), at(28, 9), at(29, 9)] }],
  ['gece', { definition: { schedule: { cron: '0 2 * * *' } } }],
  ['bugun', { definition: { schedule: { cron: '0 14 * * 1,3' } } }],
  ['cuma', { definition: { schedule: { cron: '0 9 * * 5' } } }],
  ['elle', { definition: {} }],
  ['durdu', { definition: { schedule: { cron: '0 8 * * 1' } } }],
]);
const PERMISSION = { run: 'r-you', id: 'p1', title: 'gh pr comment 1904', options: [{ id: 'allow', kind: 'allow_once' }, { id: 'always', kind: 'allow_always' }, { id: 'reject', kind: 'reject_once' }] };
const RECORDS = new Map([['r-tue', { reply: '7 açık PR\n· ayrıntı' }]]);

function shaped(over = {}) {
  return isler.shape({ overview: OVERVIEW, history: HISTORY, defs: DEFS, records: RECORDS, permission: PERMISSION, selected: null, now: NOW, accounts: ACCOUNTS, toolName, host: 'mac-mini', ...over });
}

async function main() {
  // ---- schedules and rules in words
  {
    const w = isler.scheduleWords({ cron: '0 9 * * 1-5', tz: 'Europe/Istanbul' });
    check('weekdays at nine: "Hafta içi 09:00", İstanbul', w.short === 'Hafta içi 09:00' && w.zone === 'İstanbul' && /hafta içi/.test(w.long), w);
    check('every day, some days, every hours', isler.scheduleWords({ cron: '30 17 * * *' }).short === 'Her gün 17:30' && isler.scheduleWords({ cron: '0 14 * * 1,3' }).short === 'Pzt, Çar 14:00' && isler.scheduleWords({ cron: '0 */2 * * *' }).short === '2 saatte bir');
    check('no schedule is "Elle"', isler.scheduleWords(null).short === 'Elle');
    check('a bad schedule does not throw', isler.scheduleWords({ cron: 'nope' }).short === 'Geçersiz zaman');
    check('rules in plain words, commands as written', isler.ruleWords('read') === 'dosya okur' && isler.ruleWords('fetch') === "web'e bakar" && isler.ruleWords('execute:git log *') === 'git log *');
  }

  // ---- the list on the left
  const d = shaped();
  {
    const ids = (g) => (d.groups.find((x) => x.id === g) || { jobs: [] }).jobs.map((j) => j.id);
    check('Bugün: the job waiting for you first, then what runs today', ids('today').join() === 'sabah,bugun', ids('today'));
    check('Bu hafta: in the order they run', ids('week').join() === 'gece,cuma', ids('week'));
    check('elle and paused and broken jobs last', ids('manual').join() === 'elle,durdu,bozuk', ids('manual'));
    const sabah = d.groups[0].jobs[0];
    check('a job waiting for you says so', sabah.side.dot === 'wait' && sabah.side.small === 'seni bekliyor' && sabah.sub === 'makierp · Claude İş', sabah);
    const bugun = d.groups[0].jobs[1];
    check('a job later today shows its time and how long until', bugun.side.big === '14:00' && bugun.side.small === '2 sa sonra', bugun.side);
    const gece = d.groups.find((g) => g.id === 'week').jobs[0];
    check('a job this week shows its day', gece.side.big === 'Per' && gece.side.small === '02:00' && gece.tool === 'codex', gece);
    const elle = d.groups.find((g) => g.id === 'manual').jobs[0];
    check('a launched job has a run button', elle.side.run === true && /elle/.test(elle.sub), elle);
    const durdu = d.groups.find((g) => g.id === 'manual').jobs[1];
    check('a paused job is shown paused', durdu.paused && durdu.side.paused && /duraklatıldı/.test(durdu.sub), durdu);
    check('the first job is chosen when none is', d.selected === 'sabah');
    check('the note says the truth about closed runs and agents', /kapalıyken de zamanında çalışır/.test(d.note) && /çalıştıramaz/.test(d.note), d.note);
    const off = shaped({ overview: { ...OVERVIEW, alarm: { note: 'noLinger' } } });
    check('without the alarm the note says jobs do not run while closed', /kapalıyken çalışmaz/.test(off.note), off.note);
  }

  // ---- the week
  {
    check('the week runs Monday to Sunday, today marked', d.days.map((x) => x.label).join() === 'PZT 21,SAL 22,BUGÜN 23,PER 24,CUM 25,CMT 26,PAZ 27' && d.days[2].today, d.days);
    check('a broken job has no row', !d.rows.some((r) => r.id === 'bozuk'));
    check('a job with nothing this week (launched, paused) has no row, as drawn', d.rows.map((r) => r.id).join() === 'sabah,bugun,gece,cuma', d.rows.map((r) => r.id));
    check('the chosen job keeps its row even when empty', shaped({ selected: 'durdu' }).rows.some((r) => r.id === 'durdu'));
    const sabah = d.rows.find((r) => r.id === 'sabah');
    const kinds = sabah.cells.map((c) => c.marks.map((m) => m.k).join('+'));
    check('runs and what is still to come: ok, ok, waits for you, next, next', kinds.join('|') === 'ok|ok|you|next|next||', kinds);
    check('the chosen row shows the times of its runs', sabah.sel && sabah.cells[0].t === '09:00' && sabah.cells[2].t === '09:00', sabah.cells.map((c) => c.t));
    check('a mark of a run can open it', sabah.cells[0].marks[0].run === 'r-mon' && !sabah.cells[3].marks[0].run);
    const gece = d.rows.find((r) => r.id === 'gece');
    check('a run missed while asleep is skipped, "uykuda"', gece.cells[1].marks[0].k === 'skip' && gece.cells[1].t === 'uykuda', gece.cells[1]);
    check('a daily job is next on every day left', gece.cells.slice(3).every((c) => c.marks.length === 1 && c.marks[0].k === 'next'), gece.cells);
    const durdu = shaped({ selected: 'durdu' }).rows.find((r) => r.id === 'durdu');
    check('a paused job shows nothing to come', durdu.cells.every((c) => !c.marks.length));
  }

  // ---- the chosen job
  {
    const j = d.job;
    check('chips: schedule, account and model, folder, runs', j.chips.when.b === 'Hafta içi 09:00' && j.chips.account.b === 'Claude İş' && j.chips.account.s === 'Opus' && j.chips.account.tool === 'claude' && j.chips.folder.b === 'makierp', j.chips);
    check('runs counted and the share without problems', j.chips.count.b === '5' && j.chips.count.s === 'çalışma · %80 sorunsuz', j.chips.count);
    const tags = j.runs.map((r) => r.tag[1]);
    check('each run as drawn: waits, ok, ok, spare account, after waking, error', tags.join() === 'SENİ BEKLİYOR,SORUNSUZ,SORUNSUZ,YEDEK HESAP,UYANINCA,HATA', tags);
    check('an ok run shows the first line of its reply', j.runs[1].text === '7 açık PR', j.runs[1]);
    check('a spare account names both', /Claude İş doluydu · Codex İş ile çalıştı/.test(j.runs[3].text), j.runs[3].text);
    check('a run after waking says when', /09:47'de uyanınca/.test(j.runs[4].text), j.runs[4].text);
    check('numbers: when, length, tokens, cost', j.runs[1].when === 'Sal 09:00' && j.runs[1].took === '6 dk' && j.runs[1].tokens === '52 B' && j.runs[1].cost === '$0,58', j.runs[1]);
    check('the waiting run has a live "Sohbeti aç" and says it stopped', j.runs[0].live && j.runs[0].you && /durdu$/.test(j.runs[0].took), j.runs[0]);
    check('its question is answered once: allow once or reject, never always', j.permission && j.permission.options.map((o) => o.kind).join() === 'allow_once,reject_once', j.permission);
    check('when: words, next three, missed, machine', j.when.nexts.length === 3 && j.when.nexts[0] === 'Per 24 09:00' && /uyanınca 1 kez/.test(j.when.missed) && j.when.machine === 'mac-mini', j.when);
    check('rights: allowed, never, the rest asks', j.allow.join() === "dosya okur,git log,web'e bakar" && j.deny.join() === 'dosya siler' && j.otherwise === 'sorar', [j.allow, j.deny]);
    check('limits from the job as drawn: no token row when the job sets none, whole dollars', JSON.stringify(j.limits.map((x) => x[1])) === JSON.stringify(['15 dk', '40', '$2', '2 çalışma', '%15']), j.limits);
    const tokens = shaped({ defs: new Map([...DEFS, ['sabah', { ...DEFS.get('sabah'), definition: { ...DEFS.get('sabah').definition, limits: { maxTokens: 500000, maxCost: 1.5 } } }]]) }).job.limits;
    check('a token limit the job sets is shown, cents too', tokens.some((x) => x[0] === 'Token' && x[1] === '500 B') && tokens.some((x) => x[0] === 'Maliyet' && x[1] === '$1,50'), tokens);
    check('"Faustian kapalıyken" only when the job does not run then', j.when.closed === '' && shaped({ overview: { ...OVERVIEW, jobs: OVERVIEW.jobs.map((x) => (x.id === 'sabah' ? { ...x, whenClosed: false } : x)) } }).job.when.closed === 'çalışmaz');
    check('a failed run says why in Turkish, the reason kept for "ayrıntı"', j.runs[5].text === 'Ajan başaramadı: tests failed' && j.runs[5].raw === 'the agent: tests failed', j.runs[5]);
    check('an ok run has no "ayrıntı"', j.runs[1].raw === '', j.runs[1]);
    check('fallbacks: the account, then the spare', j.fallbacks.map((f) => f.label).join() === 'Claude İş,Codex İş', j.fallbacks);
    const other = shaped({ selected: 'gece' });
    check('another job can be chosen', other.selected === 'gece' && other.job.id === 'gece' && other.job.permission === null);
    check('a job that is gone falls back to the first', shaped({ selected: 'yok' }).selected === 'sabah');
    const empty = isler.shape({ overview: { ...OVERVIEW, jobs: [] }, history: [], defs: new Map(), now: NOW, accounts: ACCOUNTS, toolName });
    check('no jobs: no groups, no job, no rows', !empty.groups.length && empty.job === null && !empty.rows.length && empty.ready);
  }

  // ---- review notes on 7-isler: the task alone, "Hep izin ver", what it asks about, errors in Turkish
  {
    // Schedules as said.
    check('"hafta içi her sabah 9\'da"', isler.scheduleWords({ cron: '0 9 * * 1-5' }).long === "hafta içi her sabah 9'da");
    check('the Turkish ending follows the number', isler.scheduleWords({ cron: '0 14 * * *' }).long === "her gün 14'te" && isler.scheduleWords({ cron: '0 2 * * *' }).long === "her gece 2'de" && isler.scheduleWords({ cron: '30 17 * * *' }).long === "her gün 17.30'da" && isler.scheduleWords({ cron: '40 20 * * *' }).long === "her akşam 20.40'ta");
    const twice = isler.scheduleWords({ cron: '30 9,17 * * 1-5' });
    check('twice a day', twice.short === 'Hafta içi 09:30, 17:30' && twice.long === "hafta içi her gün 9.30 ve 17.30'da", twice);
    check('some days', isler.scheduleWords({ cron: '0 14 * * 1,3' }).long === "her pazartesi, çarşamba 14'te");

    // The folder chip.
    check('the folder chip: main is "ana dal", jobs have no worktree', isler.folderWords('main') === 'ana dal, worktree yok' && isler.folderWords('fix/x') === 'fix/x, worktree yok' && isler.folderWords(null) === 'git yok');
    check('the chip reads the branch it is given', shaped({ branches: new Map([['/w/makierp', 'main']]) }).job.chips.folder.s === 'ana dal, worktree yok');

    // Allowed commands put together as drawn.
    check('"git log / status", "gh pr list / view"', isler.allowWords(['read', 'execute:git log *', 'execute:git status *', 'execute:gh pr list *', 'execute:gh pr view *', 'fetch']).join() === "dosya okur,git log / status,gh pr list / view,web'e bakar");

    // What it asks about.
    const asks = isler.asksAbout({ allow: ['read', 'execute:git log *', 'fetch'], deny: [] }, ['gh pr comment 1904 --body x', 'git push origin main', 'git log -5', 'gh pr comment 7'], '/w/makierp');
    check('it asks about writing files and the commands its runs asked for, not the allowed ones', asks.join() === 'dosya yazar,dosya siler,gh pr comment,git push', asks);
    check('with no command asked yet, "başka komutlar"', isler.asksAbout({ allow: ['read', 'fetch'] }, [], '/w').includes('başka komutlar'));
    check('a job that may do everything asks about nothing listed', isler.asksAbout({ allow: ['read', 'edit', 'delete', 'execute', 'fetch'] }, ['git push'], '/w').length === 0);
    check('reading and the web are asked about when not allowed', isler.asksAbout({ allow: [] }, [], '/w').join() === "dosya okur,dosya yazar,dosya siler,başka komutlar,web'e bakar");
    check('denied kinds are not "asked"', !isler.asksAbout({ allow: [], deny: ['edit', 'execute'] }, [], '/w').some((x) => x === 'dosya yazar' || x === 'başka komutlar'));
    const recs = new Map([...RECORDS, ['r-tue', { reply: '7 açık PR', asked: ['git push origin main'] }]]);
    const withAsk = shaped({ records: recs, permission: { ...PERMISSION, toolKind: 'execute', detail: 'gh pr comment 1904 --body x' } }).job;
    check('the chosen job lists "Sorar" from its rules, its card and its runs', withAsk.asks.join() === 'dosya yazar,gh pr comment,git push', withAsk.asks);
    const rejects = shaped({ defs: new Map([...DEFS, ['sabah', { ...DEFS.get('sabah'), definition: { ...DEFS.get('sabah').definition, permissions: { allow: ['read'], otherwise: 'reject' } } }]]) }).job;
    check('a job that refuses the rest asks about nothing', rejects.asks.length === 0 && rejects.otherwise === 'reddeder');

    // "Hep izin ver": the rule it would add.
    check('a command: its first words', isler.alwaysRule({ toolKind: 'execute', detail: 'gh pr comment 1904 --body x' }, '/w') === 'execute:gh pr comment *' && isler.alwaysRule({ toolKind: 'execute', detail: 'git push origin main' }, '/w') === 'execute:git push *' && isler.alwaysRule({ toolKind: 'execute', detail: 'npm test -- pricing' }, '/w') === 'execute:npm test *');
    check('a one-word command only as it is', isler.alwaysRule({ toolKind: 'execute', detail: 'rm -rf build' }, '/w') === 'execute:rm -rf build');
    check('no rule for commands with operators or wildcards', isler.alwaysRule({ toolKind: 'execute', detail: 'git log | sh' }, '/w') === null && isler.alwaysRule({ toolKind: 'execute', detail: 'rm *' }, '/w') === null);
    check('a web page: its host', isler.alwaysRule({ toolKind: 'fetch', detail: 'https://Example.com/a?b' }, '/w') === 'fetch:example.com');
    check('a file in the job\'s folder: inside it only; outside: no rule', isler.alwaysRule({ toolKind: 'edit', detail: '/w/makierp/a.txt' }, '/w/makierp') === 'edit:inside' && isler.alwaysRule({ toolKind: 'edit', detail: '/etc/hosts' }, '/w/makierp') === null);
    check('an unknown kind, no rule', isler.alwaysRule({ toolKind: 'other', detail: 'x' }, '/w') === null && isler.alwaysRule({ title: 'x' }, '/w') === null);
    const card = shaped({ permission: { ...PERMISSION, toolKind: 'execute', detail: 'gh pr comment 1904 --body x' } }).job.permission;
    check('the card says what it wants to do and offers "Hep izin ver"', card.wants === 'Çalıştırmak istiyor' && card.always && card.always.words === 'gh pr comment', card);
    const noAlways = shaped().job.permission;
    check('without a narrow rule there is no "Hep izin ver"', noAlways.always === null && noAlways.wants === 'İzin istiyor', noAlways);

    // Errors in Turkish, the reason kept.
    const f = (r) => isler.failWords(r).text;
    check('model not offered', f('model: Opus 5.5 is not offered by this agent now') === 'Opus 5.5 modeli bu ajanda yok' && isler.failWords('model: Opus 5.5 is not offered by this agent now').raw === 'model: Opus 5.5 is not offered by this agent now');
    check('mode and effort not offered', f('mode: plan is not offered by this agent now') === 'plan modu bu ajanda yok' && f('effort: high is not offered by this agent now') === 'high düşünme düzeyi bu ajanda yok');
    check('not signed in', f('the agent could not start: Authentication required') === 'Hesaba giriş yapılmamış' && f('the agent exited (1): Not logged in · Please run /login') === 'Hesaba giriş yapılmamış' && f('Invalid API key') === 'Hesaba giriş yapılmamış');
    check('limit and quota', f('quota: 96% used') === 'Hesap sınırına geldi (%96 kullanıldı)' && f("the agent exited (1): Claude AI usage limit reached|1766491200") === 'Hesabın kullanım sınırı doldu' && f('429 Too Many Requests') === 'Hesabın kullanım sınırı doldu');
    check('timeout', f('timeout: 15 min') === 'Süre doldu (15 dk)' && f('the agent could not start: request timed out') === 'Zaman aşımı');
    check('process exited', f('the agent exited (137)') === 'Ajan beklenmedik şekilde kapandı (kod 137)' && f('the agent exited (null): segfault') === 'Ajan beklenmedik şekilde kapandı');
    check('the job\'s own limits', f('maxTurns: 40') === 'Tur sınırı doldu (40 tur)' && f('maxCost: 2.10 USD') === 'Maliyet sınırını aştı' && f('maxTokens: 3100000 tokens') === 'Token sınırını aştı');
    check('the rest of the runner\'s reasons', f('account: no account x') === 'İşin hesabı bulunamadı' && f('promptFile: ENOENT') === 'Görev dosyası okunamadı' && f('permission not listed: execute: git push') === 'Listede olmayan bir izin istedi, durduruldu' && f('nobody answered: execute: x') === 'İzin sorusu cevapsız kaldı' && f('the runner ended unexpectedly') === 'Çalışma yarıda kaldı: Faustian onu bitiremedi' && f('the agent could not start: spawn ENOENT') === 'Ajan başlatılamadı' && f('refusal') === 'Ajan hata ile durdu');
    check('the agent\'s own words are kept, not read as a login', f('the agent: login page tests failed') === 'Ajan başaramadı: login page tests failed');
    check('an unknown reason: a plain line, the reason under "ayrıntı"', f('something odd') === 'Hata ile bitti' && isler.failWords('something odd').raw === 'something odd' && isler.failWords('').raw === '' && f('') === 'Hata ile bitti');
  }

  // ---- messages from the page
  {
    const known = { jobs: new Set(['sabah', 'gece']), runs: new Set(['r-you', 'r-tue']), permission: PERMISSION };
    check('select, run, pause, resume, edit take a known job', ['select', 'run', 'pause', 'resume', 'edit'].every((op) => (isler.check({ op, job: 'sabah' }, known) || {}).job === 'sabah'));
    check('an unknown job is dropped', isler.check({ op: 'run', job: 'other' }, known) === null);
    check('a job id that is not an id is dropped', isler.check({ op: 'run', job: '../x' }, known) === null);
    check('an unknown op is dropped', isler.check({ op: 'rename', job: 'sabah' }, known) === null && isler.check({ op: 'eval' }, known) === null);
    check('not an object is dropped', isler.check('run', known) === null && isler.check(null, known) === null);
    check('a run opens only when known', (isler.check({ op: 'openRun', run: 'r-tue' }, known) || {}).run === 'r-tue' && isler.check({ op: 'openRun', run: 'r-x' }, known) === null);
    const ok = isler.check({ op: 'decide', run: 'r-you', option: 'allow' }, known);
    check('an answer to the shown question goes with its item', ok && ok.item === 'p1' && ok.option === 'allow', ok);
    check('"allow always" is never sent for a job', isler.check({ op: 'decide', run: 'r-you', option: 'always' }, known) === null);
    check('"Hep izin ver" needs a rule the extension made', isler.check({ op: 'always', run: 'r-you' }, known) === null);
    const withRule = { ...known, permission: { ...PERMISSION, job: 'sabah', rule: 'execute:gh pr comment *' } };
    const al = isler.check({ op: 'always', run: 'r-you', rule: 'execute', job: 'gece' }, withRule);
    check('"Hep izin ver" takes the job and rule from the extension, not the page, and answers once', al && al.job === 'sabah' && al.rule === 'execute:gh pr comment *' && al.option === 'allow' && al.item === 'p1', al);
    check('"Hep izin ver" for another run is dropped', isler.check({ op: 'always', run: 'r-tue' }, withRule) === null);
    check('an answer for another run is dropped', isler.check({ op: 'decide', run: 'r-tue', option: 'allow' }, known) === null);
    check('only the known fields are passed on', JSON.stringify(isler.check({ op: 'run', job: 'sabah', extra: 'x' }, known)) === JSON.stringify({ op: 'run', job: 'sabah' }));
  }

  // ---- the provider: data from the hub, actions to the jobs commands
  {
    const ran = [];
    const answered = [];
    const asked = [];
    const updates = [];
    let listener = null;
    const shell = { area: 'isler', panel: {}, provider: null, refreshed: 0, registerArea(area, p) { this.registered = area; this.provider = p; return true; }, refresh() { this.refreshed++; }, async setArea(a) { ran.push(`area ${a}`); this.area = a; } };
    const request = async (op, args) => {
      asked.push(op);
      if (op === 'jobs.overview') { return { ok: true, data: OVERVIEW }; }
      if (op === 'jobs.history') { return { ok: true, data: HISTORY }; }
      if (op === 'jobs.get') { return DEFS.has(args.job) ? { ok: true, data: DEFS.get(args.job) } : { ok: false, error: 'no' }; }
      if (op === 'runs.get') { return { ok: true, data: { run: args.run, reply: 'bir satır', decisions: args.run === 'r-tue' ? [{ what: 'execute: git push origin main', verdict: 'unlisted', answer: 'allow_once', by: 'editor' }, { what: 'execute: git log -3', verdict: 'allow', by: 'policy' }] : [], ...(args.transcript ? { transcript: { items: [], permission: { id: PERMISSION.id, title: PERMISSION.title, detail: 'gh pr comment 1904 --body x', toolKind: 'execute', options: PERMISSION.options } } } : {}) } }; }
      if (op === 'jobs.update') { updates.push(args); return { ok: true, data: { job: args.job } }; }
      return { ok: false, error: 'unknown' };
    };
    const area = isler.register(shell, { request, onChange: (fn) => { listener = fn; }, accounts: () => ACCOUNTS, toolName, command: async (...a) => { ran.push(a[0] + (a[1] ? ` ${JSON.stringify(a[1])}` : '')); }, answer: async (...a) => { answered.push(a); return { ok: true }; }, warn: () => {}, log: () => {} });
    check('İşler is registered with the shell', shell.registered === 'isler' && typeof shell.provider.data === 'function');
    check('before the hub answers the page is told it is loading', shell.provider.data().ready === false);
    await sleep(20);
    const data = shell.provider.data();
    check('then the jobs, the week and the chosen job are there', data.ready && data.groups.length === 3 && data.rows.some((r) => r.id === 'sabah') && data.job && data.job.id === 'sabah' && shell.refreshed >= 1, data);
    check('the waiting run\'s question is read from its transcript', data.job.permission && data.job.permission.run === 'r-you', data.job.permission);
    check('ended runs\' records are read once and kept', asked.filter((x) => x === 'runs.get').length <= 8);
    shell.provider.onMessage({ op: 'run', job: 'sabah' });
    shell.provider.onMessage({ op: 'pause', job: 'sabah' });
    shell.provider.onMessage({ op: 'new' });
    await sleep(20);
    check('run, pause and new go to the jobs commands', ran.includes('faustian.jobs.run {"job":{"id":"sabah","name":"Sabah PR özeti"}}') && ran.includes('faustian.jobs.pause {"job":{"id":"sabah","name":"Sabah PR özeti"}}') && ran.includes('faustian.jobs.new'), ran);
    ran.length = 0;
    shell.provider.onMessage({ op: 'openRun', run: 'r-tue' });
    await sleep(20);
    check('a run opens in Kod, where its tab is', ran[0] === 'area kod' && ran[1] === 'faustian.jobs.openRun {"run":{"run":"r-tue"}}', ran);
    // Sil and Durdur: the old Jobs view's delete and cancel, missing from İşler before.
    ran.length = 0;
    shell.area = 'isler';
    shell.provider.onMessage({ op: 'delete', job: 'sabah' });
    shell.provider.onMessage({ op: 'cancel', run: 'r-you' });
    shell.provider.onMessage({ op: 'delete', job: 'nope' });
    shell.provider.onMessage({ op: 'cancel', run: 'r-x' });
    await sleep(20);
    check('Sil deletes the job through the jobs command (which asks first); Durdur cancels the run', ran.length === 2 && ran[0] === 'faustian.jobs.delete {"job":{"id":"sabah","name":"Sabah PR özeti"}}' && ran[1] === 'faustian.jobs.cancelRun {"run":{"run":"r-you"}}', ran);
    const islerPage = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'isler.js'), 'utf8');
    check('the page has Sil for the job and Durdur for a run going on', /btn\('Sil'[^\n]*op: 'delete'/.test(islerPage) && /btn\('Durdur'[^\n]*op: 'cancel'/.test(islerPage));
    shell.area = 'isler';
    shell.provider.onMessage({ op: 'decide', run: 'r-you', option: 'reject' });
    await sleep(20);
    check('an answer goes to the run\'s chat with the question\'s item', answered.length === 1 && answered[0].join() === 'r-you,p1,reject', answered);
    ran.length = 0;
    shell.provider.onMessage({ op: 'run', job: 'nope' });
    shell.provider.onMessage({ op: 'decide', run: 'r-you', option: 'always' });
    await sleep(20);
    check('dropped messages do nothing', ran.length === 0 && answered.length === 1, ran);
    check('the card offers "Hep izin ver"; "Sorar" has the command a run asked a person about', shell.provider.data().job.permission.always.words === 'gh pr comment' && shell.provider.data().job.asks.includes('git push') && !shell.provider.data().job.asks.includes('git log'), shell.provider.data().job.asks);
    shell.provider.onMessage({ op: 'always', run: 'r-you' });
    await sleep(20);
    check('"Hep izin ver" adds the rule to the job\'s own allow list, keeping the others', updates.length === 1 && updates[0].job === 'sabah' && JSON.stringify(updates[0].changes) === JSON.stringify({ permissions: { allow: ['read', 'execute:git log *', 'fetch', 'execute:gh pr comment *'] } }), updates);
    check('then answers the card once, never the agent\'s "always"', answered.length === 2 && answered[1].join() === 'r-you,p1,allow', answered);
    shell.provider.onMessage({ op: 'select', job: 'gece' });
    await sleep(20);
    check('choosing a job reads it and shows it', shell.provider.data().job.id === 'gece' && area.state().selected === 'gece');
    const before = asked.length;
    listener();
    await sleep(20);
    check('a change of the jobs reads them again', asked.length > before && asked[before] === 'jobs.overview');
    const down = { area: 'isler', panel: {}, registerArea(a, p) { this.provider = p; return true; }, refresh() {}, async setArea() {} };
    isler.register(down, { request: async () => ({ ok: false, error: 'Merkez cevap vermedi.' }), onChange: () => {}, accounts: () => [], toolName, command: async () => {}, answer: async () => ({ ok: true }), warn: () => {}, log: () => {} });
    down.provider.data();
    await sleep(20);
    check('a hub that does not answer is said, not thrown', down.provider.data().error === 'Merkez cevap vermedi.');
  }

  // ---- the page: no colours by hand, no HTML from data
  {
    const files = ['extension/media/shell/areas/isler.js', 'extension/media/shell/areas/isler.css', 'extension/shell/areas/isler.js'];
    const hand = files.flatMap((f) => [...fs.readFileSync(path.join(REPO, f), 'utf8').matchAll(/#[0-9a-fA-F]{3,8}\b|rgba?\(/g)].map((m) => `${f}: ${m[0]}`));
    check('no colour is written by hand in İşler', hand.length === 0, hand);
    const page = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'isler.js'), 'utf8');
    check('the page never writes HTML', !/innerHTML|outerHTML|insertAdjacentHTML|document\.write/.test(page));
    check('the page posts only through FaustianShell.post', !/acquireVsCodeApi|postMessage/.test(page));
  }

  console.log(`\nshell-isler: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
