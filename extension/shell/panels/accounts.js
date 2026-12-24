// Hesaplar, the page under the top bar's account rings (docs/plans/redesign/8-hesaplar.html): every
// account with its usage windows, when the weekly window fills at this pace, adding an account and
// the accounts' colours, by account group (accounts.json's `group`, see accountgroups.js) with each
// group's rules: the order its accounts are tried in when one is full, and the models it used.
const c = require('./common');
const groups = require('../../accountgroups');
const rulesOf = require('../groups');

const DAY = 86400000;
const WEEK = 7 * DAY;
/**
 * The tools an account can be added for (core/agents.js TOOLS), in the drawing's order. DeepSeek is
 * its own card (an OpenCode data folder signed in to DeepSeek's API), never "OpenCode" instead.
 */
const ADDABLE = ['claude', 'codex', 'gemini', 'antigravity', 'opencode', 'deepseek', 'grok'];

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

/** The models each account used, newest first, from the token log; kept a minute. */
function modelsBy(deps) {
  const cache = modelsBy.cache;
  if (cache && cache.deps === deps && Date.now() - cache.at < 60000) { return cache.m; }
  const m = new Map();
  let rows = [];
  try { rows = deps.tokens ? deps.tokens() : []; } catch { rows = []; }
  for (let i = rows.length - 1; i >= 0; i--) {
    const r = rows[i];
    // "Default (recommended)" names no model.
    if (!r || typeof r.account !== 'string' || typeof r.model !== 'string' || !r.model || /^default\b/i.test(r.model)) { continue; }
    const list = m.get(r.account) || [];
    if (!list.includes(r.model) && list.length < 8) { list.push(r.model); }
    m.set(r.account, list);
  }
  modelsBy.cache = { deps, at: Date.now(), m };
  return m;
}

/** A model's name as people say it: "claude-opus-4-5-20251101" → "Opus 4.5"; others as written. */
function modelName(id) {
  const s = c.str(id, 60);
  const m = /^claude-(opus|sonnet|haiku|fable)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?$/i.exec(s);
  if (m) { return `${m[1][0].toUpperCase()}${m[1].slice(1).toLowerCase()} ${m[2]}${m[3] ? `.${m[3]}` : ''}`; }
  return s;
}

function register(shell, deps) {
  const toolName = (t) => (deps.toolName ? deps.toolName(t) : t) || t;
  const stored = () => (deps.loadAccounts ? deps.loadAccounts() : []);
  const byId = (id) => stored().find((a) => a.id === id) || null;
  const store = deps.context && deps.context.globalState;

  function data() {
    const now = Date.now();
    const rows = c.accountRows(deps);
    const saved = stored();
    const groupOf = (id) => groups.clean((saved.find((a) => a.id === id) || {}).group);
    const ready = rows.filter((a) => a.signedIn && !a.full);
    // A zero balance ranks after any account with credit (it still counts as ready).
    const emptiest = ready.length > 1 ? ready.slice().sort((x, y) => Number(x.noCredit) - Number(y.noCredit) || x.used - y.used)[0].id : null;
    const sessions = deps.sessions ? deps.sessions() : [];
    const models = modelsBy(deps);
    const rules = rulesOf.read(store);
    const names = groups.names(saved).slice(0, 12);
    const card = (a) => ({ ...a, emptiest: a.id === emptiest, models: (models.get(a.id) || []).slice(0, 3).map(modelName), defaultModel: c.str((saved.find((x) => x.id === a.id) || {}).defaultModel || '', 80), logo: require('../../vendors').logoFor(a.tool, (saved.find((x) => x.id === a.id) || {}).defaultModel || '') });
    const list = names.map((name) => {
      const order = rulesOf.ordered(saved, name, rules).map((s) => rows.find((r) => r.id === s.id)).filter(Boolean);
      const accounts = rows.filter((a) => groups.same(groupOf(a.id), name)).map(card);
      const used = [...new Set(accounts.flatMap((a) => (models.get(a.id) || []).map(modelName)))].slice(0, 16);
      return {
        name, key: groups.key(name), accounts, agents: accounts.reduce((n, a) => n + a.agents.length, 0), models: used,
        order: order.map((a) => ({ id: a.id, name: a.name, tool: a.tool, model: modelName((models.get(a.id) || [])[0] || ''), full: a.full, signedIn: a.signedIn })),
      };
    });
    const loose = rows.filter((a) => !groupOf(a.id)).map(card);
    const lines = rows.map((a) => forecast(a, now)).filter(Boolean);
    const updated = rows.reduce((m, a) => Math.max(m, a.statusAt || 0), 0);
    return {
      now,
      counts: { accounts: rows.length, groups: names.length, running: sessions.filter((s) => s.state === 'running' || s.state === 'permission').length, full: rows.filter((a) => a.full).length },
      groups: list,
      loose,
      switchOnFull: rules.switchOnFull,
      lines,
      add: ADDABLE.map((t) => ({ tool: t, name: toolName(t) })),
      palette: ((deps.accountAction && deps.accountAction.palette) || []).filter((x) => c.HEX.test(x)).slice(0, 16),
      updated,
    };
  }

  /** A group named by the page: one in use (as written there), '' for none; null for anything else. */
  const knownGroup = (name) => {
    if (name === '') { return ''; }
    if (typeof name !== 'string' || name.length > 40) { return null; }
    return groups.names(stored()).find((g) => groups.same(g, name)) || null;
  };

  shell.registerPanel('accounts', {
    data,
    opened() { if (deps.readUsage) { deps.readUsage(false); } },
    onMessage(m) {
      if (!m || typeof m !== 'object') { return; }
      const act = deps.accountAction || {};
      // What changes the list (adding, signing in, renaming, removing) asks in the editor's boxes and
      // dialogs: the page is drawn again as soon as it is done, not at the next tick.
      const after = (run) => { Promise.resolve(run).catch((err) => deps.log('shell accounts action failed', { op: m.op, error: String(err && err.message || err) })).finally(() => shell.refresh()); };
      if (m.op === 'add') { if (ADDABLE.includes(m.tool) && act.add) { after(act.add(m.tool)); } return; }
      if (m.op === 'refresh') { if (deps.readUsage) { deps.readUsage(true); } return; }
      if (m.op === 'switch' && typeof m.on === 'boolean') { const r = rulesOf.read(store); rulesOf.write(store, { ...r, switchOnFull: m.on }).then(() => shell.refresh()); return; }
      if (m.op === 'order' && Array.isArray(m.ids) && m.ids.length <= 50) {
        const group = knownGroup(m.group);
        if (!group) { return; }
        const mine = stored().filter((a) => groups.same(a, group)).map((a) => a.id);
        const ids = m.ids.filter((id, i) => typeof id === 'string' && mine.includes(id) && m.ids.indexOf(id) === i);
        if (ids.length !== mine.length) { return; }
        const r = rulesOf.read(store);
        rulesOf.write(store, { ...r, order: { ...r.order, [groups.key(group)]: ids } }).then(() => shell.refresh());
        return;
      }
      const account = typeof m.id === 'string' ? byId(m.id) : null;
      if (!account) { return; }
      if (m.op === 'start') { shell.closeLayer(); if (deps.newChat) { deps.newChat(account); } return; }
      if (m.op === 'signIn') { if (act.signIn) { after(act.signIn(account)); } return; }
      if (m.op === 'rename') { if (act.rename) { after(act.rename(account)); } return; }
      if (m.op === 'defaultModel') { if (act.defaultModel) { after(act.defaultModel(account)); } return; }
      // The editor asks to confirm, as the classic Accounts list does; an account with open chats stays.
      if (m.op === 'remove') { if (act.remove) { after(act.remove(account)); } return; }
      if (m.op === 'group') { const g = knownGroup(m.group); if (g !== null && act.group) { act.group(account, g); shell.refresh(); } return; }
      if (m.op === 'newGroup') {
        // A new group's name is typed in the editor's box, never taken from the page.
        const vscode = require('vscode');
        Promise.resolve(vscode.window.showInputBox({ prompt: `${account.label} için yeni grubun adı`, placeHolder: 'Örneğin İş, Kişisel, bir müşterinin adı', validateInput: (v) => (groups.clean(v) ? null : 'Bir ad yaz') }))
          .then((name) => { if (name !== undefined && groups.clean(name) && act.group) { act.group(account, name); } shell.refresh(); });
        return;
      }
      if (m.op === 'color' && typeof m.color === 'string' && c.HEX.test(m.color) && (act.palette || []).includes(m.color)) { if (act.color) { act.color(account, m.color); } shell.refresh(); }
    },
  });
}

module.exports = { register, forecast, modelName, ADDABLE };
