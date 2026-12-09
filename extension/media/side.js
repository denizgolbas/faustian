// Side panels: the accounts and the recent previews. One script draws both; `window.KIND` says which.
(function () {
  const vscode = acquireVsCodeApi();
  const STR = window.STR || {};
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  const TOOLS = { claude: { name: 'Claude Code', color: '#d97757', mark: 'Cl' }, codex: { name: 'Codex', color: '#10a37f', mark: 'Cx' }, gemini: { name: 'Gemini CLI', color: '#4f8cfa', mark: 'Gm' }, antigravity: { name: 'Antigravity', color: '#9a7bf7', mark: 'Ag' }, grok: { name: 'Grok', color: '#c2c8d0', mark: 'Gk' }, opencode: { name: 'OpenCode', color: '#fab283', mark: 'Oc' } };

  /** The tool's badge on a card: the user's own logo file, else the tool's logo, else a monogram in the account colour. */
  const badge = (a) => (a.logo ? `<img class="logo" src="${esc(a.logo)}" alt="">` : a.logoSvg ? `<span class="logo svg">${a.logoSvg}</span>` : `<span class="logo" style="background:${a.color || TOOLS[a.tool].color}">${TOOLS[a.tool].mark}</span>`);
  const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const root = document.getElementById('root');
  const locale = STR.lang === 'tr' ? 'tr-TR' : 'en-GB';

  /** "today 14:30", "tomorrow 09:00" or "Friday 09:00". */
  function resetText(ms) {
    const d = new Date(ms), now = new Date();
    const time = d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
    const days = Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()) - new Date(now.getFullYear(), now.getMonth(), now.getDate())) / 86400000);
    const day = days === 0 ? T('sToday') : days === 1 ? T('sTomorrow') : d.toLocaleDateString(locale, { weekday: 'long' });
    return `${day} ${time}`;
  }

  /** The last state drawn, kept so the panel can be redrawn while a colour is being chosen. */
  let last = null;
  /** The account whose colour is being chosen and the colour picked so far; nothing is saved until Save. */
  let picking = null;
  /** True while the system colour picker is open: a redraw would close it. */
  let pickerOpen = false;
  const colorOf = (a) => (picking && picking.id === a.id ? picking.color : a.color || TOOLS[a.tool].color);

  /** The colour choices under a card: the ready colours, one of the user's own, then Save and Cancel. */
  function palette(state) {
    const own = !state.palette.includes(picking.color);
    const swatches = state.palette.map((c) => `<button class="swatch${c === picking.color ? ' on' : ''}" data-act="swatch" data-color="${esc(c)}" style="background:${esc(c)}" aria-label="${esc(c)}"></button>`).join('');
    return `<div class="pal">
      <div class="sws">${swatches}<label class="swatch own${own ? ' on' : ''}"${own ? ` style="background:${esc(picking.color)}"` : ''} aria-label="${esc(T('sOwnColor'))}"><input type="color" value="${esc(picking.color)}"></label></div>
      <div class="foot"><button class="pri" data-act="colorSave">${esc(T('sSave'))}</button><button data-act="colorCancel">${esc(T('sCancel'))}</button></div>
    </div>`;
  }

  /** 1234567 → "1.2M" / "1,2 Mn". */
  const compact = (v) => new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 }).format(v);

  const level = (p) => (p >= 80 ? 'var(--bad)' : p >= 60 ? 'var(--warn)' : 'var(--ok)');

  function accounts(state) {
    const list = state.accounts.map((a) => {
      const s = a.status;
      const windows = s ? s.windows.map((w) => `<div class="urow"><span>${w.group ? `${esc(w.group)} · ${esc(T(w.name + 'Short'))}` : esc(T(w.name))}</span><span>${Math.round(w.percent)}%${w.resetsAt ? ' · ' + esc(T('sResets', resetText(w.resetsAt))) : ''}</span></div><div class="bar"><i style="width:${Math.min(w.percent, 100)}%;background:${level(w.percent)}"></i></div>`).join('') : '';
      const peak = s ? Math.max(0, ...s.windows.map((w) => w.percent)) : 0;
      const alert = peak >= 100 ? `<span class="badge bad">${esc(T('sLimit'))}</span>` : peak >= 80 ? `<span class="badge wait">${esc(T('sOver80'))}</span>` : '';
      const main = !s || s.auth === 'ok'
        ? `<button class="pri" data-act="start" data-id="${esc(a.id)}">${esc(T('sStart'))}</button>`
        : a.isDefault && !a.single && s.auth !== 'missing' ? '' : `<button class="pri" data-act="login" data-id="${esc(a.id)}">${esc(T('sSignIn'))}</button>`;
      // Secondary actions are plain links, kept apart from the main button.
      const links = [
        // A tool that works without a sign-in keeps one per provider: the first is a sign-in, later ones add a provider.
        (!a.isDefault || a.single || (s && s.empty)) && s && s.auth === 'ok' ? ['login', s.empty ? 'sSignIn' : a.open ? 'sAddProvider' : 'sSignInAgain'] : null,
        ['rename', 'sRename'],
        ['color', 'sColor'],
        ['remove', 'sRemove'],
      ].filter(Boolean).map(([act, key]) => `<button class="link" data-act="${act}" data-id="${esc(a.id)}">${act === 'color' ? `<i class="dot" style="background:${esc(colorOf(a))}"></i>` : ''}${esc(T(key))}</button>`).join('');
      const read = s && s.windows.length && s.updatedAt ? `<span class="read">${esc(T('sUpdated', new Date(s.updatedAt).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' })))}</span>` : '';
      return `<div class="card" data-card="${esc(a.id)}" style="border-left-color:${esc(colorOf(a))}">
        <div class="row">${badge(a)}<b class="grow">${esc(TOOLS[a.tool].name)} · ${esc(a.label)}</b>${alert}</div>
        <div class="row sub"><small class="grow">${esc(s && s.email || '')}</small>${s && s.plan ? `<span class="badge">${esc(s.plan)}</span>` : ''}</div>
        ${s ? windows : `<small>${esc(T('sLoading'))}</small>`}
        ${a.mine ? `<div class="mine">${esc(T('sMine', compact(a.mine.h5), compact(a.mine.d7)))}</div>` : ''}
        ${s && s.note ? `<small class="wrap" style="margin-top:5px">${esc(T(s.note))}</small>` : ''}
        ${a.sameAs ? `<small class="wrap warn" style="margin-top:5px">${esc(T('sameAs', a.sameAs))}</small>` : ''}
        <div class="foot">${main}${read}</div>
        <div class="acts">${links}</div>
        ${picking && picking.id === a.id ? palette(state) : ''}
      </div>`;
    }).join('');
    return (list || `<div class="empty">${esc(T('sNoAccounts'))}</div>`) + `<button class="wide" data-act="add">${esc(T('sAddAccount'))}</button>`;
  }

  function previews(state) {
    if (!state.files.length) { return `<div class="empty">${esc(T('pEmpty'))}</div>`; }
    const now = Date.now();
    return `<div class="thumbs">${state.files.map((f) => `<div class="thumb" data-act="preview" data-id="${esc(f.id)}">
      <div class="pic">${f.src ? `<img loading="lazy" src="${esc(f.src)}" alt="">` : `<span class="${f.kind}">${f.kind === 'pdf' ? 'PDF' : 'XLS'}</span>`}</div>
      <div class="cap"><b>${esc(f.name)}</b>${now - f.mtime < 3600000 ? ` <span class="badge run">${esc(T('pNew'))}</span>` : ''}<small>${esc(f.source)} · ${esc(resetText(f.mtime))}</small></div>
    </div>`).join('')}</div>`;
  }

  const draw = () => { if (last) { root.innerHTML = { accounts, previews }[window.KIND](last); } };

  /** Choosing a colour happens here in the panel; the editor hears of it only on Save. */
  function pickColor(t) {
    const act = t.dataset.act;
    if (act === 'color') {
      const a = last.accounts.find((x) => x.id === t.dataset.id);
      picking = picking && picking.id === a.id ? null : { id: a.id, color: (a.color || TOOLS[a.tool].color).toLowerCase() };
    } else if (act === 'swatch') {
      picking.color = t.dataset.color;
    } else {
      if (act === 'colorSave') { vscode.postMessage({ type: 'color', id: picking.id, color: picking.color }); }
      picking = null;
    }
    draw();
  }

  document.addEventListener('click', (e) => {
    if (e.target.closest('input[type=color]')) { pickerOpen = true; return; }
    // A picker closed without a new colour says nothing: the next click anywhere ends the wait.
    const waited = pickerOpen;
    pickerOpen = false;
    const t = e.target.closest('[data-act]');
    if (!t) { if (waited) { draw(); } return; }
    e.stopPropagation();
    if (['color', 'swatch', 'colorSave', 'colorCancel'].includes(t.dataset.act)) { pickColor(t); return; }
    vscode.postMessage({ type: t.dataset.act, id: t.dataset.id, peer: t.dataset.peer });
  });

  // The user's own colour: the card follows the picker as it moves, and is redrawn once it closes.
  document.addEventListener('input', (e) => {
    if (!picking || !e.target.matches('input[type=color]')) { return; }
    picking.color = e.target.value.toLowerCase();
    const card = e.target.closest('.card');
    card.style.borderLeftColor = picking.color;
    for (const sw of card.querySelectorAll('.swatch')) { sw.classList.toggle('on', sw.classList.contains('own')); }
    e.target.parentElement.style.background = picking.color;
  });
  document.addEventListener('change', (e) => {
    if (e.target.matches('input[type=color]')) { pickerOpen = false; draw(); }
  });

  window.addEventListener('message', (e) => {
    if (e.data.type !== 'state') { return; }
    last = e.data;
    // The account being coloured may be gone by now.
    if (picking && !(last.accounts || []).some((a) => a.id === picking.id)) { picking = null; }
    if (!pickerOpen) { draw(); }
  });

  vscode.postMessage({ type: 'ready' });
})();
