// Eşleştir, as drawn in docs/plans/redesign/18-eslesme.html (its e- classes): the QR code and the
// link, the six digits to compare, and on the right what the other device may do here. Data from
// shell/panels/pair.js; the link itself stays in the extension (Kopyala asks it to copy).
(function () {
  'use strict';
  const S = window.FaustianShell;
  const { el, svg } = S;
  const NAME = 'pair';
  const post = (msg) => S.postPanel(NAME, msg);
  const stroke = { viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.7, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' };
  const ICONS = {
    phone: () => [svg('rect', { x: 7, y: 2, width: 10, height: 20, rx: 2.5 }), svg('line', { x1: 11, y1: 18, x2: 13, y2: 18 })],
    laptop: () => [svg('rect', { x: 4, y: 4, width: 16, height: 11, rx: 1.5 }), svg('path', { d: 'M2 19h20' })],
    server: () => [svg('rect', { x: 3, y: 3, width: 18, height: 7, rx: 1.5 }), svg('rect', { x: 3, y: 14, width: 18, height: 7, rx: 1.5 }), svg('path', { d: 'M7 6.5h.01M7 17.5h.01' })],
    link: () => [svg('path', { d: 'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1' })],
    wifi: () => [svg('path', { d: 'M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01' })],
  };
  const icon = (n) => svg('svg', stroke, ICONS[n]());
  const LEVELS = [['see', 'Gör', 'Ajanları, sohbetleri ve işleri görür'], ['steer', 'Yönet', 'İzin verir, yazar, durdurur'], ['start', 'Başlat', 'Bu bilgisayarda yeni ajan açar']];
  const TABS = [['phone', 'Telefon', 'phone'], ['computer', 'Bilgisayar', 'laptop'], ['add', 'Link ile ekle', 'link']];

  let data = null;
  let ticker = null;

  const btn = (text, cls, fn) => { const b = el('button', `btn ${cls || ''}`.trim(), text); b.type = 'button'; b.addEventListener('click', fn); return b; };
  const left = (ms) => {
    const s = Math.max(0, Math.round((ms - Date.now()) / 1000));
    return s >= 120 ? `${Math.round(s / 60)} dk geçerli` : `${s} sn geçerli`;
  };
  function step(n, text) { const s = el('div', 'e-step'); s.append(el('b', null, String(n)), document.createTextNode(text)); return s; }
  function box(title, sub) { const b = el('div', 'e-box'); const h = el('h4', null, title); if (sub) { h.append(sub instanceof Node ? sub : el('span', 'd', sub)); } b.append(h); return b; }

  /** The QR code from the extension's rows of 0 and 1: one path, with the quiet zone around it. */
  function qrCode(rows) {
    const n = rows.length;
    const q = 2;
    let d = '';
    rows.forEach((row, y) => { for (let x = 0; x < row.length; x++) { if (row[x] === '1') { d += `M${x + q} ${y + q}h1v1h-1z`; } } });
    const s = svg('svg', { viewBox: `0 0 ${n + 2 * q} ${n + 2 * q}`, 'shape-rendering': 'crispEdges', role: 'img', 'aria-label': 'Eşleştirme QR kodu' });
    s.append(svg('path', { d }));
    return s;
  }

  function qrBox(d) {
    const b = el('div', 'e-qr');
    const code = el('div', 'code');
    if (d.link && d.link.qr.length) { code.append(qrCode(d.link.qr)); } else { code.classList.add('empty'); code.append(el('span', null, d.busy ? 'Hazırlanıyor…' : d.tab === 'phone' && d.phone.noWay ? 'Yol hazır değil' : 'Link yok')); }
    b.append(code, el('div', 't', 'Kamerayla okut'), el('div', 's', d.tab === 'phone' ? 'Telefonun kamerası ya da Faustian uygulaması' : 'Kameralı bilgisayar ya da telefon'));
    return b;
  }

  function linkBox(d) {
    const exp = el('span', 'd e-exp');
    if (d.link && d.link.expires) { exp.dataset.until = String(d.link.expires); exp.textContent = `${left(d.link.expires)} · tek kullanımlık · tam link Kopyala’da`; } else { exp.textContent = 'tek kullanımlık'; }
    const b = box('Link gönder', exp);
    const row = el('div', 'e-link');
    // A short code to read out; the link itself (long, with its secret) is only copied.
    const field = el('div', 'in');
    if (d.link) { field.append(el('span', 'faint', 'kod '), el('b', 'e-lcode', d.link.text)); field.title = 'Linkin kısa kodu; linkin kendisi Kopyala ile alınır'; } else { field.textContent = d.busy ? 'hazırlanıyor…' : '—'; }
    row.append(field, btn('Kopyala', 'sm', () => post({ op: 'copy' })), btn('Yenile', 'sm ghost', () => post({ op: 'renew' })));
    if (!d.link) { row.querySelectorAll('button')[0].disabled = true; }
    b.append(row);
    return b;
  }

  /**
   * One way to choose for the code: a button, pressed when it is the one chosen. A way that is not
   * ready stays in the list, not choosable, with why under its name.
   */
  function wayRow(name, sub, state, { ready, picked, why, raw, ic, pick }) {
    const r = el('button', `e-pr${ready ? ' on' : ''}${picked ? ' pick' : ''}`);
    r.type = 'button';
    r.setAttribute('aria-pressed', picked ? 'true' : 'false');
    r.disabled = !ready && !picked;
    if (!ready && why) { r.title = raw ? `${why}\n${raw}` : why; }
    const i = el('span', 'ic'); i.append(icon(ic));
    const mid = el('div', 'mid');
    mid.append(el('div', 'n', `${picked ? '✓ ' : ''}${name}`), el('div', 's', sub || '—'));
    if (!ready && why) { mid.append(el('div', 'why', why)); }
    r.append(i, mid, el('span', 'm', state));
    if (ready) { r.addEventListener('click', () => { if (!picked) { pick(); } }); }
    return r;
  }

  function methodsBox(d) {
    const ways = d.phone.methods;
    const chosen = ways.find((m) => m.id === d.phone.method);
    const b = box('Telefon hangi yoldan ulaşır', !d.phone.on ? 'telefon erişimi kapalı' : chosen ? 'yalnız seçilen yol' : 'hazır olanları sırayla dener');
    const list = el('div', 'e-ts');
    list.setAttribute('role', 'group');
    list.setAttribute('aria-label', 'Bağlantı yolu');
    if (ways.length) {
      const up = ways.filter((m) => m.ready).length;
      list.append(wayRow('Hepsi', 'Hazır olan her yol', up ? `${up} hazır` : 'hazır yok', { ready: true, picked: !d.phone.method, ic: 'link', pick: () => post({ op: 'method', method: '' }) }));
    }
    for (const m of ways) {
      list.append(wayRow(m.name, m.url, m.state, { ready: m.ready, picked: m.id === d.phone.method, why: m.why, raw: m.raw, ic: 'wifi', pick: () => post({ op: 'method', method: m.id }) }));
    }
    if (!ways.length) { list.append(el('div', 'e-none', d.busy ? 'Telefon erişimi açılıyor…' : 'Telefon erişimi açılınca yollar burada görünür.')); }
    b.append(list);
    if (d.phone.noWay) { b.append(el('div', 'e-nw', d.phone.noWay)); }
    return b;
  }

  function howBox(d) {
    const b = box(d.tab === 'computer' ? 'Öbür bilgisayarda' : 'Bu bilgisayarda', d.tab === 'computer' ? 'link gerekir' : '');
    const p = el('div', 'e-how');
    if (d.tab === 'computer') {
      p.append(el('div', null, '1. Faustian’da Bilgisayarlar’ı aç, + ile “Link ile ekle”yi seç.'), el('div', null, '2. Linki yapıştır ya da QR kodu okut.'), el('div', null, '3. İki ekranda da aynı altı rakam çıkar; aynıysa onayla.'));
    } else {
      p.append(el('div', null, 'Öbür bilgisayarda Eşleştir → Bilgisayar’ı aç, linki kopyala ve buraya yapıştır.'));
    }
    b.append(p);
    return b;
  }

  function addBox(d) {
    const b = box('Öbür bilgisayarın linki', 'faustian-pair: ile başlar');
    const row = el('form', 'e-link');
    const input = el('input', 'in');
    input.type = 'text';
    input.placeholder = 'faustian-pair:…';
    input.spellcheck = false;
    input.autocomplete = 'off';
    input.setAttribute('aria-label', 'Eşleştirme linki');
    const go = el('button', 'btn sm primary', d.busy ? 'Bağlanıyor…' : 'Ekle');
    go.type = 'submit';
    go.disabled = d.busy;
    row.append(input, go);
    row.addEventListener('submit', (e) => { e.preventDefault(); if (input.value.trim()) { post({ op: 'add', link: input.value.trim() }); } });
    b.append(row);
    if (d.added) { b.append(el('div', 'e-ok', `${d.added} ile bağlandı.`)); }
    setTimeout(() => { if (input.isConnected && !d.busy) { input.focus(); } }, 0);
    return b;
  }

  function codeBox(d) {
    const b = box('6 haneli kod', 'iki ekranda da aynı olmalı');
    const row = el('div', 'e-code');
    const digits = el('div', `e-digits${d.ask && d.ask.digits ? '' : ' wait'}`);
    const ds = d.ask && d.ask.digits ? d.ask.digits.split('') : ['', '', '', '', '', ''];
    ds.forEach((x, i) => { if (i === 3) { digits.append(el('span', 'gap')); } digits.append(el('span', null, x || '·')); });
    const match = el('div', 'e-match');
    const who = d.ask ? d.ask.name : (d.tab === 'phone' ? 'telefon' : 'öbür bilgisayar');
    if (d.ask && d.ask.digits) {
      match.append(el('b', null, `${who}’de de ${d.ask.digits.slice(0, 3)} ${d.ask.digits.slice(3)} görünüyor mu?`), el('br'), document.createTextNode('Aynıysa eşleşme güvenli: araya kimse girmemiş. Farklıysa vazgeç.'));
    } else if (d.paired) {
      match.append(el('b', null, `✓ ${d.paired.name} eşleşti.`), el('br'), document.createTextNode('İzinleri Bilgisayarlar’dan değiştirebilirsin.'));
    } else {
      match.append(document.createTextNode(d.tab === 'phone' ? 'Telefon linki açınca kod burada çıkar; telefonda da aynısı görünür.' : 'Öbür bilgisayar linki kullanınca kod burada çıkar.'));
    }
    row.append(digits, match);
    b.append(row);
    return b;
  }

  function leftSide(d) {
    const l = el('div', 'e-left-col');
    if (d.tab === 'add') {
      l.append(step(1, 'Öbür bilgisayarın linkini yapıştır'), addBox(d), howBox(d));
    } else {
      l.append(step(1, d.tab === 'phone' ? 'Telefonla okut' : 'Öbür cihazı bul'));
      const ways = el('div', 'e-ways');
      const col = el('div', 'e-col');
      col.append(linkBox(d), d.tab === 'phone' ? methodsBox(d) : howBox(d));
      ways.append(qrBox(d), col);
      l.append(ways);
    }
    if (d.error) { const e = el('div', 'e-err', d.error); if (d.errorRaw) { e.title = d.errorRaw; } l.append(e); }
    l.append(codeBox(d));
    return l;
  }

  function whoCard(d, kind, name, sub) {
    const w = el('div', 'e-who');
    const ic = el('span', 'ic'); ic.append(icon(kind));
    const mid = el('div', 'grow');
    mid.append(el('div', 'e-wn', name), el('div', 'faint e-ws', sub));
    const tag = d.paired ? el('span', 'tag run', 'EŞLEŞTİ') : d.ask ? el('span', 'tag wait', d.ask.sent ? 'ÖBÜRÜ BEKLENİYOR' : 'ONAY BEKLİYOR') : el('span', 'tag idle', 'BEKLİYOR');
    w.append(ic, mid, tag);
    return w;
  }

  function levels(current, editable) {
    const box2 = el('div', `e-lv${editable ? ' edit' : ''}`);
    const rank = LEVELS.findIndex(([k]) => k === current);
    LEVELS.forEach(([k, t, s], i) => {
      const on = i <= rank;
      const c = el(editable ? 'button' : 'div', on ? 'on' : '');
      if (editable) { c.type = 'button'; c.setAttribute('aria-pressed', on ? 'true' : 'false'); c.addEventListener('click', () => post({ op: 'choice', choice: { level: k } })); }
      const tt = el('div', 't');
      tt.append(el('i', null, on ? '✓' : ''), document.createTextNode(t));
      c.append(tt, el('div', 's', s));
      box2.append(c);
    });
    return box2;
  }

  function toggle(on, label, fn) {
    const t = el('button', `e-tg${on ? ' on' : ''}`);
    t.type = 'button';
    t.setAttribute('role', 'switch');
    t.setAttribute('aria-checked', on ? 'true' : 'false');
    t.setAttribute('aria-label', label);
    t.addEventListener('click', fn);
    return t;
  }

  function rightSide(d) {
    const r = el('div', 'e-right');
    const until = (ms) => (ms ? `${S.hhmm(ms)}’e kadar` : '');
    if (d.tab === 'phone') {
      r.append(step(2, 'Telefon ne yapabilir'));
      r.append(whoCard(d, 'phone', d.ask ? d.ask.name : d.paired ? d.paired.name : 'Yeni telefon', `${d.here || 'bu bilgisayar'}’a ve buradaki ajanlara bağlanacak`));
      r.append(levels('start', false));
      r.append(el('div', 'e-lvnote', 'Telefon bu bilgisayarın sahibi olarak ajanları görür, yönetir ve yeni ajan açar. Telefon erişimi kapanınca bağlanamaz.'));
      const opts = el('div', 'e-opts');
      const o = el('div', 'e-opt');
      const tx = el('div', 'grow');
      // No end time (0 hours, or the time is up with whenExpired 'pairing'): süresiz.
      tx.append(document.createTextNode('Telefon erişimi'), el('span', 'd', d.phone.on ? `${d.phone.expiresAt ? `Açık ${until(d.phone.expiresAt)}` : 'Süresiz açık'} · ${d.phone.phones} telefon bağlı` : 'Kapalı: eşleştirme açar'));
      o.append(tx, el('span', `tag ${d.phone.on ? 'run' : 'idle'}`, d.phone.on ? 'AÇIK' : 'KAPALI'));
      opts.append(o);
      r.append(opts);
      return r;
    }
    if (d.tab === 'add') {
      r.append(step(2, 'Ne olacak'));
      r.append(whoCard(d, 'server', d.ask ? d.ask.name : d.added || 'Öbür bilgisayar', `${d.here || 'bu bilgisayar'} ona bağlanacak`));
      const p = el('div', 'e-lvnote e-big');
      p.append(el('div', null, 'Öbür bilgisayar sana ne kadar izin verirse o kadarını yaparsın: kendi bilgisayarınsa ajanlarını görür ve yönetirsin.'), el('div', null, 'Onun bu bilgisayarda ne yapabileceğini eşleşince Bilgisayarlar’dan seçersin; başta hiçbir şey yapamaz.'));
      r.append(p);
      return r;
    }
    const g = d.choice;
    r.append(step(2, 'Bu bilgisayar ne yapabilir'));
    r.append(whoCard(d, 'server', d.ask ? d.ask.name : d.paired ? d.paired.name : 'Öbür bilgisayar', `${d.here || 'bu bilgisayar'}’a ve senin öbür cihazlarına bağlanacak`));
    r.append(levels(g.level, !d.paired));
    r.append(el('div', 'e-lvnote', 'Her basamak öncekini de içerir. “Başlat” açılınca hangi hesapları kullanabileceğini seçersin:'));
    const accs = el('div', 'e-accs');
    const all = g.accounts.includes('*');
    for (const a of d.accounts) {
      const on = g.level === 'start' && (all || g.accounts.includes(a.id));
      const chip = el('button', `e-acc${on ? '' : ' off'}`);
      chip.type = 'button';
      chip.disabled = g.level !== 'start' || !!d.paired;
      if (a.color) { chip.style.setProperty('--c', a.color); }
      chip.append(el('i'), document.createTextNode(a.name));
      chip.addEventListener('click', () => {
        const ids = all ? d.accounts.map((x) => x.id) : g.accounts.slice();
        const next = on ? ids.filter((x) => x !== a.id) : ids.concat(a.id);
        post({ op: 'choice', choice: { accounts: next.length === d.accounts.length ? ['*'] : next } });
      });
      accs.append(chip);
    }
    if (!d.accounts.length) { accs.append(el('span', 'faint', 'Hesap yok.')); }
    r.append(accs);
    const opts = el('div', 'e-opts');
    const o1 = el('div', 'e-opt e-mid');
    const t1 = el('div', 'grow');
    t1.append(document.createTextNode('Telefonlarını tanıtabilir'), el('span', 'd', 'Öbür bilgisayar kendi telefonlarını bu bilgisayara tanıtabilir; telefon onun üzerinden, uçtan uca şifreli bağlanır. Telefon tanıtma henüz yok: seçimin saklanır.'));
    const seg = el('span', 'e-seg');
    for (const [v, t] of [['off', 'Kapalı'], ['ask', 'Sor'], ['on', 'Açık']]) {
      const a = el('button', g.phones === v ? 'on' : '', t);
      a.type = 'button';
      a.disabled = !!d.paired;
      a.addEventListener('click', () => post({ op: 'choice', choice: { phones: v } }));
      seg.append(a);
    }
    o1.append(t1, seg);
    const o2 = el('div', 'e-opt');
    const t2 = el('div');
    t2.append(document.createTextNode('Ajanları buraya yazabilir'), el('span', 'd', 'Onun ajanları bu bilgisayarda ajan açabilir ve sohbetlere yazabilir (yalnız izin verdiğin kadar)'));
    o2.append(toggle(g.agents, 'Ajanları buraya yazabilir', () => { if (!d.paired) { post({ op: 'choice', choice: { agents: !g.agents } }); } }), t2);
    const o3 = el('div', 'e-opt');
    const t3 = el('div');
    t3.append(document.createTextNode('Önemli işlerde sor'), el('span', 'd', 'Push, silme ve dışarıya gönderme o bilgisayardan yapılırken burada da onay ister. Henüz uygulanmıyor: seçimin saklanır.'));
    o3.append(toggle(g.askImportant !== false, 'Önemli işlerde sor', () => { if (!d.paired) { post({ op: 'choice', choice: { askImportant: g.askImportant === false } }); } }), t3);
    opts.append(o1, o2, o3);
    r.append(opts);
    return r;
  }

  function view(d) {
    const root = el('div', 'e-root');
    const scrim = el('div', 'e-scrim');
    scrim.addEventListener('mousedown', () => S.closePanel());
    const modal = el('div', 'e-modal');
    modal.setAttribute('role', 'dialog');
    modal.setAttribute('aria-label', 'Eşleştir');
    const hd = el('div', 'e-hd');
    const seg = el('div', 'e-seg');
    for (const [k, t, ic] of TABS) {
      const a = el('button', d.tab === k ? 'on' : '');
      a.type = 'button';
      a.append(icon(ic), document.createTextNode(t));
      a.addEventListener('click', () => { if (d.tab !== k) { post({ op: 'tab', tab: k }); } });
      seg.append(a);
    }
    const esc = el('button', 'kbd e-esc', 'esc');
    esc.type = 'button';
    esc.addEventListener('click', () => S.closePanel());
    hd.append(el('h2', 'grow', 'Eşleştir'), seg, esc);
    const body = el('div', 'e-body');
    body.append(leftSide(d), rightSide(d));
    const ft = el('div', 'e-ft');
    const note = el('span', 'grow');
    note.append(document.createTextNode(d.tab === 'phone' ? 'Telefonları sonra Bilgisayarlar’dan kaldırabilirsin. ' : 'İzinleri sonra Bilgisayarlar’dan değiştirebilirsin. '));
    const acc = d.tab === 'phone' ? d.phone : d.access;
    note.append(el('span', 'e-ft2', acc.on ? `· Erişim ${acc.expiresAt ? `${S.hhmm(acc.expiresAt)}’e kadar açık` : 'süresiz açık'} · Ayarlar’dan değişir` : `· Erişim ${d.access.hours ? `${d.access.hours} saat açık kalır` : 'süresiz açık kalır'} · Ayarlar’dan değişir`));
    ft.append(note);
    if (d.paired) {
      ft.append(btn('Kapat', '', () => S.closePanel()), btn('Bilgisayarlar’a git', 'primary', () => post({ op: 'computers' })));
    } else {
      ft.append(btn('Vazgeç', '', () => { if (d.ask && !d.ask.sent) { post({ op: 'answer', ok: false }); } else { S.closePanel(); } }));
      const ok = btn('', 'primary', () => post({ op: 'answer', ok: true }));
      ok.append(document.createTextNode('Kod aynı, eşleştir '), el('span', 'e-ret', '↵'));
      ok.disabled = !(d.ask && d.ask.digits && !d.ask.sent);
      ft.append(ok);
    }
    modal.append(hd, body, ft);
    root.append(scrim, modal);
    root.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !(e.target instanceof HTMLInputElement) && d.ask && d.ask.digits && !d.ask.sent) { e.preventDefault(); post({ op: 'answer', ok: true }); }
    });
    root.tabIndex = -1;
    setTimeout(() => { if (root.isConnected && !root.contains(document.activeElement)) { root.focus(); } }, 0);
    return root;
  }

  function tick() {
    const nodes = document.querySelectorAll('.layer-pair .e-exp[data-until]');
    if (!nodes.length) { clearInterval(ticker); ticker = null; return; }
    for (const n of nodes) { n.textContent = `${left(Number(n.dataset.until))} · tek kullanımlık · tam link Kopyala’da`; }
  }

  let root = null;
  S.registerPanel(NAME, {
    kind: 'overlay',
    draw(d) {
      data = d;
      root = view(d);
      if (!ticker) { ticker = setInterval(tick, 1000); }
      return root;
    },
    update(d) {
      if (!root || !root.isConnected) { return false; }
      // The link field being typed in stays as it is.
      const typing = root.querySelector('input.in');
      const text = typing ? typing.value : '';
      data = d;
      const next = view(d);
      root.replaceWith(next);
      root = next;
      const again = root.querySelector('input.in');
      if (again && text) { again.value = text; }
      if (!ticker) { ticker = setInterval(tick, 1000); }
      return true;
    },
  });
})();
