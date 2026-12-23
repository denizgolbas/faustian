// Hesaplar, the page under the top bar's account rings (docs/plans/redesign/8-hesaplar.html): every
// account with its usage windows, when the weekly window fills at this pace, adding an account and
// the accounts' colours. Faustian has no account groups, so the accounts are grouped by their tool.
const c = require('./common');

const DAY = 86400000;
const WEEK = 7 * DAY;
/** The tools an account can be added for (core/agents.js TOOLS), in the drawing's order. */
const ADDABLE = ['claude', 'codex', 'gemini', 'antigravity', 'opencode', 'grok'];

/**
 * The weekly window of an account as a line: from the window's start (0 %) to now, then on at the
 * same average pace until it fills or the window starts again. All in ms; the page draws it.
 */
function forecast(row, now = Date.now()) {
  const w = row.windows.find((x) => x.weekly) || null;
  if (!w || !w.resetsAt || w.resetsAt <= now) { return null; }
  const start = w.resetsAt - WEEK;
  if (start >= now) { return null; }
  const p = w.percent;
  const line = { id: row.id, name: row.name, color: row.color, percent: p, start, resetsAt: w.resetsAt, fillsAt: null, endPercent: p };
  if (p >= 100) { line.fillsAt = null; line.full = true; return line; }
  const rate = p / (now - start);
  const fillsAt = rate > 0 ? now + (100 - p) / rate : null;
  if (fillsAt && fillsAt < w.resetsAt) { line.fillsAt = Math.round(fillsAt); line.endPercent = 100; } else { line.endPercent = Math.min(100, Math.round(p + rate * (w.resetsAt - now))); }
  return line;
}

function register(shell, deps) {
  const toolName = (t) => (deps.toolName ? deps.toolName(t) : t) || t;
  const byId = (id) => (deps.loadAccounts ? deps.loadAccounts() : []).find((a) => a.id === id) || null;

  function data() {
    const now = Date.now();
    const rows = c.accountRows(deps);
    const ready = rows.filter((a) => a.signedIn && !a.full);
    const emptiest = ready.length > 1 ? ready.slice().sort((x, y) => x.used - y.used)[0].id : null;
    const sessions = deps.sessions ? deps.sessions() : [];
    const groups = [];
    for (const a of rows) {
      let g = groups.find((x) => x.tool === a.tool);
      if (!g) { g = { tool: a.tool, name: a.toolName, accounts: [] }; groups.push(g); }
      g.accounts.push({ ...a, emptiest: a.id === emptiest });
    }
    const lines = rows.map((a) => forecast(a, now)).filter(Boolean);
    const updated = rows.reduce((m, a) => Math.max(m, a.statusAt || 0), 0);
    return {
      now,
      counts: { accounts: rows.length, tools: groups.length, running: sessions.filter((s) => s.state === 'running' || s.state === 'permission').length, full: rows.filter((a) => a.full).length },
      groups: groups.map((g) => ({ ...g, agents: g.accounts.reduce((n, a) => n + a.agents.length, 0) })),
      lines,
      add: ADDABLE.map((t) => ({ tool: t, name: toolName(t) })),
      palette: ((deps.accountAction && deps.accountAction.palette) || []).filter((x) => c.HEX.test(x)).slice(0, 16),
      updated,
    };
  }

  shell.registerPanel('accounts', {
    data,
    opened() { if (deps.readUsage) { deps.readUsage(false); } },
    onMessage(m) {
      if (!m || typeof m !== 'object') { return; }
      const act = deps.accountAction || {};
      if (m.op === 'add') { if (ADDABLE.includes(m.tool) && act.add) { act.add(m.tool); } return; }
      if (m.op === 'refresh') { if (deps.readUsage) { deps.readUsage(true); } return; }
      const account = typeof m.id === 'string' ? byId(m.id) : null;
      if (!account) { return; }
      if (m.op === 'start') { shell.closeLayer(); if (deps.newChat) { deps.newChat(account); } return; }
      if (m.op === 'signIn') { if (act.signIn) { act.signIn(account); } return; }
      if (m.op === 'rename') { if (act.rename) { Promise.resolve(act.rename(account)).then(() => shell.refresh()); } return; }
      if (m.op === 'color' && typeof m.color === 'string' && c.HEX.test(m.color) && (act.palette || []).includes(m.color)) { if (act.color) { act.color(account, m.color); } shell.refresh(); }
    },
  });
}

module.exports = { register, forecast, ADDABLE };
