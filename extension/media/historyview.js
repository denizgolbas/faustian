// The History tab page: earlier chats (filters, cards, preview) and token spending statistics.
(function () {
  const vscode = acquireVsCodeApi();
  const STR = window.STR || {};
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const locale = STR.lang === 'tr' ? 'tr-TR' : 'en-GB';
  const root = document.getElementById('root');
  const compact = (v) => new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 }).format(v || 0);
  const full = (v) => new Intl.NumberFormat(locale).format(Math.round(v || 0));

  let state = null;
  /** What the page keeps between redraws. */
  const view = { tab: 'chats', q: '', acc: null, folder: null, sel: null, limit: 120, firsts: new Map(), asked: new Set(), measure: 'total', tip: null };
  /** The report form: open or not, the days (both included), the accounts and whether topics are listed. */
  const rp = { open: false, preset: 'month', from: '', to: '', accs: null, topics: true };
  // The tab keeps no page while hidden: what the user picked comes back from the page's saved state.
  const saved = vscode.getState();
  if (saved && saved.view) { for (const k of ['tab', 'q', 'acc', 'folder', 'sel', 'limit', 'measure']) { if (k in saved.view) { view[k] = saved.view[k]; } } }
  if (saved && saved.rp) { Object.assign(rp, saved.rp); }

  const dayDiff = (ms) => { const d = new Date(ms), n = new Date(); return Math.round((new Date(n.getFullYear(), n.getMonth(), n.getDate()) - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 86400000); };
  const shortWhen = (ms) => { const n = dayDiff(ms), d = new Date(ms); return n <= 0 ? d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' }) : n === 1 ? T('yesterday') : d.toLocaleDateString(locale, { day: 'numeric', month: 'short', ...(d.getFullYear() === new Date().getFullYear() ? {} : { year: 'numeric' }) }); };
  const longWhen = (ms) => { const d = new Date(ms); return `${d.toLocaleDateString(locale, { day: 'numeric', month: 'long', year: 'numeric' })} ${d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' })}`; };
  const groupOf = (ms) => { const n = dayDiff(ms); return n <= 0 ? T('chToday') : n === 1 ? T('chYesterday') : n < 7 ? T('chThisWeek') : T('chEarlier'); };
  const folder = (c) => (c.home ? T('freeArea') : c.cwd.split(/[\\/]/).filter(Boolean).pop() || c.cwd);
  const logo = (a, size = 18) => (a && a.logoSvg ? `<span class="logo" style="width:${size}px;height:${size}px">${a.logoSvg}</span>` : `<i class="dot" style="background:${esc(a ? a.color : '#888')}"></i>`);

  /* ---------- chats ---------- */
  function filtered(accs) {
    const q = view.q.toLocaleLowerCase(locale);
    return state.chats.filter((c) => accs.has(c.account) && (!view.acc || c.account === view.acc) && (!view.folder || folder(c) === view.folder)
      && (!q || `${c.title} ${c.cwdShown} ${accs.get(c.account).name} ${view.firsts.get(c.sessionId) || ''}`.toLocaleLowerCase(locale).includes(q)));
  }

  function chatsView() {
    const accs = new Map(state.accounts.map((a) => [a.id, a]));
    const list = filtered(accs);
    const sel = list.find((c) => c.sessionId === view.sel) || list[0] || null;
    const count = (f) => state.chats.filter((c) => accs.has(c.account) && f(c)).length;
    const folders = [...new Set(state.chats.filter((c) => accs.has(c.account)).map(folder))].map((f) => [f, count((c) => folder(c) === f)]).sort((x, y) => y[1] - x[1]);
    const filters = `<div class="filt"><h5>${esc(T('hAccounts'))}</h5>
      <div class="fi${view.acc ? '' : ' on'}" data-acc=""><span class="t">${esc(T('chAll'))}</span><span class="n">${count(() => true)}</span></div>
      ${state.accounts.filter((a) => count((c) => c.account === a.id)).map((a) => `<div class="fi${view.acc === a.id ? ' on' : ''}" data-acc="${esc(a.id)}"><i class="dot" style="background:${esc(a.color)}"></i><span class="t">${esc(a.name)}</span><span class="n">${count((c) => c.account === a.id)}</span></div>`).join('')}
      <h5>${esc(T('hFolders'))}</h5>
      <div class="fi${view.folder ? '' : ' on'}" data-folder=""><span class="t">${esc(T('chAll'))}</span></div>
      ${folders.slice(0, 40).map(([f, n]) => `<div class="fi${view.folder === f ? ' on' : ''}" data-folder="${esc(f)}"><span class="t">${esc(f)}</span><span class="n">${n}</span></div>`).join('')}</div>`;
    let group = '';
    const shown = list.slice(0, view.limit);
    const cards = shown.map((c) => {
      const a = accs.get(c.account);
      const g = groupOf(c.updatedAt);
      const head = g !== group ? `<div class="day">${esc(g)}</div>` : '';
      group = g;
      const first = view.firsts.get(c.sessionId);
      return `${head}<div class="card${sel && sel.sessionId === c.sessionId ? ' sel' : ''}" data-sel="${esc(c.sessionId)}" style="--c:${esc(a.color)}">
        <div class="l1">${logo(a)}<b>${esc(c.title || T('untitledChat'))}</b>${c.open ? `<span class="badge open">${esc(T('chOpen'))}</span>` : ''}<span class="tm">${esc(shortWhen(c.updatedAt))}</span></div>
        <div class="ex">${first ? esc(first) : first === '' ? '' : '<span class="ph"></span>'}</div>
        <div class="meta"><i class="dot" style="background:${esc(a.color)}"></i><span>${esc(folder(c))}</span>${c.mine && c.mine.model ? `<span>·</span><span>${esc(c.mine.model)}</span>` : ''}${c.mine && c.mine.counted ? `<span>·</span><span>${esc(T('hTokensShort', compact(c.mine.total)))}</span>` : ''}</div>
      </div>`;
    }).join('');
    // First messages of the cards on screen are asked for in one go.
    const missing = shown.filter((c) => !view.firsts.has(c.sessionId) && !view.asked.has(c.sessionId)).slice(0, 60);
    if (missing.length) {
      for (const c of missing) { view.asked.add(c.sessionId); }
      vscode.postMessage({ type: 'firsts', chats: missing.map((c) => ({ id: c.sessionId, account: c.account })) });
    }
    const middle = `<div class="list"><div class="head"><input id="q" placeholder="${esc(T('hSearch'))}" value="${esc(view.q)}"><span class="cnt">${list.length}</span></div>
      ${state.loading ? `<div class="loading">${esc(T('chLoading'))}</div>` : ''}
      ${cards || `<div class="empty">${esc(state.chats.length ? T('chNone') : T('chEmpty'))}</div>`}
      ${list.length > view.limit ? `<button class="link more" data-more="1">${esc(T('chMore'))}</button>` : ''}</div>`;
    return `<div class="hist">${filters}${middle}${preview(sel, accs)}</div>`;
  }

  function preview(c, accs) {
    if (!c) { return '<div class="pv"></div>'; }
    const a = accs.get(c.account);
    const first = view.firsts.get(c.sessionId);
    const stat = (k, v) => `<div><small>${esc(T(k))}</small><b>${esc(v)}</b></div>`;
    return `<div class="pv"><h3>${esc(c.title || T('untitledChat'))}</h3>
      <div class="acc">${logo(a)}<span>${esc(a.name)}</span></div>
      ${first ? `<div class="bubble"><small>${esc(T('hFirst'))}</small>${esc(first)}</div>` : ''}
      <div class="stat">${stat('chProject', folder(c))}${stat('chLast', longWhen(c.updatedAt))}${c.mine && c.mine.model ? stat('chModel', c.mine.model) : ''}${c.mine ? stat('chMine', T('chMineVal', c.mine.turns, c.mine.counted ? compact(c.mine.total) : '—')) : ''}${c.mine && c.mine.sub ? stat('hSubShare', T('hSubShareVal', compact(c.mine.sub), Math.round(c.mine.sub * 100 / c.mine.total))) : ''}</div>
      <div class="path">${esc(c.cwdShown)}</div>
      <div class="btns"><button class="pri" data-act="resume" data-id="${esc(c.sessionId)}">${esc(T(c.open ? 'chFocus' : 'chResume'))}</button>
      ${state.accounts.length > 1 ? `<button data-act="resumeOther" data-id="${esc(c.sessionId)}">${esc(T('chResumeOther'))}</button>` : ''}
      ${c.home ? '' : `<button data-act="reveal" data-id="${esc(c.sessionId)}">${esc(T('hReveal'))}</button>`}</div></div>`;
  }

  /* ---------- statistics ---------- */
  const value = (t) => (view.measure === 'output' ? t.output : t.total);
  const costText = (cost) => Object.entries(cost || {}).map(([c, v]) => `${v.toFixed(2)} ${c}`).join(' · ');

  /** A headline number; `prev` is the same stretch of the period before, for the change. */
  function kpi(label, t, prev, prevLabel) {
    const v = value(t), p = prev ? value(prev) : null;
    const delta = p ? Math.round((v - p) * 100 / p) : null;
    const change = delta !== null && t.counted ? ` · <span class="chg" data-tip="${esc(T(prevLabel, compact(p)))}">${delta > 0 ? '▲' : delta < 0 ? '▼' : '='} ${Math.abs(delta)}%</span>` : '';
    return `<div class="kpi"><small>${esc(T(label))}</small><b>${esc(t.counted ? compact(v) : '—')}</b>
      <span class="sub">${esc(T('hTurns', t.turns))}${change}</span></div>`;
  }

  /** Stacked bars, one per period, split by account; each account keeps its own colour. */
  function bars(periods, label, accounts) {
    const max = Math.max(1, ...periods.map((p) => value(p.total)));
    const cols = periods.map((p, i) => {
      const segs = accounts.map((a) => {
        const t = p.byAccount[a.who];
        if (!t || !value(t)) { return ''; }
        const h = value(t) * 100 / max;
        return `<i class="seg" style="height:${h}%;background:${esc(a.color)}" data-tip="${esc(`${a.name}\n${label(p)}: ${full(value(t))}`)}"></i>`;
      }).join('');
      const v = value(p.total);
      return `<div class="col${i === periods.length - 1 ? ' now' : ''}"><span class="val">${v ? esc(compact(v)) : ''}</span><div class="stack">${segs}</div><span class="lab">${esc(label(p))}</span></div>`;
    }).join('');
    return `<div class="bars">${cols}</div>`;
  }

  /**
   * The accounts as owners of use: cards signed in to the same account are one owner (the first card
   * names it), as the log counts them together.
   */
  function owners() {
    const seen = new Set();
    return state.accounts.filter((a) => (seen.has(a.who) ? false : seen.add(a.who)));
  }

  /* ---------- report ---------- */
  const dkey = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  /** The days a ready choice covers, up to today. */
  function presetRange(name) {
    const n = new Date();
    const today = new Date(n.getFullYear(), n.getMonth(), n.getDate());
    const monday = new Date(today.getFullYear(), today.getMonth(), today.getDate() - ((today.getDay() + 6) % 7));
    const plus = (d, days) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + days);
    const since = state.stats && state.stats.since ? new Date(state.stats.since) : today;
    const r = {
      week: [monday, today],
      lastWeek: [plus(monday, -7), plus(monday, -1)],
      month: [new Date(today.getFullYear(), today.getMonth(), 1), today],
      lastMonth: [new Date(today.getFullYear(), today.getMonth() - 1, 1), new Date(today.getFullYear(), today.getMonth(), 0)],
      d30: [plus(today, -29), today],
      all: [new Date(since.getFullYear(), since.getMonth(), since.getDate()), today],
    }[name];
    return r ? r.map(dkey) : [rp.from, rp.to];
  }

  /** The accounts a report can cover: the current ones, then removed ones that are still in the log. */
  function reportAccounts() {
    const removed = Object.entries((state.stats && state.stats.accounts) || {}).filter(([who]) => !owners().some((a) => a.who === who))
      .map(([who, x]) => ({ who, name: `${x.name || who} (${T('rpRemoved')})`, color: '#8a817a' }));
    return [...owners(), ...removed];
  }

  function reportForm() {
    if (!rp.from) { [rp.from, rp.to] = presetRange(rp.preset); }
    const accounts = reportAccounts();
    if (!rp.accs) { rp.accs = new Set(accounts.map((a) => a.who)); }
    const presets = [['week', 'hThisWeek'], ['lastWeek', 'hLastWeek'], ['month', 'hThisMonth'], ['lastMonth', 'hLastMonth'], ['d30', 'rpLast30'], ['all', 'hAllTime']];
    return `<div class="rform">
      <div class="rrow"><span class="rl">${esc(T('rpRange'))}</span>${presets.map(([k, l]) => `<button class="chip${rp.preset === k ? ' on' : ''}" data-preset="${k}">${esc(T(l))}</button>`).join('')}
        <input type="date" id="rpFrom" value="${esc(rp.from)}"><span class="dim">–</span><input type="date" id="rpTo" value="${esc(rp.to)}"></div>
      <div class="rrow"><span class="rl">${esc(T('rpAccounts'))}</span>${accounts.map((a) => `<button class="chip${rp.accs.has(a.who) ? ' on' : ''}" data-rpacc="${esc(a.who)}" style="--c:${esc(a.color)}"><i class="dot" style="background:${esc(a.color)}"></i>${esc(a.name)}</button>`).join('')}</div>
      <div class="rrow"><span class="rl">${esc(T('rpTopics'))}</span><div class="seg2"><button class="${rp.topics ? 'on' : ''}" data-topics="1">${esc(T('rpShow'))}</button><button class="${rp.topics ? '' : 'on'}" data-topics="0">${esc(T('rpHide'))}</button></div><span class="dim">${esc(T('rpTopicsHint'))}</span></div>
      <div class="rrow"><span class="rl"></span><button class="pri" data-export="pdf">${esc(T('rpPdf'))}</button><button data-export="xlsx">${esc(T('rpExcel'))}</button><span class="dim">${esc(T('rpMeasureHint', T(view.measure === 'output' ? 'hOutputTokens' : 'hAllTokens')))}</span></div>
    </div>`;
  }

  function statsView() {
    const s = state.stats;
    if (!s || !s.turns) { return `<div class="stats"><div class="empty">${esc(T('tuEmpty'))}</div></div>`; }
    const known = new Map(owners().map((a) => [a.who, a]));
    // Accounts that appear in the log, in the order of the accounts list; removed ones in grey.
    const ids = Object.keys(s.accounts);
    const accounts = [...owners().filter((a) => ids.includes(a.who)), ...ids.filter((id) => !known.has(id)).map((id) => ({ who: id, name: s.accounts[id].name || id, color: '#7d6f68' }))];
    const weekLabel = (p) => new Date(p.start).toLocaleDateString(locale, { day: 'numeric', month: 'short' });
    const monthLabel = (p) => new Date(p.start).toLocaleDateString(locale, { month: 'short', year: '2-digit' });
    const legend = `<div class="legend">${accounts.map((a) => `<span><i class="sw" style="background:${esc(a.color)}"></i>${esc(a.name)}</span>`).join('')}</div>`;
    const t = s.totals;
    const rows = accounts.map((a) => {
      const x = s.accounts[a.who];
      const n = (tl) => (tl.counted ? full(value(tl)) : '—');
      return `<tr><td><i class="sw" style="background:${esc(a.color)}"></i>${esc(a.name)}</td><td>${n(x.week)}</td><td>${n(x.month)}</td><td>${n(x.all)}</td><td>${x.all.turns}</td><td>${full(x.all.input)}</td><td>${full(x.all.output)}</td><td>${full(x.all.cacheRead)}</td><td>${esc(costText(x.all.cost))}</td></tr>`;
    }).join('');
    const top = s.top.map((c) => {
      const a = known.get(c.owner) || { color: '#7d6f68', name: c.account };
      return `<div class="topc" data-resume="${esc(c.chat)}" data-account="${esc(c.account)}"><i class="sw" style="background:${esc(a.color)}"></i><span class="t">${esc(c.tab || T('untitledChat'))}</span><span class="n">${esc(compact(value(c.total)))}</span><span class="dim">${esc(T('hTurns', c.total.turns))}</span></div>`;
    }).join('');
    return `<div class="stats">
      <div class="srow"><button class="${rp.open ? 'pri' : ''} rbtn" data-report="1">${esc(T('rpButton'))}</button><div class="seg2"><button class="${view.measure === 'total' ? 'on' : ''}" data-measure="total">${esc(T('hAllTokens'))}</button><button class="${view.measure === 'output' ? 'on' : ''}" data-measure="output">${esc(T('hOutputTokens'))}</button></div><span class="dim">${esc(T(view.measure === 'total' ? 'hAllHint' : 'hOutputHint'))}</span></div>
      ${rp.open ? reportForm() : ''}
      <div class="kpis">${kpi('hThisWeek', t.week, t.lastWeekSoFar, 'hVsLastWeek')}${kpi('hLastWeek', t.lastWeek)}${kpi('hThisMonth', t.month, t.lastMonthSoFar, 'hVsLastMonth')}${kpi('hLastMonth', t.lastMonth)}${kpi('hAllTime', t.all)}</div>
      ${legend}
      <div class="charts"><section><h4>${esc(T('hWeekly'))}</h4>${bars(s.weeks, weekLabel, accounts)}</section><section><h4>${esc(T('hMonthly'))}</h4>${bars(s.months, monthLabel, accounts)}</section></div>
      <div class="lower"><section class="tbl"><h4>${esc(T('tuAccounts'))}</h4><table><thead><tr><th>${esc(T('tuAccount'))}</th><th>${esc(T('hThisWeek'))}</th><th>${esc(T('hThisMonth'))}</th><th>${esc(T('hAllTime'))}</th><th>${esc(T('tuTurns'))}</th><th>${esc(T('tuInput'))}</th><th>${esc(T('tuOutput'))}</th><th>${esc(T('tuCache'))}</th><th>${esc(T('tuCost'))}</th></tr></thead><tbody>${rows}</tbody></table></section>
      <section class="top"><h4>${esc(T('hTop'))}</h4>${top || `<div class="dim">${esc(T('tuEmpty'))}</div>`}</section></div>
      <p class="dim foot">${esc(T('hStatsNote', new Date(s.since).toLocaleDateString(locale, { day: 'numeric', month: 'long', year: 'numeric' })))}</p>
    </div>`;
  }

  /* ---------- page ---------- */
  function draw() {
    if (!state) { return; }
    const typing = document.activeElement && document.activeElement.id === 'q' ? document.activeElement.selectionStart : null;
    root.innerHTML = `<header class="top"><div class="seg2 big"><button class="${view.tab === 'chats' ? 'on' : ''}" data-tab="chats">${esc(T('hChats'))}</button><button class="${view.tab === 'stats' ? 'on' : ''}" data-tab="stats">${esc(T('hStats'))}</button></div></header>
      ${view.tab === 'chats' ? chatsView() : statsView()}<div id="tip" class="tip"></div>`;
    if (typing !== null) { const q = document.getElementById('q'); if (q) { q.focus(); q.setSelectionRange(typing, typing); } }
    vscode.setState({ view: { tab: view.tab, q: view.q, acc: view.acc, folder: view.folder, sel: view.sel, limit: view.limit, measure: view.measure }, rp });
  }

  document.addEventListener('input', (e) => { if (e.target.id === 'q') { view.q = e.target.value; view.limit = 120; draw(); } });
  // Picking days by hand leaves the ready choices.
  document.addEventListener('change', (e) => {
    if (e.target.id === 'rpFrom' || e.target.id === 'rpTo') { rp[e.target.id === 'rpFrom' ? 'from' : 'to'] = e.target.value; rp.preset = null; draw(); }
  });
  document.addEventListener('click', (e) => {
    const t = e.target.closest('[data-tab],[data-acc],[data-folder],[data-sel],[data-act],[data-more],[data-measure],[data-resume],[data-report],[data-preset],[data-rpacc],[data-topics],[data-export]');
    if (!t) { return; }
    const d = t.dataset;
    if (d.report) { rp.open = !rp.open; }
    else if (d.preset) { rp.preset = d.preset; [rp.from, rp.to] = presetRange(d.preset); }
    else if (d.rpacc) { if (rp.accs.has(d.rpacc)) { rp.accs.delete(d.rpacc); } else { rp.accs.add(d.rpacc); } }
    else if (d.topics) { rp.topics = d.topics === '1'; }
    else if (d.export) { vscode.postMessage({ type: 'export', format: d.export, from: rp.from, to: rp.to, accounts: [...rp.accs], topics: rp.topics, measure: view.measure }); return; }
    else if (d.tab) { view.tab = d.tab; }
    else if (d.measure) { view.measure = d.measure; }
    else if (d.acc !== undefined) { view.acc = d.acc || null; }
    else if (d.folder !== undefined) { view.folder = d.folder || null; }
    else if (d.more) { view.limit += 120; }
    else if (d.resume) { vscode.postMessage({ type: 'resume', id: d.resume, account: d.account, cwd: (state.chats.find((c) => c.sessionId === d.resume) || {}).cwd }); return; }
    else if (d.act) {
      const c = state.chats.find((x) => x.sessionId === d.id);
      if (c) { vscode.postMessage({ type: d.act, id: c.sessionId, account: c.account, cwd: c.cwd }); }
      return;
    }
    else if (d.sel) { view.sel = d.sel; }
    draw();
  });
  // Hovering a bar segment shows its account and amount.
  document.addEventListener('mousemove', (e) => {
    const tip = document.getElementById('tip');
    if (!tip) { return; }
    const seg = e.target.closest('[data-tip]');
    if (!seg) { tip.style.display = 'none'; return; }
    tip.textContent = seg.dataset.tip;
    tip.style.display = 'block';
    tip.style.left = `${Math.min(e.clientX + 12, window.innerWidth - tip.offsetWidth - 8)}px`;
    tip.style.top = `${e.clientY + 14}px`;
  });

  window.addEventListener('message', (e) => {
    const m = e.data;
    if (m.type === 'state') { state = m; if (m.view) { view.tab = m.view; } draw(); }
    else if (m.type === 'view') { view.tab = m.view; draw(); }
    else if (m.type === 'firsts') { for (const [id, first] of Object.entries(m.firsts || {})) { view.firsts.set(id, first); } draw(); }
  });
  vscode.postMessage({ type: 'ready' });
})();
