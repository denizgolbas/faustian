// The accounts view (design/app/screens/hesaplar.js) beside the rail, opened from the rail's
// use at its foot: a card for each account (its name and tool, as the hub names it: `tool`,
// `toolName`; signed in or not, or "Giriş bilinmiyor" where its folder does not say it, as
// OpenCode's, DeepSeek's and Antigravity's; when not, "Giriş yap", which runs that tool's own
// sign-in in the drawer, and the command; its use as its agents last said it) and "Hesap ekle",
// which asks a name and adds a Claude account of its own (the hub's `accounts.add`; the card
// then says how to sign it in). The words are Turkish; words.js makes them English.
// A card's "Kaldır" asks first, then removes it (`accounts.remove`: its folder goes to the data
// root's trash, from where it can be put back). The data is the page's `accounts` (the shell
// pane's, from `accounts.list`) and the pane's `areaData.accountsView` ({adding, added, error,
// removing, removed, trash, removeError}). Everything is built with el()/textContent.
(function () {
  'use strict';
  const FS = window.FaustianShell;
  if (!FS) { return; }
  const { el, svg } = FS;

  const ICONS = {
    plus: [['line', { x1: 12, y1: 5, x2: 12, y2: 19 }], ['line', { x1: 5, y1: 12, x2: 19, y2: 12 }]],
    check: [['polyline', { points: '5 12 10 17 19 7' }]],
    term: [['polyline', { points: '4 17 10 11 4 5' }], ['line', { x1: 12, y1: 19, x2: 20, y2: 19 }]],
  };
  const icon = (name, size) => {
    const s = svg('svg', { width: size || 14, height: size || 14, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, ICONS[name].map(([t, a]) => svg(t, a)));
    s.setAttribute('aria-hidden', 'true');
    return s;
  };
  const button = (cls, text, onClick) => {
    const b = el('button', cls, text);
    b.type = 'button';
    b.addEventListener('click', onClick);
    return b;
  };

  /** The page's own: "Hesap ekle" is open, and what was typed in it (kept across redraws); the
   * account whose "Kaldır" asks (its id) and the name it had, said once it is gone; the one
   * whose removal was asked of the pane last (the pane's `removeError` is its). */
  let open = false;
  let draft = '';
  let lastAdded = null;
  let asking = null;
  let askedName = null;
  let sent = null;
  let lastRemoved = null;

  /** A tool's mark on its card (v2's short names), by the hub's `tool`; one Faustian does not
   * know has its name's first two letters. */
  const MARKS = { claude: 'CC', codex: 'CX', gemini: 'GM', grok: 'GR', opencode: 'OC', deepseek: 'DS', antigravity: 'AG' };
  const toolOf = (a) => a.tool || 'claude';
  const toolName = (a) => a.toolName || (toolOf(a) === 'claude' ? 'Claude Code' : toolOf(a));
  const markOf = (a) => MARKS[toolOf(a)] || toolName(a).replace(/[^\p{L}\p{N}]/gu, '').slice(0, 2).toUpperCase() || '?';
  /** One sign-in for the whole computer, kept in its keyring (Antigravity): no folder of its own
   * to remove (the hub's `accounts.remove` takes a folder). */
  const SINGLE = new Set(['antigravity']);

  /** One use window: its name, its percent and a meter, or "—" when its agents did not say. */
  function meter(label, v) {
    const row = el('div', 'fa-ac-m');
    row.setAttribute('role', 'group');
    row.setAttribute('aria-label', label);
    // Not said by its agents: not known, no number guessed.
    row.append(el('span', null, label), el('b', `pc${v == null ? ' nil' : v >= 85 ? ' hi' : ''}`, v == null ? 'bilinmiyor' : `%${v}`));
    const bar = el('span', `fa-bar${v == null ? ' nil' : v >= 85 ? ' hi' : ''}`);
    const i = el('i');
    i.style.width = `${v == null ? 0 : Math.max(2, Math.min(100, v))}%`;
    bar.append(i);
    row.append(bar);
    return row;
  }

  /** A card's foot: "Kaldır", or the question it asks before the account goes. */
  function removeFoot(a, name, view, post) {
    if (SINGLE.has(toolOf(a))) { return null; }
    const busy = !!view.adding || !!view.removing;
    if (asking !== a.id) {
      const foot = el('div', 'fa-ac-f');
      const rm = button('fa-ac-rm', 'Kaldır', () => { asking = a.id; askedName = name; sent = null; FS.redraw(); });
      rm.setAttribute('aria-label', `${name} hesabını kaldır`);
      rm.disabled = busy;
      foot.append(rm);
      return foot;
    }
    const going = view.removing === a.id;
    const box = el('div', 'fa-ac-f fa-ac-ask');
    box.setAttribute('role', 'group');
    box.setAttribute('aria-label', `${name} hesabını kaldır`);
    box.append(el('p', null, `${name} kaldırılsın mı? Klasörü (girişi ve bu hesabın sohbet dökümleri) Faustian'ın veri klasöründeki çöp kutusuna taşınır; oradan geri alınabilir.`));
    if (view.removeError && sent === a.id) {
      const err = el('p', 'err', view.removeError);
      err.setAttribute('role', 'alert');
      box.append(err);
    }
    const no = button('fa-ac-no', 'Vazgeç', () => { asking = null; FS.redraw(); });
    const yes = button('fa-ac-yes', going ? 'Kaldırılıyor…' : 'Kaldır', () => { if (!view.adding && !view.removing) { sent = a.id; post({ op: 'accountRemove', id: a.id }); } });
    yes.disabled = busy;
    no.disabled = going;
    const acts = el('div', 'acts');
    acts.append(no, yes);
    box.append(acts);
    box.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !going) { e.preventDefault(); e.stopPropagation(); asking = null; FS.redraw(); }
    });
    // The question takes the keyboard on its "Vazgeç" (not on the button that removes).
    setTimeout(() => { if (asking === a.id && !box.contains(document.activeElement) && !no.disabled) { no.focus(); } }, 0);
    return box;
  }

  function card(a, added, view, post) {
    const name = a.label || a.id;
    const c = el('section', `fa-ac-card${added ? ' fa-new' : ''}`);
    c.dataset.account = a.id;
    c.setAttribute('aria-label', name);
    const head = el('div', 'fa-ac-h');
    const claude = toolOf(a) === 'claude';
    const tool = toolName(a);
    const mk = el('span', 'mk', markOf(a));
    mk.setAttribute('aria-hidden', 'true');
    const who = el('div', 'who');
    who.append(el('h2', 'ell', name), el('span', 'tool', tool));
    const signed = a.signedIn !== false;
    // Not read: Claude's before the hub lists it; another tool's where its folder does not say
    // it (the hub gives no `signedIn`), which is not "signed out".
    const unread = claude ? 'Okunmadı' : 'Giriş bilinmiyor';
    const tag = el('span', `fa-tag ${!a.read ? 'idle' : signed ? 'ok' : 'wait'}`, !a.read ? unread : signed ? 'Giriş yapılmış' : 'Oturum kapalı');
    head.append(mk, who, tag);
    c.append(head);
    const body = el('div', 'fa-ac-b');
    if (added) { body.append(el('p', 'fa-ac-said', 'Hesap eklendi.')); }
    const sign = a.signIn && typeof a.signIn.command === 'string' ? a.signIn : null;
    if ((a.read && !signed) || (!a.read && !claude && sign)) {
      if (!a.read) { body.append(el('p', 'how', `Girişi ${tool} kendi tutar; Faustian göremez. Giriş yapmadıysan:`)); }
      if (sign) {
        // "Giriş yap": as the new agent dialog's (`newSignIn`), the drawer opens on a terminal
        // of its own that runs the tool's own command (it says so when the tool is not
        // installed); the command stays, for a terminal of the owner's.
        body.append(el('p', 'how', !claude
          ? `"Giriş yap" altta bir terminal açar ve ${tool} giriş komutunu orada çalıştırır.`
          : sign.then
            ? `"Giriş yap" altta bir terminal açar ve giriş komutunu orada çalıştırır; Claude açılınca ${sign.then} yaz.`
            : '"Giriş yap" altta bir terminal açar ve giriş komutunu orada çalıştırır; Claude giriş ekranını açar.'));
        const go = button('btn primary sm fa-ac-sign', 'Giriş yap', () => post({ op: 'newSignIn', account: a.id }));
        const acts = el('div', 'acts');
        acts.append(go);
        body.append(acts, el('p', 'how', 'Ya da kendi terminalinde şunu çalıştır, girişi tamamlayınca buraya dön:'));
        const cmd = el('div', 'cmd');
        cmd.append(icon('term', 12), el('code', null, sign.command));
        body.append(cmd);
      } else {
        body.append(el('p', 'how', 'Oturumu kapalı; giriş komutu alınamadı.'));
      }
    } else if (!claude) {
      // Only Claude Code's agents run in v3 so far: no other tool's use is said.
      body.append(el('p', 'quiet', `${tool} hesaplarının kullanımı henüz okunmuyor.`));
    } else {
      body.append(meter('5 saatlik', a.h5), meter('Haftalık', a.week));
      // A model's own limit (the hub's `usage` with its `group`: "Opus · haftalık").
      for (const w of a.windows || []) { body.append(meter(`${w.group} · ${w.name === 'win5h' ? '5 saatlik' : 'haftalık'}`, w.percent)); }
      if (a.h5 == null && a.week == null && !(a.windows || []).length) { body.append(el('p', 'quiet', 'Kullanımı henüz söylenmedi: bu hesapla bir tur bitince görünür.')); }
      // Past a share of its limit (srgfc4's `quotaWarn`, said by the pane): under its bars.
      if (a.quotaWarn) { const w = el('p', `fa-ac-warn${a.quotaNear ? ' hi' : ''}`, a.quotaWarn); w.setAttribute('role', 'status'); body.append(w); }
    }
    const foot = removeFoot(a, name, view, post);
    c.append(body);
    if (foot) { c.append(foot); }
    return c;
  }

  /** "Hesap ekle": a dashed tile, or the box that asks the new account's name. */
  function addTile(view, post) {
    if (!open) {
      const t = button('fa-ac-add', '', () => { open = true; draft = ''; FS.redraw(); });
      t.append(icon('plus', 18), el('b', null, 'Hesap ekle'), el('span', 'tool', 'Claude Code'));
      return t;
    }
    const box = el('form', 'fa-ac-add fa-ac-form');
    box.setAttribute('aria-label', 'Hesap ekle');
    const id = 'fa-ac-name';
    const label = el('label', null, 'Hesabın adı');
    label.htmlFor = id;
    const input = el('input');
    input.id = id;
    input.type = 'text';
    input.maxLength = 80;
    input.autocomplete = 'off';
    input.placeholder = 'Örneğin İş';
    input.value = draft;
    input.disabled = !!view.adding;
    input.addEventListener('input', () => { draft = input.value; go.disabled = !draft.trim() || !!view.adding; });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); open = false; FS.redraw(); }
    });
    const help = el('p', 'quiet', 'Kendi klasörüyle yeni bir Claude hesabı açılır; girişi bir terminalde yaparsın.');
    const go = el('button', 'fa-ac-go', view.adding ? 'Ekleniyor…' : 'Ekle');
    go.type = 'submit';
    go.disabled = !draft.trim() || !!view.adding;
    const no = button('fa-ac-no', 'Vazgeç', () => { open = false; FS.redraw(); });
    const acts = el('div', 'acts');
    acts.append(no, go);
    box.append(label, input, help);
    if (view.error) {
      const err = el('p', 'err', view.error);
      err.setAttribute('role', 'alert');
      box.append(err);
    }
    box.append(acts);
    box.addEventListener('submit', (e) => {
      e.preventDefault();
      const name = draft.trim();
      if (name && !view.adding) { post({ op: 'accountAdd', label: name }); }
    });
    // Back in the box after a redraw (the pane's answer redraws the view).
    setTimeout(() => { if (open && !input.disabled && document.activeElement !== input) { input.focus(); } }, 0);
    return box;
  }

  function screen(accounts, view, post) {
    view = view || {};
    const all = (Array.isArray(accounts) ? accounts : []).filter((a) => a && a.id);
    // Added: the box closes, and the new card says so.
    if (view.added && view.added !== lastAdded) { lastAdded = view.added; open = false; draft = ''; }
    // Removed: the question closes, and the view says where its folder went.
    if (view.removed && view.removed !== lastRemoved) { lastRemoved = view.removed; asking = null; }
    if (asking && !all.some((a) => a.id === asking)) { asking = null; }
    const col = el('section', 'panel fa-ac');
    col.setAttribute('aria-label', 'Hesaplar');
    const bar = el('div', 'fa-ac-bar');
    const off = all.filter((a) => a.read && a.signedIn === false).length;
    bar.append(el('h1', null, 'Hesaplar'), el('span', 'meta ell', [`${all.length} hesap`, off ? `${off} oturumu kapalı` : null].filter(Boolean).join(' · ')));
    col.append(bar);
    if (view.removed) {
      const gone = view.removed === lastRemoved && askedName ? askedName : view.removed;
      const note = el('p', 'fa-ac-note', view.trash
        ? `${gone} kaldırıldı. Klasörü Faustian'ın veri klasöründe ${view.trash} altında; oradan geri alabilirsin.`
        : `${gone} kaldırıldı.`);
      note.setAttribute('role', 'status');
      col.append(note);
    }
    const grid = el('div', 'fa-ac-grid');
    for (const a of all) { grid.append(card(a, a.id === view.added, view, post)); }
    grid.append(addTile(view, post));
    const scroll = el('div', 'fa-ac-scroll');
    scroll.append(grid);
    col.append(scroll);
    return col;
  }

  /** What the view draws from besides the pane's data: it is drawn again when this changes. */
  const key = () => JSON.stringify([open, asking]);

  window.FaustianAccounts = { screen, key };
})();
