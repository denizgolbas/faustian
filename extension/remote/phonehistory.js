// The phone's Geçmiş (history) screen: what each account spent per day over the last days, read
// from the token log (~/.faustian/usage/<month>.jsonl, see tokenlog.js) by the hub itself, so no
// window has to be open. Only sums leave the computer: no prompt, title, folder or email.
const fs = require('fs');
const path = require('path');

const DAY = 86400000;
/** The spans the phone offers: today, the last 7 days, the last 30 days. */
const SPANS = [1, 7, 30];

/** A local date as 'YYYY-MM-DD'. */
const dayOf = (t) => { const d = new Date(t); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
const monthFile = (t) => { const d = new Date(t); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}.jsonl`; };

/** The log's lines of the months that hold the span, oldest first; unreadable lines are skipped. */
function readLines(dir, from, now) {
  const names = new Set();
  for (let t = from; t <= now + DAY; t += DAY) { names.add(monthFile(Math.min(t, now))); }
  const rows = [];
  for (const name of [...names].sort()) {
    let text = '';
    try { text = fs.readFileSync(path.join(dir, name), 'utf8'); } catch { continue; }
    for (const line of text.split('\n')) {
      if (!line.trim()) { continue; }
      try { rows.push(JSON.parse(line)); } catch { /* a half-written line */ }
    }
  }
  return rows;
}

/**
 * Spending by day and account over the last `days` days (1, 7 or 30), today included.
 * @param {string} dir the token log's folder
 * @returns {{days: {day: string, accounts: {account: string, cost: number, tokens: number, turns: number}[]}[],
 *   accounts: {id: string, name: string, tool: string}[], total: {cost: number, tokens: number, turns: number, chats: number}}}
 */
function history(dir, days, now = Date.now()) {
  const span = SPANS.includes(Number(days)) ? Number(days) : 7;
  const start = new Date(now);
  start.setHours(0, 0, 0, 0);
  start.setDate(start.getDate() - (span - 1));
  const from = start.getTime();
  const keys = [];
  for (let i = 0; i < span; i++) { const d = new Date(from); d.setDate(d.getDate() + i); keys.push(dayOf(d.getTime())); }
  const byDay = new Map(keys.map((k) => [k, new Map()]));
  const names = new Map();
  const chats = new Set();
  const total = { cost: 0, tokens: 0, turns: 0, chats: 0 };
  for (const r of readLines(dir, from, now)) {
    const at = Date.parse(r && r.at);
    if (!Number.isFinite(at) || at < from || at > now || typeof r.account !== 'string' || !r.account) { continue; }
    const day = byDay.get(dayOf(at));
    if (!day) { continue; }
    const id = r.account.slice(0, 200);
    const a = day.get(id) || { account: id, cost: 0, tokens: 0, turns: 0 };
    // Costs are summed in dollars only: a turn in another currency adds its tokens, not its cost.
    const cost = r.cost && r.cost.currency === 'USD' && Number.isFinite(r.cost.amount) ? r.cost.amount : 0;
    const tokens = r.tokens && Number.isFinite(r.tokens.total) ? r.tokens.total : 0;
    a.cost += cost; a.tokens += tokens; a.turns++;
    day.set(id, a);
    total.cost += cost; total.tokens += tokens; total.turns++;
    if (r.chat) { chats.add(String(r.chat)); }
    names.set(id, { id, name: String(r.accountName || id).slice(0, 80), tool: String(r.tool || '').slice(0, 30) });
  }
  total.chats = chats.size;
  const round = (v) => Math.round(v * 100) / 100;
  total.cost = round(total.cost);
  return {
    span,
    days: keys.map((k) => ({ day: k, accounts: [...byDay.get(k).values()].map((a) => ({ ...a, cost: round(a.cost) })) })),
    accounts: [...names.values()],
    total,
  };
}

module.exports = { history, SPANS };
