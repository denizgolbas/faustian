/* 17 · Komut paleti (⌘K). 640 px; önekler: > eylem · @ ajan · # dosya · ! iş. Son satır her zaman "Ajana iş ver".
   ⌘⇧P paleti '>' kipinde açar. Üst üste çizim kuralı: palet açıkken alttaki web adaları (sohbetler)
   son karelerinin donuk görüntüsüyle değişir; yerel palet canlı bir web görünümünün üstüne çizilmez. */
(function () {
  const { t, ic, k, btn, ib, st, av, D, esc } = F;

  const css = `
  .pal-wrap { position: absolute; inset: 0; z-index: 21; display: flex; justify-content: center; align-items: flex-start; padding-top: 64px; gap: 10px; pointer-events: none; }
  .pal-wrap > * { pointer-events: auto; }
  .pal { width: 640px; flex: none; background: var(--bg-2); border-radius: var(--r-lg); box-shadow: var(--shadow-3); display: flex; flex-direction: column; overflow: hidden; max-height: 640px; }
  .pal-in { display: flex; align-items: center; gap: 10px; height: 52px; padding: 0 14px; border-bottom: 1px solid var(--line-1); flex: none; }
  .pal-in input { flex: 1; min-width: 0; background: none; border: 0; font-size: var(--t-h3); color: var(--tx-1); }
  .pal-in input::placeholder { color: var(--tx-3); opacity: 1; }
  .pfx { display: inline-flex; align-items: center; height: 24px; padding: 0 8px; border-radius: var(--r-sm); background: var(--bg-4); color: var(--tx-1); font: var(--w-semi) var(--t-ui) var(--font-mono); flex: none; }
  .pal-pfx { display: flex; align-items: center; gap: 6px; padding: 8px 12px; border-bottom: 1px solid var(--line-1); flex: none; flex-wrap: wrap; }
  .pal-pfx .chip .mono { font-size: var(--t-meta); color: var(--tx-1); font-weight: var(--w-semi); }
  .pal-list { flex: 1; min-height: 0; overflow: hidden; padding: 6px; display: flex; flex-direction: column; gap: 1px; }
  .pal-grp { padding: 8px 8px 4px; color: var(--tx-2); font-size: var(--t-meta); font-weight: var(--w-semi); display: flex; align-items: center; gap: 6px; white-space: nowrap; }
  .pal-grp .end { margin-left: auto; font-weight: var(--w-regular); }
  .opt-row { display: flex; align-items: center; gap: 10px; min-height: 34px; padding: 4px 8px; border-radius: var(--r-sm); color: var(--tx-1); white-space: nowrap; min-width: 0; }
  .opt-row[aria-selected="true"] { background: var(--bg-3); box-shadow: inset 2px 0 0 var(--focus), inset 0 0 0 1px var(--line-2); }
  .opt-row > .ic { color: var(--tx-2); }
  .opt-row .tt { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .opt-row .mt { color: var(--tx-2); font-size: var(--t-meta); min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .opt-row .end { margin-left: auto; display: inline-flex; align-items: center; gap: 6px; flex: none; }
  .opt-row mark { background: none; color: var(--ember-ink); font-weight: var(--w-semi); }
  .opt-row.give { border-top: 1px solid var(--line-1); border-radius: 0 0 var(--r-sm) var(--r-sm); margin-top: 4px; }
  .opt-row.give > .ic { color: var(--ember-ink); }
  .opt-row.more { color: var(--tx-2); font-size: var(--t-meta); min-height: 26px; }
  .pal-foot { display: flex; align-items: center; gap: 12px; padding: 8px 12px; border-top: 1px solid var(--line-1); background: var(--bg-1); color: var(--tx-2); font-size: var(--t-meta); flex: none; white-space: nowrap; flex-wrap: wrap; }
  .pal-foot span { display: inline-flex; align-items: center; gap: 4px; }
  .pal-prev { width: 340px; flex: none; background: var(--bg-2); border-radius: var(--r-lg); box-shadow: var(--shadow-3); display: flex; flex-direction: column; overflow: hidden; max-height: 640px; }
  .pal-prev .hd { display: flex; align-items: center; gap: 8px; padding: 12px 14px; border-bottom: 1px solid var(--line-1); white-space: nowrap; }
  .pal-prev .bd { padding: 12px 14px; display: flex; flex-direction: column; gap: 10px; min-height: 0; overflow: hidden; }
  .pal-warn { display: flex; align-items: center; gap: 8px; margin: 8px 12px 0; padding: 6px 8px; border-radius: var(--r-sm); background: var(--halt-soft); color: var(--tx-1); font-size: var(--t-meta); flex-wrap: wrap; }
  .pal-warn > .ic { color: var(--halt); }
  `;

  let oid = 0;
  /** Seçenek satırı (role=option). */
  function opt(o) {
    const id = 'po' + (++oid);
    return `<div role="option" id="${id}" class="opt-row ${o.cls || ''}" aria-selected="${o.sel ? 'true' : 'false'}" ${o.kbd ? `aria-keyshortcuts="${F.ks(o.kbd)}"` : ''}>
      ${o.av || ic(o.icon || 'dot', 'sm')}<span class="tt">${o.title}</span>${o.meta ? `<span class="mt">${o.meta}</span>` : ''}<span class="end">${o.end || ''}${o.kbd ? k(o.kbd) : ''}</span></div>`;
  }
  const grp = (label, rows, end = '') => `<div role="group" aria-label="${esc(F.stripTags(label))}"><div class="pal-grp" aria-hidden="true">${label}${end ? `<span class="end">${end}</span>` : ''}</div>${rows.join('')}</div>`;
  const hl = (s, q) => (q ? s.replace(new RegExp(`(${q})`, 'i'), '<mark>$1</mark>') : s);

  function giveRow(q, sel) {
    return opt({ cls: 'give', icon: 'spark', sel, title: q ? t(`Ajana iş ver: “${q}”`, `Give an agent a task: “${q}”`) : t('Ajana iş ver…', 'Give an agent a task…'), meta: t('Otomatik · uygun hesap ve model seçilir', 'Automatic · picks a suitable account and model'), kbd: '⌘↵' });
  }

  function palette(o) {
    oid = 0;
    const q = o.q || '';
    const prefixes = [['>', t('eylem', 'action')], ['@', t('ajan', 'agent')], ['#', t('dosya', 'file')], ['!', t('iş', 'job')]];
    return `<div class="pal" role="dialog" aria-modal="true" aria-label="${o.mode === '>' ? t('Komut çubuğu', 'Command bar') : t('Komut paleti', 'Command palette')}">
      <div class="pal-in">${o.mode ? `<span class="pfx" aria-hidden="true">${o.mode}</span>` : ic('search', 'tx-2')}
        <input role="combobox" aria-expanded="true" aria-controls="pal-lb" aria-autocomplete="list" aria-activedescendant="po1" aria-label="${o.mode === '>' ? t('Eylem ara', 'Search actions') : t('Ara, komut, ajana iş ver', 'Search, command, give a task')}" value="${esc(q)}" placeholder="${o.mode === '>' ? t('Eylem adı yaz…', 'Type an action name…') : t('Ajan, dosya, eylem, iş ara ya da ajana iş ver…', 'Search agents, files, actions, jobs or give a task…')}">
        ${o.spin ? '<span class="spin" aria-hidden="true"></span>' : ''}${k('Esc')}</div>
      ${o.mode ? '' : `<div class="pal-pfx" role="group" aria-label="${t('Önekler', 'Prefixes')}">${prefixes.map(([p, n]) => `<button type="button" class="chip"><span class="mono">${p}</span>${n}</button>`).join('')}<span class="t-meta tx-2 ml-auto">${t('Önekle tek türde ara', 'Use a prefix to search one kind')}</span></div>`}
      ${o.before || ''}<div class="pal-list" role="listbox" id="pal-lb" aria-label="${t('Sonuçlar', 'Results')}">${o.list}</div>
      <div class="pal-foot" aria-hidden="true"><span>${k('↑')}${k('↓')} ${t('gez', 'move')}</span><span>${k('↵')} ${t('aç', 'open')}</span><span>${k('⌘↵')} ${t('ajana iş ver', 'give as task')}</span><span>${k('⌥↵')} ${t('yan bölmede aç', 'open in split')}</span><span>${k('Tab')} ${t('önizle', 'preview')}</span></div>
    </div>`;
  }

  function preview(o) {
    return `<aside class="pal-prev" aria-label="${t('Önizleme', 'Preview')}"><div class="hd">${o.head}</div><div class="bd">${o.body}</div></aside>`;
  }

  /** Alttaki ekran: ajanlar ızgarası; palet açıkken etkileşimsiz (inert) ve adalar donuk. */
  function base() {
    const html = F.screens.ajanlar.render('normal');
    return html.replace('<div class="win">', '<div class="win" inert>');
  }
  const frozenNote = () => F.note(t('Palet açıkken alttaki sohbet adaları son karelerinin donuk görüntüsüyle yer değiştirir: web görünümünün üstüne yerel öğe çizilmez. Kapanınca canlı ada geri gelir (≤ 1 kare).', 'While the palette is open the chat islands below are swapped for frozen snapshots: nothing native is drawn over a live web view. They come back live when it closes (≤ 1 frame).'), 'left:300px;bottom:24px;max-width:460px');

  function screenWith(pal, prev) {
    return base() + `<div class="scrim" aria-hidden="true"></div><div class="pal-wrap">${pal}${prev || ''}</div>` + frozenNote();
  }

  const A = id => D.chat(id);
  const agentOpt = (c, o = {}) => opt({ av: `<span class="av xs ${c.c}" aria-hidden="true">${c.ini}</span>`, title: hl(c.name, o.q), meta: `${c.line}`, end: st(c.state, D.STATE_TEXT[c.state]()), kbd: o.kbd === false ? null : c.key, sel: o.sel });
  const fileOpt = (path, o = {}) => opt({ icon: 'file', title: hl(path.split('/').pop(), o.q), meta: path, end: o.end, sel: o.sel });
  const actOpt = (title, kbd, icon, o = {}) => opt({ icon, title: hl(title, o.q), meta: o.meta, kbd, sel: o.sel });
  const jobOpt = (title, meta, o = {}) => opt({ icon: 'clock', title: hl(title, o.q), meta, sel: o.sel });

  function agentPreview(c) {
    return preview({
      head: `${F.av(c, 'sm')}<b>${c.name}</b><span class="grow"></span>${st(c.state, D.STATE_TEXT[c.state]())}`,
      body: `<dl class="kv"><dt>${t('Hesap', 'Account')}</dt><dd>${c.accName}</dd><dt>${t('Model', 'Model')}</dt><dd>${c.model} · ${t('efor', 'effort')} ${c.effort}</dd><dt>${t('Dal', 'Branch')}</dt><dd><span class="wt">${ic('branch', 'xs')}<span class="ell">${c.wt}</span></span></dd></dl>
        <div class="hr"></div>
        <div class="steps" style="font-size:var(--t-meta)">${(c.id === 'harita' ? [['search', t('Aradı', 'Searched'), 'useMarkers', ''], ['eye', t('Okuyor', 'Reading'), 'harita/MapView.tsx', 'live']] : [['pencil', t('Düzenledi', 'Edited'), 'para/yuvarla.ts', ''], ['pencil', t('Düzenliyor', 'Editing'), 'sepet/sepet.ts', 'live']]).map(([i, v, f, l]) => `<div class="step ${l} ${c.c}">${ic(i, 'xs')}<span class="v">${v}</span><span class="f">${f}</span></div>`).join('')}</div>
        <p class="t-meta tx-2">${t('↵ ile odakta aç, ⌥↵ ile yan bölmeye koy.', '↵ opens it in focus, ⌥↵ puts it in a split.')}</p>`,
    });
  }

  function normal() {
    const list = [
      grp(t('Son kullanılanlar', 'Recent'), [
        agentOpt(A('odeme'), { sel: true }), agentOpt(A('test')),
        fileOpt('kumbara/src/sepet/sepet.ts'),
        actOpt(t('Düzen: Izgara', 'Layout: Grid'), '⌥⌘1', 'grid'),
      ]),
      grp(t('Önerilen', 'Suggested'), [
        actOpt(t('Bekleyenleri aç', 'Open Waiting on you'), '⌘I', 'inbox', { meta: t('3 bekleyen', '3 waiting') }),
        actOpt(t('Bitenleri incele', 'Review finished work'), '⌃⌘4', 'diff', { meta: t('7 değişiklik', '7 changes') }),
      ]),
      giveRow('', false),
    ].join('');
    return screenWith(palette({ list }), agentPreview(A('odeme')));
  }

  function empty() {
    const q = t('ödeme iadesi', 'payment refund');
    const before = `<div class="empty" style="padding:18px 8px 6px;flex:none" role="status"><h2>${t(`“${q}” için sonuç yok`, `No results for “${q}”`)}</h2><p class="t-meta">${t('Ajan, dosya adı, eylem ve işlerde arandı.', 'Searched agents, file names, actions and jobs.')}</p></div>`;
    const list = `${grp(t('Bunun yerine', 'Instead'), [
        giveRow(q, true),
        actOpt(t(`Dosya içeriğinde ara: “${q}”`, `Search file contents: “${q}”`), '⌘⇧F', 'search'),
        actOpt(t(`Ajana sor: “${q}” nerede yapılıyor?`, `Ask an agent: where is “${q}” handled?`), null, 'question'),
      ])}`;
    return screenWith(palette({ q, list, before }));
  }

  function loading() {
    const q = 'sepet';
    const list = [
      grp(t('Ajanlar', 'Agents'), [agentOpt(A('odeme'), { q, sel: true })]),
      grp(t('Dosyalar', 'Files'), [fileOpt('kumbara/src/sepet/sepet.ts', { q }), fileOpt('kumbara/src/sepet/SepetListesi.tsx', { q }),
        ]),
      grp(t('Eylemler', 'Actions'), [actOpt(t('Sepet testlerini çalıştır', 'Run cart tests'), null, 'play', { q, meta: 'pnpm test sepet' })]),
      giveRow(q, false),
    ].join('');
    const before = `<div class="row t-meta tx-2" role="status" style="padding:8px 14px;border-bottom:1px solid var(--line-1)"><span class="spin" aria-hidden="true"></span><span>${t('Dosya dizini hazırlanıyor · 12.400 / 50.000 · sonuçlar geldikçe eklenir', 'Building the file index · 12,400 / 50,000 · results are added as they arrive')}</span><div class="progress grow"><i style="width:25%"></i></div></div>`;
    return screenWith(palette({ q, list, spin: true, before }));
  }

  function error() {
    const q = 'harita';
    const list = [
      grp(t('Ajanlar', 'Agents'), [agentOpt(A('harita'), { q, sel: true })]),
      grp(t('Dosyalar', 'Files'), [fileOpt('harita-servisi/src/harita/MapView.tsx', { q }), fileOpt('harita-servisi/src/harita/useMarkers.ts', { q })]),
      grp(t('İşler', 'Jobs'), [jobOpt(t('Gece harita karoları', 'Nightly map tiles'), t('her gün 03:00 · son: başarılı', 'daily 03:00 · last: succeeded'), { q })]),
      giveRow(q, false),
    ].join('');
    const before = `<div class="pal-warn" role="alert">${ic('alert', 'sm')}<span class="grow">${t('ofis-linux\'taki sohbetler alınamadı (bağlantı zaman aşımı); yalnız bu bilgisayardakiler gösteriliyor.', 'Chats on ofis-linux could not be fetched (connection timed out); showing this computer only.')}</span><button type="button" class="btn sm">${t('Yeniden dene', 'Try again')}</button></div>`;
    return screenWith(palette({ q, list, before }), agentPreview(A('harita')));
  }

  function many() {
    const q = 'test';
    const files = ['kumbara/src/api/odeme.test.ts', 'kumbara/src/sepet/sepet.test.ts', 'kumbara/src/form/odak.test.tsx', 'harita-servisi/src/harita/marker.test.ts'];
    const list = [
      grp(t('Ajanlar', 'Agents'), [agentOpt(A('test'), { q, sel: true }), agentOpt(D.MANY[16], { q, kbd: false })], t('2', '2')),
      grp(t('Dosyalar', 'Files'), files.map(f => fileOpt(f, { q })).concat(`<div role="option" aria-selected="false" class="opt-row more" id="pomore">${ic('chev-d', 'xs')}${t('+ 214 dosya daha · # ile yalnız dosyalarda ara', '+ 214 more files · use # to search files only')}</div>`), '218'),
      grp(t('Eylemler', 'Actions'), [actOpt(t('Testleri çalıştır', 'Run tests'), null, 'play', { q, meta: t('kumbara · pnpm test', 'kumbara · pnpm test') }), actOpt(t('Düşen testleri ajana ver', 'Give failing tests to an agent'), null, 'spark', { q })], '6'),
      grp(t('İşler', 'Jobs'), [jobOpt(t('Gece testleri', 'Nightly tests'), t('her gün 02:00 · son: 3 hata', 'daily 02:00 · last: 3 failures'), { q })], '3'),
      giveRow(q, false),
    ].join('');
    return screenWith(palette({ q, list }), preview({
      head: `${ic('file', 'sm tx-2')}<b class="mono" style="font-size:12px">odeme.test.ts</b><span class="grow"></span><span class="t-meta tx-2">kumbara/src/api</span>`,
      body: `<div class="code" style="background:var(--bg-1);border-radius:var(--r-sm);padding:6px 0;font-size:11.5px">
        ${[["12", `<span class="k">it</span>(<span class="s">'indirimli toplamı yuvarlar'</span>, () => {`], ["13", `  saat.<span class="fn">ilerlet</span>(<span class="nu">30_000</span>);`], ["14", `  <span class="k">const</span> t = <span class="fn">sepetToplami</span>(sepet);`], ["15", `  <span class="fn">expect</span>(t).<span class="fn">toBe</span>(<span class="nu">224.91</span>);`], ["16", `});`]].map(([n, l]) => `<div class="l"><span></span><span class="n">${n}</span><span>${l}</span></div>`).join('')}</div>
        <p class="t-meta tx-2">${t('Son değiştiren: Test onarımı (ajan), 2 dk önce', 'Last changed by: Flaky test fix (agent), 2 min ago')}</p>`,
    }));
  }

  function commandMode() {
    const rows = [
      [t('Yeni ajan', 'New agent'), '⌘N', 'plus'], [t('Yeni sohbet', 'New chat'), '⌘J', 'message'], [t('Yeni sohbet, yeni bölmede', 'New chat in a new pane'), '⌘⇧J', 'split'], [t('Bekleyenleri aç', 'Open Waiting on you'), '⌘I', 'inbox'], [t('Düzen: Izgara', 'Layout: Grid'), '⌥⌘1', 'grid'], [t('Düzen: Yığın', 'Layout: Stack'), '⌥⌘2', 'stack'],
      [t('Düzen: Odak', 'Layout: Focus'), '⌥⌘3', 'focus'], [t('Düzeni kaydet…', 'Save layout…'), null, 'layers'], [t('Rayı sağa al', 'Move rail to the right'), null, 'sidebar'], [t('Terminali aç/kapat', 'Toggle terminal'), '⌃`', 'terminal'],
      [t('Tema: açık', 'Theme: light'), null, 'sun'], [t('Ajanı durdur', 'Stop agent'), '⌘.', 'stop'],
    ];
    const list = [
      grp(t('Faustian eylemleri', 'Faustian actions'), rows.map(([n, kb, i], idx) => actOpt(n, kb, i, { sel: idx === 0 }))),
      `<div class="row t-meta tx-2" style="padding:8px 10px">${ic('info', 'xs')}${t('Kod odaktayken editörün komutları da bu listede.', 'With Code focused, editor commands are in this list too.')}</div>`,
    ].join('');
    return screenWith(palette({ mode: '>', list }));
  }

  F.screen({
    id: 'komut-paleti', no: '17', title: ['Komut paleti', 'Command palette'], css,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok', 'komut'],
    extra: { komut: ['Komut çubuğu (⌘⇧P)', 'Command bar (⌘⇧P)'] },
    render: s => ({ normal, bos: empty, yukleniyor: loading, hata: error, cok: many, komut: commandMode })[s](),
  });
})();
