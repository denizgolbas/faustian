// The Computers page (machinesui.js): the computers linked to this one, online or since when, what
// each may do here and this one there, its open chats and running agents, messages waiting for it,
// and the actions: pair, rename, unpair, what it may do here, keep accepting, reconnect.
(function () {
  const vscode = acquireVsCodeApi();
  const STR = window.STR || {};
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const locale = STR.lang === 'tr' ? 'tr-TR' : 'en-GB';
  const when = (ms) => (ms ? new Date(ms).toLocaleString(locale, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }) : '');
  const LEVEL = { none: 'mcLevelNone', see: 'mcLevelSee', steer: 'mcLevelSteer', start: 'mcLevelStart' };
  const root = document.getElementById('root');
  let state = null;

  const button = (type, label, id, extra = '') => `<button data-act="${type}"${id ? ` data-id="${esc(id)}"` : ''}${extra}>${esc(label)}</button>`;

  function machine(m) {
    const running = m.chats.filter((x) => x.state === 'running' || x.state === 'permission').length;
    const status = m.online ? T('mcOnline') : m.lastSeen ? T('mcOfflineSince', when(m.since || m.lastSeen)) : T('mcNeverSeen');
    const chats = m.chats.length
      ? m.chats.map((x) => `<div class="mrow" data-act="open" data-key="${esc(x.key)}"><i class="dot" style="background:${x.state === 'running' || x.state === 'permission' ? 'var(--ok)' : 'var(--muted)'}"></i><span class="t">${esc(x.nickname)}</span><span class="m">${esc([x.title, x.toolName && `${x.toolName} · ${x.account}`, x.project].filter(Boolean).join(' · '))}</span></div>`).join('')
      : `<small class="wrap">${esc(m.online ? T('mcNoChatsThere') : '')}</small>`;
    const outbox = m.outbox.map((o) => `<div class="mrow"><span class="m">${esc(T('mcOutbox', m.name, o.text))}</span>${button('withdraw', T('mcOutboxWithdraw'), '', ` data-oid="${esc(o.id)}"`)}</div>`).join('');
    return `<div class="card machine">
      <div class="head"><i class="dot" style="background:${m.online ? 'var(--ok)' : 'var(--muted)'}"></i><b>${esc(m.name)}</b><span class="badge">${esc(status)}</span>${m.chats.length ? `<span class="badge run">${esc(T('mcRunningAgents', running))}</span>` : ''}</div>
      <div class="kv">
        <span>${esc(T('mcCanHere', ''))}</span><span>${esc(T(LEVEL[m.canHere]))}${m.canHere === 'start' && m.foldersHere === 'any' ? ` · ${esc(T('mcFoldersAny'))}` : ''}</span>
        <span></span><span>${esc(T(m.agentsHere ? 'mcAgentsHereOn' : 'mcAgentsHereOff'))}</span>
        <span>${esc(T('mcCanThere', ''))}</span><span>${esc(T(LEVEL[m.canThere]))}</span>
        ${m.startedHere ? `<span></span><span>${esc(T('mcStartedHere', m.startedHere))}</span>` : ''}
        ${m.address ? `<span></span><span>${esc(T('mcAddress', m.address))}</span>` : ''}
        ${m.version ? `<span></span><span>${esc(T('mcVersion', m.version))}</span>` : ''}
        ${m.error && !m.online ? `<span></span><span class="miss">${esc(T('mcError', m.error))}</span>` : ''}
      </div>
      <div class="lab">${esc(T('mcChatsOf', m.name))}</div>${chats}${outbox}
      <div class="btns">${button('grants', T('mcGrants'), m.id)}${button('rename', T('mcRename'), m.id)}${m.online ? '' : button('reconnect', T('mcReconnect'), m.id)}${button('reconnectLink', T('mcReconnectLink'), m.id)}${m.mine ? button('keep', m.keepAccepting ? T('mcKeepAcceptingOff', m.name) : T('mcKeepAccepting', m.name), m.id) : ''}${button('unpair', T('mcUnpair'), m.id)}</div>
    </div>`;
  }

  function draw() {
    if (!state) { return; }
    const a = state.access;
    const pairing = state.pairing ? `<div class="card"><div class="lab">${esc(T('mcPairTitle'))}</div><small class="wrap">${esc(T('mcPairHow'))}</small><code class="wrap">${esc(state.pairing.link)}</code><small>${esc(T('mcPairLeft', Math.max(0, Math.round((state.pairing.expires - Date.now()) / 1000))))}</small><div class="btns">${button('copyLink', T('mcPairCopy'))}</div></div>` : '';
    root.innerHTML = `<div class="mpage">
      <h3>${esc(T('mcComputersTitle'))} <small>${esc(T('mcThisComputer'))}: ${esc(state.name)}</small></h3>
      <small class="wrap">${esc(T('mcComputersHint'))}</small>
      <div class="btns">${button('letIn', T('mcLetIn'))}${button('add', T('mcAdd'))}${button('access', a.on ? T('mcAccessOff') : T('mcAccessOn'))}</div>
      <small>${esc(a.on ? T('mcAccessOnTip', when(a.expiresAt)) : T('mcAccessOffTip'))}</small>
      ${pairing}
      ${state.list.length ? state.list.map(machine).join('') : `<div class="empty">${esc(T('mcNone'))}<br><small>${esc(T('mcNoneHint'))}</small></div>`}
    </div>`;
  }

  document.addEventListener('click', (e) => {
    const el = e.target.closest('[data-act]');
    if (!el) { return; }
    vscode.postMessage({ type: el.dataset.act, id: el.dataset.id, key: el.dataset.key, oid: el.dataset.oid });
  });
  window.addEventListener('message', (e) => { if (e.data.type === 'state') { state = e.data; draw(); } });
  // The pairing link's seconds count down.
  setInterval(() => { if (state && state.pairing) { draw(); } }, 1000);
  vscode.postMessage({ type: 'ready' });
})();
