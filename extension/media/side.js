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
        ['remove', 'sRemove'],
      ].filter(Boolean).map(([act, key]) => `<button class="link" data-act="${act}" data-id="${esc(a.id)}">${esc(T(key))}</button>`).join('');
      const read = s && s.windows.length && s.updatedAt ? `<span class="read">${esc(T('sUpdated', new Date(s.updatedAt).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' })))}</span>` : '';
      return `<div class="card">
        <div class="row">${badge(a)}<b class="grow">${esc(TOOLS[a.tool].name)} · ${esc(a.label)}</b>${alert}</div>
        <div class="row sub"><small class="grow">${esc(s && s.email || '')}</small>${s && s.plan ? `<span class="badge">${esc(s.plan)}</span>` : ''}</div>
        ${s ? windows : `<small>${esc(T('sLoading'))}</small>`}
        ${s && s.note ? `<small class="wrap" style="margin-top:5px">${esc(T(s.note))}</small>` : ''}
        ${a.sameAs ? `<small class="wrap warn" style="margin-top:5px">${esc(T('sameAs', a.sameAs))}</small>` : ''}
        <div class="foot">${main}${read}</div>
        <div class="acts">${links}</div>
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

  document.addEventListener('click', (e) => {
    const t = e.target.closest('[data-act]');
    if (!t) { return; }
    e.stopPropagation();
    vscode.postMessage({ type: t.dataset.act, id: t.dataset.id, peer: t.dataset.peer });
  });

  window.addEventListener('message', (e) => {
    if (e.data.type === 'state') { root.innerHTML = { accounts, previews }[window.KIND](e.data); }
  });

  vscode.postMessage({ type: 'ready' });
})();
