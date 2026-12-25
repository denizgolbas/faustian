/* 01 · İlk açılış: dil, tema, yoğunluk; Faustian 2 bulunduysa verileri taşıma.
   Sahip kararı (plan/13, xbk5ff): taşıyınca owner.json "faustian3" olur ve v2 çekilir; geri dönüş yolu açık.
   Dışa aktarma bir listedir; dışarıda kalanlar adıyla sayılır, sessiz eksik yok. */
(function () {
  const { t, ic, k, btn, seg, num, D } = F;

  const css = `
  .fr-wrap { flex: 1; min-height: 0; display: grid; grid-template-columns: 340px minmax(0, 1fr); background: var(--bg-1); }
  .fr-side { background: var(--bg-0); border-right: 1px solid var(--line-1); padding: var(--s8) var(--s6); display: flex; flex-direction: column; gap: var(--s6); }
  .fr-brand { display: flex; align-items: center; gap: 10px; }
  .fr-brand .mark { width: 28px; height: 28px; border-radius: 8px; font-size: 14px; background: var(--ember); color: var(--ember-on); }
  .fr-steps { display: flex; flex-direction: column; gap: 2px; }
  .fr-step { display: grid; grid-template-columns: 24px minmax(0, 1fr); gap: 2px 10px; padding: 8px 10px; border-radius: var(--r-md); color: var(--tx-2); }
  .fr-step .n { width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; font: var(--w-semi) var(--t-meta)/1 var(--font-ui); background: var(--bg-3); color: var(--tx-2); box-shadow: inset 0 0 0 1px var(--line-2); grid-row: 1 / 3; }
  .fr-step[aria-current="step"] { background: var(--bg-2); color: var(--tx-1); }
  .fr-step[aria-current="step"] .n { background: var(--ember); color: var(--ember-on); box-shadow: none; }
  .fr-step.done .n { background: var(--ok-soft); color: var(--ok); box-shadow: none; }
  .fr-step b { color: var(--tx-1); font-weight: var(--w-medium); }
  .fr-step span.d { font-size: var(--t-meta); color: var(--tx-2); }
  .fr-main { padding: var(--s8) var(--s10); display: flex; flex-direction: column; gap: var(--s5); min-height: 0; overflow: hidden; }
  .fr-main > header p { color: var(--tx-2); font-size: var(--t-read); line-height: var(--lh-read); margin-top: 6px; max-width: 680px; }
  .fr-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s4) var(--s6); }
  .fr-opt { display: flex; flex-direction: column; gap: 6px; align-items: flex-start; }
  .fr-mv { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 0; }
  .fr-mv > div { padding: 12px 14px; display: flex; flex-direction: column; gap: 6px; }
  .fr-mv > div + div { border-left: 1px solid var(--line-1); }
  .fr-li { display: grid; grid-template-columns: 16px minmax(0, 1fr) auto; gap: 8px; align-items: start; font-size: var(--t-ui); }
  .fr-li .ic { margin-top: 1px; }
  .fr-li small { display: block; color: var(--tx-2); font-size: var(--t-meta); line-height: var(--lh-meta); }
  .fr-foot { margin-top: auto; display: flex; align-items: center; gap: 8px; flex-wrap: wrap; padding-top: var(--s4); border-top: 1px solid var(--line-1); }
  .fr-prog { display: grid; grid-template-columns: 18px minmax(0, 1fr) 120px 72px; gap: 10px; align-items: center; padding: 9px 14px; border-bottom: 1px solid var(--line-1); }
  .fr-prog:last-child { border-bottom: 0; }
  .fr-prog .r { text-align: right; font-size: var(--t-meta); color: var(--tx-2); }
  .fr-preview { border-radius: var(--r-lg); border: 1px solid var(--line-2); background: var(--bg-1); overflow: hidden; display: grid; grid-template-columns: 76px 1fr; height: 150px; }
  .fr-preview .pr { background: var(--bg-0); border-right: 1px solid var(--line-1); padding: 8px 6px; display: flex; flex-direction: column; gap: 5px; }
  .fr-preview .pc { padding: 8px; display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .fr-preview .pp { background: var(--bg-2); border: 1px solid var(--line-1); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 4px; }
  `;

  const steps = (cur, hasV2 = true) => {
    const S = [
      ['1', t('Görünüm', 'Appearance'), t('Dil, tema, yoğunluk', 'Language, theme, density')],
      ...(hasV2 ? [['2', t('Faustian 2\'den taşı', 'Move from Faustian 2'), t('Sohbetler, projeler, ayarlar', 'Chats, projects, settings')]] : []),
      [hasV2 ? '3' : '2', t('Editörden içe aktar', 'Import from an editor'), t('Tema, tuşlar, ayarlar', 'Theme, keys, settings')],
      [hasV2 ? '4' : '3', t('Hesaplar', 'Accounts'), t('Ajan CLI\'larına giriş', 'Sign in to agent CLIs')],
    ];
    return `<ol class="fr-steps" aria-label="${t('Kurulum adımları', 'Setup steps')}">${S.map(([n, a, d], i) => `<li class="fr-step ${i < cur ? 'done' : ''}" ${i === cur ? 'aria-current="step"' : ''}><span class="n" aria-hidden="true">${i < cur ? ic('check', 'xs') : n}</span><b>${a}${i < cur ? `<span class="sr-only">, ${t('tamam', 'done')}</span>` : ''}</b><span class="d">${d}</span></li>`).join('')}</ol>`;
  };

  const preview = () => `<div class="fr-preview" aria-hidden="true">
      <div class="pr">${['c1', 'c2', 'c3', 'c4'].map(c => `<div class="row ${c}" style="gap:5px"><span class="av xs ${c}"></span>${F.skel('34px')}</div>`).join('')}</div>
      <div class="pc">${['c1', 'c2'].map(c => `<div class="pp ${c}" style="border-top:2px solid var(--c)">${F.skel('70%')}${F.skel('90%')}${F.skel('50%')}</div>`).join('')}</div></div>`;

  const side = (cur, hasV2) => `<aside class="fr-side" aria-label="${t('Kurulum', 'Setup')}">
      <div class="fr-brand"><span class="mark" aria-hidden="true">F</span><span class="t-h3">Faustian</span><span class="tag">3.0 Preview</span></div>
      ${steps(cur, hasV2)}
      <div class="col gap-3" style="margin-top:auto">${preview()}<p class="t-meta tx-2">${t('Her adım sonra Ayarlar\'dan ya da <span class="mono">faustian setup</span> ile değiştirilebilir.', 'Every step can be changed later in Settings or with <span class="mono">faustian setup</span>.')}</p></div>
    </aside>`;

  const appearance = () => `<section class="card" aria-labelledby="fr-ap"><div class="card-h"><h2 id="fr-ap" class="t-h3">${t('Görünüm', 'Appearance')}</h2><span class="tx-2 t-meta">${t('Sistem ayarı: koyu, Türkçe', 'System setting: dark, Turkish')}</span></div>
      <div class="card-b fr-grid">
        <div class="fr-opt"><span class="label">${t('Dil', 'Language')}</span>${seg(t('Dil', 'Language'), [['tr', 'Türkçe'], ['en', 'English'], ['sys', t('Sistem', 'System')]], F.EN ? 'en' : 'tr')}</div>
        <div class="fr-opt"><span class="label">${t('Tema', 'Theme')}</span>${seg(t('Tema', 'Theme'), [['sys', t('Sistem', 'System'), 'contrast'], ['dark', t('Koyu', 'Dark'), 'moon'], ['light', t('Açık', 'Light'), 'sun']], 'sys')}</div>
        <div class="fr-opt"><span class="label">${t('Yoğunluk', 'Density')}</span>${seg(t('Yoğunluk', 'Density'), [['c', t('Rahat', 'Comfortable')], ['k', t('Sıkı', 'Compact')]], 'c')}</div>
        <div class="fr-opt"><span class="label">${t('Yazı boyutu', 'Text size')}</span>${seg(t('Yazı boyutu', 'Text size'), [['12', '12'], ['13', '13'], ['15', '15'], ['18', '18']], '13')}</div>
      </div></section>`;

  const MOVE = (n) => [
    ['message', t('Sohbetler', 'Chats'), n.chats, t('kayıtlar, taslaklar, yıldız ve Önemli bayrakları', 'transcripts, drafts, stars and Important flags')],
    ['board', t('Projeler ve iş maddeleri', 'Projects and work items'), n.projects, t('plan dosyaları ve durumlar aynen', 'plan files and statuses as they are')],
    ['user', t('Hesap tanımları', 'Account entries'), n.accounts, t('ad, araç, varsayılan model, limitler', 'name, tool, default model, limits')],
    ['clock', t('Zamanlanmış işler', 'Scheduled jobs'), n.jobs, t('kurallar ve geçmiş özetleri', 'rules and run summaries')],
    ['sliders', t('Ayarlar', 'Settings'), n.settings, t('3 v2 ayarı aynı anlamla taşınır', 'includes 3 v2-only settings, same meaning')],
  ];
  const LEFT = (n) => [
    ['phone', t('Eşleşmiş telefonlar', 'Paired phones'), n.phones, t('güvenlik: yeni hub anahtarıyla yeniden eşlenir', 'security: re-paired with the new hub key')],
    ['key', t('Hub anahtarı', 'Hub key'), 1, t('v3 kendi anahtarını üretir', 'v3 creates its own key')],
    ['lock', t('Ajan oturumları (accounts/)', 'Agent sessions (accounts/)'), n.sessions, t('CLI\'lar bir kez yeniden giriş ister', 'CLIs ask to sign in once more')],
    ['folder', t('İş çalışma klasörleri (runs/)', 'Job run folders (runs/)'), n.runs, t('yerinde kalır, v3 okuyabilir', 'stay in place, v3 can read them')],
    ['refresh', t('Önbellekler', 'Caches'), n.cache, t('yeniden kurulur', 'rebuilt on demand')],
  ];
  const li = ([i, a, n, d], tone = 'tx-2') => `<li class="fr-li">${ic(i, 'sm ' + tone)}<span>${a}<small>${d}</small></span><span class="num tx-1 w-med">${n}</span></li>`;

  function v2card(n, o = {}) {
    return `<section class="card" aria-labelledby="fr-v2"><div class="card-h">${ic('box', 'sm ink-ember')}<h2 id="fr-v2" class="t-h3">${t('Faustian 2 bulundu', 'Faustian 2 found')}</h2><span class="tag">2.0.0-beta.22</span><span class="tx-2 t-meta ell">~/.faustian · ${n.size}</span>
        <span class="end">${o.selectable ? btn(t('Neyin taşınacağını seç', 'Choose what to move'), { sm: true, kind: 'ghost', icon: 'checks' }) : ''}</span></div>
      <div class="fr-mv">
        <div><span class="label">${t('Taşınacak', 'Will move')}</span><ul class="col gap-3">${MOVE(n).map(x => li(x, 'ink-ok')).join('')}</ul></div>
        <div><span class="label">${t('Taşınmayacak, adıyla', 'Will not move, by name')}</span><ul class="col gap-3">${LEFT(n).map(x => li(x)).join('')}</ul></div>
      </div>
      <div class="banner info" style="border-top:1px solid var(--line-1);border-bottom:0">${ic('info', 'sm')}<span>${t('Faustian 2\'nin dosyalarına dokunulmaz. Taşıyınca Faustian 2 bu verilerden çekilir; istersen Ayarlar → Faustian 2\'ye geri dön ile geri alırsın.', 'Faustian 2\'s files are not changed. After the move Faustian 2 steps back from this data; you can undo it in Settings → Return to Faustian 2.')}</span></div>
    </section>`;
  }

  const N1 = { chats: 46, projects: 5, accounts: 4, jobs: 3, settings: 38, phones: 2, sessions: 4, runs: '318 MB', cache: '1,1 GB', size: '1,9 GB' };
  const NM = { chats: num(1284), projects: 38, accounts: 12, jobs: 27, settings: 61, phones: 6, sessions: 12, runs: '4,7 GB', cache: '3,2 GB', size: '11,4 GB' };
  if (F.EN) { N1.cache = '1.1 GB'; N1.size = '1.9 GB'; NM.runs = '4.7 GB'; NM.cache = '3.2 GB'; NM.size = '11.4 GB'; }

  const page = (cur, hasV2, main) => F.win({
    rail: false, titlebar: { bare: true }, mainLabel: t('İlk açılış', 'First run'),
    body: `<div class="fr-wrap">${side(cur, hasV2)}<div class="fr-main">${main}</div></div>`,
  });

  const head = (h, p) => `<header><h1 class="t-h1">${h}</h1>${p ? `<p>${p}</p>` : ''}</header>`;

  function normal() {
    return page(0, true, `${head(t('Faustian\'a hoş geldin', 'Welcome to Faustian'), t('Çok sayıda kod ajanını yan yana çalıştıran editör. Önce görünümü seç; Faustian 2\'deki verilerini de tek adımda taşıyabilirsin.', 'The editor that runs many coding agents side by side. Pick how it looks; you can also bring your Faustian 2 data over in one step.'))}
      ${appearance()}${v2card(N1)}
      <div class="fr-foot">${btn(t('Taşı ve başla', 'Move and start'), { kind: 'primary', lg: true, kbd: '⌘↵' })}${btn(t('Taşımadan başla', 'Start without moving'), { lg: true })}<span class="grow"></span><span class="t-meta tx-2">${t('Taşıma yaklaşık 15 sn sürer', 'Moving takes about 15 s')}</span>${btn(t('Sonra karar ver', 'Decide later'), { kind: 'ghost' })}</div>`);
  }

  function bos() {
    return page(0, false, `${head(t('Faustian\'a hoş geldin', 'Welcome to Faustian'), t('Çok sayıda kod ajanını yan yana çalıştıran editör. Görünümü seç, sonra istersen kullandığın editörden tema ve tuşlarını getir.', 'The editor that runs many coding agents side by side. Pick how it looks, then bring your theme and keys from the editor you use if you like.'))}
      ${appearance()}
      <section class="card" aria-labelledby="fr-nf"><div class="card-h">${ic('search', 'sm tx-2')}<h2 id="fr-nf" class="t-h3">${t('Bu bilgisayarda Faustian 2 yok', 'No Faustian 2 on this computer')}</h2></div>
        <div class="card-b col gap-3"><p class="tx-2">${t('Taşınacak bir şey bulunmadı; temiz başlıyorsun. Faustian 2 başka bir klasördeyse yerini göster.', 'Nothing to move; you start clean. If Faustian 2 lives in another folder, point to it.')}</p>
          <div class="row">${btn(t('Klasör seç', 'Choose folder'), { icon: 'folder', sm: true })}<span class="t-meta tx-2">${t('ya da', 'or')} <span class="mono">faustian migrate --from &lt;${t('klasör', 'folder')}&gt;</span></span></div></div></section>
      <div class="fr-foot">${btn(t('Devam', 'Continue'), { kind: 'primary', lg: true, kbd: '⌘↵' })}<span class="grow"></span>${btn(t('Kurulumu atla', 'Skip setup'), { kind: 'ghost' })}</div>`);
  }

  function prog(rows) {
    return `<section class="card" aria-labelledby="fr-pg"><div class="card-h"><h2 id="fr-pg" class="t-h3">${t('Faustian 2\'den taşınıyor', 'Moving from Faustian 2')}</h2><span class="end t-meta tx-2 num">${t('9 sn kaldı', '9 s left')}</span></div>
      <div role="list">${rows.map(([i, a, p, r, st]) => `<div class="fr-prog" role="listitem">${st === 'done' ? ic('check', 'sm ink-ok') : st === 'run' ? '<span class="spin" aria-hidden="true"></span>' : st === 'err' ? ic('alert', 'sm ink-err') : ic(i, 'sm tx-2')}<span>${a}${st === 'done' ? `<span class="sr-only">, ${t('bitti', 'done')}</span>` : ''}</span><div class="progress" role="progressbar" aria-label="${F.esc(F.stripTags(a))}" aria-valuenow="${p}" aria-valuemin="0" aria-valuemax="100"><i style="width:${p}%;${st === 'done' ? 'background:var(--ok)' : st === 'err' ? 'background:var(--err)' : ''}"></i></div><span class="r num">${r}</span></div>`).join('')}</div></section>`;
  }

  function yukleniyor() {
    return page(1, true, `${head(t('Taşınıyor…', 'Moving…'), t('Faustian 2\'nin dosyalarına dokunmadan kopyalıyoruz. Uygulamayı kapatırsan taşıma kaldığı yerden sürer.', 'We copy without touching Faustian 2\'s files. If you close the app, the move resumes where it stopped.'))}
      ${prog([
        ['sliders', t('Ayarlar', 'Settings'), 100, '38 / 38', 'done'],
        ['user', t('Hesap tanımları', 'Account entries'), 100, '4 / 4', 'done'],
        ['board', t('Projeler ve iş maddeleri', 'Projects and work items'), 100, '5 / 5', 'done'],
        ['message', t('Sohbetler', 'Chats'), 67, '31 / 46', 'run'],
        ['clock', t('Zamanlanmış işler', 'Scheduled jobs'), 0, '0 / 3', 'wait'],
        ['file', t('Dışa aktarma raporu (export.json)', 'Export report (export.json)'), 0, '—', 'wait'],
      ])}
      <div class="row t-meta tx-2" role="status" aria-live="polite">${ic('message', 'sm')}<span>${t('Şimdi: “Ödeme akışı” sohbeti, 1.204 öğe', 'Now: “Checkout flow” chat, 1,204 items')}</span></div>
      <div class="fr-foot">${btn(t('Arka planda sürdür', 'Continue in background'), { kind: 'primary', lg: true })}${btn(t('Durdur', 'Stop'), { lg: true, kind: 'ghost' })}<span class="grow"></span><span class="t-meta tx-2">${t('Durdurursan taşınanlar kalır; geri kalanı sonra taşıyabilirsin.', 'If you stop, what moved stays; you can move the rest later.')}</span></div>`);
  }

  function hata() {
    return page(1, true, `${head(t('Taşıma bitti, 3 sohbet taşınamadı', 'Move finished, 3 chats could not be moved'), t('Geri kalan her şey taşındı. Taşınamayanlar Faustian 2\'de olduğu gibi duruyor; hiçbir şey silinmedi.', 'Everything else moved. The ones that failed are still in Faustian 2 as they were; nothing was deleted.'))}
      <div class="errbox" role="alert">${ic('alert', 'sm')}<div class="col gap-3"><b>${t('3 sohbet kaydı okunamadı', '3 chat transcripts could not be read')}</b>
        <ul class="col gap-1 t-ui">
          <li class="row"><span class="mono t-meta">harita-servisi</span><span>· ${t('“Karo sunucusu denemesi” — kayıt dosyası yarım (satır 812\'de kesik)', '“Tile server trial” — transcript file is truncated (cut at line 812)')}</span></li>
          <li class="row"><span class="mono t-meta">kumbara</span><span>· ${t('“Eski giriş akışı” — dosya başka bir süreç tarafından kilitli', '“Old sign-in flow” — file is locked by another process')}</span></li>
          <li class="row"><span class="mono t-meta">kumbara</span><span>· ${t('“Taslak: kur farkı” — izin yok (salt okunur klasör)', '“Draft: exchange gap” — permission denied (read-only folder)')}</span></li>
        </ul>
        <div class="row">${btn(t('Yeniden dene', 'Try again'), { kind: 'primary', sm: true, kbd: '⌘R' })}${btn(t('Raporu aç', 'Open report'), { sm: true, icon: 'file' })}${btn(t('Bunlarsız devam et', 'Continue without them'), { sm: true, kind: 'ghost' })}</div></div></div>
      ${prog([
        ['sliders', t('Ayarlar', 'Settings'), 100, '38 / 38', 'done'],
        ['user', t('Hesap tanımları', 'Account entries'), 100, '4 / 4', 'done'],
        ['board', t('Projeler ve iş maddeleri', 'Projects and work items'), 100, '5 / 5', 'done'],
        ['message', t('Sohbetler', 'Chats'), 93, '43 / 46', 'err'],
        ['clock', t('Zamanlanmış işler', 'Scheduled jobs'), 100, '3 / 3', 'done'],
      ]).replace(t('9 sn kaldı', '9 s left'), t('bitti · 14 sn', 'finished · 14 s'))}
      <div class="fr-foot">${btn(t('Devam', 'Continue'), { kind: 'primary', lg: true, kbd: '⌘↵' })}<span class="grow"></span><span class="t-meta tx-2">${t('Taşınamayanları sonra Ayarlar → Faustian 2\'den taşı ile yeniden deneyebilirsin.', 'You can retry the failed ones later in Settings → Move from Faustian 2.')}</span></div>`);
  }

  function cok() {
    return page(0, true, `${head(t('Faustian\'a hoş geldin', 'Welcome to Faustian'), t('Faustian 2\'de çok veri var. Hepsini taşıyabilir ya da neyin taşınacağını seçebilirsin; taşıma arka planda sürer, sen bu arada çalışabilirsin.', 'There is a lot of data in Faustian 2. Move everything or choose what to move; it runs in the background while you work.'))}
      ${appearance().replace('fr-grid', 'fr-grid" style="grid-template-columns:repeat(4,minmax(0,1fr))')}${v2card(NM, { selectable: true })}
      <div class="fr-foot">${btn(t('Taşı ve başla', 'Move and start'), { kind: 'primary', lg: true, kbd: '⌘↵' })}${btn(t('Taşımadan başla', 'Start without moving'), { lg: true })}<span class="grow"></span><span class="t-meta tx-2">${t('Tahmini süre 2–3 dk; arka planda', 'About 2–3 min; runs in the background')}</span>${btn(t('Sonra karar ver', 'Decide later'), { kind: 'ghost' })}</div>`);
  }

  // İçe aktarma ekranı (02) aynı kurulum çerçevesini kullanır.
  F.firstRun = { page, head, css };

  F.screen({
    id: 'ilk-acilis', no: '01', title: ['İlk açılış', 'First run'],
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok'], css,
    render: s => ({ normal, bos, yukleniyor, hata, cok })[s](),
  });
})();
