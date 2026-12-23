// The shell's empty, error, offline, limit and loading states (docs/plans/redesign/13-durumlar.html),
// shared by every area: Pano uses them, and an area's page draws its own with
// window.FaustianShell.states (or window.FaustianStates). Each state says what happened, what was not
// lost and what one click does. Everything is built with createElement/textContent: data never
// becomes markup.
(function () {
  'use strict';
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) { e.className = cls; } if (text != null) { e.textContent = String(text); } return e; };
  const TONES = ['n', 'e', 'w', 'v', 'ok'];
  const MAC = navigator.platform.startsWith('Mac');

  /** A button of a state: `{ text, primary?, ghost?, kbd?, onClick }`. It turns off once clicked. */
  function button(a) {
    const b = el('button', `btn${a.primary ? ' primary' : a.ghost ? ' ghost' : ''}`, a.text);
    b.type = 'button';
    if (a.kbd) { const k = el('span', `kbd${a.primary ? ' on-ember' : ''}`, a.kbd); b.append(k); }
    if (typeof a.onClick === 'function') { b.addEventListener('click', () => { if (a.once !== false) { b.disabled = true; } a.onClick(); }); }
    return b;
  }

  /** A row of a state's list: `{ lead?: Element|string, text, faint?, bold?, right? }`. */
  function row(r) {
    const li = el('div', 'st-li');
    if (r.lead instanceof Element) { li.append(r.lead); } else if (r.lead) { li.append(el('span', 'st-lead', r.lead)); }
    const t = el('span', 'st-tx ell');
    t.append(document.createTextNode(r.text || ''));
    if (r.bold) { t.append(document.createTextNode(' '), el('b', null, r.bold)); }
    if (r.after) { t.append(document.createTextNode(` ${r.after}`)); }
    if (r.faint) { t.append(el('span', 'faint', ` · ${r.faint}`)); }
    li.append(t);
    if (r.right) { li.append(el('span', 'st-r', r.right)); }
    if (typeof r.onClick === 'function') { li.classList.add('click'); li.tabIndex = 0; li.addEventListener('click', r.onClick); li.addEventListener('keydown', (e) => { if (e.key === 'Enter') { r.onClick(); } }); }
    return li;
  }

  /**
   * A state as a tile (13-durumlar's tiles):
   * - tone: 'n' plain (empty), 'e' error, 'w' limit or waiting, 'v' not connected, 'ok';
   * - icon: one character; title; text: what happened and what was not lost;
   * - input: `{ text, kbd, onClick }`, a box to give an agent work;
   * - ways: `[{ title, text, primary?, onClick }]`, ways to begin (an empty project);
   * - list: rows (see row()); log: lines in mono (an exit code, the last step);
   * - bars: `[{ logo?: Element, label, pct, right }]`, accounts and when they open;
   * - actions: buttons (see button()); note: a faint line beside them;
   * - ghosted: striped, for what is out of reach (a computer not seen).
   */
  function tile(o) {
    const box = el('section', `st-tile${o.ghosted ? ' ghosted' : ''}`);
    box.setAttribute('role', o.tone === 'e' ? 'alert' : 'status');
    const hd = el('div', 'st-hd');
    hd.append(el('div', `st-ic ${TONES.includes(o.tone) ? o.tone : 'n'}`, o.icon || '✦'));
    const tx = el('div', 'grow');
    tx.append(el('b', null, o.title || ''));
    if (o.text) { tx.append(el('span', null, o.text)); }
    hd.append(tx);
    box.append(hd);
    if (o.input) {
      const big = el('button', 'st-big');
      big.type = 'button';
      big.append(el('span', 'ember', '✦'), el('span', 'grow', o.input.text || 'Bir ajana iş ver…'), el('span', 'kbd', o.input.kbd || (MAC ? '⌘J' : 'Ctrl+J')));
      if (typeof o.input.onClick === 'function') { big.addEventListener('click', o.input.onClick); }
      box.append(big);
    }
    if (o.ways && o.ways.length) {
      const ways = el('div', 'st-ways');
      for (const w of o.ways) {
        const a = el('button', `st-way${w.primary ? ' p' : ''}`);
        a.type = 'button';
        a.append(el('b', null, w.title), document.createTextNode(w.text || ''));
        if (typeof w.onClick === 'function') { a.addEventListener('click', w.onClick); }
        ways.append(a);
      }
      box.append(ways);
    }
    if (o.log && o.log.length) {
      const log = el('div', 'st-log');
      o.log.forEach((line, i) => {
        if (i) { log.append(el('br')); }
        if (Array.isArray(line)) { const [hot, rest] = line; log.append(el('span', 'x', hot), document.createTextNode(rest ? ` ${rest}` : '')); } else { log.append(document.createTextNode(line)); }
      });
      box.append(log);
    }
    if (o.list && o.list.length) {
      const lst = el('div', 'st-lst');
      for (const r of o.list) { lst.append(row(r)); }
      box.append(lst);
    }
    if (o.bars && o.bars.length) {
      const bars = el('div', 'st-bars');
      for (const b of o.bars) {
        const r = el('div', 'st-op');
        const lg = el('span', 'st-logo');
        if (b.logo instanceof Element) { lg.append(b.logo); }
        const bar = el('span', 'bar');
        const fill = el('i');
        fill.style.width = `${Math.max(0, Math.min(100, Number(b.pct) || 0))}%`;
        fill.style.background = (Number(b.pct) || 0) >= 100 ? 'var(--err)' : 'var(--wait)';
        bar.append(fill);
        r.append(lg, el('span', 'ell', b.label), bar, el('span', 'st-when', b.right || ''));
        bars.append(r);
      }
      box.append(bars);
    }
    if ((o.actions && o.actions.length) || o.note) {
      const acts = el('div', 'st-acts');
      for (const a of o.actions || []) { acts.append(button(a)); }
      if (o.note) { acts.append(el('span', `st-note${o.noteRight ? ' right' : ''}`, o.note)); }
      box.append(acts);
    }
    return box;
  }

  /** A quiet line where a list is empty ("Şu an seni bekleyen bir ajan yok."). */
  function line(text) { return el('div', 'empty', text); }

  /** Faint words in place of missing content ("Henüz mesaj yok"). */
  function none(text, tag) { return el(tag || 'span', 'st-none', text); }

  /**
   * While the first data is on its way: grey blocks in the shape of the page. `shape` is a list of
   * block kinds, 'title', 'stats', 'cards', 'rows', 'side'; Pano's shape by default.
   */
  function loading(shape) {
    const page = el('div', 'st-loading');
    page.setAttribute('aria-busy', 'true');
    page.setAttribute('aria-label', 'Yükleniyor');
    const left = el('div', 'st-sk-col');
    const side = el('div', 'st-sk-side');
    const block = (cls) => el('div', `st-sk ${cls}`);
    for (const kind of shape || ['title', 'stats', 'rows', 'cards', 'side']) {
      if (kind === 'title') { const t = el('div', 'st-sk-title'); t.append(block('h1'), block('p')); left.append(t); }
      if (kind === 'stats') { const s = el('div', 'st-sk-stats'); for (let i = 0; i < 4; i++) { s.append(block('stat')); } left.append(s); }
      if (kind === 'rows') { left.append(block('sec')); const r = el('div', 'st-sk-two'); r.append(block('card'), block('card')); left.append(r); }
      if (kind === 'cards') { left.append(block('sec')); const g = el('div', 'st-sk-three'); for (let i = 0; i < 3; i++) { g.append(block('card tall')); } left.append(g); }
      if (kind === 'side') { for (const h of ['p1', 'p2', 'p3']) { side.append(block(`panel ${h}`)); } }
    }
    page.append(left);
    if (side.children.length) { page.append(side); } else { page.classList.add('one'); }
    return page;
  }

  /** A whole page that could not be drawn: what failed, and a way on. */
  function failed(o) {
    const wrap = el('div', 'st-page');
    wrap.append(tile({ tone: 'e', icon: '!', title: o.title || 'Bu sayfa çizilemedi', text: o.text || 'Verilerin yerinde; bir sonraki güncellemede yeniden denenir.', actions: o.actions, note: o.note }));
    return wrap;
  }

  const api = { tile, line, none, loading, failed, button, row };
  window.FaustianStates = api;
})();
