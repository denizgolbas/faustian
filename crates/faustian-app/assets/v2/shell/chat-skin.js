// The chat inside the shell: its agent's name and mark (shell/chat-skin.css draws them before each
// answer, as in docs/plans/redesign/2-ajan.html). window.AGENT comes from the shell page. The mark is a
// small picture, so the theme's colours are read from the tokens here and written into it.
//
// chat.js and its markup stay as they are; what the drawing shows otherwise is done here, after chat.js
// has painted: tool calls as short chips (consecutive reads on one chip), a change as a short diff with
// line numbers and "Geri al" / "Kodda aç", key hints on a permission question, and the composer's bar
// (the work mode in Turkish, "telefonda da açık"). The shell page sends what it adds (the edits' lines
// in their files, whether a phone is on) as { faustianSkin } messages; only the parent's are read.
(function () {
  'use strict';
  const HEX = /^#[0-9a-f]{3,8}$/i;
  const css = getComputedStyle(document.documentElement);
  const token = (name) => { const v = css.getPropertyValue(name).trim(); return HEX.test(v) ? v : ''; };
  const a = window.AGENT || {};
  const name = String(a.name || '').slice(0, 40);
  const color = HEX.test(a.color || '') ? a.color : token('--a-violet');
  const bg = token('--bg2');
  const under = token('--bg1');
  const initials = name.split(/\s+/).filter(Boolean).map((w) => w[0]).join('').slice(0, 2).toLocaleUpperCase('tr');
  const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const logo = typeof a.logo === 'string' && /^\s*<svg[\s>]/.test(a.logo) ? `<image x="18.5" y="18.5" width="9" height="9" href="data:image/svg+xml;base64,${btoa(unescape(encodeURIComponent(a.logo)))}"/>` : '';
  const mark = `<svg xmlns="http://www.w3.org/2000/svg" width="30" height="30" viewBox="0 0 30 30">
<rect x="0.5" y="0.5" width="25" height="25" rx="7.5" fill="${bg}"/>
<rect x="0.5" y="0.5" width="25" height="25" rx="7.5" fill="${color}" fill-opacity=".16" stroke="${color}" stroke-opacity=".35"/>
<text x="13" y="17" text-anchor="middle" font-family="-apple-system,'SF Pro Text','Inter','Segoe UI',sans-serif" font-size="10.5" font-weight="600" fill="${color}">${esc(initials)}</text>
${logo ? `<rect x="15.5" y="15.5" width="15" height="15" rx="5" fill="${under}"/>${logo}` : ''}</svg>`;
  const root = document.documentElement.style;
  root.setProperty('--agent-name', JSON.stringify(name));
  root.setProperty('--agent-av', `url("data:image/svg+xml;base64,${btoa(unescape(encodeURIComponent(mark)))}")`);
  if (color) { root.setProperty('--agent-color', color); }

  // ---------------------------------------------------------------- what the chat and the shell say
  const log = document.getElementById('log');
  const bar = document.getElementById('bar');
  const menu = document.getElementById('menu');
  if (!log || !bar || !window.FaustianSteps) { return; }
  /** The chat's items as its updates bring them (chat.js keeps its own), and its meta. */
  const items = new Map();
  let meta = { options: [], cwd: '' };
  /** From the shell page: the edits' first lines in their files now, and whether a phone has the chat. */
  let shell = { lines: {}, phones: false };
  const send = (msg) => window.parent.postMessage({ faustianChat: true, msg }, '*');
  const { diffLines } = window.FaustianSteps({ T: (k) => k, esc, opened: new Set() });
  const make = (tag, cls, text) => { const n = document.createElement(tag); if (cls) { n.className = cls; } if (text != null) { n.textContent = text; } return n; };
  const base = (p) => String(p || '').split(/[\\/]/).filter(Boolean).pop() || '';
  const rel = (p) => { const c = meta.cwd ? meta.cwd.replace(/[\\/]+$/, '') : ''; return c && String(p).startsWith(`${c}/`) ? String(p).slice(c.length + 1) : base(p); };
  const MAC = /Mac/.test(navigator.platform);

  // ---------------------------------------------------------------- the work mode in Turkish
  /** The agents' own mode names, as the new agent dialog names the ways of working. */
  const MODE_NAMES = [
    [/^(default|ask|always ask|manual)$/i, 'Her şeyi sor'],
    [/^(accept ?edits|auto ?edit)$/i, 'Düzenlemeleri onayla'],
    [/^(plan|plan mode)$/i, 'Önce plan'],
    [/bypass|yolo|full.?access|don'?t.?ask/i, 'Sormadan'],
    [/^read.?only$/i, 'Salt okuma'],
    [/^auto$/i, 'Otomatik'],
  ];
  const modeTr = (s) => { const t = String(s || '').trim(); const hit = MODE_NAMES.find(([re]) => re.test(t)); return hit ? hit[1] : t; };

  // ---------------------------------------------------------------- the log: chips and diffs
  const isChip = (n) => n.classList.contains('step') && !!n.querySelector(':scope > .head:not(.sub-head)') && !n.querySelector(':scope > .diff');

  /** Consecutive file chips of the same verb and outcome become one: two names, then "+N". */
  function chips() {
    let group = null;
    const flush = () => {
      if (!group) { return; }
      const [first, ...rest] = group.nodes;
      for (const n of rest) { n.classList.add('merged'); }
      first.classList.remove('merged');
      const head = first.querySelector(':scope > .head');
      let more = head.querySelector('.skin-more');
      const names = group.nodes.map((n) => n.querySelector(':scope > .head .path').textContent);
      const text = rest.length ? `${names[1]}${names.length > 2 ? ` +${names.length - 2}` : ''}` : '';
      if (text) {
        if (!more) { more = make('span', 'skin-more'); head.append(more); }
        if (more.textContent !== text) { more.textContent = text; }
      } else if (more) { more.remove(); }
      group = null;
    };
    for (const n of log.children) {
      if (!isChip(n)) { flush(); continue; }
      const path = n.querySelector(':scope > .head .path');
      if (!path) { flush(); n.classList.remove('merged'); continue; }
      if (!path.dataset.skinned) { path.dataset.skinned = '1'; path.textContent = base(path.dataset.path || path.textContent); }
      const key = `${(n.querySelector(':scope > .head b') || {}).textContent}|${['ok', 'bad', 'run'].find((c) => n.classList.contains(c)) || ''}`;
      if (!group || group.key !== key) { flush(); group = { key, nodes: [] }; }
      group.nodes.push(n);
    }
    flush();
  }

  /** A light colouring of a code line, as the drawing's (keywords, functions, strings, numbers, comments). */
  const TOKENS = /(\/\/.*$|#.*$)|("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`[^`]*`)|\b(const|let|var|function|return|export|import|from|default|if|else|for|while|new|class|async|await|def|fn|pub|func|true|false|null|undefined|this)\b|\b(\d+(?:\.\d+)?)\b|([A-Za-z_$][\w$]*)(?=\()/g;
  const CODE = /\.(m?[jt]sx?|c?js|py|go|rs|java|kt|swift|c|cc|cpp|h|cs|php|rb|sh|scala|dart|lua)$/i;
  function colour(text, code) {
    const out = document.createDocumentFragment();
    if (!code) { out.append(text); return out; }
    let at = 0;
    text.replace(TOKENS, (m, comment, str, kw, num, fn, i) => {
      if (comment && comment[0] === '#' && !/\.(py|sh|rb)$/i.test(code)) { return m; }
      if (i > at) { out.append(text.slice(at, i)); }
      out.append(make('span', comment ? 'tc' : str ? 'ts' : kw ? 'tk' : num ? 'tn' : 'tf', m));
      at = i + m.length;
      return m;
    });
    if (at < text.length) { out.append(text.slice(at)); }
    return out;
  }

  const SHOWN = 8;
  /** A change: the file, its counts, "Geri al" and "Kodda aç", then a few lines with their numbers. */
  function diffBox(box, itemId, index) {
    const item = items.get(itemId);
    const d = item && item.diffs && item.diffs[index];
    if (!d) { return; }
    const start = shell.lines[`${itemId}|${index}`] || null;
    box.dataset.key = `${itemId}|${index}`;
    box.dataset.skinned = String(start || 0);
    // A text's last line end is no line of its own.
    const trim = (t) => String(t || '').replace(/\n$/, '');
    const all = diffLines(trim(d.oldText), trim(d.newText));
    const added = all ? all.filter((l) => l.mark === '+').length : 0;
    const removed = all ? all.filter((l) => l.mark === '-').length : 0;
    // The head
    const dh = make('div', 'dh skin');
    const file = make('span', 'f');
    file.append(make('i', 'ficon'), make('span', 'p', rel(d.path)));
    dh.append(file, make('span', 'add', `+${added}`), make('span', 'del', `−${removed}`), make('span', 'grow'));
    if (d.oldText) {
      const undo = make('button', 'sb ghost', 'Geri al');
      undo.type = 'button';
      undo.title = 'Bu değişikliği dosyadan geri al';
      undo.addEventListener('click', () => send({ type: 'revert', item: itemId, index }));
      dh.append(undo);
    }
    const open = make('button', 'sb', 'Kodda aç');
    open.type = 'button';
    open.addEventListener('click', () => send({ type: 'openAt', path: d.path, line: start || null }));
    dh.append(open);
    // The lines: the changed ones with two around them, numbered from where the edit stands in the file.
    const body = make('div', 'lines skin');
    if (!all) { body.append(make('div', 'gap', 'Uzun bir değişiklik: Kodda aç.')); }
    else {
      const keep = new Set();
      all.forEach((l, k) => { if (l.mark !== ' ') { for (let x = k - 2; x <= k + 2; x++) { keep.add(x); } } });
      let o = start || 0;
      let n = start || 0;
      let shown = 0;
      let prev = -1;
      let hidden = 0;
      all.forEach((l, k) => {
        const num = l.mark === '-' ? o : n;
        if (l.mark !== '+') { o++; }
        if (l.mark !== '-') { n++; }
        if (!keep.has(k)) { return; }
        if (shown >= SHOWN) { if (l.mark !== ' ') { hidden++; } return; }
        if (prev >= 0 && k > prev + 1) { body.append(make('div', 'gap', '⋯')); }
        prev = k;
        shown++;
        const row = make('div', `l ${l.mark === '+' ? 'a' : l.mark === '-' ? 'd' : ''}`);
        const tx = make('span', 'tx');
        tx.append(colour(l.text || ' ', CODE.test(d.path) ? d.path : ''));
        row.append(make('span', 'ln', start ? String(num) : ''), tx);
        body.append(row);
      });
      if (hidden) { body.append(make('div', 'gap more', `⋯ ${hidden} satır daha değişti · tamamı Değişiklikler'de`)); }
    }
    box.replaceChildren(dh, body);
  }

  /** The keys a question can be answered with, written beside its buttons as drawn. */
  function permKeys(step) {
    const btns = step.querySelector(':scope > .perm .btns');
    if (!btns || btns.querySelector('.keys')) { return; }
    const item = items.get(step.dataset.id);
    const kinds = item && Array.isArray(item.options) ? item.options.map((o) => o.kind) : [];
    const keys = make('span', 'keys');
    const hint = (k, t) => { keys.append(make('span', 'kbd', k), make('span', 'kt', t)); };
    if (kinds.includes('allow_once')) { hint('↵', 'izin'); }
    if (kinds.includes('allow_always')) { hint(MAC ? '⌘↵' : 'Ctrl+↵', 'hep'); }
    if (kinds.includes('reject_once')) { hint('esc', 'reddet'); }
    if (keys.childNodes.length) { btns.append(keys); }
  }

  function skinLog() {
    for (const box of log.querySelectorAll(':scope > .step > .diff')) {
      const link = box.querySelector('[data-act="diff"]');
      const key = link ? `${link.dataset.item}|${link.dataset.index}` : box.dataset.key;
      if (!key) { continue; }
      // Drawn afresh when chat.js painted it again, or when its line in the file became known.
      if (link || box.dataset.skinned !== String(shell.lines[key] || 0)) { const [id, i] = key.split('|'); diffBox(box, id, Number(i)); }
    }
    chips();
    for (const step of log.querySelectorAll(':scope > .step.run')) { permKeys(step); }
  }

  // ---------------------------------------------------------------- the composer's bar
  function skinBar() {
    const left = bar.querySelector('.left');
    const right = bar.querySelector('.right');
    if (!left || !right) { return; }
    // The agent, its folder and whom it talks with are in the chat's head already.
    for (const p of bar.querySelectorAll('[data-act="links"], [data-act="account"], .pill.still:not(.mchip)')) { p.classList.add('skin-hide'); }
    const mode = bar.querySelector('.mode');
    if (mode && !mode.dataset.skinned) {
      mode.dataset.skinned = '1';
      const opt = (meta.options || []).find((o) => o.category === 'mode');
      const label = meta.autoApprove ? 'Otomatik' : opt ? modeTr(opt.currentName) : 'Kip';
      mode.replaceChildren(make('span', 'bolt', '⚡'), document.createTextNode(label));
      mode.title = meta.autoApprove ? 'Faustian her izin sorusuna "bir kez izin ver" diyor' : 'Kip';
      // design/'s order: the model and its effort, then the mode.
      const model = left.querySelector('[data-act="settings"]');
      if (model) { model.after(mode); } else { left.append(mode); }
    }
    let phone = right.querySelector('.skin-phone');
    if (shell.phones && !phone) { phone = make('span', 'skin-phone', 'telefonda da açık'); phone.title = 'Bu sohbet bağlı telefondan da görülüp yazılabiliyor.'; right.insertBefore(phone, right.querySelector('#go')); }
    if (!shell.phones && phone) { phone.remove(); }
  }

  /** The mode's menu: the agent's modes in Turkish too. */
  let modeMenu = false;
  document.addEventListener('click', (e) => { modeMenu = !!(e.target.closest && e.target.closest('[data-act="mode"]')); }, true);
  function skinMenu() {
    if (!menu || menu.hidden || !modeMenu) { return; }
    for (const h of menu.querySelectorAll('h6')) { if (/^mode$/i.test(h.textContent)) { h.textContent = 'Kip'; } }
    for (const span of menu.querySelectorAll('.it > span:nth-child(2)')) { const tr = modeTr(span.textContent); if (tr !== span.textContent) { span.textContent = tr; } }
  }

  // ---------------------------------------------------------------- watching
  let applying = false;
  const watch = new MutationObserver(() => apply());
  function apply() {
    if (applying) { return; }
    applying = true;
    try { skinLog(); skinBar(); skinMenu(); } finally { watch.takeRecords(); applying = false; }
  }
  watch.observe(log, { childList: true, subtree: true });
  watch.observe(bar, { childList: true });
  if (menu) { watch.observe(menu, { childList: true, attributes: true, attributeFilter: ['hidden'] }); }

  window.addEventListener('message', (e) => {
    const m = e.data;
    if (!m || typeof m !== 'object') { return; }
    if (m.faustianSkin) {
      if (e.source !== window.parent) { return; }
      const s = m.faustianSkin;
      if (s.op === 'info') {
        shell = { lines: s.lines && typeof s.lines === 'object' ? s.lines : {}, phones: !!s.phones };
        apply();
      } else if (s.op === 'links') {
        // "Konuşabilir" in the chat's head opens the chat's own menu of whom it talks with, under it.
        const pill = bar.querySelector('[data-act="links"]');
        if (pill) {
          pill.click();
          if (menu && !menu.hidden) { menu.style.left = `${Math.max(8, Math.min(Number(s.x) || 8, window.innerWidth - menu.offsetWidth - 8))}px`; menu.style.top = '8px'; }
        }
      }
      return;
    }
    if (m.type === 'update') {
      meta = m.meta || meta;
      for (const item of m.items || []) { items.set(item.id, item); }
      // chat.js has painted (its listener came first); the bar's mode follows the new meta.
      const mode = bar.querySelector('.mode');
      if (mode) { delete mode.dataset.skinned; }
      apply();
    }
  });

  // A question waiting, the message box empty: ↵ allows once, ⌘↵ always, esc rejects. The letters
  // in its buttons (design/'s card: Y allow once, A always, N reject) answer too, but never where
  // text is typed: the focus stays where it was when the card came (the message box, say), and a
  // "y" typed there is a letter of the message.
  const LETTERS = { y: 'allow_once', a: 'allow_always', n: 'reject_once' };
  document.addEventListener('keydown', (e) => {
    if (e.isComposing || e.shiftKey) { return; }
    const letter = !e.metaKey && !e.ctrlKey && !e.altKey && typeof e.key === 'string' ? LETTERS[e.key.toLowerCase()] : null;
    if (!letter && !['Enter', 'Escape'].includes(e.key)) { return; }
    // Esc with a menu of the chat open closes the menu only: it never answers the question.
    if (e.key === 'Escape' && menu && !menu.hidden) { e.preventDefault(); e.stopPropagation(); menu.hidden = true; return; }
    const at = e.target;
    if (letter) {
      if (at && (at.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(at.tagName))) { return; }
    } else if (at && at !== document.body && at !== document.documentElement && at.id !== 'input') {
      // Enter on a button or a link is that button's; only from the message box or the page itself it answers.
      return;
    }
    const step = [...log.querySelectorAll(':scope > .step.run')].find((s) => s.querySelector(':scope > .perm .btns'));
    const item = step && items.get(step.dataset.id);
    if (!item || item.kind !== 'permission' || item.decision) { return; }
    const input = document.getElementById('input');
    // (↵ and esc with a message in the box are the box's; a letter is not typed there.)
    if (!letter && input && input.value.trim()) { return; }
    const kind = letter || (e.key === 'Escape' ? 'reject_once' : e.metaKey || e.ctrlKey ? 'allow_always' : 'allow_once');
    const option = (item.options || []).find((o) => o.kind === kind);
    if (!option) { return; }
    e.preventDefault();
    e.stopPropagation();
    send({ type: 'decide', item: item.id, option: option.id });
  }, true);

  apply();
})();
