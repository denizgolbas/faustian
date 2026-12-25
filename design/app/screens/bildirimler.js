/* 20 · Bildirimler: zilden açılan bildirim merkezi (plan 03 UI-1.13; gymy0f).
   Kaynaklar: eski taslağın 18. ekranı; plan/arastirma-ses/03 §1 (düzeyler: Hemen, Boşlukta, Özette, Asla;
   "bir öğe tek kanaldan gider"; dikkat durumu: serbest, kalabalık, steril, uzakta, sessiz); plan/16 (bekleyen alt
   sohbet gizlenmez, ana sohbette ve zilde işaret; alt işler bitmeden "bitti" bildirimi yok); plan/13 #21 (güncelleme
   yalnız rozet), #27 (başarılı yeniden deneme bildirim değil, başarısızlar tek toplu bildirim), kayıp telefon
   önlemleri (yeni cihaz eşlenince bildirim); c61vse (izin kartı sistem bildirimi olarak, ilk cevap kazanır).
   Panel tuvalin üstüne açılır: alttaki web adaları donuk görüntüye geçer (UI-1.20 dondurma hizmeti), pencere `inert`. */
(function () {
  const { t, ic, k, btn, ib, st, av, D, esc } = F;
  const A = id => D.chat(id);

  const css = `
  .nc { position: absolute; z-index: 21; top: calc(var(--h-titlebar) + 6px); right: 8px; bottom: 8px; width: 440px; background: var(--bg-2); border-radius: var(--r-lg); box-shadow: var(--shadow-3); display: flex; flex-direction: column; overflow: hidden; }
  .nc-head { display: flex; align-items: center; gap: 8px; padding: 12px 10px 8px 16px; flex: none; min-width: 0; }
  .nc-head h2 { margin: 0; }
  .nc-head .end { margin-left: auto; display: flex; align-items: center; gap: 4px; flex: none; }
  .nc-att { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 8px; padding: 0 14px 10px; flex: none; }
  .nc-att .ch { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .nc-att .ch .now { display: flex; flex-wrap: wrap; gap: 4px; align-items: center; min-height: 32px; }
  .nc-filt { padding: 0 14px 10px; flex: none; display: flex; align-items: center; gap: 8px; }
  .nc-filt .seg { flex: 1 1 auto; min-width: 0; }
  .nc-list { flex: 1; min-height: 0; overflow: hidden; padding: 0 8px 8px; display: flex; flex-direction: column; gap: 2px; }
  .nc-grp { display: flex; align-items: center; gap: 6px; padding: 10px 8px 4px; font-size: var(--t-meta); font-weight: var(--w-semi); color: var(--tx-2); margin: 0; }
  .nc-grp .end { margin-left: auto; font-weight: var(--w-regular); }
  .nc ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .nt { display: grid; grid-template-columns: 28px minmax(0, 1fr) auto; gap: 2px 10px; padding: 8px; border-radius: var(--r-md); position: relative; }
  .nt.sel { background: var(--bg-3); box-shadow: inset 2px 0 0 var(--focus); }
  .nt .gl { width: 28px; height: 28px; border-radius: 8px; display: grid; place-items: center; grid-row: 1 / 5; }
  .gl.wait { background: var(--ember-soft); color: var(--ember-ink); }
  .gl.done { background: var(--ok-soft); color: var(--ok); }
  .gl.err { background: var(--err-soft); color: var(--err); }
  .gl.info { background: var(--info-soft); color: var(--info); }
  .gl.dev { background: var(--bg-4); color: var(--tx-2); }
  .nt .tt { font-weight: var(--w-medium); line-height: 18px; min-width: 0; }
  .nt .tm { font-size: var(--t-meta); color: var(--tx-2); white-space: nowrap; display: inline-flex; align-items: center; gap: 6px; }
  .nt .un { width: 7px; height: 7px; border-radius: 50%; background: var(--focus); display: inline-block; }
  .nt .ds { grid-column: 2 / 4; font-size: var(--t-meta); line-height: 16px; color: var(--tx-2); min-width: 0; }
  .nt .ds .mono { font-size: 11px; color: var(--tx-1); }
  .nt .via { grid-column: 2 / 4; font-size: var(--t-meta); color: var(--tx-2); display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .nt .ac { grid-column: 2 / 4; display: flex; gap: 6px; margin-top: 6px; flex-wrap: wrap; }
  .nt .par { color: var(--tx-2); font-weight: var(--w-regular); }
  .nc-sum { display: flex; align-items: center; gap: 8px; padding: 8px; border-radius: var(--r-md); color: var(--tx-2); font-size: var(--t-meta); }
  .nc-sum .end { margin-left: auto; flex: none; }
  .nc-foot { border-top: 1px solid var(--line-1); padding: 8px 10px 8px 14px; display: flex; align-items: center; gap: 8px; flex: none; font-size: var(--t-meta); color: var(--tx-2); }
  .nc-foot .end { margin-left: auto; display: flex; gap: 4px; flex: none; }
  .nc .banner { border-radius: var(--r-md); margin: 0 8px 6px; border-bottom: 0; }
  .nc-skel { display: grid; grid-template-columns: 28px minmax(0, 1fr); gap: 6px 10px; padding: 8px; }
  .tb-notice { display: flex; align-items: center; gap: 8px; height: 30px; padding: 0 4px 0 8px; margin-right: 6px; border-radius: var(--r-sm); background: var(--ember-soft); color: var(--tx-1); font-size: var(--t-meta); white-space: nowrap; max-width: 300px; min-width: 0; box-shadow: inset 0 0 0 1px var(--line-2); }
  .tb-notice > .ic { color: var(--ember-ink); }
  .tb-notice .tx { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .tb-notice .btn { flex: none; }
  `;

  /** Bir bildirim. o: {gl, icon, title, par, time, unread, desc, via, acts, sel} */
  function item(o) {
    return `<li class="nt ${o.sel ? 'sel' : ''}">
      <span class="gl ${o.gl}" aria-hidden="true">${ic(o.icon, 'sm')}</span>
      <span class="tt">${o.title}${o.par ? ` <span class="par">· ${o.par}</span>` : ''}${o.unread ? `<span class="sr-only">, ${t('okunmadı', 'unread')}</span>` : ''}</span>
      <span class="tm">${o.time}${o.unread ? `<span class="un" aria-hidden="true"></span>` : ''}</span>
      ${o.desc ? `<span class="ds">${o.desc}</span>` : ''}
      ${o.via ? `<span class="via">${o.via}</span>` : ''}
      ${o.acts ? `<span class="ac">${o.acts}</span>` : ''}
    </li>`;
  }
  /** Teslim kaydı: öğe hangi kanaldan gitti (tek öğe tek kanal). */
  const via = (icon, text) => `${ic(icon, 'xs')}<span>${text}</span>`;
  const grp = (id, title, end, rows) => `<section aria-labelledby="ng-${id}"><h3 class="nc-grp" id="ng-${id}">${title}${end ? `<span class="end">${end}</span>` : ''}</h3><ul>${rows.join('')}</ul></section>`;

  function head(o = {}) {
    return `<div class="nc-head">${ic('bell', 'tx-2')}<h2 class="t-h3" id="nc-h">${t('Bildirimler', 'Notifications')}</h2>
      ${o.count ? `<span class="tag ember">${o.count}</span>` : ''}
      <span class="end">${o.count ? btn(t('Tümünü okundu say', 'Mark all read'), { kind: 'ghost', sm: true }) : ''}${ib('x', t('Kapat', 'Close'), { sm: true, kbd: 'Esc' })}</span></div>`;
  }
  /** Dikkat durumu (hub'da paylaşılır, bütün istemciler aynı) ve şu an kullanılan kanallar: kullanılan değer görünür. */
  function attention(o = {}) {
    const mode = o.mode || t('Serbest', 'Available');
    const chans = o.chans || [[t('Uygulama', 'App'), 'monitor', ''], [t('Telefon', 'Phone'), 'phone', ''], [t('Ses', 'Voice'), 'mic', '']];
    return `<div class="nc-att">
      ${F.select(t('Dikkat durumu', 'Attention'), mode, { icon: 'target', help: o.help || t('Bütün cihazlarda aynı', 'Same on every device') })}
      <div class="ch"><span class="label" id="nc-ch">${t('Şu an gidenler', 'Delivering to')}</span><div class="now" role="list" aria-labelledby="nc-ch">${chans.map(([n, i, kind]) => `<span role="listitem" class="tag ${kind}">${ic(i, 'xs')}${n}</span>`).join('')}</div></div>
    </div>`;
  }
  function filters(sel = 'all') {
    return `<div class="nc-filt">${F.seg(t('Süz', 'Filter'), [['all', t('Tümü', 'All')], ['wait', t('Seni bekleyen', 'Waiting on you')], ['done', t('Biten', 'Finished')], ['err', t('Sorunlar', 'Problems')]], sel)}</div>`;
  }
  function foot() {
    return `<div class="nc-foot"><span>${t('Bir öğe tek kanaldan gider; sesle duyulana telefon bildirimi gitmez.', 'One item, one channel: nothing heard by voice goes to the phone.')}</span>
      <span class="end">${btn(t('Bildirim ayarları', 'Notification settings'), { kind: 'ghost', sm: true, icon: 'gear' })}</span></div>`;
  }

  function panel(inner, o = {}) {
    return `<div class="nc" role="dialog" aria-modal="true" aria-labelledby="nc-h" ${o.busy ? 'aria-busy="true"' : ''}>${head(o)}${attention(o.att)}${o.filters === false ? '' : filters(o.filter)}
      ${o.banner || ''}<div class="nc-list" role="region" aria-label="${t('Bildirim listesi', 'Notification list')}">${inner}</div>${foot()}</div>`;
  }

  /** Alttaki pencere: Ajanlar ızgarası; panel açıkken etkileşimsiz ve adalar donuk. Zil açık görünür. */
  function base(inertWin = true) {
    F.bellOpen = inertWin;
    const html = F.screens.ajanlar.render('normal');
    F.bellOpen = false;
    return inertWin ? html.replace('<div class="win">', '<div class="win" inert>') : html;
  }
  const frozenNote = () => F.note(t('Panel açıkken altındaki sohbet adaları son karelerinin donuk görüntüsüne geçer (dondurma hizmeti): web görünümünün üstüne yerel öğe çizilmez. Esc ile kapanınca odak zile döner.', 'While the panel is open the chat islands under it become frozen snapshots (freeze service): nothing native is drawn over a live web view. Esc closes it and focus returns to the bell.'), 'left:300px;bottom:24px;max-width:520px');
  const withPanel = (p, note = frozenNote()) => base() + `<div class="scrim" aria-hidden="true"></div>${p}${note}`;

  // ——— öğeler ———
  const permItem = (sel = true) => item({
    sel, gl: 'wait', icon: 'shield', unread: true, time: t('2 dk', '2 min'),
    title: t(`${A('test').name} komut çalıştırmak istiyor`, `${A('test').name} wants to run a command`),
    desc: `<span class="mono">pnpm test --filter api -- odeme</span> · kumbara · ${t('düşük risk', 'low risk')}`,
    via: via('phone', t('Telefona da gitti · ilk cevap kazanır', 'Also sent to the phone · first answer wins')),
    acts: `${btn(t('Bir kez izin ver', 'Allow once'), { sm: true, kind: 'primary', kbd: 'Y' })}${btn(t('Reddet', 'Reject'), { sm: true, kbd: 'N' })}${btn(t('Sohbeti aç', 'Open chat'), { sm: true, kind: 'ghost' })}`,
  });
  const subItem = () => item({
    gl: 'wait', icon: 'layers', unread: true, time: t('4 dk', '4 min'),
    title: t('Örnek kodlar soru soruyor', 'Code samples is asking a question'), par: t(`${A('belge').name} altında`, `under ${A('belge').name}`),
    desc: t('“Eski API örneklerini silmeli miyim, yoksa arşive mi taşıyayım?” · 2 seçenek', '“Should I delete the old API samples or move them to the archive?” · 2 options'),
    via: via('monitor', t('Yalnız burada · sistem bildirimi gitti', 'Here only · system notice sent')),
    acts: btn(t('Cevapla', 'Answer'), { sm: true, kbd: 'R' }),
  });
  const qItem = () => item({
    gl: 'wait', icon: 'question', unread: true, time: t('3 dk', '3 min'),
    title: t(`${A('notlar').name} soru soruyor`, `${A('notlar').name} is asking a question`),
    desc: t('“Sürüm notlarında kırıcı değişiklikleri ayrı başlıkta mı toplayayım?” · 3 seçenek', '“Should breaking changes get their own heading in the release notes?” · 3 options'),
    via: via('mic', t('Sesle okundu, duyuldu · telefona gitmedi', 'Read out by voice and heard · not sent to the phone')),
    acts: btn(t('Cevapla', 'Answer'), { sm: true, kbd: 'R' }),
  });
  const doneItem = () => item({
    gl: 'done', icon: 'check', unread: true, time: t('6 dk', '6 min'),
    title: t(`${A('erisim').name} bitti`, `${A('erisim').name} finished`),
    desc: t('3 dosya · +64 −13 · testler geçti · alt işi yok', '3 files · +64 −13 · tests passed · no sub-tasks'),
    via: via('phone', t('Telefona gitti · 14:02', 'Sent to the phone · 14:02')),
    acts: btn(t('İncele', 'Review'), { sm: true, kbd: '⌃⌘4' }),
  });
  const jobItem = () => item({
    gl: 'err', icon: 'alert', unread: true, time: t('2 sa', '2 h'),
    title: t('Gece bağımlılık taraması düştü', 'Nightly dependency scan failed'),
    desc: t('İş · çıkış kodu 1 · <span class="mono">pnpm audit</span> 2 yüksek önem buldu', 'Job · exit code 1 · <span class="mono">pnpm audit</span> found 2 high-severity issues'),
    via: via('phone', t('Telefona gitti · 03:12', 'Sent to the phone · 03:12')),
    acts: `${btn(t('Kaydı aç', 'Open log'), { sm: true })}${btn(t('Ajana ver', 'Give to an agent'), { sm: true, kind: 'ghost', kbd: '⌘L' })}`,
  });
  const retryItem = () => item({
    gl: 'err', icon: 'repeat', time: t('38 dk', '38 min'),
    title: t('2 yeniden deneme başarısız', '2 retries failed'),
    desc: t(`Limit açılınca kendiliğinden denendi: ${A('bagimlilik').name}, ${A('onbellek').name}. Başarılı 3 deneme bildirim olmadı, listede işaretli.`, `Retried on their own when the limit reset: ${A('bagimlilik').name}, ${A('onbellek').name}. The 3 that succeeded sent no notice; they are marked in the list.`),
    via: via('monitor', t('Tek toplu bildirim · yalnız burada', 'One combined notice · here only')),
    acts: btn(t('Başka hesapla devam et', 'Continue with another account'), { sm: true }),
  });
  const devItem = () => item({
    gl: 'info', icon: 'lock', time: t('1 sa', '1 h'),
    title: t('Yeni cihaz eşlendi: tablet-2', 'New device paired: tablet-2'),
    desc: t('Eşleştirme kodu ile · iroh doğrudan · izinler: yalnız okuma', 'With a pairing code · iroh direct · permissions: read only'),
    via: via('phone', t('Bütün eşli cihazlara gitti (güvenlik)', 'Sent to every paired device (security)')),
    acts: `${btn(t('Cihazları göster', 'Show devices'), { sm: true })}${btn(t('Bu ben değilim', 'This was not me'), { sm: true, kind: 'ghost' })}`,
  });
  const remoteItem = () => item({
    gl: 'dev', icon: 'phone', time: t('1 sa', '1 h'),
    title: t('Telefondan izin verildi', 'Allowed from the phone'), par: A('belge').name,
    desc: `<span class="mono">git push origin docs/api</span>`,
    via: via('check', t('Pano › son 24 saatte uzaktan yapılanlar', 'Home › done remotely in the last 24 hours')),
  });
  const summaryRow = (n) => `<div class="nc-sum">${ic('list', 'sm')}<span>${t(`Yalnız özette: ${n} öğe (ilerleme, başarılı yeniden denemeler, güncelleme). Bildirim gitmedi.`, `Summary only: ${n} items (progress, successful retries, update). No notice was sent.`)}</span><span class="end">${btn(t('Özeti aç', 'Open summary'), { sm: true, kind: 'ghost' })}</span></div>`;

  // ——— durumlar ———
  function normal() {
    const list = grp('w', t('Seni bekleyen', 'Waiting on you'), '3', [permItem(true), qItem(), subItem()])
      + grp('t', t('Bugün', 'Today'), '4', [doneItem(), retryItem(), devItem(), jobItem()])
      + grp('r', t('Uzaktan', 'Remote'), '1', [remoteItem()])
      + summaryRow(12);
    return withPanel(panel(list, { count: t('5 yeni', '5 new') }));
  }

  function empty() {
    const inner = F.empty({ icon: 'bell', title: t('Yeni bildirim yok', 'No new notifications'), text: t('Bir ajan izin isteyince, soru sorunca ya da bir iş düşünce burada ve şu an seçili kanallarda görünür. Bitenlerin özeti Pano\'da.', 'When an agent asks for permission, asks a question or a job fails, it shows here and on the channels in use. Finished work is summed up on Home.'), acts: `${btn(t('Son 7 günü göster', 'Show the last 7 days'), { sm: true })}${btn(t('Pano', 'Home'), { sm: true, kind: 'ghost', kbd: '⌃⌘1' })}` });
    return withPanel(panel(inner, { filters: false }));
  }

  function loading() {
    const sk = [72, 58, 80, 64].map(w => `<div class="nc-skel" aria-hidden="true"><div class="skel" style="width:28px;height:28px;border-radius:8px"></div><div class="col gap-1">${F.skel(w + '%')}${F.skel(w - 18 + '%')}</div></div>`).join('');
    const inner = `<div role="status" aria-live="polite"><span class="sr-only">${t('Bildirimler alınıyor', 'Loading notifications')}</span>
      <p class="t-meta tx-2" style="padding:8px">${t('Hub\'dan ve ofis-linux\'tan alınıyor…', 'Fetching from the hub and ofis-linux…')}</p>${sk}</div>`;
    return withPanel(panel(inner, { busy: true, filters: false }));
  }

  function error() {
    const banner = `<div class="banner err" role="alert">${ic('alert', 'sm')}<span>${t('Hub\'a ulaşılamadı. Bu bilgisayardaki 2 bildirim gösteriliyor; ofis-linux\'takiler gelmedi.', 'Cannot reach the hub. Showing the 2 notices on this computer; the ones on ofis-linux did not arrive.')}</span><span class="end">${btn(t('Yeniden dene', 'Try again'), { sm: true, kbd: '⌘R' })}</span></div>`;
    const failed = item({
      sel: true, gl: 'err', icon: 'route', unread: true, time: t('5 dk', '5 min'),
      title: t('Telefona gönderilemedi', 'Could not reach the phone'), par: A('test').name,
      desc: t('İzin kartı · yol: iroh röle (seçili) yanıt vermedi. Başka yola kendiliğinden geçilmedi.', 'Permission card · route: iroh relay (chosen) did not answer. No other route was tried on its own.'),
      via: via('monitor', t('Yalnız burada', 'Here only')),
      acts: `${btn(t('Yeniden gönder', 'Send again'), { sm: true })}${btn(t('Cloudflare ile gönder', 'Send via Cloudflare'), { sm: true, kind: 'ghost' })}${btn(t('Otomatik\'e dön', 'Back to Automatic'), { sm: true, kind: 'ghost' })}`,
    });
    const list = grp('w', t('Seni bekleyen', 'Waiting on you'), '2', [failed, permItem(false)]);
    return withPanel(panel(list, { count: t('2 yeni', '2 new'), banner, att: { chans: [[t('Uygulama', 'App'), 'monitor', ''], [t('Telefon: ulaşılamıyor', 'Phone: unreachable'), 'phone', 'err'], [t('Ses', 'Voice'), 'mic', '']] } }));
  }

  function many() {
    const chatGrp = (c, n, last) => `<li class="nt">
      <span class="gl dev" aria-hidden="true">${av(c, 'xs')}</span><span class="tt">${c.name} <span class="par">· ${n} ${t('bildirim', 'notifications')}</span></span><span class="tm">${last}</span>
      <span class="ac">${btn(t('Grubu aç', 'Expand group'), { sm: true, kind: 'ghost', icon: 'chev-r', expanded: 'false' })}${btn(t('Okundu say', 'Mark read'), { sm: true, kind: 'ghost' })}</span></li>`;
    const list = grp('w', t('Seni bekleyen', 'Waiting on you'), '9', [permItem(true), qItem(), subItem(),
        `<li class="nc-sum">${ic('chev-d', 'xs')}<span>${t('+ 6 daha · hepsi Bekleyenler\'de', '+ 6 more · all in Waiting on you')}</span><span class="end">${btn(t('Bekleyenler', 'Waiting on you'), { sm: true, kind: 'ghost', kbd: '⌘I' })}</span></li>`])
      + grp('t', t('Bugün · sohbete göre', 'Today · by chat'), '39', [chatGrp(A('odeme'), 14, t('8 dk', '8 min')), chatGrp(A('harita'), 9, t('20 dk', '20 min')), chatGrp(A('onbellek'), 7, t('1 sa', '1 h')), chatGrp(D.MANY[3], 5, t('2 sa', '2 h')), chatGrp(D.MANY[7], 4, t('3 sa', '3 h'))])
      + grp('d', t('Dün ve önce', 'Yesterday and earlier'), '72', [retryItem()])
      + summaryRow(214);
    return withPanel(panel(list, { count: t('48 yeni', '48 new'), filter: 'all' }));
  }

  /** Panel kapalıyken gelen bildirim: üst çubukta kısa şerit (yerel, adanın üstünde değil). 8 sn sonra zile çekilir. */
  function notice() {
    const strip = `<div class="tb-notice" role="status" aria-live="polite">${ic('shield', 'sm')}<span class="tx">${t(`${A('test').name} izin istiyor`, `${A('test').name} needs permission`)}</span>${btn(t('Göster', 'Show'), { sm: true, kind: 'ghost', kbd: '⌥⌘U' })}</div>`;
    const html = base(false).replace('<div class="tb-right">', `<div class="tb-right">${strip}`);
    return html + F.note(t('Uygulama öndeyken bildirim üst çubukta kısa bir şerit olur; tuvalin ve adaların üstüne bir şey çizilmez. 8 sn sonra zil rozetine çekilir. Uygulama arkadayken sistem bildirimi gider (izin kartında İzin ver / Reddet düğmeleriyle; ilk cevap kazanır).', 'With the app in front a notice is a short strip in the title bar; nothing is drawn over the canvas or the islands. After 8 s it folds into the bell badge. With the app in the background a system notice is sent (a permission card has Allow / Reject buttons; the first answer wins).'), 'left:290px;top:140px;max-width:540px');
  }

  /** Dikkat durumu: Sessiz. Ses ve telefon susar; seni bekleyenler burada birikir (ftzhrg dikkat durumu önerisi). */
  function quiet() {
    const banner = `<div class="banner halt" role="status">${ic('pause', 'sm')}<span>${t('Sessiz · 22:10\'a kadar. Ses ve telefon susuyor; seni bekleyenler burada birikiyor. Bitince tek özet gelir.', 'Quiet · until 22:10. Voice and phone are silent; items waiting on you pile up here. One summary arrives when it ends.')}</span><span class="end">${btn(t('Sessizi bitir', 'End quiet'), { sm: true })}</span></div>`;
    const list = grp('w', t('Seni bekleyen · birikti', 'Waiting on you · held'), '3', [permItem(true), qItem().replace(/Sesle okundu, duyuldu · telefona gitmedi|Read out by voice and heard · not sent to the phone/, t('Bekletildi · sessiz bitince özette', 'Held · in the summary when quiet ends')), subItem()]) + summaryRow(12);
    return withPanel(panel(list, { count: t('3 yeni', '3 new'), banner, att: { mode: t('Sessiz · 22:10\'a kadar', 'Quiet · until 22:10'), help: t('Elle seçildi · Serbest\'e dön', 'Chosen by hand · back to Available'), chans: [[t('Uygulama', 'App'), 'monitor', ''], [t('Telefon susuyor', 'Phone silent'), 'phone', 'halt'], [t('Ses susuyor', 'Voice silent'), 'mic', 'halt']] } }));
  }

  F.screen({
    id: 'bildirimler', no: '20', title: ['Bildirimler', 'Notifications'], css,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok', 'duyuru', 'sessiz'],
    extra: { duyuru: ['Panel kapalıyken gelen', 'Arriving while closed'], sessiz: ['Dikkat: Sessiz', 'Attention: Quiet'] },
    render: s => ({ normal, bos: empty, yukleniyor: loading, hata: error, cok: many, duyuru: notice, sessiz: quiet })[s](),
  });
})();
