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

module.exports = { DIR, tokensOf, record, readAll };
