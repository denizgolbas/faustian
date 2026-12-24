/* 18 · Eşleştirme: telefon (QR + kod) ve bilgisayar. Bağlantı yolu seçicisi cihaz başına (plan/13):
   Otomatik (aynı Wi-Fi → iroh → Cloudflare), Yalnız aynı Wi-Fi, iroh, Cloudflare hızlı tünel, Cloudflare adlı tünel.
   Rozetler: "Wi-Fi", "iroh doğrudan", "iroh röle", "Cloudflare". "Cloudflare yedeğini önceden hazırla" seçicisi.
   Zorlanan yol başarısızsa sessizce başka yola geçilmez; nedeni yazılır, "Otomatik'e dön" önerilir. */
(function () {
  const { t, ic, k, btn, D } = F;

  const css = `
  .es { flex: 1; min-height: 0; overflow: hidden; padding: var(--s5) var(--s6); display: grid; grid-template-columns: 400px minmax(0, 1fr); gap: var(--s5); }
  .es-l { display: flex; flex-direction: column; gap: var(--s4); min-height: 0; }
  .es-r { display: flex; flex-direction: column; gap: var(--s4); min-height: 0; min-width: 0; }
  .qr-wrap { display: grid; grid-template-columns: 176px minmax(0, 1fr); gap: 16px; align-items: start; }
  .qr { width: 176px; height: 176px; padding: 10px; border-radius: var(--r-md); color: var(--tx-1); background: var(--bg-2); box-shadow: inset 0 0 0 1px var(--line-2); }
  [data-theme="dark"] .qr { color: var(--bg-0); background: var(--tx-1); box-shadow: none; }
  .qr svg { width: 100%; height: 100%; display: block; --qr-bg: var(--bg-2); }
  [data-theme="dark"] .qr svg { --qr-bg: var(--tx-1); }
  .qr.wait { display: grid; place-items: center; color: var(--tx-2); background: var(--bg-3); box-shadow: inset 0 0 0 1px var(--line-2); }
  .es-code { font: var(--w-semi) 22px/28px var(--font-mono); letter-spacing: .08em; color: var(--tx-1); }
  .es-routes { display: flex; flex-direction: column; gap: 6px; }
  .es-routes li { display: grid; grid-template-columns: 16px minmax(0, 1fr) auto; gap: 8px; align-items: center; font-size: var(--t-ui); }
  .es-dev { display: grid; grid-template-columns: 32px minmax(0, 1fr) 320px 90px 28px; gap: 4px 12px; align-items: center; padding: 10px 12px; border-bottom: 1px solid var(--line-1); }
  .es-dev:last-child { border-bottom: 0; }
  .es-dev[aria-current="true"] { background: var(--bg-3); }
  .es-dev .di { width: 32px; height: 32px; border-radius: 8px; display: grid; place-items: center; background: var(--bg-4); color: var(--tx-1); }
  .es-dev .nm { display: flex; flex-direction: column; min-width: 0; }
  .es-dev .nm small { font-size: var(--t-meta); color: var(--tx-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .es-dev .select { height: 28px; }
  .es-perm { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0 24px; padding: 4px 14px 12px 56px; background: var(--bg-3); border-bottom: 1px solid var(--line-1); }
  .es-perm li { display: flex; align-items: center; gap: 10px; min-height: 36px; border-bottom: 1px solid var(--line-1); }
  .es-perm li span { flex: 1; min-width: 0; }
  .es-perm li small { display: block; color: var(--tx-2); font-size: var(--t-meta); }
  .qr-wrap .btn { align-self: flex-start; }
  .es-route-help { grid-column: 3; font-size: var(--t-meta); color: var(--tx-2); }
  `;

  /* uydurma QR deseni: sabit tohumlu, üç konum kare */
  function qr() {
    const N = 29; let seed = 7; const rnd = () => ((seed = (seed * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff);
    const cells = [];
    const finder = (x, y) => (x < 7 && y < 7) || (x >= N - 7 && y < 7) || (x < 7 && y >= N - 7);
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) if (!finder(x, y) && !(x < 8 && y < 8) && !(x >= N - 8 && y < 8) && !(x < 8 && y >= N - 8) && rnd() > 0.52) cells.push(`<rect x="${x}" y="${y}" width="1" height="1"/>`);
    const f = (x, y) => `<rect x="${x}" y="${y}" width="7" height="7"/><rect x="${x + 1}" y="${y + 1}" width="5" height="5" fill="var(--qr-bg)"/><rect x="${x + 2}" y="${y + 2}" width="3" height="3"/>`;
    return `<div class="qr" role="img" aria-label="${t('Eşleştirme QR kodu', 'Pairing QR code')}"><svg viewBox="0 0 ${N} ${N}" fill="currentColor" shape-rendering="crispEdges">${f(0, 0)}${f(N - 7, 0)}${f(0, N - 7)}${cells.join('')}</svg></div>`;
  }

  const routeBadge = (r) => ({ wifi: F.tag('Wi-Fi', 'ok'), direct: F.tag(t('iroh doğrudan', 'iroh direct'), 'ok'), relay: F.tag(t('iroh röle', 'iroh relay'), 'info'), cf: F.tag('Cloudflare', 'info'), off: F.tag(t('bağlı değil', 'offline')), err: F.tag(t('ulaşılamıyor', 'unreachable'), 'err') })[r];
  const ROUTE_NAME = () => ({ auto: t('Otomatik', 'Automatic'), wifi: t('Yalnız aynı Wi-Fi', 'Same Wi-Fi only'), iroh: 'iroh', cfq: t('Cloudflare hızlı tünel', 'Cloudflare quick tunnel'), cfn: t('Cloudflare adlı tünel', 'Cloudflare named tunnel') });

  function dev(d, o = {}) {
    const icon = { phone: 'phone', tablet: 'phone', pc: 'laptop', server: 'monitor' }[d.kind];
    const route = F.select(t('Bağlantı yolu', 'Connection route'), ROUTE_NAME()[d.route], { hideLabel: true, badge: routeBadge(d.now) });
    return `<li class="es-dev" ${o.cur ? 'aria-current="true"' : ''}><span class="di" aria-hidden="true">${ic(icon)}</span>
      <span class="nm"><b class="w-med ell">${d.name}</b><small>${d.sub}</small></span>
      ${route}
      <span class="t-meta ${d.on ? 'ink-ok' : 'tx-2'} nowrap">${d.on ? `<span class="dot done" aria-hidden="true"></span> ${t('bağlı', 'connected')}` : d.seen}</span>
      ${F.ib('more', t(`${F.stripTags(d.name)} menüsü`, `${F.stripTags(d.name)} menu`), { sm: true, popup: 'menu' })}
      ${o.help ? `<span class="es-route-help" style="grid-column:3 / 6">${o.help}</span>` : ''}</li>`;
  }

  const PERMS = () => [
    [t('Onayları yanıtlayabilir', 'Can answer approvals'), t('izin kartları, sorular', 'permission cards, questions'), true],
    [t('Sohbetleri okuyabilir', 'Can read chats'), t('bütün projeler', 'all projects'), true],
    [t('Ajan başlatabilir', 'Can start agents'), t('hesap ve model seçerek', 'choosing account and model'), true],
    [t('Ekran görüntüsü', 'Screenshots'), t('varsayılan kapalı; yalnız Faustian penceresi', 'off by default; Faustian window only'), false],
    [t('Dosya indirebilir', 'Can download files'), t('proje klasörlerinden', 'from project folders'), false],
    [t('Ayarları değiştirebilir', 'Can change settings'), t('limitleri gevşetmek yine kart ister', 'loosening limits still asks on a card'), false],
  ];
  const perms = name => `<li><ul class="es-perm" aria-label="${t(`${name} izinleri`, `${name} permissions`)}">${PERMS().map(([a, d, on]) => `<li><span>${a}<small>${d}</small></span>${F.toggle(a, on)}</li>`).join('')}</ul></li>`;

  const DEV = () => [
    { kind: 'phone', name: t('Cep telefonu', 'Phone'), sub: 'iOS 19 · Faustian 3.0 · ' + t('eşlendi 12 Ara', 'paired 12 Dec'), route: 'auto', now: 'wifi', on: true },
    { kind: 'tablet', name: t('Tablet', 'Tablet'), sub: 'Android 16 · Faustian 3.0', route: 'cfn', now: 'off', on: false, seen: t('3 sa önce', '3 h ago') },
    { kind: 'server', name: 'ofis-linux', sub: t('Linux sunucu · yalnız CLI · faustiand 3.0', 'Linux server · CLI only · faustiand 3.0'), route: 'auto', now: 'direct', on: true },
    { kind: 'pc', name: 'ev-masaustu', sub: 'Windows 11 · Faustian 3.0', route: 'iroh', now: 'relay', on: true },
  ];

  function phoneCard(o = {}) {
    const R = o.routes || [['wifi', t('Aynı Wi-Fi', 'Same Wi-Fi'), 'ok', t('hazır', 'ready')], ['zap', 'iroh', 'ok', t('hazır', 'ready')], ['cloud', 'Cloudflare', 'ok', t('hazır', 'ready')]];
    return `<section class="card" aria-labelledby="es-ph"><div class="card-h">${ic('qr', 'sm')}<h2 id="es-ph" class="t-h3">${t('Telefon eşle', 'Pair a phone')}</h2><span class="end">${o.headEnd || ''}</span></div>
      <div class="card-b col gap-4">
        <div class="qr-wrap">${o.qr || qr()}<div class="col gap-3">
          <div class="col"><span class="label">${t('ya da kodu gir', 'or enter the code')}</span><span class="es-code num"><span class="sr-only">${t('Kod', 'Code')}: </span>482 913</span><span class="t-meta tx-2">${o.expires || t('4:32 sonra yenilenir', 'renews in 4:32')}</span></div>
          <ol class="col gap-1 t-meta tx-2" style="list-style:decimal;padding-left:16px"><li>${t('Telefonda Faustian\'ı aç', 'Open Faustian on the phone')}</li><li>${t('Bilgisayar ekle → QR\'ı tara', 'Add computer → scan the QR')}</li><li>${t('Telefonda çıkan kodu onayla', 'Confirm the code shown on the phone')}</li></ol>
          ${btn(t('Yeni kod', 'New code'), { sm: true, icon: 'refresh' })}</div></div>
        <div class="col gap-1"><span class="label">${t('Bağlantı yolları', 'Connection routes')}</span><ul class="es-routes">${R.map(([i, n, tone, s]) => `<li>${tone === 'run' ? '<span class="spin" aria-hidden="true"></span>' : ic(i, `sm ${tone === 'err' ? 'ink-err' : 'tx-2'}`)}<span>${n}</span><span class="t-meta ${tone === 'ok' ? 'ink-ok' : tone === 'err' ? 'ink-err' : 'tx-2'}">${s}</span></li>`).join('')}</ul></div>
      </div></section>`;
  }

  const prewarm = (sel = 'paired', badge) => `<section class="card" aria-labelledby="es-cf"><div class="card-h">${ic('cloud', 'sm')}<h2 id="es-cf" class="t-h3">${t('Cloudflare yedeğini önceden hazırla', 'Prepare the Cloudflare fallback early')}</h2></div>
      <div class="card-b col gap-3">${F.seg(t('Cloudflare yedeğini önceden hazırla', 'Prepare the Cloudflare fallback early'), [['off', t('Kapalı', 'Off')], ['paired', t('Yalnız telefon eşliyken', 'Only while a phone is paired')], ['always', t('Her zaman', 'Always')]], sel)}
      <div class="row t-meta tx-2">${badge || F.tag(t('Cloudflare hazır', 'Cloudflare ready'), 'ok')}<span>${t('Yedeğe düşülürse adres zaten çalışır. CLI: <span class="mono">faustian phone prewarm</span>', 'If it falls back, the address already works. CLI: <span class="mono">faustian phone prewarm</span>')}</span></div></div></section>`;

  function devicesCard(list, o = {}) {
    return `<section class="card col" aria-labelledby="es-dv" style="min-height:0"><div class="card-h"><h2 id="es-dv" class="t-h3">${t('Eşleşmiş cihazlar', 'Paired devices')}</h2><span class="badge quiet">${o.count || list.length}</span><span class="end">${o.end || F.seg(t('Süz', 'Filter'), [['all', t('Hepsi', 'All')], ['ph', t('Telefonlar', 'Phones')], ['pc', t('Bilgisayarlar', 'Computers')]], 'all')}</span></div>
      ${o.body || `<ul>${list.join('')}</ul>`}</section>`;
  }

  const bar = (meta) => ({ title: t('Eşleştirme', 'Pairing'), meta, right: `${btn(t('Bilgisayar ekle', 'Add computer'), { sm: true, icon: 'laptop' })}${btn(t('Telefon eşle', 'Pair phone'), { sm: true, kind: 'primary', icon: 'qr' })}` });
  const page = (meta, l, r, o = {}) => F.win({ rail: { active: null, ...(o.rail || {}) }, titlebar: o.titlebar || {}, bar: bar(meta), body: `${o.banner || ''}<div class="es"><div class="es-l">${l}</div><div class="es-r">${r}</div></div>` });

  function normal() {
    const d = DEV();
    return page(t('2 telefon · 2 bilgisayar · 3 bağlı', '2 phones · 2 computers · 3 connected'), phoneCard() + prewarm(),
      devicesCard([dev(d[0], { cur: true, help: t('Otomatik: aynı Wi-Fi → iroh → Cloudflare. Şu an: aynı Wi-Fi.', 'Automatic: same Wi-Fi → iroh → Cloudflare. Now: same Wi-Fi.') }), perms(F.stripTags(d[0].name)), dev(d[1]), dev(d[2]), dev(d[3])], { count: 4 }));
  }

  function bos() {
    const near = `<div class="card-b col gap-3"><span class="label">${t('Yerel ağda bulunan bilgisayarlar', 'Computers found on the local network')}</span>
      <ul class="col gap-1"><li class="list-row card">${ic('laptop', 'sm tx-2')}<span class="grow">calisma-masaustu<span class="t-meta tx-2"> · Windows 11 · Faustian 3.0</span></span>${btn(t('Bağlan', 'Connect'), { sm: true })}</li></ul>
      <p class="t-meta tx-2">${t('Uzaktaki bir sunucu için orada <span class="mono">faustian pair --host</span> çalıştır; çıkan kodu buraya gir.', 'For a remote server run <span class="mono">faustian pair --host</span> there and enter the code here.')}</p></div>`;
    return page(t('Eşleşmiş cihaz yok', 'No paired devices'), phoneCard() + prewarm('paired', F.tag(t('Cloudflare hazırlanmıyor: eşli telefon yok', 'Cloudflare not prepared: no paired phone'))),
      devicesCard([], { count: 0, end: '', body: `${F.empty({ icon: 'phone', title: t('Henüz eşleşmiş cihaz yok', 'No paired devices yet'), text: t('Telefonu eşleyince izinleri yoldayken onaylar, ajanlara oradan yazarsın. Bilgisayarlar birbirinin sohbetlerini yerel gibi açar.', 'Pair a phone to approve permissions on the go and message agents from there. Computers open each other\'s chats as if they were local.') }).replace('<h2>', '<h3>').replace('</h2>', '</h3>')}<div class="hr"></div>${near}` }), { titlebar: { phone: false } });
  }

  function yukleniyor() {
    const routes = [['wifi', t('Aynı Wi-Fi', 'Same Wi-Fi'), 'ok', t('hazır', 'ready')], ['zap', 'iroh', 'ok', t('hazır · doğrudan', 'ready · direct')], ['cloud', 'Cloudflare', 'run', t('hazırlanıyor · adres yayılıyor (20 sn–2 dk)', 'preparing · address propagating (20 s–2 min)')]];
    const waiting = `<div class="banner info" role="status" style="border-radius:var(--r-md);border:1px solid var(--line-2)"><span class="spin" aria-hidden="true"></span><span>${t('Telefon bekleniyor. Wi-Fi ve iroh hazır; şimdi taratabilirsin, Cloudflare arka planda hazırlanıyor.', 'Waiting for the phone. Wi-Fi and iroh are ready; you can scan now, Cloudflare is being prepared in the background.')}</span></div>`;
    const sk = `<div class="col gap-3" style="padding:14px" aria-hidden="true">${[1, 2, 3].map(() => `<div class="row"><div class="skel" style="width:32px;height:32px;border-radius:8px"></div><div class="col gap-1 grow">${F.skel('30%')}${F.skel('50%')}</div>${F.skel('180px', 'lg')}</div>`).join('')}</div>`;
    return page(t('Cihazlar okunuyor…', 'Reading devices…'), phoneCard({ routes, headEnd: F.tag(t('taranmayı bekliyor', 'waiting for scan'), 'info') }) + waiting + prewarm('paired', F.tag(t('Cloudflare hazırlanıyor', 'Cloudflare preparing'), 'info')),
      devicesCard([], { count: '…', body: `<span class="sr-only" role="status">${t('Cihazlar yükleniyor', 'Loading devices')}</span>${sk}` }));
  }

  function hata() {
    const routes = [['wifi', t('Aynı Wi-Fi', 'Same Wi-Fi'), 'err', t('telefon başka ağda', 'phone is on another network')], ['zap', 'iroh', 'err', t('UDP engelli, röleye ulaşılamadı', 'UDP blocked, relay unreachable')], ['cloud', 'Cloudflare', 'err', t('429 · çok fazla istek', '429 · too many requests')]];
    const err = `<div class="errbox" role="alert">${ic('alert', 'sm')}<div class="col gap-3"><b>${t('Eşleştirme tamamlanamadı: telefon bu bilgisayara ulaşamadı.', 'Pairing did not finish: the phone could not reach this computer.')}</b>
      <span class="t-ui">${t('Cloudflare yeni hızlı tünel açmayı 429 ile reddetti (çok fazla istek). 10 dk sonra yeniden denenebilir; adlı tünelde bu sınır yok.', 'Cloudflare refused a new quick tunnel with 429 (too many requests). It can be retried in 10 min; named tunnels have no such limit.')}</span>
      <div class="row wrap">${btn(t('Adlı tünel kur', 'Set up a named tunnel'), { sm: true, kind: 'primary' })}${btn(t('10 dk sonra dene', 'Try in 10 min'), { sm: true, icon: 'clock' })}${btn(t('Ayrıntılar', 'Details'), { sm: true, kind: 'ghost' })}</div></div></div>`;
    const d = DEV();
    const tablet = { ...d[1], now: 'err' };
    const forced = `<li><div class="banner halt" style="padding-left:56px;flex-wrap:nowrap">${ic('alert', 'sm')}<span class="grow">${t('Tablet için yol elle <b>Cloudflare adlı tünel</b> seçildi ve ulaşılamıyor. Faustian başka yola geçmedi.', 'The route for Tablet was set to <b>Cloudflare named tunnel</b> by you and is unreachable. Faustian did not switch to another route.')}</span><span class="end">${btn(t('Otomatik\'e dön', 'Back to Automatic'), { sm: true })}</span></div></li>`;
    return page(t('Eşleştirme başarısız', 'Pairing failed'), phoneCard({ routes, expires: t('kod geçerli · 3:10', 'code valid · 3:10') }) + err,
      devicesCard([dev(d[0]), dev(tablet), forced, dev(d[2]), dev(d[3])], { count: 4 }));
  }

  function cok() {
    const extra = [
      { kind: 'phone', name: t('İş telefonu', 'Work phone'), sub: 'Android 16 · Faustian 3.0', route: 'auto', now: 'cf', on: true },
      { kind: 'phone', name: t('Yedek telefon', 'Spare phone'), sub: 'iOS 18 · Faustian 2.9', route: 'wifi', now: 'off', on: false, seen: t('12 gün önce', '12 days ago') },
      { kind: 'server', name: 'ci-kosucu-1', sub: t('Linux · yalnız CLI', 'Linux · CLI only'), route: 'auto', now: 'direct', on: true },
      { kind: 'server', name: 'ci-kosucu-2', sub: t('Linux · yalnız CLI', 'Linux · CLI only'), route: 'auto', now: 'relay', on: true },
      { kind: 'pc', name: 'test-laptop', sub: 'macOS 15 · Faustian 3.0', route: 'cfq', now: 'cf', on: true },
      { kind: 'server', name: 'eski-nas', sub: 'Linux · faustiand 3.0', route: 'iroh', now: 'off', on: false, seen: t('2 gün önce', '2 days ago') },
    ];
    return page(t('4 telefon · 6 bilgisayar · 7 bağlı', '4 phones · 6 computers · 7 connected'), phoneCard() + prewarm('always'),
      devicesCard([...DEV(), ...extra].map(x => dev(x)), { count: 10 }));
  }

  F.screen({
    id: 'eslestirme', no: '18', title: ['Eşleştirme', 'Pairing'],
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok'], css,
    render: s => ({ normal, bos, yukleniyor, hata, cok })[s](),
  });
})();
