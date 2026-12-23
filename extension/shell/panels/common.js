// What the shell's panels (shell/panels/*.js) share: short safe texts, the accounts with their
// usage as the panels draw them, and the hour and day words of the drawings.
const path = require('path');
const balance = require('../../balance');

const HEX = /^#[0-9a-f]{6}$/i;
/** A text for the page: a string, cut. */
const str = (v, max = 120) => (typeof v === 'string' ? v : v == null ? '' : String(v)).slice(0, max);
const num = (v) => (typeof v === 'number' && Number.isFinite(v) ? v : null);
/**
 * When an access ends, for the page: null when it has no end (0 hours sets the latest time a Date
 * holds, 8.64e15, and whenExpired 'pairing' sets it once the time is up) or none was given.
 */
const endOf = (v) => (typeof v === 'number' && v > 0 && v < 8.64e15 ? v : null);
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
/** The tools the page has logos for (media/tools/*.svg and the frame's). */
const TOOLS = ['claude', 'codex', 'gemini', 'antigravity', 'grok', 'opencode', 'deepseek'];
const toolOf = (tool) => (TOOLS.includes(tool) ? tool : '');

/** A usage window's name as the drawings write it (8-hesaplar: "5 saat", "Haftalık", "Günlük"). */
const WINDOW_NAMES = { win5h: '5 saat', winWeek: 'Haftalık', win7d: 'Haftalık', weekly: 'Haftalık', winWeekOpus: 'Haftalık · Opus', winWeekSonnet: 'Haftalık · Sonnet', winDay: 'Günlük', daily: 'Günlük', winMonth: 'Bu ay' };
const WEEKLY = ['winWeek', 'win7d', 'weekly'];

/**
 * The accounts with their last read usage, as the panels draw them. `deps.accounts()` is the
 * extension's accountsState().accounts (status read from the tools); nothing secret goes on
 * (no e-mail, no folder).
 */
function accountRows(deps) {
  const toolName = (t) => (deps.toolName ? deps.toolName(t) : t);
  const sessions = deps.sessions ? deps.sessions() : [];
  return (deps.accounts() || []).slice(0, 24).map((a) => {
    const st = a.status || {};
    const windows = (Array.isArray(st.windows) ? st.windows : [])
      .filter((w) => w && num(Number(w.percent)) !== null)
      .map((w) => ({
        key: str(w.name, 30),
        name: str(`${WINDOW_NAMES[w.name] || str(w.name, 20)}${w.group ? ` · ${w.group}` : ''}`, 40),
        percent: clamp(Math.round(Number(w.percent)), 0, 100),
        resetsAt: num(w.resetsAt),
        weekly: WEEKLY.includes(w.name) && !w.group,
      }))
      .slice(0, 6);
    const used = windows.reduce((m, w) => Math.max(m, w.percent), 0);
    const full = windows.filter((w) => w.percent >= 100).sort((x, y) => (y.resetsAt || 0) - (x.resetsAt || 0))[0] || null;
    const agents = sessions.filter((s) => s.account && s.account.id === a.id);
    // A zero balance is information, not a block: the account stays ready, ranked after those with credit.
    const noCredit = balance.isEmpty(st);
    return {
      id: str(a.id, 80), tool: toolOf(a.tool), toolName: str(toolName(a.tool), 30), label: str(a.label, 40),
      noCredit, balance: noCredit ? str(balance.line(st, { lang: 'tr', tool: a.tool }), 80) : '',
      name: str(`${toolName(a.tool)} · ${a.label}`, 60),
      color: HEX.test(a.color || '') ? a.color.toLowerCase() : (deps.toolColor && HEX.test(deps.toolColor(a.tool) || '') ? deps.toolColor(a.tool) : ''),
      signedIn: st.auth === 'ok', plan: str(st.plan, 40), isDefault: !!a.isDefault, statusAt: num(st.updatedAt),
      windows, used, full: !!full, opens: full ? full.resetsAt : null,
      agents: agents.slice(0, 12).map((s) => ({ name: str(s.nickname, 40), running: s.state === 'running' || s.state === 'permission' })),
    };
  });
}

/** A folder's name for the page; the home folder is "serbest alan". */
function folderName(folder, home) {
  if (!folder) { return ''; }
  return folder === home ? '' : path.basename(folder);
}

const DAYS_SHORT = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];
const DAYS = ['Pazar', 'Pazartesi', 'Salı', 'Çarşamba', 'Perşembe', 'Cuma', 'Cumartesi'];
const hhmm = (ms) => { const d = new Date(ms); return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`; };
/** A moment ahead in the drawings' words: "14:30", "Per 07:00". */
function whenAhead(ms, now = Date.now()) {
  if (!ms) { return ''; }
  const d = new Date(ms);
  const today = new Date(now);
  const sameDay = d.toDateString() === today.toDateString();
  return sameDay ? hhmm(ms) : `${DAYS_SHORT[d.getDay()]} ${hhmm(ms)}`;
}
/** A moment past: "şimdi", "12 dk", "3 sa", "dün", "4 gün". */
function ago(ms, now = Date.now()) {
  if (!ms) { return ''; }
  const m = Math.max(0, Math.round((now - ms) / 60000));
  if (m < 1) { return 'şimdi'; }
  if (m < 60) { return `${m} dk`; }
  const h = Math.round(m / 60);
  if (h < 24) { return `${h} sa`; }
  const days = Math.round(h / 24);
  return days === 1 ? 'dün' : `${days} gün`;
}

module.exports = { HEX, str, num, endOf, clamp, TOOLS, toolOf, WINDOW_NAMES, WEEKLY, accountRows, folderName, DAYS, DAYS_SHORT, hhmm, whenAhead, ago };
