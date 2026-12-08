// Side panels: the open agents and the accounts. One script draws both; `window.KIND` says which.
(function () {
  const vscode = acquireVsCodeApi();
  const STR = window.STR || {};
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  const TOOLS = { claude: { name: 'Claude Code', color: '#d97757' }, codex: { name: 'Codex', color: '#10a37f' }, gemini: { name: 'Gemini CLI', color: '#4f8cfa' } };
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

  function agents(state) {
    const STATES = { starting: ['stStarting', ''], idle: ['stIdle', ''], running: ['stRunning', 'run'], permission: ['stPermission', 'wait'], failed: ['stFailed', 'bad'] };
    const list = state.agents.map((g) => {
      const st = STATES[g.state] || ['stIdle', ''];
      const busy = g.state === 'running' || g.state === 'permission';
      return `<div class="card click ${g.active ? 'sel' : ''}" data-act="open" data-id="${g.id}">
        <div class="row"><b class="grow">${esc(g.nickname)}</b><span class="badge ${st[1]}">${esc(T(st[0]))}</span></div>
        <div class="row"><span class="dot" style="background:${TOOLS[g.tool].color}"></span><small class="grow">${esc(TOOLS[g.tool].name)} · ${esc(g.label)}</small></div>
        ${g.topic ? `<small>${esc(g.topic)}</small>` : ''}
        <small>${g.model ? esc(g.model) + ' · ' : ''}${esc(g.place)}</small>
        ${state.agents.length > 1 ? `<div class="links"><span>${esc(T('lTalksWith'))}</span>${state.agents.filter((o) => o.id !== g.id).map((o) => `<button class="chip ${g.links.includes(o.id) ? 'on' : ''}" data-act="link" data-id="${g.id}" data-peer="${o.id}">${g.links.includes(o.id) ? '✓ ' : ''}${esc(o.nickname)}</button>`).join('')}</div>` : ''}
        <div class="btns">${state.agents.length > 1 ? `<button data-act="pick-from" data-id="${g.id}">${esc(T('mMessage'))}</button>` : ''}${busy ? `<button data-act="stop" data-id="${g.id}">${esc(T('sStop'))}</button>` : ''}<button data-act="close" data-id="${g.id}">${esc(T('sClose'))}</button></div>
      </div>`;
    }).join('');
    return (list || `<div class="empty">${esc(T('sNoAgents'))}</div>`) + `<button class="pri wide" data-act="new">${esc(T('sNew'))}</button>` + messaging(state);
  }

  /** The messaging box: pick the sending and the receiving agent, type the message, send. */
  function messaging(state) {
    const options = (skip) => state.agents.map((g) => `<option value="${g.id}">${esc(g.nickname)} · ${esc(TOOLS[g.tool].name)}</option>`).join('');
    const body = state.agents.length < 2
      ? `<small class="wrap">${esc(T('mNeedTwo'))}</small>`
      : `<div class="pair"><label>${esc(T('mFrom'))}<select id="from">${options()}</select></label><label>${esc(T('mTo'))}<select id="to">${options()}</select></label></div>
         <textarea id="msg" rows="3" placeholder="${esc(T('mPlaceholder'))}"></textarea>
         <button class="pri wide" data-act="relay">${esc(T('mSend'))}</button>
         <small class="wrap" style="margin-top:6px">${esc(T('mHint'))}</small>`;
    return `<div class="card msg"><div class="row"><b>${esc(T('mTitle'))}</b></div>${body}</div>`;
  }

  /** What the user picked and typed in the messaging box, kept across redraws. */
  const draft = { from: null, to: null, text: '' };

  function keepDraft() {
    const from = document.getElementById('from'), to = document.getElementById('to'), msg = document.getElementById('msg');
    if (from) { draft.from = from.value; draft.to = to.value; draft.text = msg.value; }
  }

  function restoreDraft(state) {
    const from = document.getElementById('from'), to = document.getElementById('to'), msg = document.getElementById('msg');
    if (!from) { return; }
    const ids = state.agents.map((g) => g.id);
    from.value = ids.includes(draft.from) ? draft.from : ids[0];
    // Never offer the same agent on both sides by default.
    to.value = ids.includes(draft.to) && draft.to !== from.value ? draft.to : ids.find((id) => id !== from.value);
    msg.value = draft.text;
  }

  function accounts(state) {
    const list = state.accounts.map((a) => {
      const s = a.status;
      const windows = s ? s.windows.map((w) => `<div class="urow"><span>${esc(T(w.name))}</span><span>${Math.round(w.percent)}%${w.resetsAt ? ' · ' + esc(T('sResets', resetText(w.resetsAt))) : ''}</span></div><div class="bar"><i style="width:${Math.min(w.percent, 100)}%;background:${level(w.percent)}"></i></div>`).join('') : '';
      const over = s && s.windows.some((w) => w.percent >= 80);
      return `<div class="card">
        <div class="row"><span class="dot" style="background:${TOOLS[a.tool].color}"></span><b class="grow">${esc(TOOLS[a.tool].name)} · ${esc(a.label)}</b>${s && s.plan ? `<span class="badge">${esc(s.plan)}</span>` : ''}</div>
        ${s && s.email ? `<small>${esc(s.email)}</small>` : ''}
        ${s ? windows : `<small>${esc(T('sLoading'))}</small>`}
        ${s && s.note ? `<small class="wrap" style="margin-top:5px">${esc(T(s.note))}</small>` : ''}
        <div class="btns">${!s || s.auth === 'ok' ? `<button class="pri" data-act="start" data-id="${esc(a.id)}">${esc(T('sStart'))}</button>` : `<button class="pri" data-act="login" data-id="${esc(a.id)}">${esc(T('sSignIn'))}</button>`}${a.isDefault ? '' : `<button data-act="remove" data-id="${esc(a.id)}">${esc(T('sRemove'))}</button>`}${over ? `<span class="badge bad">${esc(T('sOver80'))}</span>` : ''}</div>
      </div>`;
    }).join('');
    return (list || `<div class="empty">${esc(T('sNoAccounts'))}</div>`) + `<button class="wide" data-act="add">${esc(T('sAddAccount'))}</button>`;
  }

  function previews(state) {
    if (!state.files.length) { return `<div class="empty">${esc(T('pEmpty'))}</div>`; }
    const now = Date.now();
    return `<div class="thumbs">${state.files.map((f) => `<div class="thumb" data-act="preview" data-id="${esc(f.id)}">
      <div class="pic">${f.src ? `<img loading="lazy" src="${esc(f.src)}" alt="">` : '<span>PDF</span>'}</div>
      <div class="cap"><b>${esc(f.name)}</b>${now - f.mtime < 3600000 ? ` <span class="badge run">${esc(T('pNew'))}</span>` : ''}<small>${esc(f.source)} · ${esc(resetText(f.mtime))}</small></div>
    </div>`).join('')}</div>`;
  }

  document.addEventListener('click', (e) => {
    const t = e.target.closest('[data-act]');
    if (!t) { return; }
    e.stopPropagation();
    if (t.dataset.act === 'pick-from') {
      const from = document.getElementById('from'), to = document.getElementById('to');
      from.value = t.dataset.id;
      if (to.value === from.value) { to.value = [...to.options].map((o) => o.value).find((v) => v !== from.value); }
      document.getElementById('msg').focus();
      return;
    }
    if (t.dataset.act === 'relay') {
      const from = document.getElementById('from').value, to = document.getElementById('to').value, msg = document.getElementById('msg');
      if (!msg.value.trim() || from === to) { msg.focus(); return; }
      vscode.postMessage({ type: 'relay', from, to, text: msg.value.trim() });
      msg.value = '';
      draft.text = '';
      return;
    }
    vscode.postMessage({ type: t.dataset.act, id: t.dataset.id, peer: t.dataset.peer });
  });

  window.addEventListener('message', (e) => {
    if (e.data.type === 'state') {
      keepDraft();
      root.innerHTML = { agents, accounts, previews }[window.KIND](e.data);
      restoreDraft(e.data);
    }
  });

  vscode.postMessage({ type: 'ready' });
})();
