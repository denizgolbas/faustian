// The token log: one line per finished agent turn, kept for good under ~/.faustian/usage.
// Files are only ever appended to, one per month (2026-12.jsonl …); Faustian never shortens,
// moves or deletes them, and removing an account leaves its lines in place.
const fs = require('fs');
const path = require('path');
const os = require('os');

const DIR = path.join(os.homedir(), '.faustian', 'usage');
const { UsageDb } = require('./usagedb');
/** The SQLite copy of the log (see usagedb.js). */
const db = new UsageDb(DIR);

/**
 * Token counts of one turn. The split by model (`_meta.quota.model_usage`) is used when the agent
 * sends it: for Claude it covers every call of the turn, subagents included, while `usage` is the
 * main agent alone. The counts per model are kept too, and `main` is the main agent's total.
 * @param {object|null|undefined} usage The `usage` of the prompt response.
 * @param {object|null} [quota] The `_meta.quota` of the prompt response.
 */
function tokensOf(usage, quota) {
  const main = countsOf(usage);
  const models = quota && Array.isArray(quota.model_usage) ? quota.model_usage.filter((m) => m && m.token_count) : [];
  if (!models.length) { return main; }
  const tokens = { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, thought: 0, total: 0, models: {} };
  for (const m of models) {
    const c = countsOf(m.token_count) || {};
    for (const k of ['input', 'output', 'cacheRead', 'cacheWrite', 'thought', 'total']) { tokens[k] += c[k] || 0; }
    tokens.models[m.model || '?'] = (tokens.models[m.model || '?'] || 0) + (c.total || 0);
  }
  // A split that adds up to less than the main agent alone is not trusted.
  if (main && main.total > tokens.total) { return main; }
  if (main) { tokens.main = main.total; }
  return tokens;
}

/** Token counts under common names; agents report them in slightly different shapes. */
function countsOf(usage) {
  if (!usage || typeof usage !== 'object') { return null; }
  const pick = (...keys) => { for (const k of keys) { if (Number.isFinite(usage[k])) { return usage[k]; } } return undefined; };
  const tokens = {
    input: pick('inputTokens', 'input_tokens'),
    output: pick('outputTokens', 'output_tokens'),
    cacheRead: pick('cachedReadTokens', 'cachedInputTokens', 'cache_read_input_tokens'),
    cacheWrite: pick('cachedWriteTokens', 'cacheWriteInputTokens', 'cache_creation_input_tokens'),
    thought: pick('thoughtTokens', 'reasoningOutputTokens'),
    total: pick('totalTokens', 'total_tokens'),
  };
  for (const k of Object.keys(tokens)) { if (tokens[k] === undefined) { delete tokens[k]; } }
  if (tokens.total === undefined && Object.keys(tokens).length) {
    tokens.total = (tokens.input || 0) + (tokens.output || 0) + (tokens.cacheRead || 0) + (tokens.cacheWrite || 0);
  }
  return Object.keys(tokens).length ? tokens : null;
}

/**
 * The week a moment falls in, by the ISO calendar (weeks start on Monday): "2026-W50".
 * @param {Date} d
 */
function weekOf(d) {
  const day = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()));
  const weekday = day.getUTCDay() || 7;
  day.setUTCDate(day.getUTCDate() + 4 - weekday);
  const yearStart = new Date(Date.UTC(day.getUTCFullYear(), 0, 1));
  return `${day.getUTCFullYear()}-W${String(Math.ceil(((day - yearStart) / 86400000 + 1) / 7)).padStart(2, '0')}`;
}

/** The month a moment falls in: "2026-12". */
const monthOf = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`;

/**
 * Appends one turn to this month's file. Never throws: a full disk must not break a chat.
 * @param {object} entry What to keep: when, which account, which tab, the tokens and the cost.
 */
function record(entry) {
  try {
    fs.mkdirSync(DIR, { recursive: true, mode: 0o700 });
    const at = new Date(entry.at || Date.now());
    // Each line says its week and month, so the files can be grouped by either without a calendar.
    const line = { ...entry, at: at.toISOString(), week: weekOf(at), month: monthOf(at) };
    fs.appendFileSync(path.join(DIR, `${monthOf(at)}.jsonl`), JSON.stringify(line) + '\n', { mode: 0o600 });
    db.addTurn(line, ownerOf(line));
  } catch { /* the log must never get in the way */ }
}

/** Every recorded turn, oldest first; lines that cannot be read are skipped. */
function readAll() {
  let files = [];
  try { files = fs.readdirSync(DIR).filter((f) => /^\d{4}-\d{2}\.jsonl$/.test(f)).sort(); } catch { return []; }
  const rows = [];
  for (const file of files) {
    for (const line of fs.readFileSync(path.join(DIR, file), 'utf8').split('\n')) {
      if (!line.trim()) { continue; }
      try { rows.push(JSON.parse(line)); } catch { /* a half-written line */ }
    }
  }
  return rows;
}

/** Rows of the files read so far, by file name, with the size they had: a file is read again only when it grew. */
const cache = new Map();

/**
 * Tokens each account used in Faustian over the last 5 hours and the last 7 days: only what ran
 * here, whoever else uses the same account elsewhere. Reads this month's and last month's files.
 * @returns {Map<string, {h5: number, d7: number, turns: number}>} Account id → totals.
 */
function recentTotals(now = Date.now(), aliases = {}) {
  const totals = new Map();
  const months = [new Date(now), new Date(now - 7 * 86400000)].map((d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}.jsonl`);
  for (const name of new Set(months)) {
    const file = path.join(DIR, name);
    let size = -1;
    try { size = fs.statSync(file).size; } catch { continue; }
    if (cache.get(name)?.size !== size) {
      const rows = [];
      for (const line of fs.readFileSync(file, 'utf8').split('\n')) {
        if (!line.trim()) { continue; }
        try { const r = JSON.parse(line); if (r.tokens) { rows.push({ account: r.account, identity: r.identity, at: Date.parse(r.at), total: r.tokens.total || 0 }); } } catch { /* a half-written line */ }
      }
      cache.set(name, { size, rows });
    }
    for (const r of cache.get(name).rows) {
      const age = now - r.at;
      if (age > 7 * 86400000 || age < 0) { continue; }
      const owner = ownerOf(r, aliases);
      const t = totals.get(owner) || { h5: 0, d7: 0, turns: 0 };
      t.d7 += r.total;
      t.turns++;
      if (age <= 5 * 3600000) { t.h5 += r.total; }
      totals.set(owner, t);
    }
  }
  return totals;
}

/**
 * What each chat used in Faustian, from the whole log: turns, tokens, output tokens and the model
 * and tab title it had last.
 * @returns {Map<string, {turns: number, total: number, output: number, counted: number, model: string|null, tab: string}>}
 */
function byChat() {
  const chats = new Map();
  for (const r of readAll()) {
    if (!r.chat) { continue; }
    const c = chats.get(r.chat) || { turns: 0, total: 0, output: 0, counted: 0, sub: 0, model: null, tab: '' };
    c.turns++;
    if (r.tokens) { c.counted++; c.total += r.tokens.total || 0; c.output += r.tokens.output || 0; c.sub += subOf(r); }
    c.model = r.model || c.model;
    c.tab = r.tab || c.tab;
    chats.set(r.chat, c);
  }
  return chats;
}

/**
 * Whose use a log line is: the signed-in account behind it (tool + the provider's account id), so
 * a card removed and added again, or two cards signed in to one account, count as one. Lines
 * written without it (older ones, or before the account was read) go by the card, through
 * `aliases` (card id → its current owner) when given.
 * @param {object} r A log line.
 * @param {Record<string, string>} [aliases]
 */
const ownerOf = (r, aliases = {}) => r.identity || aliases[r.account] || r.account;

/** Tokens a turn spent in subagents: its total beyond the main agent's, when the agent told them apart. */
const subOf = (r) => (r.tokens && Number.isFinite(r.tokens.main) ? Math.max(0, (r.tokens.total || 0) - r.tokens.main) : 0);

/** An empty tally of turns, tokens and cost. */
const tally = () => ({ turns: 0, counted: 0, total: 0, input: 0, output: 0, cacheRead: 0, cacheWrite: 0, sub: 0, cost: {} });

/** Adds one logged turn to a tally. */
function add(t, r) {
  t.turns++;
  if (r.tokens) {
    t.counted++;
    for (const k of ['total', 'input', 'output', 'cacheRead', 'cacheWrite']) { t[k] += r.tokens[k] || 0; }
    t.sub += subOf(r);
  }
  if (r.cost && Number.isFinite(r.cost.amount)) { t.cost[r.cost.currency] = (t.cost[r.cost.currency] || 0) + r.cost.amount; }
}

/**
 * Spending statistics from the whole log: totals for this and last week, this and last month and
 * all time; the last 8 weeks and 6 months split by account; each account's totals; the chats that
 * used the most this month.
 * @param {Date} [now]
 */
function stats(now = new Date(), aliases = {}) {
  const rows = readAll();
  const lastWeekDay = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 7);
  const lastMonthDay = new Date(now.getFullYear(), now.getMonth() - 1, 1);
  const keys = { week: weekOf(now), lastWeek: weekOf(lastWeekDay), month: monthOf(now), lastMonth: monthOf(lastMonthDay) };
  const totals = { week: tally(), lastWeek: tally(), lastWeekSoFar: tally(), month: tally(), lastMonth: tally(), lastMonthSoFar: tally(), all: tally() };
  // How far into this week and this month we are: last week and last month are compared over the same stretch.
  const thisMonday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - ((now.getDay() + 6) % 7));
  const intoWeek = now - thisMonday;
  const intoMonth = now - new Date(now.getFullYear(), now.getMonth(), 1);
  const lastMonday = new Date(thisMonday.getFullYear(), thisMonday.getMonth(), thisMonday.getDate() - 7);
  // The periods shown in the charts, oldest first, each with its first day.
  const weeks = [];
  for (let i = 7; i >= 0; i--) {
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 7 * i);
    const monday = new Date(d.getFullYear(), d.getMonth(), d.getDate() - ((d.getDay() + 6) % 7));
    weeks.push({ key: weekOf(d), start: monday.getTime(), total: tally(), byAccount: {} });
  }
  const months = [];
  for (let i = 5; i >= 0; i--) {
    const d = new Date(now.getFullYear(), now.getMonth() - i, 1);
    months.push({ key: monthOf(d), start: d.getTime(), total: tally(), byAccount: {} });
  }
  const accounts = {};
  const chats = new Map();
  for (const r of rows) {
    const at = new Date(r.at);
    const week = r.week || weekOf(at);
    const month = r.month || monthOf(at);
    add(totals.all, r);
    if (week === keys.week) { add(totals.week, r); }
    if (week === keys.lastWeek) { add(totals.lastWeek, r); if (at - lastMonday <= intoWeek) { add(totals.lastWeekSoFar, r); } }
    if (month === keys.month) { add(totals.month, r); }
    if (month === keys.lastMonth) { add(totals.lastMonth, r); if (at - lastMonthDay <= intoMonth) { add(totals.lastMonthSoFar, r); } }
    for (const [list, key] of [[weeks, week], [months, month]]) {
      const period = list.find((p) => p.key === key);
      if (!period) { continue; }
      add(period.total, r);
      add(period.byAccount[ownerOf(r, aliases)] || (period.byAccount[ownerOf(r, aliases)] = tally()), r);
    }
    const owner = ownerOf(r, aliases);
    const a = accounts[owner] || (accounts[owner] = { name: r.accountName, week: tally(), month: tally(), all: tally() });
    a.name = r.accountName || a.name;
    add(a.all, r);
    if (week === keys.week) { add(a.week, r); }
    if (month === keys.month) { add(a.month, r); }
    if (month === keys.month && r.chat) {
      const c = chats.get(r.chat) || { chat: r.chat, account: r.account, owner, tab: '', total: tally() };
      c.tab = r.tab || c.tab;
      add(c.total, r);
      chats.set(r.chat, c);
    }
  }
  const top = [...chats.values()].sort((x, y) => y.total.total - x.total.total).slice(0, 10);
  return { keys, totals, weeks, months, accounts, top, turns: rows.length, since: rows.length ? rows.reduce((min, r) => (r.at < min ? r.at : min), rows[0].at) : null };
}

/**
 * Brings the SQLite copy up to date with the log files (after it was deleted, or on first use).
 * @param {Record<string, string>} [aliases] Card id → owner, for lines written without an owner.
 * @returns {number} Turns added.
 */
function syncDb(aliases = {}) {
  return db.sync(readAll(), chatNotes().values(), (r) => r.owner || ownerOf(r, aliases));
}

/** Forgets what was read from the files, after they were changed from outside (a restored backup). */
function reload() {
  noted = null;
}

/** The chats noted so far (chat id + title), so each is written again only when its title changes. */
let noted = null;
const NOTES = () => path.join(DIR, 'chats.jsonl');

/**
 * Keeps what a chat was about next to the token log: its title, first message, account and folder.
 * The report reads it from here, so it still has them after the tool's own chat files or the
 * account are deleted. Appended only; a chat is written again when its title changes.
 * @param {{chat: string, account: string, accountName: string, title: string, first: string, cwd: string}} info
 */
function noteChat(info) {
  if (!info.chat) { return; }
  if (!noted) { noted = new Set([...chatNotes().values()].map((n) => `${n.chat}\u0000${n.title}`)); }
  const key = `${info.chat}\u0000${info.title}`;
  if (noted.has(key)) { return; }
  noted.add(key);
  try {
    fs.mkdirSync(DIR, { recursive: true, mode: 0o700 });
    const note = { ...info, first: String(info.first || '').slice(0, 2000), at: new Date().toISOString() };
    fs.appendFileSync(NOTES(), JSON.stringify(note) + '\n', { mode: 0o600 });
    db.noteChat(note, info.owner || info.account);
  } catch { /* the log must never get in the way */ }
}

/** What was noted about each chat, the latest note winning (the first message of the earliest kept). */
function chatNotes() {
  const notes = new Map();
  let text = '';
  try { text = fs.readFileSync(NOTES(), 'utf8'); } catch { return notes; }
  for (const line of text.split('\n')) {
    if (!line.trim()) { continue; }
    try {
      const n = JSON.parse(line);
      const old = notes.get(n.chat);
      notes.set(n.chat, { ...old, ...n, first: (old && old.first) || n.first });
    } catch { /* a half-written line */ }
  }
  return notes;
}

module.exports = { DIR, tokensOf, record, readAll, recentTotals, byChat, stats, weekOf, monthOf, tally, add, noteChat, chatNotes, ownerOf, db, syncDb, reload };
