// Faustian's top bar inside the editor's own title bar (spike, docs/plans/redesign/shell-architecture.md §4).
// Runs in workbench.html, the most privileged page of the window, so it trusts little:
// - it draws with createElement/textContent only (the page enforces Trusted Types);
// - it listens only to the Faustian shell webview: the first valid "hello" from a Faustian webview
//   pins that frame, and nothing else is heard until that webview leaves the page;
// - every message is checked against a fixed schema; anything else is dropped;
// - it only shows things and sends back navigation intents. It holds no secret and acts on nothing.
(function () {
  'use strict';
  const T0 = performance.now();
  const AREAS = [['pano', 'Pano'], ['ajanlar', 'Ajanlar'], ['projeler', 'Projeler'], ['isler', 'İşler'], ['kod', 'Kod']];
  const AREA_IDS = AREAS.map((a) => a[0]);
  const HEX = /^#[0-9a-f]{6}$/i;
  const WEBVIEW = 'iframe.webview[src*="extensionId=faustian.faustian&"]';
  /** The shell page's window, once its hello was accepted. @type {Window|null} */
  let pinned = null;
  /** The webview iframe that holds it. @type {HTMLIFrameElement|null} */
  let pinnedFrame = null;
  let area = 'pano';
  /** The areas the shell's page draws; the others are the editor's own views (shell-architecture.md §7). */
  let drawn = ['pano'];
  const tabs = new Map();
  const badges = new Map();
  let ringsBox = null;
  let cmdBox = null;
  const stats = { dropped: 0, accepted: 0, mountedAt: null };
  // The bar shows only with the shell. Whether it was there last time is remembered, so that the bar
  // is drawn at once at start (before the extension is up); without a hello it goes and is forgotten.
  const SEEN = 'faustian.shell.seen';
  const remembered = (() => { try { return localStorage.getItem(SEEN) === '1'; } catch { return false; } })();
  const remember = (on) => { try { localStorage.setItem(SEEN, on ? '1' : '0'); } catch { /* none */ } };
  document.documentElement.classList.toggle('faustian-frame-on', remembered);
  setTimeout(() => { if (!pinned) { document.documentElement.classList.remove('faustian-frame-on'); remember(false); } }, 15000);
  window.__faustianFrame = { stats, get pinned() { return !!pinned; }, get area() { return area; } };

  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) { e.className = cls; } if (text != null) { e.textContent = String(text); } return e; };

  const SVG = 'http://www.w3.org/2000/svg';
  const svg = (tag, attrs, kids = []) => { const e = document.createElementNS(SVG, tag); for (const [k, v] of Object.entries(attrs)) { e.setAttribute(k, String(v)); } e.append(...kids); return e; };
  const stroke = { fill: 'none', stroke: 'currentColor', 'stroke-width': 1.7, 'stroke-linecap': 'round' };
  // The four buttons on the right of the mockups' bar (docs/plans/redesign/shell.js).
  const ICONS = {
    computers: () => [svg('rect', { x: 2, y: 3, width: 20, height: 14, rx: 2 }), svg('line', { x1: 8, y1: 21, x2: 16, y2: 21 }), svg('line', { x1: 12, y1: 17, x2: 12, y2: 21 })],
    phone: () => [svg('rect', { x: 7, y: 2, width: 10, height: 20, rx: 2.5 }), svg('line', { x1: 11, y1: 18, x2: 13, y2: 18 })],
    bell: () => [svg('path', { d: 'M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9' }), svg('path', { d: 'M13.7 21a2 2 0 0 1-3.4 0' })],
    settings: () => [svg('line', { x1: 4, y1: 6, x2: 20, y2: 6 }), svg('line', { x1: 4, y1: 12, x2: 20, y2: 12 }), svg('line', { x1: 4, y1: 18, x2: 20, y2: 18 }), svg('circle', { cx: 9, cy: 6, r: 2, style: 'fill:var(--vscode-faustian-bg1)' }), svg('circle', { cx: 15, cy: 12, r: 2, style: 'fill:var(--vscode-faustian-bg1)' }), svg('circle', { cx: 7, cy: 18, r: 2, style: 'fill:var(--vscode-faustian-bg1)' })],
  };
  const LABELS = { computers: 'Bilgisayarlar', phone: 'Telefon', bell: 'Bildirimler', settings: 'Ayarlar' };
  const TOOLS = ['claude', 'codex', 'gemini', 'antigravity', 'grok', 'opencode', 'deepseek'];
  const open = (what) => { if (pinned) { pinned.postMessage({ faustianFrame: 'open', what, t: Date.now() }, '*'); } };

  function build() {
    const brand = el('div', 'faustian-brand');
    const mark = document.createElement('img');
    mark.src = './faustian-logos/faustian.svg';
    mark.alt = '';
    brand.append(mark, el('span', null, 'Faustian'));
    const nav = el('nav', 'faustian-top');
    nav.setAttribute('role', 'tablist');
    nav.setAttribute('aria-label', 'Faustian');
    for (const [id, label] of AREAS) {
      const b = el('button', 'faustian-tab');
      b.type = 'button';
      b.setAttribute('role', 'tab');
      b.dataset.area = id;
      b.append(el('span', 'faustian-tab-label', label));
      const n = el('span', 'faustian-badge');
      n.hidden = true;
      b.append(n);
      b.addEventListener('click', () => go(id));
      tabs.set(id, b);
      badges.set(id, n);
      nav.append(b);
    }
    nav.addEventListener('keydown', (e) => {
      if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') { return; }
      const i = AREA_IDS.indexOf(document.activeElement && document.activeElement.dataset.area);
      if (i < 0) { return; }
      const next = AREA_IDS[(i + (e.key === 'ArrowRight' ? 1 : AREA_IDS.length - 1)) % AREA_IDS.length];
      tabs.get(next).focus();
      e.preventDefault();
    });
    const cmd = el('button', 'faustian-cmd');
    cmd.type = 'button';
    cmd.append(el('span', 'faustian-spark', '✦'), el('span', 'faustian-cmd-text', 'Bir ajana iş ver, bir sohbet, dosya ya da komut ara…'), el('span', 'faustian-kbd', navigator.platform.startsWith('Mac') ? '⌘K' : 'Ctrl+K'));
    cmd.addEventListener('click', () => { if (pinned) { pinned.postMessage({ faustianFrame: 'commandBar', t: Date.now() }, '*'); } });
    cmdBox = cmd;
    ringsBox = el('div', 'faustian-ringset');
    const rings = el('button', 'faustian-rings');
    rings.type = 'button';
    rings.setAttribute('aria-label', 'Hesaplar');
    rings.append(ringsBox, el('span', 'faustian-lbl', 'Hesaplar'));
    rings.addEventListener('click', () => open('accounts'));
    const right = el('div', 'faustian-right');
    right.append(rings);
    for (const what of Object.keys(ICONS)) {
      const b = el('button', 'faustian-iconbtn');
      b.type = 'button';
      b.title = LABELS[what];
      b.setAttribute('aria-label', LABELS[what]);
      b.append(svg('svg', { viewBox: '0 0 24 24', ...stroke }, ICONS[what]()));
      b.addEventListener('click', () => open(what));
      right.append(b);
    }
    const left = el('div', 'faustian-left');
    left.append(brand, nav);
    return { nav: left, rings: right, cmd: cmdBox };
  }

  function showArea(next) {
    area = next;
    for (const [id, b] of tabs) {
      const on = id === area;
      b.classList.toggle('on', on);
      b.setAttribute('aria-selected', on ? 'true' : 'false');
      b.tabIndex = on ? 0 : -1;
    }
    // The workbench changes only while the shell is there: without it the editor stays as it is.
    const wb = pinned && document.querySelector('.monaco-workbench');
    if (wb) {
      for (const id of AREA_IDS) { wb.classList.toggle(`faustian-area-${id}`, id === area); }
      wb.classList.toggle('faustian-area-shell', drawn.includes(area));
      wb.classList.add('faustian-shell-on');
      fill();
    }
  }

  /**
   * In the shell's areas its page covers the whole window under the top bar, over the editor's
   * activity bar, side bar, panel and status bar: those belong to Kod. The editor places a webview
   * in two boxes (an anchored box that clips, and the frame's box); both get a class, so a new
   * layout of the editor does not undo it.
   */
  function fill() {
    const on = !!pinnedFrame && drawn.includes(area);
    const content = pinnedFrame && pinnedFrame.parentElement;
    for (const box of [content, content && content.parentElement]) { if (box) { box.classList.toggle('faustian-fill', on); } }
    const bar = document.querySelector('.monaco-workbench .part.titlebar');
    if (bar) { document.documentElement.style.setProperty('--faustian-top', `${Math.round(bar.getBoundingClientRect().bottom)}px`); }
  }

  function go(id) {
    if (!pinned) { return; }
    // Shown at once; the shell confirms with its next state.
    showArea(id);
    pinned.postMessage({ faustianFrame: 'area', area: id, t: Date.now() }, '*');
  }

  // --- schema ---------------------------------------------------------------------------------
  const isStr = (v, max) => typeof v === 'string' && v.length <= max;
  const isInt = (v, lo, hi) => Number.isInteger(v) && v >= lo && v <= hi;
  const only = (o, keys) => o && typeof o === 'object' && !Array.isArray(o) && Object.keys(o).every((k) => keys.includes(k));
  function valid(d) {
    if (!only(d, ['faustianShell', 'area', 'drawn', 'badges', 'accounts', 't'])) { return false; }
    if (d.t !== undefined && !isInt(d.t, 0, 1e14)) { return false; }
    if (d.faustianShell === 'hello') { return d.area === undefined && d.badges === undefined && d.accounts === undefined; }
    if (d.faustianShell !== 'state') { return false; }
    if (!AREA_IDS.includes(d.area)) { return false; }
    if (!Array.isArray(d.drawn) || d.drawn.length > AREA_IDS.length || !d.drawn.every((x) => AREA_IDS.includes(x) && x !== 'kod')) { return false; }
    if (!only(d.badges, AREA_IDS) || !Object.values(d.badges).every((n) => isInt(n, 0, 999))) { return false; }
    if (!Array.isArray(d.accounts) || d.accounts.length > 8) { return false; }
    return d.accounts.every((a) => only(a, ['label', 'used', 'color', 'tool']) && (a.tool === undefined || TOOLS.includes(a.tool)) && isStr(a.label, 40) && isInt(a.used, 0, 100) && isStr(a.color, 7) && HEX.test(a.color));
  }

  function drawState(d) {
    const was = drawn.join();
    drawn = d.drawn.slice();
    if (d.area !== area || was !== drawn.join()) { showArea(d.area); }
    for (const id of AREA_IDS) {
      const n = d.badges[id] || 0;
      const b = badges.get(id);
      b.hidden = !n;
      b.textContent = n ? String(n) : '';
    }
    ringsBox.replaceChildren(...d.accounts.map((a) => {
      const r = el('span', 'faustian-ring');
      r.style.setProperty('--used', `${a.used}%`);
      r.style.setProperty('--ring', a.used >= 100 ? 'var(--vscode-faustian-err)' : a.color);
      if (TOOLS.includes(a.tool)) { const i = document.createElement('img'); i.src = `./faustian-logos/${a.tool}.svg`; i.alt = ''; r.append(i); }
      r.title = `${a.label} · %${a.used}`;
      return r;
    }));
  }

  // --- bridge ---------------------------------------------------------------------------------
  function frameOf(source) {
    for (const f of document.querySelectorAll(WEBVIEW)) {
      try { if (source && source.parent === f.contentWindow && source !== f.contentWindow) { return f; } } catch { /* cross-origin */ }
    }
    return null;
  }
  window.addEventListener('message', (e) => {
    const d = e.data;
    if (!d || typeof d !== 'object' || !('faustianShell' in d)) { return; }
    if (pinned && !pinnedFrame.isConnected) { unpin(); }
    if (pinned ? e.source !== pinned : d.faustianShell !== 'hello') { stats.dropped++; return; }
    if (!valid(d)) { stats.dropped++; return; }
    if (d.faustianShell === 'hello') {
      if (pinned) { return; }
      const f = frameOf(e.source);
      if (!f) { stats.dropped++; return; }
      pinned = e.source;
      pinnedFrame = f;
      stats.accepted++;
      document.documentElement.classList.add('faustian-frame-on');
      remember(true);
      showArea(area);
      pinned.postMessage({ faustianFrame: 'hello', area, mountedAt: stats.mountedAt == null ? null : Math.round(stats.mountedAt) }, '*');
      return;
    }
    stats.accepted++;
    drawState(d);
  });
  // The pinned webview can go (panel closed); then the next hello is heard again.
  function unpin() {
    pinned = null;
    pinnedFrame = null;
    document.documentElement.classList.remove('faustian-frame-on');
    remember(false);
    const wb = document.querySelector('.monaco-workbench');
    if (wb) { wb.classList.remove('faustian-shell-on', 'faustian-area-shell', ...AREA_IDS.map((id) => `faustian-area-${id}`)); }
    for (const box of document.querySelectorAll('.faustian-fill')) { box.classList.remove('faustian-fill'); }
  }
  setInterval(() => { if (pinnedFrame && !pinnedFrame.isConnected) { unpin(); } }, 1000);

  window.addEventListener('resize', () => fill());

  // --- mount ----------------------------------------------------------------------------------
  const parts = build();
  function mount() {
    const left = document.querySelector('.monaco-workbench .part.titlebar .titlebar-left');
    const right = document.querySelector('.monaco-workbench .part.titlebar .titlebar-right');
    if (!left || !right) { return false; }
    if (!parts.nav.isConnected) { left.append(parts.nav); }
    if (!parts.rings.isConnected) { right.prepend(parts.rings); }
    const center = document.querySelector('.monaco-workbench .part.titlebar .titlebar-center');
    if (center && !parts.cmd.isConnected) { center.append(parts.cmd); }
    if (stats.mountedAt == null) { stats.mountedAt = performance.now() - T0; showArea(area); }
    return true;
  }
  // The title bar is redrawn by the editor at times (full screen, menu bar changes): put the bar back.
  new MutationObserver(() => { if (!parts.nav.isConnected || !parts.rings.isConnected || !parts.cmd.isConnected) { mount(); } })
    .observe(document.documentElement, { childList: true, subtree: true });
})();
