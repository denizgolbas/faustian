/* 15 · Önizleme · telefon. iOS simülatörü ve Android öykünücüsü yan yana; ikisi de ekransız çalışır
   (headless simctl / emülatör), görüntü FrameSurface ile JPEG kareler olarak gelir; dokunuşlar cihaza iletilir.
   Simulator.app hiç açılmaz. */
(function () {
  const { t, ic, k, btn, ib, st, av, D } = F;
  const A = D.chat('odeme');

  const css = `
  .ph-wrap { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 300px; }
  .ph-stage { min-width: 0; min-height: 0; display: flex; flex-direction: column; }
  .ph-tool { height: 44px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 var(--s3); border-bottom: 1px solid var(--line-1); white-space: nowrap; min-width: 0; }
  .ph-devs { flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; gap: 48px; padding: var(--s4); overflow: hidden; }
  .ph-col { display: flex; flex-direction: column; align-items: center; gap: 10px; }
  /* cihaz çerçevesinin gölgesi yazının üstüne ya da altına düşmesin: başlık gölgenin üstünde, tuval renginde zeminle çizilir */
  .ph-cap { display: flex; align-items: center; gap: 8px; font-size: var(--t-meta); color: var(--tx-2); white-space: nowrap; position: relative; z-index: 1; background: var(--bg-1); padding: 2px 8px; border-radius: var(--r-sm); }
  .ph-cap b { color: var(--tx-1); font-weight: var(--w-semi); }
  .dev { position: relative; background: var(--bg-0); border-radius: 44px; padding: 12px; box-shadow: 0 0 0 1px var(--line-3), var(--shadow-3); }
  .dev.android { border-radius: 30px; padding: 10px; }
  .dev.land { transform: none; }
  .scr { width: 280px; height: 600px; border-radius: 34px; overflow: hidden; position: relative; display: flex; flex-direction: column; background: var(--bg-1); color: var(--tx-1); }
  .dev.android .scr { border-radius: 22px; width: 276px; height: 590px; }
  .dev.sm { zoom: .55; }
  .dev.tablet .scr { width: 440px; height: 600px; border-radius: 22px; }
  .dev.tablet { border-radius: 32px; }
  .ph-devs.many { gap: 24px; }
  .ph-col.sm .ph-cap { flex-direction: column; gap: 0; text-align: center; }

  .dev.land .scr { width: 540px; height: 250px; }
  .notch { position: absolute; top: 10px; left: 50%; transform: translateX(-50%); width: 90px; height: 26px; border-radius: 14px; background: var(--bg-0); z-index: 2; }
  .dev.android .notch { width: 12px; height: 12px; border-radius: 50%; top: 12px; }
  .sb { height: 44px; flex: none; display: flex; align-items: flex-end; justify-content: space-between; padding: 0 22px 6px; font-size: 12px; font-weight: var(--w-semi); }
  .app-h { padding: 6px 18px 10px; display: flex; align-items: center; gap: 8px; }
  .bal { margin: 0 14px; border-radius: 16px; padding: 14px; background: var(--a2); color: var(--bg-2); display: flex; flex-direction: column; gap: 4px; }
  .bal b { font-size: 24px; line-height: 30px; }
  .goal { margin: 0 14px; display: grid; grid-template-columns: 34px minmax(0, 1fr) auto; gap: 2px 10px; align-items: center; padding: 10px 0; border-bottom: 1px solid var(--line-1); }
  .goal .gi { width: 34px; height: 34px; border-radius: 10px; background: var(--bg-4); grid-row: 1 / 3; }
  .tabbar { margin-top: auto; height: 62px; flex: none; display: flex; justify-content: space-around; align-items: center; border-top: 1px solid var(--line-1); font-size: 10px; color: var(--tx-2); }
  .tabbar span { display: flex; flex-direction: column; align-items: center; gap: 2px; }
  .tabbar .on { color: var(--a2); font-weight: var(--w-semi); }
  .touch { position: absolute; width: 34px; height: 34px; border-radius: 50%; background: color-mix(in srgb, var(--focus) 30%, transparent); box-shadow: 0 0 0 2px var(--focus); z-index: 3; }
  .side { border-left: 1px solid var(--line-1); background: var(--bg-1); display: flex; flex-direction: column; min-height: 0; padding: var(--s3); gap: var(--s3); overflow: hidden; }
  .devrow { display: grid; grid-template-columns: 18px minmax(0, 1fr) auto; gap: 2px 8px; align-items: center; padding: 8px; border-radius: var(--r-sm); width: 100%; text-align: left; }
  .devrow:hover { background: var(--bg-3); }
  .devrow[aria-current="true"] { background: var(--bg-3); box-shadow: inset 2px 0 0 var(--focus); }
  .devrow .sub { grid-column: 2 / 4; font-size: var(--t-meta); color: var(--tx-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .logs { font: var(--t-meta)/var(--lh-meta) var(--font-mono); color: var(--tx-2); display: flex; flex-direction: column; gap: 2px; }
  .logs .e { color: var(--err); }
  .bootbar { width: 220px; }
  `;

  const DEVS = () => [
    { id: 'ios', os: 'iOS', name: 'iPhone 16', ver: 'iOS 18.2', kind: t('simülatör', 'simulator'), state: 'on' },
    { id: 'and', os: 'Android', name: 'Pixel 9', ver: 'Android 15', kind: t('öykünücü', 'emulator'), state: 'on' },
    { id: 'ipad', os: 'iOS', tablet: true, name: 'iPad Air 13"', ver: 'iPadOS 18.2', kind: t('simülatör', 'simulator'), state: 'off' },
    { id: 'small', os: 'Android', name: t('Küçük telefon (5,4")', 'Small phone (5.4")'), ver: 'Android 13', kind: t('öykünücü', 'emulator'), state: 'off' },
  ];

  /* uydurma mobil uygulama ekranı (kullanıcının uygulaması; açık tema). Kare = resim. */
  function appScreen(o = {}) {
    return `<div class="scr" data-theme="light">
      <div class="sb"><span>9:41</span><span>${ic('signal', 'xs')} ${ic('battery', 'xs')}</span></div>
      <div class="app-h"><b>Kumbara</b><span class="grow"></span>${ic('bell', 'sm')}</div>
      <div class="bal"><span class="t-meta">${t('Toplam birikim', 'Total savings')}</span><b class="num">1.240,50 ₺</b><span class="t-meta">${t('Bu ay +180,00 ₺', 'This month +180.00 ₺')}</span></div>
      <div class="t-meta tx-2" style="padding:14px 18px 4px">${t('Hedefler', 'Goals')}</div>
      ${[[t('Bisiklet', 'Bicycle'), '%62'], [t('Tatil', 'Holiday'), '%18'], [t('Yeni telefon', 'New phone'), '%40']].map(([n, p]) => `<div class="goal"><span class="gi"></span><b class="t-ui">${n}</b><span class="t-meta">${p}</span><span class="t-meta tx-2">${t('otomatik', 'automatic')}</span></div>`).join('')}
      <div class="tabbar"><span class="on">${ic('home', 'sm')}${t('Ana sayfa', 'Home')}</span><span>${ic('target', 'sm')}${t('Hedefler', 'Goals')}</span><span>${ic('user', 'sm')}${t('Profil', 'Profile')}</span></div>
      ${o.touch ? `<span class="touch" style="${o.touch}"></span>` : ''}
    </div>`;
  }

  function device(d, o = {}) {
    const label = `${d.name} · ${d.ver}: ${t('canlı kare; dokunuşların cihaza gider', 'live frame; your taps go to the device')}`;
    return `<div class="ph-col ${o.sm ? 'sm' : ''}">
      <div class="dev ${d.os === 'Android' ? 'android' : ''} ${o.sm ? 'sm' : ''} ${d.tablet ? 'tablet' : ''}" role="img" aria-label="${F.esc(label)}"><span class="notch"></span>${o.screen || appScreen(o)}</div>
      <div class="ph-cap">${ic(d.os === 'iOS' ? 'phone' : 'phone', 'xs')}<b>${d.name}</b><span>${d.ver} · ${d.kind}</span>${o.cap || ''}</div>
      ${o.acts !== false ? `<div class="row">${ib('rotate', t(`${d.name}: döndür`, `${d.name}: rotate`), { sm: true, kbd: '⌘←' })}${ib('home', t(`${d.name}: ana ekran`, `${d.name}: home`), { sm: true, kbd: '⌘⇧H' })}${ib('camera', t(`${d.name}: ekran görüntüsünü ajana ver`, `${d.name}: give screenshot to agent`), { sm: true, kbd: '⌘L' })}${ib('more', t(`${d.name}: menü`, `${d.name}: menu`), { sm: true, popup: 'menu' })}</div>` : ''}
    </div>`;
  }

  function side(o = {}) {
    const devs = o.devs || DEVS();
    const stTag = d => d.state === 'on' ? F.tag(t('Açık', 'Running'), 'ok') : d.state === 'boot' ? F.tag(t('Açılıyor', 'Booting'), 'info') : d.state === 'err' ? F.tag(t('Açılamadı', 'Failed'), 'err') : F.tag(t('Kapalı', 'Off'));
    return `<aside class="side" aria-label="${t('Cihazlar', 'Devices')}">
      <div class="row"><h2 class="t-h3">${t('Cihazlar', 'Devices')}</h2><span class="grow"></span>${btn(t('Cihaz ekle', 'Add device'), { sm: true, icon: 'plus' })}</div>
      ${o.devsHtml || `<ul class="col" style="gap:2px">${devs.map((d, i) => `<li><button type="button" class="devrow" ${d.state === 'on' && i < 2 ? 'aria-current="true"' : ''}>${ic('phone', 'sm tx-2')}<b class="ell">${d.name}</b>${stTag(d)}<span class="sub">${d.ver} · ${d.kind}</span></button></li>`).join('')}</ul>`}
      <div class="hr"></div>
      <div class="col gap-1"><span class="label">${t('Uygulama', 'App')}</span><span class="t-ui">kumbara · Expo dev client</span><span class="t-meta tx-2">${t('Metro: localhost:8081 · worktree', 'Metro: localhost:8081 · worktree')} <span class="wt">${ic('branch', 'xs')}<span class="ell">${A.wt}</span></span></span></div>
      ${o.extra || ''}
      <div class="hr"></div>
      <p class="help">${t('Simülatörler ekransız çalışır: pencere açılmaz, öne gelmez. Görüntü JPEG kareler olarak gelir.', 'Simulators run headless: no window opens or comes to the front. The picture arrives as JPEG frames.')}</p>
    </aside>`;
  }

  function stage(o = {}) {
    return `<section class="ph-stage" aria-label="${t('Telefon önizlemesi', 'Phone preview')}">
      <div class="ph-tool">
        ${F.select(t('Cihazlar', 'Devices'), o.pick || t('iPhone 16 + Pixel 9', 'iPhone 16 + Pixel 9'), { hideLabel: true, icon: 'phone' })}
        ${F.seg(t('Yerleşim', 'Arrangement'), [['side', t('Yan yana', 'Side by side'), 'split'], ['one', t('Tek', 'Single'), 'phone']], o.arr || 'side')}
        <span class="grow"></span>
        ${btn(o.many ? t('Hepsini yenile', 'Reload all') : t('İkisini de yenile', 'Reload both'), { sm: true, icon: 'refresh', kbd: '⌘R', disabled: o.noDevs })}
        ${btn(t('Ekran görüntülerini ajana ver', 'Give screenshots to agent'), { sm: true, icon: 'send', kbd: '⌥⌘L', disabled: o.noDevs })}
      </div>
      <div class="ph-devs ${o.many ? 'many' : ''}">${o.body}</div>
    </section>`;
  }

  const bar = (meta) => ({ title: t('Önizleme', 'Preview'), meta, right: F.seg(t('Görünüm', 'View'), [['b', t('Tarayıcı', 'Browser'), 'globe'], ['p', t('Telefon', 'Phone'), 'phone']], 'p') });

  function page(o) {
    return F.win({
      rail: Object.assign({ active: 'onizleme', current: 'odeme' }, o.rail || {}), titlebar: { bell: o.bell || 2 },
      bar: bar(o.meta),
      body: `<div class="ph-wrap">${stage(o)}${side(o)}</div>`,
    });
  }

  function normal() {
    const [ios, and] = DEVS();
    return page({ meta: t('2 cihaz açık · dokunuşlar cihaza gider', '2 devices running · taps go to the device'),
      body: device(ios, { touch: 'left:120px;top:330px', cap: F.tag('15 fps', '') }) + device(and, { cap: F.tag('15 fps', '') }) });
  }

  function empty() {
    return page({ meta: t('Açık cihaz yok', 'No running device'), devs: [], pick: t('Cihaz seç', 'Pick a device'), noDevs: true,
      devsHtml: `<p class="t-meta tx-2">${t('Kurulu simülatör ya da öykünücü bulunamadı.', 'No simulator or emulator found.')}</p>`,
      body: F.empty({ icon: 'phone', title: t('Telefon önizlemesi için cihaz yok', 'No device for phone preview'), text: t('iOS için Xcode\'un komut satırı araçları, Android için bir öykünücü (AVD) gerekir. Kurulum terminalde yapılır; hiçbir pencere açılmaz.', 'iOS needs Xcode command line tools, Android needs an emulator image (AVD). Setup runs in the terminal; no window opens.'),
        acts: `${btn(t('iOS simülatörü kur', 'Install iOS simulator'), { kind: 'primary', icon: 'download' })}${btn(t('Android öykünücüsü kur', 'Install Android emulator'), { icon: 'download' })}`,
        extra: `<p class="mono t-meta tx-2" style="margin-top:8px">faustian device install ios<br>faustian device install android</p>` }) });
  }

  function loading() {
    const [ios, and] = DEVS();
    const boot = `<div class="scr" style="align-items:center;justify-content:center;gap:12px;background:var(--bg-1)" role="status"><span class="spin" aria-hidden="true"></span><span class="t-meta tx-2">${t('Açılıyor · 38 sn', 'Booting · 38 s')}</span><div class="progress bootbar" style="width:160px"><i style="width:55%"></i></div></div>`;
    return page({ meta: t('iPhone 16 açılıyor', 'iPhone 16 is booting'), devs: [{ ...ios, state: 'boot' }, and, ...DEVS().slice(2)],
      body: device(ios, { screen: boot, acts: false, cap: F.tag(t('Açılıyor', 'Booting'), 'info') }) + device(and) });
  }

  function error() {
    const [ios, and] = DEVS();
    const fail = `<div class="scr" style="align-items:center;justify-content:center;padding:18px;text-align:center;gap:10px;background:var(--bg-2)">${ic('alert', 'lg ink-err')}<b>${t('Açılamadı', 'Could not boot')}</b><span class="t-meta tx-2">${t('Diskte yer yok: simülatör için 6 GB gerekli, 2,1 GB boş.', 'Out of disk space: the simulator needs 6 GB, 2.1 GB free.')}</span></div>`;
    return page({ meta: t('iPhone 16 açılamadı', 'iPhone 16 failed to boot'), devs: [{ ...ios, state: 'err' }, and, ...DEVS().slice(2)],
      extra: `<div class="errbox">${ic('alert', 'sm')}<div class="col gap-1"><b>${t('simctl hatası', 'simctl error')}</b><div class="logs"><span class="e">Unable to boot device: No space left on device</span><span>xcrun simctl boot 6F2A…</span></div><div class="row" style="margin-top:6px;flex-wrap:wrap">${btn(t('Yeniden dene', 'Try again'), { sm: true })}${btn(t('Hatayı ajana ver', 'Give error to agent'), { sm: true, kind: 'ghost' })}</div></div></div>`,
      body: device(ios, { screen: fail, acts: false, cap: F.tag(t('Açılamadı', 'Failed'), 'err') }) + device(and) });
  }

  function many() {
    const devs = DEVS().map(d => ({ ...d, state: 'on' }));
    return page({ meta: t('4 cihaz açık', '4 devices running'), devs, pick: t('4 cihaz', '4 devices'), arr: 'side', bell: 9, many: true,
      rail: { chats: D.CHATS.concat(D.MANY), counts: { bekleyenler: 9, inceleme: 23 } },
      body: devs.map(d => device(d, { sm: true })).join('') });
  }

  F.screen({
    id: 'onizleme-telefon', no: '15', title: ['Önizleme · telefon', 'Preview · phone'], css,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok'],
    render: s => ({ normal, bos: empty, yukleniyor: loading, hata: error, cok: many })[s](),
  });
})();
