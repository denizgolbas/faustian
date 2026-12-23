// Bilgisayarlar, as drawn in docs/plans/redesign/6-bilgisayarlar.html and 19-coklu-bilgisayar.html:
// one row per computer and phone with the chip of its path, the picked one in the middle (its
// paths, its chats, what waits to be sent), and on the right what is paired with this computer and
// what it may do here. Data from shell/panels/computers.js.
(function () {
  'use strict';
  const S = window.FaustianShell;
  const { el, svg } = S;
  const NAME = 'computers';
  const post = (msg) => S.postPanel(NAME, msg);
  const stroke = { viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.7, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' };
  const ICONS = {
    laptop: () => [svg('rect', { x: 4, y: 5, width: 16, height: 11, rx: 1.5 }), svg('path', { d: 'M2 19h20' })],
    server: () => [svg('rect', { x: 3, y: 4, width: 18, height: 7, rx: 1.5 }), svg('rect', { x: 3, y: 13, width: 18, height: 7, rx: 1.5 }), svg('path', { d: 'M7 7.5h.01M7 16.5h.01' })],
    phone: () => [svg('rect', { x: 7, y: 2, width: 10, height: 20, rx: 2.5 }), svg('line', { x1: 11, y1: 18, x2: 13, y2: 18 })],
    wifi: () => [svg('path', { d: 'M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01' })],
  };
  const icon = (n) => svg('svg', stroke, ICONS[n]());
  const VIA = { lan: ['AYNI AĞ', 'lan'], tailscale: ['TAILSCALE', 'ts'], tunnel: ['TÜNEL', 'tn'] };
  const METHOD = { lan: 'Aynı Wi-Fi', cloudflareQuick: 'Hızlı tünel', cloudflareNamed: 'Adlı tünel' };
  const METHOD_STATE = { ready: 'hazır', starting: 'başlıyor', installing: 'cloudflared kuruluyor', failed: 'başarısız', off: 'kapalı' };

  let pick = 'here';
  let data = null;

  const btn = (text, cls, fn) => { const b = el('button', `btn sm ${cls || ''}`.trim(), text); b.type = 'button'; b.addEventListener('click', fn); return b; };
  const span = (ms) => {
    if (!ms) { return ''; }
    const m = Math.max(0, Math.round((Date.now() - ms) / 60000));
    return m < 1 ? 'az' : m < 60 ? `${m} dk` : m < 1440 ? `${Math.floor(m / 60)} sa` : `${Math.floor(m / 1440)} gün`;
  };
  const ago = (ms) => (!ms ? '' : span(ms) === 'az' ? 'az önce' : `${span(ms)} önce`);
  const via = (v) => (VIA[v] ? el('span', `via ${VIA[v][1]}`, VIA[v][0]) : null);
  function ic(kind, online) {
    const box = el('div', 'ic');
    box.append(icon(kind));
    if (online !== undefined) { box.append(el('span', `dot ${online ? 'run' : 'idle'}`)); }
    return box;
  }

  // --- the list on the left ------------------------------------------------------------------------
  function listRow(id, kind, name, chip, sub, online, extra) {
    const r = el('button', `mc${pick === id ? ' on' : ''}`);
    r.type = 'button';
    const mid = el('div', 'mid');
    const n = el('div', 'n');
    n.append(document.createTextNode(name));
    if (chip) { n.append(chip); }
    if (extra) { n.append(el('span', 'faint here', extra)); }
    mid.append(n, el('div', 's', sub));
    r.append(ic(kind, online), mid);
    r.addEventListener('click', () => { pick = id; redraw(); });
    return r;
  }

  function list(d) {
    const box = el('aside', 'panel m-list');
    const head = el('div', 'm-lh');
    head.append(el('span', 'h-label grow', 'Bilgisayarlar'));
    const add = el('button', 'm-add', '+');
    add.type = 'button';
    add.title = 'Bilgisayar ya da telefon eşleştir';
    add.addEventListener('click', () => post({ op: 'pair', tab: 'computer' }));
    head.append(add);
    box.append(head);
    box.append(listRow('here', 'laptop', d.here.name, null, `${d.here.agents} ajan${d.here.access.on ? ' · erişim açık' : ''}`, true, '· bu'));
    for (const m of d.machines) {
      const sub = m.online ? [`${m.chats.length} ajan`, d.levels[m.canThere] && m.canThere !== 'none' ? d.levels[m.canThere] : ''].filter(Boolean).join(' · ') : `bağlı değil · ${ago(m.lastSeen) || 'hiç bağlanmadı'}`;
      box.append(listRow(`m:${m.id}`, 'server', m.name, m.online ? via(m.via) : null, sub, m.online));
    }
    for (const p of d.phones) {
      box.append(listRow(`p:${p.id}`, 'phone', p.name, null, p.online ? 'Telefon · bağlı' : `Telefon · ${ago(p.lastSeen) || 'hiç bağlanmadı'}`, p.online));
    }
    if (!d.machines.length && !d.phones.length) { box.append(el('div', 'm-none', 'Eşli bilgisayar ya da telefon yok. + ile eşleştir.')); }
    // The paths to the computer picked: only the one really in use; the others are not tried yet.
    const sel = pick.startsWith('m:') ? d.machines.find((x) => `m:${x.id}` === pick) : null;
    if (sel) {
      const yb = el('div', 'm-yol');
      yb.append(el('div', 'h', `${sel.name.toLocaleUpperCase('tr')} YOLLARI`));
      const name = { lan: 'Aynı ağ', tailscale: 'Tailscale', tunnel: 'Tünel' }[sel.via] || 'Doğrudan';
      if (sel.online) { const r = el('div', 'r on'); r.append(el('i'), el('span', 'grow', `${name} · kullanılıyor`)); yb.append(r); }
      yb.append(el('div', 's', sel.online ? 'Öbür yollar (Tailscale, tünel, bir aracı üzerinden) henüz denenmiyor.' : 'Bağlanınca kullanılan yol burada görünür.'));
      box.append(yb);
    }
    const ts = el('div', 'm-yol');
    ts.append(el('div', 'h', 'TAILSCALE’DE BULUNANLAR'), el('div', 's', 'Tailscale’de Faustian’ı açık ama eşli olmayan bilgisayarlar henüz aranmıyor.'));
    box.append(ts);
    const foot = el('div', 'm-lf');
    foot.append(el('p', null, 'Her bilgisayar tek satır. Çip, o an kullanılan yolu gösterir; yol değişince satır yerinde kalır, yalnız çip değişir.'));
    const chips = el('div', 'row m-chips');
    for (const k of ['lan', 'tailscale', 'tunnel']) { chips.append(via(k)); }
    foot.append(chips);
    box.append(foot);
    return box;
  }

  // --- the middle --------------------------------------------------------------------------------
  function stat(v, l, tone) { const s = el('div', 'st'); const vv = el('div', `v${tone ? ` ${tone}` : ''}`, v); s.append(vv, el('div', 'l', l)); return s; }
  function lane(cls, parts) {
    const l = el('div', `lane ${cls}`);
    const tag = el('span', 'tag2');
    parts.forEach((p, i) => { if (i) { tag.append(document.createTextNode(' · ')); } tag.append(i === 0 ? el('b', null, p) : document.createTextNode(p)); });
    l.append(el('span', 'wire'), tag);
    return l;
  }
  function pathBox(leftEnd, rightEnd, lanes) {
    const box = el('div', 'path');
    const end = (kind, name, sub) => { const e = el('div', 'end'); const i = el('div', 'ic'); i.append(icon(kind)); e.append(i, el('b', null, name), el('span', null, sub)); return e; };
    const ls = el('div', 'lanes');
    ls.append(...lanes);
    box.append(end(...leftEnd), ls, end(...rightEnd));
    return box;
  }
  /** A place the drawing has that Faustian does not record yet: empty, saying so. */
  function later(text) { return el('div', 'm-later', text); }
  function sec(title, sub) { const s = el('div', 'msec'); s.append(el('h2', null, title)); if (sub) { s.append(el('span', 'faint', `· ${sub}`)); } return s; }

  /** Why each way that is not up is not: one line per way, in Turkish; the hub's words in its tooltip. */
  function whyList(methods) {
    const down = methods.filter((x) => x.state !== 'ready' && x.why);
    if (!down.length) { return null; }
    const box = el('div', 'm-why');
    for (const x of down) {
      const r = el('div', 'r');
      r.append(el('b', null, `${METHOD[x.name] || x.name}: `), document.createTextNode(x.why));
      if (x.raw) { r.title = x.raw; }
      box.append(r);
    }
    return box;
  }

  /**
   * Bağlantı yolları: which ways a phone may use (faustian.remote.methods; Otomatik is Same Wi-Fi
   * plus the quick tunnel when cloudflared is installed), and the named tunnel's hostname and token.
   */
  function waysBox(w) {
    const box = el('div', 'm-ways');
    const sw = (on, label, fn) => {
      const t = el('button', `s-tg${on ? ' on' : ''}`);
      t.type = 'button';
      t.setAttribute('role', 'checkbox');
      t.setAttribute('aria-checked', on ? 'true' : 'false');
      t.setAttribute('aria-label', label);
      t.addEventListener('click', fn);
      return t;
    };
    const row = (name, title, desc, on) => {
      const o = el('div', 'opt');
      const tx = el('div', 'grow');
      tx.append(document.createTextNode(title), el('span', 'd', desc));
      o.append(sw(on, title, () => post({ op: 'way', name, on: !on })), tx);
      return o;
    };
    box.append(
      row('auto', 'Otomatik', 'Aynı Wi-Fi; cloudflared kuruluysa hızlı tünel de', w.auto),
      row('lan', 'Aynı Wi-Fi', 'Telefon aynı ağdayken doğrudan bu bilgisayara bağlanır', w.on.lan),
      row('cloudflareQuick', 'Hızlı tünel', 'Cloudflare üzerinden her yerden; hesap gerekmez, her açılışta yeni adres', w.on.cloudflareQuick),
      row('cloudflareNamed', 'Adlı tünel', 'Cloudflare üzerinden her yerden, sabit adresle; bir adres ve anahtar gerekir', w.on.cloudflareNamed),
    );
    const named = el('form', 'm-named');
    const input = el('input', 'in m-host');
    input.type = 'text';
    input.placeholder = 'tunel.ornek.com';
    input.value = w.hostname || '';
    input.spellcheck = false;
    input.autocomplete = 'off';
    input.setAttribute('aria-label', 'Adlı tünelin adresi');
    const save = el('button', 'btn sm', 'Kaydet');
    save.type = 'submit';
    named.append(el('span', 'faint', 'Adlı tünelin adresi'), input, save, btn('Token gir', '', () => post({ op: 'namedToken' })));
    named.addEventListener('submit', (e) => { e.preventDefault(); post({ op: 'hostname', value: input.value }); });
    box.append(named, el('div', 'm-note', 'Token editörün gizli deposunda tutulur; burada gösterilmez, ayarlara yazılmaz. Silmek için Token gir’de boş bırak.'));
    return box;
  }

  function hereView(d) {
    const box = el('section', 'panel m-cen');
    const ph = el('div', 'm-ph');
    const row = el('div', 'row');
    const pill = el('span', 'chip');
    // No end time (0 hours): süresiz.
    pill.append(el('span', `dot ${d.here.access.on ? 'run' : 'idle'}`), document.createTextNode(d.here.access.on ? `Bilgisayar erişimi ${d.here.access.expiresAt ? `açık · ${S.hhmm(d.here.access.expiresAt)}'e kadar` : 'süresiz açık'}` : 'Bilgisayar erişimi kapalı'));
    row.append(el('h1', 'grow', `${d.here.name}`), pill, btn(d.here.access.on ? 'Kapat' : 'Aç', '', () => post({ op: 'access', on: !d.here.access.on })));
    const stats = el('div', 'stats');
    stats.append(stat(d.here.agents, 'açık sohbet'), stat(d.here.running, 'çalışan ajan', d.here.running ? 'ok' : ''), stat(d.machines.length, 'eşli bilgisayar'), stat(d.phones.length, 'eşli telefon'));
    ph.append(row, stats);
    box.append(ph, sec('Telefon bu bilgisayara hangi yoldan ulaşır', 'hepsi birlikte açık olabilir, telefon sırayla dener'));
    const ph2 = d.here.phone;
    const lanes = ph2.methods.length ? ph2.methods.map((x) => lane(x.state === 'ready' ? 'use' : x.state === 'starting' || x.state === 'installing' ? 'warm' : 'off', [METHOD[x.name] || x.name, x.url ? x.url.replace(/^\w+:\/\//, '') : '', METHOD_STATE[x.state] || x.state].filter(Boolean)))
      : [lane('off', ['Telefon erişimi kapalı', 'açınca yollar burada görünür'])];
    box.append(pathBox(['phone', 'Telefon', ph2.on ? `${d.phones.filter((p) => p.online).length} bağlı` : 'erişim kapalı'], ['laptop', d.here.name, 'bu bilgisayar'], lanes));
    const whys = whyList(ph2.methods);
    if (whys) { box.append(whys); }
    const acts = el('div', 'm-acts');
    acts.append(btn(ph2.on ? 'Telefon erişimini kapat' : 'Telefon erişimini aç', '', () => post({ op: 'phoneAccess', on: !ph2.on })), btn('Telefon eşleştir', 'primary', () => post({ op: 'pair', tab: 'phone' })), btn('Bilgisayar eşleştir', '', () => post({ op: 'pair', tab: 'computer' })));
    box.append(acts);
    box.append(sec('Bağlantı yolları', 'telefonun kullanabileceği yollar'), waysBox(d.here.ways));
    box.append(sec('Bugünkü yolculuk'), later('Yol değişiklikleri, kesintiler ve kaybolan mesajlar henüz kaydedilmiyor. Kaydedilince günün yolları ve kesintileri burada çizilir.'));
    return box;
  }

  function machineView(d, m) {
    const box = el('section', 'panel m-cen');
    const ph = el('div', 'm-ph');
    const row = el('div', 'row');
    const pill = el('span', 'chip');
    pill.append(el('span', `dot ${m.online ? 'run' : 'idle'}`), document.createTextNode(m.online ? `Bağlı${m.since && span(m.since) !== 'az' ? ` · ${span(m.since)} kesintisiz` : ''}` : `Bağlı değil · ${ago(m.lastSeen) || 'hiç bağlanmadı'}`));
    row.append(el('h1', 'grow', m.name), pill, btn('Ayarlar', '', () => post({ op: 'machine', type: 'grants', id: m.id })));
    if (!m.online) { row.append(btn('Yeniden bağlan', '', () => post({ op: 'machine', type: 'reconnect', id: m.id }))); }
    const stats = el('div', 'stats');
    stats.append(stat(m.chats.length, 'açık sohbet'), stat(m.outbox.length, 'mesaj sırada', m.outbox.length ? 'wait' : 'ok'), stat(m.startedHere, 'buradan başlatılan'), stat(m.version || '—', 'Faustian sürümü'));
    ph.append(row, stats);
    box.append(ph);
    if (m.error) { const e = el('div', 'm-err', `Bağlanamadı · ${m.error}`); if (m.errorRaw) { e.title = m.errorRaw; } box.append(e); }
    box.append(sec('Şu an hangi yoldan', m.online ? 'kullanılan yol; öbür yollar henüz denenmiyor' : 'bağlanınca burada görünür'));
    const name = VIA[m.via] ? { lan: 'Aynı ağ', tailscale: 'Tailscale', tunnel: 'Tünel' }[m.via] : 'Doğrudan';
    box.append(pathBox(['laptop', d.here.name, 'bu bilgisayar'], ['server', m.name, m.host || (m.online ? 'eşli bilgisayar' : 'bağlı değil')], [m.online ? lane('use', [name, m.host]) : lane('off', ['Bağlantı yok', ago(m.lastSeen) ? `son görülme ${ago(m.lastSeen)}` : 'hiç bağlanmadı'])]));
    box.append(sec('Kimler bakıyor'), later('Bu bilgisayara şu an hangi telefon ve bilgisayarın baktığı henüz bilinmiyor.'));
    box.append(sec('Sohbetleri', `${m.chats.length} açık · ${d.levels[m.canThere] || ''}`));
    const chats = el('div', 'm-chats');
    for (const ch of m.chats) {
      const r = el('button', 'm-chat');
      r.type = 'button';
      const a = S.av({ name: ch.nickname, tool: ch.tool, color: '' });
      a.classList.add('sm');
      const mid = el('div', 'mid');
      mid.append(el('div', 'n', ch.nickname), el('div', 's', [ch.title, `${ch.toolName}${ch.account ? ` · ${ch.account}` : ''}`, ch.project].filter(Boolean).join(' · ')));
      r.append(a, mid, el('span', `tag ${ch.state === 'permission' ? 'wait' : ch.state === 'running' ? 'run' : 'idle'}`, ch.state === 'permission' ? 'İZİN' : ch.state === 'running' ? 'ÇALIŞIYOR' : 'BOŞTA'));
      r.addEventListener('click', () => post({ op: 'open', key: ch.key }));
      chats.append(r);
    }
    if (!m.chats.length) { chats.append(el('div', 'm-none', m.online ? 'Açık sohbeti yok.' : 'Bağlanınca açık sohbetleri burada görünür.')); }
    box.append(chats);
    if (m.outbox.length) {
      box.append(sec('Gönderilmeyi bekleyen', 'bağlanınca gider'));
      const ob = el('div', 'm-chats');
      for (const o of m.outbox) { const r = el('div', 'm-ob'); r.append(el('span', 'grow ell', o.text), el('span', 'faint', o.created ? S.hhmm(o.created) : ''), btn('Geri al', 'ghost', () => post({ op: 'withdraw', oid: o.id }))); ob.append(r); }
      box.append(ob);
    }
    const acts = el('div', 'm-acts');
    acts.append(btn('Yeniden adlandır', 'ghost', () => post({ op: 'machine', type: 'rename', id: m.id })), btn('Yeniden bağlanma linki', 'ghost', () => post({ op: 'machine', type: 'reconnectLink', id: m.id })), btn('Eşleşmeyi kaldır', 'ghost m-danger', () => post({ op: 'machine', type: 'unpair', id: m.id })));
    box.append(acts);
    return box;
  }

  function phoneView(d, p) {
    const box = el('section', 'panel m-cen');
    const ph = el('div', 'm-ph');
    const row = el('div', 'row');
    const pill = el('span', 'chip');
    pill.append(el('span', `dot ${p.online ? 'run' : 'idle'}`), document.createTextNode(p.online ? 'Bağlı' : `Bağlı değil · ${ago(p.lastSeen) || 'hiç bağlanmadı'}`));
    row.append(el('h1', 'grow', p.name), pill, btn('Kaldır', 'ghost m-danger', () => post({ op: 'removePhone', id: p.id })));
    const stats = el('div', 'stats');
    stats.append(stat(p.online ? 'şimdi' : (ago(p.lastSeen) || '—'), 'son görülme'), stat(p.created ? new Date(p.created).toLocaleDateString('tr-TR', { day: 'numeric', month: 'short' }) : '—', 'eşleşti'), stat(d.here.phone.on ? 'açık' : 'kapalı', 'telefon erişimi', d.here.phone.on ? 'ok' : ''), stat(d.here.agents, 'görebildiği sohbet'));
    ph.append(row, stats);
    box.append(ph, sec('Hangi yoldan ulaşır', 'telefon sırayla dener'));
    const lanes = d.here.phone.methods.length ? d.here.phone.methods.map((x) => lane(x.state === 'ready' ? (p.online ? 'use' : 'warm') : 'off', [METHOD[x.name] || x.name, METHOD_STATE[x.state] || x.state])) : [lane('off', ['Telefon erişimi kapalı'])];
    box.append(pathBox(['phone', p.name, 'telefon'], ['laptop', d.here.name, 'bu bilgisayar'], lanes));
    const whys = whyList(d.here.phone.methods);
    if (whys) { box.append(whys); }
    return box;
  }

  // --- the right column --------------------------------------------------------------------------
  function right(d) {
    const rp = el('aside', 'panel m-rp');
    const blk = el('div', 'blk');
    const h = el('h3');
    h.append(el('span', 'grow', `${d.here.name}'e eşli cihazlar`), el('span', 'faint m-sm', 'kim ne yapabilir'));
    blk.append(h);
    const dev = (kind, name, tag, tagCls, sub, act) => {
      const r = el('div', 'm-dev');
      const i = el('div', 'ic'); i.append(icon(kind));
      const mid = el('div', 'mid');
      const n = el('div', 'n'); n.append(document.createTextNode(name)); if (tag) { n.append(el('span', `m-tag ${tagCls}`, tag)); }
      mid.append(n, el('div', 's', sub));
      r.append(i, mid);
      if (act) { r.append(act); }
      return r;
    };
    // What it may do here, at the right: Yönet (steer, start), Gör (see), Yok. Unverified: Gör at most.
    const RIGHTS = { start: 'Yönet', steer: 'Yönet', see: 'Gör', none: 'Yok' };
    const rights = (text, fn) => { const b = el('button', 'm-right', text); b.type = 'button'; b.title = 'Ne yapabileceğini değiştir'; b.addEventListener('click', fn); return b; };
    for (const m of d.machines) {
      const r = dev('server', m.name, m.verified ? 'DOĞRULANDI' : 'DOĞRULANMADI', m.verified ? 'ok' : 'warn', `${m.mine ? 'kendin eşledin' : 'eşli'} · ${m.online ? 'şimdi bağlı' : ago(m.lastSeen) || 'hiç bağlanmadı'}`, rights(m.verified ? RIGHTS[m.canHere] || 'Yok' : 'Gör', () => post({ op: 'machine', type: 'grants', id: m.id })));
      if (!m.verified) { r.querySelector('.mid').append(btn('6 haneyle doğrula', 'sm', () => post({ op: 'pair', tab: 'computer' }))); }
      blk.append(r);
    }
    for (const p of d.phones) {
      const r = dev('phone', p.name, 'DOĞRULANDI', 'ok', `${p.online ? 'şimdi bağlı' : `son görülme ${ago(p.lastSeen) || '—'}`} · izinleri cevaplar`, rights('Yönet', () => { pick = `p:${p.id}`; redraw(); }));
      blk.append(r);
    }
    if (!d.machines.length && !d.phones.length) { blk.append(el('div', 'm-none', 'Henüz eşli cihaz yok.')); }
    const pair = el('div', 'row m-pairrow');
    pair.append(btn('Telefon eşleştir', '', () => post({ op: 'pair', tab: 'phone' })), btn('Bilgisayar eşleştir', '', () => post({ op: 'pair', tab: 'computer' })), btn('Link ile ekle', 'ghost', () => post({ op: 'pair', tab: 'add' })));
    blk.append(pair);
    const how = el('div', 'blk');
    how.append(el('h3', null, 'Bağlantı nasıl davransın'));
    const opt = (name, title, desc) => {
      const o = el('div', 'opt');
      const t = el('button', `s-tg${d.settings[name] ? ' on' : ''}`);
      t.type = 'button';
      t.setAttribute('role', 'switch');
      t.setAttribute('aria-checked', d.settings[name] ? 'true' : 'false');
      t.setAttribute('aria-label', title);
      t.addEventListener('click', () => post({ op: 'set', name, value: !d.settings[name] }));
      const tx = el('div');
      tx.append(document.createTextNode(title), el('span', 'd', desc));
      o.append(t, tx);
      return o;
    };
    how.append(
      opt('discovery', 'Eşli bilgisayarları yerel ağda bul', 'Yalnız onların tanıyabileceği bir adla (mDNS); ağ değişince adres kendiliğinden bulunur'),
      opt('tailnet', 'Tailscale adreslerinde de sun', 'Tailscale, ZeroTier ve WireGuard adresleri (100.64.0.0/10); farklı ağlardayken de ulaşılır'),
      opt('remoteAwake', 'Telefon bağlıyken uyuma', 'Telefon erişimi açıkken ve son bir saatte bir telefon bağlandıysa'),
    );
    const tsb = el('div', 'blk');
    const th = el('h3');
    th.append(el('span', 'grow', 'Tailscale'));
    tsb.append(th);
    const card = el('div', 'm-ts');
    if (d.tailscale) {
      const st = el('div', 'row');
      st.append(el('span', 'dot run'), el('b', 'grow', 'Tailscale kurulu'));
      card.append(st, el('div', 's', 'Tailnet adı, bu bilgisayarın Tailscale adresi ve tailnet’teki öbür Faustian’lar henüz okunmuyor.'));
    } else {
      const st = el('div', 'row');
      st.append(el('span', 'dot idle'), el('b', 'grow', 'Tailscale kurulu değil'), btn('Kur', 'sm', () => post({ op: 'getTailscale' })));
      card.append(st, el('div', 's', 'Kurulunca farklı ağlardaki bilgisayarlar birbirine doğrudan ulaşır.'));
    }
    tsb.append(card);
    const soon = (title, desc) => { const o = el('div', 'opt'); const tx = el('div'); tx.append(document.createTextNode(title), el('span', 'd', desc)); o.append(el('span', 'm-soon', 'YAKINDA'), tx); return o; };
    how.append(
      soon('Tüm yolları birlikte dene, en hızlısını kullan', 'Aynı ağ, Tailscale, tünel; yedek yol sıcak tutulur'),
      soon('Ağ değişince hemen yeniden bağlan', 'Adres değişikliği ve uyanmayla, ping kaçmasını beklemeden'),
      soon('Kesintide hiçbir şey kaybolmasın', 'Mesajlar sıraya girer bugün de; izin cevapları ve oturum henüz değil'),
      soon('Telefon da Tailscale’den bağlansın', 'Telefonda Tailscale açıksa tünele gerek kalmaz'),
    );
    rp.append(blk, tsb, how);
    return rp;
  }

  let root = null;
  function view(d) {
    const main = el('div', 'm-main');
    const m = pick.startsWith('m:') ? d.machines.find((x) => `m:${x.id}` === pick) : null;
    const p = pick.startsWith('p:') ? d.phones.find((x) => `p:${x.id}` === pick) : null;
    if (!m && !p) { pick = 'here'; }
    main.append(list(d), m ? machineView(d, m) : p ? phoneView(d, p) : hereView(d), right(d));
    return main;
  }
  function redraw() {
    if (!root || !data) { return; }
    // The hostname being typed stays as it is (the page is drawn again on every status change).
    const typing = root.querySelector ? root.querySelector('input.m-host') : null;
    const keep = typing && document.activeElement === typing ? typing.value : null;
    const next = view(data);
    root.replaceWith(next);
    root = next;
    const again = keep !== null && root.querySelector ? root.querySelector('input.m-host') : null;
    if (again) { again.value = keep; again.focus(); }
  }

  S.registerPanel(NAME, {
    kind: 'page',
    draw(d) { data = d; pick = d.machines[0] ? `m:${d.machines[0].id}` : 'here'; root = view(d); return root; },
    update(d) { if (!root || !root.isConnected) { return false; } data = d; redraw(); return true; },
  });
})();
