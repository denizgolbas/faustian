/* 04 · Ajanlar: yan yana sohbetler. Serbest düzen (sahip kararı, plan/13): bölmeler, sekme grupları,
   Izgara/Yığın/Odak yalnız hazır şablon. Bölme sayısı ui.maxPanes limiti; görünmeyen/fazla adalar uyur. */
(function () {
  const { t, ic, k, btn, ib, st, av, D, pct } = F;
  const A = id => D.chat(id);

  // MCP paneli (98k3ly): başlıktaki "MCP n" çipinin açtığı pencere.
  const css = `
  .chip .dot { width: 6px; height: 6px; margin-left: 2px; }
  .mcpop { position: absolute; top: 6px; right: 8px; width: 452px; max-width: calc(100% - 16px); z-index: 21; display: flex; flex-direction: column; background: var(--bg-2); border: 1px solid var(--line-2); border-radius: var(--r-lg); box-shadow: var(--shadow-3); overflow: hidden; }
  .mcpop-h { display: flex; align-items: center; gap: 8px; padding: 8px 8px 8px 12px; border-bottom: 1px solid var(--line-1); min-width: 0; }
  .mcpop-h h3 { margin: 0; font-size: var(--t-ui); font-weight: var(--w-semi); white-space: nowrap; }
  .mcpop-h .ell { min-width: 0; }
  .mcpop .banner { border-bottom: 1px solid var(--line-1); }
  .mcpop-l { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .mcpop-r { display: grid; grid-template-columns: 8px minmax(0, 1fr) auto; gap: 2px 10px; align-items: start; padding: 8px 12px; }
  .mcpop-r + .mcpop-r { border-top: 1px solid var(--line-1); }
  .mcpop-r > .dot { margin-top: 6px; }
  .mcpop-r > .toggle { margin-top: 1px; }
  .mcpop-r .l1 { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; min-width: 0; }
  .mcpop-r .nm { font-weight: var(--w-medium); }
  .mcpop-r.off .nm { color: var(--tx-2); font-weight: var(--w-regular); }
  .mcpop-r .meta { font-size: var(--t-meta); color: var(--tx-2); }
  .mcpop-r .act { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 4px; }
  .mcpop-f { display: flex; align-items: center; gap: 6px; padding: 8px 12px; border-top: 1px solid var(--line-1); flex-wrap: wrap; }
  .mcpop .toggle:disabled { opacity: .45; }
  `;

  /* ---- sohbet gövdeleri (başka ekranlar da kullanır: F.body.*) ---- */
  const body = {};
  body.odeme = (o = {}) => `<div class="chat tight to-bottom fade-top ${o.read ? 'read' : ''}">
      ${o.tall ? `<div class="m-user">${t('Kumbara uygulamasında sepet toplamı bazen 1 kuruş sapıyor. Önce nedenini bul.', 'In the kumbara app the cart total is sometimes off by one cent. Find out why first.')}</div>
      <div class="m-agent"><p>${t('Nedeni buldum: indirim önce yuvarlanıyor, sonra KDV ekleniyor. Üç yerde farklı sırayla yapılıyor.', 'Found it: the discount is rounded first and VAT is added afterwards, in a different order in three places.')}</p><p>${t('Plan:', 'Plan:')}</p></div>
      <ol class="card col gap-1 t-ui" style="padding:10px 14px;flex:none">${[t('Yuvarlamayı tek fonksiyona topla', 'Move rounding into one function'), t('Sepeti ve faturayı ona bağla', 'Wire cart and invoice to it'), t('1 kuruşluk sapma için test yaz', 'Add a test for the one-cent drift')].map((x, i) => `<li class="row">${i < 1 ? F.ic('check', 'xs ink-ok') : '<span class="dot" aria-hidden="true"></span>'}<span class="${i < 1 ? 'tx-2' : ''}">${x}</span></li>`).join('')}</ol>` : ''}
      <div class="m-user">${t('Sepette indirim kodu kabul edilince toplamı yeniden hesapla, kuruş yuvarlamasını tek yere topla.', 'When a discount code is accepted, recompute the cart total and move cent rounding into one place.')}</div>
      <div class="m-agent">${t('Yuvarlama şu an üç yerde ayrı yapılıyor. Hepsini <code>paraYuvarla()</code> içine alıp sepeti ona bağlıyorum.', 'Rounding happens in three separate places. I am moving all of it into <code>paraYuvarla()</code> and wiring the cart to it.')}</div>
      <div class="steps">
        <div class="step">${ic('eye', 'xs')}<span class="v">${t('Okudu', 'Read')}</span><span>${t('4 dosya', '4 files')}</span><span class="t">12 ${t('sn', 's')}</span></div>
        <div class="step">${ic('pencil', 'xs')}<span class="v">${t('Düzenledi', 'Edited')}</span><span class="f">para/yuvarla.ts</span><span class="plus">+18</span><span class="minus">−2</span><span class="t">4 ${t('sn', 's')}</span></div>
        <div class="step live">${ic('pencil', 'xs')}<span class="v">${t('Düzenliyor', 'Editing')}</span><span class="f">sepet/sepet.ts</span><span class="plus">+6</span><span class="minus">−9</span></div>
      </div>
      ${o.diff === false ? '' : `<div class="mini-diff"><div class="hd">${ic('file', 'xs')}<b class="mono" style="font-size:11.5px">sepet/sepet.ts</b><span class="tx-3">${t('satır 41', 'line 41')}</span><span class="acts">${btn(t('Kodda aç', 'Open in Code'), { sm: true, kind: 'ghost' })}</span></div>
        <div class="l del"><span class="n">41</span><span class="s">−</span><span>  <span class="k">const</span> toplam = Math.<span class="fn">round</span>(ara * (<span class="nu">1</span> − oran) * <span class="nu">100</span>) / <span class="nu">100</span>;</span></div>
        <div class="l add"><span class="n">41</span><span class="s">+</span><span>  <span class="k">const</span> toplam = <span class="fn">paraYuvarla</span>(ara * (<span class="nu">1</span> − oran));</span></div>
        <div class="l add"><span class="n">42</span><span class="s">+</span><span>  <span class="k">if</span> (kod) olay.<span class="fn">yay</span>(<span class="s">'indirim'</span>, { kod, toplam });<span class="caret"></span></span></div>
      </div>`}
    </div>${F.composer(A('odeme'), { focus: o.focus })}`;

  body.test = (o = {}) => `<div class="chat tight to-bottom fade-top">
      <div class="m-user">${t('CI\'de ara sıra düşen ödeme testini bul ve kalıcı düzelt.', 'Find the payment test that fails now and then in CI and fix it for good.')}</div>
      <div class="m-agent">${t('Son 20 CI çalışmasında yalnız <code>odeme.test.ts</code> düşmüş, hep zaman aşımıyla. Sahte saat 30 sn ilerlemiyordu, düzelttim.', 'In the last 20 CI runs only <code>odeme.test.ts</code> failed, always on timeout. The fake clock did not advance 30 s; fixed.')}</div>
      <div class="steps">
        <div class="step">${ic('search', 'xs')}<span class="v">${t('Aradı', 'Searched')}</span><span class="f">"zamanAşımı"</span><span>· ${t('7 sonuç', '7 hits')}</span></div>
        <div class="step">${ic('pencil', 'xs')}<span class="v">${t('Düzenledi', 'Edited')}</span><span class="f">api/odeme.test.ts</span><span class="plus">+4</span><span class="minus">−4</span></div>
      </div>
      ${o.answered ? `<div class="perm done"><div class="hd">${ic('check', 'sm ink-ok')}<span>${t('İzin verildi: bir kez', 'Allowed once')}</span></div></div>` : permCard({})}
    </div>${F.composer(A('test'), { sm: true })}`;

  function permCard(o) {
    return `<div class="perm" role="group" aria-label="${t('İzin isteği: komut çalıştırmak', 'Permission request: run a command')}">
      <div class="hd">${ic('terminal', 'sm')}<span>${t('Komut çalıştırmak istiyor', 'Wants to run a command')}</span><span class="risk low ml-auto">${ic('shield', 'xs')}${t('Düşük risk', 'Low risk')}</span></div>
      <div class="what">pnpm test --filter api -- odeme</div>
      <div class="acts">${btn(t('Bir kez izin ver', 'Allow once'), { kind: 'primary', sm: true, kbd: 'Y' })}${btn(t('Bu komuta hep', 'Always for this command'), { sm: true, kbd: 'A' })}${btn(t('Reddet', 'Deny'), { sm: true, kind: 'ghost', kbd: 'N' })}</div>
    </div>`;
  }
  body.perm = permCard;

  body.erisim = () => `<div class="chat tight to-bottom fade-top">
      <div class="steps">
        <div class="step">${ic('eye', 'xs')}<span class="v">${t('Okudu', 'Read')}</span><span>${t('9 dosya', '9 files')}</span><span class="t">40 ${t('sn', 's')}</span></div>
        <div class="step">${ic('terminal', 'xs')}<span class="v">${t('Çalıştırdı', 'Ran')}</span><span class="f">pnpm test form</span><span class="ink-ok">· ${t('geçti', 'passed')}</span></div>
      </div>
      <div class="m-agent">${t('Ödeme formundaki 6 alanın etiketi eksikti, sekme sırası tutarsızdı. Etiketleri ekledim, sırayı düzelttim; kontrast için iki rengi koyulaştırdım.', 'Six fields in the payment form had no label and the tab order was inconsistent. I added labels, fixed the order and darkened two colours for contrast.')}</div>
      <div class="card" style="flex:none"><div class="card-h"><b>${t('3 dosya değişti', '3 files changed')}</b><span class="tx-3 t-meta">· ${t('testler geçti', 'tests passed')}</span></div>
        <div class="card-b col gap-1 mono" style="font-size:12px">
          <div class="row"><span class="grow">form/OdemeFormu.tsx</span><span class="ink-ok">+24</span><span class="ink-err">−11</span></div>
          <div class="row"><span class="grow">tema/renkler.ts</span><span class="ink-ok">+2</span><span class="ink-err">−2</span></div>
          <div class="row"><span class="grow">form/odak.test.tsx</span><span class="ink-ok">+38</span></div>
        </div>
        <div class="row wrap" style="padding:0 14px 12px">${btn(t('İncele', 'Review'), { kind: 'primary', sm: true, icon: 'diff', kbd: '⌃⌘4' })}${btn(t('Hepsini kabul et', 'Accept all'), { sm: true })}<span class="grow"></span>${btn(t('Arşivle', 'Archive'), { sm: true, kind: 'ghost' })}</div>
      </div>
    </div>${F.composer(A('erisim'), { sm: true, ph: t('Devam ettir…', 'Follow up…') })}`;

  body.harita = () => `<div class="chat tight to-bottom fade-top">
      <div class="m-user">${t('Harita yakınlaşınca işaretler titriyor. Nedenini bul, önce bana planı göster.', 'Markers flicker when the map zooms. Find out why and show me a plan first.')}</div>
      <div class="steps">
        <div class="step">${ic('search', 'xs')}<span class="v">${t('Aradı', 'Searched')}</span><span class="f">useMarkers</span><span>· ${t('3 sonuç', '3 hits')}</span><span class="t">2 ${t('sn', 's')}</span></div>
        <div class="step live">${ic('eye', 'xs')}<span class="v">${t('Okuyor', 'Reading')}</span><span class="f">harita/MapView.tsx</span></div>
      </div>
      <div class="think">${t('Her yakınlaşmada işaret dizisi yeniden kuruluyor gibi; anahtarlar dizinden geliyor olabilir…', 'The marker array seems to be rebuilt on every zoom; keys may come from the index…')}</div>
    </div>${F.composer(A('harita'), { sm: true })}`;

  body.notlar = () => `<div class="chat tight to-bottom fade-top">
      <div class="m-agent">${t('Sürüm notlarını iki biçimde yazabilirim. Hangisi?', 'I can write the release notes in two ways. Which one?')}</div>
      <div class="perm" role="group" aria-label="${t('Soru', 'Question')}"><div class="hd">${ic('question', 'sm')}<span>${t('Soru', 'Question')}</span></div>
        <div class="col gap-1" role="radiogroup" aria-label="${t('Seçenekler', 'Options')}">
          <button type="button" class="opt" role="radio" aria-checked="true" aria-keyshortcuts="1"><span>${t('Kullanıcıya göre: ne değişti, ne yapmalı', 'For users: what changed, what to do')}</span>${k('1')}</button>
          <button type="button" class="opt" role="radio" aria-checked="false" aria-keyshortcuts="2"><span>${t('Geliştiriciye göre: PR listesi', 'For developers: list of PRs')}</span>${k('2')}</button>
        </div></div>
    </div>${F.composer(A('notlar'), { sm: true, ph: t('Ya da kendi cevabını yaz…', 'Or type your own answer…') })}`;

  body.belge = () => `<div class="chat tight to-bottom fade-top">
      <div class="m-agent">${t('İşi ikiye böldüm; iki alt ajan çalışıyor. Ben bekliyorum, bitince birleştireceğim.', 'I split the work in two; two sub-agents are running. I will merge when they finish.')}</div>
      <div class="col gap-1">
        <div class="row t-meta"><span class="av xs c5" aria-hidden="true">b1</span><span class="w-med">${t('API sayfaları', 'API pages')}</span>${st('run', t('Çalışıyor', 'Working'))}</div>
        <div class="row t-meta"><span class="av xs c5" aria-hidden="true">b2</span><span class="w-med">${t('Örnek kodlar', 'Code samples')}</span>${st('wait', t('İzin istiyor', 'Needs permission'))}</div>
      </div>
    </div>${F.composer(A('belge'), { sm: true })}`;

  body.generic = (a) => `<div class="chat tight to-bottom fade-top"><div class="steps"><div class="step ${a.state === 'run' ? 'live' : ''}">${ic('pencil', 'xs')}<span class="v">${a.line}</span></div></div></div>`;
  F.body = body;

  /* ---- başlık çipleri (s928ih) ---- */
  // Ajanın bağlamı, kimlerle konuşabildiği (menüsü adları sayar), kimin başlattığı (o sohbete gider). Başlık satırındadırlar;
  // dar bölmede önce kısalır, sığmazsa "+N" düğmesine katlanırlar (F.chatPane).
  const chips = {
    ctx: n => ({ text: `${t('Bağlam', 'Context')} <b>${n}%</b>` }),
    talks: n => ({ text: `${t('Konuşabilir:', 'Talks with:')} <b>${n} ${t('ajan', n === 1 ? 'agent' : 'agents')}</b>`, title: [A('test').name, A('harita').name].slice(0, n).map(F.stripTags).join('\n'), button: true, popup: 'menu' }),
    by: id => ({ text: t(`↳ ${F.stripTags(A(id).name)} başlattı`, `↳ started by ${F.stripTags(A(id).name)}`), title: t(`${F.stripTags(A(id).name)} sohbetine git`, `Go to ${F.stripTags(A(id).name)}`), button: true }),
    // Bağlam'dan sonra; hiç kısalmaz (whole), sığmazsa öteki çiplerle "+N"e katlanır. Uyarı noktası bir sunucu başlamadığında
    // ya da giriş beklediğinde; söylediği ekran okuyucu için yazılı.
    mcp: (n, o = {}) => ({ text: `MCP <b>${n}</b>${o.warn ? `<span class="dot err" aria-hidden="true"></span><span class="sr-only">, ${t('bir sunucu başlamadı, biri giriş bekliyor', 'one server did not start, one waits for a sign-in')}</span>` : ''}`, title: t('Bu sohbetin MCP sunucuları', 'This chat\'s MCP servers'), button: true, popup: 'dialog', expanded: !!o.open, cls: 'whole' }),
  };

  // Uygulamada Bağlam çipi hiç kısalmaz (fa-hc-whole); MCP durumlarında da öyle çizilir.
  const whole = c => ({ ...c, cls: 'whole' });

  /* ---- MCP paneli (98k3ly) ---- */
  // Sohbetin sunucuları, chat.mcp'nin söylediği gibi: adı, türü, nereden geldiği ve durumu; değer hiç görünmez. Anahtar bu
  // sohbette verir ya da kapatır (chat.mcpSet). Ajan boştaysa oturumunu kaldığı yerden yeniden açarak hemen geçer; çalışırken
  // tur bitince (bekliyor). Aracın kendi okuduğu sunucu burada kapatılmaz; Ayarlar'da kapalı olan buradan açılmaz.
  // Giriş kartla: panelde giriş düğmesi yok (hub'da giriş başlatan bir işlem yok); satır giriş durumunu söyler, giriş
  // sohbetteki kartla yapılır.
  const kind = x => F.tag(x === 'stdio' ? t('Komut', 'Command') : t('Adres', 'Address'));
  const MCP = (o = {}) => [
    { name: 'faustian', kind: 'stdio', dot: 'done', meta: t('Faustian\'ın kendisi · çalışıyor', 'Faustian\'s own · running'), on: true },
    { name: 'takvim', kind: 'http', dot: 'wait', meta: t('Yalnız izin verilen sohbetlere · bu sohbetten çıkarıldı', 'Only to the chats it is given to · taken from this chat'), tag: F.tag(t('Tur bitince geçerli', 'After the turn'), 'ember'), on: false, pending: true },
    { name: 'linear', kind: 'http', dot: 'wait', meta: t('Faustian\'da eklendi · giriş gerekiyor', 'Added in Faustian · needs a sign-in'), act: `<span class="t-meta tx-2">${t('Giriş sohbetteki kartla yapılır.', 'The sign-in is done on the card in the chat.')}</span>`, on: true },
    { name: 'veritabani', kind: 'stdio', dot: 'err', meta: t('kumbara projesinde', 'In kumbara'), tag: F.tag(t('Başlamadı', 'Did not start'), 'err'), act: `<span class="t-meta tx-2">${t('Düzeltince Araçları yenile ile yeniden dene.', 'Once fixed, try again with Refresh tools.')}</span>`, on: true },
    { name: 'notlar', kind: 'stdio', dot: '', meta: t('Yalnız izin verilen sohbetlere · bu sohbete verilmedi', 'Only to the chats it is given to · not given to this chat'), on: false, off: true },
    { name: 'belgeler', kind: 'http', dot: 'done', meta: t('Claude Code kendisi okuyor; onun ayarında kapatılır.', 'Claude Code reads it itself; it is turned off in its own settings.'), tag: F.tag(t('Kendisi okuyor', 'Reads it itself'), 'info'), native: true },
    { name: 'eski', kind: 'http', dot: '', meta: t('Gemini ayarları · Ayarlar\'da kapalı, hiçbir sohbete verilmiyor', 'Gemini settings · off in the Settings, given to no chat'), act: btn(t('Ayarlar\'da aç', 'Open in Settings'), { sm: true, kind: 'ghost', icon: 'gear' }), off: true, settingsOff: true },
  ].filter(r => !o.short || ['faustian', 'linear', 'veritabani'].includes(r.name));

  function mcpRow(r, o) {
    const ctl = r.native || r.settingsOff ? '<span></span>'
      : `<button type="button" class="toggle" role="switch" aria-checked="${r.on}" aria-label="${F.esc(t(`${r.name} bu sohbete verilsin`, `Give ${r.name} to this chat`))}"${o.locked ? ' disabled' : ''}></button>`;
    return `<li class="mcpop-r ${r.off ? 'off' : ''}"><span class="dot ${r.dot}" aria-hidden="true"></span>
      <span class="col" style="min-width:0"><span class="l1"><span class="nm">${r.name}</span>${kind(r.kind)}${r.tag || ''}</span><span class="meta">${r.meta}</span>${r.act ? `<span class="act">${r.act}</span>` : ''}</span>${ctl}</li>`;
  }

  // Panelin arkasındaki sohbet kısa ve yukarıda: altında kalan yazı gölgede kalmaz. Yazılmış taslak bestecide durur.
  const mcpBody = a => `<div class="chat tight">
      <div class="m-user">${t('Kumbara uygulamasında sepet toplamı bazen 1 kuruş sapıyor. Önce nedenini bul.', 'In the kumbara app the cart total is sometimes off by one cent. Find out why first.')}</div>
      <div class="m-agent"><p>${t('Nedeni buldum: indirim önce yuvarlanıyor, sonra KDV ekleniyor.', 'Found it: the discount is rounded first and VAT is added afterwards.')}</p></div>
    </div>${F.composer(a, { focus: true })}`;

  function mcpPanel(a, o = {}) {
    const banner = o.locked
      ? `<div class="banner halt" role="note">${ic('alert', 'sm')}<span><b>${t('Bu sohbette değiştirilemez.', 'Cannot be changed in this chat.')}</b> ${t(`${F.stripTags(a.toolName || a.tool)} oturumunu yeniden açamıyor; sunucular değişirse konuşma kaybolur. Yeni bir sohbet Ayarlar'daki gibi alır.`, `${F.stripTags(a.toolName || a.tool)} cannot take its session up again; changing the servers would lose the conversation. A new chat gets them as the Settings say.`)}</span></div>`
      : o.pending ? `<div class="banner wait" role="status">${ic('clock', 'sm')}<span><b>${t('Tur bitince geçerli.', 'Applies after the turn.')}</b> ${t('Ajan çalışıyor; tur bitince oturumunu kaldığı yerden yeniden açar. Yazdığın taslak kalır.', 'The agent is working; when the turn ends it takes its session up again where it was. Your draft stays.')}</span></div>` : '';
    return `<div class="mcpop" role="dialog" aria-labelledby="mcp-h-${a.id}" style="${o.style || ''}">
      <div class="mcpop-h"><h3 class="t-ui" id="mcp-h-${a.id}">${t('MCP sunucuları', 'MCP servers')}</h3><span class="t-meta tx-2 ell">${a.name}</span><span class="grow"></span>${ib('x', t('Kapat', 'Close'), { sm: true, kbd: 'Esc' })}</div>
      ${banner}<ul class="mcpop-l" aria-label="${t('Sunucular', 'Servers')}">${MCP(o).map(r => mcpRow(r, o)).join('')}</ul>
      <div class="mcpop-f">${btn(t('Araçları yenile', 'Refresh tools'), { sm: true, icon: 'refresh' })}<span class="grow"></span>${btn(t('Ayarlar › MCP sunucuları', 'Settings › MCP servers'), { sm: true, kind: 'ghost', icon: 'gear' })}</div>
    </div>`;
  }


  /* ---- düzen çubuğu ---- */
  function bar(o = {}) {
    return {
      title: t('Ajanlar', 'Agents'),
      meta: o.meta !== undefined ? o.meta : t('4 açık · 2 çalışıyor · 1 seni bekliyor', '4 open · 2 working · 1 waiting on you'),
      right: `${F.seg(t('Kapsam', 'Scope'), [['p', 'kumbara'], ['all', t('Tüm projeler', 'All projects')]], 'p')}
        <button type="button" class="btn sm" aria-haspopup="menu">${ic('layers', 'xs')}<span class="sr-only">${t('Kayıtlı düzen', 'Saved layout')}:</span><span>${t('Çalışma düzeni', 'Working layout')}</span>${ic('chev-d', 'xs')}</button>
        ${F.seg(t('Düzen şablonu', 'Layout template'), [['grid', t('Izgara', 'Grid'), 'grid'], ['stack', t('Yığın', 'Stack'), 'stack'], ['focus', t('Odak', 'Focus'), 'focus']], o.tpl || 'grid')}
        ${ib('split', t('Böl', 'Split'), { kbd: '⌘\\' })}`,
    };
  }

  function tabGroup(ids, sel, o = {}) {
    const a = A(sel);
    return `<section class="pane ${a.c} ${o.attn ? 'attn' : ''}" aria-label="${t('Sekme grubu', 'Tab group')}">
      <div class="tabs"><div role="tablist" aria-label="${t('Sekmeler', 'Tabs')}" style="display:flex">${ids.map(id => { const c = A(id); return `<button type="button" role="tab" class="tab ${c.c}" aria-selected="${id === sel}">${av(c, 'xs')}<span class="ell">${c.name}</span>${c.state === 'wait' || c.state === 'q' ? '<span class="dot wait" aria-hidden="true"></span>' : c.state === 'done' ? ic('check', 'xs ink-ok') : ''}</button>`; }).join('')}</div>
        <span class="more">${ib('plus', t('Bu gruba sohbet ekle', 'Add a chat to this group'), { sm: true })}</span></div>
      <div class="pane-head" style="border-top:0">${av(a, 'sm')}<span class="meta"><span class="ell">${a.accName} · ${a.model}</span><span class="wt">${ic('branch', 'xs')}<span class="ell">${a.wt}</span></span></span>${st(a.state, D.STATE_TEXT[a.state]())}<span class="acts">${ib('expand', t('Odakta aç', 'Open in focus'), { sm: true })}${ib('more', t('Sohbet menüsü', 'Chat menu'), { sm: true, popup: 'menu' })}</span></div>
      <div class="pane-body">${body[sel] ? body[sel]() : body.generic(a)}</div></section>`;
  }

  function normal() {
    return F.win({
      rail: { active: 'ajanlar', current: 'odeme' },
      titlebar: { bell: 2, crumb: t('4 ajan dalı', '4 agent branches') },
      bar: bar(),
      body: `<div class="panes" style="grid-template-columns: 1.15fr 1fr; grid-template-rows: 1fr 1fr;">
        ${F.chatPane(A('odeme'), { focused: true, body: body.odeme({ focus: true, tall: true }), style: 'grid-row: 1 / 3', chips: [chips.ctx(41), chips.talks(2)] })}
        ${F.chatPane(A('test'), { attn: true, body: body.test(), chips: [chips.by('odeme')] })}
        ${tabGroup(['harita', 'erisim', 'notlar'], 'harita')}
      </div>`,
    });
  }

  // Yığın şablonunun öteki ajanları: her biri bir şerit.
  const others = ids => ids.map(id => {
    const c = A(id);
    return `<li><button type="button" class="card ${c.c}" style="width:100%;padding:10px 12px;display:grid;grid-template-columns:22px 1fr;gap:2px 10px;text-align:left">${av(c, 'sm')}<span class="row"><b class="ell grow">${c.name}</b>${c.key ? k(c.key) : ''}</span><span></span><span class="t-meta ell ${c.state === 'wait' || c.state === 'q' ? 'ink-ember' : c.state === 'done' ? 'ink-ok' : c.state === 'halt' ? 'ink-halt' : c.state === 'limit' || c.state === 'sub' ? 'ink-info' : 'tx-2'}">${c.line}</span></button></li>`;
  }).join('');

  function stack() {
    const strips = others(['test', 'harita', 'erisim', 'notlar', 'belge', 'bagimlilik']);
    return F.win({
      rail: { active: 'ajanlar', current: 'odeme' }, titlebar: { bell: 2 },
      bar: bar({ tpl: 'stack' }),
      body: `<div class="panes" style="grid-template-columns: 1fr 300px;">
        ${F.chatPane(A('odeme'), { focused: true, body: body.odeme({ focus: true }) })}
        <aside aria-label="${t('Öteki ajanlar', 'Other agents')}" class="col gap-3" style="min-height:0"><div class="label" style="padding:4px 2px 0">${t('Öteki ajanlar · canlı', 'Other agents · live')}</div><ul class="col" style="gap:6px">${strips}</ul></aside>
      </div>`,
    });
  }

  function empty() {
    return F.win({
      rail: { active: 'ajanlar', chats: [], counts: { bekleyenler: 0, inceleme: 0 } }, titlebar: { crumb: '' },
      bar: bar({ meta: t('Açık ajan yok', 'No open agents') }),
      body: F.empty({
        icon: 'spark', title: t('Henüz ajan yok', 'No agents yet'),
        text: t('Bir işi anlat; Faustian uygun hesabı, modeli ve çalışma yerini seçer. Seçtiklerini burada görür, istersen değiştirirsin.', 'Describe a task; Faustian picks a suitable account, model and workspace. You see what it picked here and can change it.'),
        acts: `${btn(t('Ajana iş ver', 'Give an agent a task'), { kind: 'primary', kbd: '⌘N' })}${btn(t('Projeyi aç', 'Open project'), { kbd: '⌘O' })}`,
        extra: `<div class="col gap-1" style="margin-top:18px;width:360px;text-align:left"><div class="label">${t('Örnek işler', 'Example tasks')}</div>
          ${[['search', t('Bu projeyi bana anlat', 'Explain this project to me')], ['check', t('Düşen testleri bul ve düzelt', 'Find and fix failing tests')], ['pencil', t('README\'yi güncel hâle getir', 'Bring the README up to date')]].map(([i, x]) => `<button type="button" class="list-row card">${ic(i, 'sm tx-3')}<span>${x}</span></button>`).join('')}</div>`,
      }),
    });
  }

  function loading() {
    const snap = (a, extra = '') => `<section class="pane ${a.c}" aria-label="${t('Sohbet', 'Chat')}: ${F.esc(F.stripTags(a.name))}" aria-busy="true">
        <div class="pane-head">${av(a, 'sm')}<h2 class="nm t-ui">${a.name}</h2><span class="meta">${a.toolName} · ${a.accName}</span><span class="st idle"><span class="spin" aria-hidden="true"></span>${t('Canlanıyor', 'Waking up')}</span></div>
        <div class="pane-body"><div class="banner info">${ic('image', 'sm')}<span>${t('Son görüntü gösteriliyor; sohbet hazır olunca yerini alır.', 'Showing the last snapshot; the live chat replaces it when ready.')}</span></div>${F.loadingBlock(t('Sohbet yükleniyor', 'Loading chat'))}${extra}</div></section>`;
    return F.win({
      rail: { active: 'ajanlar', listLoading: false }, titlebar: { bell: 2 },
      bar: bar({ meta: t('Düzen geri yükleniyor · 3/4 bölme hazır', 'Restoring layout · 3/4 panes ready') }),
      body: `<div class="panes" style="grid-template-columns: 1.15fr 1fr; grid-template-rows: 1fr 1fr;">
        ${F.chatPane(A('odeme'), { focused: true, body: body.odeme({ focus: true }), style: 'grid-row: 1 / 3' })}
        ${F.chatPane(A('test'), { attn: true, body: body.test() })}
        ${snap(A('harita'))}
      </div>`,
    });
  }

  function error() {
    const crashed = A('harita');
    return F.win({
      rail: { active: 'ajanlar', current: 'odeme' }, titlebar: { bell: 2, phone: `<span class="st err">${ic('alert')}${t('Hub bağlantısı yok', 'Hub disconnected')}</span>` },
      bar: bar({ meta: t('Çevrimdışı · son durum gösteriliyor', 'Offline · showing last known state') }),
      body: `<div class="banner err" role="alert">${ic('alert', 'sm')}<span><b>${t('Hub\'a bağlanılamıyor.', 'Cannot reach the hub.')}</b> ${t('Ajanlar çalışmaya devam ediyor; bağlantı gelince kaldıkları yerden görünür. 12 sn önce koptu, yeniden deniyor (3).', 'Agents keep running; they reappear where they are once connected. Lost 12 s ago, retrying (3).')}</span><span class="end">${btn(t('Şimdi dene', 'Retry now'), { sm: true, kbd: '⌘R' })}${btn(t('Ayrıntılar', 'Details'), { sm: true, kind: 'ghost' })}</span></div>
      <div class="panes" style="grid-template-columns: 1.15fr 1fr; grid-template-rows: 1fr 1fr;">
        ${F.chatPane(A('odeme'), { stText: t('Son durum: çalışıyordu', 'Last known: working'), body: body.odeme().replace(/<div class="composer[\s\S]*$/, '') + F.composer(A('odeme'), { ro: true }), style: 'grid-row: 1 / 3' })}
        ${F.chatPane(A('test'), { attn: true, body: body.test().replace(/<div class="composer[\s\S]*$/, '') + F.composer(A('test'), { ro: true, sm: true }) })}
        <section class="pane ${crashed.c}" aria-label="${t('Sohbet', 'Chat')}: ${F.esc(F.stripTags(crashed.name))}"><div class="pane-head">${av(crashed, 'sm')}<h2 class="nm t-ui">${crashed.name}</h2><span class="meta">${crashed.toolName}</span>${st('err', t('Bölme çöktü', 'Pane crashed'))}</div>
          <div class="pane-body">${F.empty({ icon: 'alert', tone: 'err', title: t('Bu sohbet bölmesi iki kez çöktü', 'This chat pane crashed twice'), text: t('Ajan etkilenmedi, hub\'da çalışmaya devam ediyor. Taslağın kayıtlı.', 'The agent is unaffected and keeps running in the hub. Your draft is saved.'), acts: `${btn(t('Yeniden yükle', 'Reload'), { kind: 'primary', kbd: '⌘⇧R' })}${btn(t('Hata kaydı', 'Error log'), { kind: 'ghost' })}` })}</div></section>
      </div>`,
    });
  }

  function many() {
    // 6 bölme görünür (3 × 2, her biri ≥ 360 px); fazlası sekmelerde. Canlı ada sınırı 6: seçili olmayan sekmeler uyur.
    const ids = ['odeme', 'test', 'harita', 'erisim', 'notlar'];
    const panes = ids.map((id, i) => {
      const a = A(id);
      // Dar bölme (s928ih): ilkinin üç çipi sığmaz, "+3" düğmesine katlanır (F.fitHeadChips); ikincininki kısalır (…).
      const head = id === 'odeme' ? { chips: [chips.ctx(41), chips.talks(2), chips.by('belge')] } : id === 'test' ? { chips: [chips.by('odeme')] } : {};
      return F.chatPane(a, { focused: i === 0, attn: a.state === 'wait', showModel: false, wt: false, body: (body[id] ? body[id]() : body.generic(a)), ...head });
    }).join('');
    const grp = ['onbellek', 'belge', 'bagimlilik'];
    const sel = A('onbellek');
    const group = `<section class="pane ${sel.c}" aria-label="${t('Sekme grubu', 'Tab group')}">
      <div class="tabs"><div role="tablist" aria-label="${t('Sekmeler', 'Tabs')}" style="display:flex;min-width:0">${grp.map(id => { const c = A(id); return `<button type="button" role="tab" class="tab ${c.c}" style="flex:0 1 auto;min-width:64px" aria-selected="${id === 'onbellek'}">${av(c, 'xs')}<span class="ell">${c.name}</span>${id !== 'onbellek' ? ic('moon', 'xs tx-3') : ''}</button>`; }).join('')}</div>
        <span class="more" style="flex:none">${ib('more', t('Gruptaki öteki 5 sohbet', 'Other 5 chats in this group'), { sm: true, popup: 'menu' })}</span></div>
      <div class="pane-head">${av(sel, 'sm')}<h2 class="nm t-ui">${sel.name}</h2>${st(sel.state, D.STATE_TEXT[sel.state]())}</div>
      <div class="pane-body"><div class="asleep">${ic('moon', 'lg')}<span class="t-meta">${t('Uyuyordu: canlı ada sınırı 6. Seçilince 0,5 sn içinde canlanır; bu arada son görüntü gösterilir.', 'Was asleep: live island limit is 6. Wakes within 0.5 s when selected; the last snapshot shows meanwhile.')}</span><span class="row t-meta tx-2"><span class="spin" aria-hidden="true"></span>${t('Canlanıyor…', 'Waking up…')}</span></div></div></section>`;
    return F.win({
      rail: { active: 'ajanlar', current: 'odeme', chats: D.CHATS.concat(D.MANY), counts: { bekleyenler: 9, inceleme: 23 } }, titlebar: { bell: 9 },
      bar: bar({ meta: t('26 açık · 6 bölme · 8 sekmede · 6 canlı, 20 uyuyor', '26 open · 6 panes · 8 in tabs · 6 live, 20 asleep') }),
      body: `<div class="panes" style="grid-template-columns: repeat(3, minmax(360px, 1fr)); grid-template-rows: 1fr 1fr;">${panes}${group}</div>`,
    });
  }

  /** İpucu rozeti (.kbd.hint), pencerede verilen yerde. */
  const hintAt = (x, style) => `<span class="kbd hint" aria-hidden="true" style="${style}">${x}</span>`;

  function hints() {
    // İpucu kipi: ⌘ 400 ms basılı tutulunca her hedefin kısayolu görünür.
    const tip = hintAt;
    return normal() + `<div aria-hidden="true">
      ${tip('⌘N', 'left:196px;top:56px')}${tip('⌘I', 'left:196px;top:126px')}${tip('⌃⌘1', 'left:196px;top:94px')}${tip('⌃⌘2', 'left:196px;top:158px')}${tip('⌃⌘3', 'left:196px;top:188px')}${tip('⌃⌘4', 'left:196px;top:218px')}
      ${tip('⌘K', 'left:700px;top:10px')}${tip('⌘,', 'left:1404px;top:10px')}${tip('⌘\\', 'left:1400px;top:52px')}${tip('⌥⌘1', 'left:1160px;top:52px')}${tip('⌥⌘2', 'left:1236px;top:52px')}${tip('⌥⌘3', 'left:1310px;top:52px')}
      ${tip('⌘⇧↵', 'left:760px;top:96px')}${tip('Y', 'left:1000px;top:366px')}${tip('A', 'left:1124px;top:366px')}${tip('N', 'left:1220px;top:366px')}${tip('F6', 'left:300px;top:850px')}
    </div>` + F.note(t('İpucu kipi: ⌘ (Windows/Linux\'ta Ctrl) 400 ms basılı tutulunca her hedefin kısayolu üstünde görünür.', 'Hint mode: hold ⌘ (Ctrl on Windows/Linux) for 400 ms to show every target\'s shortcut.'), 'left:560px;top:860px');
  }

  // İpucu kipi, yan yana iki bölme ve açık çekmece: F6 durakları ve dar bölme. Rozetler BADGES'te (ölçülüp yerleştirildi).
  function hintsBeside() {
    const T = F.termDrawer;
    const dr = T.drawer({
      tabs: [['user', 'zsh · kumbara', { sel: true }]],
      body: T.term({ title: 'zsh · kumbara', meta: '~/kod/kumbara', lines: T.userLines() }),
    });
    // Rayda alt ajanlı sohbet yok: sözde dilde kırpılan satırı (ipucu durumunda bilinen) yeni bir durumda tekrarlamasın.
    return F.win({
      rail: { active: 'ajanlar', current: 'odeme', chats: D.CHATS.filter(c => !c.subs) }, titlebar: { bell: 2 },
      bar: bar({ meta: t('2 bölme · çekmece açık', '2 panes · drawer open') }),
      body: `<div class="panes" style="grid-template-columns: minmax(0, 1fr) 380px;">
        ${F.chatPane(A('odeme'), { focused: true, body: body.odeme({ focus: true, diff: false }), chips: [chips.ctx(41), chips.talks(2)] })}
        ${F.chatPane(A('harita'), { wt: false, showModel: false, body: body.harita() })}
      </div>`,
      drawer: dr,
    }) + `<div aria-hidden="true">${BESIDE_BADGES.map(([x, style]) => hintAt(x, style)).join('')}</div>`
      + F.note(t('F6 sırası: üst çubuk → ray → tuval (bölmeler soldan sağa: Ödeme akışı, Harita bileşeni) → çekmece; ⇧F6 tersine. Ekran okuyucunun okuma sırasıyla aynı. Rozet arayüzü kaplamaz: bölmeye sığmayan rozet çizilmez; bir bölmede rozetler birbirine değerse (dar bölmede) yalnız bölmenin kendi rozeti kalır (burada ⌘1, ⌘6).',
        'F6 order: title bar → rail → canvas (panes left to right: Checkout flow, Map component) → drawer; ⇧F6 the other way. The same as a screen reader\'s reading order. Badges do not cover the interface: one that does not fit in its pane is not drawn; when badges in a pane would touch (a narrow pane), only the pane\'s own badge is left (here ⌘1, ⌘6).'), 'left:440px;top:150px;max-width:460px');
  }
  // [tuş, yer]: üst çubuk, ray, tuval çubuğu, geniş bölme, dar bölmenin kendi rozeti, çekmece.
  const BESIDE_BADGES = [
    ['⌘K', 'left:700px;top:10px'], ['⌘,', 'left:1404px;top:10px'],
    ['⌘N', 'left:196px;top:56px'], ['⌃⌘1', 'left:196px;top:94px'], ['⌘I', 'left:196px;top:126px'], ['⌃⌘2', 'left:196px;top:158px'], ['⌃⌘3', 'left:196px;top:188px'], ['⌃⌘4', 'left:196px;top:218px'],
    ['⌥⌘1', 'left:1160px;top:52px'], ['⌥⌘2', 'left:1236px;top:52px'], ['⌥⌘3', 'left:1310px;top:52px'], ['⌘\\', 'left:1400px;top:52px'],
    ['⌘1', 'left:272px;top:80px'], ['⌘⇧↵', 'left:976px;top:84px'], ['↵', 'left:996px;top:488px'],
    ['⌘6', 'left:1060px;top:80px'], ['⌘⇧↵', 'left:1372px;top:84px'],
    ['⌃⇧`', 'left:1262px;top:560px'], ['⌘\\', 'left:1318px;top:560px'], ['⌃`', 'left:1398px;top:560px'],
  ];

  function drag() {
    const a = A('notlar');
    return F.win({
      rail: { active: 'ajanlar', current: 'odeme' }, titlebar: { bell: 2 },
      bar: bar({ meta: t('Sürükleniyor: Sürüm notları', 'Dragging: Release notes') }),
      body: `<div class="panes" style="grid-template-columns: 1.15fr 1fr; grid-template-rows: 1fr 1fr; position:relative">
        ${F.chatPane(A('odeme'), { focused: true, body: body.odeme(), style: 'grid-row: 1 / 3' })}
        ${F.chatPane(A('test'), { attn: true, body: body.test() })}
        ${tabGroup(['harita', 'erisim'], 'harita')}
        <div class="drop-hint" style="left:calc(53.5% + 8px);top:calc(50% + 4px);width:calc(23% - 8px);bottom:8px"><span>${t('Sağa böl', 'Split right')}</span></div>
      </div>
      <div class="layer card ${a.c}" style="left:900px;top:560px;width:220px;padding:8px 10px;box-shadow:var(--shadow-3);opacity:.95" aria-hidden="true"><div class="row">${av(a, 'sm')}<b>${a.name}</b></div></div>`
      + F.note(t('Her panel sürüklenip her yere bırakılır: bölmenin kenarı = böl, ortası = sekme grubuna ekle, pencere dışı = yeni pencere. Klavye: ⌃⌘ + ok taşır, ⌥⌘ ← / → bölmeler arasında odağı gezdirir.', 'Any panel can be dropped anywhere: pane edge = split, centre = add to tab group, outside the window = new window. Keyboard: ⌃⌘ + arrows move it, ⌥⌘ ← / → moves focus between panes.'), 'left:300px;top:812px;max-width:560px'),
    });
  }

  // MCP paneli Odak düzeninde: çipler (Bağlam, MCP, …) ve "+N" katlanması uygulamada yalnız tek sohbet ve odak başlığında
  // durur (v2 gibi; ızgara ve yığın bölmelerinin başlığında çip yok). Bir sohbet, tuvalin tamamında.
  // Odak başlığının eylemleri (odak.js gibi): çalışan sohbette "Durdur", odaktan çık, menü.
  const focusActs = `${btn(t('Durdur', 'Stop'), { sm: true, kind: 'ghost', icon: 'stop', kbd: '⌘.' })}${ib('collapse', t('Odaktan çık', 'Leave focus'), { sm: true, kbd: '⌘⇧↵' })}${ib('more', t('Sohbet menüsü', 'Chat menu'), { sm: true, popup: 'menu' })}`;
  const focusOf = (a, o) => F.win({
    rail: { active: 'ajanlar', current: a.id }, railSide: o.railSide, titlebar: { bell: 2 },
    bar: bar({ tpl: 'focus', meta: t('4 açık · odakta 1', '4 open · 1 in focus') }),
    body: `<div class="panes" style="grid-template-columns: ${o.cols || 'minmax(0, 1fr)'};${o.dar ? 'justify-content: start;' : ''}">
        ${F.chatPane(a, { focused: true, showModel: !o.dar, wt: !o.dar, body: o.body, chips: o.chips, actions: focusActs })}
      </div>`,
  });

  // Geniş: ajan çalışırken bir değişiklik tur bitince geçerli; çiplerin hepsi görünür.
  function mcp() {
    const a = A('odeme');
    // Panel, açtığı çipin altında (uygulamadaki gibi).
    return focusOf(a, { body: mcpBody(a) + mcpPanel(a, { pending: true, style: 'left: 582px; right: auto' }), chips: [whole(chips.ctx(41)), chips.mcp(4, { warn: true, open: true }), chips.talks(2)] });
  }

  // Dar: 640 px'lik pencerede çalışan sohbetin başlığı (uygulamada 528 px; Ayarlar'ın dar durumu gibi tuvalin kalanı boş).
  // "Durdur" da başlıkta; Bağlam ve MCP hiç kısalmaz, sığmayınca Konuşabilir ile birlikte "+N"e katlanır; panel o düğmeden
  // açılır ve bölmenin genişliğine iner.
  function mcpNarrow() {
    const a = A('odeme');
    return focusOf(a, { dar: true, cols: '528px', body: mcpBody(a) + mcpPanel(a, { pending: true }), chips: [whole(chips.ctx(41)), chips.mcp(4, { warn: true, open: true }), chips.talks(2)] });
  }

  // Oturumunu yeniden açamayan ajan (session/load yok): değişiklik reddedilir (mcp_no_reload); panel nedenini söyler.
  function mcpLocked() {
    const a = A('harita');
    return focusOf(a, { body: body.harita() + mcpPanel(a, { locked: true, short: true, style: 'left: 582px; right: auto' }), chips: [whole(chips.ctx(23)), chips.mcp(3, { warn: true, open: true })] });
  }

  F.screen({
    id: 'ajanlar', no: '04', title: ['Ajanlar · yan yana', 'Agents · side by side'],
    // Çekmecenin stili terminal.js'te; o dosya bundan sonra yüklenir, stil çizerken okunur.
    get css() { return css + F.termDrawer.CSS; },
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok', 'yigin', 'surukle', 'ipucu', 'ipucuYan', 'mcp', 'mcpDar', 'mcpRet'],
    extra: { yigin: ['Yığın şablonu', 'Stack template'], surukle: ['Sürükle bırak', 'Drag and drop'], ipucu: ['İpucu kipi', 'Hint mode'], ipucuYan: ['İpucu kipi · yan yana ve çekmece', 'Hint mode · side by side and drawer'],
      mcp: ['MCP paneli · odak', 'MCP panel · focus'], mcpDar: ['MCP paneli · dar odak başlığı', 'MCP panel · narrow focus head'], mcpRet: ['MCP paneli · oturumu yeniden açamayan ajan', 'MCP panel · an agent that cannot take its session up again'] },
    render: s => ({ normal, bos: empty, yukleniyor: loading, hata: error, cok: many, yigin: stack, surukle: drag, ipucu: hints, ipucuYan: hintsBeside, mcp, mcpDar: mcpNarrow, mcpRet: mcpLocked })[s](),
  });
})();
