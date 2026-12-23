// Faustian's top bar inside the editor's own title bar (docs/plans/redesign/shell-architecture.md §4).
// Runs in workbench.html, the most privileged page of the window, so it trusts little:
// - it draws with createElement/textContent only (the page enforces Trusted Types);
// - it listens only to the Faustian shell webview: the first valid "hello" from a Faustian webview
//   pins that frame, and nothing else is heard until that webview leaves the page;
// - every message is checked against a fixed schema; anything else is dropped;
// - it only shows things and sends back navigation intents, and the plain text of the editor's toasts
//   it hides over the shell's drawn areas (for the bell). It holds no secret and acts on nothing.
(function () {
  'use strict';
  const T0 = performance.now();
  const AREAS = [['pano', 'Pano'], ['ajanlar', 'Ajanlar'], ['projeler', 'Projeler'], ['isler', 'İşler'], ['kod', 'Kod']];
  const AREA_IDS = AREAS.map((a) => a[0]);
  const HEX = /^#[0-9a-f]{6}$/i;
  const WEBVIEW = 'iframe.webview[src*="extensionId=faustian.faustian&"]';
  const TOOLS = ['claude', 'codex', 'gemini', 'antigravity', 'grok', 'opencode', 'deepseek'];
  /** What the shell can have open over an area; the pages among them take the area's place. */
  const PANEL_IDS = ['command', 'bell', 'accounts', 'computers', 'phone', 'settings'];
  const PAGE_PANELS = ['accounts', 'computers', 'settings'];

  // --- schema ---------------------------------------------------------------------------------
  const isStr = (v, max) => typeof v === 'string' && v.length <= max;
  const isInt = (v, lo, hi) => Number.isInteger(v) && v >= lo && v <= hi;
  const only = (o, keys) => o && typeof o === 'object' && !Array.isArray(o) && Object.keys(o).every((k) => keys.includes(k));
  function valid(d) {
    if (!only(d, ['faustianShell', 'area', 'drawn', 'badges', 'accounts', 't', 'panel', 'bell'])) { return false; }
    // The panel open over the area (shell/panels) and the bell's count: optional.
    if (d.panel !== undefined && !PANEL_IDS.includes(d.panel)) { return false; }
    if (d.bell !== undefined && !isInt(d.bell, 0, 999)) { return false; }
    if (d.t !== undefined && !isInt(d.t, 0, 1e14)) { return false; }
    if (d.faustianShell === 'hello') { return d.area === undefined && d.badges === undefined && d.accounts === undefined && d.panel === undefined && d.bell === undefined; }
    if (d.faustianShell !== 'state') { return false; }
    if (!AREA_IDS.includes(d.area)) { return false; }
    if (!Array.isArray(d.drawn) || d.drawn.length > AREA_IDS.length || !d.drawn.every((x) => AREA_IDS.includes(x) && x !== 'kod')) { return false; }
    if (!only(d.badges, AREA_IDS) || !Object.values(d.badges).every((n) => isInt(n, 0, 999))) { return false; }
    if (!Array.isArray(d.accounts) || d.accounts.length > 8) { return false; }
    // The two windows' percentages (null when not read), whether usage was read, signed out: optional.
    const pct = (v) => v === undefined || v === null || isInt(v, 0, 100);
    return d.accounts.every((a) => only(a, ['label', 'used', 'color', 'tool', 'h5', 'week', 'read', 'out']) && (a.tool === undefined || TOOLS.includes(a.tool)) && isStr(a.label, 40) && isInt(a.used, 0, 100) && isStr(a.color, 7) && HEX.test(a.color)
      && pct(a.h5) && pct(a.week) && [undefined, true, false].includes(a.read) && [undefined, true, false].includes(a.out));
  }


  /**
   * A toast passed on to the shell page (for the bell) while a drawn area hides the editor's toasts:
   * plain text, cut, one of three levels. The frame builds it and checks it before it goes.
   */
  const TOAST_LEVELS = ['info', 'warning', 'error'];
  function validToast(d) {
    if (!only(d, ['faustianFrame', 'text', 'source', 'level', 't'])) { return false; }
    return d.faustianFrame === 'toast' && isStr(d.text, 300) && d.text.trim().length > 0 && isStr(d.source, 80)
      && TOAST_LEVELS.includes(d.level) && isInt(d.t, 0, 1e14);
  }
  /** A toast's text as the frame reads it from the editor's page: on one line, cut. */
  const toastText = (s, max) => String(s || '').replace(/\s+/g, ' ').trim().slice(0, max);


  // --- how much of the bar fits --------------------------------------------------------------
  /** Rings shown at each level. */
  const RINGS_SHOWN = [8, 8, 2, 1, 1];
  /**
   * The editor keeps the command bar in the middle of the window, so it has as much room as the
   * wider of the two sides leaves it. `left` is where the left part ends and `right` how far the
   * right part (with the window's own controls) reaches in from the right edge, both as drawn in
   * full. In a narrow window the bar gives up, in this order: the "Hesaplar" label (1), the command
   * bar's text and all but two rings (2), the name next to the logo and all but one ring (3); in a
   * window as narrow as a phone (13-durumlar's 430 px) the tabs fold into one button with the area
   * shown and a menu, which also holds the computers, phone and settings buttons (4).
   * As drawn, the command bar takes three quarters of the space between the two parts (at most
   * 560 px) and sits in the middle of that space, not of the window: `shift` moves it there from
   * the window's middle, where the editor places it.
   * @returns {{ level: number, cmd: number, shift: number }}
   */
  function fitBar(width, left, right, rings) {
    const GAP = 16;
    for (let level = 0; level <= 3; level++) {
      const l = left - (level >= 3 ? 100 : 0);
      const r = right - (level >= 1 ? 64 : 0) - Math.max(0, rings - RINGS_SHOWN[level]) * 28;
      const free = width - l - r;
      const room = free - 2 * GAP;
      const shift = Math.round((l - r) / 2);
      const wide = Math.min(560, room, Math.round(free * 0.75));
      if (level <= 1 && wide >= 240) { return { level, cmd: wide, shift }; }
      if (level === 2 && room >= 96) { return { level, cmd: 96, shift }; }
      if (level === 3 && room >= 32) { return { level, cmd: Math.min(40, room), shift }; }
    }
    return { level: 4, cmd: 32, shift: 0 };
  }

  /**
   * Windows, Linux (custom title bar): the editor works out how many of its menus fit in its menu
   * bar only when it lays the title bar out, and it lays out only parts whose size changed: a plain
   * "resize" event reaches nothing. Once the bar's CSS holds the menu bar to one button (or lets it
   * go), the window is laid out 1 px narrower and then at its real width, in the same task (nothing
   * is painted in between): the title bar's size changes twice, so the editor folds its menus into
   * its menu button, or lays them out again in full.
   */
  function relayoutTitleBar(win) {
    const own = Object.getOwnPropertyDescriptor(win, 'innerWidth');
    if (own && own.configurable && typeof own.get === 'function') {
      const w = win.innerWidth;
      try {
        Object.defineProperty(win, 'innerWidth', { configurable: true, enumerable: own.enumerable, get: () => w - 1, set: own.set });
        win.dispatchEvent(new Event('resize'));
      } finally {
        Object.defineProperty(win, 'innerWidth', own);
      }
    }
    win.dispatchEvent(new Event('resize'));
  }

  // Tests (test/shell.test.js) load this file in Node, where there is no page: they get the pure parts.
  if (typeof document === 'undefined') {
    if (typeof module !== 'undefined') { module.exports = { valid, validToast, toastText, fitBar, RINGS_SHOWN, PANEL_IDS, relayoutTitleBar, ringTitle }; }
    return;
  }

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
  /** The narrow window's area switch: its label and count, its menu and the menu's counts. */
  let selLabel = null;
  let selBadge = null;
  let areaMenu = null;
  const menuBadges = new Map();
  let cmdBox = null;
  /** The bar's buttons by what they open, the bell's count, and the panel open now. */
  const partButtons = new Map();
  let bellCount = null;
  let panel = null;
  const stats = { dropped: 0, accepted: 0, mountedAt: null };
  // The bar shows only with the shell. Whether it was there last time is remembered, so that the bar
  // is drawn at once at start (before the extension is up); without a hello it goes and is forgotten.
  const SEEN = 'faustian.shell.seen';
  const remembered = (() => { try { return localStorage.getItem(SEEN) === '1'; } catch { return false; } })();
  const remember = (on) => { try { localStorage.setItem(SEEN, on ? '1' : '0'); } catch { /* none */ } };
  /**
   * The bar shows or goes (html.faustian-frame-on). With it the editor's menu bar is held to its menu
   * button (faustian-frame.css), so the title bar is laid out again when this changes. At start the
   * class is set before the editor draws, so its first layout already folds the menus.
   */
  function frameOn(on) {
    const root = document.documentElement;
    if (root.classList.contains('faustian-frame-on') === on) { return; }
    root.classList.toggle('faustian-frame-on', on);
    if (document.querySelector('.monaco-workbench .part.titlebar .titlebar-left > .menubar')) { relayoutTitleBar(window); }
  }
  frameOn(remembered);
  setTimeout(() => { if (!pinned) { frameOn(false); remember(false); } }, 15000);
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
    partButtons.set('accounts', rings);
    const right = el('div', 'faustian-right');
    right.append(rings);
    for (const what of Object.keys(ICONS)) {
      const b = el('button', 'faustian-iconbtn');
      b.type = 'button';
      b.title = LABELS[what];
      b.setAttribute('aria-label', LABELS[what]);
      b.append(svg('svg', { viewBox: '0 0 24 24', ...stroke }, ICONS[what]()));
      if (what === 'bell') { bellCount = el('span', 'faustian-bell-n'); bellCount.hidden = true; b.append(bellCount); }
      b.addEventListener('click', () => open(what));
      partButtons.set(what, b);
      right.append(b);
    }
    // The narrow window's area switch (level 4): the area shown, its count, and a menu of the rest.
    const sel = el('button', 'faustian-areasel');
    sel.type = 'button';
    sel.setAttribute('aria-haspopup', 'menu');
    selLabel = el('span', null, 'Pano');
    selBadge = el('span', 'faustian-badge');
    selBadge.hidden = true;
    sel.append(selLabel, selBadge, svg('svg', { viewBox: '0 0 24 24', width: 12, height: 12, ...stroke }, [svg('path', { d: 'M6 9l6 6 6-6' })]));
    const menu = el('div', 'faustian-areamenu');
    menu.setAttribute('role', 'menu');
    menu.hidden = true;
    const item = (label, run, badge) => {
      const b = el('button', 'faustian-areaitem');
      b.type = 'button';
      b.setAttribute('role', 'menuitem');
      b.append(el('span', null, label));
      if (badge) { b.append(badge); }
      b.addEventListener('click', () => { menu.hidden = true; run(); });
      return b;
    };
    for (const [id, label] of AREAS) {
      const n = el('span', 'faustian-badge');
      n.hidden = true;
      menuBadges.set(id, n);
      const b = item(label, () => go(id), n);
      b.dataset.area = id;
      menu.append(b);
    }
    menu.append(el('div', 'faustian-areasep'));
    for (const what of ['computers', 'phone', 'settings']) { menu.append(item(LABELS[what], () => open(what))); }
    sel.addEventListener('click', (e) => { e.stopPropagation(); menu.hidden = !menu.hidden; });
    document.addEventListener('click', (e) => { if (!menu.hidden && !menu.contains(e.target)) { menu.hidden = true; } }, true);
    document.addEventListener('keydown', (e) => { if (e.key === 'Escape') { menu.hidden = true; } }, true);
    areaMenu = menu;
    const left = el('div', 'faustian-left');
    left.append(brand, nav, sel, menu);
    return { nav: left, rings: right, cmd: cmdBox };
  }

  function showArea(next) {
    area = next;
    for (const [id, b] of tabs) {
      // A page opened from the right of the bar (accounts, computers, settings) is no area.
      const on = id === area && !PAGE_PANELS.includes(panel);
      b.classList.toggle('on', on);
      b.setAttribute('aria-selected', on ? 'true' : 'false');
      b.tabIndex = on ? 0 : -1;
    }
    if (selLabel) {
      selLabel.textContent = (AREAS.find((a) => a[0] === area) || AREAS[0])[1];
      for (const b of areaMenu.querySelectorAll('[data-area]')) { b.classList.toggle('on', b.dataset.area === area); }
    }
    // The workbench changes only while the shell is there: without it the editor stays as it is.
    const wb = pinned && document.querySelector('.monaco-workbench');
    if (wb) {
      for (const id of AREA_IDS) { wb.classList.toggle(`faustian-area-${id}`, id === area); }
      wb.classList.toggle('faustian-area-shell', drawn.includes(area));
      wb.classList.add('faustian-shell-on');
      fill();
      toasts();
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

  /** A ring's tooltip: the account with its 5-hour and weekly percentages, or why there are none. */
  function ringTitle(a) {
    if (a.out) { return `${a.label} · oturum yok`; }
    if (a.read === false) { return `${a.label} · — · kullanımı okunamıyor`; }
    const parts = [];
    if (a.h5 != null) { parts.push(`5 saat %${a.h5}`); }
    if (a.week != null) { parts.push(`hafta %${a.week}`); }
    return `${a.label} · ${parts.length ? parts.join(' · ') : `%${a.used}`}`;
  }

  function drawState(d) {
    const was = drawn.join();
    drawn = d.drawn.slice();
    const panelWas = panel;
    panel = d.panel || null;
    for (const [what, b] of partButtons) { b.classList.toggle('on', what === panel); }
    // A dialog over the window (⌘K, pairing) dims the bar too, as drawn (14-komut, 18-eslesme).
    document.documentElement.classList.toggle('faustian-dim', panel === 'command' || panel === 'phone');
    if (bellCount) { const n = d.bell || 0; bellCount.hidden = !n; bellCount.textContent = n ? String(n) : ''; }
    if (d.area !== area || was !== drawn.join() || panelWas !== panel) { showArea(d.area); }
    for (const id of AREA_IDS) {
      const n = d.badges[id] || 0;
      const b = badges.get(id);
      b.hidden = !n;
      b.textContent = n ? String(n) : '';
      const m = menuBadges.get(id);
      m.hidden = !n;
      m.textContent = n ? String(n) : '';
      if (id === d.area) { selBadge.hidden = !n; selBadge.textContent = n ? String(n) : ''; }
    }
    ringsBox.replaceChildren(...d.accounts.map((a) => {
      const r = el('span', 'faustian-ring');
      r.style.setProperty('--used', `${a.used}%`);
      r.style.setProperty('--ring', a.used >= 100 ? 'var(--vscode-faustian-err)' : a.color);
      if (TOOLS.includes(a.tool)) { const i = document.createElement('img'); i.src = `./faustian-logos/${a.tool}.svg`; i.alt = ''; if (a.tool === 'grok' || a.tool === 'opencode') { i.className = 'faustian-mono'; } r.append(i); }
      r.title = ringTitle(a);
      return r;
    }));
    fit();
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
      frameOn(true);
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
    frameOn(false);
    document.documentElement.classList.remove('faustian-dim');
    remember(false);
    const wb = document.querySelector('.monaco-workbench');
    if (wb) { wb.classList.remove('faustian-shell-on', 'faustian-area-shell', ...AREA_IDS.map((id) => `faustian-area-${id}`)); }
    for (const box of document.querySelectorAll('.faustian-fill')) { box.classList.remove('faustian-fill'); }
  }
  setInterval(() => { if (pinnedFrame && !pinnedFrame.isConnected) { unpin(); } }, 1000);

  /**
   * Lays the bar out for the window's width (fitBar): its parts are measured as drawn in full, then
   * the level that fits is set.
   */
  function fit() {
    const root = document.documentElement;
    if (!parts.nav.isConnected || !parts.rings.isConnected) { return; }
    for (let i = 1; i <= 4; i++) { root.classList.remove(`faustian-compact-${i}`); }
    const rings = ringsBox ? [...ringsBox.children] : [];
    for (const r of rings) { r.hidden = false; }
    const left = parts.nav.getBoundingClientRect().right;
    const right = window.innerWidth - parts.rings.getBoundingClientRect().left;
    const { level, cmd, shift } = fitBar(window.innerWidth, left, right, rings.length);
    root.style.setProperty('--faustian-cmd-shift', `${shift}px`);
    for (let i = 1; i <= 4; i++) { root.classList.toggle(`faustian-compact-${i}`, level >= i); }
    if (level < 4 && areaMenu) { areaMenu.hidden = true; }
    root.style.setProperty('--faustian-cmd-w', `${cmd}px`);
    rings.forEach((r, i) => { r.hidden = i >= RINGS_SHOWN[level]; });
  }
  window.addEventListener('resize', () => { fit(); fill(); });

  // --- toasts -------------------------------------------------------------------------------
  /**
   * In the shell's drawn areas the editor's toasts are hidden (faustian-frame.css) and their text
   * goes to the shell page, which puts it in the bell. Each toast is passed on once; in Kod they
   * stay as the editor shows them. Only text is read (textContent), never markup.
   */
  const passed = new WeakSet();
  let toastsLater = 0;
  function toasts() {
    toastsLater = 0;
    const wb = document.querySelector('.monaco-workbench');
    if (!pinned || !wb || !wb.classList.contains('faustian-area-shell')) { return; }
    for (const item of document.querySelectorAll('.notifications-toasts .notification-list-item')) {
      if (passed.has(item)) { continue; }
      const text = toastText(item.querySelector('.notification-list-item-message') && item.querySelector('.notification-list-item-message').textContent, 300);
      if (!text) { continue; }
      passed.add(item);
      const icon = item.querySelector('.notification-list-item-icon');
      const cls = icon ? icon.className : '';
      const level = /codicon-error|severity-error/.test(cls) ? 'error' : /codicon-warning|severity-warning/.test(cls) ? 'warning' : 'info';
      const source = toastText(item.querySelector('.notification-list-item-source') && item.querySelector('.notification-list-item-source').textContent, 80);
      const msg = { faustianFrame: 'toast', text, source, level, t: Date.now() };
      if (validToast(msg)) { pinned.postMessage(msg, '*'); }
    }
  }
  new MutationObserver(() => { if (!toastsLater && pinned) { toastsLater = requestAnimationFrame(toasts); } })
    .observe(document.documentElement, { childList: true, subtree: true });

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
    watchMenu();
    fit();
    return true;
  }
  // The editor folds or unfolds its menu bar at its next frame after a layout: the bar is fitted
  // again then, since the menu button (or the menus) stand before the tabs.
  let menuWatched = null;
  const menuWatch = new MutationObserver(() => fit());
  function watchMenu() {
    const menu = document.querySelector('.monaco-workbench .part.titlebar .titlebar-left > .menubar');
    if (!menu || menu === menuWatched) { return; }
    menuWatch.disconnect();
    menuWatch.observe(menu, { attributes: true, attributeFilter: ['class'] });
    menuWatched = menu;
  }
  // The title bar is redrawn by the editor at times (full screen, menu bar changes): put the bar back.
  new MutationObserver(() => { if (!parts.nav.isConnected || !parts.rings.isConnected || !parts.cmd.isConnected) { mount(); } else { watchMenu(); } })
    .observe(document.documentElement, { childList: true, subtree: true });
})();
