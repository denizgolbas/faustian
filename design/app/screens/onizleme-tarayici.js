/* 14 · Önizleme · tarayıcı. Solda kullanıcının önizlemesi (sistem web görünümü, kendi deposu, köprüsüz;
   ajan onu asla sürmez; "Ajana ver" yalnız URL'yi verir). Sağda ajanın tarayıcısı: hub'daki Chromium'dan
   gelen JPEG kareler (FrameSurface), açıkça "ajanın" diye etiketli. Worktree başına ayrı port. */
(function () {
  const { t, ic, k, btn, ib, st, av, D } = F;
  const A = D.chat('odeme');
  const H = D.chat('harita');

  const css = `
  .pv { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr); gap: var(--s2); padding: var(--s2); }
  .pv.one { grid-template-columns: minmax(0, 1fr); }
  .pv-tool { height: 40px; flex: none; display: flex; align-items: center; gap: 4px; padding: 0 6px; border-bottom: 1px solid var(--line-1); min-width: 0; white-space: nowrap; }
  .pv-url { flex: 1; min-width: 120px; height: 28px; }
  .pv-url input { font: var(--t-ui) var(--font-ui); }
  .pv-tabs { display: flex; align-items: stretch; height: 32px; border-bottom: 1px solid var(--line-1); background: var(--bg-1); flex: none; overflow: hidden; }
  .pv-tabs .tab { max-width: 170px; }
  .site { flex: 1; min-height: 0; overflow: hidden; background: var(--bg-2); color: var(--tx-1); position: relative; display: flex; flex-direction: column; }
  .site-h { display: flex; align-items: center; gap: 12px; padding: 14px 24px; border-bottom: 1px solid var(--line-1); }
  .site-logo { width: 26px; height: 26px; border-radius: 7px; background: var(--a2); color: var(--bg-2); display: grid; place-items: center; font-weight: 700; }
  .site-b { padding: 20px 24px; display: grid; grid-template-columns: minmax(0, 1fr) 240px; gap: 20px; }
  .item { display: grid; grid-template-columns: 44px minmax(0, 1fr) auto; gap: 4px 12px; align-items: center; padding: 10px 0; border-bottom: 1px solid var(--line-1); }
  .thumb { width: 44px; height: 44px; border-radius: 8px; background: var(--bg-4); grid-row: 1 / 3; }
  .sum { border: 1px solid var(--line-2); border-radius: var(--r-md); padding: 14px; display: flex; flex-direction: column; gap: 8px; align-self: start; }
  .sum .tot { font-size: var(--t-h3); font-weight: var(--w-semi); }
  .site-btn { height: 36px; border-radius: 8px; background: var(--a2); color: var(--bg-2); font-weight: var(--w-semi); display: grid; place-items: center; width: 100%; }
  /* kabı kenarda kestiği için halka içeride, düğme yazısının renginde (zemine göre ≥ 4,5:1) */
  .site-btn:focus-visible { outline: 2px solid var(--bg-2); outline-offset: -5px; }
  .picked { outline: 2px solid var(--focus); outline-offset: 2px; position: relative; }
  .pick-tip { position: absolute; z-index: 5; background: var(--bg-3); color: var(--tx-1); border-radius: var(--r-md); box-shadow: var(--shadow-3); padding: 10px; display: flex; flex-direction: column; gap: 8px; width: 300px; }
  .pick-tip .sel { font: var(--t-meta) var(--font-mono); color: var(--tx-2); }
  .frame { flex: 1; min-height: 0; position: relative; background: var(--bg-1); display: flex; flex-direction: column; overflow: hidden; }
  .frame .site { margin: 10px; border-radius: var(--r-md); border: 1px solid var(--line-2); flex: 1; zoom: .62; }
  .sum { position: relative; }
  .frame .cursor { position: absolute; width: 16px; height: 16px; border-radius: 50%; background: var(--c); box-shadow: 0 0 0 4px color-mix(in srgb, var(--c) 30%, transparent); z-index: 3; }
  .frame-foot { display: flex; align-items: center; gap: 8px; padding: 6px 10px; border-top: 1px solid var(--line-1); font-size: var(--t-meta); color: var(--tx-2); white-space: nowrap; flex: none; }
  .agent-label { display: inline-flex; align-items: center; gap: 6px; height: 22px; padding: 0 8px; border-radius: var(--r-pill); background: color-mix(in srgb, var(--c) 16%, var(--bg-2)); color: var(--c); font-size: var(--t-meta); font-weight: var(--w-semi); white-space: nowrap; flex: none; }
  .console { height: 200px; flex: none; border-top: 1px solid var(--line-2); background: var(--bg-1); display: flex; flex-direction: column; min-height: 0; }
  .console .ln { display: grid; grid-template-columns: 18px minmax(0, 1fr) auto; gap: 8px; align-items: center; padding: 3px 10px; font: var(--t-meta)/var(--lh-meta) var(--font-mono); border-bottom: 1px solid var(--line-1); white-space: nowrap; }
  .console .ln > span:nth-child(2) { overflow: hidden; text-overflow: ellipsis; }
  .console .ln.err { background: var(--err-soft); } .console .ln.err > .ic { color: var(--err); }
  .console .ln.warn > .ic { color: var(--halt); }
  .console .ln .src { color: var(--tx-2); }
  `;

  const P = {
    url: 'localhost:5174/sepet',
    port: '5174',
  };

  /* uydurma site: kullanıcının uygulaması (her zaman açık tema; kendi görünüşü) */
  function site(o = {}) {
    const items = [
      [t('Çelik kumbara · 1 adet', 'Steel piggy bank · 1 pc'), '149,90 ₺'],
      [t('Hediye paketi', 'Gift wrap'), '20,00 ₺'],
      [t('Bozuk para ayırıcı', 'Coin sorter'), '80,00 ₺'],
    ].slice(0, o.items || 3);
    return `<div class="site" data-theme="light" aria-label="${t('Sayfa', 'Page')}: kumbara · ${t('Sepet', 'Cart')}" role="document">
      <div class="site-h"><span class="site-logo" aria-hidden="true">K</span><b>Kumbara</b><span class="tx-2 t-meta">${t('Sepet', 'Cart')}</span><span class="grow"></span><span class="t-meta tx-2">${t('Giriş yapıldı (deneme hesabı)', 'Signed in (test account)')}</span></div>
      <div class="site-b">
        <div>${items.map(([n, p]) => `<div class="item"><span class="thumb" aria-hidden="true"></span><b class="ell">${n}</b><span class="num">${p}</span><span class="t-meta tx-2">${t('Kargo bedava', 'Free shipping')}</span></div>`).join('')}
          <div class="row" style="margin-top:14px"><div class="field" style="width:150px"><input aria-label="${t('İndirim kodu', 'Discount code')}" value="YAZ10"></div><button type="button" class="btn sm">${t('Uygula', 'Apply')}</button><span class="t-meta ink-ok">${t('%10 indirim uygulandı', '10% discount applied')}</span></div>
        </div>
        <div class="sum">
          <div class="row t-meta"><span class="grow tx-2">${t('Ara toplam', 'Subtotal')}</span><span class="num">249,90 ₺</span></div>
          <div class="row t-meta"><span class="grow tx-2">${t('İndirim', 'Discount')}</span><span class="num">−24,99 ₺</span></div>
          <div class="row"><span class="grow">${t('Toplam', 'Total')}</span><span class="tot num">${o.wrong ? '224,90 ₺' : '224,91 ₺'}</span></div>
          <button type="button" class="site-btn ${o.picked ? 'picked' : ''}">${t('Sepeti onayla', 'Confirm cart')}</button>${o.cursor ? `<span class="cursor" aria-hidden="true" style="right:40px;bottom:14px"></span>` : ''}
        </div>
      </div>
    </div>`;
  }

  /** Ajanın karesi bir resimdir: içindeki denetimler etkileşimli değil. */
  function asImage(html, label) {
    const flat = html.replace(/<button type="button" class="/g, '<span class="').replace(/<\/button>/g, '</span>')
      .replace(/<input aria-label="[^"]*" value="([^"]*)">/g, '<span>$1</span>').replace(/ role="document"/g, '').replace(/ aria-label="[^"]*"/g, '');
    return `<div role="img" aria-label="${F.esc(label)}" style="display:flex;flex:1;min-height:0"><div aria-hidden="true" style="display:flex;flex:1;min-height:0">${flat}</div></div>`;
  }

  function toolbar(o = {}) {
    return `<div class="pv-tool">
      ${ib('arrow-l', t('Geri', 'Back'), { sm: true, kbd: '⌘[' })}${ib('arrow-r', t('İleri', 'Forward'), { sm: true, kbd: '⌘]' })}${ib(o.loading ? 'x' : 'refresh', o.loading ? t('Durdur', 'Stop') : t('Yenile', 'Reload'), { sm: true, kbd: '⌘R' })}
      <div class="field pv-url ${o.urlFocus ? 'focus' : ''} ${o.err ? 'err' : ''}">${ic(o.err ? 'alert' : 'lock', 'xs tx-3')}<input aria-label="${t('Adres', 'Address')}" value="${o.url === undefined ? P.url : o.url}" placeholder="${t('Adres yaz ya da port seç…', 'Type an address or pick a port…')}"></div>
      <div class="seg" role="radiogroup" aria-label="${t('Genişlik', 'Width')}"><button type="button" role="radio" aria-checked="true" aria-label="${t('Masaüstü', 'Desktop')}">${ic('monitor', 'xs')}</button><button type="button" role="radio" aria-checked="false" aria-label="${t('Mobil', 'Mobile')}">${ic('phone', 'xs')}</button></div>
      ${ib('target', t('Öğe seç', 'Pick element'), { sm: true, kbd: '⌘⇧C', on: o.picking, pressed: o.picking ? 'true' : 'false' })}
      ${ib('terminal', t('Konsol', 'Console'), { sm: true, kbd: '⌥⌘I', on: o.console, pressed: o.console ? 'true' : 'false' })}
      ${btn(t('Ajana ver', 'Give to agent'), { sm: true, icon: 'send', kbd: '⌘L', popup: 'menu', sr: t('yalnız adres gider, çerez gitmez', 'only the address is sent, never cookies') })}
    </div>`;
  }

  function userPane(o = {}) {
    return `<section class="pane" aria-label="${t('Önizleme (senin tarayıcın)', 'Preview (your browser)')}">
      <div class="pane-head">${ic('globe', 'sm tx-2')}<h2 class="nm t-ui">${t('Önizleme', 'Preview')}</h2><span class="meta"><span class="wt" title="worktree">${ic('branch', 'xs')}<span class="ell">${o.wt || A.wt} · :${o.port || P.port}</span></span><span class="ell">${t('senin tarayıcın · ayrı depo · ajan süremez', 'your browser · own storage · agents cannot drive it')}</span></span>
        <span class="acts">${ib('expand', t('Büyüt', 'Maximise'), { sm: true })}${ib('more', t('Önizleme menüsü', 'Preview menu'), { sm: true, popup: 'menu' })}</span></div>
      ${o.tabs || ''}${toolbar(o)}
      <div class="pane-body" style="position:relative">${o.body || site({ picked: o.picked })}${o.after || ''}</div>
    </section>`;
  }

  function agentPane(a, o = {}) {
    return `<section class="pane ${a.c}" aria-label="${t('Ajanın tarayıcısı', 'Agent\'s browser')}: ${F.esc(F.stripTags(a.name))}">
      <div class="pane-head"><span class="agent-label">${ic('eye', 'xs')}${t('Ajanın tarayıcısı', 'Agent\'s browser')}</span>${av(a, 'xs')}<span class="meta"><span class="ell"><b class="tx-1">${a.name}</b> · ${o.url || 'localhost:5174/sepet'}</span></span>
        ${o.state ? o.state : st('run', t('Sürüyor', 'Driving'))}
        <span class="acts">${ib('external', t('Kendi önizlemende aç', 'Open in your preview'), { sm: true })}${ib('more', t('Menü', 'Menu'), { sm: true, popup: 'menu' })}</span></div>
      <div class="frame">${o.body || asImage(site({ wrong: o.wrong, cursor: true }), t('Ajanın tarayıcısından son kare', 'Latest frame from the agent\'s browser') + ': ' + (o.url || 'localhost:5174/sepet'))}</div>
      <div class="frame-foot">${ic('image', 'xs')}<span>${o.foot || t('JPEG kareler · 15 fps · yalnız izlersin, tıklamaların ajana gitmez', 'JPEG frames · 15 fps · view only, your clicks do not reach the agent')}</span></div>
    </section>`;
  }

  const bar = (meta, right = '') => ({ title: t('Önizleme', 'Preview'), meta, right: right + F.seg(t('Görünüm', 'View'), [['b', t('Tarayıcı', 'Browser'), 'globe'], ['p', t('Telefon', 'Phone'), 'phone']], 'b') });

  function normal() {
    const tip = `<div class="pick-tip" role="dialog" aria-label="${t('Seçilen öğe', 'Picked element')}" style="right:22px;top:250px">
      <div class="sel">button.site-btn · 216 × 36</div>
      <div class="row t-meta">${ic('message', 'xs tx-2')}<span>${t('Ajana gönder: öğe, seçici ve ekran görüntüsü', 'Send to agent: element, selector and screenshot')}</span></div>
      ${F.select(t('Kime', 'To'), `${A.name}`, { hideLabel: false, icon: 'user' })}
      <div class="row">${btn(t('Gönder', 'Send'), { kind: 'primary', sm: true, kbd: '↵' })}${btn(t('Vazgeç', 'Cancel'), { sm: true, kind: 'ghost', kbd: 'Esc' })}</div></div>`;
    return F.win({
      rail: { active: 'onizleme', current: 'odeme' }, titlebar: { bell: 2 },
      bar: bar(t('2 önizleme · worktree başına ayrı port', '2 previews · a separate port per worktree')),
      body: `<div class="pv">${userPane({ picking: true, picked: true, after: tip })}${agentPane(A, { wrong: true })}</div>`,
    });
  }

  function empty() {
    const ports = [['5174', A.wt, A], ['5175', H.wt, H]];
    return F.win({
      rail: { active: 'onizleme' }, titlebar: {},
      bar: bar(t('Açık önizleme yok', 'No open preview')),
      body: `<div class="pv one">${userPane({ url: '', urlFocus: true, body: F.empty({ icon: 'globe', title: t('Bir adres aç', 'Open an address'), text: t('Çalışan geliştirme sunucuları aşağıda; her worktree kendi portunda, aynı projedeki ajanlar birbirinin sunucusunu ezmez.', 'Running dev servers are listed below; each worktree has its own port, so agents in the same project never clobber each other\'s server.'), extra: `<ul class="col gap-1" style="width:420px;margin-top:12px;text-align:left">${ports.map(([p, wt, a]) => `<li><button type="button" class="list-row card">${ic('globe', 'sm tx-2')}<span class="mono">localhost:${p}</span><span class="wt">${ic('branch', 'xs')}<span class="ell">${wt}</span></span><span class="grow"></span>${av(a, 'xs')}</button></li>`).join('')}</ul>
            <p class="t-meta" style="margin-top:10px">${t('Sunucu yok mu? Ajana "geliştirme sunucusunu başlat" de ya da ⌃` ile terminali aç.', 'No server? Ask an agent to "start the dev server" or open the terminal with ⌃`.')}</p>` }) })}</div>`,
    });
  }

  function loading() {
    return F.win({
      rail: { active: 'onizleme', current: 'odeme' }, titlebar: { bell: 2 },
      bar: bar(t('Yükleniyor', 'Loading')),
      body: `<div class="pv">${userPane({ loading: true, body: `<div class="progress" style="border-radius:0" role="progressbar" aria-label="${t('Sayfa yükleniyor', 'Page loading')}" aria-valuenow="40" aria-valuemin="0" aria-valuemax="100"><i style="width:40%"></i></div>${F.loadingBlock(t('Sayfa yükleniyor', 'Page loading'))}` })}
        ${agentPane(A, { state: `<span class="st idle"><span class="spin" aria-hidden="true"></span>${t('Bağlanıyor', 'Connecting')}</span>`, body: `<div class="asleep"><span class="spin" aria-hidden="true"></span><span class="t-meta">${t('İlk kare bekleniyor…', 'Waiting for the first frame…')}</span></div>`, foot: t('Ajanın Chromium\'u açılıyor (hub)', 'The agent\'s Chromium is starting (hub)') })}</div>`,
    });
  }

  function error() {
    return F.win({
      rail: { active: 'onizleme', current: 'odeme' }, titlebar: { bell: 2 },
      bar: bar(t('localhost:5174 yanıt vermiyor', 'localhost:5174 is not responding')),
      body: `<div class="pv">${userPane({ err: true, body: F.empty({ icon: 'globe', tone: 'err', title: t('localhost:5174 yanıt vermiyor', 'localhost:5174 is not responding'), text: t('Bağlantı reddedildi. Bu worktree\'nin geliştirme sunucusu çalışmıyor gibi.', 'Connection refused. The dev server for this worktree does not seem to be running.'), acts: `${btn(t('Geliştirme sunucusunu başlat', 'Start the dev server'), { kind: 'primary', icon: 'play' })}${btn(t('Yeniden dene', 'Try again'), { kbd: '⌘R' })}`, extra: `<p class="mono t-meta tx-2" style="margin-top:6px">pnpm dev · kumbara/package.json · ${t('port', 'port')} 5174</p>` }) })}
        ${agentPane(A, { state: st('err', t('Kare gelmiyor', 'No frames')), body: F.empty({ icon: 'alert', tone: 'err', title: t('Ajanın tarayıcısı kapandı', 'The agent\'s browser closed'), text: t('Chromium çöktü; hub yeniden açmayı denedi (1/2). Ajan etkilenmedi.', 'Chromium crashed; the hub tried to reopen it (1/2). The agent is unaffected.'), acts: btn(t('Yeniden aç', 'Reopen'), { sm: true }) }), foot: t('Son kare 14:21:07', 'Last frame 14:21:07') })}</div>`,
    });
  }

  function many() {
    const tabs = [['localhost:5174/sepet', true], ['localhost:5174/odeme', false], ['localhost:5175/harita', false], ['localhost:5174/giris', false], ['localhost:6006 · Storybook', false], ['localhost:5174/hesap', false]];
    const tabsHtml = `<div class="pv-tabs"><div role="tablist" aria-label="${t('Önizleme sekmeleri', 'Preview tabs')}" style="display:flex;min-width:0;flex:1 1 auto">${tabs.map(([u, on]) => `<button type="button" role="tab" class="tab" style="flex:0 1 auto;min-width:72px" aria-selected="${on}">${ic('globe', 'xs')}<span class="ell">${u}</span></button>`).join('')}</div><span class="more" style="margin-left:auto;display:flex;align-items:center;padding:0 6px;flex:none">${ib('plus', t('Yeni sekme', 'New tab'), { sm: true, kbd: '⌘T' })}</span></div>`;
    const logs = [
      ['err', 'TypeError: toplam.toFixed is not a function', 'sepet.ts:41'],
      ['warn', t('Uyarı: anahtar eksik (key) · SepetListesi', 'Warning: missing key · SepetListesi'), 'SepetListesi.tsx:12'],
      ['info', 'GET /api/sepet 200 · 38 ms', 'network'],
      ['err', 'Uncaught (in promise) 401 /api/odeme', 'odeme.ts:88'],
      ['info', 'GET /api/kur 200 · 112 ms', 'network'],
      ['warn', t('Yavaş görüntü: urun-3.webp 1,2 MB', 'Slow image: urun-3.webp 1.2 MB'), 'network'],
      ['info', '[vite] hot updated: /src/sepet/sepet.ts', 'vite'],
    ];
    const consoleHtml = `<div class="console" role="log" aria-label="${t('Konsol', 'Console')}">
      <div class="row" style="padding:4px 8px;border-bottom:1px solid var(--line-1)"><b class="t-meta">${t('Konsol', 'Console')}</b>${F.tag(t('2 hata', '2 errors'), 'err')}${F.tag(t('2 uyarı', '2 warnings'), 'halt')}<span class="grow"></span>${btn(t('Hataları ajana ver', 'Give errors to agent'), { sm: true, icon: 'send' })}${ib('x', t('Konsolu kapat', 'Close console'), { sm: true })}</div>
      ${logs.map(([k2, m, s]) => `<div class="ln ${k2}">${ic(k2 === 'err' ? 'alert' : k2 === 'warn' ? 'alert' : 'info', 'xs')}<span>${m}</span><span class="src">${s}</span></div>`).join('')}</div>`;
    return F.win({
      rail: { active: 'onizleme', current: 'odeme', chats: D.CHATS.concat(D.MANY), counts: { bekleyenler: 9, inceleme: 23 } }, titlebar: { bell: 9 },
      bar: bar(t('6 sekme · 2 ajan tarayıcısı · 2 hata', '6 tabs · 2 agent browsers · 2 errors')),
      body: `<div class="pv" style="grid-template-columns:minmax(0,1.5fr) minmax(0,1fr)">${userPane({ tabs: tabsHtml, console: true, body: `<div style="flex:1;min-height:0;display:flex;flex-direction:column;overflow:hidden">${site()}</div>${consoleHtml}` })}
        <div class="col gap-2" style="min-height:0;display:grid;grid-template-rows:1fr 1fr;gap:var(--s2)">${agentPane(A, { wrong: true })}${agentPane(H, { url: 'localhost:5175/harita', body: asImage(`<div class="site" data-theme="light"><div class="site-h"><span class="site-logo">H</span><b>${t('Harita', 'Map')}</b></div><div class="empty"><p>${t('Harita karoları yükleniyor…', 'Loading map tiles…')}</p></div></div>`, t('Ajanın tarayıcısından son kare', 'Latest frame from the agent\'s browser') + ': localhost:5175/harita') })}</div></div>`,
    });
  }

  F.screen({
    id: 'onizleme-tarayici', no: '14', title: ['Önizleme · tarayıcı', 'Preview · browser'], css,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok'],
    render: s => ({ normal, bos: empty, yukleniyor: loading, hata: error, cok: many })[s](),
  });
})();
