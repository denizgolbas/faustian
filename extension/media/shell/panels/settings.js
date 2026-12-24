// Ayarlar, as drawn in docs/plans/redesign/17-ayarlar.html: Faustian's real settings on one page,
// the sections on the left, a search that keeps the cards that match. The extension
// (shell/panels/settings.js) checks every change against its own list of settings and values.
(function () {
  'use strict';
  const S = window.FaustianShell;
  const { el, svg } = S;
  const NAME = 'settings';
  const post = (msg) => S.postPanel(NAME, msg);
  const stroke = { viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' };
  const ICONS = {
    globe: () => [svg('circle', { cx: 12, cy: 12, r: 9 }), svg('path', { d: 'M3 12h18M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18' })],
    key: () => [svg('rect', { x: 2.5, y: 6, width: 19, height: 12, rx: 2 }), svg('path', { d: 'M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10' })],
    up: () => [svg('path', { d: 'M12 19V5M5 12l7-7 7 7' })],
    plug: () => [svg('path', { d: 'M9 2v6M15 2v6M6 8h12v3a6 6 0 0 1-12 0zM12 17v5' })],
    bell: () => [svg('path', { d: 'M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9' }), svg('path', { d: 'M13.7 21a2 2 0 0 1-3.4 0' })],
    bot: () => [svg('rect', { x: 4, y: 7, width: 16, height: 12, rx: 3 }), svg('path', { d: 'M12 3v4M9 13h.01M15 13h.01' })],
    shield: () => [svg('path', { d: 'M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z' })],
    user: () => [svg('circle', { cx: 12, cy: 8, r: 4 }), svg('path', { d: 'M4 21a8 8 0 0 1 16 0' })],
    mon: () => [svg('rect', { x: 2, y: 3, width: 20, height: 14, rx: 2 }), svg('line', { x1: 8, y1: 21, x2: 16, y2: 21 }), svg('line', { x1: 12, y1: 17, x2: 12, y2: 21 })],
    phone: () => [svg('rect', { x: 7, y: 2, width: 10, height: 20, rx: 2.5 }), svg('line', { x1: 11, y1: 18, x2: 13, y2: 18 })],
    search: () => [svg('circle', { cx: 11, cy: 11, r: 7 }), svg('path', { d: 'M20 20l-4-4' })],
  };
  const icon = (n) => svg('svg', stroke, ICONS[n]());
  const SECTIONS = [['general', 'Genel', 'globe'], ['keys', 'Kısayollar', 'key'], ['update', 'Güncelleme', 'up'], ['mcp', 'MCP istemcileri', 'plug'], ['agents', 'Ajanlar', 'bot'], ['notify', 'Bildirimler', 'bell'], ['privacy', 'Gizlilik', 'shield']];

  let section = 'general';
  let query = '';
  let data = null;
  let ui = null;
  /** The section the page was opened at, once scrolled to. */
  let jumped = null;

  const btn = (text, cls, fn) => { const b = el('button', `btn sm ${cls || ''}`.trim(), text); b.type = 'button'; b.addEventListener('click', fn); return b; };

  function seg(name) {
    const c = data.controls[name];
    const box = el('span', 's-seg');
    for (const o of c.options) {
      const a = el('button', `s-sg${o.value === c.value ? ' on' : ''}`, o.label);
      a.type = 'button';
      a.addEventListener('click', () => post({ op: 'set', name, value: o.value }));
      box.append(a);
    }
    return box;
  }
  function toggle(name, label) {
    const c = data.controls[name];
    const t = el('button', `s-tg${c.value ? ' on' : ''}`);
    t.type = 'button';
    t.setAttribute('role', 'switch');
    t.setAttribute('aria-checked', c.value ? 'true' : 'false');
    t.setAttribute('aria-label', label);
    t.addEventListener('click', () => post({ op: 'set', name, value: !c.value }));
    return t;
  }
  function select(name) {
    const c = data.controls[name];
    const s = el('select', 's-sel');
    for (const o of c.options) { const opt = el('option', null, o.label); opt.value = String(o.value); opt.selected = o.value === c.value; s.append(opt); }
    s.addEventListener('change', () => { const o = c.options.find((x) => String(x.value) === s.value); if (o) { post({ op: 'set', name, value: o.value }); } });
    return s;
  }
  /** A row: its text (and a line under it) on the left, a control on the right; `stack` puts the control under. */
  function row(title, desc, control, stack) {
    const r = el('div', `s-r${stack ? ' s-stack' : ''}`);
    const t = el('span');
    t.append(document.createTextNode(title));
    if (desc) { t.append(el('span', 'd', desc)); }
    r.append(t);
    if (control) { r.append(control); }
    return r;
  }
  function card(id, title, extra) {
    const c = el('div', 's-card');
    c.dataset.section = id;
    const h = el('h2');
    if (typeof title === 'string') { h.append(el('span', 'grow', title)); } else { h.append(title); }
    if (extra) { h.append(extra); }
    c.append(h);
    return c;
  }

  function general() {
    const c = card('general', 'Dil ve görünüm');
    const lang = btn(`${data.language} ▾`, 's-btnsel', () => post({ op: 'run', what: 'language' }));
    c.append(row('Dil', 'Menüler ve ajanlara giden sistem mesajları', lang), row('Yazı boyutu', null, seg('zoom')));
    const themes = el('div', 's-themes');
    for (const [id, label] of [['dark', 'Koyu'], ['light', 'Açık'], ['system', 'Sistemle aynı']]) {
      const th = el('button', `s-th${data.theme === id ? ' on' : ''} s-th-${id}`);
      th.type = 'button';
      const pv = el('div', 'pv');
      const col = el('span', 'c');
      col.append(el('i', 'l1'), el('i', 'l2'), el('i', 'l3'));
      pv.append(el('i', 'side'), col);
      th.append(pv, el('div', 'l', label));
      th.addEventListener('click', () => post({ op: 'theme', theme: id }));
      themes.append(th);
    }
    c.append(themes);
    // Back to the classic window: the window opens again without the top bar.
    if (data.controls.shell) { c.append(row('Yeni Faustian penceresi', 'Kapatınca klasik pencereye dönülür; pencere yeniden açılır, sohbetler kaldığı yerden sürer', toggle('shell', 'Yeni Faustian penceresi'))); }
    return c;
  }

  function keys() {
    const c = card('keys', 'Kısayollar', btn('Hepsini göster', 'ghost', () => post({ op: 'run', what: 'keys' })));
    const list = el('div', 's-keys');
    const mac = navigator.platform.startsWith('Mac');
    const parts = (k) => (mac ? Array.from(k.replace(/Ctrl\+|Alt\+/g, '')) : k.split('+')).filter(Boolean);
    for (const k of data.keys) {
      const ks = el('span');
      if (k.key) { for (const p of parts(k.key)) { ks.append(el('span', 'kbd', p)); } } else { ks.append(el('span', 'faint s-none', 'henüz yok')); }
      list.append(el('span', `ell${k.key ? '' : ' faint'}`, k.title), ks);
    }
    c.append(list);
    return c;
  }

  function update() {
    const c = card('update', 'Güncelleme');
    const v = el('div', 's-ver');
    v.append(el('span', 'big', data.version || '—'), el('span', 'grow faint', 'Faustian’ın bu sürümü'), btn('Şimdi bak', '', () => post({ op: 'run', what: 'checkUpdates' })));
    c.append(v);
    // What the last "Şimdi bak" found, said here rather than only in the bell.
    if (data.checked) { c.append(el('div', `s-note s-checked${data.checked.busy ? ' faint' : ''}`, data.checked.busy ? data.checked.text : `${data.checked.text} · ${S.hhmm(data.checked.at)}`)); }
    // A new release being downloaded and put in place: where it stands, as in the bell.
    const u = data.update;
    if (u) {
      const box = el('div', `s-upd ${u.phase}`);
      const head = el('div', 's-upd-h');
      head.append(el('b', 'grow', u.title));
      if (u.stoppable) { head.append(btn('Durdur', 'ghost', () => post({ op: 'run', what: 'cancelUpdate' }))); }
      if (u.again) { head.append(btn(u.phase === 'cancelled' ? 'Sürdür' : 'Yeniden dene', '', () => post({ op: 'run', what: 'installUpdate' }))); }
      box.append(head);
      if (u.percent != null && u.phase !== 'failed') {
        const bar = el('div', 'bar');
        const i = el('i');
        i.style.width = `${u.percent}%`;
        bar.append(i);
        box.append(bar);
      }
      if (u.detail) { box.append(el('div', 's-note', u.detail)); }
      c.append(box);
    }
    c.append(
      row('Kanal', 'Beta her yeni sürümü duyar; kararlı yalnız kararlı sürümleri', seg('channel')),
      row('Yeni sürüme kendiliğinden bak', 'Birkaç saatte bir bakar ve haber verir; kendi kendine bir şey kurmaz', toggle('updates', 'Yeni sürüme bak')),
      row('Arka planda indir, kapanınca kur', 'Henüz kendiliğinden değil: Windows’ta ve macOS’ta “Kur ve yeniden başlat” deyince indirir, ilerlemesini burada ve zilde gösterir, kapanınca kurar', soon()),
      row('Telefon uygulaması da güncel kalsın', 'Henüz yok: telefon uygulaması mağazadan güncellenir', soon()),
    );
    return c;
  }

  function mcp() {
    const c = card('mcp', 'MCP istemcileri', el('span', 'd', 'Faustian’a bağlanıp ajanlara ulaşan araçlar'));
    if (data.clients === null) { c.append(el('div', 's-note', 'Okunuyor…')); }
    for (const cl of data.clients || []) {
      const r = el('div', 's-mc');
      const ic = el('div', 'ic');
      ic.append(icon('plug'));
      const mid = el('div');
      const n = el('div', 'n');
      n.append(document.createTextNode(cl.name), el('span', `s-pill ${cl.online ? 'ok' : 'no'}`, cl.online ? 'BAĞLI' : 'KAPALI'));
      const perm = el('div', 's-perm');
      for (const g of cl.grants) {
        const p = el('button', `s-pm${g.on ? '' : ' off'}`, g.name);
        p.type = 'button';
        p.title = g.on ? 'Kapat' : 'Aç';
        p.addEventListener('click', () => post({ op: 'grant', client: cl.id, grant: g.g }));
        perm.append(p);
      }
      mid.append(n, perm);
      r.append(ic, mid, el('span', 'faint s-seen', cl.online ? 'şimdi' : cl.lastSeen ? S.since(cl.lastSeen) : 'hiç'));
      c.append(r);
    }
    if (data.clients && !data.clients.length) { c.append(el('div', 's-note', 'Bağlı istemci yok. Claude Desktop, terminaldeki Claude Code ya da Codex Faustian’a bağlanabilir.')); }
    const add = el('div', 's-mc');
    const ic = el('div', 'ic', '+');
    const mid = el('div');
    mid.append(el('div', 'n', 'Başka bir araç bağla'), el('div', 's', 'Bir anahtar yapılır, aracın MCP ayarına yapıştırılacak satır gösterilir'));
    add.append(ic, mid, btn('Bağla', '', () => post({ op: 'run', what: 'connectClient' })));
    c.append(add);
    return c;
  }

  function agents() {
    const c = card('agents', 'Ajanlar');
    c.append(
      row('Yeni ajanların isimleri', 'Açık sohbetler kendi isimlerini korur', select('names')),
      row('Ajanın yazdığı dosyaları yanda göster', null, seg('preview'), true),
      row('Ajanlar birbirine ulaşsın', 'Listeler, sohbet okur, mesaj atar (faustian MCP)', toggle('reach', 'Ajanlar birbirine ulaşsın')),
      row('Ajanlar ajan başlatabilsin', 'Kendi klasörlerinde ya da bilinen bir projede', toggle('mayStart', 'Ajanlar ajan başlatabilsin')),
      row('Ajanların açtığı sohbetleri de ayrı listele', 'Kapalıyken başlatan sohbetin altında katlı durur', toggle('flatChats', 'Ajanların açtığı sohbetleri de ayrı listele')),
    );
    return c;
  }

  /** Something the drawing has that Faustian does not do yet. */
  function soon() { return el('span', 's-pill no', 'YAKINDA'); }

  function notify() {
    const c = card('notify', 'Bildirim türleri');
    const tb = el('div', 's-nt');
    tb.append(el('span', 'h', 'Ne olunca'), el('span', 'h c', 'Masaüstü'), el('span', 'h c', 'Telefon'), el('span', 'h c', 'Ses'));
    for (const r of data.notify || []) {
      const n = el('span', `n s-nt-${r.kind}`);
      n.append(el('i'), document.createTextNode(r.label));
      tb.append(n);
      for (const [way, label] of [['desktop', 'masaüstü'], ['phone', 'telefon'], ['sound', 'ses']]) {
        const b = el('button', `s-ck${r[way] ? ' on' : ''}`);
        b.type = 'button';
        b.setAttribute('role', 'checkbox');
        b.setAttribute('aria-checked', r[way] ? 'true' : 'false');
        b.setAttribute('aria-label', `${r.label}: ${label}`);
        b.addEventListener('click', () => post({ op: 'notify', kind: r.kind, way, on: !r[way] }));
        const cell = el('span', 'c');
        cell.append(b);
        tb.append(cell);
      }
    }
    c.append(tb, el('div', 's-note', 'Masaüstü sütunu zildeki listeyi belirler. Telefon ve ses henüz gönderilmiyor; seçimin saklanır, gelince buna göre çalışır.'));
    c.append(
      row('İşlerin sessiz saatleri', 'Bu saatlerde işlerden sistem bildirimi gelmez', seg('quiet'), true),
      row('İş sürerken bilgisayar uyumasın', 'Kapağı kapalı bir bilgisayar yine uyur', toggle('jobsAwake', 'İş sürerken uyuma')),
      row('Telefon bağlıyken bilgisayar uyumasın', 'Son bir saatte bir telefon bağlandıysa', toggle('remoteAwake', 'Telefon bağlıyken uyuma')),
    );
    // macOS only: the extension sends the control there alone.
    if (data.controls.voice) { c.append(row('Sesli mod (deneme)', 'Ajan bitirince ya da izin isteyince Yelda sesiyle söyler (ajanın sorusu en çok 12 kelime; yol, anahtar ve kod söylenmez); kısa cevabını bu Mac’te dinler, ses hiçbir yere gitmez. Sesle yalnız güvenli işler onaylanır, gerisi dokunuş ister', toggle('voice', 'Sesli mod'))); }
    return c;
  }

  function privacy() {
    const c = card('privacy', 'Gizlilik');
    const always = el('span', 's-pill ok', 'HEP AÇIK');
    c.append(
      row('Sohbetler ve kod bu bilgisayarda kalır', 'telefona ve öbür bilgisayarlara şifreli gider', always),
      row('Uzaktan erişim süresi', 'Telefon ve bilgisayar erişimi açıldıktan bu kadar sonra kapanır', seg('hours'), true),
      row('Süre dolunca', data.controls.whenExpired.value === 'pairing' ? 'Eşli telefon ve bilgisayarların bağlı kalır; yalnız yeni eşleşme kapanır.' : 'Eşli telefon ve bilgisayarlar da kopar; yeniden açınca bağlanırlar.', seg('whenExpired'), true),
      row('Çökme raporu ve kullanım istatistiği', 'Faustian ikisini de toplamaz; hiçbir şey gönderilmez', el('span', 's-pill ok', 'GÖNDERİLMEZ')),
      row('Ekran paylaşırken e-posta ve anahtarları gizle', 'Henüz yok', soon()),
      row('Eski iş kayıtlarını sil', 'İşlerin çalışma kayıtları bu kadar gün sonra silinir; ajan sohbetleri araçların kendi klasörlerinde kalır', seg('keepDays'), true),
      row('Öbür bilgisayarların ajanları buradaki sohbetlere', 'mesaj atıp okuyabilir mi', seg('machineReach')),
      row('Tailscale adreslerinde de sun', 'Tailscale, ZeroTier ve WireGuard (100.64.0.0/10)', toggle('tailnet', 'Tailscale adreslerinde de sun')),
    );
    const more = el('div', 's-r');
    more.append(el('span', null, 'Bütün ayarlar'), btn('Editörün ayarlarında aç', 'ghost', () => post({ op: 'run', what: 'allSettings' })));
    c.append(more);
    return c;
  }

  function matches(cardEl) { return !query || cardEl.textContent.toLocaleLowerCase('tr').includes(query.toLocaleLowerCase('tr')); }

  function drawCols() {
    const left = el('div', 's-col');
    const right = el('div', 's-col');
    left.append(general(), keys(), update(), agents());
    right.append(mcp(), notify(), privacy());
    for (const col of [left, right]) { for (const c of [...col.children]) { if (!matches(c)) { c.remove(); } } }
    const cols = el('div', 's-cols');
    cols.append(left, right);
    if (!left.children.length && !right.children.length) { cols.append(el('div', 'empty', `“${query}” ile eşleşen ayar yok.`)); }
    return cols;
  }

  function nav() {
    const n = el('aside', 'panel s-nav');
    n.append(el('div', 'h-label s-navh', 'Ayarlar'));
    for (const [id, label, ic] of SECTIONS) {
      const a = el('button', `s-na${section === id ? ' on' : ''}`);
      a.type = 'button';
      a.append(icon(ic), document.createTextNode(label));
      if (id === 'mcp' && data.clients && data.clients.length) { a.append(el('span', 'x', data.clients.length)); }
      a.addEventListener('click', () => {
        section = id;
        for (const x of n.querySelectorAll('.s-na')) { x.classList.toggle('on', x === a); }
        const target = ui && ui.page.querySelector(`[data-section="${id}"]`);
        if (target) { target.scrollIntoView({ block: 'start', behavior: 'smooth' }); }
      });
      n.append(a);
    }
    n.append(el('div', 'sep'));
    for (const [panel, label, ic] of [['accounts', 'Hesaplar', 'user'], ['computers', 'Bilgisayarlar', 'mon'], ['pair', 'Telefon', 'phone']]) {
      const a = el('button', 's-na');
      a.type = 'button';
      a.append(icon(ic), document.createTextNode(label), el('span', 'x', '→'));
      a.addEventListener('click', () => post({ op: 'panel', panel }));
      n.append(a);
    }
    n.append(el('div', 's-foot', `Ayarlar bu bilgisayarda (${data.here}) tutulur. Telefon kendi ayarlarını ayrıca tutar.`));
    return n;
  }

  function draw(d) {
    data = d;
    const main = el('div', 's-main');
    const page = el('section', 'panel s-page');
    const ph = el('div', 's-ph');
    const find = el('label', 's-find');
    const input = el('input');
    input.type = 'search';
    input.placeholder = 'Ayar ara… örn. “tema”, “uyku”';
    input.value = query;
    input.addEventListener('input', () => { query = input.value.trim(); const cols = drawCols(); ui.cols.replaceWith(cols); ui.cols = cols; });
    find.append(icon('search'), input);
    ph.append(el('h1', null, 'Genel'), el('span', 'faint s-sub', 'bütün ayarlar tek sayfada; soldan bölüme atla'), find);
    const cols = drawCols();
    const scroll = el('div', 's-scroll');
    scroll.append(cols);
    page.append(ph, scroll);
    main.append(nav(), page);
    ui = { main, page, cols, input, scroll };
    if (d.at && d.at !== jumped) {
      jumped = d.at;
      section = d.at;
      requestAnimationFrame(() => { const target = page.querySelector(`[data-section="${d.at}"]`); if (target) { target.scrollIntoView({ block: 'start' }); } });
    }
    return main;
  }

  S.registerPanel(NAME, {
    kind: 'page',
    draw(d) { section = 'general'; query = ''; jumped = null; return draw(d); },
    update(d) {
      if (!ui || !ui.main.isConnected) { return false; }
      // Drawn again with what changed; what is typed in the search and where the page was stay.
      const top = ui.scroll.scrollTop;
      const focused = document.activeElement === ui.input;
      const old = ui.main;
      const next = draw(d);
      old.replaceWith(next);
      ui.scroll.scrollTop = top;
      if (focused) { ui.input.focus(); }
      return true;
    },
  });
})();
