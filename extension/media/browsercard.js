// The preview panel's browser cards (previewview.js hands them to this file): an address bar, back,
// forward, reload, a load bar, Copy, Open In Browser and a screenshot for the chat, over an area
// where the page shows. The page itself is not in this webview: the editor's integrated browser
// draws it over that area (build/frame/faustian-browser.js, in the workbench page), so sites that
// refuse frames, sign-ins and localhost work as in a browser, and the page keeps its state while
// another card is shown. Without that (an editor built without the patch) the page is shown in a
// frame, as links were before.
(function () {
  'use strict';
  const TOP = 'vscode-file://vscode-app';
  const STR = window.STR || {};
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const isWeb = (u) => /^https?:\/\/[^\s]+$/i.test(String(u || ''));
  const ICON = {
    back: '<svg viewBox="0 0 16 16"><path d="M10 3 5 8l5 5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    forward: '<svg viewBox="0 0 16 16"><path d="m6 3 5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    reload: '<svg viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.5-3.6M13 2.5V5h-2.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    copy: '<svg viewBox="0 0 16 16"><rect x="5.5" y="5.5" width="8" height="8" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M10.5 3.5v-.5A1.5 1.5 0 0 0 9 1.5H4A1.5 1.5 0 0 0 2.5 3v5A1.5 1.5 0 0 0 4 9.5h.5" fill="none" stroke="currentColor" stroke-width="1.3"/></svg>',
    shot: '<svg viewBox="0 0 16 16"><path d="M2.5 5.5A1.5 1.5 0 0 1 4 4h1.5l1-1.5h3l1 1.5H12a1.5 1.5 0 0 1 1.5 1.5v6A1.5 1.5 0 0 1 12 13H4a1.5 1.5 0 0 1-1.5-1.5z" fill="none" stroke="currentColor" stroke-width="1.3"/><circle cx="8" cy="8.5" r="2.3" fill="none" stroke="currentColor" stroke-width="1.3"/></svg>',
    external: '<svg viewBox="0 0 16 16"><path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M11.5 9.5v3a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    globe: '<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.2"/><path d="M2 8h12M8 2c2 2 2 10 0 12M8 2c-2 2-2 10 0 12" fill="none" stroke="currentColor" stroke-width="1.2"/></svg>',
  };

  let api = null;
  /** Where the preview is drawn: the page (its own tab), or its box in the shell's page. */
  let scope = document;
  /** Whether the editor's browser is there: null until its answer, then true or false. */
  let bridge = null;
  const waiting = [];
  /** What each card's page last reported: url, title, loading, back/forward, error, favicon, still. */
  const live = new Map();
  /** What each card last told the extension (its address and title), so it is told only changes. */
  const told = new Map();
  /** The card shown: { id, key, url, main, ro, frame, agent, stopped }. */
  let shown = null;
  /** The agents' cards (agentbrowser.js): id → { agent: its session, stopped }. */
  const marks = new Map();

  const toTop = (m) => { try { window.top.postMessage({ ...m, t: Date.now() }, TOP); } catch { /* no editor around */ } };

  function hello() {
    let tries = 0;
    const ask = () => { if (bridge !== null) { return; } if (tries++ >= 5) { answer(false); return; } toTop({ faustianBrowser: 'hello' }); setTimeout(ask, 300); };
    ask();
  }
  function answer(ok) {
    if (bridge !== null) { return; }
    bridge = !!ok;
    // The extension hands agents' steps through this page only once it knows the browser is there.
    if (api) { api.postMessage({ type: 'browserReady', ok: bridge }); }
    for (const f of waiting.splice(0)) { f(); }
  }
  /** The page's way to the extension, from the start (an agent's step may come before any card is shown). */
  function init(vscodeApi, root) {
    api = vscodeApi;
    if (root) { scope = root; }
    if (bridge !== null) { api.postMessage({ type: 'browserReady', ok: bridge }); }
  }
  /** An agent's step (agentbrowser.js), handed on to the editor's browser; its answer comes back as 'agent'. */
  function agent(m) {
    const fail = (error) => { if (api) { api.postMessage({ type: 'browserAgentDone', rid: m.rid, ok: false, error }); } };
    if (typeof m.rid !== 'string' || !/^[A-Za-z0-9-]{4,60}$/.test(m.rid)) { return; }
    if (bridge !== true) { fail('the editor\'s browser is not there'); return; }
    if (m.agent || m.op === 'open') { marks.set(String(m.id), { agent: String(m.session || ''), stopped: false }); }
    toTop({ faustianBrowser: 'agent', rid: m.rid, op: String(m.op), id: String(m.id), session: String(m.session || ''),
      ...(m.url !== undefined ? { url: String(m.url) } : {}), ...(m.args !== undefined ? { args: m.args } : {}), ...(m.released ? { released: true } : {}) });
  }
  const whenKnown = (f) => { if (bridge === null) { waiting.push(f); } else { f(); } };

  const hostOf = (u) => { try { return new URL(u).host; } catch { return ''; } };
  const stateOf = (b) => ({ url: b.url || '', title: b.title || '', ...(live.get(b.id) || {}) });
  const captionOf = (st) => st.title || hostOf(st.url) || T('browserBlank');

  /** The strip card of a browser card: the page's last picture (or its icon and host) and title. */
  function card(b) {
    if (b.agent) { marks.set(b.id, { agent: b.agent, stopped: !!b.stopped }); }
    const mark = marks.get(b.id);
    const st = stateOf(b);
    const pic = st.still ? `<img src="${esc(st.still)}" alt="">` : `<span class="bhost">${st.favicon ? `<img class="bfav" src="${esc(st.favicon)}" alt="">` : ICON.globe}<small>${esc(hostOf(st.url) || T('browserBlank'))}</small></span>`;
    return `<div class="card bcard" data-file="${esc(b.key)}"><button class="dkx bx" data-bclose="${esc(b.key)}" title="${esc(T('browserClose'))}">×</button><div class="thumb bthumb">${pic}${st.loading ? '<i class="bspin"></i>' : ''}</div><div class="cap">${mark ? `<span class="bbadge${mark.stopped ? ' off' : ''}" title="${esc(T(mark.stopped ? 'browserAgentStopped' : 'browserAgentUsing'))}">${esc(T('browserAgentBadge'))}</span>` : ''}${esc(captionOf(st))}</div></div>`;
  }
  /** The strip's "+": a new browser card. */
  const plus = () => `<button class="bplus" data-act="newBrowser" title="${esc(T('browserNewTip'))}">+ ${esc(T('browserTitle'))}</button>`;

  function redrawCard(id) {
    const old = scope.querySelector(`#strip .bcard[data-file="${CSS.escape(`web:${id}`)}"]`);
    if (!old) { return; }
    const on = old.classList.contains('on');
    old.outerHTML = card({ id, key: `web:${id}`, url: (live.get(id) || {}).url || '' });
    const now = scope.querySelector(`#strip .bcard[data-file="${CSS.escape(`web:${id}`)}"]`);
    if (now) { now.classList.toggle('on', on); }
  }

  /**
   * Where the card's page goes, in this page's pixels: the card's area cut to what of it is in sight
   * (inside every box that clips it and the page), or null when it is hidden or anything of this
   * page lies over it (in the shell: its menus, panels and dialogs). The page is a native view over
   * the window: it must never cover more than the card shows.
   */
  function rectOf(el) {
    if (!el.isConnected || (typeof el.checkVisibility === 'function' && !el.checkVisibility({ visibilityProperty: true }))) { return null; }
    const r = el.getBoundingClientRect();
    let left = Math.max(0, r.left);
    let top = Math.max(0, r.top);
    let right = Math.min(window.innerWidth, r.right);
    let bottom = Math.min(window.innerHeight, r.bottom);
    for (let p = el.parentElement; p && p !== document.documentElement; p = p.parentElement) {
      const cs = getComputedStyle(p);
      if (cs.overflowX === 'visible' && cs.overflowY === 'visible') { continue; }
      const pr = p.getBoundingClientRect();
      left = Math.max(left, pr.left); top = Math.max(top, pr.top); right = Math.min(right, pr.right); bottom = Math.min(bottom, pr.bottom);
    }
    if (right - left < 4 || bottom - top < 4) { return null; }
    const inset = Math.min(6, (right - left) / 4, (bottom - top) / 4);
    for (const [x, y] of [[(left + right) / 2, (top + bottom) / 2], [left + inset, top + inset], [right - inset, top + inset], [left + inset, bottom - inset], [right - inset, bottom - inset]]) {
      const hit = document.elementFromPoint(x, y);
      if (!hit || !el.contains(hit)) { return null; }
    }
    return { x: Math.round(left), y: Math.round(top), w: Math.round(right - left), h: Math.round(bottom - top) };
  }

  /** What was told the editor's browser last for the card shown ('' after a change of card). */
  let placed = '';
  /**
   * Shows the card's page over its area, or hides it while the area is out of sight or covered.
   * With `again` false (the watch below) it is told only what changed.
   */
  function place(again = true) {
    if (!shown || !bridge) { return; }
    const view = shown.main.querySelector('.bview');
    if (!view) { return; }
    const st = live.get(shown.id) || {};
    const rect = st.error ? null : rectOf(view);
    const key = rect ? `${rect.x},${rect.y},${rect.w},${rect.h}` : 'hidden';
    if (!again && key === placed) { return; }
    placed = key;
    // A page that failed is hidden, so the reason shows in its place; so is one out of sight.
    if (!rect) { toTop({ faustianBrowser: 'hide', id: shown.id }); return; }
    // An agent's card is made again (after a window reload) in the agent's session, never the user's.
    toTop({ faustianBrowser: 'show', id: shown.id, rect, ...(isWeb(shown.url) ? { url: shown.url } : {}), ...(shown.agent ? { agent: shown.agent, ...(shown.stopped ? { released: true } : {}) } : {}) });
  }
  // Something of the page may come over the card, or move it, without a resize (the shell's menus,
  // a column drawn again): checked a few times a second while a card is shown.
  setInterval(() => { if (shown && bridge) { place(false); } }, 200);

  /** The bar and the area of a card, drawn in the preview's main area. */
  function show(c, main, vscodeApi) {
    api = vscodeApi;
    // The card shown already (the strip was drawn again): its bar stays, with what is being typed.
    if (c.agent) { marks.set(c.id, { agent: c.agent, stopped: !!c.stopped }); }
    if (shown && shown.id === c.id && shown.main === main && main.className === 'browser' && main.querySelector('.bbar')) { shown.stopped = !!c.stopped; place(); paint(); return; }
    if (shown && shown.id !== c.id) { leave(); }
    if (shown) { shown.ro.disconnect(); }
    main.className = 'browser';
    main.onclick = null;
    const btn = (act, icon, title) => `<button class="bbtn" data-b="${act}" title="${esc(T(title))}" aria-label="${esc(T(title))}">${ICON[icon]}</button>`;
    main.innerHTML = `<div class="bbar">${btn('back', 'back', 'browserBack')}${btn('forward', 'forward', 'browserForward')}${btn('reload', 'reload', 'browserReload')}`
      + `<form class="baddr"><input type="text" spellcheck="false" autocomplete="off" placeholder="${esc(T('browserAddress'))}"></form>`
      + `${btn('copy', 'copy', 'browserCopy')}${btn('shot', 'shot', 'browserShot')}${btn('external', 'external', 'browserExternal')}</div>`
      + '<div class="bagent" hidden><span class="bagentdot"></span><span class="bagenttext"></span>'
      + `<button class="bagentstop" data-b="agentStop" title="${esc(T('browserAgentStopTip'))}">${esc(T('browserAgentStop'))}</button></div>`
      + '<div class="bload"></div><div class="bview"><div class="bnote"></div></div>';
    const ro = new ResizeObserver(() => place());
    const mark = marks.get(c.id);
    shown = { id: c.id, key: c.file, url: (live.get(c.id) || {}).url || c.url || '', main, ro, frame: null, agent: mark ? mark.agent : '', stopped: !!(mark && mark.stopped) };
    const view = main.querySelector('.bview');
    ro.observe(view);
    const input = main.querySelector('input');
    main.querySelector('form').onsubmit = (e) => { e.preventDefault(); const v = input.value.trim(); if (v) { api.postMessage({ type: 'browserGo', key: c.file, input: v }); input.blur(); } };
    input.onfocus = () => input.select();
    input.onkeydown = (e) => { if (e.key === 'Escape') { input.value = (live.get(c.id) || {}).url || shown.url || ''; input.blur(); } };
    main.querySelector('.bagentstop').onclick = () => { if (shown && shown.agent && !shown.stopped) { api.postMessage({ type: 'browserAgentStop', key: shown.key }); } };
    main.querySelector('.bbar').onclick = (e) => {
      const b = e.target.closest('[data-b]');
      if (!b || !shown) { return; }
      const url = (live.get(shown.id) || {}).url || shown.url;
      const act = b.dataset.b;
      if (act === 'copy' || act === 'external') { if (isWeb(url)) { api.postMessage({ type: act === 'copy' ? 'browserCopy' : 'browserExternal', url }); } return; }
      if (!bridge) {
        // In a frame only reload can be done here (its history is the site's own).
        const f = shown.frame;
        if (act === 'reload' && f) { f.src = f.src; }
        return;
      }
      if (act === 'back' || act === 'forward' || act === 'reload') { toTop({ faustianBrowser: act, id: shown.id }); }
      else if (act === 'shot') { toTop({ faustianBrowser: 'shot', id: shown.id }); }
    };
    paint();
    whenKnown(() => {
      if (!shown || shown.id !== c.id) { return; }
      if (bridge) { place(); }
      else if (isWeb(shown.url)) { frameIn(view, shown.url); }
      paint();
    });
    if (!shown.url) { setTimeout(() => input.focus(), 0); }
  }

  /** Without the editor's browser: the page in a frame, which some sites refuse. */
  function frameIn(view, url) {
    view.innerHTML = `<div class="bnote fallback">${esc(T('browserFallback'))}</div><iframe sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-modals allow-downloads" referrerpolicy="no-referrer"></iframe>`;
    shown.frame = view.querySelector('iframe');
    shown.frame.src = url;
    live.set(shown.id, { ...(live.get(shown.id) || {}), url });
  }

  /** The bar as the page's state says: its address, the buttons it allows, the load bar, a failure. */
  function paint() {
    if (!shown) { return; }
    const st = live.get(shown.id) || { url: shown.url };
    const m = shown.main;
    const input = m.querySelector('input');
    if (input && document.activeElement !== input) { input.value = st.url || shown.url || ''; }
    const set = (act, on) => { const b = m.querySelector(`[data-b="${act}"]`); if (b) { b.disabled = !on; } };
    set('back', bridge && st.canGoBack);
    set('forward', bridge && st.canGoForward);
    set('reload', !!(st.url || shown.url));
    set('shot', bridge && !!st.url);
    set('copy', isWeb(st.url || shown.url));
    set('external', isWeb(st.url || shown.url));
    const small = scope.querySelector('#head small');
    if (small) { small.textContent = `${T('browserTitle')} · ${hostOf(st.url || shown.url) || T('browserBlank')}`; }
    // An agent's card says so, and offers to take it back while the agent has it.
    const ag = m.querySelector('.bagent');
    if (ag) {
      ag.hidden = !shown.agent;
      ag.classList.toggle('off', !!shown.stopped);
      ag.querySelector('.bagenttext').textContent = T(shown.stopped ? 'browserAgentStopped' : 'browserAgentUsing');
      ag.querySelector('.bagentstop').hidden = !!shown.stopped;
    }
    const load = m.querySelector('.bload');
    if (load) { load.classList.toggle('on', !!st.loading); }
    const view = m.querySelector('.bview');
    if (view && bridge) {
      view.style.backgroundImage = st.still && !st.error ? `url("${st.still}")` : '';
      const note = view.querySelector('.bnote');
      if (note) { note.textContent = st.error ? T('browserFailed', st.error) : st.url ? T('browserCovered') : ''; note.classList.toggle('err', !!st.error); }
    }
  }

  /** Another card is shown: this page is hidden (and kept, with its state). */
  function leave() {
    if (!shown) { return; }
    shown.ro.disconnect();
    if (bridge) { toTop({ faustianBrowser: 'hide', id: shown.id }); }
    shown = null;
  }

  /** The extension turned what was typed into an address. */
  function nav(key, url) {
    if (!shown || shown.key !== key || !isWeb(url)) { return; }
    shown.url = url;
    if (bridge) {
      const st = live.get(shown.id) || {};
      live.set(shown.id, { ...st, url, error: '' });
      place();
      toTop({ faustianBrowser: 'go', id: shown.id, url });
    } else {
      const view = shown.main.querySelector('.bview');
      if (shown.frame) { shown.frame.src = url; live.set(shown.id, { ...(live.get(shown.id) || {}), url }); } else if (view) { frameIn(view, url); }
    }
    paint();
  }

  /** A card the extension did not keep (no room for a popup): its page goes. */
  const drop = (id) => { live.delete(id); toTop({ faustianBrowser: 'close', id }); };
  /** A card closed: its page goes with it. */
  const close = (key) => { const id = String(key).slice(4); if (shown && shown.key === key) { leave(); } live.delete(id); if (bridge) { toTop({ faustianBrowser: 'close', id }); } };

  window.addEventListener('message', (e) => {
    const d = e.data;
    if (e.source !== window.top || !d || typeof d !== 'object' || typeof d.faustianBrowserEvent !== 'string') { return; }
    if (d.faustianBrowserEvent === 'hello') { answer(d.ok === true); return; }
    if (d.faustianBrowserEvent === 'agent') {
      if (api && typeof d.rid === 'string') { api.postMessage({ type: 'browserAgentDone', rid: d.rid, ok: d.ok === true, data: d.data && typeof d.data === 'object' ? d.data : {}, error: String(d.error || '') }); }
      return;
    }
    const id = String(d.id || '');
    if (!/^[A-Za-z0-9-]{8,64}$/.test(id)) { return; }
    if (d.faustianBrowserEvent === 'state') {
      const before = live.get(id) || {};
      const st = { ...before, url: String(d.url || ''), title: String(d.title || ''), loading: !!d.loading, canGoBack: !!d.canGoBack, canGoForward: !!d.canGoForward, error: String(d.error || ''), favicon: String(d.favicon || '') };
      live.set(id, st);
      const last = told.get(id);
      if (api && isWeb(st.url) && (!last || last.url !== st.url || last.title !== st.title)) { told.set(id, { url: st.url, title: st.title }); api.postMessage({ type: 'browserState', key: `web:${id}`, url: st.url, title: st.title }); }
      if (shown && shown.id === id) {
        if (isWeb(st.url)) { shown.url = st.url; }
        // A page that failed, or came back from failing, is hidden or shown again.
        if (!!before.error !== !!st.error) { place(); }
        paint();
      }
      if (before.title !== st.title || before.url !== st.url || before.loading !== st.loading || before.favicon !== st.favicon) { redrawCard(id); }
    } else if (d.faustianBrowserEvent === 'still' && typeof d.src === 'string' && d.src.startsWith('data:image/jpeg;base64,')) {
      live.set(id, { ...(live.get(id) || {}), still: d.src });
      redrawCard(id);
      if (shown && shown.id === id) { paint(); }
    } else if (d.faustianBrowserEvent === 'popup' && api) {
      api.postMessage({ type: 'browserPopup', id, url: String(d.url || ''), parent: String(d.parent || '') });
    } else if (d.faustianBrowserEvent === 'closed' && api) {
      api.postMessage({ type: 'browserClose', key: `web:${id}` });
    } else if (d.faustianBrowserEvent === 'shot' && api && typeof d.data === 'string') {
      api.postMessage({ type: 'browserShot', key: `web:${id}`, data: d.data, title: String(d.title || ''), url: String(d.url || '') });
    } else if (d.faustianBrowserEvent === 'refused' || d.faustianBrowserEvent === 'evicted') {
      // No room for another page in this window (refused), or this one made room for another
      // (evicted): it is made again from its address when its card is shown.
      if (d.faustianBrowserEvent === 'refused' && shown && shown.id === id) { const note = shown.main.querySelector('.bnote'); if (note) { note.textContent = T('browserTooMany'); } }
      const st = live.get(id);
      if (st) { live.set(id, { url: st.url, title: st.title, still: st.still }); }
    } else if (d.faustianBrowserEvent === 'failed' && api) {
      if (d.op === 'shot') { api.postMessage({ type: 'browserShotFailed', error: String(d.error || '') }); }
    }
  });
  // The page's area moves with the window as well as with the panel.
  window.addEventListener('resize', () => place());
  hello();

  window.FaustianBrowser = { init, agent, card, plus, show, leave, nav, drop, close, relayout: () => place(), urlOf: (key) => { const id = String(key).slice(4); return (live.get(id) || {}).url || ''; }, ready: () => bridge };
})();
