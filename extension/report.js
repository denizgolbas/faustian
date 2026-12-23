// Usage reports: the token log for chosen accounts and dates, as a PDF with charts or as an Excel
// workbook. The PDF is a printable page turned into PDF by a Chromium-family browser on this
// computer; without one, the page opens in the default browser to be printed from there.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFile } = require('child_process');
const tokenlog = require('./tokenlog');
const { workbook } = require('./xlsx');
const groups = require('./accountgroups');

const DAY = 86400000;
/** A YYYY-MM-DD key for a local date. */
const dayKey = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const parseDay = (key) => { const [y, m, d] = key.split('-').map(Number); return new Date(y, m - 1, d); };

/**
 * Gathers what a report shows.
 * @param {{from: string, to: string, accounts: string[], topics: boolean}} filter Dates are local
 *   calendar days, both included.
 * @param {{accounts: {id: string, name: string, color: string}[], chat: (id: string) => ({title: string, cwd: string}|null), first: (account: string, chat: string) => string}} ctx
 */
function build(filter, ctx) {
  const start = parseDay(filter.from);
  const end = new Date(parseDay(filter.to).getTime() + DAY);
  // Accounts are chosen by owner (see tokenlog.ownerOf), so a card added again keeps its history.
  const wanted = new Set(filter.accounts);
  const owner = (r) => tokenlog.ownerOf(r, ctx.aliases || {});
  const rows = tokenlog.readAll().filter((r) => wanted.has(owner(r)) && new Date(r.at) >= start && new Date(r.at) < end);
  const days = Math.round((end - start) / DAY);
  // Bars per day for a month or less, per week up to half a year, per month beyond.
  const unit = days <= 31 ? 'day' : days <= 182 ? 'week' : 'month';
  const keyOf = (d) => (unit === 'day' ? dayKey(d) : unit === 'week' ? tokenlog.weekOf(d) : tokenlog.monthOf(d));
  const buckets = [];
  for (let d = new Date(start); d < end; d = new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1)) {
    const key = keyOf(d);
    if (!buckets.length || buckets[buckets.length - 1].key !== key) { buckets.push({ key, start: d.getTime(), total: tokenlog.tally(), byAccount: {} }); }
  }
  const totals = tokenlog.tally();
  const byAccount = {};
  const byModel = {};
  const chats = new Map();
  for (const r of rows) {
    const at = new Date(r.at);
    tokenlog.add(totals, r);
    tokenlog.add(byAccount[owner(r)] || (byAccount[owner(r)] = tokenlog.tally()), r);
    const bucket = buckets.find((b) => b.key === keyOf(at));
    if (bucket) {
      tokenlog.add(bucket.total, r);
      tokenlog.add(bucket.byAccount[owner(r)] || (bucket.byAccount[owner(r)] = tokenlog.tally()), r);
    }
    if (r.tokens) {
      const models = r.tokens.models || { [r.model || '?']: r.tokens.total || 0 };
      for (const [m, v] of Object.entries(models)) { byModel[m] = (byModel[m] || 0) + v; }
    }
    if (r.chat) {
      const c = chats.get(r.chat) || { chat: r.chat, account: r.account, owner: owner(r), tab: '', cwd: r.cwd || '', first: r.at, last: r.at, total: tokenlog.tally() };
      c.tab = r.tab || c.tab;
      c.last = r.at;
      tokenlog.add(c.total, r);
      chats.set(r.chat, c);
    }
  }
  const topics = filter.topics ? [...chats.values()].sort((a, b) => b.last.localeCompare(a.last)).map((c) => {
    const known = ctx.chat(c.chat);
    return { ...c, title: (known && known.title) || c.tab, firstMessage: ctx.first(c.account, c.chat) };
  }) : null;
  // An account removed since keeps the name its log lines carry, in grey.
  const listed = ctx.accounts.filter((a) => wanted.has(a.id));
  for (const id of wanted) {
    if (listed.some((a) => a.id === id)) { continue; }
    const named = [...rows].reverse().find((r) => owner(r) === id && r.accountName);
    listed.push({ id, name: named ? named.accountName : id, color: '#8a817a' });
  }
  // What each group of accounts used (accountgroups.js), when any of the chosen accounts is in one:
  // the user keeps groups apart to know whose tokens paid for what. Accounts in no group are one row.
  const byGroup = [];
  if (listed.some((a) => groups.clean(a.group))) {
    for (const a of listed) {
      const name = groups.clean(a.group);
      let g = byGroup.find((x) => groups.same(x.name, name));
      if (!g) { g = { name, accounts: [], total: tokenlog.tally() }; byGroup.push(g); }
      g.accounts.push(a.name);
      const x = byAccount[a.id];
      if (!x) { continue; }
      for (const k of ['turns', 'counted', 'total', 'input', 'output', 'cacheRead', 'cacheWrite', 'sub']) { g.total[k] += x[k] || 0; }
      for (const [currency, amount] of Object.entries(x.cost || {})) { g.total.cost[currency] = (g.total.cost[currency] || 0) + amount; }
    }
    // Named groups by name, then the accounts in none.
    byGroup.sort((x, y) => (!x.name) - (!y.name) || x.name.localeCompare(y.name, 'tr'));
  }
  return { filter, unit, buckets, totals, byAccount, byGroup, byModel, topics, chatCount: chats.size, accounts: listed, turns: rows.length, rows, owner };
}

const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** Stacked bars as SVG: one bar per period, split by account in each account's colour. */
function chartSvg(report, measure, fmt, label) {
  const W = 720, H = 230, top = 22, bottom = 30, left = 8;
  const value = (t) => (measure === 'output' ? t.output : t.total);
  const max = Math.max(1, ...report.buckets.map((b) => value(b.total)));
  const n = report.buckets.length;
  const slot = (W - left * 2) / n;
  const bw = Math.max(4, Math.min(38, slot * 0.62));
  const every = Math.ceil(n / 12);
  let out = `<svg viewBox="0 0 ${W} ${H}" width="100%" xmlns="http://www.w3.org/2000/svg" font-family="-apple-system, Segoe UI, Ubuntu, sans-serif">`;
  out += `<line x1="0" x2="${W}" y1="${H - bottom}" y2="${H - bottom}" stroke="#d8d2cc" stroke-width="1"/>`;
  report.buckets.forEach((b, i) => {
    const x = left + i * slot + (slot - bw) / 2;
    let y = H - bottom;
    const segs = report.accounts.map((a) => ({ a, v: b.byAccount[a.id] ? value(b.byAccount[a.id]) : 0 })).filter((s) => s.v > 0);
    segs.forEach((s, k) => {
      const h = Math.max(1.5, (s.v / max) * (H - top - bottom));
      y -= h;
      const last = k === segs.length - 1;
      // 2px gap between segments; the top end rounded.
      out += last
        ? `<path d="M${x},${y + h - 1} V${y + 3} q0,-3 3,-3 H${x + bw - 3} q3,0 3,3 V${y + h - 1} Z" fill="${esc(s.a.color)}"/>`
        : `<rect x="${x}" y="${y + 1}" width="${bw}" height="${Math.max(0.5, h - 2)}" fill="${esc(s.a.color)}"/>`;
    });
    const v = value(b.total);
    if (v && (n <= 14 || i === n - 1 || v === max)) { out += `<text x="${x + bw / 2}" y="${y - 6}" text-anchor="middle" font-size="10" fill="#5c5650">${esc(fmt(v))}</text>`; }
    if (i % every === 0) { out += `<text x="${x + bw / 2}" y="${H - bottom + 16}" text-anchor="middle" font-size="10" fill="#7a736d">${esc(label(b))}</text>`; }
  });
  return out + '</svg>';
}

/**
 * The report as a printable page (A4).
 * @param {ReturnType<typeof build>} report
 * @param {{measure: 'total'|'output', T: (key: string, ...args: any[]) => string, locale: string}} opts
 */
function html(report, opts) {
  const { T, locale } = opts;
  const full = (v) => new Intl.NumberFormat(locale).format(Math.round(v || 0));
  const compact = (v) => new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 }).format(v || 0);
  const date = (key) => parseDay(key).toLocaleDateString(locale, { day: 'numeric', month: 'long', year: 'numeric' });
  const when = (iso) => new Date(iso).toLocaleString(locale, { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' });
  const costText = (cost) => Object.entries(cost || {}).map(([c, v]) => `${v.toFixed(2)} ${c}`).join(' · ') || '—';
  const label = (b) => (report.unit === 'day' ? new Date(b.start).toLocaleDateString(locale, { day: 'numeric', month: 'short' })
    : report.unit === 'week' ? new Date(b.start).toLocaleDateString(locale, { day: 'numeric', month: 'short' })
      : new Date(b.start).toLocaleDateString(locale, { month: 'short', year: '2-digit' }));
  const t = report.totals;
  const kpi = (k, v, sub) => `<div class="kpi"><small>${esc(T(k))}</small><b>${esc(v)}</b>${sub ? `<span>${esc(sub)}</span>` : ''}</div>`;
  const accountRows = report.accounts.map((a) => {
    const x = report.byAccount[a.id] || tokenlog.tally();
    return `<tr><td><i class="sw" style="background:${esc(a.color)}"></i>${esc(a.name)}</td><td>${x.turns}</td><td>${full(x.total)}</td><td>${full(x.input)}</td><td>${full(x.output)}</td><td>${full(x.cacheRead)}</td><td>${full(x.cacheWrite)}</td><td>${x.sub ? full(x.sub) : '—'}</td><td>${esc(costText(x.cost))}</td></tr>`;
  }).join('');
  const groupRows = (report.byGroup || []).map((g) => {
    const x = g.total;
    return `<tr><td><b>${esc(g.name || T('groupNone'))}</b></td><td>${esc(g.accounts.join(', '))}</td><td>${x.turns}</td><td>${full(x.total)}</td><td>${full(x.input)}</td><td>${full(x.output)}</td><td>${full(x.cacheRead)}</td><td>${full(x.cacheWrite)}</td><td>${x.sub ? full(x.sub) : '—'}</td><td>${esc(costText(x.cost))}</td></tr>`;
  }).join('');
  const models = Object.entries(report.byModel).sort((a, b) => b[1] - a[1]);
  const modelRows = models.map(([m, v]) => `<tr><td>${esc(m)}</td><td>${full(v)}</td><td>${t.total ? Math.round(v * 100 / t.total) : 0}%</td></tr>`).join('');
  const byId = new Map(report.accounts.map((a) => [a.id, a]));
  const topicRows = report.topics ? report.topics.map((c) => {
    const a = byId.get(c.owner) || { name: c.account, color: '#999' };
    return `<tr><td class="nw">${esc(when(c.last))}</td><td><b>${esc(c.title || T('untitledChat'))}</b>${c.firstMessage ? `<div class="first">${esc(c.firstMessage.slice(0, 220))}</div>` : ''}</td><td class="nw"><i class="sw" style="background:${esc(a.color)}"></i>${esc(a.name)}</td><td class="nw">${esc(c.cwd ? path.basename(c.cwd) : '')}</td><td>${c.total.turns}</td><td>${full(c.total.total)}</td><td>${full(c.total.output)}</td></tr>`;
  }).join('') : '';
  const unitName = T(report.unit === 'day' ? 'rpDaily' : report.unit === 'week' ? 'rpWeekly' : 'rpMonthly');
  return `<!DOCTYPE html><html lang="${esc(locale.slice(0, 2))}"><head><meta charset="utf-8"><title>${esc(T('rpTitle'))}</title><style>
@page { size: A4; margin: 14mm 12mm; }
* { box-sizing: border-box; }
body { margin: 0; font: 10.5pt/1.4 -apple-system, "Segoe UI", Ubuntu, "Helvetica Neue", Arial, sans-serif; color: #1f1b18; -webkit-print-color-adjust: exact; print-color-adjust: exact; }
header { display: flex; justify-content: space-between; align-items: flex-end; border-bottom: 2px solid #e2533a; padding-bottom: 8px; margin-bottom: 14px; }
h1 { font-size: 17pt; margin: 0; }
header .meta { text-align: right; color: #6b645e; font-size: 9pt; }
h2 { font-size: 11.5pt; margin: 18px 0 8px; }
.filters { color: #4a443f; font-size: 9.5pt; margin-bottom: 12px; }
.filters b { color: #1f1b18; }
.kpis { display: grid; grid-template-columns: repeat(6, 1fr); gap: 8px; }
.kpi { border: 1px solid #e6e0da; border-radius: 6px; padding: 7px 9px; }
.kpi small { display: block; color: #6b645e; font-size: 8.5pt; }
.kpi b { font-size: 14pt; display: block; font-variant-numeric: tabular-nums; }
.kpi span { color: #6b645e; font-size: 8.5pt; }
.legend { display: flex; flex-wrap: wrap; gap: 4px 14px; font-size: 9pt; margin: 8px 0 2px; }
.sw { display: inline-block; width: 9px; height: 9px; border-radius: 2px; margin-right: 5px; vertical-align: -1px; }
.chart { border: 1px solid #e6e0da; border-radius: 6px; padding: 8px 10px 4px; }
table { width: 100%; border-collapse: collapse; font-size: 9pt; font-variant-numeric: tabular-nums; }
th, td { padding: 4px 6px; border-bottom: 1px solid #eee8e2; text-align: right; vertical-align: top; }
th { color: #6b645e; font-weight: 600; }
th:first-child, td:first-child { text-align: left; }
td.nw { white-space: nowrap; }
.topics td:nth-child(2), .topics td:nth-child(3), .topics td:nth-child(4), .topics th:nth-child(2), .topics th:nth-child(3), .topics th:nth-child(4) { text-align: left; }
.first { color: #6b645e; font-size: 8.5pt; margin-top: 2px; }
tr { page-break-inside: avoid; }
h2 { break-after: avoid; }
.topics { margin-top: 10px; }
.topics tr.cap th { text-align: left; border: none; padding: 8px 0 4px; color: #1f1b18; }
.topics tr.cap h2 { margin: 0; }
.note { color: #7a736d; font-size: 8.5pt; margin-top: 16px; }
</style></head><body>
<header><div><h1>${esc(T('rpTitle'))}</h1></div><div class="meta">Faustian<br>${esc(T('rpMade', new Date().toLocaleString(locale, { day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' })))}</div></header>
<div class="filters"><b>${esc(T('rpRange'))}:</b> ${esc(date(report.filter.from))} – ${esc(date(report.filter.to))} &nbsp; · &nbsp; <b>${esc(T('rpAccounts'))}:</b> ${report.accounts.map((a) => esc(a.name)).join(', ')}</div>
<div class="kpis">${kpi('rpTotal', compact(t.total))}${kpi('tuOutput', compact(t.output))}${kpi('tuInput', compact(t.input))}${kpi('tuCache', compact(t.cacheRead))}${kpi('tuTurns', full(t.turns), T('rpChats', report.chatCount))}${kpi('tuCost', costText(t.cost))}</div>
<h2>${esc(unitName)} · ${esc(T(opts.measure === 'output' ? 'hOutputTokens' : 'hAllTokens'))}</h2>
<div class="legend">${report.accounts.map((a) => `<span><i class="sw" style="background:${esc(a.color)}"></i>${esc(a.name)}</span>`).join('')}</div>
<div class="chart">${chartSvg(report, opts.measure, compact, label)}</div>
<h2>${esc(T('tuAccounts'))}</h2>
<table><thead><tr><th>${esc(T('tuAccount'))}</th><th>${esc(T('tuTurns'))}</th><th>${esc(T('rpTotal'))}</th><th>${esc(T('tuInput'))}</th><th>${esc(T('tuOutput'))}</th><th>${esc(T('tuCache'))}</th><th>${esc(T('rpCacheWrite'))}</th><th>${esc(T('rpSub'))}</th><th>${esc(T('tuCost'))}</th></tr></thead><tbody>${accountRows}</tbody></table>
${groupRows ? `<h2>${esc(T('rpGroups'))}</h2><table><thead><tr><th>${esc(T('sGroup'))}</th><th>${esc(T('rpAccounts'))}</th><th>${esc(T('tuTurns'))}</th><th>${esc(T('rpTotal'))}</th><th>${esc(T('tuInput'))}</th><th>${esc(T('tuOutput'))}</th><th>${esc(T('tuCache'))}</th><th>${esc(T('rpCacheWrite'))}</th><th>${esc(T('rpSub'))}</th><th>${esc(T('tuCost'))}</th></tr></thead><tbody>${groupRows}</tbody></table>` : ''}
${models.length ? `<h2>${esc(T('rpModels'))}</h2><table><thead><tr><th>${esc(T('chModel'))}</th><th>${esc(T('rpTotal'))}</th><th>%</th></tr></thead><tbody>${modelRows}</tbody></table>` : ''}
${report.topics ? (report.topics.length ? `<table class="topics"><thead><tr class="cap"><th colspan="7"><h2>${esc(T('rpTopics'))}</h2></th></tr><tr><th>${esc(T('chLast'))}</th><th>${esc(T('rpTopic'))}</th><th>${esc(T('tuAccount'))}</th><th>${esc(T('chProject'))}</th><th>${esc(T('tuTurns'))}</th><th>${esc(T('rpTotal'))}</th><th>${esc(T('tuOutput'))}</th></tr></thead><tbody>${topicRows}</tbody></table>` : `<h2>${esc(T('rpTopics'))}</h2><p>${esc(T('rpNoTurns'))}</p>`) : ''}
<p class="note">${esc(T('rpNote'))}</p>
</body></html>`;
}

/**
 * The report as an Excel workbook: summary, periods, accounts, models, topics (when chosen) and
 * every turn.
 */
function sheets(report, opts) {
  const { T } = opts;
  const t = report.totals;
  const names = new Map(report.accounts.map((a) => [a.id, a.name]));
  const owner = report.owner;
  const cost = (c) => Object.entries(c || {}).map(([k, v]) => `${v.toFixed(4)} ${k}`).join(' · ');
  const summary = [
    [T('rpTitle'), ''],
    [T('rpRange'), `${report.filter.from} – ${report.filter.to}`],
    [T('rpAccounts'), report.accounts.map((a) => a.name).join(', ')],
    [T('tuTurns'), t.turns],
    [T('rpChatsHead'), report.chatCount],
    [T('rpTotal'), t.total],
    [T('tuInput'), t.input],
    [T('tuOutput'), t.output],
    [T('tuCache'), t.cacheRead],
    [T('rpCacheWrite'), t.cacheWrite],
    [T('tuCost'), cost(t.cost)],
  ];
  const periodHead = [T(report.unit === 'day' ? 'rpDay' : report.unit === 'week' ? 'rpWeek' : 'rpMonth'), T('rpTotal'), T('tuOutput'), ...report.accounts.map((a) => `${a.name} · ${T('rpTotal')}`), ...report.accounts.map((a) => `${a.name} · ${T('tuOutput')}`)];
  const periods = [periodHead, ...report.buckets.map((b) => [b.key, b.total.total, b.total.output, ...report.accounts.map((a) => (b.byAccount[a.id] || {}).total || 0), ...report.accounts.map((a) => (b.byAccount[a.id] || {}).output || 0)])];
  const accounts = [[T('tuAccount'), T('tuTurns'), T('rpTotal'), T('tuInput'), T('tuOutput'), T('tuCache'), T('rpCacheWrite'), T('rpSub'), T('tuCost')],
    ...report.accounts.map((a) => { const x = report.byAccount[a.id] || tokenlog.tally(); return [a.name, x.turns, x.total, x.input, x.output, x.cacheRead, x.cacheWrite, x.sub, cost(x.cost)]; })];
  const models = [[T('chModel'), T('rpTotal')], ...Object.entries(report.byModel).sort((a, b) => b[1] - a[1])];
  const turns = [[T('rpWhen'), T('rpWeek'), T('rpMonth'), T('tuAccount'), T('rpTopic'), T('chProject'), T('chModel'), T('rpTotal'), T('tuInput'), T('tuOutput'), T('tuCache'), T('rpCacheWrite'), T('rpMain'), T('rpStop'), T('rpSeconds')],
    ...report.rows.map((r) => {
      const k = r.tokens || {};
      const at = new Date(r.at);
      return [at.toLocaleString(opts.locale), r.week || tokenlog.weekOf(at), r.month || tokenlog.monthOf(at), names.get(owner(r)) || r.accountName || r.account, r.tab || '', r.cwd ? path.basename(r.cwd) : '', r.model || '', k.total ?? '', k.input ?? '', k.output ?? '', k.cacheRead ?? '', k.cacheWrite ?? '', k.main ?? '', r.stop || '', r.ms ? Math.round(r.ms / 1000) : ''];
    })];
  const list = [
    { name: T('rpSheetSummary'), rows: summary, widths: [26, 60] },
    { name: T(report.unit === 'day' ? 'rpDaily' : report.unit === 'week' ? 'rpWeekly' : 'rpMonthly'), rows: periods, widths: [14, 14, 14, ...report.accounts.flatMap(() => [22, 22])] },
    { name: T('tuAccounts'), rows: accounts, widths: [32, 8, 16, 14, 14, 16, 16, 16] },
    { name: T('rpModels'), rows: models, widths: [30, 16] },
  ];
  if ((report.byGroup || []).length) {
    list.splice(3, 0, { name: T('rpGroups'), widths: [24, 50, 8, 16, 14, 14, 16, 16, 16], rows: [[T('sGroup'), T('rpAccounts'), T('tuTurns'), T('rpTotal'), T('tuInput'), T('tuOutput'), T('tuCache'), T('rpCacheWrite'), T('rpSub'), T('tuCost')],
      ...report.byGroup.map((g) => [g.name || T('groupNone'), g.accounts.join(', '), g.total.turns, g.total.total, g.total.input, g.total.output, g.total.cacheRead, g.total.cacheWrite, g.total.sub, cost(g.total.cost)])] });
  }
  if (report.topics) {
    list.push({ name: T('rpTopics'), widths: [18, 18, 44, 30, 22, 8, 14, 14, 80], rows: [[T('rpStarted'), T('chLast'), T('rpTopic'), T('tuAccount'), T('chProject'), T('tuTurns'), T('rpTotal'), T('tuOutput'), T('hFirst')],
      ...report.topics.map((c) => [new Date(c.first).toLocaleString(opts.locale), new Date(c.last).toLocaleString(opts.locale), c.title || '', names.get(c.owner) || c.account, c.cwd ? path.basename(c.cwd) : '', c.total.turns, c.total.total, c.total.output, c.firstMessage || ''])] });
  }
  list.push({ name: T('rpSheetTurns'), rows: turns, widths: [18, 10, 9, 30, 36, 20, 16, 12, 10, 10, 12, 12, 12, 10, 8] });
  return workbook(list);
}

/** A Chromium-family browser that can print a page to PDF, or null. */
function findBrowser() {
  const mac = ['Google Chrome', 'Chromium', 'Microsoft Edge', 'Brave Browser', 'Vivaldi'].map((n) => `/Applications/${n}.app/Contents/MacOS/${n}`);
  const home = mac.map((p) => path.join(os.homedir(), p));
  const linux = ['google-chrome', 'google-chrome-stable', 'chromium', 'chromium-browser', 'microsoft-edge', 'microsoft-edge-stable', 'brave-browser', 'vivaldi']
    .flatMap((n) => ['/usr/bin', '/usr/local/bin', '/snap/bin', '/opt/google/chrome'].map((d) => path.join(d, n)));
  // Windows: Chrome, Edge, Brave and Vivaldi where their installers put them (Edge comes with Windows).
  const win = process.platform !== 'win32' ? [] : [process.env.ProgramFiles, process.env['ProgramFiles(x86)'], process.env.LOCALAPPDATA].filter(Boolean).flatMap((root) => [
    ['Google', 'Chrome', 'Application', 'chrome.exe'], ['Microsoft', 'Edge', 'Application', 'msedge.exe'], ['BraveSoftware', 'Brave-Browser', 'Application', 'brave.exe'], ['Vivaldi', 'Application', 'vivaldi.exe'],
  ].map((parts) => path.join(root, ...parts)));
  return [...win, ...mac, ...home, ...linux].find((p) => { try { fs.accessSync(p, fs.constants.X_OK); return fs.statSync(p).isFile(); } catch { return false; } }) || null;
}

/**
 * Prints a page to PDF with a headless browser.
 * @returns {Promise<boolean>} False when no browser is available or printing failed.
 */
function toPdf(htmlFile, pdfFile) {
  const browser = findBrowser();
  if (!browser) { return Promise.resolve(false); }
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-pdf-'));
  try { fs.rmSync(pdfFile, { force: true }); } catch { /* not there */ }
  return new Promise((resolve) => {
    execFile(browser, ['--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check', `--user-data-dir=${profile}`, '--no-pdf-header-footer', '--print-to-pdf-no-header', `--print-to-pdf=${pdfFile}`, require('url').pathToFileURL(htmlFile).href], { timeout: 60000 }, () => {
      fs.rm(profile, { recursive: true, force: true }, () => {});
      let ok = false;
      try { ok = fs.statSync(pdfFile).size > 0; } catch { /* not written */ }
      resolve(ok);
    });
  });
}

module.exports = { build, html, sheets, toPdf, findBrowser, dayKey };
