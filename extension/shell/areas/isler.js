// İşler in the shell (docs/plans/redesign/7-isler.html): the jobs on the left, the chosen job with a
// week of every job's runs and its own runs in the middle, what it does, when, with which rights and
// limits on the right. The data comes from the hub's jobs service through jobs/window.js request();
// the actions are the jobs commands of jobs/window.js (run, pause, resume, edit, new, open a run), so
// they work, notify and check exactly as from the old Jobs view.
'use strict';
const os = require('os');
const path = require('path');
const fs = require('fs');
const cron = require('../../jobs/cron');
const policy = require('../../jobs/policy');
const balance = require('../../balance');

const DAY = 86400000;
const DAYS = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];
const DAYS_UP = ['PAZ', 'PZT', 'SAL', 'ÇAR', 'PER', 'CUM', 'CMT'];
const DAY_NAMES = ['pazar', 'pazartesi', 'salı', 'çarşamba', 'perşembe', 'cuma', 'cumartesi'];
const MONTHS = ['Oca', 'Şub', 'Mar', 'Nis', 'May', 'Haz', 'Tem', 'Ağu', 'Eyl', 'Eki', 'Kas', 'Ara'];
const TOOLS = ['claude', 'codex', 'gemini', 'antigravity', 'grok', 'opencode', 'deepseek'];
/** Runs of the chosen job shown, and the ones whose record (reply, fallback) is read for that. */
const RUNS_SHOWN = 8;
/** At most this many marks in one day of the week strip; the rest is "+n". */
const MARKS = 3;
const ID = /^[a-z0-9][a-z0-9-]{0,63}$/;
const RUN_ID = /^[A-Za-z0-9_-]{1,80}$/;

const pad = (n) => String(n).padStart(2, '0');
const hhmm = (ms) => { const d = new Date(ms); return `${pad(d.getHours())}:${pad(d.getMinutes())}`; };
const dayStart = (ms) => { const d = new Date(ms); d.setHours(0, 0, 0, 0); return d.getTime(); };
/** Monday 00:00 of the week `ms` is in. */
const weekStart = (ms) => { const d = new Date(dayStart(ms)); d.setDate(d.getDate() - ((d.getDay() + 6) % 7)); return d.getTime(); };
const cut = (s, n) => { const t = String(s == null ? '' : s).replace(/\s+/g, ' ').trim(); return t.length > n ? `${t.slice(0, n - 1)}…` : t; };

/** "Bugün 09:00", "Sal 09:00" within the week, "18 Ara 09:00" before it. */
function whenText(ms, now) {
  if (!ms) { return ''; }
  if (dayStart(ms) === dayStart(now)) { return `Bugün ${hhmm(ms)}`; }
  const d = new Date(ms);
  if (Math.abs(now - ms) < 6 * DAY) { return `${DAYS[d.getDay()]} ${hhmm(ms)}`; }
  return `${d.getDate()} ${MONTHS[d.getMonth()]} ${hhmm(ms)}`;
}
/** "Per 24 09:00" */
const dayTime = (ms) => { const d = new Date(ms); return `${DAYS[d.getDay()]} ${d.getDate()} ${hhmm(ms)}`; };
/** "4 sa sonra", "25 dk sonra" */
function inText(ms, now) {
  const m = Math.max(0, Math.round((ms - now) / 60000));
  if (m < 60) { return `${Math.max(1, m)} dk sonra`; }
  const h = Math.round(m / 60);
  return h < 48 ? `${h} sa sonra` : `${Math.round(h / 24)} gün sonra`;
}
/** "dün", "3 gün önce" */
function agoText(ms, now) {
  if (!ms) { return ''; }
  if (dayStart(ms) === dayStart(now)) { return 'bugün'; }
  if (dayStart(ms) === dayStart(now) - DAY) { return 'dün'; }
  return `${Math.max(2, Math.round((dayStart(now) - dayStart(ms)) / DAY))} gün önce`;
}
function duration(ms) {
  if (!(ms > 0)) { return ''; }
  if (ms < 60000) { return `${Math.max(1, Math.round(ms / 1000))} sn`; }
  const m = Math.round(ms / 60000);
  return m < 60 ? `${m} dk` : `${Math.floor(m / 60)} sa ${m % 60} dk`;
}
const tokensText = (n) => (!n ? '–' : n >= 1e6 ? `${(n / 1e6).toFixed(1).replace('.', ',')} M` : n >= 1e3 ? `${Math.round(n / 1e3)} B` : String(n));
function money(cost) {
  if (!cost || typeof cost.amount !== 'number') { return '–'; }
  const v = cost.amount.toFixed(2).replace('.', ',');
  return !cost.currency || cost.currency === 'USD' ? `$${v}` : `${v} ${cost.currency}`;
}
/** The zone's city as people write it: Europe/Istanbul → İstanbul. */
function zoneName(tz) {
  const zone = !tz || tz === 'local' ? Intl.DateTimeFormat().resolvedOptions().timeZone || '' : tz;
  const city = String(zone).split('/').pop().replace(/_/g, ' ');
  return city === 'Istanbul' ? 'İstanbul' : city;
}

/** The ending a time takes for "at" in Turkish, by the last number said: 9'da, 14'te, 17.30'da. */
function atSuffix(h, mi) {
  const n = mi ? mi : h;
  const ONES = ['da', 'de', 'de', 'te', 'te', 'te', 'da', 'de', 'de', 'da'];
  const TENS = { 0: 'da', 10: 'da', 20: 'de', 30: 'da', 40: 'ta', 50: 'de' };
  return n % 10 ? ONES[n % 10] : TENS[n] || 'da';
}
/** "9'da", "17.30'da", "9.30 ve 17.30'da" (the hours as said, the ending on the last). */
function atWords(hours, mi) {
  const one = (h) => (mi ? `${h}.${pad(mi)}` : String(h));
  const last = hours[hours.length - 1];
  return `${hours.slice(0, -1).map(one).join(', ')}${hours.length > 1 ? ' ve ' : ''}${one(last)}'${atSuffix(last, mi)}`;
}
/** The part of the day an hour falls in, as said with "her": sabah, akşam, gece; '' otherwise. */
const dayPart = (h) => (h >= 5 && h < 12 ? 'sabah' : h >= 18 && h < 22 ? 'akşam' : h >= 22 || h < 5 ? 'gece' : '');

/**
 * A schedule in words: `short` for the chip and the list ("Hafta içi 09:00"), `long` for "Ne zaman"
 * as a person says it ("hafta içi her sabah 9'da").
 */
function scheduleWords(schedule) {
  if (!schedule) { return { short: 'Elle', long: 'yalnız elle çalışır', zone: '' }; }
  let s;
  try { s = cron.parse(schedule); } catch { return { short: 'Geçersiz zaman', long: 'zamanı okunamadı', zone: '' }; }
  const zone = zoneName(s.tz);
  if (s.kind === 'at') {
    const time = `${pad(s.at.h)}:${pad(s.at.mi)}`;
    return { short: `Bir kez, ${s.at.d} ${MONTHS[s.at.mo - 1]} ${time}`, long: `bir kez, ${s.at.d} ${MONTHS[s.at.mo - 1]} ${s.at.y}, saat ${time}`, zone };
  }
  const [mi, h, d, mo, wd] = s.raw;
  const all = d === '*' && mo === '*';
  if (/^\*\/\d+$/.test(mi) && h === '*' && all && wd === '*') { return { short: `${mi.slice(2)} dakikada bir`, long: `her ${mi.slice(2)} dakikada bir`, zone }; }
  if (mi === '*' && h === '*' && all && wd === '*') { return { short: 'Her dakika', long: 'her dakika', zone }; }
  if (/^\d+$/.test(mi) && /^\*\/\d+$/.test(h) && all && wd === '*') { return { short: `${h.slice(2)} saatte bir`, long: `her ${h.slice(2)} saatte bir`, zone }; }
  if (/^\d+$/.test(mi) && h === '*' && all && wd === '*') { return { short: `Saatte bir, :${pad(mi)}`, long: `her saat, dakika ${pad(mi)}'de`, zone }; }
  if (/^\d+$/.test(mi) && /^\d+(,\d+){0,3}$/.test(h) && all) {
    const hours = [...new Set(h.split(',').map(Number))].sort((a, b) => a - b);
    const m = Number(mi);
    const time = hours.map((x) => `${pad(x)}:${pad(m)}`).join(', ');
    const at = atWords(hours, m);
    // One time of day: "her sabah 9'da"; several, or the afternoon: "her gün 9.30 ve 17.30'da".
    const part = hours.length === 1 ? dayPart(hours[0]) : '';
    const every = `her ${part || 'gün'}`;
    if (wd === '*') { return { short: `Her gün ${time}`, long: `${every} ${at}`, zone }; }
    if (wd === '1-5') { return { short: `Hafta içi ${time}`, long: `hafta içi ${every} ${at}`, zone }; }
    if (wd === '0,6' || wd === '6,0' || wd === '6-7') { return { short: `Hafta sonu ${time}`, long: `hafta sonu ${every} ${at}`, zone }; }
    const days = [...new Set(s.weekday)].sort((a, b) => ((a + 6) % 7) - ((b + 6) % 7));
    return { short: `${days.map((x) => DAYS[x % 7]).join(', ')} ${time}`, long: `her ${days.map((x) => DAY_NAMES[x % 7]).join(', ')} ${at}`, zone };
  }
  return { short: `cron ${s.text}`, long: `cron: ${s.text}`, zone };
}

/** A permission rule (jobs/policy.js) in plain words; commands and hosts stay as written. */
function ruleWords(rule) {
  const r = String(rule);
  const WORDS = { read: 'dosya okur', 'read:inside': 'klasörünü okur', edit: 'dosya yazar', 'edit:inside': 'klasörüne yazar', delete: 'dosya siler', 'delete:inside': 'klasöründen siler', move: 'dosya taşır', 'move:inside': 'klasöründe taşır', search: 'arar', think: 'düşünür', fetch: "web'e bakar", other: 'diğer araçlar', execute: 'her komutu çalıştırır', mcp: 'MCP araçları' };
  if (WORDS[r]) { return WORDS[r]; }
  const m = /^(execute-raw|execute|fetch|mcp):(.+)$/.exec(r);
  if (m) { return m[2]; }
  return r;
}

/**
 * The allowed rules as chips: plain words, a command without its trailing " *", and commands that
 * differ only in their last word put together ("git log *", "git status *" → "git log / status").
 */
function allowWords(rules) {
  const out = [];
  const groups = new Map();
  for (const rule of rules) {
    const r = String(rule);
    const m = /^execute:(.+)$/.exec(r);
    const words = m ? m[1].replace(/\s+\*$/, '').trim().split(/\s+/) : null;
    if (!words || words.length < 2 || /[*?]/.test(words.join(' '))) { out.push(m ? m[1].replace(/\s+\*$/, '') : ruleWords(r)); continue; }
    const head = words.slice(0, -1).join(' ');
    if (groups.has(head)) { groups.get(head).push(words[words.length - 1]); continue; }
    const tails = [words[words.length - 1]];
    groups.set(head, tails);
    out.push(() => `${head} ${tails.join(' / ')}`);
  }
  return [...new Set(out.map((x) => (typeof x === 'function' ? x() : x)))];
}

/** The first words of a command that name what it does ("gh pr comment", "git push"); '' when none. */
const WIDE_TOOLS = new Set(['gh', 'docker', 'kubectl', 'gcloud', 'aws', 'az', 'npm', 'pnpm', 'yarn', 'bun']);
function commandHead(command) {
  const words = String(command || '').trim().split(/\s+/).filter(Boolean);
  const max = WIDE_TOOLS.has(words[0]) ? 3 : 2;
  const head = [];
  for (const w of words.slice(0, max)) { if (/^[A-Za-z][\w.-]*$/.test(w)) { head.push(w); } else { break; } }
  return head.length >= 2 ? head.join(' ') : '';
}

/**
 * The rule "Hep izin ver" adds to the job for the call a card asks about, so later runs do it
 * without asking: a command by its first words ("execute:gh pr comment *"), a host, a path in the
 * job's folder; null when no rule would be narrow enough (a command with operators, a path outside).
 * The rule is checked against the call itself with the jobs' own matcher.
 */
function alwaysRule(perm, folder) {
  if (!perm || typeof perm !== 'object') { return null; }
  const kind = String(perm.toolKind || '');
  const detail = String(perm.detail || '').trim();
  let rule = null;
  let call = null;
  if (kind === 'execute') {
    if (!detail || policy.SHELL_OPERATORS.test(detail) || /[*?]/.test(detail)) { return null; }
    const head = commandHead(detail);
    const words = detail.split(/\s+/);
    rule = head && head.split(' ').length < words.length ? `execute:${head} *` : `execute:${words.join(' ')}`;
    call = { kind, rawInput: { command: detail } };
  } else if (kind === 'fetch') {
    let host = '';
    try { host = new URL(detail).hostname.toLowerCase(); } catch { return null; }
    if (!host || /[*?]/.test(host)) { return null; }
    rule = `fetch:${host}`;
    call = { kind, rawInput: { url: detail } };
  } else if (kind === 'search' || kind === 'think') {
    rule = kind;
    call = { kind };
  } else if (['read', 'edit', 'delete', 'move'].includes(kind) && detail && folder) {
    rule = `${kind}:inside`;
    call = { kind, rawInput: { path: detail } };
  }
  if (!rule || rule.length > 500) { return null; }
  try { return policy.ruleMatches(rule, call, folder || os.homedir()) ? rule : null; } catch { return null; }
}

/** "Çalıştırmak istiyor" and the like, by the kind of the call a card asks about. */
const WANTS = { execute: 'Çalıştırmak istiyor', edit: 'Değiştirmek istiyor', delete: 'Silmek istiyor', move: 'Taşımak istiyor', read: 'Okumak istiyor', fetch: 'Açmak istiyor', search: 'Aramak istiyor' };

/**
 * What the job asks about (its "otherwise" is ask): the kinds its rules leave out, and the commands
 * its recent runs asked for (their decisions) or its waiting card asks for, that no rule covers yet.
 */
function asksAbout(perms, asked, folder) {
  const allow = (perms.allow || []).map(String);
  const deny = (perms.deny || []).map(String);
  const has = (list, kind) => list.some((r) => r === kind || r.startsWith(`${kind}:`));
  const out = [];
  if (!has(allow, 'read') && !has(deny, 'read')) { out.push('dosya okur'); }
  if (!allow.includes('edit') && !deny.includes('edit')) { out.push(has(allow, 'edit') ? 'klasör dışına yazar' : 'dosya yazar'); }
  if (!allow.includes('delete') && !deny.includes('delete')) { out.push(has(allow, 'delete') ? 'klasör dışında siler' : 'dosya siler'); }
  const heads = [];
  for (const command of asked) {
    const head = commandHead(command) || String(command).trim().split(/\s+/)[0];
    if (!head || heads.includes(head)) { continue; }
    const d = policy.decide({ allow, deny }, { kind: 'execute', rawInput: { command } }, folder || os.homedir());
    if (d.verdict === 'unlisted') { heads.push(head); }
  }
  if (!allow.includes('execute')) { out.push(...heads.slice(0, 5).map((h) => cut(h, 40))); }
  if (!allow.includes('execute') && !deny.includes('execute') && !heads.length) { out.push('başka komutlar'); }
  if (!has(allow, 'fetch') && !has(deny, 'fetch')) { out.push("web'e bakar"); }
  return out;
}

/**
 * A failed run's reason (English, from jobs/runner.js and the agents) as a few Turkish words; the
 * reason itself stays under "ayrıntı". Specific reasons first, then the agents' usual wordings.
 */
const FAILS = [
  [/^(model|mode|effort): (.+?) is not offered/i, (m) => `${cut(m[2], 40)} ${{ model: 'modeli', mode: 'modu', effort: 'düşünme düzeyi' }[m[1].toLowerCase()]} bu ajanda yok`],
  [/^timeout: ([\d.]+) min/, (m) => `Süre doldu (${m[1]} dk)`],
  [/^quota: (\d+)% used/, (m) => `Hesap sınırına geldi (%${m[1]} kullanıldı)`],
  [/^maxTokens:/, () => 'Token sınırını aştı'],
  [/^maxCost:/, () => 'Maliyet sınırını aştı'],
  [/^maxTurns: (\d+)/, (m) => `Tur sınırı doldu (${m[1]} tur)`],
  [/^account: /, () => 'İşin hesabı bulunamadı'],
  [/^promptFile:/, () => 'Görev dosyası okunamadı'],
  [/^permission not listed/, () => 'Listede olmayan bir izin istedi, durduruldu'],
  [/^nobody answered/, () => 'İzin sorusu cevapsız kaldı'],
  // Out of balance or credit (jobs/runner.js `balance:`, or the provider's own words): never a usage limit.
  [/^balance:/, () => 'Hesabın bakiyesi yetmedi: ücretsiz modelle ya da başka hesapla yeniden çalıştırılabilir'],
  [/^the agent: (.+)/, (m) => `Ajan başaramadı: ${cut(m[1], 100)}`],
  [{ exec: (s) => (balance.isBalanceError(s) ? [s] : null) }, () => 'Hesabın bakiyesi yetmedi: ücretsiz modelle ya da başka hesapla yeniden çalıştırılabilir'],
  [/not (signed|logged) in|\blog ?in\b|\bsign ?in\b|unauthori[sz]ed|authenticat|\b401\b|api key|credential|oauth|expired token|token (has )?expired/i, () => 'Hesaba giriş yapılmamış'],
  [/usage limit|rate.?limit|limit reached|reached (your|the) limit|hit (your|the) limit|\bquota\b|\b429\b|too many requests/i, () => 'Hesabın kullanım sınırı doldu'],
  [/timed? ?out|\btimeout\b/i, () => 'Zaman aşımı'],
  [/^the agent exited \((-?\d+)\)/, (m) => `Ajan beklenmedik şekilde kapandı (kod ${m[1]})`],
  [/^the agent exited/, () => 'Ajan beklenmedik şekilde kapandı'],
  [/^the agent could not start/, () => 'Ajan başlatılamadı'],
  [/^the agent could not open a chat/, () => 'Ajan sohbet açamadı'],
  [/^the runner /, () => 'Çalışma yarıda kaldı: Faustian onu bitiremedi'],
  [/^(refusal|max_tokens|max_turn_requests|the turn ended in an error)$/, () => 'Ajan hata ile durdu'],
];
/** Whether a failed run's reason is a balance failure (jobs/runner.js `balance:`, or a provider's words for it). */
const isBalanceReason = (reason) => /^balance:/.test(String(reason || '')) || balance.isBalanceError(reason);
function failWords(reason) {
  const raw = String(reason || '').trim();
  if (!raw) { return { text: 'Hata ile bitti', raw: '' }; }
  for (const [re, words] of FAILS) { const m = re.exec(raw); if (m) { return { text: words(m), raw }; } }
  return { text: 'Hata ile bitti', raw };
}

/** The branch a folder is on, from its .git (no git run): '' detached or unreadable, null without git. */
function branchOf(dir) {
  try {
    let git = path.join(dir, '.git');
    if (fs.statSync(git).isFile()) { const m = /^gitdir: (.*)$/m.exec(fs.readFileSync(git, 'utf8')); if (!m) { return ''; } git = path.resolve(dir, m[1].trim()); }
    const m = /^ref: refs\/heads\/(.+)$/m.exec(fs.readFileSync(path.join(git, 'HEAD'), 'utf8'));
    return m ? m[1].trim().slice(0, 80) : '';
  } catch { return null; }
}
/** The folder chip's words: the branch, and that a job works in the folder itself (jobs have no worktrees). */
function folderWords(branch) {
  if (branch === null || branch === undefined) { return 'git yok'; }
  const b = !branch ? 'dal belirsiz' : /^(main|master|trunk)$/.test(branch) ? 'ana dal' : cut(branch, 30);
  return `${b}, worktree yok`;
}

const OTHERWISE = { ask: 'sorar', reject: 'reddeder', fail: 'çalışmayı bitirir' };
const SKIP_REASONS = [
  [/^missed/, 'uykuda'], [/^paused/, 'duraklatılmış'], [/^quota/, 'hesap dolu'], [/^overlap/, 'öncekisi sürüyordu'], [/^busy/, 'yer yoktu'],
  [/^runsPerDay/, 'günlük sınır'], [/^daily(Tokens|Cost)/, 'günlük sınır'], [/^jobs are turned off/, 'işler kapalı'], [/^invalid/, 'iş geçersiz'], [/^automatic approval/, 'onay bekliyor'],
];
const skipWord = (reason) => { for (const [re, w] of SKIP_REASONS) { if (re.test(String(reason || ''))) { return w; } } return 'atlandı'; };

/** Whether a scheduled run started late, after the computer woke (the scheduler's 90 s). */
const lateRun = (line) => line.trigger === 'schedule' && line.occurrence && line.start && line.start - line.occurrence > 90000;

/** A week-strip mark for a run line. */
function markOf(line, selected) {
  const at = line.start || line.queued || line.end || line.occurrence || 0;
  const base = { at, run: line.run };
  switch (line.outcome) {
    case 'running': return { ...base, k: 'live', t: 'çalışıyor' };
    case 'needsYou': return { ...base, k: 'you', t: selected ? hhmm(at) : '' };
    case 'queued': return { ...base, k: 'next', t: 'sırada' };
    case 'done': return { ...base, k: line.attended ? 'you' : 'ok', t: selected ? hhmm(at) : '' };
    case 'failed': return { ...base, k: 'bad', t: selected ? hhmm(at) : '' };
    case 'skipped': return { ...base, k: 'skip', t: skipWord(line.reason) };
    default: return { ...base, k: 'skip', t: selected ? 'durduruldu' : '' };
  }
}

/** The accounts as the jobs name them (their id), with the tool and a name for people. */
function accountInfo(accounts, toolName, id) {
  const a = accounts.find((x) => x.id === id);
  if (!a) { return { id, label: id || '', tool: '' }; }
  const tool = toolName(a.tool);
  const label = !a.label || /^default$/i.test(a.label) ? tool : `${tool} ${a.label}`;
  return { id, label: cut(label, 40), tool: TOOLS.includes(a.tool) ? a.tool : '' };
}

/**
 * Shapes what the hub said into what the page draws.
 * @param {{overview: object, history: object[], defs: Map<string, object>, records: Map<string, object>, permission: object|null, selected: string|null, now: number, accounts: object[], toolName: (t: string) => string, host?: string, branches?: Map<string, string|null>}} input
 */
function shape(input) {
  const { overview, now } = input;
  const accounts = input.accounts || [];
  const toolName = input.toolName || ((x) => x);
  const history = input.history || [];
  const defs = input.defs || new Map();
  const records = input.records || new Map();
  const ws = weekStart(now);
  const we = ws + 7 * DAY;
  const todayEnd = dayStart(now) + DAY;
  const jobs = (overview && overview.jobs) || [];
  const settings = (overview && overview.settings) || {};

  const list = jobs.map((j) => {
    const def = (defs.get(j.id) || {}).definition || {};
    const acc = accountInfo(accounts, toolName, j.account);
    const words = scheduleWords(def.schedule || null);
    const lastRun = history.find((l) => l.job === j.id && l.outcome !== 'skipped' && (l.end || l.start));
    let group;
    let side;
    const off = j.paused || !j.enabled || j.problems.length > 0;
    if (j.needsYou) { group = 'today'; side = { dot: 'wait', small: 'seni bekliyor' }; }
    else if (j.running.length) { group = 'today'; side = { big: 'şimdi', small: 'çalışıyor' }; }
    else if (off || !j.next) { group = 'manual'; side = off ? { paused: true } : { run: true }; }
    else if (j.next < todayEnd) { group = 'today'; side = { big: hhmm(j.next), small: inText(j.next, now) }; }
    else if (j.next < we) { group = 'week'; side = { big: DAYS[new Date(j.next).getDay()], small: hhmm(j.next) }; }
    else { const d = new Date(j.next); group = 'later'; side = { big: `${d.getDate()} ${MONTHS[d.getMonth()]}`, small: hhmm(j.next) }; }
    let sub = [j.folder ? path.basename(j.folder) : '', acc.label].filter(Boolean).join(' · ');
    if (j.problems.length) { sub = 'hatalı: dosyası geçersiz'; }
    else if (j.paused || !j.enabled) { sub = [j.folder ? path.basename(j.folder) : '', j.enabled ? 'duraklatıldı' : 'kapalı'].filter(Boolean).join(' · '); }
    else if (group === 'manual') { sub = [j.folder ? path.basename(j.folder) : '', 'elle', lastRun ? `son: ${agoText(lastRun.end || lastRun.start, now)}` : 'hiç çalışmadı'].filter(Boolean).join(' · '); }
    return { id: j.id, name: cut(j.name, 60), sub: cut(sub, 60), tool: acc.tool, group, side, next: j.next || null, paused: !!(j.paused || !j.enabled), invalid: j.problems.length > 0, needsYou: !!j.needsYou, running: j.running.length > 0, short: words.short };
  });
  const order = { today: 0, week: 1, later: 2, manual: 3 };
  const rank = (j) => (j.invalid ? 2 : j.paused ? 1 : 0);
  list.sort((a, b) => (order[a.group] - order[b.group]) || (b.needsYou - a.needsYou) || (b.running - a.running) || ((a.next || Infinity) - (b.next || Infinity)) || (rank(a) - rank(b)) || a.name.localeCompare(b.name, 'tr'));

  const selected = list.find((j) => j.id === input.selected) ? input.selected : (list[0] ? list[0].id : null);

  // The week: Monday to Sunday, a row per job, each run a mark; what is still to come from the schedule.
  const days = Array.from({ length: 7 }, (_, i) => { const at = new Date(ws); at.setDate(at.getDate() + i); const ms = at.getTime(); return { label: ms === dayStart(now) ? `BUGÜN ${at.getDate()}` : `${DAYS_UP[at.getDay()]} ${at.getDate()}`, today: ms === dayStart(now), at: ms }; });
  const dayOf = (ms) => days.findIndex((d, i) => ms >= d.at && ms < (days[i + 1] ? days[i + 1].at : we));
  const rows = list.filter((j) => !j.invalid).map((j) => {
    const sel = j.id === selected;
    const cells = days.map(() => []);
    for (const line of history) {
      if (line.job !== j.id) { continue; }
      const m = markOf(line, sel);
      const i = dayOf(m.at || 0);
      if (i >= 0) { cells[i].push(m); }
    }
    const def = (defs.get(j.id) || {}).definition;
    const s = jobs.find((x) => x.id === j.id);
    if (def && def.schedule && !j.paused && s && s.enabled) {
      let next = [];
      try { next = cron.next(def.schedule, now, 7 * MARKS * 4, { until: we, maxDays: 8 }); } catch { next = []; }
      let first = true;
      for (const at of next) {
        const i = dayOf(at);
        if (i < 0) { continue; }
        cells[i].push({ k: 'next', at, t: first && !j.running ? hhmm(at) : '' });
        first = false;
      }
    }
    return {
      id: j.id, name: j.name, sel,
      cells: cells.map((c) => {
        // Too many for one day: what waits for you or runs now stays, then the latest.
        const urgent = (m) => (m.k === 'you' || m.k === 'live' ? 0 : 1);
        const kept = c.slice().sort((a, b) => (urgent(a) - urgent(b)) || (b.at - a.at)).slice(0, MARKS);
        const shown = kept.sort((a, b) => a.at - b.at).map((m) => ({ k: m.k, run: m.run || null }));
        c.sort((a, b) => a.at - b.at);
        return { marks: shown, more: Math.max(0, c.length - MARKS), t: c.length === 1 ? c[0].t || '' : '' };
      }),
    };
  // As drawn, a job with nothing in the week (a launched one that did not run, a paused one) has no
  // row; the chosen one keeps its row.
  }).filter((r) => r.sel || r.cells.some((c) => c.marks.length));

  // The chosen job.
  let job = null;
  const j = jobs.find((x) => x.id === selected);
  if (j) {
    const got = defs.get(j.id) || {};
    const def = got.definition || {};
    const acc = accountInfo(accounts, toolName, j.account);
    const words = scheduleWords(def.schedule || null);
    const mine = history.filter((l) => l.job === j.id);
    const counted = mine.filter((l) => !['skipped', 'running', 'needsYou', 'queued'].includes(l.outcome));
    const okCount = counted.filter((l) => l.outcome === 'done').length;
    const perms = def.permissions || {};
    const limits = def.limits || {};
    const runs = mine.slice(0, RUNS_SHOWN).map((l) => {
      const rec = records.get(l.run) || {};
      const start = l.start || l.queued || l.end;
      const live = l.outcome === 'running' || l.outcome === 'needsYou';
      const fallback = rec.fallback || (l.account && j.account && l.account !== j.account && l.outcome !== 'skipped');
      let tag = ['idle', 'DURDURULDU'];
      let text = '';
      const reply = cut(String(rec.reply || '').split('\n').find((x) => x.trim()) || '', 140);
      if (l.outcome === 'needsYou') { tag = ['wait', 'SENİ BEKLİYOR']; text = input.permission && input.permission.run === l.run ? `İzin listesinde olmayan bir ${input.permission.toolKind === 'execute' ? 'komut' : 'şey'} istedi` : 'Bir izin bekliyor'; }
      else if (l.outcome === 'running') { tag = ['run', 'ÇALIŞIYOR']; text = 'Şu an çalışıyor'; }
      else if (l.outcome === 'queued') { tag = ['idle', 'SIRADA']; text = 'Boş yer bekliyor'; }
      else if (l.outcome === 'done' && fallback) {
        // The job's account had a zero balance (not a limit): said as such.
        const broke = (rec.tried || []).some((x) => x.startsWith(`${j.account}:`) && /balance 0/.test(x));
        tag = ['ember', 'YEDEK HESAP']; text = `${accountInfo(accounts, toolName, j.account).label} ${broke ? 'bakiyesi 0\'dı' : 'doluydu'} · ${accountInfo(accounts, toolName, l.account).label} ile çalıştı`;
      }
      else if (l.outcome === 'done' && lateRun(l)) { tag = ['idle', 'UYANINCA']; text = `Bilgisayar uykudaydı · ${hhmm(l.start)}'de uyanınca bir kez çalıştı`; }
      else if (l.outcome === 'done') { tag = ['run', 'SORUNSUZ']; text = reply || 'Bitti'; }
      let raw = '';
      // A balance failure says so and offers the way on (a free model, another account), never a bare HATA.
      const broke = l.outcome === 'failed' && isBalanceReason(l.reason);
      if (l.outcome === 'failed') { const f = failWords(l.reason); tag = broke ? ['err', 'BAKİYE'] : ['err', 'HATA']; text = f.text; raw = cut(f.raw, 500); }
      else if (l.outcome === 'skipped') { tag = ['idle', 'ATLANDI']; text = `Çalışmadı: ${skipWord(l.reason)}`; }
      else if (l.outcome === 'cancelled') { tag = ['idle', 'DURDURULDU']; text = cut(l.reason ? `Durduruldu (${String(l.reason).replace(/^by /, '')})` : 'Durduruldu', 140); }
      const took = l.outcome === 'skipped' ? '–' : live ? `${duration(now - (l.start || now)) || '1 sn'} · ${l.outcome === 'needsYou' ? 'durdu' : 'sürüyor'}` : duration((l.end || 0) - (l.start || 0)) || '–';
      return {
        run: l.run, when: whenText(start, now), tag, text, raw, took, tokens: l.outcome === 'skipped' ? '–' : tokensText(l.tokens || rec.tokens || 0), cost: money(l.cost || rec.cost), live, you: l.outcome === 'needsYou',
        canOpen: l.outcome !== 'skipped' && l.outcome !== 'queued',
        ...(broke ? { balance: true } : {}),
      };
    });
    const permission = input.permission && mine.some((l) => l.run === input.permission.run && l.outcome === 'needsYou') ? input.permission : null;
    const always = permission && permission.options.some((o) => o.kind === 'allow_once') ? alwaysRule(permission, j.folder) : null;
    // What its runs asked for: the waiting card's command, then the recent runs' cards.
    const asked = [];
    if (permission && permission.toolKind === 'execute' && permission.detail) { asked.push(String(permission.detail)); }
    for (const l of mine.slice(0, RUNS_SHOWN)) { asked.push(...((records.get(l.run) || {}).asked || [])); }
    const branches = input.branches || new Map();
    job = {
      id: j.id, name: cut(j.name, 80), paused: !!(j.paused || !j.enabled), enabled: j.enabled, invalid: j.problems.length > 0, problems: j.problems.slice(0, 3).map((p) => cut(p, 200)),
      running: j.running.map((r) => r.run), needsYou: j.needsYou,
      chips: {
        when: { b: words.short, s: words.zone },
        account: { b: acc.label, s: cut(def.model || '', 30), tool: acc.tool },
        folder: { b: j.folder ? path.basename(j.folder) : '', s: j.folder ? folderWords(branches.get(j.folder)) : '', full: cut(j.folder, 200) },
        count: { b: String(counted.length), s: counted.length ? `çalışma · %${Math.round((okCount * 100) / counted.length)} sorunsuz` : 'çalışma' },
      },
      prompt: def.prompt ? cut(def.prompt, 1200) : def.promptFile ? `Dosyadan: ${cut(def.promptFile, 200)}` : '',
      when: {
        long: words.long, zone: words.zone,
        nexts: (got.nextRuns || []).slice(0, 3).map(dayTime),
        missed: !def.schedule ? '' : def.missed === 'skip' ? 'atlar' : `${def.missedWithinHours ?? 12} sa içinde uyanınca 1 kez`,
        // Said only when it differs from the list's note (jobs run while Faustian is closed).
        closed: j.whenClosed ? '' : 'çalışmaz',
        machine: cut(input.host || os.hostname().replace(/\.local$/, ''), 40),
      },
      allow: allowWords(perms.allow || []).slice(0, 12).map((r) => cut(r, 40)),
      deny: (perms.deny || []).slice(0, 12).map((r) => cut(ruleWords(r), 40)),
      otherwise: OTHERWISE[perms.otherwise || 'ask'] || 'sorar',
      asks: (perms.otherwise || 'ask') === 'ask' && !j.autoApprove ? asksAbout(perms, asked, j.folder).slice(0, 10) : [],
      auto: !!j.autoApprove, autoConfirmed: !!j.autoConfirmed,
      limits: [
        ['Süre', `${limits.timeoutMinutes ?? 30} dk`],
        ['Tur', String(limits.maxTurns ?? 3)],
        // Tokens only when the job sets them: the default is high and rarely the limit that bites.
        ...(limits.maxTokens !== undefined ? [['Token', limits.maxTokens === null ? 'sınırsız' : tokensText(limits.maxTokens)]] : []),
        ['Maliyet', typeof limits.maxCost === 'number' ? (Number.isInteger(limits.maxCost) ? `$${limits.maxCost}` : money({ amount: limits.maxCost, currency: 'USD' })) : 'sınırsız'],
        ['Günde en çok', `${limits.runsPerDay ?? 4} çalışma`],
        ['Hesapta en az kalmalı', `%${limits.minQuotaLeft ?? settings.minQuotaLeft ?? 25}`],
      ],
      fallbacks: [acc, ...(def.fallbackAccounts || []).slice(0, 5).map((id) => accountInfo(accounts, toolName, id))].map((a) => ({ label: a.label, tool: a.tool })),
      runs,
      permission: permission ? {
        run: permission.run, title: cut(permission.title, 200), wants: WANTS[permission.toolKind] || 'İzin istiyor',
        options: permission.options.filter((o) => o.kind === 'allow_once' || o.kind === 'reject_once').map((o) => ({ id: o.id, kind: o.kind })),
        // "Hep izin ver": the rule it adds to the job, in words for the button's hint.
        always: always ? { words: cut(ruleWords(always).replace(/\s+\*$/, ''), 80) } : null,
      } : null,
    };
  }

  const alarm = (overview && overview.alarm) || {};
  const note = [
    !settings.enabled ? 'İşler kapalı: hiçbiri zamanında çalışmaz.' : alarm.note ? 'Faustian kapalıyken çalışmaz: arka plan saati kurulu değil.' : 'Faustian kapalıyken de zamanında çalışır.',
    settings.agentsMayRun ? 'Ajanlar iş çalıştırabilir, iş kuramaz ve değiştiremez.' : 'Ajanlar iş çalıştıramaz, kuramaz ve değiştiremez.',
  ].join(' ');
  return {
    ready: true, pausedAll: !!(overview && overview.pausedAll), note,
    groups: [['today', 'Bugün'], ['week', 'Bu hafta'], ['later', 'Daha sonra'], ['manual', 'Elle çalışan · duraklatılmış']].map(([id, label]) => ({ id, label, jobs: list.filter((x) => x.group === id) })).filter((g) => g.jobs.length),
    selected, days: days.map((d) => ({ label: d.label, today: d.today })), rows, job,
  };
}

/** Checks a message from the page: a known op with the fields it needs, nothing else. */
function check(msg, known) {
  if (!msg || typeof msg !== 'object' || typeof msg.op !== 'string') { return null; }
  const job = typeof msg.job === 'string' && ID.test(msg.job) && known.jobs.has(msg.job) ? msg.job : null;
  const run = typeof msg.run === 'string' && RUN_ID.test(msg.run) && known.runs.has(msg.run) ? msg.run : null;
  switch (msg.op) {
    case 'select': case 'run': case 'pause': case 'resume': case 'edit': case 'delete': return job ? { op: msg.op, job } : null;
    case 'new': case 'refresh': case 'resumeAll': return { op: msg.op };
    case 'openRun': case 'cancel': return run ? { op: msg.op, run } : null;
    // After a balance failure: the job once more on a free model, or with another account picked in the editor.
    case 'runFree': case 'runOther': return job ? { op: msg.op, job } : null;
    case 'decide': {
      const p = known.permission;
      if (!run || !p || p.run !== run || typeof msg.option !== 'string') { return null; }
      const option = p.options.find((o) => o.id === msg.option && (o.kind === 'allow_once' || o.kind === 'reject_once'));
      return option ? { op: 'decide', run, item: p.id, option: option.id } : null;
    }
    case 'always': {
      // "Hep izin ver": the rule is the extension's own (alwaysRule), never the page's.
      const p = known.permission;
      if (!run || !p || p.run !== run || !p.job || !p.rule) { return null; }
      const option = p.options.find((o) => o.kind === 'allow_once');
      return option ? { op: 'always', run, job: p.job, item: p.id, option: option.id, rule: p.rule } : null;
    }
    default: return null;
  }
}

/**
 * Registers İşler with the shell.
 * @param {import('../window').Shell} shell
 * @param {{ request: (op: string, args?: object, timeout?: number) => Promise<{ok: boolean, data?: any, error?: string}>, onChange: (fn: () => void) => void, accounts: () => object[], toolName: (t: string) => string, command: (id: string, ...args: any[]) => any, answer: (run: string, item: string, option: string) => Promise<{ok: boolean, error?: string}>, warn: (text: string) => void, log: (what: string, data?: object) => void }} deps
 */
function register(shell, deps) {
  let cache = null;
  let fetchedAt = 0;
  let fetching = null;
  let again = false;
  let selected = null;
  /** Ended runs' records do not change: kept by run id. */
  const records = new Map();
  const known = { jobs: new Set(), runs: new Set(), permission: null };

  async function fetchAll() {
    const overview = await deps.request('jobs.overview', {}, 15000);
    if (!overview.ok) { cache = { ready: true, error: overview.error || 'İşlere ulaşılamadı', groups: [], rows: [], days: [], job: null }; return; }
    const ids = overview.data.jobs.map((j) => j.id);
    const [history, ...gets] = await Promise.all([deps.request('jobs.history', { limit: 200 }, 15000), ...ids.map((id) => deps.request('jobs.get', { job: id }, 15000))]);
    const lines = history.ok ? history.data : [];
    const defs = new Map();
    ids.forEach((id, i) => { if (gets[i] && gets[i].ok) { defs.set(id, gets[i].data); } });
    const sel = ids.includes(selected) ? selected : null;
    const pick = sel || (shape({ overview: overview.data, history: lines, defs, now: Date.now(), accounts: deps.accounts(), toolName: deps.toolName }).selected);
    // The chosen job's runs: their records (reply, fallback), and the question of one that waits.
    let permission = null;
    const mine = lines.filter((l) => l.job === pick).slice(0, RUNS_SHOWN);
    await Promise.all(mine.map(async (l) => {
      const live = l.outcome === 'running' || l.outcome === 'needsYou';
      if (!live && (records.has(l.run) || l.outcome === 'skipped' || l.outcome === 'queued')) { return; }
      const r = await deps.request('runs.get', { run: l.run, ...(l.outcome === 'needsYou' ? { transcript: true, limit: 1 } : {}) }, 15000);
      if (!r.ok) { return; }
      const { transcript, ...rec } = r.data;
      // The commands its cards asked a person about (not the ones its rules answered).
      const asked = (Array.isArray(rec.decisions) ? rec.decisions : []).filter((x) => x && x.by !== 'policy' && typeof x.what === 'string' && x.what.startsWith('execute: ')).map((x) => x.what.slice(9, 309));
      if (!live) { records.set(l.run, { reply: rec.reply || '', fallback: !!rec.fallback, tried: Array.isArray(rec.tried) ? rec.tried.slice(0, 6).map(String) : [], tokens: rec.tokens, cost: rec.cost, asked }); }
      if (transcript && transcript.permission && Array.isArray(transcript.permission.options)) { permission = { run: l.run, ...transcript.permission }; }
    }));
    const summary = overview.data.jobs.find((j) => j.id === pick);
    if (permission && summary) { permission.job = pick; permission.rule = alwaysRule(permission, summary.folder); }
    const branches = new Map();
    if (summary && summary.folder) { branches.set(summary.folder, branchOf(summary.folder)); }
    known.jobs = new Set(ids);
    known.runs = new Set(lines.map((l) => l.run));
    known.permission = permission;
    cache = shape({ overview: overview.data, history: lines, defs, records, permission, selected: pick, now: Date.now(), accounts: deps.accounts(), toolName: deps.toolName, branches });
    selected = cache.selected;
  }

  function load() {
    if (fetching) { again = true; return fetching; }
    fetching = fetchAll()
      .catch((err) => { deps.log('isler data failed', { error: String(err && err.message || err) }); })
      .finally(() => {
        fetching = null;
        fetchedAt = Date.now();
        if (again) { again = false; load(); return; }
        if (shell.area === 'isler') { shell.refresh(); }
      });
    return fetching;
  }

  deps.onChange(() => { fetchedAt = 0; if (shell.area === 'isler') { load(); } });
  // Times move ("4 sa sonra", a run's length): redrawn every half minute while İşler is shown.
  const timer = setInterval(() => { if (shell.area === 'isler' && shell.panel) { load(); } }, 30000);
  if (timer.unref) { timer.unref(); }

  /** Opens something of the editor's (a run's tab, a job's file): that is Kod, where tabs are. */
  async function inKod(fn) { await shell.setArea('kod'); return fn(); }

  async function onMessage(raw) {
    const m = check(raw, known);
    if (!m) { deps.log('isler message dropped', { op: raw && typeof raw.op === 'string' ? raw.op.slice(0, 20) : typeof raw }); return; }
    const jobArg = () => { const j = cache && cache.groups.flatMap((g) => g.jobs).find((x) => x.id === m.job); return { job: { id: m.job, name: j ? j.name : m.job } }; };
    switch (m.op) {
      case 'select': selected = m.job; fetchedAt = 0; load(); return;
      case 'refresh': fetchedAt = 0; load(); return;
      case 'run': await deps.command('faustian.jobs.run', jobArg()); break;
      case 'pause': await deps.command('faustian.jobs.pause', jobArg()); break;
      case 'resume': await deps.command('faustian.jobs.resume', jobArg()); break;
      case 'resumeAll': await deps.command('faustian.jobs.resumeAll'); break;
      case 'edit': await inKod(() => deps.command('faustian.jobs.edit', jobArg())); return;
      case 'new': await deps.command('faustian.jobs.new'); break;
      // Sil asks first (the jobs command's own question); Durdur ends a run that is going.
      case 'delete': await deps.command('faustian.jobs.delete', jobArg()); break;
      case 'cancel': await deps.command('faustian.jobs.cancelRun', { run: { run: m.run } }); break;
      case 'openRun': await inKod(() => deps.command('faustian.jobs.openRun', { run: { run: m.run } })); return;
      case 'runFree': case 'runOther': if (deps.runAgain) { await deps.runAgain({ job: m.job, name: jobArg().job.name }, m.op === 'runFree'); } break;
      case 'decide': {
        const r = await deps.answer(m.run, m.item, m.option);
        if (!r.ok) { deps.warn(r.error || 'İzin cevabı gitmedi'); }
        break;
      }
      case 'always': {
        // The job's own allow list gets the rule (later runs do this without asking); this card is
        // answered "allow once", as a job's cards always are: never the agent's own "always".
        const got = await deps.request('jobs.get', { job: m.job }, 15000);
        if (!got.ok) { deps.warn(got.error || 'İş okunamadı'); break; }
        const allow = ((got.data.definition || {}).permissions || {}).allow || [];
        if (!allow.includes(m.rule)) {
          const saved = await deps.request('jobs.update', { job: m.job, changes: { permissions: { allow: [...allow, m.rule] } } }, 15000);
          if (!saved.ok) { deps.warn(saved.error || 'İzin işe yazılamadı'); break; }
          deps.log('isler always allowed', { job: m.job, rule: m.rule });
        }
        const r = await deps.answer(m.run, m.item, m.option);
        if (!r.ok) { deps.warn(r.error || 'İzin cevabı gitmedi'); }
        break;
      }
      default: return;
    }
    fetchedAt = 0;
    load();
  }

  shell.registerArea('isler', {
    data: () => {
      if (!cache || Date.now() - fetchedAt > 15000) { load(); }
      return cache || { ready: false };
    },
    onMessage: (msg) => { onMessage(msg).catch((err) => deps.log('isler action failed', { error: String(err && err.message || err) })); },
  });
  return { load, onMessage, state: () => ({ cache, selected, known }) };
}

module.exports = { register, shape, check, scheduleWords, ruleWords, allowWords, asksAbout, alwaysRule, failWords, folderWords, whenText, weekStart };
