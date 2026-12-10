// The token log: one line per finished agent turn, kept for good under ~/.faustian/usage.
// Files are only ever appended to, one per month (2026-12.jsonl …); Faustian never shortens,
// moves or deletes them, and removing an account leaves its lines in place.
const fs = require('fs');
const path = require('path');
const os = require('os');

const DIR = path.join(os.homedir(), '.faustian', 'usage');

/**
 * Token counts of one turn under common names. Agents report them in slightly different shapes;
 * a count an agent does not report stays out.
 * @param {object|null|undefined} usage The `usage` of the prompt response.
 * @returns {{input?: number, output?: number, cacheRead?: number, cacheWrite?: number, thought?: number, total?: number}|null}
 */
function tokensOf(usage) {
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
 * Appends one turn to this month's file. Never throws: a full disk must not break a chat.
 * @param {object} entry What to keep: when, which account, which tab, the tokens and the cost.
 */
function record(entry) {
  try {
    fs.mkdirSync(DIR, { recursive: true, mode: 0o700 });
    const at = new Date(entry.at || Date.now());
    const month = `${at.getFullYear()}-${String(at.getMonth() + 1).padStart(2, '0')}`;
    fs.appendFileSync(path.join(DIR, `${month}.jsonl`), JSON.stringify({ ...entry, at: at.toISOString() }) + '\n', { mode: 0o600 });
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
function recentTotals(now = Date.now()) {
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
        try { const r = JSON.parse(line); if (r.tokens) { rows.push({ account: r.account, at: Date.parse(r.at), total: r.tokens.total || 0 }); } } catch { /* a half-written line */ }
      }
      cache.set(name, { size, rows });
    }
    for (const r of cache.get(name).rows) {
      const age = now - r.at;
      if (age > 7 * 86400000 || age < 0) { continue; }
      const t = totals.get(r.account) || { h5: 0, d7: 0, turns: 0 };
      t.d7 += r.total;
      t.turns++;
      if (age <= 5 * 3600000) { t.h5 += r.total; }
      totals.set(r.account, t);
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
    const c = chats.get(r.chat) || { turns: 0, total: 0, output: 0, counted: 0, model: null, tab: '' };
    c.turns++;
    if (r.tokens) { c.counted++; c.total += r.tokens.total || 0; c.output += r.tokens.output || 0; }
    c.model = r.model || c.model;
    c.tab = r.tab || c.tab;
    chats.set(r.chat, c);
  }
  return chats;
}

module.exports = { DIR, tokensOf, record, readAll, recentTotals, byChat };
