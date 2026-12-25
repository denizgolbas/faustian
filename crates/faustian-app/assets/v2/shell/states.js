// The shell's empty, error, offline, limit and loading states (docs/plans/redesign/13-durumlar.html),
// shared by every area: Pano uses them, and an area's page draws its own with
// window.FaustianShell.states (or window.FaustianStates). Each state says what happened, what was not
// lost and what one click does. Everything is built with createElement/textContent: data never
// becomes markup.
(function () {
  'use strict';
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) { e.className = cls; } if (text != null) { e.textContent = String(text); } return e; };
  const TONES = ['n', 'e', 'w', 'v', 'ok'];
  const NS = 'http://www.w3.org/2000/svg';
  /**
   * Small drawn icons, in the text colour: characters such as ＋ (U+FF0B) and ⏱ have no glyph in the
   * fonts a plain Linux has (DejaVu), where they showed as empty boxes. Each is paths on a 24 grid.
   */
  const ICONS = {
    plus: ['M12 5v14', 'M5 12h14'],
    folder: ['M3 6.5A1.5 1.5 0 0 1 4.5 5h4.2l2 2.2h8.8A1.5 1.5 0 0 1 21 8.7v9.8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5z'],
    spark: ['M12 3c.6 4.6 3.4 7.4 8 8-4.6.6-7.4 3.4-8 8-.6-4.6-3.4-7.4-8-8 4.6-.6 7.4-3.4 8-8z'],
    x: ['M6 6l12 12', 'M18 6L6 18'],
    bang: ['M12 5v9', 'M12 18.5v.5'],
    swap: ['M4 8h14', 'M14 4l4 4-4 4', 'M20 16H6', 'M10 12l-4 4 4 4'],
    clock: ['M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z', 'M12 7v5l3 2'],
    timer: ['M12 7a7 7 0 1 0 0 14a7 7 0 1 0 0-14z', 'M12 11v3.5', 'M10 3h4', 'M12 3v4'],
    redo: ['M20 12a8 8 0 1 1-2.3-5.6', 'M20 4v4h-4'],
    mail: ['M3.5 6h17v12h-17z', 'M4 7l8 6 8-6'],
    check: ['M5 12.5l4.5 4.5L19 7.5'],
    lines: ['M5 7h14', 'M5 12h14', 'M5 17h14'],
    net: ['M12 3l7.8 4.5v9L12 21l-7.8-4.5v-9z', 'M12 8v8', 'M8.5 10l7 4', 'M15.5 10l-7 4'],
    repos: ['M4 4h7v7H4z', 'M13 4h7v7h-7z', 'M4 13h7v7H4z', 'M13 13h7v7h-7z'],
    code: ['M8 7l-5 5 5 5', 'M16 7l5 5-5 5', 'M14 4l-4 16'],
    phone: ['M8 3h8a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z', 'M11 18h2'],
    desk: ['M3 5h18v11H3z', 'M8 20h8', 'M12 16v4'],
  };
  /** One of ICONS as an <svg> of `size` px; null for an unknown name. */
  function icon(name, size) {
    const paths = ICONS[name];
    if (!paths) { return null; }
    const s = document.createElementNS(NS, 'svg');
    const px = String(size || 14);
    for (const [k, v] of [['width', px], ['height', px], ['viewBox', '0 0 24 24'], ['fill', name === 'spark' ? 'currentColor' : 'none'], ['stroke', 'currentColor'], ['stroke-width', name === 'spark' ? '0' : '2'], ['stroke-linecap', 'round'], ['stroke-linejoin', 'round'], ['aria-hidden', 'true'], ['class', `st-svg i-${name}`]]) { s.setAttribute(k, v); }
    for (const d of paths) { const p = document.createElementNS(NS, 'path'); p.setAttribute('d', d); s.append(p); }
    return s;
  }
  /** An icon by name, an element as it is, or the text. */
  const glyph = (v, size) => (v instanceof Element ? v : icon(v, size) || document.createTextNode(v == null ? '' : String(v)));
  const MAC = navigator.platform.startsWith('Mac');

  /** A button of a state: `{ text, primary?, ghost?, kbd?, onClick }`. It turns off once clicked. */
  function button(a) {
    const b = el('button', `btn${a.primary ? ' primary' : a.ghost ? ' ghost' : ''}${a.sm ? ' sm' : ''}`);
    b.type = 'button';
    if (a.icon) { b.append(glyph(a.icon, 13)); }
    b.append(document.createTextNode(a.text));
    if (a.kbd) { const k = el('span', `kbd${a.primary ? ' on-ember' : ''}`, a.kbd); b.append(k); }
    if (typeof a.onClick === 'function') { b.addEventListener('click', () => { if (a.once !== false) { b.disabled = true; } a.onClick(); }); }
    return b;
  }

  /** A row of a state's list: `{ lead?: Element|string, text, faint?, bold?, right? }`. */
  function row(r) {
    const li = el('div', 'st-li');
    if (r.lead instanceof Element) { li.append(r.lead); } else if (r.lead) { const lead = el('span', 'st-lead'); lead.append(glyph(r.lead, 13)); li.append(lead); }
    const t = el('span', 'st-tx ell');
    t.append(document.createTextNode(r.text || ''));
    if (r.bold) { t.append(document.createTextNode(' '), el('b', null, r.bold)); }
    if (r.after) { t.append(document.createTextNode(/^[,.;:]/.test(r.after) ? r.after : ` ${r.after}`)); }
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
    const ic = el('div', `st-ic ${TONES.includes(o.tone) ? o.tone : 'n'}`);
    ic.append(glyph(o.icon || 'spark', 17));
    hd.append(ic);
    const tx = el('div', 'grow');
    tx.append(el('b', null, o.title || ''));
    if (o.text) { tx.append(el('span', null, o.text)); }
    hd.append(tx);
    box.append(hd);
    if (o.input) {
      const big = el('button', 'st-big');
      big.type = 'button';
      const sp = el('span', 'ember');
      sp.append(icon('spark', 13));
      big.append(sp, el('span', 'grow', o.input.text || 'Bir ajana iş ver…'), el('span', 'kbd', o.input.kbd || (MAC ? '⌘J' : 'Ctrl+J')));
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
    wrap.append(tile({ tone: 'e', icon: 'bang', title: o.title || 'Bu sayfa çizilemedi', text: o.text || 'Verilerin yerinde; bir sonraki güncellemede yeniden denenir.', actions: o.actions, note: o.note }));
    return wrap;
  }

  /**
   * A question asked in the page before something that stops work or cannot be undone. The editor's
   * webviews have no window.confirm (their frame is sandboxed without allow-modals: it answers false
   * at once, without showing anything), so every area asks with this.
   * - title; text: what happens, and what is kept;
   * - check: `{ label, hint? }`, a box left unticked (e.g. "dosyaları da sil");
   * - yes: `{ text, danger? }`; no: the other button's text ("Vazgeç").
   * Resolves `{ checked }` for yes, null for no, Escape or a click outside. One at a time: a new
   * question answers the open one with null.
   */
  let asking = null;
  function confirm(o) {
    if (asking) { asking(null); }
    return new Promise((resolve) => {
      const scrim = el('div', 'st-scrim');
      const box = el('div', 'st-dialog');
      box.setAttribute('role', 'alertdialog');
      box.setAttribute('aria-modal', 'true');
      box.setAttribute('aria-label', o.title || '');
      box.append(el('b', 'st-d-title', o.title || ''));
      if (o.text) { box.append(el('p', 'st-d-text', o.text)); }
      let input = null;
      if (o.check) {
        const label = el('label', 'st-d-check');
        input = el('input');
        input.type = 'checkbox';
        const words = el('span');
        words.append(el('span', null, o.check.label));
        if (o.check.hint) { words.append(el('small', null, o.check.hint)); }
        label.append(input, words);
        box.append(label);
      }
      const acts = el('div', 'st-d-acts');
      const no = el('button', 'btn', o.no || 'Vazgeç');
      no.type = 'button';
      const yes = el('button', `btn ${o.yes && o.yes.danger ? 'danger' : 'primary'}`, (o.yes && o.yes.text) || 'Tamam');
      yes.type = 'button';
      acts.append(no, yes);
      box.append(acts);
      scrim.append(box);
      const done = (answer) => {
        if (asking !== done) { return; }
        asking = null;
        document.removeEventListener('keydown', onKey, true);
        scrim.remove();
        resolve(answer);
      };
      // Escape says no here, before the shell's own Escape (which closes a panel) sees it.
      const onKey = (e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); done(null); } };
      no.addEventListener('click', () => done(null));
      yes.addEventListener('click', () => done({ checked: !!(input && input.checked) }));
      scrim.addEventListener('mousedown', (e) => { if (e.target === scrim) { done(null); } });
      document.addEventListener('keydown', onKey, true);
      asking = done;
      document.body.append(scrim);
      // The safe answer has the focus: Enter alone does not stop an agent or delete a file.
      no.focus();
    });
  }

  const api = { tile, line, none, loading, failed, button, row, icon, glyph, confirm };
  window.FaustianStates = api;
})();
