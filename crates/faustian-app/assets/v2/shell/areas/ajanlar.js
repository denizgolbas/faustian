// Ajanlar in the shell page, as drawn in docs/plans/redesign/2-ajan.html (an agent's chat), 3-yeni-ajan.html
// (the new agent dialog), 9-inceleme.html (review of an agent's changes) and 12-gecmis.html (history).
// The extension's side is shell/areas/ajanlar.js. Everything is built with el()/textContent: no data
// goes through innerHTML. A chat runs in a sandboxed frame (scripts only, an opaque origin) laid over
// the middle column; its messages are passed on only from its own frame and only of known kinds.
(function () {
  'use strict';
  const FS = window.FaustianShell;
  if (!FS) { return; }
  const { el, svg, logo, initials, hhmm, tokensText, MAC } = FS;
  const NONCE = document.currentScript && document.currentScript.nonce;
  const post = (msg) => FS.post('ajanlar', msg);
  const redraw = () => FS.redraw();
  // The rail is a strip of icons under 960 px (the app's shell/rail.css): drawn again as the
  // window crosses that width, its items' words are their names and titles there.
  // The body says so (`fa-narrowrail`) for rail.css, which has no media query for it: in the
  // CI's hidden macOS window the page's grid kept a wider query's columns after a resize, while
  // `matchMedia` had the new width.
  // Narrow is read from `innerWidth`, not from the query's `matches`: a page not on screen has
  // its new width at once but the query's answer, and its `change`, only with a rendering
  // update, which it does not get until something comes to it; the window tells it it was
  // resized (`nudge_islands`), and the rail stayed as it was (seen locally too).
  const narrowRail = window.matchMedia ? window.matchMedia('(max-width: 959.98px)') : null;
  const narrow = () => window.innerWidth <= 959.98;
  /**
   * The body's class for the rail set (`change`), and the agents' grid laid out anew, as macOS
   * 15's WebKit needs where it changed: it restyles the grid's children but keeps the grid's own
   * columns as they were (the rail stayed 56 px in a window widened past 960 px, and with its
   * search in use; hidden, shown, minimized or behind another window, CI's macOS 15; macOS 26's
   * WebKit is right). Taken out of the layout and put back in the same task, before any paint:
   * the element with the keyboard in it has it back, and every list in it keeps its scroll, read
   * before the class changes (macOS 15 lays the page out with the new class first, at its top).
   * A list keeps the row at its top where it was (`anchor`), not its pixels: the narrow rail's
   * rows are lower than the wide one's, and WebKit kept the pixels, so other chats were at the
   * top; WebView2's own scroll anchoring kept the row. (`regridding`: the search's blur that may
   * come meanwhile is not the user's.)
   */
  const anchor = (e) => {
    const top = e.getBoundingClientRect().top;
    for (const c of e.children) {
      const r = c.getBoundingClientRect();
      if (r.height && r.bottom > top) { return { c, part: (top - r.top) / r.height }; }
    }
    return null;
  };
  let regridding = false;
  const regrid = (change) => {
    const grids = [...document.querySelectorAll('#root .ajanlar.ajan')];
    const a = document.activeElement;
    const inside = a && grids.some((g) => g.contains(a)) ? a : null;
    const scrolled = [];
    for (const g of grids) { for (const e of g.querySelectorAll('*')) { if (e.scrollTop || e.scrollLeft) { scrolled.push([e, e.scrollTop, e.scrollLeft, e.scrollTop ? anchor(e) : null]); } } }
    change();
    if (!grids.length) { return; }
    regridding = true;
    try {
      for (const g of grids) {
        const was = g.style.display;
        g.style.display = 'none';
        void g.offsetWidth;
        g.style.display = was;
      }
      void grids[0].offsetWidth;
      for (const [e, top, left, at] of scrolled) {
        e.scrollLeft = left;
        if (!at || !at.c.isConnected || !e.contains(at.c)) { e.scrollTop = top; continue; }
        const r = at.c.getBoundingClientRect();
        e.scrollTop += r.top + at.part * r.height - e.getBoundingClientRect().top;
      }
      if (inside && inside.isConnected && document.activeElement !== inside) { inside.focus({ preventScroll: true }); }
    } finally { regridding = false; }
  };
  /**
   * The body's class for the rail set, and the grid laid out anew only where it changed. `with`
   * is changed with it, in the same change (the rail's own `fa-wide`: its rows are as wide as the
   * body's class says, so the list's top row is read before either).
   */
  const bodyClass = (name, on, withIt) => {
    if (!document.body) { return; }
    if (document.body.classList.contains(name) === on) { if (withIt) { withIt(); } return; }
    regrid(() => { if (withIt) { withIt(); } document.body.classList.toggle(name, on); });
  };
  const narrowBody = () => bodyClass('fa-narrowrail', narrow());
  const narrowAgain = () => { if (document.body && document.body.classList.contains('fa-narrowrail') !== narrow()) { narrowBody(); redraw(); } };
  if (narrowRail) { narrowRail.addEventListener('change', narrowAgain); }
  window.addEventListener('resize', narrowAgain);
  narrowBody();
  const KINDS = new Set(['ready', 'send', 'cancel', 'decide', 'option', 'unqueue', 'steerQueued', 'autoApprove', 'signin', 'link', 'mcpRefresh', 'handover', 'openHandedFrom', 'continueTurn', 'openFile', 'openDiff', 'showSubagent', 'openLink', 'copy', 'attach', 'dropFile', 'dropFailed', 'revert', 'openAt']);
  const DAYS = ['Pazar', 'Pazartesi', 'Salı', 'Çarşamba', 'Perşembe', 'Cuma', 'Cumartesi'];
  const SHORT_DAYS = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];
  const MONTHS = ['Ocak', 'Şubat', 'Mart', 'Nisan', 'Mayıs', 'Haziran', 'Temmuz', 'Ağustos', 'Eylül', 'Ekim', 'Kasım', 'Aralık'];
  let state = null;
  let data = {};

  // ---------------------------------------------------------------- small parts
  const ICONS = {
    search: [['circle', { cx: 11, cy: 11, r: 7 }], ['line', { x1: 21, y1: 21, x2: 16.5, y2: 16.5 }]],
    hand: [['path', { d: 'M17 1l4 4-4 4' }], ['path', { d: 'M3 11V9a4 4 0 0 1 4-4h14' }], ['path', { d: 'M7 23l-4-4 4-4' }], ['path', { d: 'M21 13v2a4 4 0 0 1-4 4H3' }]],
    code: [['polyline', { points: '16 18 22 12 16 6' }], ['polyline', { points: '8 6 2 12 8 18' }]],
    stop: [['rect', { x: 6, y: 6, width: 12, height: 12, rx: 2 }]],
    branch: [['line', { x1: 6, y1: 3, x2: 6, y2: 15 }], ['circle', { cx: 18, cy: 6, r: 3 }], ['circle', { cx: 6, cy: 18, r: 3 }], ['path', { d: 'M18 9a9 9 0 0 1-9 9' }]],
    file: [['path', { d: 'M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z' }], ['polyline', { points: '14 2 14 8 20 8' }]],
    // design/'s `diff`: Lucide 1.96.0's `file-diff` (ISC, assets/icons/LICENSE-lucide.txt).
    diff: [['path', { d: 'M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z' }], ['path', { d: 'M9 10h6' }], ['path', { d: 'M12 13V7' }], ['path', { d: 'M9 17h6' }]],
    term: [['polyline', { points: '4 17 10 11 4 5' }], ['line', { x1: 12, y1: 19, x2: 20, y2: 19 }]],
    clock: [['circle', { cx: 12, cy: 12, r: 9 }], ['polyline', { points: '12 7 12 12 15 14' }]],
    board: [['rect', { x: 3, y: 4, width: 18, height: 16, rx: 2 }], ['line', { x1: 9, y1: 4, x2: 9, y2: 20 }], ['line', { x1: 15, y1: 4, x2: 15, y2: 20 }]],
    grid: [['rect', { x: 3, y: 3, width: 7, height: 7, rx: 1.5 }], ['rect', { x: 14, y: 3, width: 7, height: 7, rx: 1.5 }], ['rect', { x: 3, y: 14, width: 7, height: 7, rx: 1.5 }], ['rect', { x: 14, y: 14, width: 7, height: 7, rx: 1.5 }]],
    user: [['circle', { cx: 12, cy: 8, r: 4 }], ['path', { d: 'M4 21c0-4 3.6-7 8-7s8 3 8 7' }]],
    clip: [['path', { d: 'M21.4 11.1l-9.2 9.2a6 6 0 0 1-8.5-8.5l9.2-9.2a4 4 0 0 1 5.7 5.7l-9.2 9.2a2 2 0 0 1-2.8-2.8l8.5-8.5' }]],
    mon: [['rect', { x: 2, y: 3, width: 20, height: 14, rx: 2 }], ['line', { x1: 8, y1: 21, x2: 16, y2: 21 }], ['line', { x1: 12, y1: 17, x2: 12, y2: 21 }]],
    x: [['line', { x1: 6, y1: 6, x2: 18, y2: 18 }], ['line', { x1: 18, y1: 6, x2: 6, y2: 18 }]],
    split: [['rect', { x: 3, y: 4, width: 18, height: 16, rx: 2 }], ['line', { x1: 12, y1: 4, x2: 12, y2: 20 }]],
    expand: [['polyline', { points: '15 3 21 3 21 9' }], ['polyline', { points: '9 21 3 21 3 15' }], ['line', { x1: 21, y1: 3, x2: 14, y2: 10 }], ['line', { x1: 3, y1: 21, x2: 10, y2: 14 }]],
    back: [['polyline', { points: '15 18 9 12 15 6' }]],
    star: [['polygon', { points: '12 2.5 15 8.6 21.7 9.6 16.8 14.3 18 21 12 17.8 6 21 7.2 14.3 2.3 9.6 9 8.6' }]],
    spark: [['path', { d: 'M12 3c.6 4.6 3.4 7.4 8 8-4.6.6-7.4 3.4-8 8-.6-4.6-3.4-7.4-8-8 4.6-.6 7.4-3.4 8-8z' }]],
    flag: [['path', { d: 'M5 21V4' }], ['path', { d: 'M5 4h11l-2 4 2 4H5' }]],
    shield: [['path', { d: 'M12 3l7 3v5c0 4.5-3 8.2-7 10-4-1.8-7-5.5-7-10V6z' }]],
    // design/'s `inbox` (Bekleyenler): Lucide's `inbox` (ISC, assets/icons/LICENSE-lucide.txt).
    inbox: [['polyline', { points: '22 12 16 12 14 15 10 15 8 12 2 12' }], ['path', { d: 'M5.45 5.11L2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z' }]],
  };
  const icon = (name, size) => svg('svg', { width: size || 14, height: size || 14, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, ICONS[name].map(([t, a]) => svg(t, a)));
  const btn = (text, cls, onClick) => { const b = el('button', `btn ${cls || ''}`.trim()); b.type = 'button'; if (text) { b.append(document.createTextNode(text)); } if (onClick) { b.addEventListener('click', onClick); } return b; };
  const kbd = (t) => el('span', 'kbd', t);
  const ago = (ms) => { if (!ms) { return ''; } const m = Math.round((Date.now() - ms) / 60000); return m < 1 ? 'şimdi' : m < 60 ? `${m} dk` : m < 24 * 60 ? `${Math.floor(m / 60)} sa` : hhmm(ms); };
  const agoLong = (ms) => { const a = ago(ms); return !a || a === 'şimdi' || /:/.test(a) ? a : `${a} önce`; };
  const dur = (ms) => { const m = Math.round((ms || 0) / 60000); if (m < 1) { return `${Math.max(0, Math.round((ms || 0) / 1000))} sn`; } return m < 60 ? `${m} dk` : `${Math.floor(m / 60)} sa${m % 60 ? ` ${m % 60} dk` : ''}`; };
  const money = (n) => `$${n >= 100 ? Math.round(n) : n.toFixed(2).replace('.', ',')}`;
  const avatar = (name, color, tool, size) => {
    const a = el('div', `av ${size || 'sm'}`, initials(name || '?'));
    if (color) { a.style.setProperty('--c', color); }
    if (tool && size !== 'xs') { const t = el('span', 'tool'); t.append(logo(tool)); a.append(t); }
    return a;
  };
  const chip = (...kids) => { const c = el('span', 'chip'); c.append(...kids); return c; };
  const b = (t) => el('b', null, t);

  // ---------------------------------------------------------------- the chats' frames
  /** id -> { frame, used }: a frame per chat seen lately; the shown one lies over the middle column. */
  const frames = new Map();
  const box = el('div', 'ajanlar a-chatbox');
  box.classList.add('off');
  document.body.append(box);
  const SCRIPT_END = /<\/script/gi;
  const STYLE_END = /<\/style/gi;
  const MAX_FRAMES = 6;

  function openFrame(d) {
    if (typeof d.id !== 'string' || !Array.isArray(d.css) || !Array.isArray(d.js)) { return; }
    const was = frames.get(d.id);
    if (was) { was.frame.remove(); }
    const shim = `window.STR = ${JSON.stringify(d.strings || {}).replace(/</g, '\\u003c')};
window.AGENT = ${JSON.stringify(d.agent || {}).replace(/</g, '\\u003c')};
window.acquireVsCodeApi = () => ({ postMessage: (msg) => window.parent.postMessage({ faustianChat: true, msg }, '*'), getState: () => null, setState: () => {} });
window.addEventListener('keydown', (e) => { const k = String(e.key || '').toLowerCase(); const mod = /Mac/.test(navigator.platform) ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey; const palette = (k === 'f1' && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) || (mod && e.shiftKey && !e.altKey && k === 'p'); if (palette) { e.preventDefault(); e.stopPropagation(); window.parent.postMessage({ faustianChat: true, key: 'palette' }, '*'); return; } if (!mod || e.shiftKey || (k !== 'j' && k !== 'k') || (k === 'k' && e.altKey)) { return; } e.preventDefault(); e.stopPropagation(); window.parent.postMessage({ faustianChat: true, key: (e.altKey ? 'alt+' : '') + k }, '*'); }, true);`;
    // The editor's theme variables (--vscode-*, the tokens' colours), as this page has them.
    const vars = (document.documentElement.getAttribute('style') || '').replace(/[<>"&]/g, '');
    const doc = `<!DOCTYPE html><html lang="tr" style="${vars}"><head><meta charset="utf-8"><style>${d.css.map(String).join('\n').replace(STYLE_END, '<\\/style')}</style></head><body>
<div id="log"></div><div id="dock"><div id="queue"></div><div id="composer"><textarea id="input" rows="1"></textarea><div id="bar"></div></div></div><div id="menu" hidden></div>
<script nonce="${NONCE}">${shim}<\/script>${d.js.map((j) => `<script nonce="${NONCE}">${String(j).replace(SCRIPT_END, '<\\/script')}<\/script>`).join('')}</body></html>`;
    const frame = document.createElement('iframe');
    // No allow-same-origin: an opaque origin, with no reach into this page, its storage or acquireVsCodeApi.
    frame.setAttribute('sandbox', 'allow-scripts');
    frame.className = 'a-chatframe';
    frame.title = 'Sohbet';
    frame.srcdoc = doc;
    box.append(frame);
    frames.set(d.id, { frame, used: Date.now() });
    // A few frames are kept, for switching at once; the one not used longest goes (it is made again when shown).
    while (frames.size > MAX_FRAMES) {
      const [oldId, old] = [...frames.entries()].filter(([id]) => id !== shownChat()).sort((x, y) => x[1].used - y[1].used)[0] || [];
      if (!old) { break; }
      old.frame.remove();
      frames.delete(oldId);
      asked.delete(oldId);
    }
    placeChat();
  }
  // The editor's copy, cut, paste and select all, and its right-click menu, for the chat or the review's
  // document with the focus (shell/clip.js). A document's frame has no way to the editor: its copy comes here.
  if (window.FaustianClip) { window.FaustianClip(() => [...[...frames.values()].map((f) => f.frame), ...document.querySelectorAll('iframe.a-docframe')], (text) => post({ op: 'copy', text })); }
  const asked = new Set();
  const shownChat = () => (state && data && data.route === 'chat' ? data.chat : null);

  FS.onFrameMessage((e) => {
    for (const [id, f] of frames) {
      if (e.source !== f.frame.contentWindow) { continue; }
      const d = e.data;
      // The shell's own keys pressed in the chat (the editor does not see a frame's keys): ⌘J, ⌘K, ⌘⌥J.
      if (d && d.faustianChat === true && typeof d.key === 'string') { shortcut(d.key); return; }
      // The chat: its own frame only, its known kinds only, tagged here with its chat id.
      if (d && d.faustianChat === true && d.msg && typeof d.msg === 'object' && KINDS.has(d.msg.type)) {
        // A frame (made again) is ready: it gets what the shell adds to it.
        if (d.msg.type === 'ready') { skinSent.delete(id); setTimeout(() => sendSkin(id), 0); }
        post({ op: 'chatMsg', id, msg: d.msg });
      }
      return;
    }
  });

  /** A shell key pressed inside a chat's frame: a new agent, the command bar, or the search of the chats. */
  function shortcut(key) {
    if (key === 'j') { post({ op: 'newAgent' }); return; }
    if (key === 'k') { FS.commandBar(); return; }
    // ⌘⇧P or F1: the bar on its commands, as the editor's palette.
    if (key === 'palette') { FS.commandBar('commands'); return; }
    if (key === 'alt+j') { const input = document.querySelector('#root .ajan .search input'); if (input) { input.focus(); } }
  }

  /**
   * What the shell adds to a chat's frame (shell/chat-skin.js): where the agent's edits stand in their
   * files (the diffs' line numbers) and whether the chat is open on a phone too. Sent when it changes.
   */
  const skinSent = new Map();
  function skinTo(id, msg) { const f = frames.get(id); if (f && f.frame.contentWindow) { f.frame.contentWindow.postMessage({ faustianSkin: msg }, '*'); } }
  function sendSkin(id) {
    const d = data.detail && data.detail.id === id ? data.detail : null;
    if (!d || !frames.has(id)) { return; }
    const msg = { op: 'info', lines: d.lines || {}, phones: !!d.phones };
    const key = JSON.stringify(msg);
    if (skinSent.get(id) === key) { return; }
    skinSent.set(id, key);
    skinTo(id, msg);
  }

  /** The shown chat's frame lies over the middle column's slot (a frame moved in the page would load again). */
  function placeChat() {
    const id = shownChat();
    const slot = id && state.area === 'ajanlar' && !document.body.classList.contains('na-open') ? document.querySelector('#root .ajan .slot') : null;
    for (const [fid, f] of frames) { f.frame.classList.toggle('off', fid !== id); }
    if (!slot || !frames.has(id)) { box.classList.add('off'); return; }
    frames.get(id).used = Date.now();
    const r = slot.getBoundingClientRect();
    box.classList.remove('off');
    Object.assign(box.style, { left: `${r.left}px`, top: `${r.top}px`, width: `${r.width}px`, height: `${r.height}px` });
  }
  window.addEventListener('resize', () => { placeChat(); placePreview(); });
  window.addEventListener('scroll', () => { placeChat(); placePreview(); }, true);
  new MutationObserver(() => { placeChat(); placePreview(); }).observe(document.getElementById('root'), { childList: true, subtree: true });

  // ---------------------------------------------------------------- the preview (shell/preview.js)
  // The editor's preview (media/previewview.js and browsercard.js, unchanged) mounted in a box laid
  // over the right column's Önizleme, as the chat's frame is over the middle one: moving it in the
  // page would load its frames again, and a browser card's page is the editor's own browser laid
  // over the card. Its scripts are the extension's (this page's resource roots), loaded once.
  const pvbox = el('div', 'ajanlar a-pvbox off');
  const part = (id) => { const e = el('div'); e.id = id; return e; };
  const pvBody = part('body');
  pvBody.append(part('strip'), part('main'));
  pvbox.append(part('head'), pvBody);
  document.body.append(pvbox);
  /** The mounted preview ({ receive }), its messages while it loads, and where the box was put last. */
  let pvView = null;
  let pvLoading = false;
  const pvWaiting = [];
  let pvPlaced = '';

  function loadScript(src, module) {
    return new Promise((done) => {
      const sc = document.createElement('script');
      sc.nonce = NONCE;
      if (module) { sc.type = 'module'; }
      sc.onload = () => done(true);
      sc.onerror = () => done(false);
      sc.src = src;
      document.head.append(sc);
    });
  }

  async function mountPreview(m) {
    if (pvView || pvLoading || typeof m.css !== 'string' || !Array.isArray(m.scripts) || typeof m.module !== 'string') { return; }
    const own = (u) => typeof u === 'string' && /^https:\/\/[^/]+\.vscode-(cdn|resource)\./.test(u);
    if (![...m.scripts, m.module].every(own)) { return; }
    pvLoading = true;
    // Its styles come first, so Ajanlar's own (ajanlar.css) fit it into the column.
    const style = document.createElement('style');
    style.textContent = m.css;
    document.head.prepend(style);
    window.STR = { ...(window.STR || {}), ...(m.strings && typeof m.strings === 'object' ? m.strings : {}) };
    for (const k of ['PDFJS_URL', 'PDFJS_WORKER_URL']) { if (m.globals && own(m.globals[k])) { window[k] = m.globals[k]; } }
    for (const src of m.scripts) { await loadScript(src, false); }
    await loadScript(m.module, true);
    pvLoading = false;
    if (!window.FaustianPreview) { return; }
    pvView = window.FaustianPreview.mount(pvbox, { postMessage: (msg) => post({ op: 'pv', msg }) });
    for (const msg of pvWaiting.splice(0)) { pvView.receive(msg); }
    placePreview();
  }

  /** The slot watched for its size (it is laid out after it is put in the page, or when a layer over it goes). */
  let pvSlot = null;
  const pvSized = new ResizeObserver(() => placePreview());
  /** The box lies over the Önizleme slot of the chat page; out of it, it is hidden (a browser card's page with it). */
  function placePreview() {
    const slot = state && state.area === 'ajanlar' && data.route === 'chat' ? document.querySelector('#root .ajan .pvslot') : null;
    if (slot !== pvSlot) { if (pvSlot) { pvSized.unobserve(pvSlot); } pvSlot = slot; if (slot) { pvSized.observe(slot); } }
    let key = 'off';
    if (slot) {
      const r = slot.getBoundingClientRect();
      key = `${r.left},${r.top},${r.width},${r.height}`;
      if (key !== pvPlaced) { Object.assign(pvbox.style, { left: `${r.left}px`, top: `${r.top}px`, width: `${r.width}px`, height: `${r.height}px` }); }
    }
    pvbox.classList.toggle('off', !slot);
    if (key === pvPlaced) { return; }
    pvPlaced = key;
    if (window.FaustianBrowser && window.FaustianBrowser.relayout) { window.FaustianBrowser.relayout(); }
  }

  // ---------------------------------------------------------------- the extension's messages
  /** Previews asked of the extension, by path: { at, p }. */
  const previews = new Map();
  let rightTab = 'preview';
  let shownPreview = null;
  let rawPreview = false;

  FS.listen('ajanlar', (m) => {
    if (m.op === 'chatOpen') { skinSent.delete(m.id); openFrame(m); return; }
    if (m.op === 'pvMount') { mountPreview(m); return; }
    if (m.op === 'pv') { if (pvView) { pvView.receive(m.msg); } else if (pvWaiting.length < 100) { pvWaiting.push(m.msg); } return; }
    if (m.op === 'chatMsg' && typeof m.id === 'string') { const f = frames.get(m.id); if (f) { f.frame.contentWindow.postMessage(m.msg, '*'); } return; }
    // The extension found the chat at work when asked to close it: the user is asked first.
    if (m.op === 'askClose' && typeof m.id === 'string') { closeChat({ id: m.id, name: typeof m.name === 'string' ? m.name : '', state: 'running' }); return; }
    if (m.op === 'chatGone' && typeof m.id === 'string') { const f = frames.get(m.id); if (f) { f.frame.remove(); frames.delete(m.id); } asked.delete(m.id); placeChat(); if (state && state.area === 'ajanlar') { redraw(); } return; }
    if (m.op === 'preview' && typeof m.path === 'string') { previews.set(`${m.raw ? 'raw:' : ''}${m.path}`, { at: Date.now(), p: m }); if (state && state.area === 'ajanlar') { redraw(); } return; }
    if (m.op === 'rightTab' && ['preview', 'changes', 'subs', 'term'].includes(m.tab)) { rightTab = m.tab; redraw(); return; }
    if (m.op === 'newAgent') { openNew(m.data || {}, m.text || ''); return; }
    if (m.op === 'newAccounts') { if (nw && Array.isArray(m.accounts)) { nw.data.accounts = m.accounts; nw.data.best = m.best || null; drawNew(); } return; }
    if (m.op === 'newEarlier') { if (nw) { nw.earlier = { key: `${m.account}|${m.cwd || ''}`, list: Array.isArray(m.list) ? m.list : [] }; drawNew(); } return; }
    // The folders as the hub read them after the dialog opened: the one picked stays picked.
    if (m.op === 'newPlaces') { if (nw && Array.isArray(m.places)) { const cur = nw.data.places.find((p) => p.path === nw.cwd); nw.data.places = cur && !m.places.some((p) => p.path === nw.cwd) ? [cur, ...m.places] : m.places; drawNew(); } return; }
    if (m.op === 'newFiles') { if (nw && Array.isArray(m.files)) { nw.files = [...nw.files, ...m.files].slice(0, 20); drawNew(); } return; }
    // A folder picked: its choices start anew. The same folder read again (the hub's answer after
    // the pick) keeps what the owner chose there meanwhile ("Var olan worktree" and which one).
    if (m.op === 'newPlace') { if (nw && m.place) { const again = nw.cwd === m.place.path; nw.data.places = [m.place, ...nw.data.places.filter((p) => p.path !== m.place.path)]; nw.cwd = m.place.path; if (!again) { nw.wt = 'auto'; nw.have = null; nw.resume = null; } drawNew(); } else if (nw && m.home === true) { nw.cwd = null; nw.wt = 'auto'; nw.have = null; nw.resume = null; drawNew(); } return; }
    if (m.op === 'newDone') { if (!nw) { return; } if (m.ok) { closeNew(); } else { nw.busy = false; nw.error = m.error || 'Başlatılamadı.'; drawNew(); } }
  });

  // ---------------------------------------------------------------- Ajanlar: the chat (2-ajan.html)
  let inboxQuery = '';
  /** The owner's marks on a chat (chatflags.js): the words in the editor's language, and the row's menu open (`{id, x, y}`). */
  const word = (k, fallback) => (data.words && typeof data.words[k] === 'string' && data.words[k]) || fallback;
  let rowMenu = null;
  const setFlag = (c, flag, on) => post({ op: 'flag', chat: c.id, flag, on });
  /** The star (Takip et) of a row or the head: shown on hover, always when set. */
  function starBtn(c, cls) {
    const st = el('button', `${cls}${c.starred ? ' on' : ''}`);
    st.type = 'button';
    st.title = c.starred ? word('flagUnfollow', 'Takibi bırak') : word('flagFollow', 'Takip et');
    st.setAttribute('aria-pressed', c.starred ? 'true' : 'false');
    st.append(icon('star', 12));
    st.addEventListener('click', (e) => { e.stopPropagation(); setFlag(c, 'starred', !c.starred); });
    return st;
  }
  /** A row's right-click menu: follow, important, close. */
  function rowMenuOf(c) {
    const m = el('div', 'rowmenu');
    m.style.left = `${rowMenu.x}px`;
    m.style.top = `${rowMenu.y}px`;
    const opt = (text, iconName, run) => { const o = el('button', 'o'); o.type = 'button'; if (iconName) { o.append(icon(iconName, 12)); } o.append(document.createTextNode(text)); o.addEventListener('click', (e) => { e.stopPropagation(); rowMenu = null; run(); redraw(); }); return o; };
    m.append(
      opt(c.starred ? word('flagUnfollow', 'Takibi bırak') : word('flagFollow', 'Takip et'), 'star', () => setFlag(c, 'starred', !c.starred)),
      opt(c.important ? word('flagNotImportant', 'Önemli işaretini kaldır') : word('flagImportant', 'Önemli olarak işaretle'), 'flag', () => setFlag(c, 'important', !c.important)),
      opt(word('flagMenuClose', 'Sohbeti kapat'), 'x', () => closeChat(c)),
    );
    return m;
  }
  document.addEventListener('click', () => { if (rowMenu) { rowMenu = null; redraw(); } });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && rowMenu) { rowMenu = null; redraw(); } });

  /** A chat whose agent is at work: running, starting, or waiting on a permission in its turn. */
  const atWork = (c) => ['running', 'starting', 'permission'].includes(c.state);
  /** X on a chat: one at work is asked first ("Durdur ve kapat" or "Vazgeç"); an idle one closes at once. */
  async function closeChat(c) {
    if (!atWork(c)) { post({ op: 'close', chat: c.id }); return; }
    const got = await FS.states.confirm({
      title: 'Ajan çalışıyor, kapatılsın mı?',
      text: `${c.name || 'Bu ajan'} şu an çalışıyor. Kapatırsan durur ve yaptığı iş yarıda kalır.`,
      yes: { text: 'Durdur ve kapat', danger: true },
      no: 'Vazgeç',
    });
    if (got) { post({ op: 'close', chat: c.id, stop: true }); }
  }

  /** A chat that waits for the owner (chattree.js needsOwner): a permission or a question, or it failed. */
  const needsOwner = (c) => !!(c.ask || c.asking || c.state === 'permission' || c.state === 'failed');
  /** The owner's chats whose agents' chats are unfolded, and whether the agents' own group is ('*'). */
  const unfolded = new Set();

  /** A small way on in a chat's line: "Devam et", "Başka hesapla" (not the row's own click). */
  function outcomeBtn(text, run) {
    const b2 = el('button', 'onward', text);
    b2.type = 'button';
    b2.addEventListener('click', (e) => { e.stopPropagation(); run(); });
    return b2;
  }

  /**
   * The chats' rows in the page's rail as the last draw left them, by what each is drawn from
   * (`faRow`): a row the same as one of them is not built again (`inboxItem`). With fifty agents
   * the rail is drawn anew many times a minute for one row's state, and building the fifty took
   * longer than a frame on a slow machine (Linux' CI: 10–37 ms, the page's own work).
   */
  let drawnRows = new Set();
  /** How many chats' rows, and parts of the rail beside its list (`railPart`), were built since the page loaded: the tests read them (`FaustianRail`). */
  let rowsBuilt = 0;
  let partsBuilt = 0;
  window.FaustianRail = { rowsBuilt: () => rowsBuilt, partsBuilt: () => partsBuilt };

  /**
   * A chat's row; one the same as a row in the page (`drawnRows`) is only a stand-in with its key:
   * `railRows` keeps the row drawn, and the stand-in is built where it would go in itself
   * (`builtRows`, `railRows`).
   */
  function inboxItem(c, on, kid) {
    const key = JSON.stringify(['it', c, on, !!kid, narrow(), ago(c.last || c.since)]);
    if (!drawnRows.has(key)) { return chatRow(c, on, kid, key); }
    const stand = document.createElement('div');
    stand.faRow = key;
    stand.faBuild = () => chatRow(c, on, kid, key);
    return stand;
  }

  /**
   * The rail's parts beside its list (its top, search, places and foot) drawn as they are in the
   * page (`drawnParts`, each with the key of what it is drawn from): a part the same is only a
   * stand-in, as a row is (`inboxItem`). A row's state then builds no part of the rail but the row.
   */
  let drawnParts = new Set();

  /** A part of the rail drawn from `key` (all `make` reads), or its stand-in when one is drawn. */
  function railPart(key, make) {
    const built = () => { partsBuilt += 1; const x = make(); x.faRow = key; return x; };
    if (!drawnParts.has(key)) { return built(); }
    const stand = document.createElement('div');
    stand.faRow = key;
    stand.faBuild = built;
    return stand;
  }

  /** The stand-ins (`inboxItem`, `railPart`) built, where the rail goes in whole. */
  function builtRows(col) {
    for (const x of [...col.children]) { if (x.faBuild) { x.replaceWith(x.faBuild()); } }
    const list = col.querySelector(':scope > .list');
    if (!list) { return col; }
    for (const x of [...list.children]) { if (x.faBuild) { x.replaceWith(x.faBuild()); } }
    return col;
  }

  function chatRow(c, on, kid, key) {
    rowsBuilt += 1;
    const it = el('div', `it${on ? ' on' : ''}${kid ? ' kid' : ''}`);
    // What it is drawn from (`railRows`): a row with the same is kept as it is.
    it.faRow = key;
    const g = el('div', 'grow');
    const l1 = el('div', 'l1');
    l1.append(el('span', 'nm ell', c.name), ...(c.important ? [flagMark()] : []), el('span', 'tm', ago(c.last || c.since)));
    const l3 = el('div', 'l3 ell');
    if (c.ask) { l3.append(el('span', 'dot wait'), document.createTextNode(`İzin: ${c.ask.title || c.ask.detail}`)); }
    else if (c.asking) { l3.append(el('span', 'dot wait'), document.createTextNode('Soru soruyor')); }
    else if (c.state === 'running' || c.state === 'starting') { l3.append(el('span', 'dot run'), document.createTextNode([c.live ? [c.live.verb, c.live.what].filter(Boolean).join(' ') : c.state === 'starting' ? 'Başlıyor' : 'Düşünüyor', c.subagents ? `${c.subagents} alt ajan` : ''].filter(Boolean).join(' · '))); }
    // Once its turn is over (chatoutcome.js): "Bitti" only for work that finished.
    else if (c.outcome === 'children') { l3.append(el('span', 'dot run'), document.createTextNode(c.outcomeText || `Alt işler yürütülüyor · ${c.childrenRunning}`)); }
    else if (c.outcome === 'interrupted') { l3.append(el('span', 'dot wait'), el('span', 'txt', 'Yarım kaldı'), outcomeBtn('Devam et', () => post({ op: 'act', act: 'continue', chat: c.id }))); }
    else if (c.outcome === 'limit') { l3.append(el('span', 'dot err'), el('span', 'txt', c.outcomeText || 'Limit doldu'), outcomeBtn('Başka hesapla', () => post({ op: 'act', act: 'handover', chat: c.id }))); }
    // Its agent never started (the hub's notStarted says why; the chat's notice says the rest).
    else if (c.outcome === 'not_started') { l3.append(el('span', 'dot err'), el('span', 'ell', c.outcomeText || 'Başlamadı')); }
    else if (c.state === 'failed') { l3.append(el('span', 'dot err'), document.createTextNode('Hata')); }
    else if (c.state === 'sleeping') { l3.append(el('span', 'dot idle'), document.createTextNode('Uyuyor')); }
    else { const fin = c.outcome ? c.outcome === 'done' : !!c.title; l3.textContent = fin ? '✓ Bitti' : 'Mesajını bekliyor'; if (on && fin) { l3.classList.add('ok'); } }
    // A line with a way on keeps its words whole: the button goes under them when both do not
    // fit ("Limit doldu · 18:00'de açılır", then "Başka hesapla").
    if (l3.querySelector('.onward')) { l3.classList.remove('ell'); l3.classList.add('wrap'); }
    g.append(l1, el('div', `l2 ell${c.title ? '' : ' faint'}`, c.title || 'Henüz mesaj yok'), l3);
    // An agent's chat shown in the list itself (it waits for the owner): who started it.
    if (!kid && (c.under || c.orphan) && c.starter) { g.append(el('div', 'l4 ell', `↳ ${c.starter} başlattı`)); }
    const close = el('button', 'x');
    close.type = 'button';
    close.title = 'Sohbeti kapat';
    close.append(icon('x', 11));
    close.addEventListener('click', (e) => { e.stopPropagation(); closeChat(c); });
    // The narrow rail (shell/rail.css, under 960 px) keeps the avatar and this dot: the line's state.
    const st = l3.querySelector('.dot');
    const tone = st ? [...st.classList].filter((x) => x !== 'dot').join(' ') : l3.textContent.startsWith('✓') ? 'done' : 'idle';
    const rdot = el('span', `fa-rdot dot ${tone || 'idle'}`);
    rdot.setAttribute('aria-hidden', 'true');
    it.append(avatar(c.name, c.color, c.logo || c.tool), g, starBtn(c, 'star'), close, rdot);
    if (c.starred) { it.classList.add('starred'); }
    it.addEventListener('click', () => post({ op: 'show', chat: c.id }));
    // The narrow rail shows icons: the words it had are its name and title.
    if (narrow()) {
      const text = ['.nm', '.l3'].map((q) => { const x = it.querySelector(q); return x ? x.textContent.trim() : ''; }).filter(Boolean).join(' · ');
      it.title = text;
      it.setAttribute('aria-label', text);
    }
    it.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      e.stopPropagation();
      const box = it.closest('.inbox');
      const r = box ? box.getBoundingClientRect() : { left: 0, top: 0, width: 296, height: 600 };
      // Inside the list's column, which cuts off what goes past it.
      rowMenu = { id: c.id, x: Math.max(4, Math.min(e.clientX - r.left, r.width - 214)), y: Math.max(4, Math.min(e.clientY - r.top, r.height - 124)) };
      redraw();
    });
    return it;
  }

  /**
   * The folded row of the agents' chats under an owner's chat (or the agents' own group, `id` '*'):
   * "2 alt ajan", how many wait for the owner and how many work; a click unfolds them.
   */
  function foldRow(id, label, n, waiting, running, own) {
    const open = unfolded.has(id);
    const r = el('button', `fold${own ? ' own' : ''}${open ? ' open' : ''}`);
    r.type = 'button';
    r.faRow = JSON.stringify(['fold', id, label, n, waiting, running, !!own, open, narrow()]);
    r.setAttribute('aria-expanded', open ? 'true' : 'false');
    r.append(el('span', 'chev', open ? '▾' : '▸'), el('span', 'fl ell', label));
    if (n !== '') { r.append(el('span', 'cnt', String(n))); }
    if (waiting) { r.append(el('span', 'fb wait', `${waiting} seni bekliyor`)); }
    if (running) { r.append(el('span', 'fb run', `${running} çalışıyor`)); }
    r.addEventListener('click', () => { if (open) { unfolded.delete(id); } else { unfolded.add(id); } redraw(); });
    return r;
  }

  /** Under an owner's chat: its agents' chats, folded; those waiting for the owner stand in the list already. */
  function kidsOf(list, c, rest) {
    list.append(foldRow(c.id, `${c.kids} alt ajan`, '', c.kidsWaiting, c.kidsRunning));
    if (unfolded.has(c.id)) { for (const k of rest) { list.append(inboxItem(k, k.id === data.chat, true)); } }
  }

  /** Where the hub is, as the window last said (`shell.pageMsg {page: "hub"}`): the rail's foot says it. */
  let hubState = null;
  window.addEventListener('faustian-page', (e) => {
    const d = e.detail || {};
    if (d.page !== 'hub' || !d.msg || d.msg.type !== 'hubStatus') { return; }
    hubState = { state: d.msg.state, note: d.msg.note || '' };
    // The rail's foot alone: the list keeps its scroll and its focus.
    const foot = document.querySelector('#root .ajan .inbox .fa-hub');
    if (foot) { foot.replaceWith(hubLine()); }
  });

  /** The rail's last line: the hub ready, starting, or lost (with the top bar's words then); empty until the window said. */
  function hubLine() {
    const st = hubState ? hubState.state : '';
    const line = el('div', `fa-hub ${st}`);
    if (!hubState) { line.hidden = true; return line; }
    line.append(el('span', 'dot'), el('span', 'ell', st === 'ready' ? 'hub hazır' : st === 'lost' ? (hubState.note || 'hub bağlantısı koptu') : 'hub bağlanıyor…'));
    if (narrow()) { line.title = line.textContent; }
    return line;
  }

  /** The rail's foot: each signed-in account's use (its 5-hour window, else its week) as a bar, then the hub.
   * The use is design/'s button: it opens the accounts (with none signed in, it says "Hesaplar"). */
  function railFoot(s) {
    const foot = el('div', 'foot fa-rail-foot');
    const accs = (s.accounts || []).filter((a) => a.signedIn && a.read !== false);
    const use = el('button', 'fa-use');
    use.type = 'button';
    use.setAttribute('aria-label', accs.length ? 'Hesaplar: hesapların kullanımı' : 'Hesaplar');
    if (data.route === 'accounts') { use.setAttribute('aria-current', 'page'); }
    use.addEventListener('click', () => post({ op: 'route', route: 'accounts' }));
    if (!accs.length) {
      const row = el('span', 'fa-u fa-none');
      row.append(icon('user', 12), el('span', 'nm ell', 'Hesaplar'), el('span', 'pc nil', 'giriş yok'));
      use.append(row);
    }
    {
      for (const a of accs.slice(0, 4)) {
        const v = a.h5 != null ? a.h5 : a.week;
        const row = el('span', 'fa-u');
        row.title = a.h5 != null ? '5 saatlik pencere' : a.week != null ? 'Bu hafta' : 'Kullanımı bilinmiyor: ajanları henüz söylemedi';
        const bar = el('span', `fa-bar${v == null ? ' nil' : v >= 90 ? ' hi' : ''}`);
        const i = el('i');
        i.style.width = `${v == null ? 0 : Math.max(2, Math.min(100, v))}%`;
        bar.append(i);
        row.append(icon('user', 12), el('span', 'nm ell', [a.label, a.plan].filter(Boolean).join(' · ')), el('span', `pc${v == null ? ' nil' : v >= 90 ? ' hi' : ''}`, v == null ? 'bilinmiyor' : `%${v}`), bar);
        use.append(row);
      }
      foot.append(use);
    }
    foot.append(hubLine());
    return foot;
  }

  function inbox(s) {
    // design/'s rail: "+ Yeni ajan" and the search on top, the places (Ajanlar, Geçmiş), the chats
    // by project, each account's use and the hub at the foot.
    const col = el('aside', 'panel inbox rail');
    // The narrow rail is wide again while its search is used or a row's menu is open (rail.css):
    // the rail says so itself (`fa-wide`), and the body for the grid around it (`fa-railwide`).
    // The search in use is also the one with the keyboard (`document.activeElement`) and one just
    // pressed: a window without the system's focus (Windows) gives the page no focus event.
    const wide = (on) => bodyClass('fa-railwide', on, () => col.classList.toggle('fa-wide', on));
    narrowBody();
    drawnParts = new Set([...document.querySelectorAll('#root .ajan .inbox > *')].map((x) => x.faRow).filter((k) => k !== undefined));
    drawnRows = new Set([...document.querySelectorAll('#root .ajan .inbox > .list > .it')].map((x) => x.faRow));
    const searching = () => { const a = document.activeElement; return Boolean(a && a.matches && a.matches('#root .ajan .search input')); };
    wide(Boolean(inboxQuery || rowMenu || searching()));
    const say = (x, text) => { x.title = text; x.setAttribute('aria-label', text); };
    const head = railPart(JSON.stringify(['top', MAC]), () => {
      const h = el('div', 'fa-rail-top');
      const add = btn('', 'fa-new', () => post({ op: 'newAgent' }));
      add.append(document.createTextNode('+ Yeni ajan '), el('span', 'k', MAC ? '⌘N' : 'Ctrl+N'));
      h.append(add);
      return h;
    });
    // The search as drawn (its words are the input's own, not drawn: one kept keeps them).
    const top = railPart(JSON.stringify(['search', MAC]), () => {
      const t = el('div', 'searchrow');
      const search = el('label', 'search');
      const input = el('input');
      input.placeholder = 'Sohbetlerde ara';
      input.value = inboxQuery;
      input.addEventListener('focus', () => wide(true));
      input.addEventListener('pointerdown', () => wide(true));
      input.addEventListener('blur', () => { if (!regridding && !inboxQuery.trim() && !rowMenu) { wide(false); } });
      input.addEventListener('input', () => { inboxQuery = input.value; redraw(); const again = document.querySelector('#root .ajan .search input'); if (again) { again.focus(); again.setSelectionRange(input.selectionStart, input.selectionEnd); } });
      search.append(icon('search'), input, kbd(MAC ? '⌘⌥J' : 'Ctrl+Alt+J'));
      t.append(search);
      return t;
    });
    // The places: the chats, the projects and their work items, the closed chats with the figures.
    const nav = railPart(JSON.stringify(['places', data.route, data.pendingCount, data.reviewFiles, narrow()]), () => {
      const n = el('div', 'fa-places');
      const place = (route, label, iconName, on, count) => {
        const p = el('button', `fa-place${on ? ' on' : ''}`);
        p.type = 'button';
        p.dataset.route = route;
        if (on) { p.setAttribute('aria-current', 'page'); }
        p.append(icon(iconName, 15), el('span', null, label));
        if (count) { p.append(el('span', 'fa-sr', ', '), el('span', 'fa-count', String(count))); }
        if (!on) { p.addEventListener('click', () => post({ op: 'route', route })); }
        return p;
      };
      n.append(place('pending', 'Bekleyenler', 'inbox', data.route === 'pending', data.pendingCount), place('chat', 'Ajanlar', 'grid', data.route !== 'projects' && data.route !== 'accounts' && data.route !== 'settings' && data.route !== 'review' && data.route !== 'pending'), place('review', 'İnceleme', 'diff', data.route === 'review', data.reviewFiles), place('projects', 'Projeler', 'board', data.route === 'projects'), place('history', 'Geçmiş', 'clock', false));
      // The narrow rail shows icons: the words they had are their names.
      if (narrow()) { n.querySelectorAll('.fa-place').forEach((p) => say(p, p.textContent.trim())); }
      return n;
    });
    const list = el('div', 'list');
    const q = inboxQuery.trim().toLocaleLowerCase('tr');
    const all = (s.chats || []).slice().sort((x, y) => (y.last || y.since || 0) - (x.last || x.since || 0));
    // The owner's chats are the list. An agent's chat folds under the chat that started it, or into
    // the agents' own group when its starter is gone; it stands in the list while it waits for the
    // owner, and when it is the one shown. A search finds every chat.
    const placed = (c) => !!(c.under || c.orphan);
    const shownHere = (c) => !placed(c) || needsOwner(c) || c.id === data.chat || !!q;
    const chats = all.filter((c) => shownHere(c) && (!q || `${c.name} ${c.title} ${c.project}`.toLocaleLowerCase('tr').includes(q)));
    // Its sub-tasks still running count as at work (chatoutcome.js).
    const busy = (c) => c.state === 'running' || c.state === 'starting' || c.outcome === 'children';
    // A question or a permission is not missed: on top. The rest by project (the hub's
    // `projectPath`: a worktree's chats under their repository), the one last at work first;
    // in each, the chats at work first, then the latest.
    const projects = new Map();
    for (const c of chats.filter((x) => !x.ask && !x.asking)) {
      const k = c.projectPath || c.project || '';
      if (!projects.has(k)) { projects.set(k, [c.project || 'Ev klasörü', []]); }
      projects.get(k)[1].push(c);
    }
    const groups = [
      ['Seni bekliyor', 'wait', chats.filter((c) => c.ask || c.asking)],
      ...[...projects.values()].map(([name, items]) => [name, 'proj', items.filter(busy).concat(items.filter((c) => !busy(c)))]),
    ];
    // The followed chats on top, in Takipte (media/shell/chat-order.js), folded ones too; important first in each group.
    const order = window.FaustianChatOrder;
    const inTakipte = (c) => !!(order && c.starred);
    const shownGroups = order ? order.pinned(groups, order.followed(s.chats, (c) => !q || `${c.name} ${c.title} ${c.project}`.toLocaleLowerCase('tr').includes(q)), word('flagGroup', 'Takipte')) : groups;
    for (const [title, tone, items] of shownGroups) {
      if (!items.length) { continue; }
      const g = el('div', 'grp');
      const label = el('span', `h-label${tone ? ` ${tone}` : ''}`);
      // A project's name as it is (its own case); its count beside it.
      if (tone === 'proj') { label.append(el('span', 'pn', title), el('span', 'cnt', ` · ${items.length}`)); } else { label.textContent = tone ? `${title} · ${items.length}` : title; }
      g.append(label);
      list.append(g);
      for (const c of items) {
        list.append(inboxItem(c, c.id === data.chat));
        // A followed agent's chat stands in Takipte, not in its starter's fold too.
        const f = order ? order.foldOf(c, all) : c;
        if (!q && !placed(c) && f.kids) { kidsOf(list, f, all.filter((k) => k.under === c.id && !inTakipte(k) && !(needsOwner(k) || k.id === data.chat))); }
      }
    }
    // The agents' chats whose starter is closed: one folded row.
    const orphans = q ? [] : all.filter((c) => c.orphan && !inTakipte(c));
    if (orphans.length) {
      const g = el('div', 'grp');
      g.append(el('span', 'h-label', 'Diğer'));
      list.append(g);
      const waiting = orphans.filter(needsOwner).length;
      list.append(foldRow('*', 'Ajanların açtığı sohbetler', orphans.length, waiting, orphans.filter((c) => c.state === 'running' || c.state === 'starting').length, true));
      if (unfolded.has('*')) { for (const c of orphans.filter((k) => !needsOwner(k) && k.id !== data.chat)) { list.append(inboxItem(c, c.id === data.chat, true)); } }
    }
    // No chat yet: one plain line, as design/ says it (the middle says the rest); a search that finds none says so.
    if (!chats.length && !orphans.length) { list.append(q ? el('div', 'empty', 'Aramaya uyan sohbet yok.') : el('div', 'fa-nochat', `Henüz sohbet yok. ${MAC ? '⌘N' : 'Ctrl+N'} ile ilk ajanı başlat.`)); }
    // The foot from each signed-in account's use, the shown route and the hub (`railFoot`).
    const accs = (s.accounts || []).filter((a) => a.signedIn && a.read !== false).slice(0, 4).map((a) => [a.label, a.plan, a.h5, a.week]);
    const foot = railPart(JSON.stringify(['foot', accs, data.route === 'accounts', hubState, narrow()]), () => railFoot(s));
    col.append(head, top, nav, list, foot);
    // The narrow rail shows icons: the words they had are their names and titles.
    if (narrow()) {
      list.querySelectorAll('.fold').forEach((f) => say(f, [...f.children].filter((x) => !x.classList.contains('chev')).map((x) => x.textContent).join(' ')));
    }
    // The row's right-click menu; Takipte's title in its words' own language (its capitals).
    const menuFor = rowMenu && (s.chats || []).find((c) => c.id === rowMenu.id);
    if (menuFor) { col.append(rowMenuOf(menuFor)); }
    if (data.words && typeof data.words.lang === 'string') { list.querySelectorAll('.h-label.star').forEach((x) => { x.lang = data.words.lang; }); }
    // What each part and line was drawn as, before a11y.js adds to them (`railRows`).
    for (const x of [...col.children, ...list.children]) { if (x !== list && x.faRow === undefined) { x.faHtml = x.outerHTML; } }
    return col;
  }

  /** The important flag (Önemli) beside a chat's name. */
  function flagMark() {
    const f = el('span', 'flagmark');
    f.title = word('flagImportant', 'Önemli');
    f.append(icon('flag', 11));
    return f;
  }

  function chatColumn(s, c, focused) {
    // Beside another chat (`focused` true or false): the one at work is marked.
    const col = el('section', `panel chat${focused ? ' fa-focus' : ''}`);
    if (!c) {
      const none = el('div', 'none');
      // design/'s empty state: its mark, "Henüz ajan yok", what happens, "Ajana iş ver ⌘N".
      // With chats in the list but none in front, v2's own words for that (`flagNoChat`).
      const mark = el('div', 'fa-mark');
      mark.append(icon('spark', 18));
      const go = btn('Ajana iş ver ', 'primary', () => post({ op: 'newAgent' }));
      go.append(el('span', 'k', MAC ? '⌘N' : 'Ctrl+N'));
      if ((s.chats || []).length) { none.append(mark, el('h1', null, word('flagNoChat', 'Önde açık bir sohbet yok.').replace(/\.$/, '')), go); }
      else { none.append(mark, el('h1', null, 'Henüz ajan yok'), el('div', null, 'Bir işi anlat; Faustian uygun hesabı, modeli ve çalışma yerini seçer. Seçtiklerini burada görür, istersen değiştirirsin.'), go); }
      col.append(none);
      return col;
    }
    const d = data.detail && data.detail.id === c.id ? data.detail : null;
    const head = el('div', 'chead');
    const r1 = el('div', 'row');
    const act = (text, iconName, cls, what) => { const x = btn('', `sm ${cls}`, () => post({ op: 'act', chat: c.id, act: what })); x.prepend(icon(iconName)); x.append(document.createTextNode(text)); return x; };
    // design/'s pane head: the agent's mark and name, "tool · account · model", where it works,
    // how it is, and "Durdur" while it works (its title, the first message, is the list's).
    const name = el('h1', 'ell', c.name);
    if (c.title) { name.title = c.title; }
    const meta = el('span', 'fa-meta ell', [c.toolName, c.account, [c.model, d && d.level].filter(Boolean).join(' ')].filter(Boolean).join(' · '));
    const wt = c.project ? el('span', 'fa-wt') : null;
    if (wt) { wt.append(icon('branch', 12), el('span', 'ell', [c.project, d && d.branch].filter(Boolean).join(' · '))); }
    const working = c.state === 'running' || c.state === 'starting';
    // Not one of the row's `button.sm`s (shell/app.css hides those it has no account for).
    const stop = working ? el('button', 'fa-stop') : null;
    if (stop) {
      stop.type = 'button';
      // Its name is "Durdur" alone; the key is a hint beside it (title, aria-keyshortcuts), the
      // chip seen but not read.
      const key = MAC ? '⌘.' : 'Ctrl+.';
      const hint = el('span', 'k', key);
      hint.setAttribute('aria-hidden', 'true');
      stop.title = `Durdur (${key})`;
      stop.setAttribute('aria-keyshortcuts', MAC ? 'Meta+.' : 'Control+.');
      stop.append(icon('stop', 12), document.createTextNode('Durdur'), hint);
      stop.addEventListener('click', () => post({ op: 'act', chat: c.id, act: 'stop' }));
    }
    r1.append(avatar(c.name, c.color, null, 'sm'), name, meta, ...(wt ? [wt] : []), headState(c), el('span', 'grow'), ...(stop ? [stop] : []), headFlags(c), act('Devret', 'hand', 'ghost', 'handover'), act('Kodda aç', 'code', '', 'openCode'));
    const r2 = el('div', 'row chips');
    // How full the agent's context is, when its agent reports it.
    // (`fa-ctx fa-hc-whole`, not v2's: v3's head does not cut its number, assets/shell/team.css.)
    if (c.ctx != null) { const x = chip(document.createTextNode('Bağlam '), b(`${c.ctx}%`)); x.classList.add('fa-ctx', 'fa-hc-whole'); r2.append(x); }
    // The other open agents it may message through Faustian (list_chats' canMessage); a click opens
    // the chat's own "Şununla konuşur" menu, where links are made.
    if (d && d.reach && d.reach.n) {
      const talk = el('button', 'chip link');
      talk.type = 'button';
      talk.append(document.createTextNode('Konuşabilir: '), b(`${d.reach.n} ajan`));
      talk.title = d.reach.names.map((x) => `${x.name}${x.ask ? ' (önce sana sorulur)' : ''}`).join('\n');
      talk.addEventListener('click', () => { const slot = document.querySelector('#root .ajan .slot'); const r = talk.getBoundingClientRect(); skinTo(c.id, { op: 'links', x: slot ? Math.max(8, r.left - slot.getBoundingClientRect().left) : 8 }); });
      r2.append(talk);
    }
    head.append(r1, r2);
    const slot = el('div', 'slot');
    if (!frames.has(c.id)) { slot.append(el('div', 'loading', 'Sohbet açılıyor…')); }
    col.append(head, slot);
    return col;
  }

  /** The head's state, as the list's line says it, in design/'s badge (`.st` and its tone). */
  function headState(c) {
    const [tone, text] = c.ask ? ['wait', 'İzin istiyor']
      : c.asking ? ['wait', 'Soru soruyor']
      : c.state === 'starting' ? ['run', 'Başlıyor']
      : c.state === 'running' ? ['run', 'Çalışıyor']
      : c.outcome === 'children' ? ['sub', 'Alt işler yürütülüyor']
      : c.outcome === 'interrupted' ? ['halt', 'Yarım kaldı']
      : c.outcome === 'limit' ? ['limit', 'Limit doldu']
      : c.outcome === 'not_started' ? ['err', 'Başlamadı']
      : c.state === 'failed' ? ['err', 'Hata']
      : c.state === 'sleeping' ? ['idle', 'Uyuyor']
      : (c.outcome ? c.outcome === 'done' : !!c.title) ? ['done', 'Bitti'] : ['idle', 'Mesajını bekliyor'];
    return el('span', `st fa-st ${tone}`, text);
  }

  /** The head's marks: follow (the star) and important (the flag), each a toggle. */
  function headFlags(c) {
    const box = el('span', 'hflags');
    const imp = el('button', `hflag${c.important ? ' on' : ''}`);
    imp.type = 'button';
    imp.title = c.important ? word('flagNotImportant', 'Önemli işaretini kaldır') : word('flagImportant', 'Önemli olarak işaretle');
    imp.setAttribute('aria-pressed', c.important ? 'true' : 'false');
    imp.append(icon('flag', 14));
    imp.addEventListener('click', () => setFlag(c, 'important', !c.important));
    box.append(starBtn(c, 'hstar'), imp);
    return box;
  }

  function askPreview(chatId, p, raw) {
    const key = `${raw ? 'raw:' : ''}${p}`;
    const had = previews.get(key);
    if (had && Date.now() - had.at < 3000) { return had.p; }
    previews.set(key, { at: Date.now(), p: had ? had.p : null });
    post({ op: 'preview', chat: chatId, path: p, raw: !!raw });
    return had ? had.p : null;
  }

  function csvTable(text, tab) {
    const rows = String(text).split(/\r?\n/).filter(Boolean).slice(0, 40).map((l) => (tab ? l.split('\t') : (l.match(/("([^"]|"")*"|[^,]*)(,|$)/g) || []).map((x) => x.replace(/,$/, '').replace(/^"|"$/g, '').replace(/""/g, '"'))).slice(0, 12));
    const t = el('table');
    rows.forEach((r, i) => { const tr = el('tr'); for (const v of r) { tr.append(el(i ? 'td' : 'th', null, v)); } t.append(tr); });
    return t;
  }

  /** The document frame's styles: the tokens' values as this page has them, so the frame needs no variables of its own. */
  function docCss() {
    const css = getComputedStyle(document.documentElement);
    const v = (n) => css.getPropertyValue(n).trim().replace(/[^#0-9a-zA-Z(),.%\s-]/g, '');
    return `body{margin:0;background:${v('--bg0')};color:${v('--bubble-text')};font:13px/1.6 -apple-system,"SF Pro Text","Inter","Segoe UI",sans-serif;-webkit-font-smoothing:antialiased}
h1,h2,h3{color:${v('--tx')};font-weight:650;letter-spacing:-.02em;margin:0 0 8px}h1,h2{font-size:19px}h3{font-size:15px;margin-top:14px}
p{margin:0 0 10px}b,strong{color:${v('--tx')};font-weight:600}a{color:${v('--syn-function')};text-decoration:none}
table{width:100%;border-collapse:collapse;margin:14px 0;font-size:12.5px}th,td{text-align:left;padding:7px 10px;border-bottom:1px solid ${v('--line')}}th{color:${v('--tx3')};font-weight:500}
code{font:12px "SF Mono","JetBrains Mono",Menlo,monospace;background:${v('--bg3')};border:1px solid ${v('--line')};border-radius:5px;padding:1px 5px;color:${v('--inline-code')}}
pre{background:${v('--bg1')};border:1px solid ${v('--line')};border-radius:10px;padding:10px 12px;overflow:auto}pre code{background:none;border:0;padding:0;color:${v('--bubble-text')}}
ul,ol{padding-left:20px;margin:0 0 10px}blockquote{margin:0 0 10px;padding:2px 12px;border-left:2px solid ${v('--ember')};color:${v('--tx2')}}hr{border:0;border-top:1px solid ${v('--line')}}`;
  }

  /** The review's document frame: its selection for the editor's copy and select all, the same on its keys on macOS (they never reach the editor's Edit menu; elsewhere the browser does them), and the right-click menu (shell/clip.js). */
  const DOC_CLIP = `const doClip = (op) => { if (op === 'copy' || op === 'cut') { const text = String(getSelection()); if (text) { parent.postMessage({ faustianClip: { op: 'copied', text } }, '*'); return true; } }
  else if (op === 'selectAll') { getSelection().selectAllChildren(document.body); return true; } return false; };
addEventListener('message', (e) => { const c = e.data && e.data.faustianClip; if (e.source === parent && c) { doClip(c.op); } });
${MAC ? `addEventListener('keydown', (e) => { const k = String(e.key || '').toLowerCase();
  const op = e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey ? ({ c: 'copy', x: 'cut', a: 'selectAll' })[k] : '';
  if (op && doClip(op)) { e.preventDefault(); } });
` : ''}addEventListener('contextmenu', (e) => { e.preventDefault(); parent.postMessage({ faustianClip: { op: 'menu', x: e.clientX, y: e.clientY } }, '*'); });`;

  function previewBody(chatId, f) {
    const body = el('div', 'body');
    const p = askPreview(chatId, f.path, rawPreview);
    if (!p) { return body; }
    if (p.kind === 'image') { const i = document.createElement('img'); i.src = p.data; i.alt = ''; body.append(i); }
    else if (p.kind === 'md') {
      // What the agent wrote: in a frame without this page's reach. Its only script is this page's
      // (DOC_CLIP: the clipboard, shell/clip.js); the page's policy, which the frame keeps, runs no other.
      const fr = document.createElement('iframe');
      fr.setAttribute('sandbox', 'allow-scripts');
      fr.className = 'a-docframe';
      fr.title = f.name;
      fr.srcdoc = `<!DOCTYPE html><html><head><meta charset="utf-8"><style>${docCss()}</style></head><body>${String(p.html)}<script nonce="${NONCE}">${DOC_CLIP}<\/script></body></html>`;
      body.append(fr);
    }
    else if (p.kind === 'csv' || p.kind === 'tsv') { body.append(csvTable(p.text, p.kind === 'tsv')); }
    else if (p.kind === 'text') { body.append(el('pre', null, p.text)); }
    else { const big = el('div', 'big', (p.ext || f.kind || '?').toLocaleUpperCase('tr')); big.append(el('p', null, p.kind === 'gone' ? 'Dosya artık yok.' : p.kind === 'big' ? 'Önizleme için büyük. Kodda aç.' : 'Bu tür burada önizlenmiyor. Kodda aç.')); body.append(big); body.classList.add('center'); }
    return body;
  }

  function fileRow(chatId, ch, on) {
    const row = el('div', `file${on ? ' on' : ''}`);
    const name = el('span', 'grow ell');
    name.append(el('span', 'p', ch.dir), document.createTextNode(ch.name));
    row.append(icon('file'), name, el('span', 'plus', `+${ch.add}`), el('span', 'minus', `−${ch.del}`));
    row.title = 'Kodda aç';
    row.addEventListener('click', () => post({ op: 'openFile', chat: chatId, path: ch.path }));
    return row;
  }

  function thumb(f, on, onClick) {
    const th = el('div', `th${on ? ' on' : ''}`);
    const img = el('div', 'img');
    const cached = previews.get(f.path);
    if (f.kind === 'image' && cached && cached.p && cached.p.data) { const i = document.createElement('img'); i.src = cached.p.data; i.alt = ''; img.append(i); }
    else if (f.kind === 'md' && cached && cached.p && cached.p.kind === 'md') { img.classList.add('txt'); img.textContent = String(cached.p.html).replace(/<[^>]*>/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 90); }
    else { img.textContent = f.kind === 'image' ? 'IMG' : (f.kind || '?').toLocaleUpperCase('tr'); }
    th.append(img, el('div', 'nm', f.name));
    th.addEventListener('click', onClick);
    return th;
  }

  function contextColumn(c) {
    // design/'s side panel (odak.js): sections, not tabs. Its subagents when it started any,
    // then the files it changed, a line when none yet. (v2's "Önizleme" and "Terminal" tabs had
    // nothing behind them in the app; they are not drawn.)
    const col = el('aside', 'panel ctxp');
    const d = c && data.detail && data.detail.id === c.id ? data.detail : { files: [], changes: [], subagents: [], terminal: [], select: null };
    const pane = el('div', 'pane');
    const head = (label, n) => { const h = el('div', 'fa-sec'); h.append(el('h3', null, label)); if (n) { h.append(el('span', 'n', `· ${n}`)); } return h; };
    if (c && d.subagents.length) {
      const sec = el('section', 'fa-secs fa-subs');
      sec.append(head('Alt ajanlar', d.subagents.length));
      d.subagents.forEach((x) => {
        const row = el('div', 'file fa-sub');
        if (x.id) { row.addEventListener('click', () => post({ op: 'openSub', chat: c.id, item: x.id })); }
        // As the chat's box says it: "A", its type ("Explore") and its tool calls in "araç".
        const a = el('div', 'av xs', 'A');
        a.style.setProperty('--c', c.color);
        const g = el('span', 'grow ell');
        g.append(el('b', null, 'Alt ajan'), document.createTextNode(` · ${x.title}`));
        row.append(a, g);
        if (x.type) { row.append(el('span', 'faint', x.type)); }
        row.append(el('span', 'faint', `${x.steps} araç`), el('span', `tag ${x.state === 'running' ? 'wait' : x.state === 'failed' ? 'idle' : 'run'}`, x.state === 'running' ? 'ÇALIŞIYOR' : x.state === 'failed' ? 'DURDU' : 'BİTTİ'));
        sec.append(row);
      });
      pane.append(sec);
    }
    const files = el('section', 'fa-secs fa-files');
    files.append(head('Değişen dosyalar', d.changes.length));
    d.changes.forEach((ch) => files.append(fileRow(c.id, ch, false)));
    if (c && d.changes.length) { const r = el('div', 'row fa-acts'); r.append(btn('Hepsini incele', 'sm', () => post({ op: 'act', chat: c.id, act: 'reviewAll' }))); files.append(r); }
    else { files.append(el('div', 'empty', 'Bu sohbette değişen dosya yok.')); }
    pane.append(files);
    col.append(pane);
    return col;
  }

  /**
   * The page is redrawn column by column, and a column only when what it shows changed: the state comes
   * many times a second while an agent writes, and a redrawn preview frame would load again.
   */
  const pages = {};
  function columns(name, cls, makers, keys) {
    const p = pages[name];
    if (!p) {
      const main = el('div', `ajanlar ${cls}`);
      main.append(...makers.map((f) => builtRows(f())));
      pages[name] = { main, keys };
      return main;
    }
    keys.forEach((k, i) => {
      if (k === p.keys[i]) { return; }
      // The rail's list drawn anew (a row's state, with fifty agents many times a minute) stays
      // where it was scrolled to: a new list starts at its top. Its scroll is read only when the
      // rail goes in anew: the read lays out the page first, and a list kept keeps its scroll
      // (all its changes since its last frame, before this one's).
      const old = p.main.children[i];
      const was = old.classList.contains('inbox') ? old.querySelector('.list') : null;
      const fresh = makers[i]();
      if (was && railRows(old, fresh)) { return; }
      builtRows(fresh);
      const top = was ? was.scrollTop : 0;
      // The rail's search with the keyboard (the window crossing 960 px draws the rail anew)
      // keeps it in the new rail, with its selection: focus-start.js would put focus back on it,
      // with the caret at its end.
      const a = document.activeElement;
      const typing = a && a.matches('.search input') && old.contains(a) ? [a.selectionStart, a.selectionEnd, a.selectionDirection] : null;
      old.replaceWith(fresh);
      const list = top ? fresh.querySelector('.list') : null;
      if (list) { list.scrollTop = top; }
      const box = typing ? fresh.querySelector('.search input') : null;
      if (box) { box.focus({ preventScroll: true }); box.setSelectionRange(typing[0], typing[1], typing[2] || 'none'); }
    });
    p.keys = keys;
    return p.main;
  }

  /**
   * The rail drawn anew where only its list changed (a row's state, with fifty agents many times
   * a minute): the rail stays, and in its list each row (`faRow`) or line the same as before
   * stays as it is; the others go in their places. One row's change puts one row in the page to
   * be styled and laid out, not the fifty (v2's new rail took longer than a frame then, under
   * load), and the list keeps its scroll. False when more than the list changed: the new rail
   * goes in instead, and while a row's menu is open (the app's rowmenu.js adds to the one drawn).
   * A row kept keeps focus; focus-start.js moves it on to the shown chat's row when another one
   * is shown meanwhile, as it puts it back on a row drawn anew.
   */
  function railRows(old, fresh) {
    if (rowMenu || old.children.length !== fresh.children.length) { return false; }
    const list = old.querySelector(':scope > .list');
    const next = fresh.querySelector(':scope > .list');
    const drawnAs = (x) => (x.faRow !== undefined ? x.faRow : x.faHtml);
    const same = (a, b) => drawnAs(a) !== undefined && drawnAs(a) === drawnAs(b);
    if (!list || !next || [...old.children].some((a, i) => a !== list && !same(a, fresh.children[i]))) { return false; }
    const free = [...list.children];
    const want = [...next.children].map((b) => {
      const at = free.findIndex((a) => a && same(a, b));
      if (at < 0) { return b.faBuild ? b.faBuild() : b; }
      const a = free[at];
      free[at] = null;
      return a;
    });
    for (const a of free) { if (a) { a.remove(); } }
    // Those already in order (the longest such run) stay; the others are put before the next.
    const pos = new Map([...list.children].map((a, i) => [a, i]));
    const tails = [];
    const prev = new Map();
    for (const a of want) {
      if (!pos.has(a)) { continue; }
      let lo = 0;
      let hi = tails.length;
      while (lo < hi) { const mid = (lo + hi) >> 1; if (pos.get(tails[mid]) < pos.get(a)) { lo = mid + 1; } else { hi = mid; } }
      prev.set(a, lo ? tails[lo - 1] : null);
      tails[lo] = a;
    }
    const stay = new Set();
    for (let a = tails[tails.length - 1]; a; a = prev.get(a)) { stay.add(a); }
    let after = null;
    for (let i = want.length - 1; i >= 0; i -= 1) {
      if (!stay.has(want[i])) { list.insertBefore(want[i], after); }
      after = want[i];
    }
    old.className = fresh.className;
    return true;
  }

  function chatPage(s) {
    const c = (s.chats || []).find((x) => x.id === data.chat) || null;
    if (c && !frames.has(c.id) && !asked.has(c.id)) { asked.add(c.id); post({ op: 'frame', chat: c.id }); }
    if (c) { sendSkin(c.id); }
    const d = c && data.detail && data.detail.id === c.id ? data.detail : null;
    // The row as its column draws it: its time as said ("şimdi"), not the hub's lastActivity,
    // which is new with each part of a streamed answer (the column is not drawn again for it).
    const drawn = c && { ...c, last: ago(c.last || c.since), since: undefined };
    // Chats in panes (the window's ⌘\\, `panes`): a page of their own, as design/'s grid has no
    // right panel.
    const p = data.panes;
    const list = c && p && Array.isArray(p.chats) ? p.chats.map((id) => (s.chats || []).find((x) => x.id === id)).filter(Boolean) : [];
    if (list.length >= 2 && list.some((x) => x.id === c.id)) {
      const heads = list.map((x) => [x.id, x.name, x.title, x.color, x.toolName, x.account, x.model, x.state, headState(x).textContent]);
      const keys = [
        railKey(s),
        JSON.stringify([p, heads, p.layout === 'focus' ? [drawn, d && d.branch, d && d.reach, d && d.level, frames.has(c.id)] : null]),
      ];
      return columns('panes', 'ajan fa-panes', [() => inbox(s), () => panesColumn(s, list, p)], keys);
    }
    const keys = [
      railKey(s),
      JSON.stringify([drawn, d && d.branch, d && d.reach, d && d.level, c && frames.has(c.id), !c && !!(s.chats || []).length]),
      JSON.stringify([c && c.id, c && c.color, d, rightTab]),
    ];
    return columns('chat', 'ajan', [() => inbox(s), () => chatColumn(s, c, null), () => contextColumn(c)], keys);
  }

  /** Chats in panes (`areaData.panes {chats, focused, layout}`): design/'s layout bar (how many,
   * at work, waiting on you; "Izgara / Yığın / Odak"; "Böl"), then the panes. "Izgara": each in
   * a cell under design/'s pane head (three: the first two rows tall; five or six: three
   * columns). "Yığın": the one at work large, the others as strips beside it ("Öteki ajanlar ·
   * canlı"), a click on one takes it to work. "Odak": the one at work alone, under the chat's own
   * head. Each shown pane's place is its `.slot` (`data-pane`: its index in `chats`), where the
   * window lays its chat island; compat.js says them, none for one not shown. */
  function panesColumn(s, list, p) {
    const col = el('section', 'fa-pn');
    col.dataset.layout = p.layout;
    const at = Math.max(0, list.findIndex((x) => x.id === p.focused));
    const bar = el('div', 'fa-pn-bar');
    const working = list.filter((x) => x.state === 'running' || x.state === 'starting').length;
    const waiting = list.filter((x) => x.ask || x.asking).length;
    const meta = [`${list.length} bölme`, working ? `${working} çalışıyor` : null, waiting ? `${waiting} seni bekliyor` : null].filter(Boolean).join(' · ');
    const seg = el('div', 'fa-seg');
    seg.setAttribute('role', 'group');
    seg.setAttribute('aria-label', 'Düzen şablonu');
    [['grid', 'Izgara'], ['stack', 'Yığın'], ['focus', 'Odak']].forEach(([mode, text], i) => {
      const x = el('button', `fa-seg-${mode}`, text);
      x.type = 'button';
      x.setAttribute('aria-pressed', p.layout === mode ? 'true' : 'false');
      x.title = `${text} (${MAC ? '⌥⌘' : 'Ctrl+Alt+'}${i + 1})`;
      x.addEventListener('click', () => post({ op: 'paneLayout', mode }));
      seg.append(x);
    });
    const split = el('button', 'iconbtn sm fa-pn-split');
    split.type = 'button';
    split.title = `Böl (${MAC ? '⌘\\' : 'Ctrl+\\'})`;
    split.setAttribute('aria-label', 'Böl');
    split.append(icon('split', 14));
    split.addEventListener('click', () => post({ op: 'paneSplit' }));
    bar.append(el('h2', null, 'Ajanlar'), el('span', 'meta ell', meta), el('span', 'grow'), seg, split);
    const grid = el('div', 'fa-pn-grid');
    grid.dataset.n = String(list.length);
    // Seven or more in the grid (`ui.maxPanes` raised): three columns up to nine, four up to
    // twelve, then ⌈√n⌉; two in a window under 1120 px (app.css).
    if (p.layout === 'grid' && list.length > 6) {
      const n = list.length;
      const cols = n <= 9 ? 3 : n <= 12 ? 4 : Math.ceil(Math.sqrt(n));
      grid.classList.add('fa-many');
      grid.style.setProperty('--cols', String(cols));
      grid.style.setProperty('--rows', String(Math.ceil(n / cols)));
      grid.style.setProperty('--rows2', String(Math.ceil(n / 2)));
    }
    if (p.layout === 'focus') {
      const one = chatColumn(s, list[at], null);
      const slot = one.querySelector('.slot');
      if (slot) { slot.dataset.pane = String(at); }
      grid.append(one);
    } else if (p.layout === 'stack') {
      grid.append(paneCell(list[at], at, true, list.length));
      const aside = el('aside', 'fa-pn-strips');
      aside.setAttribute('aria-label', 'Öteki ajanlar');
      const ul = el('ul');
      list.forEach((x, i) => {
        if (i === at) { return; }
        const li = el('li');
        const go = el('button', 'fa-strip');
        go.type = 'button';
        go.dataset.chat = x.id;
        go.append(avatar(x.name, x.color, null, 'sm'), el('b', 'ell', x.name), headState(x));
        go.addEventListener('click', () => post({ op: 'paneFocus', chat: x.id }));
        li.append(go);
        ul.append(li);
      });
      aside.append(el('div', 'label', 'Öteki ajanlar · canlı'), ul);
      grid.append(aside);
    } else {
      list.forEach((x, i) => grid.append(paneCell(x, i, i === at, list.length)));
    }
    col.append(bar, grid);
    return col;
  }

  /** A chat in a pane: design/'s pane head (its mark, name, "tool · account · model", state,
   * "Durdur" while it works, "Odakta aç", "Bölmeyi kapat"; two: "Yan sohbeti kapat") over the
   * place its chat island is laid in. The one at work has its edge marked; a click on another's
   * head takes it to work. */
  function paneCell(c, i, focused, n) {
    const col = el('section', `panel chat fa-pane${focused ? ' fa-focus' : ''}`);
    col.dataset.chat = c.id;
    col.setAttribute('aria-label', `Sohbet: ${c.name}`);
    const head = el('div', 'pane-head');
    const name = el('h2', 'nm ell', c.name);
    if (c.title) { name.title = c.title; }
    const meta = el('span', 'fa-meta ell', [c.toolName, c.account, c.model].filter(Boolean).join(' · '));
    const acts = el('span', 'acts');
    const act = (iconName, tip, op, msg) => {
      const x = el('button', `iconbtn sm fa-${op}`);
      x.type = 'button';
      x.title = tip;
      x.setAttribute('aria-label', tip);
      x.append(icon(iconName, 14));
      x.addEventListener('click', (e) => { e.stopPropagation(); post(msg || { op, chat: c.id }); });
      return x;
    };
    if (c.state === 'running' || c.state === 'starting') { acts.append(act('stop', 'Durdur', 'paneStop', { op: 'act', chat: c.id, act: 'stop' })); }
    acts.append(act('expand', 'Odakta aç', 'paneExpand'), act('x', n === 2 ? 'Yan sohbeti kapat' : 'Bölmeyi kapat', 'paneClose'));
    head.append(avatar(c.name, c.color, null, 'sm'), name, meta, headState(c), el('span', 'grow'), acts);
    if (!focused) { head.addEventListener('click', () => post({ op: 'paneFocus', chat: c.id })); }
    const slot = el('div', 'slot');
    slot.dataset.pane = String(i);
    col.append(head, slot);
    return col;
  }

  /** What the rail draws from: it is drawn again when this changes. */
  function railKey(s) {
    let key = JSON.stringify([(s.chats || []).map((x) => [x.id, x.name, x.title, x.state, x.ask, x.asking, x.live, x.subagents, x.color, x.tool, ago(x.last || x.since), x.under, x.orphan, x.kids, x.kidsWaiting, x.kidsRunning, x.starter, x.outcome, x.outcomeText]), data.chat, inboxQuery, s.logoBase, [...unfolded]]);
    // The owner's marks (chatflags.js) and the row's menu redraw the list as well.
    key += JSON.stringify([(s.chats || []).map((x) => [x.starred, x.important]), rowMenu, data.words, data.reviewFiles, data.pendingCount]);
    // The rail's groups and foot: each chat's project, each account's use.
    key += JSON.stringify([(s.chats || []).map((x) => [x.project, x.projectPath]), (s.accounts || []).map((a) => [a.id, a.label, a.plan, a.signedIn, a.read, a.h5, a.week])]);
    // The narrow rail's names and titles (under 960 px).
    key += narrow() ? '|narrow' : '';
    return key;
  }

  /** The accounts beside the rail (the app's shell/accounts.js draws them), opened from the rail's use. */
  function accountsPage(s) {
    const A = window.FaustianAccounts;
    const keys = [railKey(s), JSON.stringify([s.accounts, data.accountsView, A ? A.key() : null])];
    return columns('accounts', 'ajan fa-acpage', [() => inbox(s), () => (A ? A.screen(s.accounts, data.accountsView, post) : el('section', 'panel'))], keys);
  }

  /** The settings beside the rail (the app's shell/settings.js draws them), opened with ⌘, and
   * the window's "Ayarlar…". */
  function settingsPage(s) {
    const S = window.FaustianSettings;
    const keys = [railKey(s), JSON.stringify([data.settings, S ? S.key() : null])];
    return columns('settings', 'ajan fa-sxpage', [() => inbox(s), () => (S ? S.screen(data.settings, post) : el('section', 'panel'))], keys);
  }

  /** Bekleyenler beside the rail (the app's shell/pending.js draws it), opened with ⌘I; the
   * keyboard goes to its list when it opens. */
  let pendingShown = false;
  function pendingPage(s) {
    const B = window.FaustianPending;
    const keys = [railKey(s), JSON.stringify([data.pending, B ? B.key() : null])];
    const page = columns('pending', 'ajan fa-wqpage', [() => inbox(s), () => (B ? B.screen(data.pending || [], post) : el('section', 'panel'))], keys);
    if (!pendingShown && B) { setTimeout(B.focus, 0); }
    return page;
  }

  /** The projects and their work items beside the rail (the app's shell/projects.js draws them). */
  function projectsPage(s) {
    const P = window.FaustianProjects;
    const keys = [railKey(s), JSON.stringify([data.projects, P ? P.key() : null])];
    return columns('projects', 'ajan fa-pjpage', [() => inbox(s), () => (P ? P.screen(data.projects, post) : el('section', 'panel'))], keys);
  }

  // ---------------------------------------------------------------- review (9-inceleme.html)
  let reviewTab = 'changes';
  /** chat id -> [{ file, line, text }]: the comments written on the diff, sent to the agent together. */
  const comments = new Map();
  // A chat's comments as one note, each under its file's name: the last part of its path, by either
  // separator (Windows says `C:\…\src\topla.py`; split at `/` alone, the whole path went to the agent).
  // "Yeniden aç", "Ajana gönder" and the R key all send this.
  const noteOf = (list) => list.map((x) => `${x.file.split(/[\\/]/).pop()}${x.line ? `:${x.line}` : ''} — ${x.text}`).join('\n');
  let commentAt = null;

  function reviewList(queue, r) {
    const col = el('aside', 'panel rv-list');
    const hd = el('div', 'row hd');
    hd.append(el('span', 'h-label grow', 'İnceleme kuyruğu'), el('span', 'faint', queue.length));
    col.append(hd);
    const list = el('div', 'items');
    for (const q of queue) {
      const it = el('div', `qi${r && q.id === r.id ? ' on' : ''}`);
      const g = el('div', 'grow');
      const sub = el('div', 's');
      if (q.criteria) { sub.append(el('span', `cr ${q.criteria.done === q.criteria.total ? 'ok' : 'part'}`, `${q.criteria.done}/${q.criteria.total} ölçüt`)); }
      sub.append(document.createTextNode([`${q.files} dosya`, q.project || 'proje dışı', ago(q.last)].filter(Boolean).join(' · ')));
      g.append(el('div', `n ell${q.title ? '' : ' faint'}`, q.title || 'Henüz mesaj yok'), sub);
      it.append(avatar(q.name, q.color, q.logo || q.tool), g);
      it.addEventListener('click', () => post({ op: 'route', route: 'review', chat: q.id }));
      list.append(it);
    }
    if (!queue.length) { list.append(el('div', 'empty', 'İncelenecek değişiklik yok.')); }
    col.append(list);
    const keys = el('div', 'keys');
    keys.append(kbd('J'), kbd('K'), document.createTextNode(' gez'));
    if (r && r.item && r.item.canDecide) { keys.append(document.createTextNode(' · '), kbd('A'), document.createTextNode(' kabul · '), kbd('R'), document.createTextNode(' yeniden aç')); }
    else { keys.append(document.createTextNode(' · '), kbd('C'), document.createTextNode(' sohbet')); }
    col.append(keys);
    return col;
  }

  function codeLines(chatId, f, e) {
    const code = el('div', 'code');
    const mine = (comments.get(chatId) || []).filter((x) => x.file === f.path);
    e.lines.forEach((l, i) => {
      const row = el('div', l.m === '+' ? 'add' : l.m === '-' ? 'del' : '');
      row.append(el('span', 'ln', l.n == null ? '' : l.n), document.createTextNode(l.t || ' '));
      const at = `${f.path}|${e.item}|${e.index}|${i}`;
      row.title = 'Tıkla, yorum bırak';
      row.addEventListener('click', () => { commentAt = commentAt === at ? null : at; redraw(); });
      code.append(row);
      for (const cm of mine.filter((x) => x.at === at)) {
        const th = el('div', 'thread');
        const who = el('div', 'who');
        who.append(avatar('Sen', 'var(--ember)', null, 'xs'), b('Sen'), document.createTextNode(` · ${agoLong(cm.time)}`));
        const del = el('button', 'x'); del.type = 'button'; del.title = 'Yorumu sil'; del.append(icon('x', 10));
        del.addEventListener('click', (ev) => { ev.stopPropagation(); comments.set(chatId, (comments.get(chatId) || []).filter((x) => x !== cm)); redraw(); });
        who.append(el('span', 'grow'), del);
        th.append(who, document.createTextNode(cm.text));
        code.append(th);
      }
      if (commentAt === at) {
        const th = el('div', 'thread edit');
        const ta = el('textarea');
        ta.rows = 2;
        ta.placeholder = 'Bu satır için ajana not… (⌘⏎ ekle)';
        const add = () => { const text = ta.value.trim(); if (!text) { return; } comments.set(chatId, [...(comments.get(chatId) || []), { at, file: f.path, line: l.n, code: l.t, text, time: Date.now() }]); commentAt = null; redraw(); };
        ta.addEventListener('keydown', (ev) => { if (ev.key === 'Enter' && (ev.metaKey || ev.ctrlKey)) { ev.preventDefault(); add(); } if (ev.key === 'Escape') { ev.preventDefault(); commentAt = null; redraw(); } });
        const row2 = el('div', 'row');
        row2.append(el('span', 'grow'), btn('Vazgeç', 'sm ghost', () => { commentAt = null; redraw(); }), btn('Yorum ekle', 'sm', add));
        th.append(ta, row2);
        code.append(th);
        setTimeout(() => ta.focus(), 0);
      }
    });
    return code;
  }

  function reviewCenter(r) {
    const col = el('section', 'panel rv-cen');
    if (!r) { const none = el('div', 'none'); none.append(el('h1', null, 'İncelenecek bir şey yok'), el('div', null, 'Bir ajan dosya değiştirdiğinde değişiklikleri burada incelersin.')); col.append(none); return col; }
    const ph = el('div', 'aj-ph');
    const crumb = el('div', 'crumb', r.item ? [r.item.project, r.project].filter(Boolean).join(' › ') + ' ›' : `${r.project || 'Ev klasörü'} ›`);
    const r1 = el('div', 'row');
    const status = r.item ? (r.item.status === 'toReview' || r.item.status === 'done' ? ['wait', 'İNCELEMEDE'] : r.item.status === 'accepted' ? ['run', 'KABUL EDİLDİ'] : r.item.status === 'reopened' ? ['wait', 'YENİDEN AÇILDI'] : r.item.status === 'running' ? ['wait', 'ÇALIŞIYOR'] : r.item.status === 'dropped' ? ['idle', 'BIRAKILDI'] : ['idle', 'YAPILACAK']) : r.state === 'permission' ? ['wait', 'SENİ BEKLİYOR'] : r.state === 'running' ? ['wait', 'ÇALIŞIYOR'] : ['run', 'BİTTİ'];
    r1.append(el('h1', `grow ell${r.item || r.title ? '' : ' faint'}`, r.item ? `${r.item.number ? `${r.item.number} ` : ''}${r.item.title}` : r.title || 'Henüz mesaj yok'), el('span', `tag ${status[0]}`, status[1]));
    const meta = el('div', 'meta');
    meta.append(avatar(r.name, r.color, null, 'xs'), el('span', 'who', r.name), chip(logo(r.logo || r.tool), b(r.account), ...(r.model ? [document.createTextNode(`· ${r.model}`)] : [])));
    if (r.project) { meta.append(chip(icon('branch', 13), b(r.branch || r.project), ...(r.branch ? [document.createTextNode(`· ${r.project}`)] : []))); }
    meta.append(chip(el('span', 'plus', `+${r.add}`), el('span', 'minus', `−${r.del}`), document.createTextNode(`· ${r.count} dosya`)));
    if (r.ms) { meta.append(chip(document.createTextNode([dur(r.ms), r.cost ? money(r.cost.amount) : ''].filter(Boolean).join(' · ')))); }
    ph.append(crumb, r1, meta);
    col.append(ph);
    const crit = r.item && r.item.criteria.length ? r.item.criteria : null;
    if (!crit && reviewTab === 'crit') { reviewTab = 'changes'; }
    const tabs = el('div', 'aj-tabs');
    const tab = (key, label, n) => { const a = el('a', reviewTab === key ? 'on' : '', label); if (n != null) { a.append(el('small', null, n)); } a.addEventListener('click', () => { if (key === 'chat') { post({ op: 'show', chat: r.id }); return; } reviewTab = key; redraw(); }); tabs.append(a); };
    if (crit) { tab('crit', 'Ölçütler', `${crit.filter((x) => x.done).length}/${crit.length}`); }
    tab('changes', 'Değişiklikler', r.count);
    tab('preview', 'Önizleme', r.previews);
    tab('tests', 'Testler', r.tests.length);
    tab('chat', 'Sohbet');
    col.append(tabs);
    const body = el('div', 'rv-body');
    if (reviewTab === 'crit' && crit) {
      const list = el('div', 'aj-crit');
      for (const x of crit) {
        const ci = el('div', `ci${x.done ? '' : ' warn'}`);
        ci.append(el('span', `ck ${x.done ? 'ok' : 'no'}`, x.done ? '✓' : '!'), el('div', null, x.text));
        list.append(ci);
      }
      body.append(list);
    }
    if (reviewTab === 'changes' || reviewTab === 'crit') {
      for (const f of r.files) {
        f.edits.forEach((e) => {
          const box2 = el('div', 'diff');
          const dh = el('div', 'aj-dh');
          const n = (comments.get(r.id) || []).filter((x) => x.file === f.path).length;
          dh.append(el('span', 'f grow ell', `${f.dir}${f.name}`), el('span', 'plus', `+${f.add}`), el('span', 'minus', `−${f.del}`));
          if (n) { dh.append(el('span', 'faint', `· ${n} yorum`)); }
          const open = btn('Kodda aç', 'sm ghost', () => post({ op: 'openFile', chat: r.id, path: f.path }));
          dh.append(open);
          box2.append(dh);
          if (e.long) { box2.append(el('div', 'gap', 'Bu değişiklik burada gösterilemeyecek kadar uzun. Kodda aç.')); } else { box2.append(codeLines(r.id, f, e)); }
          if (e.more) { box2.append(el('div', 'gap', '⋯')); }
          body.append(box2);
        });
      }
      if (r.more) { body.append(el('div', 'faint more', `ve ${r.more} dosya daha`)); }
    }
    if (reviewTab === 'preview') {
      const d = data.detail && data.detail.id === r.id ? data.detail : null;
      const f = d && (d.files.find((x) => x.path === shownPreview) || d.files[0]);
      if (f) {
        const thumbs = el('div', 'thumbs');
        for (const x of d.files) { thumbs.append(thumb(x, x.path === f.path, () => { shownPreview = x.path; redraw(); })); }
        const doc = el('div', 'doc');
        doc.append(previewBody(r.id, f));
        body.append(thumbs, doc);
      } else { body.append(el('div', 'empty', 'Ajan önizlenecek bir belge göstermedi.')); }
    }
    if (reviewTab === 'tests') {
      const list = el('div', 'aj-crit');
      for (const t of r.tests) {
        const ci = el('div', `ci${t.status === 'failed' ? ' warn' : ''}`);
        const cmd = el('div', 'mono', t.cmd);
        ci.append(el('span', `ck ${t.status === 'completed' ? 'ok' : 'no'}`, t.status === 'completed' ? '✓' : t.status === 'failed' ? '✕' : '…'), cmd);
        list.append(ci);
      }
      if (!r.tests.length) { list.append(el('div', 'empty', 'Bu sohbette test komutu çalışmadı.')); }
      body.append(list);
    }
    col.append(body);
    // The decision: a work item is accepted or reopened; any chat gets the comments as one message.
    const mine = comments.get(r.id) || [];
    const note = () => noteOf(mine);
    const decide = el('div', 'decide');
    const nx = el('div', 'nx grow');
    // Why the last decision was not written (the hub's words), above the buttons.
    if (r.note) { const why = el('div', 'fa-rv-note', `Yazılamadı: ${r.note}`); why.setAttribute('role', 'alert'); decide.append(why); }
    if (r.item && (r.item.canDecide || r.deciding)) {
      nx.append(document.createTextNode('Kabul edilince '), b(r.item.title), document.createTextNode(' kabul edilir; ona bağlı işler başlayabilir.'), el('br'), el('span', 'faint', mine.length ? `Yeniden açılırsa yorumlar ${r.name}'e gider.` : 'Yeniden açmak için bir satıra yorum bırak.'));
      // A reopening says what must change: not without a comment. The comments go with it.
      const reopen = btn(mine.length ? `Yeniden aç · ${mine.length} yorumla` : 'Yeniden aç', '', () => { post({ op: 'reviewDecide', chat: r.id, decision: 'reopen', text: note() }); comments.delete(r.id); });
      const accept = btn(r.deciding ? 'Yazılıyor…' : 'Kabul et', 'primary', () => post({ op: 'reviewDecide', chat: r.id, decision: 'accept' }));
      reopen.disabled = !mine.length || !!r.deciding;
      accept.disabled = !!r.deciding;
      decide.append(nx, reopen, accept);
    } else {
      nx.append(document.createTextNode('Bir satıra tıkla, yorum bırak. Yorumlar '), b(r.name), document.createTextNode('\'e tek mesaj olarak gider.'), el('br'), el('span', 'faint', r.item ? 'Öğe incelemeye gelince kabul edebilirsin.' : 'Bu sohbet bir işe bağlı değil: kabul yerine ajana yazarsın.'));
      const send = btn(mine.length ? `Ajana gönder · ${mine.length} yorum` : 'Ajana gönder', 'primary', () => { post({ op: 'reviewSend', chat: r.id, text: `İnceleme notlarım:\n${note()}` }); comments.delete(r.id); });
      send.disabled = !mine.length;
      decide.append(nx, btn('Sohbete dön', '', () => post({ op: 'show', chat: r.id })), send);
    }
    col.append(decide);
    return col;
  }

  function reviewRight(r) {
    const col = el('aside', 'panel rv-rp');
    if (!r) { return col; }
    const blk = (title, ...kids) => { const x = el('div', 'aj-blk'); const h = el('h3', null, title); x.append(h, ...kids); return x; };
    const d = data.detail && data.detail.id === r.id ? data.detail : null;
    const f = d && d.files[0];
    if (f) {
      const doc = el('div', 'doc small');
      doc.append(previewBody(r.id, f));
      const h = blk('Önizleme', doc);
      h.firstChild.append(el('span', 'faint', `· ${f.name}`), el('span', 'grow'));
      const go = el('a', 'faint', 'Büyüt'); go.addEventListener('click', () => { reviewTab = 'preview'; shownPreview = f.path; redraw(); }); h.firstChild.append(go);
      col.append(h);
    }
    const tst = el('div', 'tst');
    for (const t of r.tests) { tst.append(el('span', 'mono ell', t.cmd), el('span', t.status === 'completed' ? 'okc' : t.status === 'failed' ? 'errc' : 'wc', t.status === 'completed' ? 'geçti' : t.status === 'failed' ? 'kaldı' : 'sürüyor')); }
    if (!r.tests.length) { tst.append(el('span', 'faint', 'Test komutu çalışmadı.')); }
    col.append(blk('Testler', tst));
    const ch = el('div', 'tst');
    for (const x of r.files.slice(0, 8)) {
      const name = el('span', 'mono ell link', x.name); name.title = x.dir + x.name;
      name.addEventListener('click', () => post({ op: 'openFile', chat: r.id, path: x.path }));
      const n = el('span'); n.append(el('span', 'plus', `+${x.add}`), document.createTextNode(' '), ...(x.del ? [el('span', 'minus', `−${x.del}`)] : []));
      ch.append(name, n);
    }
    const rest = r.files.length - Math.min(8, r.files.length) + r.more;
    if (rest) { ch.append(el('span', 'faint', `ve ${rest} dosya daha`), el('span')); }
    const last = blk('Değişen dosyalar', ch);
    last.classList.add('end');
    col.append(last);
    return col;
  }

  function reviewPage(s) {
    const r = data.review;
    const queue = data.queue || [];
    const keys = [railKey(s), JSON.stringify([queue, r && r.id, r && r.item, data.chat]), JSON.stringify([r, reviewTab, [...(comments.get(r && r.id) || [])].length, commentAt, reviewTab === 'preview' ? [shownPreview, [...previews.values()].map((x) => x.at)] : 0])];
    return columns('review', 'ajan rv fa-rvpage', [() => inbox(s), () => reviewList(queue, r), () => reviewCenter(r)], keys);
  }

  document.addEventListener('keydown', (e) => {
    if (!state || state.area !== 'ajanlar' || document.body.classList.contains('na-open')) { return; }
    // Esc leaves the review and the history, back to the chat (not from a box being written in, nor under a panel).
    if (e.key === 'Escape' && (data.route === 'review' || data.route === 'history' || data.route === 'projects' || data.route === 'accounts' || data.route === 'settings' || data.route === 'pending') && !e.defaultPrevented && !/^(INPUT|TEXTAREA|SELECT)$/.test((e.target || {}).tagName || '') && !document.querySelector('body > .layer:not([hidden])')) {
      e.preventDefault();
      post({ op: 'route', route: 'chat' });
      return;
    }
    if (e.key.toLowerCase() === 'j' && e.altKey && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      const input = document.querySelector('#root .ajan .search input, #root .hs .srch input');
      if (input) { input.focus(); }
      return;
    }
    if (data.route !== 'review' || e.metaKey || e.ctrlKey || e.altKey || /^(INPUT|TEXTAREA)$/.test((document.activeElement || {}).tagName || '')) { return; }
    const queue = data.queue || [];
    const r = data.review;
    const i = r ? queue.findIndex((q) => q.id === r.id) : -1;
    const k = e.key.toLowerCase();
    if ((k === 'j' || k === 'k') && queue.length) { const next = queue[Math.max(0, Math.min(queue.length - 1, i + (k === 'j' ? 1 : -1)))]; if (next) { post({ op: 'route', route: 'review', chat: next.id }); } }
    if (k === 'c' && r) { post({ op: 'show', chat: r.id }); }
    if (k === 'a' && r && r.item && r.item.canDecide) { post({ op: 'reviewDecide', chat: r.id, decision: 'accept' }); }
    if (k === 'r' && r && r.item && r.item.canDecide && (comments.get(r.id) || []).length) { const mine = comments.get(r.id); post({ op: 'reviewDecide', chat: r.id, decision: 'reopen', text: noteOf(mine) }); comments.delete(r.id); }
  });

  // ---------------------------------------------------------------- history (12-gecmis.html)
  let histQuery = '';
  let histAccount = '';
  let histProject = '';
  let tip = null;

  function dayLabel(ms) {
    const d = new Date(ms);
    const today = new Date(); today.setHours(0, 0, 0, 0);
    const diff = Math.round((today - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 86400000);
    return diff <= 0 ? 'Bugün' : diff === 1 ? 'Dün' : diff < 7 ? DAYS[d.getDay()] : `${d.getDate()} ${MONTHS[d.getMonth()]}`;
  }

  /** The first moment of the history's period (`days`: 1 is today, 7 and 30 count today in). */
  function periodStart(days) {
    const d = new Date(); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - (days - 1));
    return d.getTime();
  }

  /** An account's name, short: the tool alone when it has one account here, else tool and label. */
  function shortName(h, name) {
    const tool = String(name).split(' · ')[0];
    const same = new Set([...h.accounts, ...h.legend].filter((x) => String(x.name).split(' · ')[0] === tool).map((x) => x.name));
    return same.size > 1 ? name : tool;
  }

  function historyList(h) {
    const col = el('aside', 'panel hs-list');
    const srch = el('label', 'srch');
    const input = el('input');
    input.placeholder = 'Eski sohbetlerde ara…';
    input.value = histQuery;
    input.addEventListener('input', () => { histQuery = input.value; post({ op: 'historySearch', text: histQuery }); redraw(); const again = document.querySelector('#root .hs .srch input'); if (again) { again.focus(); again.setSelectionRange(input.selectionStart, input.selectionEnd); } });
    srch.append(icon('search', 13), input, kbd(MAC ? '⌘⌥J' : 'Ctrl+Alt+J'));
    // The period picked above the figures: the list holds the chats last at work in it (one with no time, too).
    const from = periodStart(h.days);
    const inPeriod = h.chats.filter((c) => !c.at || c.at >= from);
    const flt = el('div', 'flt');
    const fchip = (label, on, color, onClick) => { const s = el('span', on ? 'on' : ''); if (color) { const i = el('i'); i.style.background = color; s.append(i); } s.append(document.createTextNode(label)); s.addEventListener('click', onClick); return s; };
    flt.append(fchip(`Hepsi · ${inPeriod.length}`, !histAccount, '', () => { histAccount = ''; redraw(); }));
    for (const a of h.accounts.sort((x, y) => y.n - x.n).slice(0, 4)) { flt.append(fchip(shortName(h, a.name), histAccount === a.id, a.color, () => { histAccount = histAccount === a.id ? '' : a.id; redraw(); })); }
    const projects = [...new Set(inPeriod.map((c) => c.project).filter(Boolean))].slice(0, 30);
    if (projects.length) {
      const sel = el('select', 'proj');
      const all = el('option', null, 'Tüm projeler'); all.value = '';
      sel.append(all, ...projects.map((p) => { const o = el('option', null, p); o.value = p; return o; }));
      sel.value = histProject;
      sel.addEventListener('change', () => { histProject = sel.value; redraw(); });
      flt.append(sel);
    }
    const list = el('div', 'items');
    const q = histQuery.trim().toLocaleLowerCase('tr');
    // The hub's search for the box's text (`found`: the chats whose name or messages hold it), once it answered; till then the words shown.
    const hit = h.found && h.found.text === histQuery.trim() ? new Map(h.found.rows.map((r) => [r.id, r])) : null;
    const shown = inPeriod.filter((c) => (!histAccount || c.account === histAccount) && (!histProject || c.project === histProject) && (!q || (hit ? hit.has(c.id) : `${c.title} ${c.name} ${c.project} ${c.accountName}`.toLocaleLowerCase('tr').includes(q))));
    let day = '';
    for (const c of shown.slice(0, 150)) {
      const label = dayLabel(c.at);
      if (label !== day) { day = label; list.append(el('div', 'day', label)); }
      const hc = el('div', `hc${h.pick && h.pick.id === c.id ? ' on' : ''}`);
      const bar = el('i', 'c'); if (c.color) { bar.style.background = c.color; }
      const g = el('div', 'grow');
      g.append(el('div', 'n', c.title), el('div', 's', [c.name || c.accountName.split(' · ').pop(), c.project, c.ms ? dur(c.ms) : '', c.open ? 'açık' : ''].filter(Boolean).join(' · ')));
      const m = hit && hit.get(c.id);
      if (m && m.where !== 'name' && m.snippet) { g.append(el('div', 'fa-found', `${m.where === 'user' ? 'Sen' : 'Ajan'}: ${m.snippet}`)); }
      hc.append(bar, g, el('span', 't', hhmm(c.at)));
      hc.addEventListener('click', () => post({ op: 'historyPick', id: c.id }));
      hc.addEventListener('dblclick', () => post({ op: 'resume', id: c.id }));
      list.append(hc);
    }
    if (!shown.length) {
      if (!h.chats.length) { list.append(histEmpty('Henüz eski sohbet yok', 'Kapattığın sohbetler burada kalır; birini seçip kaldığı yerden devam edersin.')); }
      else { list.append(el('div', 'empty', q || histAccount || histProject ? 'Uyan sohbet yok.' : 'Bu dönemde sohbet yok.')); }
    }
    // No closed chat yet: no filters to pick from.
    col.append(srch, ...(h.chats.length ? [flt] : []), list);
    return col;
  }

  /** An empty part of the history, as the design's empty states are: what is not there yet, and when it comes. */
  const histEmpty = (title, text) => { const e = el('div', 'fa-hs-empty'); e.append(el('h3', null, title), el('p', null, text)); return e; };

  function historyCenter(h) {
    const col = el('section', 'panel hs-cen');
    const ph = el('div', 'aj-ph');
    const row = el('div', 'row');
    const back = el('button', 'iconbtn');
    back.type = 'button'; back.title = 'Sohbetlere dön'; back.append(icon('back', 16));
    back.addEventListener('click', () => post({ op: 'route', route: 'chat' }));
    const seg = el('span', 'seg');
    for (const [d, label] of [[1, 'Bugün'], [7, '7 gün'], [30, '30 gün']]) { const a = el('a', h.days === d ? 'on' : '', label); a.addEventListener('click', () => post({ op: 'historyDays', days: d })); seg.append(a); }
    // The history is this computer's: said as "Bu bilgisayar", its name in the title.
    const here = chip(icon('mon', 12), document.createTextNode('Bu bilgisayar'));
    if (h.here) { here.title = h.here; }
    row.append(back, el('h1', 'grow', 'Geçmiş ve istatistik'), seg, here);
    ph.append(row);
    col.append(ph);
    // A period with no turn in the hub's token log (`figures: false`): no zeros drawn.
    if (h.figures === false) { col.append(histEmpty(h.days === 1 ? 'Bugün kayıtlı tur yok' : `Son ${h.days} günde kayıtlı tur yok`, 'Bir ajan turunu bitirince harcadığı token burada günlere ve hesaplara göre görünür; dönem, soldaki listeyi de süzer.')); return col; }
    const val = (n) => (h.money ? money(n) : tokensText(Math.round(n)));
    const tiles = el('div', 'tiles');
    const tile = (v, l, ...d) => { const t = el('div', 'aj-tl'); const dd = el('div', 'd'); dd.append(...d); t.append(el('div', 'v', v), el('div', 'l', l), dd); return t; };
    // What the log does not keep (null: the agents' time, the period before) is left out.
    tiles.append(
      tile(val(h.total), h.money ? 'harcama' : 'token', ...(h.top ? [b(`%${h.top.share}`), document.createTextNode(`'i ${h.top.name}`)] : []), ...(h.before != null ? [document.createTextNode(`${h.top ? ' · ' : ''}önceki dönem ${val(h.before)}`)] : [])),
      ...(h.ms != null ? [tile(dur(h.ms).replace(/ \d+ dk$/, ''), 'ajan çalışma süresi', document.createTextNode('aynı anda en çok '), b(h.most), document.createTextNode(' ajan'))] : []),
      h.accepted != null ? tile(String(h.accepted), 'kabul edilen öğe', ...(h.reopened ? [b(h.reopened), document.createTextNode('\'ü yeniden açılıp sonra kabul')] : [document.createTextNode(`${h.chatsInPeriod} sohbette ${h.turns} tur`)])) : tile(String(h.turns), 'biten tur', document.createTextNode(`${h.chatsInPeriod} sohbette`)),
      ...(h.ms != null ? [tile(h.turns ? dur(h.ms / h.turns) : '—', 'bir turun süresi, ort.', document.createTextNode(`${h.turns} tur · ${tokensText(h.tokens)} token`))] : h.money ? [tile(tokensText(h.tokens), 'token', document.createTextNode(`${h.turns} turda`))] : []),
    );
    col.append(tiles);
    // Daily spending by account: stacked bars, a legend, direct labels and a tip on hover.
    const chart = el('div', 'chart');
    const hd = el('div', 'hd');
    const lgd = el('span', 'lgd');
    for (const a of h.legend) { const s = el('span'); const i = el('i'); if (a.color) { i.style.background = a.color; } s.append(i, document.createTextNode(shortName(h, a.name))); lgd.append(s); }
    const now = new Date();
    hd.append(b(h.days === 1 ? (h.money ? 'Bugünkü harcama, hesaba göre' : 'Bugünkü token, hesaba göre') : (h.money ? 'Günlük harcama, hesaba göre' : 'Günlük token, hesaba göre')), el('span', 'faint', `· ${h.money ? '$' : 'token'} · bugün ${hhmm(now)}'e kadar`), lgd);
    chart.append(hd);
    const totals = h.bars.map((x) => Object.values(x.byAccount).reduce((n, v) => n + v, 0));
    const max = Math.max(...totals, 0);
    // Turns logged that said no tokens (or cost): nothing to draw, and said so.
    if (!max) { chart.append(el('div', 'empty', h.turns ? (h.money ? 'Turlar harcama bildirmedi.' : 'Turlar token bildirmedi.') : 'Bu dönemde kayıtlı tur yok.')); }
    else {
      const step = (() => { const raw = max / 2; const p = 10 ** Math.floor(Math.log10(raw)); return Math.ceil(raw / p) * p; })();
      const top = step * 2;
      const plot = el('div', 'plot');
      const yax = el('div', 'yax');
      // Under ten dollars the axis says its cents, not "$0" thrice.
      for (const [v, pos] of [[top, 0], [step, 50], [0, 100]]) { const s = el('span', null, h.money ? (top < 10 ? money(v) : `$${Math.round(v)}`) : tokensText(v)); s.style.top = `${pos}%`; yax.append(s); }
      const grid = el('div', 'aj-gr');
      for (const pos of [0, 50]) { const gl = el('i', 'aj-gl'); gl.style.top = `${pos}%`; grid.append(gl); }
      const bars = el('div', 'bcs');
      const order = h.legend.map((a) => a.id);
      const color = (id) => (h.legend.find((a) => a.id === id) || {}).color || '';
      h.bars.forEach((x, i) => {
        const bc = el('div', `bc${i === h.bars.length - 1 ? ' tod' : ''}`);
        const ids = Object.keys(x.byAccount).sort((p, q) => order.indexOf(p) - order.indexOf(q));
        for (const id of ids) { const seg2 = el('i'); seg2.style.height = `${(x.byAccount[id] / top) * 100}%`; if (color(id)) { seg2.style.background = color(id); } bc.append(seg2); }
        bc.addEventListener('mouseenter', () => { tip = i; drawTip(chart, h, top); });
        bc.addEventListener('mouseleave', () => { tip = null; drawTip(chart, h, top); });
        bars.append(bc);
      });
      grid.append(bars);
      const dl = el('div', 'dl');
      const lastBar = h.bars[h.bars.length - 1];
      let acc = 0;
      for (const id of Object.keys(lastBar.byAccount).sort((p, q) => order.indexOf(p) - order.indexOf(q))) {
        const v = lastBar.byAccount[id];
        const s = el('span');
        s.append(el('em', 'nm', shortName(h, (h.legend.find((a) => a.id === id) || { name: id }).name)), el('b', null, val(v)));
        s.style.top = `${100 - ((acc + v / 2) / top) * 100}%`;
        acc += v;
        if ((v / top) > 0.06) { dl.append(s); }
      }
      const xax = el('div', 'xax');
      h.bars.forEach((x, i) => {
        const d = new Date(x.at);
        // An hour's bar says its hour; a day's (the token log's) its day.
        const label = h.days === 1 && h.bucket < 86400000 ? hhmm(x.at) : i === h.bars.length - 1 ? 'Bugün' : h.days === 30 ? (i % 5 === 0 ? `${d.getDate()}` : '') : SHORT_DAYS[d.getDay()];
        xax.append(el('span', i === h.bars.length - 1 && h.days !== 1 ? 'tod' : '', label));
      });
      plot.append(yax, grid, dl, xax);
      plot.classList.toggle('dense', h.bars.length > 10);
      chart.append(plot);
    }
    col.append(chart);
    // By project and the chats that used most: not in the token log (null), not drawn.
    if (!Array.isArray(h.projects) || !Array.isArray(h.topChats)) { return col; }
    const two = el('div', 'two');
    const pbox = el('div', 'aj-box');
    pbox.append(el('h3', null, 'Projeye göre'));
    const pt = (cls, ...cells) => { const r = el('div', `pt${cls ? ` ${cls}` : ''}`); r.append(...cells.map((c) => (c instanceof Node ? c : el('span', null, c)))); return r; };
    pbox.append(pt('h', 'Proje', 'Ajan sa', 'Kabul', h.money ? '$' : 'Token'));
    for (const p of h.projects) { pbox.append(pt('', el('span', p.name === 'Klasörsüz' ? 'faint ell' : 'ell', p.name), String(Math.round(p.ms / 360000) / 10).replace('.', ','), p.accepted == null ? '—' : String(p.accepted), h.money ? String(Math.round(p.value)) : tokensText(p.value))); }
    if (!h.projects.length) { pbox.append(el('div', 'faint', 'Bu dönemde tur yok.')); }
    const tbox = el('div', 'aj-box');
    tbox.append(el('h3', null, 'En çok kullanan sohbetler'));
    const maxv = Math.max(1, ...h.topChats.map((x) => x.value));
    for (const x of h.topChats) {
      const r = el('div', 'wy');
      const bar = el('span', 'bar'); const i = el('i'); i.style.width = `${Math.round((x.value / maxv) * 100)}%`; bar.append(i);
      const name = el('span', 'ell', x.title || x.name || 'Adsız sohbet');
      name.addEventListener('click', () => post({ op: 'historyPick', id: x.id }));
      r.append(name, bar, el('span', null, val(x.value)));
      tbox.append(r);
    }
    if (!h.topChats.length) { tbox.append(el('div', 'faint', 'Bu dönemde tur yok.')); }
    two.append(pbox, tbox);
    col.append(two);
    return col;
  }

  function drawTip(chart, h, top) {
    const old = chart.querySelector('.tip');
    if (old) { old.remove(); }
    chart.querySelectorAll('.bc').forEach((x, i) => x.classList.toggle('hov', i === tip));
    if (tip == null) { return; }
    const x = h.bars[tip];
    const ids = Object.keys(x.byAccount);
    if (!ids.length) { return; }
    const t = el('div', 'tip');
    const d = new Date(x.at);
    const total = ids.reduce((n, id) => n + x.byAccount[id], 0);
    const hh = el('div', 'h');
    hh.append(el('span', null, h.days === 1 && h.bucket < 86400000 ? `${hhmm(x.at)}–${hhmm(x.at + h.bucket)}` : `${DAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}`), el('span', 'mono', h.money ? money(total) : tokensText(total)));
    t.append(hh);
    for (const id of ids.sort((p, q) => x.byAccount[q] - x.byAccount[p])) {
      const a = h.legend.find((y) => y.id === id) || { name: id, color: '' };
      const r = el('div', 'r'); const i = el('i'); if (a.color) { i.style.background = a.color; }
      r.append(i, el('span', 'ell', a.name), b(h.money ? money(x.byAccount[id]) : tokensText(x.byAccount[id])));
      t.append(r);
    }
    const bc = chart.querySelectorAll('.bc')[tip];
    const cr = chart.getBoundingClientRect();
    const br = bc.getBoundingClientRect();
    t.style.left = `${Math.min(cr.width - 190, Math.max(8, br.right - cr.left + 10))}px`;
    t.style.top = `${Math.max(8, br.top - cr.top - 10)}px`;
    chart.append(t);
    void top;
  }

  function historyRight(h) {
    const col = el('aside', 'panel hs-rp');
    const c = h.pick;
    // Nothing picked: what to do, while there is a chat to pick.
    if (!c) { if (h.chats.length) { col.append(histEmpty('Bir sohbet seç', 'Soldaki listeden bir sohbet seçince ilk mesajı, hesabı ve klasörü burada görünür; oradan kaldığı yerden devam edersin.')); } return col; }
    const blk = (...kids) => { const x = el('div', 'aj-blk'); x.append(...kids); return x; };
    const kv = el('div', 'aj-kv');
    const pair = (k, v) => { kv.append(el('span', null, k), v instanceof Node ? v : el('span', null, v)); };
    if (c.name) { const r = el('span', 'row'); r.append(avatar(c.name, c.color, null, 'xs'), document.createTextNode(c.name)); pair('Ajan', r); }
    const acc = el('span', 'row'); acc.append(logo(c.tool), document.createTextNode([c.accountName, c.models[0]].filter(Boolean).join(' · '))); pair('Hesap', acc);
    pair('Klasör', el('span', 'mono ell', c.cwd || '~'));
    pair('Bilgisayar', 'Bu bilgisayar');
    pair('Süre', [c.ms ? dur(c.ms) : '—', c.cost ? money(c.cost) : ''].filter(Boolean).join(' · '));
    const res = c.open ? ['', 'Açık · Ajanlar\'da'] : c.stop === 'end_turn' ? ['okc', 'Bitti'] : c.stop === 'cancelled' ? ['wc', 'Durduruldu'] : c.stop === 'error' ? ['errc', 'Hata ile bitti'] : c.stop ? ['', c.stop] : ['faint', 'Bu bilgisayarda tur kaydı yok'];
    pair('Sonuç', el('span', res[0], res[1]));
    col.append(blk(el('h3', 'ell', c.title), kv));
    col.append(blk(el('h3', null, 'İlk mesaj'), el('div', 'first', c.first || 'İlk mesaj okunamadı.')));
    const used = el('div', 'used');
    for (const u of [c.turns ? `${c.turns} tur` : '', c.tokens ? `${tokensText(c.tokens)} token` : '', ...c.models.map((m) => m), c.project ? c.project : '']) { if (u) { used.append(el('span', null, u)); } }
    if (used.childNodes.length) { col.append(blk(el('h3', null, 'Faustian\'da ne kullandı'), used)); }
    const acts = el('div', 'col acts');
    const go = btn(c.open ? 'Sohbete git' : 'Kaldığı yerden devam et', 'primary wide', () => post({ op: 'resume', id: c.id }));
    acts.append(go, btn('Başka hesapla devam et ▾', 'wide', () => post({ op: 'resumeOther', id: c.id })), btn('İş olarak kaydet', 'ghost wide', () => post({ op: 'saveJob', id: c.id })));
    const last = blk(acts, el('div', 'faint aj-note', 'Başka hesapla devam edince sohbet açılır ve seçtiğin hesaba devredilir; yeni ajan sohbetin özetini alır.'));
    last.classList.add('end');
    col.append(last);
    return col;
  }

  function historyPage() {
    const h = data.history;
    if (!h) { return el('div', 'ajanlar hs'); }
    const keys = [JSON.stringify([h.chats.map((c) => [c.id, c.title, c.at, c.open, c.ms]), h.pick && h.pick.id, histQuery, histAccount, histProject, h.found, h.days]), JSON.stringify([h.days, h.total, h.bars, h.legend, h.projects, h.topChats, h.accepted, h.most, h.turns]), JSON.stringify(h.pick)];
    return columns('history', 'hs', [() => historyList(h), () => historyCenter(h), () => historyRight(h)], keys);
  }

  // ---------------------------------------------------------------- the new agent (3-yeni-ajan.html)
  /** The dialog's state while it is open. */
  let nw = null;
  const scrim = el('div', 'ajanlar na-scrim');
  scrim.hidden = true;
  document.body.append(scrim);
  const LIMIT_FULL = (a) => !!(a.full || a.opens);

  const TOOL_NAMES = { claude: 'Claude Code', codex: 'Codex', gemini: 'Gemini CLI', antigravity: 'Antigravity', grok: 'Grok', opencode: 'OpenCode', deepseek: 'DeepSeek' };
  const toolName = (t) => TOOL_NAMES[t] || (t ? t[0].toUpperCase() + t.slice(1) : '');
  /**
   * The modes ("Kip") the hub starts an agent in: [id, name, Claude Code's only]. It starts none in
   * a mode that acts without asking ("Düzenlemeleri onayla", "Otomatik"), so those are not offered.
   */
  const MODES = [['ask', 'Her şeyi sor', false], ['plan', 'Önce plan', true]];
  const TONES = ['--a-blue', '--ember', '--ok', '--a-pink', '--a-violet', '--a-amber'];

  function openNew(d, text) {
    const accounts = Array.isArray(d.accounts) ? d.accounts : [];
    nw = {
      data: { accounts, places: Array.isArray(d.places) ? d.places : [], machines: Array.isArray(d.machines) ? d.machines : [], here: d.here || '', nickname: d.nickname || '', best: d.best || null, team: d.team || { agents: true, mayStart: true } },
      task: text || (nw && nw.task) || '', files: [], tool: null, autoAccount: true, account: null,
      // The home comes first (`home: true`): the dialog opens on "Ev klasörü", the home's one choice.
      cwd: d.home === true ? null : (d.places && d.places[0] && d.places[0].path) || null,
      wt: 'auto', have: null, where: 'here', mode: 'ask', resume: null, earlier: null, menu: false, busy: false, error: '',
      model: null, level: null, team: false,
    };
    nw.account = autoAccount();
    document.body.classList.add('na-open');
    scrim.hidden = false;
    placeChat();
    drawNew(true);
  }
  function closeNew() {
    if (nw) { post({ op: 'newClosed' }); }
    nw = null;
    scrim.hidden = true;
    scrim.replaceChildren();
    document.body.classList.remove('na-open');
    placeChat();
  }
  scrim.addEventListener('mousedown', (e) => { if (e.target === scrim && nw && !nw.busy) { closeNew(); } });
  document.addEventListener('keydown', (e) => {
    if (!nw) { return; }
    if (e.key === 'Escape') { e.preventDefault(); if (nw.menu) { const was = nw.menu; nw.menu = false; drawNew(); opener(was); } else if (!nw.busy) { closeNew(); } }
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) { e.preventDefault(); startNew(); }
    if (e.key.toLowerCase() === 'o' && (e.metaKey || e.ctrlKey)) { e.preventDefault(); post({ op: 'newFolder' }); }
  }, true);

  /** An account whose sign-in is read and is off: no agent starts with it until it signs in again. */
  const signedOut = (a) => !!a && a.read !== false && !a.signedIn;

  /**
   * The account "Otomatik" picks, of the tool picked if one is: the one the hub names as having
   * the most limit left (`best`), else the first signed in and not at its limit (those with
   * credit first), else the first.
   */
  function autoAccount() {
    const of = nw.data.accounts.filter((a) => !nw.tool || a.tool === nw.tool);
    const usable = of.filter((a) => a.signedIn && !LIMIT_FULL(a)).sort((x, y) => Number(!!x.noCredit) - Number(!!y.noCredit));
    return (of.find((a) => a.id === nw.data.best) || usable[0] || of[0] || {}).id || null;
  }

  /**
   * Where the agent works, as the worktree choice makes it: `{cwd, worktree}`. "Otomatik" makes a
   * new worktree when the folder has open chats already, else uses the folder itself.
   */
  function workPlace() {
    const place = nw.data.places.find((p) => p.path === nw.cwd) || null;
    if (!place || place.branch === null || nw.resume || nw.where !== 'here') { return { cwd: nw.cwd, worktree: false }; }
    if (nw.wt === 'new') { return { cwd: nw.cwd, worktree: true }; }
    if (nw.wt === 'auto') { return { cwd: nw.cwd, worktree: place.agents > 0 }; }
    if (nw.wt === 'have' && nw.have) { return { cwd: nw.have, worktree: false }; }
    return { cwd: nw.cwd, worktree: false };
  }

  function startNew() {
    if (!nw || nw.busy) { return; }
    if (!nw.account) { nw.error = 'Bir hesap seç.'; drawNew(); return; }
    const lacks = nw.data.accounts.find((a) => a.id === nw.account);
    if (nw.where === 'here' && lacks && lacks.setup) { nw.error = ''; drawNew(); return; }
    const acc = nw.data.accounts.find((a) => a.id === nw.account);
    if (nw.where === 'here' && signedOut(acc) && !(acc && acc.tryStart === true)) { nw.error = 'Bu hesabın oturumu kapalı: önce giriş yap.'; drawNew(); return; }
    nw.busy = true;
    nw.error = '';
    const chosen = nw.data.accounts.find((a) => a.id === nw.account) || {};
    // An account with a zero balance starts on the free model its tool offers, unless another was picked.
    const model = nw.model || (chosen.noCredit && chosen.freeModel ? chosen.freeModel : null);
    const at = workPlace();
    post({ op: 'newStart', task: nw.task, files: nw.files.map((f) => f.path), account: nw.account, cwd: at.cwd, worktree: at.worktree, where: nw.where, mode: nw.mode, resume: nw.resume, nickname: nw.data.nickname, model, level: nw.level, team: nw.team });
    drawNew();
  }

  /** Focus back on the button whose list was open: a list closes on a pick or Escape, as a select does. */
  function opener(id) {
    const sel = id === 'proj' ? '.na-modal .na-proj > button' : id === 'resume' ? '.na-modal .att .menuwrap > button' : `.na-modal .fld-${id} button.sel`;
    const b = document.querySelector(sel);
    if (b) { b.focus({ preventScroll: true }); }
  }

  /** A choice in one of the dialog's lists; picking it closes the list. */
  function choice(label, on, fn, sub, cls) {
    const o = el('div', `o${on ? ' on' : ''}${cls ? ` ${cls}` : ''}`);
    if (sub) { const g = el('span', 'grow'); g.append(el('span', 'ell t1', label), el('span', 'd ell', sub)); o.append(g); } else { o.append(el('span', 'grow ell', label)); }
    // (The choice says it is picked to a reader: `aria-selected`.)
    const mark = el('span', 'faint', on ? '✓' : '');
    mark.setAttribute('aria-hidden', 'true');
    o.append(mark);
    o.addEventListener('click', () => { const was = nw.menu; fn(); nw.menu = false; drawNew(); opener(was); });
    return o;
  }

  /**
   * A field of the grid (design/'s select): its label, a button that opens its list and says what
   * is used, a tag ("otomatik"), a line under it. With nothing to choose (`still`), the button
   * only says what is used and, in its title, why.
   */
  function field(id, label, value, o = {}) {
    const f = el('div', `fld fld-${id}`);
    const lab = el('span', 'lbl', label);
    lab.id = `na-l-${id}`;
    const wrap = el('div', 'menuwrap');
    const s = el('button', `sel${o.still ? ' still' : ''}`);
    s.type = 'button';
    if (o.icon) { s.append(icon(o.icon, 13)); }
    const v = el('span', 'v ell', value);
    v.id = `na-v-${id}`;
    s.append(v);
    // Its name is what is drawn (the label, the value, the tag), so it reads as the page is shown.
    let named = `${lab.id} ${v.id}`;
    if (o.tag) { const tg = el('span', `tag${o.tagCls ? ` ${o.tagCls}` : ''}`, o.tag); tg.id = `na-t-${id}`; s.append(tg); named += ` ${tg.id}`; }
    s.setAttribute('aria-labelledby', named);
    if (o.still) {
      s.setAttribute('aria-disabled', 'true');
      if (o.why) { s.title = o.why; }
    } else {
      s.append(el('span', 'chev', '▾'));
      s.setAttribute('aria-haspopup', 'listbox');
      s.setAttribute('aria-expanded', String(nw.menu === id));
      s.addEventListener('click', () => { nw.menu = nw.menu === id ? false : id; drawNew(); });
    }
    wrap.append(s);
    if (nw.menu === id && !o.still) {
      const menu = el('div', `menu${o.wide ? ' wide' : ''}`);
      menu.setAttribute('aria-label', label);
      menu.append(...o.items);
      wrap.append(menu);
    }
    f.append(lab, wrap);
    if (o.help) { f.append(el('span', `help${o.helpErr ? ' err' : ''}`, o.help)); }
    return f;
  }

  /** What an account's card says of it: [the line, whether it is a fault]. */
  function accountLine(a) {
    const vals = a.h5 != null || a.week != null ? [a.h5, a.week] : (a.windows || []).map((w) => w.percent);
    if (LIMIT_FULL(a)) { return [`Limit doldu${a.opens ? ` · ${SHORT_DAYS[new Date(a.opens).getDay()]} ${hhmm(a.opens)}'de açılır` : ''}`, true]; }
    if (a.read === false) { return ['Okunuyor…', false]; }
    // What this computer lacks first (`setup`): the sign-in is for after it.
    if (nw.where === 'here' && a.setup) { return [`Kurulum gerekli · ${({ claude: 'Claude Code', node: 'Node.js', adapter: 'bağdaştırıcı' })[a.setup.what] || a.setup.what}`, true]; }
    if (!a.signedIn) { return [a.expired ? 'Oturum kapalı · süresi doldu' : 'Oturum kapalı', true]; }
    // A zero balance is said as it is, with what still works; the account stays usable.
    if (a.noCredit) { return [a.balance || 'Bakiye 0 · ücretsiz modeller kullanılabilir', false]; }
    // No bars read (`rateLimit` never said; a real agent does not in short turns): its bars say
    // "—" and the line what it does, not v2's "kullanımı okunamıyor" on every card.
    return [[a.running ? `${a.running} ajan çalışıyor` : 'Boşta', a.usageSeen && Date.now() - a.usageSeen > 600000 ? `son okuma ${hhmm(a.usageSeen)}` : ''].filter(Boolean).join(' · '), false];
  }

  /** An account in the "Hesap" list: its tool, name and plan, its two bars (5 hours, week), what it says. */
  function accountChoice(a) {
    const off = signedOut(a) || LIMIT_FULL(a);
    const card = el('div', `o nacc${a.id === nw.account && !nw.autoAccount ? ' on' : ''}${off ? ' off' : ''}`);
    const t = el('div', 't');
    t.append(logo(a.tool), el('span', 'ell', a.label), el('span', 'pl', a.plan || ''));
    if (a.id === nw.data.best) { t.append(el('span', 'best', 'EN BOŞ')); }
    // The bars: the 5-hour window and the week, as the Accounts panel reads them; else the first two it has.
    const bars = el('div', 'b');
    const vals = a.h5 != null || a.week != null ? [a.h5, a.week] : (a.windows || []).map((w) => w.percent);
    // Each bar with its percentage beside it; "—" where it cannot be read.
    for (const v of [vals[0], vals[1]]) {
      const w = el('div', 'bw');
      const bar = el('div', `bar${v == null ? ' none' : ''}`);
      const i = el('i');
      i.style.width = `${v == null ? 0 : Math.max(2, Math.min(100, v))}%`;
      i.style.background = v >= 100 ? 'var(--err)' : a.color;
      bar.append(i);
      w.append(bar, el('span', `pc${v == null ? ' none' : v >= 100 ? ' full' : ''}`, v == null ? '—' : `%${v}`));
      bars.append(w);
    }
    const [line, bad] = accountLine(a);
    const free = a.noCredit && a.freeModel ? (a.models || []).find((x) => x.value === a.freeModel) : null;
    const m = el('div', 'm');
    m.append(el('span', bad ? 'err' : null, line), el('span', a.modelKnown === false ? 'faint' : null, free ? `${free.name} · ücretsiz` : a.model || 'varsayılan model'));
    card.append(t, bars, m);
    card.addEventListener('click', () => { if (nw.account !== a.id) { nw.model = null; nw.level = null; } nw.account = a.id; nw.autoAccount = false; nw.resume = null; nw.menu = false; drawNew(); opener('account'); });
    return card;
  }

  function drawNew(focus) {
    if (!nw) { return; }
    const D = nw.data;
    if (nw.autoAccount) { const was = nw.account; nw.account = autoAccount(); if (was !== nw.account) { nw.model = null; nw.level = null; } }
    const place = D.places.find((p) => p.path === nw.cwd) || null;
    const account = D.accounts.find((a) => a.id === nw.account) || null;
    const earlierKey = account ? `${account.id}|${nw.cwd || ''}` : '';
    if (earlierKey && (!nw.earlier || nw.earlier.key !== earlierKey) && nw.askedEarlier !== earlierKey) { nw.askedEarlier = earlierKey; post({ op: 'newEarlier', account: account.id, cwd: nw.cwd || '' }); }
    const earlier = nw.earlier && nw.earlier.key === earlierKey ? nw.earlier.list : [];
    if (nw.resume && !earlier.some((x) => x.id === nw.resume)) { nw.resume = null; }
    const toggle = (id) => () => { nw.menu = nw.menu === id ? false : id; drawNew(); };
    const modal = el('div', 'na-modal');
    modal.setAttribute('role', 'dialog');
    modal.setAttribute('aria-labelledby', 'na-h');

    // The head: what this is, its key, the project it starts in, the way out.
    const head = el('div', 'na-h');
    const mark = el('span', 'ember');
    mark.append(icon('spark', 16));
    const h = el('h2', null, 'Yeni ajan');
    h.id = 'na-h';
    const key = kbd(MAC ? '⌘N' : 'Ctrl+N');
    key.setAttribute('aria-hidden', 'true');
    const pj = el('div', 'menuwrap na-proj');
    const pb = el('button', 'chip');
    pb.type = 'button';
    const tone = place ? `var(${TONES[D.places.indexOf(place) % TONES.length]})` : 'var(--tx2)';
    const fi = el('span', 'fi', place ? initials(place.name).slice(0, 1) || '?' : '~');
    fi.style.setProperty('--c', tone);
    const pname = place ? place.name : 'Ev klasörü';
    const pn = el('span', 'nm ell', pname);
    pn.id = 'na-v-proj';
    pb.append(fi, pn, el('span', 'chev', '▾'));
    pb.title = place ? place.shown : 'proje dışı';
    pb.setAttribute('aria-labelledby', 'na-l-proj na-v-proj');
    pb.setAttribute('aria-haspopup', 'listbox');
    pb.setAttribute('aria-expanded', String(nw.menu === 'proj'));
    pb.addEventListener('click', toggle('proj'));
    pj.append(pb);
    if (nw.menu === 'proj') {
      const menu = el('div', 'menu wide');
      menu.setAttribute('aria-label', 'Proje');
      const where = el('div', 'where');
      const pick = (card, fn) => { card.addEventListener('click', () => { fn(); nw.resume = null; nw.wt = 'auto'; nw.have = null; nw.menu = false; drawNew(); opener('proj'); }); return card; };
      D.places.forEach((p, i) => {
        const card = el('div', `o proj${p.path === nw.cwd ? ' on' : ''}`);
        card.title = p.shown;
        const f = el('div', 'fi', initials(p.name).slice(0, 1) || '?');
        f.style.setProperty('--c', `var(${TONES[i % TONES.length]})`);
        const g = el('div', 'grow');
        g.append(el('div', 'nm ell', p.name), el('div', 's ell', [p.branch === null ? 'git yok' : p.branch || 'git', p.agents ? `${p.agents} ajan` : ''].filter(Boolean).join(' · ')));
        card.append(f, g);
        if (p.agents) { card.append(el('span', 'dot run')); }
        where.append(pick(card, () => { nw.cwd = p.path; }));
      });
      const home = el('div', `o proj${!nw.cwd ? ' on' : ''}`);
      const hfi = el('div', 'fi', '~');
      hfi.style.setProperty('--c', 'var(--tx2)');
      const hg = el('div', 'grow');
      hg.append(el('div', 'nm', 'Ev klasörü'), el('div', 's', 'proje dışı'));
      home.append(hfi, hg);
      where.append(pick(home, () => { nw.cwd = null; }));
      const choose = el('button', 'linkbtn');
      choose.type = 'button';
      choose.append(document.createTextNode('Klasör seç… '), kbd(MAC ? '⌘O' : 'Ctrl+O'));
      choose.addEventListener('click', () => { nw.menu = false; drawNew(); post({ op: 'newFolder' }); });
      menu.append(where, choose);
      pj.append(menu);
    }
    const shut = el('button', 'x');
    shut.type = 'button';
    shut.title = 'Kapat (Esc)';
    shut.setAttribute('aria-label', 'Kapat');
    shut.append(icon('x', 14));
    shut.addEventListener('click', () => { if (!nw.busy) { closeNew(); } });
    const pl = el('span', 'k', 'Proje');
    pl.id = 'na-l-proj';
    head.append(mark, h, key, el('span', 'grow'), pl, pj, shut);
    modal.append(head);

    const body = el('div', 'na-b');
    // The task
    const ask = el('div', 'na-task');
    const lbl = el('label', 'lbl', 'Görev');
    lbl.htmlFor = 'na-task';
    const ta = el('textarea', 'txt');
    ta.id = 'na-task';
    ta.rows = 3;
    ta.placeholder = 'Ajana ne yapacağını yaz…';
    ta.value = nw.task;
    const fit = () => { ta.style.height = 'auto'; ta.style.height = `${Math.min(220, Math.max(76, ta.scrollHeight))}px`; };
    ta.addEventListener('input', () => { nw.task = ta.value; fit(); });
    const att = el('div', 'att');
    att.append(el('span', 'help', `${MAC ? '⌘↵' : 'Ctrl+↵'} başlatır.`));
    for (const f of nw.files) {
      const c = chip(icon('clip', 12), document.createTextNode(f.name));
      const x = el('button', 'x'); x.type = 'button'; x.title = 'Çıkar'; x.append(icon('x', 10));
      x.addEventListener('click', () => { nw.files = nw.files.filter((y) => y !== f); drawNew(); });
      c.append(x);
      att.append(c);
    }
    const addf = el('button', 'chip'); addf.type = 'button'; addf.textContent = '+ Dosya ya da görsel ekle'; addf.addEventListener('click', () => post({ op: 'newAttach' }));
    att.append(addf, el('span', 'grow'));
    // Carry on from an earlier chat of this account in this folder, instead of a new one.
    if (account) {
      const wrap = el('span', 'menuwrap');
      const pick = el('button', 'chip'); pick.type = 'button';
      const cur = earlier.find((x) => x.id === nw.resume);
      pick.append(document.createTextNode('Şuradan devam: '), b(cur ? cur.title : 'Yeni sohbet'), document.createTextNode(' ▾'));
      pick.addEventListener('click', toggle('resume'));
      wrap.append(pick);
      if (nw.menu === 'resume') {
        const menu = el('div', 'menu');
        const opt = (id, title, at) => { const o = el('div', `o${nw.resume === id ? ' on' : ''}`); o.append(el('span', 'grow ell', title), el('span', 'faint', at ? agoLong(at) : '')); o.addEventListener('click', () => { nw.resume = id; nw.menu = false; drawNew(); opener('resume'); }); return o; };
        menu.append(opt(null, 'Yeni sohbet', 0), ...earlier.map((x) => opt(x.id, x.title, x.at)));
        if (!earlier.length) { menu.append(el('div', 'none', `${account.label} hesabının ${place ? place.name : 'ev klasöründe'}${place ? '\'da' : ''} eski sohbeti yok.`)); }
        wrap.append(menu);
      }
      att.append(wrap);
    }
    ask.append(lbl, ta, att);
    body.append(ask);

    // The grid: tool, account, model; effort, mode, where it runs.
    const grid = el('div', 'na-grid');
    const tools = [...new Set(D.accounts.map((a) => a.tool))];
    const tool = nw.tool || (account ? account.tool : '');
    grid.append(field('tool', 'Araç', toolName(tool) || '—', {
      tag: nw.tool || !account ? '' : 'otomatik', tagCls: 'auto', help: nw.tool || !account ? '' : 'Otomatik: seçilen hesabın aracı', still: !tools.length,
      items: [choice('Otomatik', !nw.tool, () => { nw.tool = null; }, 'seçilen hesabın aracı'), ...tools.map((t) => choice(toolName(t), nw.tool === t, () => { nw.tool = t; if (!account || account.tool !== t) { nw.autoAccount = true; } }))],
    }));
    const shownAccounts = D.accounts.filter((a) => !nw.tool || a.tool === nw.tool);
    const accItems = [choice('Otomatik', nw.autoAccount, () => { nw.autoAccount = true; }, account && nw.autoAccount ? `şu an → ${account.label}` : 'en uygun hesap')];
    const grouped = !nw.tool && tools.length > 1;
    for (const t of grouped ? tools : [null]) {
      if (t) { accItems.push(el('div', 'h', toolName(t))); }
      accItems.push(...shownAccounts.filter((a) => !t || a.tool === t).map(accountChoice));
    }
    const [aline, abad] = account ? accountLine(account) : ['', false];
    const pct = account && account.h5 != null ? ` · %${account.h5}` : '';
    grid.append(field('account', 'Hesap', account ? `${account.label}${pct}` : 'Hesap yok', {
      tag: nw.autoAccount && account ? 'otomatik' : '', tagCls: 'auto', wide: true, still: !D.accounts.length,
      help: !account ? '' : abad ? aline : nw.autoAccount ? (account.id === D.best ? 'Otomatik: en çok boş limiti olan' : 'Otomatik: oturumu açık ilk hesap') : aline,
      helpErr: abad, items: accItems,
    }));
    if (nw.where === 'here') {
      const models = account ? account.models || [] : [];
      const levels = account ? account.levels || [] : [];
      const model = models.find((x) => x.value === nw.model) || (account && account.noCredit && account.freeModel ? models.find((x) => x.value === account.freeModel) : null) || null;
      const level = levels.find((x) => x.value === nw.level) || (account ? levels.find((x) => x.value === account.level) : null) || null;
      const modelName = model ? model.name : (account && account.model) || 'Varsayılan model';
      grid.append(field('model', 'Model', modelName, {
        // A named model the account uses by default says so; "Varsayılan model" says it already.
        tag: !account || nw.model ? '' : model ? 'ücretsiz' : modelName !== 'Varsayılan model' ? 'hesabın varsayılanı' : '', help: account && !nw.model && !model ? `${account.label} için varsayılan` : '',
        still: !models.length, why: 'Modeller, bu araçla bir ajan açılınca burada seçilebilir.',
        items: models.map((x) => choice(x.free ? `${x.name} · ücretsiz` : x.name, model ? model.value === x.value : x.name === account.model, () => { nw.model = x.value; })),
      }));
      grid.append(field('effort', 'Efor', level ? level.name : 'Varsayılan', {
        still: !levels.length, why: 'Efor, bu araçla bir ajan açılınca burada seçilebilir.',
        items: levels.map((x) => choice(x.name, !!level && level.value === x.value, () => { nw.level = x.value; })),
      }));
      const claude = !!account && account.tool === 'claude';
      const modes = MODES.filter(([, , only]) => !only || claude);
      if (!modes.some(([id]) => id === nw.mode)) { nw.mode = 'ask'; }
      grid.append(field('mode', 'Kip', (modes.find(([id]) => id === nw.mode) || modes[0])[1], {
        icon: 'shield', items: modes.map(([id, name]) => choice(name, nw.mode === id, () => { nw.mode = id; })),
      }));
    }
    const seg = (items, on, pick) => { const sg = el('span', 'seg'); for (const [id, ...kids] of items) { const a = el('a', id === on ? 'on' : ''); a.append(...kids); a.addEventListener('click', () => pick(id)); sg.append(a); } return sg; };
    const runs = el('div', 'fld fld-where');
    const rl = el('span', 'lbl', 'Çalıştığı yer');
    rl.id = 'na-l-where';
    const rs = seg([['here', icon('mon', 12), document.createTextNode('Bu bilgisayarda')], ...D.machines.map((m) => [m.id, icon('mon', 12), document.createTextNode(m.name), el('span', 'dot run')])], nw.where, (v) => { nw.where = v; drawNew(); });
    if (D.here) { rs.firstChild.title = D.here; }
    runs.append(rl, rs);
    grid.append(runs);
    body.append(grid);
    if (!D.accounts.length) {
      // The way to add one, not only the words: Hesaplar opens over the area.
      const none = el('div', 'empty');
      const add = el('button', 'linkbtn', 'Hesaplar’ı aç');
      add.type = 'button';
      add.addEventListener('click', () => { closeNew(); FS.openPanel('accounts'); });
      none.append(document.createTextNode('Henüz hesap yok — ekle. '), add);
      body.append(none);
    }
    if (nw.where !== 'here') { body.append(el('div', 'faint small', 'Diğer bilgisayarda hesap ve klasör orada sorulur.')); }
    else {
      // The team: on it, the agent talks with the team's agents unasked, as on the same work (#760).
      const opts = el('div', 'opts');
      const team = D.team || { agents: true, mayStart: true };
      const tg = el('div', 'team');
      const sw = el('button', `switch${nw.team && team.agents ? ' on' : ''}`);
      sw.type = 'button';
      sw.setAttribute('role', 'switch');
      sw.setAttribute('aria-checked', String(!!(nw.team && team.agents)));
      sw.disabled = !team.agents;
      sw.append(el('i'));
      sw.addEventListener('click', () => { nw.team = !nw.team; drawNew(); });
      tg.append(sw, el('span', null, "Açıkken bu ajan ekipteki bütün ajanlarla sormadan, aynı işteymiş gibi konuşur. Kapalıyken yalnız aynı klasördeki ajanlarla, kendi başlattıklarıyla ve onu başlatanla konuşur; ötekiler için Ayarlar'daki seçim geçer."));
      if (!team.agents) { tg.append(el('span', 'faint', '· ajanlar arası araç ayarlarda kapalı')); }
      opts.append(el('span', 'k', 'Ekip'), tg);
      body.append(opts);
    }

    // The worktree: for a folder in a git repository, a new chat (not one carried on).
    if (place && place.branch !== null && !nw.resume && nw.where === 'here') {
      const standing = Array.isArray(place.worktrees) ? place.worktrees : [];
      if (nw.wt === 'have' && !standing.length) { nw.wt = 'auto'; }
      if (nw.wt === 'have' && !standing.some((w) => w.folder === nw.have)) { nw.have = standing[0].folder; }
      const sec = el('div', 'na-wts');
      const wl = el('span', 'lbl', 'Worktree');
      wl.id = 'na-l-wt';
      const cards = el('div', 'na-wt');
      cards.setAttribute('role', 'radiogroup');
      cards.setAttribute('aria-labelledby', 'na-l-wt');
      const card = (id, title, tag, desc, off) => {
        const c = el('button', `opt${nw.wt === id ? ' on' : ''}`);
        c.type = 'button';
        c.setAttribute('role', 'radio');
        c.setAttribute('aria-checked', String(nw.wt === id));
        c.disabled = !!off;
        const t = el('b', null, title);
        if (tag) { t.append(el('span', 'tag', tag)); }
        c.append(t, desc);
        c.addEventListener('click', () => { nw.wt = id; drawNew(); });
        return c;
      };
      const from = place.branch || 'HEAD';
      cards.append(
        card('auto', 'Otomatik', 'varsayılan', el('span', 'd', place.agents > 0 ? `→ yeni worktree (bu klasörde ${place.agents} açık sohbet var)` : '→ aynı klasör (bu klasörde açık sohbet yok)')),
        card('same', 'Aynı klasör', '', el('span', 'd mono', place.shown || place.name)),
        card('new', 'Yeni worktree', '', el('span', 'd', `${from}'den yeni dal; adını Faustian verir`)),
      );
      // "Var olan worktree" only where the hub has one standing: no card that cannot be picked.
      if (standing.length) { cards.append(card('have', 'Var olan worktree', '', el('span', 'd', `${standing.length} worktree var`))); }
      sec.append(wl, cards);
      if (nw.wt === 'have') {
        // The worktrees the hub made of this repository, still on the disk: which one to work in.
        const list = el('div', 'fa-wts');
        list.setAttribute('role', 'radiogroup');
        list.setAttribute('aria-label', 'Var olan worktree');
        for (const w of standing) {
          const row = el('button', `fa-wt${w.folder === nw.have ? ' on' : ''}`);
          row.type = 'button';
          row.setAttribute('role', 'radio');
          row.setAttribute('aria-checked', String(w.folder === nw.have));
          row.title = w.folder || '';
          const notes = [w.uncommitted ? 'kaydedilmemiş iş var' : 'kaydedilmemiş iş yok'];
          if (w.unmerged > 0) { notes.push(`${w.unmerged} commit yalnız bu dalda`); }
          if (w.chats > 0) { notes.push(`${w.chats} sohbet`); }
          const said = el('span', `fa-wt-s${w.uncommitted ? ' dirty' : ''}`);
          notes.forEach((n, i) => { if (i) { said.append(document.createTextNode(' · ')); } said.append(el('span', null, n)); });
          row.append(el('span', 'fa-wt-nm', w.name || ''), el('span', 'fa-wt-br', w.branch || ''), said);
          row.addEventListener('click', () => { nw.have = w.folder; drawNew(); });
          list.append(row);
        }
        sec.append(list);
      }
      body.append(sec);
    }
    modal.append(body);

    // The foot: what will be used, or what stands in the way; "İptal", "Başlat".
    const foot = el('div', 'foot');
    // A signed-out account starts nothing: the dialog offers its sign-in (the Accounts panel's) instead.
    // What this computer still lacks for it comes first (`setup`): the step, and a look again.
    const need = nw.where === 'here' && account && account.setup ? account.setup : null;
    const out = !need && nw.where === 'here' && signedOut(account);
    // One whose folder Claude Code has run with may be signed in by what the folder does not
    // show (a key in the keychain; the shell pane's `tryStart`): "Başlat" tries, beside "Giriş yap".
    const tries = out && account.tryStart === true;
    const signIn = () => post({ op: 'newSignIn', account: account.id });
    const go = need ? btn('Yeniden denetle', 'primary', () => post({ op: 'newSetupCheck' })) : out && !tries ? btn('Giriş yap', 'primary', signIn) : btn('', 'primary', startNew);
    if ((!out || tries) && !need) { go.append(document.createTextNode(nw.busy ? 'Başlıyor…' : 'Başlat '), ...(nw.busy ? [] : [el('span', 'k', MAC ? '⌘↵' : 'Ctrl+↵')])); }
    go.disabled = nw.busy || !nw.account;
    if (nw.error) { foot.append(el('span', 'err grow', nw.error)); }
    else if (need) { const st = el('div', 'err fa-setup-step grow', need.text); if (need.command) { const box = el('div', 'fa-cmd-box'); const cp = el('button', 'copy', 'Kopyala'); cp.type = 'button'; cp.setAttribute('aria-label', 'Komutu kopyala'); box.append(el('pre', 'fa-cmd', need.command), cp); st.append(box); } foot.append(st); }
    else if (tries) { foot.append(el('span', 'err grow', 'Bu hesapta oturum görünmüyor; anahtarı varsa ajan yine başlar.')); }
    else if (out) { foot.append(el('span', 'err grow', 'Bu hesabın oturumu kapalı.')); }
    else if (account) {
      const sum = el('div', 'na-sum grow');
      const at = workPlace();
      const have = at.cwd !== nw.cwd && place ? (Array.isArray(place.worktrees) ? place.worktrees : []).find((w) => w.folder === at.cwd) : null;
      const models = account.models || [];
      const model = models.find((x) => x.value === nw.model) || (account.noCredit && account.freeModel ? models.find((x) => x.value === account.freeModel) : null);
      const level = (account.levels || []).find((x) => x.value === (nw.level || account.level));
      const parts = [toolName(account.tool), account.label, model ? model.name : account.model || 'Varsayılan model', level ? level.name : '', nw.where === 'here' ? 'bu bilgisayar' : (D.machines.find((m) => m.id === nw.where) || {}).name || ''];
      sum.append(el('span', null, 'Kullanılacak:'));
      parts.filter(Boolean).forEach((p, i) => { if (i) { sum.append(el('span', 'dot-sep', '·')); } sum.append(b(p)); });
      const spot = have ? el('b', 'mono', have.branch || have.name) : at.worktree ? b('yeni worktree') : b(place ? place.name : 'ev klasörü');
      sum.append(el('span', 'dot-sep', '·'), spot);
      if (D.nickname) { sum.append(el('span', 'dot-sep', '·'), b(D.nickname)); }
      foot.append(sum);
    } else { foot.append(el('span', 'grow')); }
    const cancel = btn('İptal ', 'ghost', () => { if (!nw.busy) { closeNew(); } });
    cancel.append(el('span', 'k', 'Esc'));
    foot.append(cancel);
    if (tries) { foot.append(btn('Giriş yap', '', signIn)); }
    foot.append(go);
    modal.append(foot);
    const keep = document.activeElement && scrim.contains(document.activeElement) ? document.activeElement.className : '';
    scrim.replaceChildren(modal);
    fit();
    requestAnimationFrame(fit);
    if (focus || keep === 'txt') { ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); }
  }

  // ---------------------------------------------------------------- the area
  FS.register('ajanlar', (areaData, s) => {
    state = s;
    data = areaData || {};
    let page;
    if (data.route === 'review') { page = reviewPage(s); }
    else if (data.route === 'history') { page = historyPage(); }
    else if (data.route === 'projects') { page = projectsPage(s); }
    else if (data.route === 'accounts') { page = accountsPage(s); }
    else if (data.route === 'settings') { page = settingsPage(s); }
    else if (data.route === 'pending') { page = pendingPage(s); }
    else { page = chatPage(s); }
    pendingShown = data.route === 'pending';
    setTimeout(placeChat, 0);
    return page;
  });
})();
