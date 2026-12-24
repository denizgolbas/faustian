// Hesaplar, as drawn in docs/plans/redesign/8-hesaplar.html: when the weekly window fills at this
// pace, the accounts with their windows in columns by account group (dragged from one to another),
// adding an account, the group's rules with the order its accounts are tried in, the models it
// used, and the accounts' colours. Data from shell/panels/accounts.js.
(function () {
  'use strict';
  const S = window.FaustianShell;
  const { el, svg } = S;
  const NAME = 'accounts';
  const post = (msg) => S.postPanel(NAME, msg);
  const DAYS = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];
  const DAYS_LONG = ['Pazar', 'Pazartesi', 'Salı', 'Çarşamba', 'Perşembe', 'Cuma', 'Cumartesi'];
  const DAY = 86400000;
  const GROUP_TONES = ['--a-blue', '--a-pink', '--a-teal', '--a-violet', '--a-amber', '--a-lime'];

  const when = (ms, now) => { const d = new Date(ms); return d.toDateString() === new Date(now).toDateString() ? S.hhmm(ms) : `${DAYS[d.getDay()]} ${S.hhmm(ms)}`; };
  const whenLong = (ms, now) => { const d = new Date(ms); return d.toDateString() === new Date(now).toDateString() ? `bugün ${S.hhmm(ms)}` : `${DAYS_LONG[d.getDay()]} ${S.hhmm(ms)}`; };
  const left = (ms, now) => { const m = Math.max(0, Math.round((ms - now) / 60000)); return m < 60 ? `${m} dk` : m < 1440 ? `${Math.floor(m / 60)} sa ${m % 60} dk` : null; };
  const btn = (text, cls, fn) => { const b = el('button', `btn sm ${cls || ''}`.trim(), text); b.type = 'button'; b.addEventListener('click', fn); return b; };

  function chip(parts, dot, warn) {
    const c = el('span', `chip${warn ? ' a-warn' : ''}`);
    if (dot) { c.append(el('span', `dot ${dot}`)); }
    for (const p of parts) { c.append(typeof p === 'number' ? el('b', null, p) : document.createTextNode(p)); }
    return c;
  }

  // --- "Bu hızla ne zaman dolar" ---------------------------------------------------------------
  function forecast(d) {
    const box = el('div', 'a-fc');
    const head = el('div', 'row');
    const lg = el('span', 'a-lg');
    for (const l of d.lines) { const s = el('span'); const i = el('i'); i.style.background = l.color || 'var(--a-violet)'; s.append(i, document.createTextNode(l.name)); lg.append(s); }
    head.append(el('b', 'a-fct', 'Bu hızla ne zaman dolar'), el('span', 'faint a-fcs', '· haftalık pencere, bu haftaki ortalama hıza göre'), el('span', 'grow'), lg);
    box.append(head);
    if (!d.lines.length) {
      box.append(el('div', 'a-fcempty', 'Haftalık penceresi okunan bir hesap yok. Okunabilen hesaplar (Claude, Codex, Antigravity) oturum açınca burada çizilir.'));
      return box;
    }
    const now = d.now;
    const x0 = now - 3.2 * DAY;
    const x1 = now + 3.8 * DAY;
    const W = 1000; const L = 34; const top = 12; const bottom = 112;
    const X = (t) => L + ((Math.max(x0, Math.min(x1, t)) - x0) / (x1 - x0)) * (W - L);
    const Y = (p) => bottom - (Math.max(0, Math.min(100, p)) / 100) * (bottom - top);
    const kids = [];
    for (const y of [top, (top + bottom) / 2, bottom]) { kids.push(svg('line', { x1: L, y1: y, x2: W, y2: y, class: 'a-grid' })); }
    kids.push(svg('text', { x: 0, y: 15, class: 'a-ax' }, [document.createTextNode('%100')]), svg('text', { x: 6, y: 65, class: 'a-ax' }, [document.createTextNode('%50')]), svg('text', { x: 12, y: 115, class: 'a-ax' }, [document.createTextNode('%0')]));
    kids.push(svg('line', { x1: L, y1: top, x2: W, y2: top, class: 'a-full' }));
    const notes = [];
    for (const l of d.lines) {
      const color = l.color || 'var(--a-violet)';
      const style = `stroke:${color}`;
      // What has been used: a straight line from the window's start, as only its average is known.
      const solid = [[l.start, 0], [now, l.percent]];
      if (l.start < x0) { const p = (l.percent * (x0 - l.start)) / (now - l.start); solid[0] = [x0, p]; }
      kids.push(svg('polyline', { points: solid.map(([t, p]) => `${X(t)},${Y(p)}`).join(' '), fill: 'none', style, 'stroke-width': 2.2 }));
      if (l.full) {
        kids.push(svg('polyline', { points: `${X(now)},${Y(100)} ${X(l.resetsAt)},${Y(100)}`, fill: 'none', style, 'stroke-width': 2, 'stroke-dasharray': '5 5' }));
        if (l.resetsAt < x1) { kids.push(svg('polyline', { points: `${X(l.resetsAt)},${Y(0)} ${X(x1)},${Y(0)}`, fill: 'none', style, 'stroke-width': 2, 'stroke-dasharray': '5 5', opacity: 0.7 })); }
        notes.push({ x: X(l.resetsAt), y: Y(100), text: `${when(l.resetsAt, now)} açılır`, color });
      } else if (l.fillsAt) {
        kids.push(svg('polyline', { points: `${X(now)},${Y(l.percent)} ${X(l.fillsAt)},${Y(100)}`, fill: 'none', style, 'stroke-width': 2, 'stroke-dasharray': '5 5' }));
        if (l.fillsAt < x1) { kids.push(svg('circle', { cx: X(l.fillsAt), cy: Y(100), r: 4.5, style: `fill:${color}` })); }
        notes.push({ x: X(l.fillsAt), y: Y(100), text: `${DAYS_LONG[new Date(l.fillsAt).getDay()]} ~${S.hhmm(Math.round(l.fillsAt / 1800000) * 1800000)}'te dolar`, color });
      } else {
        kids.push(svg('polyline', { points: `${X(now)},${Y(l.percent)} ${X(l.resetsAt)},${Y(l.endPercent)}`, fill: 'none', style, 'stroke-width': 2, 'stroke-dasharray': '5 5' }));
      }
    }
    kids.push(svg('line', { x1: X(now), y1: 4, x2: X(now), y2: 118, class: 'a-now' }), svg('text', { x: X(now) + 6, y: 126, class: 'a-nowt' }, [document.createTextNode('şimdi')]));
    // The notes, one under the other where they would cover each other.
    notes.sort((a, b) => a.x - b.x).forEach((n, i) => {
      const w = Math.max(110, n.text.length * 6.6 + 20);
      const x = Math.max(L + 4, Math.min(W - w - 4, n.x - w - 16));
      const y = 22 + (i % 3) * 30;
      kids.push(svg('rect', { x, y, width: w, height: 22, rx: 6, class: 'a-note', style: `stroke:${n.color}` }), svg('text', { x: x + 10, y: y + 15, class: 'a-notet' }, [document.createTextNode(n.text)]));
    });
    box.append(svg('svg', { viewBox: '0 0 1000 132', preserveAspectRatio: 'none', class: 'a-chart' }, kids));
    const ticks = el('div', 'a-ticks');
    for (let t = x0 + DAY / 2; t < x1; t += DAY) { ticks.append(el('span', null, DAYS[new Date(t).getDay()])); }
    box.append(ticks);
    return box;
  }

  // --- the accounts ------------------------------------------------------------------------------
  function account(a, now, moveTo) {
    const card = el('div', `a-ac${a.full ? ' full' : ''}${a.signedIn ? '' : ' out'}`);
    if (a.color) { card.style.setProperty('--c', a.color); }
    const lg = el('div', 'a-lg2');
    // A router tool (OpenCode) with a default model shows that model's vendor, with the tool's small mark.
    if (a.logo && a.logo !== a.tool) {
      const mark = S.logo(a.tool); mark.classList.add('a-via'); mark.title = a.toolName;
      lg.append(S.logo(a.logo), mark);
    } else { lg.append(S.logo(a.tool)); }
    const mid = el('div', 'a-mid');
    const n = el('div', 'n', `${a.toolName} · ${a.label}`);
    if (a.full) { n.append(el('span', 'tag a-err', 'LİMİTTE')); }
    if (!a.signedIn) { n.append(el('span', 'tag idle', 'OTURUM YOK')); }
    // The plan, the models it used and what is known of its usage, one after the other with " · " between.
    const plan = el('div', 'p');
    const part = (node) => { if (plan.childNodes.length) { plan.append(document.createTextNode(' · ')); } plan.append(node); };
    if (a.plan) { part(el('b', null, a.plan)); }
    if (a.signedIn && a.models && a.models.length) { part(document.createTextNode(a.models.slice(0, 2).join(', '))); }
    if (!a.signedIn) { part(document.createTextNode('Giriş yapınca kullanımı burada görünür')); }
    // A zero balance is said as it is, with what still works: never as a limit.
    else if (a.noCredit && a.balance) { part(el('span', 'a-bal', a.balance)); }
    else if (!a.windows.length) { part(document.createTextNode('kullanımı okunamıyor')); }
    mid.append(n, plan);
    // Usage that cannot be read still has its row, with "—" where the percentage would be.
    // Each limit: its name, percentage and reset on a line of their own, the bar full width below;
    // a long name wraps instead of being cut ("Haftalık · Fable — %9 · yenilenme Cumartesi 16:00").
    const limit = (name, value, full, bar) => {
      const row = el('div', 'a-win');
      const head = el('div', 'a-wh');
      head.append(el('span', 'l', name), el('span', `r${full ? ' full' : ''}`, value));
      row.append(head, bar);
      return row;
    };
    if (a.signedIn && !a.windows.length && !a.noCredit) { mid.append(limit('Kullanım', '—', false, el('span', 'bar none'))); }
    for (const w of a.windows) {
      const bar = el('span', 'bar');
      const i = el('i');
      i.style.width = `${w.percent}%`;
      i.style.background = w.percent >= 100 ? 'var(--err)' : (a.color || 'var(--a-violet)');
      bar.append(i);
      const soon = !w.resetsAt ? '' : (w.percent >= 100 || /saat/.test(w.name)) && left(w.resetsAt, now) ? `${left(w.resetsAt, now)} sonra yenilenir` : `yenilenme ${whenLong(w.resetsAt, now)}`;
      mid.append(limit(w.name, soon ? `%${w.percent} · ${soon}` : `%${w.percent}`, w.percent >= 100, bar));
    }
    if (a.defaultModel) { mid.append(el('div', 'a-dm', `Yeni sohbetler: ${a.defaultModel}`)); }
    const ags = el('div', 'a-ags');
    if (a.agents.length) {
      for (const g of a.agents.slice(0, 5)) { const x = el('div', 'av xs', S.initials(g.name)); if (a.color) { x.style.setProperty('--c', a.color); } x.title = g.name; ags.append(x); }
      ags.append(el('span', 'a-agn', a.full ? `${a.agents.length} ajan bekliyor · açılınca kaldıkları yerden sürer` : `${a.agents.length} ajan`));
      mid.append(ags);
    } else if (a.signedIn) { ags.append(el('span', null, 'Ajan yok')); mid.append(ags); }
    const side = el('div', 'side');
    if (a.isDefault && a.signedIn) { side.append(el('span', 'tag ember', 'VARSAYILAN')); }
    if (a.emptiest) { side.append(el('span', 'tag run', 'EN BOŞ')); }
    // A loose account offers the groups in use (at most three) to go to.
    for (const g of (moveTo || []).slice(0, 3)) {
      const b = el('button', 'a-mv', `→ ${g.name.toLocaleUpperCase('tr')}`);
      b.type = 'button';
      b.title = `${g.name} grubuna taşı`;
      b.addEventListener('click', () => post({ op: 'group', id: a.id, group: g.name }));
      side.append(b);
    }
    if (!a.signedIn) { side.append(btn('Giriş yap', '', () => post({ op: 'signIn', id: a.id }))); }
    else if (!a.full) { side.append(btn('Ajan başlat', '', () => post({ op: 'start', id: a.id }))); }
    // Renaming and removing, as on the classic Accounts list; the editor asks for the name and to confirm.
    const more = el('div', 'a-acts');
    const rename = btn('Adını değiştir', 'ghost', () => post({ op: 'rename', id: a.id }));
    rename.title = `${a.toolName} · ${a.label} hesabının adını değiştir`;
    const remove = btn('Kaldır', 'ghost', () => post({ op: 'remove', id: a.id }));
    remove.title = `${a.toolName} · ${a.label} hesabını listeden kaldır`;
    // The model its new chats start on (accounts.json defaultModel); an agent's start_agent may still pick another.
    const model = btn('Varsayılan model', 'ghost', () => post({ op: 'defaultModel', id: a.id }));
    model.title = `${a.toolName} · ${a.label} hesabının yeni sohbetlerinin başlayacağı model`;
    more.append(model, rename, remove);
    side.append(more);
    card.append(lg, mid, side);
    return card;
  }

  /** The group whose rules the right column shows (its key); the first group until one is clicked. */
  let sel = null;
  /** The account being dragged. */
  let dragged = null;

  /** Where an account can be dropped: `group` is a group's name, '' for none, null for a new one. */
  function dropZone(node, group) {
    node.addEventListener('dragover', (e) => { if (dragged) { e.preventDefault(); node.classList.add('over'); } });
    node.addEventListener('dragleave', () => node.classList.remove('over'));
    node.addEventListener('drop', (e) => {
      e.preventDefault();
      node.classList.remove('over');
      if (!dragged) { return; }
      post(group === null ? { op: 'newGroup', id: dragged } : { op: 'group', id: dragged, group });
      dragged = null;
    });
  }

  function draggable(card, a) {
    card.draggable = true;
    card.addEventListener('dragstart', (e) => { dragged = a.id; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', a.label); card.classList.add('drag'); });
    card.addEventListener('dragend', () => { dragged = null; card.classList.remove('drag'); });
  }

  function groups(d) {
    const box = el('div', 'a-groups');
    if (!d.groups.length && !d.loose.length) { box.append(el('div', 'empty', 'Hesap yok. Sağdan bir araç seçip hesap ekle.')); return box; }
    d.groups.forEach((g, i) => {
      const grp = el('div', `a-grp${sel === g.key ? ' sel' : ''}`);
      grp.style.setProperty('--g', `var(${GROUP_TONES[i % GROUP_TONES.length]})`);
      const gh = el('button', 'a-gh');
      gh.type = 'button';
      gh.title = 'Bu grubun kurallarını sağda göster';
      gh.append(el('span', 'a-gt', g.name.toLocaleUpperCase('tr')), el('b', 'grow', g.name), el('span', 's', `${g.accounts.length} hesap · ${g.agents} ajan`));
      gh.addEventListener('click', () => { sel = g.key; S.redraw(); });
      grp.append(gh);
      for (const a of g.accounts) { const cd = account(a, d.now); draggable(cd, a); grp.append(cd); }
      const drop = el('div', 'a-drop', 'Gruba taşımak için bir hesabı buraya sürükle');
      dropZone(drop, g.name);
      grp.append(drop);
      box.append(grp);
    });
    // Always there once groups are: dropped here, an account leaves its group.
    if (d.loose.length || d.groups.length) {
      const grp = el('div', 'a-grp loose');
      const gh = el('div', 'a-gh');
      gh.append(el('span', 'a-gt', 'GRUPSUZ'), el('b', 'grow', 'Grubu olmayan hesaplar'), el('span', 's', `${d.loose.length} hesap`));
      grp.append(gh);
      for (const a of d.loose) {
        const cd = account(a, d.now, d.groups);
        cd.classList.add('a-ung');
        draggable(cd, a);
        grp.append(cd);
      }
      grp.append(el('div', 'a-hint', !d.loose.length ? 'Bir hesabı gruptan çıkarmak için buraya sürükle.' : d.groups.length ? 'Grupsuz hesaplar kendi aralarında bir gruptur. Bir gruba sürükle ya da sağ üstteki adını seç.' : 'Henüz grup yok: hepsi tek grup gibi çalışır. Bir hesabı “Yeni grup”a sürükleyip ilk grubu kur.'));
      dropZone(grp, '');
      box.append(grp);
    }
    const fresh = el('button', 'a-drop a-new', '+ Yeni grup · bir hesabı buraya sürükle');
    fresh.type = 'button';
    fresh.title = 'Bir hesabı sürükleyip bırakınca grubun adını sorar';
    dropZone(fresh, null);
    box.append(fresh);
    return box;
  }

  // --- the right column ----------------------------------------------------------------------------
  function rules(d) {
    const g = d.groups.find((x) => x.key === sel) || d.groups[0];
    const blk = el('div', 'a-blk');
    if (!g) {
      blk.append(el('h3', null, 'Grupların kuralları'));
      blk.append(el('p', 'a-hint', 'Henüz grup yok. Bir hesabı “Yeni grup”a sürükleyince grubun kuralları burada görünür: ajanlar yalnız kendi gruplarının hesaplarıyla ajan başlatır, dolan hesabın işi aynı gruptaki sıradakine geçer.'));
      return [blk];
    }
    const h = el('h3');
    h.style.setProperty('--g', `var(${GROUP_TONES[d.groups.indexOf(g) % GROUP_TONES.length]})`);
    h.append(el('span', 'a-gt', g.name.toLocaleUpperCase('tr')), document.createTextNode(' grubunun kuralları'));
    const r1 = el('div', 'a-rule');
    const t1 = el('span');
    t1.append(document.createTextNode('Ajanlar yalnız '), el('b', null, 'bu gruptaki'), document.createTextNode(' hesaplarla ajan başlatır. Mesajlaşma her grupla serbest.'));
    r1.append(el('span', 'k', '1'), t1);
    const r2 = el('div', 'a-rule');
    const t2 = el('span');
    t2.append(document.createTextNode('Bir hesap dolarsa iş '), el('b', null, 'aynı gruptaki'), document.createTextNode(' sıradakine geçer; gruptan hiç çıkmaz.'));
    r2.append(el('span', 'k', '2'), t2);
    blk.append(h, r1, r2);
    const oh = el('div', 'a-oh');
    const tg = el('button', `s-tg${d.switchOnFull ? ' on' : ''}`);
    tg.type = 'button';
    tg.setAttribute('role', 'switch');
    tg.setAttribute('aria-checked', d.switchOnFull ? 'true' : 'false');
    tg.setAttribute('aria-label', 'Biri dolarsa aynı gruptaki sıradakine geçsin');
    tg.addEventListener('click', () => post({ op: 'switch', on: !d.switchOnFull }));
    oh.append(el('span', 'grow', 'Dolunca geçiş sırası'), tg);
    const ord = el('div', `a-ord${d.switchOnFull ? '' : ' off'}`);
    let from = null;
    g.order.forEach((a, i) => {
      const row = el('div', 'a-or');
      row.draggable = true;
      row.append(el('span', 'grip', '⠿'), el('span', 'i', i + 1), S.logo(a.tool), el('span', 'grow ell', a.name), el('span', `m${a.full ? ' full' : ''}`, a.full ? 'dolu' : !a.signedIn ? 'oturum yok' : a.model));
      row.addEventListener('dragstart', (e) => { from = i; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', a.name); });
      row.addEventListener('dragover', (e) => { if (from !== null) { e.preventDefault(); row.classList.add('over'); } });
      row.addEventListener('dragleave', () => row.classList.remove('over'));
      row.addEventListener('drop', (e) => {
        e.preventDefault();
        row.classList.remove('over');
        if (from === null || from === i) { return; }
        const ids = g.order.map((x) => x.id);
        const [moved] = ids.splice(from, 1);
        ids.splice(i, 0, moved);
        from = null;
        post({ op: 'order', group: g.name, ids });
      });
      ord.append(row);
    });
    const last = el('div', 'a-or end');
    last.append(el('span', 'grip', ''), el('span', 'i', '·'), el('span', 'grow', 'Hepsi doluysa bekle, sana sor'));
    ord.append(last);
    blk.append(oh, ord);
    const mdl = el('div', 'a-blk');
    mdl.append(el('h3', null, 'Bu grupta kullanılabilen modeller'));
    if (g.models.length) {
      const list = el('div', 'a-mdl');
      for (const m of g.models) { list.append(el('span', null, m)); }
      mdl.append(list, el('p', 'a-hint', 'Bu grubun hesaplarıyla çalışmış modeller, kullanım kaydından. Planlayıcı kadro kurarken bu gruptaki hesapların modellerinden seçer.'));
    } else {
      mdl.append(el('p', 'a-hint', 'Bu grubun hesaplarıyla henüz bir tur çalışılmadı; kullanılan modeller ilk turdan sonra burada görünür.'));
    }
    return [blk, mdl];
  }

  function right(d) {
    const rp = el('aside', 'panel a-rp');
    const add = el('div', 'a-blk');
    add.append(el('h3', null, 'Hesap ekle'));
    const tiles = el('div', 'a-add');
    for (const t of d.add) {
      const b = el('button', 'a-tile');
      b.type = 'button';
      b.append(S.logo(t.tool), el('span', null, t.name));
      b.addEventListener('click', () => post({ op: 'add', tool: t.tool }));
      tiles.append(b);
    }
    add.append(tiles, el('p', 'a-hint', 'Her hesap kendi klasöründe oturum açar; aynı araçtan istediğin kadar hesap olabilir.'));
    const colors = el('div', 'a-blk');
    colors.append(el('h3', null, 'Hesap renkleri'));
    for (const a of [...d.groups.flatMap((g) => g.accounts), ...d.loose]) {
      const row = el('div', 'a-color');
      const name = el('span', 'grow ell', `${a.toolName} · ${a.label}`);
      const sw = el('div', 'a-sw');
      for (const p of d.palette) {
        const s = el('button', `a-swb${a.color === p ? ' on' : ''}`);
        s.type = 'button';
        s.style.background = p;
        s.title = p;
        s.setAttribute('aria-label', `${a.label}: ${p}`);
        s.addEventListener('click', () => post({ op: 'color', id: a.id, color: p }));
        sw.append(s);
      }
      row.append(name, sw);
      colors.append(row);
    }
    colors.append(el('p', 'a-hint', 'Her hesabın rengi ajanların baş harflerinde, sekmelerde ve üst çubuktaki halkalarda aynıdır. Hangi işi hangi hesabın yaptığı her yerde bir bakışta görünür.'));
    const read = el('div', 'a-blk');
    read.append(el('h3', null, 'Kullanım'));
    const line = el('div', 'row a-read');
    line.append(el('span', 'grow faint', d.updated ? `Son okuma ${S.hhmm(d.updated)}` : 'Henüz okunmadı'), btn('Şimdi oku', '', () => post({ op: 'refresh' })));
    read.append(line, el('p', 'a-hint', 'Çubuklar hesabın tümünü gösterir: başka bir yerden kullanım da sayılır. Araçlar çok sık sorulunca bekletir; okuma birkaç dakikada bir yenilenir.'));
    rp.append(add, ...rules(d), colors, read);
    return rp;
  }

  function draw(d) {
    const main = el('div', 'a-main');
    const cen = el('section', 'panel a-cen');
    const ph = el('div', 'a-ph');
    const row = el('div', 'row');
    row.append(el('h1', 'grow', 'Hesaplar'), chip([d.counts.accounts, ' hesap · ', d.counts.groups, ' grup']), chip([d.counts.running, ' ajan çalışıyor'], 'run'));
    if (d.counts.full) { row.append(chip([d.counts.full, ' hesap limitte'], 'err', true)); }
    ph.append(row);
    cen.append(ph, forecast(d), groups(d));
    main.append(cen, right(d));
    return main;
  }

  S.registerPanel(NAME, { kind: 'page', draw });
})();
