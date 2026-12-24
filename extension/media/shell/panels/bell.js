// The bell's notification centre, as drawn in docs/plans/redesign/15-bildirimler.html: what waits
// for you, problems, and what finished today; answer from the row, mark all read, mute for a while.
// The extension (shell/panels/bell.js) makes the list; buttons send back their ref only.
(function () {
  'use strict';
  const S = window.FaustianShell;
  const { el, svg } = S;
  const NAME = 'bell';
  const post = (msg) => S.postPanel(NAME, msg);
  const stroke = { viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' };
  const ICONS = {
    moon: () => [svg('path', { d: 'M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z' })],
    eye: () => [svg('path', { d: 'M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z' }), svg('circle', { cx: 12, cy: 12, r: 3 })],
    gauge: () => [svg('path', { d: 'M4 17a8 8 0 1 1 16 0' }), svg('path', { d: 'M12 17l4-5' })],
    check: () => [svg('polyline', { points: '5 12 10 17 19 7' })],
    clock: () => [svg('circle', { cx: 12, cy: 12, r: 9 }), svg('polyline', { points: '12 7 12 12 15 14' })],
    info: () => [svg('circle', { cx: 12, cy: 12, r: 9 }), svg('line', { x1: 12, y1: 11, x2: 12, y2: 16 }), svg('line', { x1: 12, y1: 8, x2: 12.01, y2: 8 })],
  };
  const icon = (name) => svg('svg', stroke, ICONS[name]());

  const TABS = [['all', 'Hepsi'], ['wait', 'Seni bekleyen'], ['done', 'Bitti'], ['error', 'Hata'], ['limit', 'Limit']];
  const inTab = (it, tab) => tab === 'all' || (tab === 'wait' ? it.group === 'wait' : tab === 'done' ? it.kind === 'done' : tab === 'error' ? it.kind === 'error' || (it.kind === 'notice' && it.level === 'error') : it.kind === tab);
  let tab = 'all';
  let menu = false;
  let showAllDone = false;
  /** The project the list is narrowed to ('' for all), and whether its menu is open. */
  let project = '';
  let projectMenu = false;
  /** The row whose "…" menu is open (its menu ref). */
  let rowMenu = null;

  function ago(ms) {
    if (!ms) { return ''; }
    const m = Math.max(0, Math.round((Date.now() - ms) / 60000));
    return m < 1 ? 'şimdi' : m < 60 ? `${m} dk` : m < 1440 ? `${Math.round(m / 60)} sa` : `${Math.round(m / 1440)} gün`;
  }

  /** The actions clicked a moment ago (ref -> when): drawn as busy until the list answers or this long passes. */
  const BUSY_MS = 2500;
  const busy = new Map();
  let busyTimer = null;
  const isBusy = (ref) => busy.has(ref) && Date.now() - busy.get(ref) < BUSY_MS;
  function act(ref) {
    if (isBusy(ref)) { return; }
    busy.set(ref, Date.now());
    post({ op: 'act', ref });
    if (last) { draw(last); }
    clearTimeout(busyTimer);
    busyTimer = setTimeout(() => { for (const [r, at] of busy) { if (Date.now() - at >= BUSY_MS) { busy.delete(r); } } if (last && shownRoot && shownRoot.isConnected) { if (held) { waiting = last; } else { draw(last); } } }, BUSY_MS + 50);
  }

  function buttons(acts) {
    const box = el('div', 'n-acts');
    for (const a of acts || []) {
      const on = isBusy(a.ref);
      const b = el('button', `btn sm${a.primary ? ' primary' : ''}${a.ghost ? ' ghost' : ''}${on ? ' busy' : ''}`, a.label);
      b.type = 'button';
      if (on) { b.disabled = true; b.setAttribute('aria-busy', 'true'); }
      b.addEventListener('click', (e) => { e.stopPropagation(); act(a.ref); });
      box.append(b);
    }
    return box;
  }

  const LT = { perm: 'p', question: 'p', review: 'r', limit: 'l', error: 'e', job: 'p', done: 'd', notice: 'p', update: 'p' };
  const LEFT = { perm: 'perm', question: 'perm', review: 'rev', error: 'errr', limit: 'lim', job: 'perm', notice: 'perm', update: 'perm' };

  function row(it) {
    const r = el('div', `n-it ${LEFT[it.kind] || ''}${it.unread ? ' unread' : ''}`);
    let lead;
    if (it.av) { lead = S.av(it.av); lead.classList.add('sm'); }
    else if (it.kind === 'notice' || it.kind === 'question' || it.kind === 'update') { lead = el('div', `n-ic ${it.level === 'error' ? 'n-er' : it.level === 'warning' ? 'n-jb' : 'n-vi'}`); lead.append(icon('info')); }
    else { lead = el('div', `n-ic ${it.kind === 'review' ? 'n-vi' : it.kind === 'limit' ? 'n-lim' : it.kind === 'job' ? 'n-jb' : 'n-er'}`); lead.append(icon(it.kind === 'review' ? 'eye' : it.kind === 'limit' ? 'gauge' : 'clock')); }
    const body = el('div', 'n-main');
    const h = el('div', 'h');
    h.append(el('b', null, it.title), el('span', `n-lt ${(it.kind === 'notice' || it.kind === 'update') && it.level === 'error' ? 'e' : LT[it.kind] || 'p'}`, it.tag || ''));
    if (it.meta) { h.append(el('span', 'ell', it.meta)); }
    h.append(el('span', 'tm', ago(it.time)), dots(it));
    body.append(h, el('div', 'w', it.what || ''));
    if (it.box) { const b = el('div', 'n-box'); b.append(el('span', 'p', '$'), document.createTextNode(it.box)); body.append(b); }
    if (it.bars && it.bars.length) {
      const m = el('div', 'n-meter');
      for (const w of it.bars) {
        const bar = el('div', 'bar');
        const i = el('i');
        i.style.width = `${w.percent}%`;
        // A download's bar fills to done; a limit's full bar is a problem.
        i.style.background = it.kind === 'update' ? 'var(--ember)' : w.percent >= 100 ? 'var(--err)' : 'var(--a-pink)';
        bar.append(i);
        m.append(el('span', null, w.name), bar);
      }
      body.append(m);
    }
    if (it.acts && it.acts.length) { body.append(buttons(it.acts)); }
    r.append(lead, body);
    return r;
  }

  function doneStack(list) {
    const box = el('div', 'n-stack');
    const shown = showAllDone ? list : list.slice(0, 4);
    for (const it of shown) {
      const r = el('div', 'n-srow');
      const ic = el('div', 'n-ic n-ok sm');
      ic.append(icon('check'));
      const mid = el('div', 'n-sm');
      const t = el('div');
      t.append(el('b', null, it.title), el('span', 'faint', ` · ${it.meta}`));
      if (rowMenu === it.menu) { r.classList.add('menu-on'); }
      mid.append(t, el('div', 's', it.what || ''));
      const right = el('div', 't');
      if (it.count > 1) { right.append(el('span', 'n-x', `×${it.count}`)); }
      right.append(document.createTextNode(S.hhmm(it.time)), dots(it));
      if (it.acts && it.acts.length) {
        r.classList.add('go');
        r.title = it.acts[0].label;
        if (isBusy(it.acts[0].ref)) { r.classList.add('busy'); }
        r.addEventListener('click', () => act(it.acts[0].ref));
      }
      r.append(ic, mid, right);
      box.append(r);
    }
    if (list.length > shown.length) {
      const more = el('button', 'n-more');
      more.type = 'button';
      const names = list.slice(shown.length, shown.length + 3).map((x) => x.title).join(', ');
      more.append(el('span', 'ell', `+ ${list.length - shown.length} bitti daha · ${names}`), el('span', null, 'Hepsi ▾'));
      more.addEventListener('click', () => { showAllDone = true; draw(last); });
      box.append(more);
    }
    return box;
  }

  /** A row's "…": what can be quieted from it. */
  function dots(it) {
    const b = el('button', `n-dots${rowMenu === it.menu ? ' on' : ''}`, '…');
    b.type = 'button';
    b.title = 'Sessize al';
    b.setAttribute('aria-label', `${it.title}: sessize al`);
    b.addEventListener('click', (e) => { e.stopPropagation(); rowMenu = rowMenu === it.menu ? null : it.menu; menu = false; projectMenu = false; draw(last); });
    if (rowMenu !== it.menu) { return b; }
    const wrap = el('span', 'n-dw');
    const m = el('div', 'n-menu n-rmenu');
    const item = (label, k, what) => {
      const a = el('button', 'n-mi');
      a.type = 'button';
      a.append(document.createTextNode(label));
      if (k) { a.append(el('span', 'k', k)); }
      a.addEventListener('click', (e) => { e.stopPropagation(); rowMenu = null; post({ op: 'quiet', ref: it.menu, what }); });
      return a;
    };
    if (it.av) { m.append(item(`${it.av.name || it.title} ajanını sessize al`, 'bitince sorma', 'chat')); }
    if (it.project) { m.append(item(`${it.project}'i 1 saat sessize al`, '', 'project')); }
    m.append(item('Bitti bildirimlerini kapat', '', 'done'), item('Yalnız hata olunca haber ver', '', 'errors'));
    wrap.append(b, m);
    return wrap;
  }

  function group(title) {
    const g = el('div', 'n-grp');
    g.append(document.createTextNode(title), el('span', 'grow'));
    return g;
  }

  function muteMenu(d) {
    const m = el('div', 'n-menu');
    const item = (label, k, f) => { const a = el('button', 'n-mi'); a.type = 'button'; a.append(document.createTextNode(label)); if (k) { a.append(el('span', 'k', k)); } a.addEventListener('click', (e) => { e.stopPropagation(); menu = false; post({ op: 'mute', for: f }); }); return a; };
    m.append(item('1 saat sessize al', 'zil sayısı gizlenir', 60), item('Yarın sabaha kadar', '08:00', 'tomorrow'));
    if (d.muted) { m.append(el('hr'), item('Sessizliği kaldır', '', 0)); }
    return m;
  }

  // A list that arrives while the pointer is down waits for the release: replacing the pressed
  // element would lose the click, and with many agents at work a new list comes every moment.
  let held = false;
  let waiting = null;
  const listen = (type, f) => { if (typeof window.addEventListener === 'function') { window.addEventListener(type, f, true); } };
  listen('pointerdown', (e) => { if (e.button === 0 && shownRoot && shownRoot.isConnected && shownRoot.contains(e.target)) { held = true; } });
  const release = () => {
    if (!held) { return; }
    // After the click that follows this release.
    setTimeout(() => { held = false; const d = waiting; waiting = null; if (d && shownRoot && shownRoot.isConnected) { draw(d); } }, 0);
  };
  listen('pointerup', release);
  listen('pointercancel', release);
  // A release the page never sees (a menu, another window taking the pointer) must not park the list.
  listen('blur', release);
  listen('contextmenu', release);

  let last = null;
  function draw(d) {
    last = d;
    const root = el('div', 'n-root');
    const scrim = el('div', 'n-scrim');
    scrim.addEventListener('mousedown', () => S.closePanel());
    const pop = el('div', 'n-pop');
    pop.setAttribute('role', 'dialog');
    pop.setAttribute('aria-label', 'Bildirimler');
    pop.addEventListener('click', () => { if (menu || rowMenu || projectMenu) { menu = false; rowMenu = null; projectMenu = false; draw(last); } });
    const projects = [...new Set((d.items || []).map((x) => x.project).filter(Boolean))].sort((a, b) => a.localeCompare(b, 'tr'));
    if (project && !projects.includes(project)) { project = ''; }
    const items = (d.items || []).filter((x) => !project || x.project === project);
    // Header
    const hd = el('div', 'n-hd');
    const h2 = el('h2');
    const title = el('span', 'grow');
    title.append(document.createTextNode('Bildirimler '), el('span', 'c', d.muted ? `· sessizde, ${S.hhmm(d.muted)}'e kadar` : `· ${d.unread} okunmamış`));
    const mute = el('button', 'n-mute');
    mute.type = 'button';
    mute.append(icon('moon'), document.createTextNode(d.muted ? 'Sessizde ▾' : 'Sessize al ▾'));
    mute.addEventListener('click', (e) => { e.stopPropagation(); menu = !menu; draw(last); });
    const read = el('button', 'btn sm ghost', 'Hepsini okundu say');
    read.type = 'button';
    read.addEventListener('click', () => post({ op: 'read' }));
    h2.append(title, mute, read);
    const tabs = el('div', 'n-tabs');
    for (const [key, label] of TABS) {
      const n = items.filter((x) => inTab(x, key)).length;
      const a = el('button', `n-tab${tab === key ? ' on' : ''}`);
      a.type = 'button';
      a.append(document.createTextNode(label), el('em', null, n));
      a.addEventListener('click', () => { tab = key; draw(last); });
      tabs.append(a);
    }
    const pf = el('button', `n-pf${project ? ' on' : ''}`);
    pf.type = 'button';
    pf.append(document.createTextNode(project ? `${project} ▾` : 'Projeye göre ▾'));
    pf.disabled = !projects.length;
    pf.title = projects.length ? 'Yalnız bir projenin bildirimleri' : 'Bildirimlerde proje yok';
    pf.addEventListener('click', (e) => { e.stopPropagation(); projectMenu = !projectMenu; menu = false; rowMenu = null; draw(last); });
    const pfw = el('span', 'n-pfw');
    pfw.append(pf);
    if (projectMenu) {
      const m = el('div', 'n-menu n-pmenu');
      for (const [label, value] of [['Bütün projeler', ''], ...projects.map((p) => [p, p])]) {
        const a = el('button', `n-mi${project === value ? ' on' : ''}`, label);
        a.type = 'button';
        a.addEventListener('click', (e) => { e.stopPropagation(); project = value; projectMenu = false; draw(last); });
        m.append(a);
      }
      pfw.append(m);
    }
    tabs.append(el('span', 'grow'), pfw);
    hd.append(h2, tabs);
    // Body
    const body = el('div', 'n-body');
    const shown = items.filter((x) => inTab(x, tab));
    const waits = shown.filter((x) => x.group === 'wait');
    const problems = shown.filter((x) => x.group === 'problem');
    const done = shown.filter((x) => x.group === 'done');
    if (waits.length) { body.append(group('Seni bekliyor'), ...waits.map(row)); }
    if (problems.length) { body.append(group('Sorunlar'), ...problems.map(row)); }
    if (done.length) { body.append(group('Bitti · bugün'), doneStack(done)); }
    if (!shown.length) { body.append(el('div', 'n-empty', tab === 'all' && !project ? 'Bildirim yok. Bir ajan izin isteyince, bir hesap dolunca ya da bir iş bitince burada görünür.' : 'Bu başlıkta bildirim yok.')); }
    if (d.rules && d.rules.length) {
      const q = el('div', 'n-quiet');
      q.append(icon('moon'), el('span', 'grow ell', `${d.rules.join(' · ')}${d.hidden ? ` · ${d.hidden} bildirim gizlendi` : ''}`));
      const undo = el('button', 'btn sm ghost', 'Geri al');
      undo.type = 'button';
      undo.addEventListener('click', (e) => { e.stopPropagation(); post({ op: 'unquiet' }); });
      q.append(undo);
      body.append(q);
    }
    // Footer
    const ft = el('div', 'n-ft');
    const tg = el('button', `s-tg${d.phone ? ' on' : ''}`);
    tg.type = 'button';
    tg.setAttribute('role', 'switch');
    tg.setAttribute('aria-checked', d.phone ? 'true' : 'false');
    tg.addEventListener('click', (e) => { e.stopPropagation(); post({ op: 'phone', on: !d.phone }); });
    // Faustian sends nothing to the phone yet: the choice is kept for when it does, and the row says so.
    const lab = el('span', 'grow ell');
    lab.append(document.createTextNode('İzin ve hatalar telefona da gitsin'), el('span', 'faint', ' · henüz gönderilmiyor, seçimin saklanır'));
    lab.title = 'Telefona bildirim henüz gönderilmiyor; seçimin saklanır, gelince buna göre çalışır.';
    lab.addEventListener('click', () => tg.click());
    ft.append(tg, lab);
    const set = el('button', 'n-link', 'Bildirim ayarları →');
    set.type = 'button';
    set.addEventListener('click', () => post({ op: 'settings' }));
    ft.append(set);
    pop.append(hd, body, ft);
    if (menu) { pop.append(muteMenu(d)); }
    root.append(scrim, pop);
    if (shownRoot && shownRoot.isConnected) { const scroll = shownRoot.querySelector('.n-body'); const top = scroll ? scroll.scrollTop : 0; shownRoot.replaceWith(root); body.scrollTop = top; }
    shownRoot = root;
    return root;
  }
  let shownRoot = null;

  S.registerPanel(NAME, {
    kind: 'overlay',
    draw(d) { held = false; waiting = null; busy.clear(); tab = 'all'; menu = false; showAllDone = false; project = ''; projectMenu = false; rowMenu = null; shownRoot = null; return draw(d); },
    update(d) {
      if (!shownRoot || !shownRoot.isConnected) { return false; }
      // The list answered: a busy action whose row is gone or whose list is new is done.
      const refs = new Set((d.items || []).flatMap((x) => (x.acts || []).map((a) => a.ref)));
      for (const r of [...busy.keys()]) { if (!refs.has(r)) { busy.delete(r); } }
      if (held) { waiting = d; last = d; return true; }
      draw(d);
      return true;
    },
  });
})();
