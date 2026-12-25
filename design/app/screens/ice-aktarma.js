/* 02 · İçe aktarma: VS Code, Cursor, VSCodium, Windsurf ve Faustian 2'den tema, tuşlar, ayarlar.
   Veri olarak gelir (plan/00 §1): eklenti çalıştırılmaz. Kapsam raporu neyin gelip neyin gelmediğini ve nedenini söyler. */
(function () {
  const { t, ic, k, btn, num } = F;

  const css = `
  /* v57vpn: uzun (sözde dil) metinde tablo kabın dışına taşmasın: hücreler sarılır */
  .ia .tbl th, .ia .tbl td { white-space: normal; }
  .ia .tbl td .btn { height: auto; min-height: var(--h-control-sm); white-space: normal; text-align: center; padding-block: 2px; }
  .ia { display: grid; grid-template-columns: 280px minmax(0, 1fr); gap: var(--s5); min-height: 0; flex: 1; }
  .ia-src { display: flex; flex-direction: column; gap: 6px; align-items: stretch; }
  .ia-src > .btn { align-self: flex-start; }
  .ia-s { display: grid; grid-template-columns: 16px 28px minmax(0, 1fr); gap: 2px 10px; align-items: center; padding: 10px 12px; border-radius: var(--r-md); background: var(--bg-2); border: 1px solid var(--line-1); }
  .ia-s[aria-current="true"] { border-color: var(--line-3); background: var(--bg-3); }
  .ia-s .lg { width: 28px; height: 28px; border-radius: 7px; display: grid; place-items: center; background: var(--bg-4); color: var(--tx-1); font: 700 11px/1 var(--font-ui); grid-row: 1 / 3; grid-column: 2; }
  .ia-s .check { grid-row: 1 / 3; }
  .ia-s .d { grid-column: 3; font-size: var(--t-meta); color: var(--tx-2); }
  .ia-s.off { background: transparent; }
  .ia-rep { display: flex; flex-direction: column; min-height: 0; overflow: hidden; }
  .ia-sum td:nth-child(n+2):nth-child(-n+4) { text-align: right; font-variant-numeric: tabular-nums; }
  .ia-sum th:nth-child(n+2):nth-child(-n+4) { text-align: right; }
  .ia-cov { display: inline-flex; align-items: center; gap: 8px; }
  .ia-cov .meter { width: 64px; }
  `;

  const SRC = (st = {}) => [
    { id: 'vsc', mark: 'VS', name: 'VS Code', d: st.vsc || t('Bulundu · profil: Varsayılan', 'Found · profile: Default'), on: true, cur: true },
    { id: 'cur', mark: 'Cu', name: 'Cursor', d: st.cur || t('Bulundu · 1 profil', 'Found · 1 profile'), on: st.curOn !== undefined ? st.curOn : 'mixed' },
    { id: 'vscm', mark: 'Vm', name: 'VSCodium', d: t('Bu bilgisayarda yok', 'Not on this computer'), off: true },
    { id: 'ws', mark: 'Ws', name: 'Windsurf', d: t('Bu bilgisayarda yok', 'Not on this computer'), off: true },
    { id: 'f2', mark: 'F2', name: 'Faustian 2', d: st.f2 || t('Ayarlar zaten taşındı', 'Settings already moved'), on: false },
  ];
  const sources = (list, o = {}) => `<section aria-labelledby="ia-sh" class="ia-src"><h2 id="ia-sh" class="label">${t('Kaynaklar', 'Sources')}</h2>
      <ul class="col gap-1">${list.map(s => `<li class="ia-s ${s.off ? 'off' : ''}" ${s.cur ? 'aria-current="true"' : ''}>${s.off ? '<span></span>' : s.spin ? '<span class="spin" aria-hidden="true"></span>' : s.err ? ic('alert', 'sm ink-err') : F.check(s.name, s.on)}<span class="lg" aria-hidden="true">${s.mark}</span><b class="w-med ${s.off ? 'tx-2' : ''}">${s.name}</b><span class="d ${s.err ? 'ink-err' : ''}">${s.d}</span></li>`).join('')}</ul>
      ${btn(t('Dosyadan seç…', 'Choose a file…'), { sm: true, kind: 'ghost', icon: 'file' })}
      <p class="t-meta tx-2">${t('settings.json, keybindings.json ya da renk teması (.json). CLI: <span class="mono">faustian import vscode</span>', 'settings.json, keybindings.json or a colour theme (.json). CLI: <span class="mono">faustian import vscode</span>')}</p></section>`;

  const cov = p => `<span class="ia-cov"><span class="meter ${p >= 80 ? 'ok' : p > 0 ? 'hi' : ''}" aria-hidden="true"><i style="width:${p}%"></i></span><span class="num">${F.pct(p)}</span></span>`;
  function summary(rows) {
    return `<table class="tbl ia-sum"><caption class="sr-only">${t('Kapsam özeti', 'Coverage summary')}</caption><thead><tr><th scope="col">${t('Tür', 'Kind')}</th><th scope="col">${t('Bulunan', 'Found')}</th><th scope="col">${t('Gelecek', 'Will import')}</th><th scope="col">${t('Gelmeyecek', 'Will not')}</th><th scope="col">${t('Kapsam', 'Coverage')}</th><th scope="col">${t('Neden', 'Why')}</th></tr></thead>
      <tbody>${rows.map(([i, n, f, y, w]) => `<tr><td><span class="row">${ic(i, 'sm tx-2')}${n}</span></td><td>${num(f)}</td><td class="ink-ok">${num(y)}</td><td>${num(f - y)}</td><td>${cov(f ? Math.round((y / f) * 100) : 0)}</td><td class="wrap t-meta tx-2">${w}</td></tr>`).join('')}</tbody></table>`;
  }
  const ROWS = [
    ['image', t('Renk teması', 'Colour theme'), 1, 1, t('“Gece Mavisi” belirteçlere eşlendi; 6 renk karşılıksız, en yakını alındı', '“Night Blue” mapped to tokens; 6 colours had no match, nearest used')],
    ['keyboard', t('Tuşlar', 'Keybindings'), 142, 128, t('9 tanesi Faustian\'ın ayrılmış tuşuyla çakışıyor; 5 tanesi eklenti komutu', '9 clash with Faustian\'s reserved keys; 5 are extension commands')],
    ['sliders', t('Ayarlar', 'Settings'), 64, 51, t('13 eklenti ayarı ya da v3\'te karşılığı yok', '13 are extension settings or have no v3 equivalent')],
    ['code', t('Kod parçacıkları', 'Snippets'), 12, 12, t('Hepsi geliyor', 'All of them')],
    ['box', t('Eklentiler', 'Extensions'), 23, 0, t('Çalıştırılmaz (v3\'te eklenti katmanı yok). 18\'inin dil desteği zaten içeride', 'Not run (no extension layer in v3). 18 have built-in language support already')],
  ];
  const CONFLICTS = [
    ['⌘I', t('Satır içi sohbet', 'Inline chat'), t('Bekleyenler', 'Waiting on you'), { text: t('tuşsuz; yerine ⌘L', 'no key; use ⌘L') }],
    ['⌘K', t('Akor başlangıcı', 'Chord prefix'), t('Komut paleti (akorlar boş paletten tamamlanır)', 'Command palette (chords complete from the empty palette)'), null],
    ['⌘N', t('Yeni dosya', 'New file'), t('Yeni ajan', 'New agent'), '⌃⌥⌘N'],
    ['⌘1', t('1. düzenleyici grubu', 'Editor group 1'), t('1. sohbete git', 'Go to chat 1'), { text: '⌘K ⌘← / ⌘K ⌘→' }],
  ];
  function conflicts(list, extra = 0) {
    return `<section class="card" aria-labelledby="ia-cf" style="flex:none"><div class="card-h"><h3 id="ia-cf" class="t-h3">${t('Çakışan tuşlar', 'Clashing keys')}</h3><span class="tag ember">${list.length + extra}</span><span class="tx-2 t-meta">${t('Faustian\'ın tuşu kalır; seninkini başka tuşa taşıyabilirsin', 'Faustian\'s key wins; you can move yours to another key')}</span></div>
      <table class="tbl"><thead><tr><th scope="col">${t('Tuş', 'Key')}</th><th scope="col">${t('Editörde', 'In your editor')}</th><th scope="col">${t('Faustian\'da', 'In Faustian')}</th><th scope="col">${t('Öneri', 'Suggestion')}</th></tr></thead>
      <tbody>${list.map(([key, a, b, mv]) => `<tr><td>${k(key)}<span class="sr-only">${key}</span></td><td>${a}</td><td>${b}</td><td>${mv && mv.text ? `<span class="t-meta tx-2">${mv.text}</span>` : mv ? btn(t(`${mv} tuşuna taşı`, `Move to ${mv}`), { sm: true }) : `<span class="t-meta tx-2">${t('değişiklik gerekmez', 'no change needed')}</span>`}</td></tr>`).join('')}
      ${extra ? `<tr><td colspan="4">${btn(t(`${extra} çakışma daha`, `${extra} more clashes`), { sm: true, kind: 'ghost', icon: 'chev-d' })}</td></tr>` : ''}</tbody></table></section>`;
  }

  const tabs = sel => `<div class="htabs" role="tablist" aria-label="${t('Rapor', 'Report')}">${[['o', t('Özet', 'Summary')], ['k', t('Tuşlar', 'Keys')], ['s', t('Ayarlar', 'Settings')], ['e', t('Eklentiler', 'Extensions')]].map(([v, x]) => `<button type="button" role="tab" class="htab" aria-selected="${v === sel}">${x}</button>`).join('')}</div>`;

  function report(rows, o = {}) {
    const total = rows.reduce((s, r) => s + r[3], 0);
    return `<section class="ia-rep col gap-4" aria-labelledby="ia-rh"><div class="row"><h2 id="ia-rh" class="t-h3">${t('Kapsam raporu', 'Coverage report')}</h2><span class="tx-2 t-meta">${o.src || 'VS Code · ' + t('Varsayılan', 'Default')}</span></div>
      ${tabs('o')}
      <div class="card" style="flex:none">${summary(rows)}</div>
      ${o.noConflicts ? '' : conflicts(CONFLICTS, o.moreConflicts || 5)}
      <div class="fr-foot">${btn(t(`İçe aktar (${num(total)} öğe)`, `Import (${num(total)} items)`), { kind: 'primary', lg: true, kbd: '⌘↵' })}${btn(t('Raporu kaydet', 'Save report'), { icon: 'download' })}<span class="grow"></span><span class="t-meta tx-2">${t('Geri alınabilir: Ayarlar → İçe aktarılanlar', 'Can be undone: Settings → Imported')}</span>${btn(t('Atla', 'Skip'), { kind: 'ghost' })}</div></section>`;
  }

  const frame = (main) => F.firstRun.page(2, true, `${F.firstRun.head(t('Editörden içe aktar', 'Import from an editor'), t('Tema, tuşlar ve ayarlar veri olarak gelir. Eklentiler çalıştırılmaz; v3\'te VS Code eklenti katmanı yok, dil desteği içeride.', 'Theme, keys and settings come in as data. Extensions are not run; v3 has no VS Code extension layer, language support is built in.'))}${main}`);

  function normal() { return frame(`<div class="ia">${sources(SRC())}${report(ROWS)}</div>`); }

  function bos() {
    const list = SRC().map(s => ({ ...s, off: true, cur: false, d: t('Bu bilgisayarda yok', 'Not on this computer') }));
    return frame(`<div class="ia">${sources(list)}<section class="card col" aria-labelledby="ia-e" style="min-height:0">${F.empty({ icon: 'search', title: t('İçe aktarılacak editör bulunamadı', 'No editor found to import from'), text: t('VS Code ailesinden bir editörün ayar klasörü bulunamadı. Ayar dosyalarını kendin seçebilir ya da bu adımı atlayabilirsin; Faustian kendi varsayılanlarıyla açılır.', 'No settings folder from a VS Code-family editor was found. Choose the settings files yourself or skip this step; Faustian opens with its own defaults.'), acts: `${btn(t('Dosyadan seç…', 'Choose a file…'), { kind: 'primary', icon: 'file' })}${btn(t('Atla', 'Skip'), { kbd: '⌘↵' })}` }).replace('<h2>', '<h2 id="ia-e">')}</section></div>`);
  }

  function yukleniyor() {
    const list = SRC().map(s => (s.off ? s : { ...s, spin: s.id !== 'vsc', on: true, d: s.id === 'vsc' ? t('Okundu · 142 tuş, 64 ayar', 'Read · 142 keys, 64 settings') : t('Okunuyor…', 'Reading…') }));
    return frame(`<div class="ia">${sources(list)}<section class="ia-rep col gap-4" aria-labelledby="ia-l" aria-busy="true"><div class="row"><h2 id="ia-l" class="t-h3">${t('Kapsam raporu hazırlanıyor', 'Preparing the coverage report')}</h2><span class="spin" aria-hidden="true"></span></div>
      <div class="card">${F.loadingBlock(t('Rapor hazırlanıyor', 'Preparing report'))}</div>
      <p class="t-meta tx-2" role="status">${t('Cursor ayarları okunuyor (2 / 3 dosya). Hiçbir dosya değiştirilmez.', 'Reading Cursor settings (2 / 3 files). No file is changed.')}</p></section></div>`);
  }

  function hata() {
    const list = SRC({ cur: t('settings.json okunamadı', 'settings.json could not be read') }).map(s => (s.id === 'cur' ? { ...s, err: true } : s));
    return frame(`<div class="ia">${sources(list)}<div class="col gap-4" style="min-height:0">
      <div class="errbox" role="alert">${ic('alert', 'sm')}<div class="col gap-3"><b>${t('Cursor: settings.json bozuk', 'Cursor: settings.json is malformed')}</b>
        <span class="t-ui">${t('Satır 48, sütun 3: virgül bekleniyordu. Bu dosyadaki 37 ayar gelmeyecek; tuşlar ve tema yine de gelebilir.', 'Line 48, column 3: expected a comma. The 37 settings in this file will not import; keys and theme still can.')}</span>
        <pre class="mono t-meta" style="background:var(--bg-1);border:1px solid var(--line-1);border-radius:var(--r-sm);padding:6px 10px">47   "editor.fontSize": 14
48   "editor.tabSize": 2</pre>
        <div class="row">${btn(t('Dosyayı aç', 'Open file'), { sm: true, icon: 'external' })}${btn(t('Yeniden oku', 'Read again'), { sm: true, kbd: '⌘R' })}${btn(t('Bu dosyayı atla', 'Skip this file'), { sm: true, kind: 'ghost' })}</div></div></div>
      ${report(ROWS, { noConflicts: true })}</div></div>`.replace('class="ia-rep col gap-4"', 'class="ia-rep col gap-4" style="flex:1"'));
  }

  function cok() {
    const rows = [
      ['image', t('Renk teması', 'Colour theme'), 3, 3, t('3 tema; 1\'i varsayılan, 2\'si tema listesinde', '3 themes; 1 default, 2 in the theme list')],
      ['keyboard', t('Tuşlar', 'Keybindings'), 386, 341, t('27 çakışma, 18 eklenti komutu', '27 clashes, 18 extension commands')],
      ['sliders', t('Ayarlar', 'Settings'), 212, 158, t('54 eklenti ayarı ya da karşılığı yok', '54 extension settings or no equivalent')],
      ['code', t('Kod parçacıkları', 'Snippets'), 96, 96, t('Hepsi geliyor', 'All of them')],
      ['box', t('Eklentiler', 'Extensions'), 74, 0, t('Çalıştırılmaz; 41\'inin dil desteği içeride, 33\'ünün karşılığı yok', 'Not run; 41 have built-in language support, 33 have no equivalent')],
    ];
    const list = SRC({ vsc: t('Bulundu · 4 profil · Varsayılan ▾', 'Found · 4 profiles · Default ▾'), curOn: true });
    return frame(`<div class="ia">${sources(list)}${report(rows, { src: 'VS Code · ' + t('4 profil', '4 profiles') + ' + Cursor', moreConflicts: 23 })}</div>`);
  }

  F.screen({
    id: 'ice-aktarma', no: '02', title: ['İçe aktarma', 'Import'],
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok'], css: (F.firstRun ? F.firstRun.css : '') + css,
    render: s => ({ normal, bos, yukleniyor, hata, cok })[s](),
  });
})();
