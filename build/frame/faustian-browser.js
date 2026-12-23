// The preview panel's browser cards (extension/media/previewview.js), shown by the editor's own
// integrated browser: each card is one of its pages (an Electron WebContentsView in the browser's own
// session, `persist:vscode-browser`, never the workbench's), laid over the card's area of the
// preview. Sites that refuse to be framed, sign-ins and localhost all work as in a browser, since
// the page is not inside the webview at all. build/patch-browser.js hands the editor's browser
// service to this script (`__faustianBrowserViews`) and loads it into the workbench page.
//
// Runs in workbench.html, the most privileged page of the window, so it trusts little:
// - it hears only Faustian webviews' own pages (the frame that sent a message must be the content of
//   a Faustian webview iframe), and checks every message against a fixed schema;
// - a page can only open http(s) addresses (and about:blank), only in pages it opened here, and only
//   inside its own webview's rectangle: a card can never cover the rest of the editor;
// - it draws nothing and hides a page whenever anything of the editor's covers its area (menus,
//   quick input, dialogs, hovers, notifications, the shell's drawn areas) or the webview is hidden.
(function () {
  'use strict';
  const OPS = ['hello', 'show', 'hide', 'go', 'back', 'forward', 'reload', 'close', 'shot', 'focus'];
  /** A page's id: the cards make their own; pages a card opened (popups) have the editor's. */
  const ID = /^[A-Za-z0-9-]{8,64}$/;
  const MAX_VIEWS = 24;
  const MAX_URL = 8192;
  /** The editor's parts that float over everything (as its own browser editor lists them). */
  const OVERLAYS = ['monaco-menu-container', 'action-list-submenu-panel', 'quick-input-widget', 'monaco-hover', 'editor-widget', 'suggest-details-container',
    'monaco-dialog-modal-block', 'monaco-modal-editor-block', 'notifications-center', 'notification-toast-container', 'spotlight-overlay', 'context-view'];

  // --- schema ---------------------------------------------------------------------------------
  const only = (o, keys) => o && typeof o === 'object' && !Array.isArray(o) && Object.keys(o).every((k) => keys.includes(k));
  const num = (v, lo, hi) => typeof v === 'number' && Number.isFinite(v) && v >= lo && v <= hi;
  /** An address a page may open: http(s), or about:blank for a new card. */
  function validUrl(u) {
    if (typeof u !== 'string' || !u || u.length > MAX_URL) { return false; }
    if (u === 'about:blank') { return true; }
    try { const p = new URL(u); return (p.protocol === 'http:' || p.protocol === 'https:') && !!p.hostname; } catch { return false; }
  }
  const validRect = (r) => only(r, ['x', 'y', 'w', 'h']) && num(r.x, -1, 20000) && num(r.y, -1, 20000) && num(r.w, 0, 20000) && num(r.h, 0, 20000);
  /** A message from a card. */
  function valid(d) {
    if (!only(d, ['faustianBrowser', 'id', 'url', 'rect', 't'])) { return false; }
    if (!OPS.includes(d.faustianBrowser)) { return false; }
    if (d.t !== undefined && !num(d.t, 0, 1e14)) { return false; }
    if (d.faustianBrowser === 'hello') { return d.id === undefined && d.url === undefined && d.rect === undefined; }
    if (typeof d.id !== 'string' || !ID.test(d.id)) { return false; }
    if (d.url !== undefined && !validUrl(d.url)) { return false; }
    if (d.faustianBrowser === 'go' && d.url === undefined) { return false; }
    if (d.faustianBrowser === 'show') { return validRect(d.rect); }
    return d.rect === undefined;
  }

  /**
   * Where a card's page goes in the window: its area, given by the card in its own page's pixels,
   * moved by where its webview is and cut to the webview, so it never covers anything else.
   * @param {{left:number, top:number, right:number, bottom:number}} frame the webview's rectangle
   * @param {{x:number, y:number, w:number, h:number}} rect the card's area in its page
   * @returns {{x:number, y:number, width:number, height:number}|null} null when too small to show
   */
  function place(frame, rect) {
    const left = Math.max(frame.left, frame.left + rect.x);
    const top = Math.max(frame.top, frame.top + rect.y);
    const right = Math.min(frame.right, frame.left + rect.x + rect.w);
    const bottom = Math.min(frame.bottom, frame.top + rect.y + rect.h);
    if (right - left < 4 || bottom - top < 4) { return null; }
    return { x: Math.round(left), y: Math.round(top), width: Math.round(right - left), height: Math.round(bottom - top) };
  }
  const overlaps = (a, b) => a.left < b.x + b.width && a.right > b.x && a.top < b.y + b.height && a.bottom > b.y;

  /** A page's state as the card is told it: plain values, cut. */
  function stateOf(id, m) {
    const err = m.error;
    const favicon = typeof m.favicon === 'string' && m.favicon.length <= 65536 && /^(data:image\/|https?:)/.test(m.favicon) ? m.favicon : '';
    return {
      faustianBrowserEvent: 'state', id,
      url: String(m.url || '').slice(0, MAX_URL), title: String(m.title || '').slice(0, 300),
      loading: !!m.loading, canGoBack: !!m.canGoBack, canGoForward: !!m.canGoForward,
      error: err ? String(err.errorDescription || err.message || err.description || err).slice(0, 300) : '',
      favicon,
    };
  }

  /** Bytes (the editor's VSBuffer or a Uint8Array) as base64. */
  function base64(buf) {
    const bytes = buf && buf.buffer instanceof Uint8Array ? buf.buffer : buf instanceof Uint8Array ? buf : new Uint8Array(0);
    let s = '';
    for (let i = 0; i < bytes.length; i += 0x8000) { s += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000)); }
    return typeof btoa === 'function' ? btoa(s) : Buffer.from(s, 'binary').toString('base64');
  }

  // Tests (test/preview-browser.test.js) load this file in Node: they get the pure parts.
  if (typeof document === 'undefined') {
    if (typeof module !== 'undefined') { module.exports = { valid, validUrl, place, overlaps, stateOf, base64, OPS }; }
    return;
  }

  const WEBVIEW = 'iframe.webview[src*="extensionId=faustian.faustian&"]';
  /** The pages of the cards: id → { id, source, frame, rect, want, shown, placed, model, subs }. */
  const views = new Map();
  let raf = 0;
  let hooked = false;

  /** The editor's browser service, once it is there (patch-browser.js). */
  function api() {
    const a = globalThis.__faustianBrowserViews;
    if (!a || !a.service) { return null; }
    if (!hooked) {
      hooked = true;
      try {
        // The cards' pages are not the editor's browser tabs: left out of its tab lists…
        a.service.registerContextualFilter({ include: (input) => !views.has(input.id) });
        // …and a page a card opened (a popup, a sign-in window) becomes a card of its own.
        a.service.registerOpenHandler({ shouldOpenEditor: (input, owner, req) => !(req && req.parentViewId && views.has(req.parentViewId) && adopt(input, req)) });
      } catch (err) { console.warn('[faustian-browser] hooks', err); }
    }
    return a;
  }

  function frameOf(source) {
    for (const f of document.querySelectorAll(WEBVIEW)) {
      try { if (source && source.parent === f.contentWindow && source !== f.contentWindow) { return f; } } catch { /* cross-origin */ }
    }
    return null;
  }
  const tell = (v, msg) => { try { v.source.postMessage(msg, '*'); } catch { /* the card went */ } };

  /**
   * The page of a card: made the first time (loading its address), then kept while the window is
   * open. With as many pages as a window keeps, the one hidden longest goes; its card makes it again
   * (from its address) when it is shown next.
   */
  async function viewOf(id, url, source, frame) {
    let v = views.get(id);
    if (!v) {
      if (views.size >= MAX_VIEWS) {
        const old = [...views.values()].filter((x) => !x.want && x.model).sort((a, b) => a.usedAt - b.usedAt)[0];
        if (!old) { return null; }
        tell(old, { faustianBrowserEvent: 'evicted', id: old.id });
        drop(old);
        api().service._browserViewService.destroyBrowserView(old.id).catch(() => {});
      }
      v = { id, source, frame, rect: null, want: false, shown: false, placed: '', model: null, subs: [], usedAt: Date.now() };
      views.set(id, v);
      const input = api().service.getOrCreateLazy({ id, url: url && url !== 'about:blank' ? url : undefined });
      const model = await input.resolve();
      if (!views.has(id)) { return null; }
      watch(v, model);
      v.fresh = true;
    }
    v.source = source;
    v.frame = frame;
    v.usedAt = Date.now();
    return v;
  }

  function watch(v, model) {
    v.model = model;
    const send = () => tell(v, stateOf(v.id, model));
    for (const ev of ['onDidNavigate', 'onDidChangeLoadingState', 'onDidChangeTitle', 'onDidChangeFavicon']) {
      if (typeof model[ev] === 'function') { v.subs.push(model[ev](send)); }
    }
    // The editor's shortcuts pressed while the page has the focus come back here, as in its own
    // browser tabs; they are handed to the editor as a key press.
    if (typeof model.onDidKeyCommand === 'function') {
      v.subs.push(model.onDidKeyCommand((e) => { try { (document.activeElement || document.body).dispatchEvent(new KeyboardEvent('keydown', { ...e, bubbles: true, cancelable: true })); } catch { /* ignored */ } }));
    }
    if (typeof model.onDidClose === 'function') { v.subs.push(model.onDidClose(() => { tell(v, { faustianBrowserEvent: 'closed', id: v.id }); drop(v); })); }
    send();
  }

  /** A popup of a card's page: kept as a page of that card's webview, which makes a card of it. */
  function adopt(input, req) {
    const parent = views.get(req.parentViewId);
    if (!parent || views.size >= MAX_VIEWS || !ID.test(String(input.id))) { return false; }
    const v = { id: input.id, source: parent.source, frame: parent.frame, rect: null, want: false, shown: false, placed: '', model: null, subs: [], usedAt: Date.now() };
    views.set(v.id, v);
    input.resolve().then((model) => { if (views.has(v.id)) { watch(v, model); } }).catch(() => drop(v));
    tell(parent, { faustianBrowserEvent: 'popup', id: v.id, parent: parent.id, url: String(input.url || '').slice(0, MAX_URL) });
    return true;
  }

  function drop(v) {
    views.delete(v.id);
    for (const s of v.subs) { try { s.dispose(); } catch { /* ignored */ } }
    v.subs = [];
  }

  /** Where a card's page is shown now, or null when it must be hidden. */
  function placement(v) {
    const f = v.frame;
    if (!v.rect || !f || !f.isConnected || frameOf(v.source) !== f) { return null; }
    if (typeof f.checkVisibility === 'function' ? !f.checkVisibility({ visibilityProperty: true }) : !f.offsetParent) { return null; }
    const fr = f.getBoundingClientRect();
    const at = place(fr, v.rect);
    if (!at) { return null; }
    // Anything of the editor's over the area hides the page (a native view would cover it).
    for (const cls of OVERLAYS) {
      for (const el of document.getElementsByClassName(cls)) {
        if (el.closest('.browser-container')) { continue; }
        const r = el.getBoundingClientRect();
        if (r.width > 0 && r.height > 0 && overlaps(r, at) && (typeof el.checkVisibility !== 'function' || el.checkVisibility({ visibilityProperty: true }))) { return null; }
      }
    }
    // And so does anything else drawn over it (the shell's areas, a drag): the webview must be what
    // is at its middle and near its corners.
    const inset = Math.min(6, at.width / 4, at.height / 4);
    for (const [x, y] of [[at.x + at.width / 2, at.y + at.height / 2], [at.x + inset, at.y + inset], [at.x + at.width - inset, at.y + inset], [at.x + inset, at.y + at.height - inset], [at.x + at.width - inset, at.y + at.height - inset]]) {
      if (document.elementFromPoint(x, y) !== f) { return null; }
    }
    return at;
  }

  function hideView(v) {
    v.shown = false;
    v.placed = '';
    const m = v.model;
    if (!m) { return; }
    // The card keeps a picture of the page under it, for while the page is hidden.
    if (m.url && typeof m.captureScreenshot === 'function') {
      m.captureScreenshot({ format: 'jpeg', quality: 70 }).then((buf) => tell(v, { faustianBrowserEvent: 'still', id: v.id, src: `data:image/jpeg;base64,${base64(buf)}` })).catch(() => {});
    }
    requestAnimationFrame(() => { if (!v.shown && v.model) { v.model.setVisible(false).catch(() => {}); } });
  }

  function tick() {
    raf = 0;
    const a = api();
    if (!a) { return; }
    let wanted = false;
    for (const v of views.values()) {
      if (!v.model) { if (v.want) { wanted = true; } continue; }
      const at = v.want ? placement(v) : null;
      if (v.want) { wanted = true; }
      if (!at) { if (v.shown) { hideView(v); } continue; }
      const zoom = typeof a.zoom === 'function' ? a.zoom(window) : 1;
      const key = `${at.x},${at.y},${at.width},${at.height},${zoom}`;
      if (key !== v.placed) {
        v.placed = key;
        v.model.layout({ windowId: a.service._mainWindowId, x: at.x, y: at.y, width: at.width, height: at.height, zoomFactor: zoom, cornerRadius: 0 }).catch(() => {});
      }
      if (!v.shown) { v.shown = true; v.model.setVisible(true).catch(() => {}); }
    }
    if (wanted) { raf = requestAnimationFrame(tick); }
  }
  const schedule = () => { if (!raf) { raf = requestAnimationFrame(tick); } };

  window.addEventListener('message', async (e) => {
    const d = e.data;
    if (!d || typeof d !== 'object' || !('faustianBrowser' in d)) { return; }
    if (typeof e.origin !== 'string' || !e.origin.startsWith('vscode-webview://') || !valid(d)) { return; }
    const frame = frameOf(e.source);
    if (!frame) { return; }
    const a = api();
    if (d.faustianBrowser === 'hello') { try { e.source.postMessage({ faustianBrowserEvent: 'hello', ok: !!a }, '*'); } catch { /* gone */ } return; }
    if (!a) { return; }
    try {
      if (d.faustianBrowser === 'show') {
        const v = await viewOf(d.id, d.url, e.source, frame);
        if (!v) { e.source.postMessage({ faustianBrowserEvent: 'refused', id: d.id }, '*'); return; }
        v.rect = d.rect;
        v.want = true;
        // A page made now loads its address by itself; one kept from before (a window reloaded) with
        // nothing loaded gets it here.
        if (v.fresh) { v.fresh = false; } else if (v.model && d.url && d.url !== 'about:blank' && !v.model.url) { await v.model.loadURL(d.url); }
        if (v.model) { tell(v, stateOf(v.id, v.model)); }
        schedule();
        return;
      }
      const v = views.get(d.id);
      // Only the webview that shows a page may steer it.
      if (!v || frameOf(v.source) !== frame) { return; }
      v.source = e.source;
      const m = v.model;
      if (d.faustianBrowser === 'hide') { v.want = false; schedule(); if (v.shown) { hideView(v); } return; }
      if (d.faustianBrowser === 'close') { v.want = false; if (v.shown) { hideView(v); } drop(v); await a.service._browserViewService.destroyBrowserView(d.id); return; }
      if (!m) { return; }
      if (d.faustianBrowser === 'go') { await m.loadURL(d.url); }
      else if (d.faustianBrowser === 'back') { await m.goBack(); }
      else if (d.faustianBrowser === 'forward') { await m.goForward(); }
      else if (d.faustianBrowser === 'reload') { await m.reload(); }
      else if (d.faustianBrowser === 'focus') { await m.focus(); }
      else if (d.faustianBrowser === 'shot') {
        const buf = await m.captureScreenshot({ format: 'png' });
        tell(v, { faustianBrowserEvent: 'shot', id: v.id, data: base64(buf), title: String(m.title || '').slice(0, 120), url: String(m.url || '').slice(0, MAX_URL) });
      }
    } catch (err) {
      console.warn('[faustian-browser]', d.faustianBrowser, err);
      const v = views.get(d.id);
      if (v) { tell(v, { faustianBrowserEvent: 'failed', id: d.id, op: d.faustianBrowser, error: String(err && err.message || err).slice(0, 200) }); }
    }
  });
  // A webview that went (its panel closed) leaves its pages hidden, ready for when it is back.
  setInterval(() => { for (const v of views.values()) { if (v.shown && (!v.frame || !v.frame.isConnected)) { v.want = false; hideView(v); } } }, 1000);
})();
