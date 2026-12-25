/* 05 · Odak: tek ajan. Okuma genişliği ≤ 760 px; sağda bağlam rafı (Plan · Dosyalar · Önizleme · Terminal).
   Durum dili plan/16: Alt işler yürütülüyor · Yarım kaldı · Limit doldu · Bitti (yalnız gerçekten bitince). */
(function () {
  const { t, ic, k, btn, ib, st, av, D, pct } = F;
  const A = D.chat('odeme');

  const css = `
  .fx { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 320px; }
  .fx-main { display: flex; flex-direction: column; min-width: 0; min-height: 0; background: var(--bg-2); border-right: 1px solid var(--line-1); }
  .fx-head { height: 48px; flex: none; display: flex; align-items: center; gap: var(--s2); padding: 0 var(--s3) 0 var(--s4); border-bottom: 1px solid var(--line-1); white-space: nowrap; min-width: 0; }
  .fx-head h2 { font-size: var(--t-h3); line-height: var(--lh-h3); }
  .fx-head .meta { color: var(--tx-2); font-size: var(--t-meta); display: inline-flex; gap: 6px; align-items: center; min-width: 0; overflow: hidden; }
  .fx-head .acts { margin-left: auto; display: flex; gap: 2px; align-items: center; flex: none; }
  .fx-col { max-width: 760px; width: 100%; margin: 0 auto; display: flex; flex-direction: column; min-height: 0; flex: 1; }
  .fx-col .chat { padding: var(--s5) var(--s6) var(--s2); }
  .fx-col .composer { margin: var(--s2) var(--s6) var(--s4); }
  .shelf { background: var(--bg-1); display: flex; flex-direction: column; min-height: 0; min-width: 0; }
  .shelf .htabs { padding: 0 var(--s2); gap: 0; }
  .shelf .htab { padding: 0 9px; }
  .shelf-b { padding: var(--s3) var(--s4); display: flex; flex-direction: column; gap: var(--s3); min-height: 0; overflow: hidden; flex: 1; }
  .plan-step { display: grid; grid-template-columns: 18px minmax(0, 1fr); gap: 2px 8px; align-items: start; font-size: var(--t-ui); }
  .plan-step .ic { margin-top: 1px; }
  .plan-step .d { grid-column: 2; font-size: var(--t-meta); color: var(--tx-2); }
  .plan-step.now > span:nth-child(2) { font-weight: var(--w-semi); }
  .subrow { display: grid; grid-template-columns: 16px minmax(0, 1fr) auto; gap: 2px 8px; align-items: center; padding: 6px 8px; border-radius: var(--r-sm); background: var(--bg-2); border: 1px solid var(--line-1); width: 100%; text-align: left; }
  .subrow .ln { grid-column: 2 / 4; font-size: var(--t-meta); color: var(--tx-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .filerow { display: flex; align-items: center; gap: 8px; font: var(--t-meta) var(--font-mono); color: var(--tx-1); min-height: 24px; width: 100%; }
  .filerow .p { color: var(--tx-2); }
  .earlier { align-self: center; }
  .daysep { display: flex; align-items: center; gap: 10px; color: var(--tx-2); font-size: var(--t-meta); }
  .daysep::before, .daysep::after { content: ""; flex: 1; height: 1px; background: var(--line-1); }
  .endcard { border: 1px solid var(--line-2); border-radius: var(--r-md); padding: 12px; display: flex; flex-direction: column; gap: 8px; background: var(--bg-1); flex: none; }
  .endcard.halt { border-color: color-mix(in srgb, var(--halt) 45%, transparent); background: var(--halt-soft); }
  .endcard.limit { border-color: color-mix(in srgb, var(--info) 45%, transparent); background: var(--info-soft); }
  .endcard .hd { display: flex; align-items: center; gap: 8px; font-weight: var(--w-semi); }
  .endcard.halt .hd .ic { color: var(--halt); } .endcard.limit .hd .ic { color: var(--info); }
  .sel-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; }
  `;

  /* ---- bağlam rafı ---- */
  function shelf(o = {}) {
    const tab = o.tab || 'plan';
    const tabs = [['plan', t('Plan', 'Plan'), 'checks'], ['dosya', t('Dosyalar', 'Files'), 'file'], ['onizleme', t('Önizleme', 'Preview'), 'globe'], ['terminal', t('Terminal', 'Terminal'), 'terminal']];
    return `<aside class="shelf" aria-label="${t('Bağlam rafı', 'Context shelf')}" data-region="4">
      <div class="htabs" role="tablist" aria-label="${t('Bağlam', 'Context')}">${tabs.map(([v, txt]) => `<button type="button" role="tab" class="htab" aria-selected="${v === tab}">${txt}</button>`).join('')}</div>
      <div class="shelf-b" role="tabpanel">${o.body || planBody(o)}</div>
    </aside>`;
  }

  function planBody(o = {}) {
    const steps = o.steps || [
      ['done', t('Yuvarlamayı tek fonksiyona topla', 'Move rounding into one function'), 'para/yuvarla.ts'],
      ['now', t('Sepeti ve faturayı ona bağla', 'Wire cart and invoice to it'), t('sepet.ts düzenleniyor', 'editing sepet.ts')],
      ['todo', t('1 kuruşluk sapma için test yaz', 'Add a test for the one-cent drift'), null],
      ['todo', t('Testleri çalıştır, farkı özetle', 'Run tests, summarise the diff'), null],
    ];
    const icn = s => (s === 'done' ? ic('check', 'sm ink-ok') : s === 'now' ? `<span class="dot run ${A.c}" aria-hidden="true" style="margin:4px"></span>` : s === 'halt' ? ic('pause', 'sm ink-halt') : `<span class="dot" aria-hidden="true" style="margin:4px"></span>`);
    const srs = { done: t('bitti', 'done'), now: t('sürüyor', 'in progress'), todo: t('sırada', 'to do'), halt: t('yarım kaldı', 'interrupted') };
    return `<div class="row"><h3 class="t-h3">${t('Plan', 'Plan')}</h3><span class="tx-2 t-meta">· ${o.planMeta || t('1/4 bitti', '1/4 done')}</span></div>
      <ol class="col gap-3">${steps.map(([s, x, d]) => `<li class="plan-step ${s}">${icn(s)}<span>${x}<span class="sr-only">, ${srs[s]}</span></span>${d ? `<span class="d">${d}</span>` : ''}</li>`).join('')}</ol>
      <div class="hr"></div>
      ${o.subs !== false ? subsBlock(o.subsList) : ''}
      <div class="row"><h3 class="t-h3">${t('Değişen dosyalar', 'Changed files')}</h3><span class="tx-2 t-meta">· 2</span></div>
      <ul class="col gap-1">
        <li><button type="button" class="filerow">${ic('file', 'xs tx-3')}<span class="grow ell">para/yuvarla.ts</span><span class="ink-ok">+18</span><span class="ink-err">−2</span></button></li>
        <li><button type="button" class="filerow">${ic('file', 'xs tx-3')}<span class="grow ell">sepet/sepet.ts</span><span class="ink-ok">+6</span><span class="ink-err">−9</span></button></li>
      </ul>
      <div class="row wrap">${btn(t('İncele', 'Review'), { sm: true, icon: 'diff', kbd: '⌃⌘4' })}${btn(t('Kodda aç', 'Open in Code'), { sm: true, kind: 'ghost' })}</div>`;
  }

  function subsBlock(list) {
    const subs = list || [];
    if (!subs.length) return '';
    return `<div class="row"><h3 class="t-h3">${t('Alt ajanlar', 'Sub-agents')}</h3><span class="tx-2 t-meta">· ${subs.length}</span></div>
      <ul class="col gap-1">${subs.map(s => `<li><button type="button" class="subrow ${s.c}"><span class="av xs ${s.c}" aria-hidden="true">${s.ini}</span><b class="ell">${s.name}</b>${st(s.state, s.stText || D.STATE_TEXT[s.state]())}<span class="ln">${s.line}</span></button></li>`).join('')}</ul>
      <div class="hr"></div>`;
  }

  /* ---- başlık ---- */
  function head(o = {}) {
    const a = o.agent || A;
    return `<div class="fx-head">${av(a, 'lg')}<div class="col" style="min-width:0">
        <h2>${a.name}</h2>
        <span class="meta"><span class="ell">${a.toolName} · ${a.accName}</span><span class="wt">${ic('branch', 'xs')}<span class="ell">${o.wt || A.wt}</span></span></span></div>
      <span class="grow"></span>
      ${st(o.state || A.state, o.stText || D.STATE_TEXT[o.state || A.state]())}
      <span class="acts">${o.acts || ''}${o.stop !== false ? btn(t('Durdur', 'Stop'), { sm: true, kind: 'ghost', icon: 'stop', kbd: '⌘.' }) : ''}${ib('collapse', t('Odaktan çık', 'Leave focus'), { sm: true, kbd: '⌘⇧↵' })}${ib('more', t('Sohbet menüsü', 'Chat menu'), { sm: true, popup: 'menu' })}</span></div>`;
  }

  function layout(o) {
    return F.win({
      rail: Object.assign({ active: 'ajanlar', current: 'odeme' }, o.rail || {}),
      titlebar: Object.assign({ bell: 2, crumb: t('odak', 'focus') }, o.titlebar || {}),
      body: `${o.banner || ''}<div class="fx"><section class="fx-main ${A.c}" aria-label="${t('Sohbet', 'Chat')}: ${F.esc(F.stripTags(A.name))}">${head(o.head)}
        <div class="fx-col">${o.chat}${o.composer !== undefined ? o.composer : F.composer(A, { focus: true })}</div></section>${o.shelf !== undefined ? o.shelf : shelf(o.shelfOpts)}</div>`,
    });
  }

  const userAsk = () => `<div class="m-user">${t('Kumbara uygulamasında sepet toplamı bazen 1 kuruş sapıyor. Önce nedenini bul, sonra planı göster.', 'In the kumbara app the cart total is sometimes off by one cent. Find out why, then show me the plan.')}</div>`;
  const agentFound = () => `<div class="m-agent"><p>${t('Nedeni buldum: indirim önce yuvarlanıyor, KDV sonra ekleniyor ve bu sıra üç yerde farklı. Plan sağdaki rafta; onaylarsan başlıyorum.', 'Found it: the discount is rounded first and VAT is added afterwards, in a different order in three places. The plan is in the shelf on the right; I start once you approve.')}</p></div>`;

  function question() {
    return `<div class="perm" role="group" aria-label="${t('Soru', 'Question')}">
      <div class="hd">${ic('question', 'sm')}<span>${t('Yuvarlama kuralı hangisi olsun?', 'Which rounding rule should I use?')}</span><span class="tx-2 t-meta w-med ml-auto">${t('cevap bekleniyor', 'waiting for you')}</span></div>
      <div class="col gap-1" role="radiogroup" aria-label="${t('Seçenekler', 'Options')}">
        <button type="button" class="opt" role="radio" aria-checked="true" aria-keyshortcuts="1"><span>${t('Yarıyı yukarı (0,005 → 0,01) · bugünkü faturalarla aynı', 'Half up (0.005 → 0.01) · same as current invoices')}</span>${k('1')}</button>
        <button type="button" class="opt" role="radio" aria-checked="false" aria-keyshortcuts="2"><span>${t('Bankacı yuvarlaması (yarıyı çifte)', 'Banker\'s rounding (half to even)')}</span>${k('2')}</button>
      </div>
      <div class="acts">${btn(t('Seçimi gönder', 'Send choice'), { kind: 'primary', sm: true, kbd: '↵' })}${btn(t('Kendi cevabımı yazacağım', 'I will type my own answer'), { sm: true, kind: 'ghost', kbd: 'R' })}</div>
    </div>`;
  }

  /* ---- durumlar ---- */
  function normal() {
    const chat = `<div class="chat to-bottom fade-top" aria-live="polite">
      <button type="button" class="btn sm ghost earlier">${ic('chev-u', 'xs')}${t('Önceki 12 mesaj', 'Earlier 12 messages')}</button>
      <div class="m-agent tx-2">${t('Dünkü oturumdan: ödeme formunun alan sırası düzeltildi, testler geçti.', 'From yesterday\'s session: the payment form field order was fixed, tests passed.')}</div>
      <div class="daysep">${t('Bugün', 'Today')}</div>
      ${userAsk()}
      <div class="steps">
        <div class="step">${ic('search', 'xs')}<span class="v">${t('Aradı', 'Searched')}</span><span class="f">"Math.round"</span><span>· ${t('3 sonuç', '3 hits')}</span><span class="t">3 ${t('sn', 's')}</span></div>
        <div class="step">${ic('eye', 'xs')}<span class="v">${t('Okudu', 'Read')}</span><span>${t('4 dosya', '4 files')}</span><span class="t">12 ${t('sn', 's')}</span></div>
      </div>
      ${agentFound()}
      <div class="m-user">${t('Plan iyi. Başla.', 'Plan looks good. Go ahead.')}</div>
      <div class="steps">
        <div class="step">${ic('pencil', 'xs')}<span class="v">${t('Düzenledi', 'Edited')}</span><span class="f">para/yuvarla.ts</span><span class="plus">+18</span><span class="minus">−2</span><span class="t">4 ${t('sn', 's')}</span></div>
        <div class="step live">${ic('pencil', 'xs')}<span class="v">${t('Düzenliyor', 'Editing')}</span><span class="f">sepet/sepet.ts</span><span class="plus">+6</span><span class="minus">−9</span></div>
      </div>
      ${question()}
    </div>`;
    return layout({ chat, head: { state: 'q', stText: t('Soru soruyor', 'Asking') }, shelfOpts: { subsList: [] } });
  }

  function empty() {
    const chat = `<div class="chat" style="justify-content:center">
      ${F.empty({ icon: 'spark', title: t('Bu sohbet yeni', 'This chat is new'), text: t('İlk mesajın ajanı başlatır. Seçilenler aşağıda; hepsini şimdi ya da sonra değiştirebilirsin.', 'Your first message starts the agent. The picks are below; change any of them now or later.'), extra: `
        <div class="sel-grid" style="width:540px;margin-top:14px;text-align:left;grid-template-columns:repeat(2,minmax(0,1fr))">
          ${F.select(t('Hesap', 'Account'), A.accName, { icon: 'user' })}
          ${F.select(t('Model', 'Model'), A.model, { icon: 'brain' })}
          ${F.select(t('Efor', 'Effort'), A.effort)}
          ${F.select(t('Kip', 'Mode'), t('Düzenlemeleri onayla', 'Ask before edits'), { icon: 'shield' })}
          ${F.select(t('Çalışma yeri', 'Workspace'), t('Otomatik · yeni worktree', 'Automatic · new worktree'), { icon: 'branch', help: t('Bu klasörde başka ajan var, ayrı dal açılacak', 'Another agent uses this folder; a new branch will be opened') })}
          ${F.select(t('Nerede', 'Where'), t('Bu bilgisayarda', 'On this computer'), { icon: 'laptop' })}
        </div>` })}
    </div>`;
    return layout({
      chat, head: { agent: Object.assign({}, A, { name: t('Yeni sohbet', 'New chat'), ini: 'YS', state: 'idle' }), state: 'idle', stText: t('Başlamadı', 'Not started'), stop: false, wt: t('henüz yok', 'not yet') },
      rail: { current: null },
      composer: F.composer(A, { focus: true, ph: t('Ne yapılsın? İlk mesaj ajanı başlatır…', 'What should be done? Your first message starts the agent…') }),
      shelf: shelf({ body: `<div class="empty" style="padding:24px 8px">${'<div class="glyph">' + ic('checks', 'lg') + '</div>'}<h3>${t('Plan yok', 'No plan yet')}</h3><p>${t('Ajan bir plan yazınca burada adım adım görünür.', 'When the agent writes a plan it shows up here step by step.')}</p></div>` }),
    });
  }

  function loading() {
    const chat = `<div class="chat" aria-busy="true">
      <div class="earlier row t-meta tx-2" role="status"><span class="spin" aria-hidden="true"></span>${t('Eski mesajlar getiriliyor · 200 / 1.240', 'Fetching earlier messages · 200 / 1,240')}</div>
      <div class="col gap-3" aria-hidden="true">${F.skel('58%', 'lg')}${F.skel('92%')}${F.skel('80%')}${F.skel('66%')}</div>
      <div class="daysep">${t('Dün', 'Yesterday')}</div>
      ${userAsk()}
      <div class="steps">
        <div class="step">${ic('search', 'xs')}<span class="v">${t('Aradı', 'Searched')}</span><span class="f">"Math.round"</span><span>· ${t('3 sonuç', '3 hits')}</span></div>
      </div>
      ${agentFound()}
    </div>`;
    return layout({ chat, head: { state: 'run' }, shelfOpts: { subsList: [] } });
  }

  function halted() {
    const chat = `<div class="chat to-bottom fade-top">
      ${userAsk()}${agentFound()}
      <div class="steps">
        <div class="step">${ic('pencil', 'xs')}<span class="v">${t('Düzenledi', 'Edited')}</span><span class="f">para/yuvarla.ts</span><span class="plus">+18</span><span class="minus">−2</span></div>
        <div class="step">${ic('pencil', 'xs')}<span class="v">${t('Düzenliyordu', 'Was editing')}</span><span class="f">sepet/sepet.ts</span><span class="ink-halt">· ${t('yarıda kesildi', 'cut off')}</span></div>
      </div>
      <div class="endcard halt" role="status">
        <div class="hd">${ic('pause', 'sm')}<span>${t('Yarım kaldı', 'Interrupted')}</span><span class="tx-2 t-meta w-med ml-auto">14:21</span></div>
        <span class="tx-1">${t('Uygulama kapandığında ajan çalışıyordu. sepet.ts yarım düzenlenmiş olabilir; değişiklikler İnceleme\'de bekliyor.', 'The agent was working when the app closed. sepet.ts may be half edited; the changes are waiting in Review.')}</span>
        <div class="row wrap">${btn(t('Devam et', 'Resume'), { kind: 'primary', sm: true, icon: 'resume', kbd: '⌘↵' })}${btn(t('Yarım değişiklikleri incele', 'Review partial changes'), { sm: true })}${btn(t('Baştan başlat', 'Start over'), { sm: true, kind: 'ghost' })}</div>
      </div>
    </div>`;
    return layout({ chat, head: { state: 'halt', stop: false }, shelfOpts: { planMeta: t('1/4 bitti · yarım kaldı', '1/4 done · interrupted'), steps: [['done', t('Yuvarlamayı tek fonksiyona topla', 'Move rounding into one function'), 'para/yuvarla.ts'], ['halt', t('Sepeti ve faturayı ona bağla', 'Wire cart and invoice to it'), t('yarıda kesildi', 'cut off')], ['todo', t('1 kuruşluk sapma için test yaz', 'Add a test for the one-cent drift'), null], ['todo', t('Testleri çalıştır, farkı özetle', 'Run tests, summarise the diff'), null]] } });
  }

  function limit() {
    const chat = `<div class="chat to-bottom fade-top">
      ${userAsk()}${agentFound()}
      <div class="steps"><div class="step">${ic('pencil', 'xs')}<span class="v">${t('Düzenledi', 'Edited')}</span><span class="f">para/yuvarla.ts</span><span class="plus">+18</span><span class="minus">−2</span></div></div>
      <div class="endcard limit" role="status">
        <div class="hd">${ic('clock', 'sm')}<span>${t('Limit doldu · 07:00\'de açılır', 'Limit reached · resets at 07:00')}</span></div>
        <span class="tx-1">${t(`${A.accName} hesabının 5 saatlik kullanımı ${pct(100)}. Açılınca kaldığı yerden kendisi devam eder.`, `${A.accName} has used ${pct(100)} of its 5-hour limit. It resumes on its own when the limit resets.`)}</span>
        <div class="row wrap">${btn(t('Başka hesapla devam et', 'Continue with another account'), { kind: 'primary', sm: true, icon: 'swap', popup: 'listbox' })}${btn(t('07:00\'de devam et', 'Resume at 07:00'), { sm: true, pressed: 'true' })}</div>
        <span class="help">${t('Devirde sohbet kaydı yeni hesaba geçer; bu sohbet "devralındı" bağlantısıyla kapanır.', 'On handover the chat history moves to the new account; this chat closes with a "handed over" link.')}</span>
      </div>
    </div>`;
    return layout({ chat, head: { state: 'limit', stText: t('Limit doldu · 07:00', 'Limit reached · 07:00'), stop: false }, composer: F.composer(A, { ph: t('Yazdığın, limit açılınca ya da devirden sonra gider…', 'What you type is sent when the limit resets or after handover…') }), shelfOpts: { subsList: [] } });
  }

  const SUBS = () => [
    { c: 'c5', ini: 'y1', name: t('Fatura testleri', 'Invoice tests'), state: 'run', line: t('Çalıştırıyor pnpm test fatura', 'Running pnpm test fatura') },
    { c: 'c7', ini: 'y2', name: t('Eski çağrıları bul', 'Find old call sites'), state: 'wait', line: t('İzin istiyor: dosya yazmak', 'Needs permission: write a file') },
  ];

  function subtasks() {
    const chat = `<div class="chat to-bottom fade-top">
      ${userAsk()}${agentFound()}
      <div class="m-agent">${t('İşi ikiye böldüm. Fatura testlerini ve eski çağrıların taranmasını iki alt ajana verdim; ikisi bitince sonucu birleştirip sana özetleyeceğim.', 'I split the work in two: invoice tests and a scan for old call sites went to two sub-agents. When both finish I will merge the results and summarise.')}</div>
      <div class="endcard" role="status">
        <div class="hd">${ic('layers', 'sm ink-info')}<span>${t('Alt işler yürütülüyor · 2', 'Sub-tasks running · 2')}</span></div>
        <span class="tx-2 t-meta">${t('Bu sohbetin kendi turu bitti ama "bitti" bildirimi, alt işler bitmeden gelmez.', 'This chat\'s own turn is over, but no "done" notification is sent until the sub-tasks finish.')}</span>
        <div class="row wrap">${btn(t('Bekleyen alt ajana git', 'Go to the waiting sub-agent'), { sm: true, kind: 'primary', icon: 'arrow-r' })}${btn(t('Alt ajanları göster', 'Show sub-agents'), { sm: true })}</div>
      </div>
    </div>`;
    return layout({ chat, head: { state: 'sub', stText: t('Alt işler yürütülüyor · 2', 'Sub-tasks running · 2') }, shelfOpts: { subsList: SUBS(), planMeta: t('2/4 bitti', '2/4 done') } });
  }

  function errorStates() {
    // Normal hata = Yarım kaldı; burada ayrıca ajan hatası (API) da gösterilir.
    return halted();
  }

  function many() {
    const base = ['sepet.ts', 'fatura.ts', 'kdv.ts', 'yuvarla.ts', 'indirim.ts', 'odeme.ts', 'para.test.ts', 'sepet.test.ts', 'fatura.test.ts', 'tutar.ts', 'kur.ts', 'rapor.ts'];
    const files = base.concat(base.slice(0, 10).map(f => f.replace('.ts', '.d.ts')));
    const steps = files.map((f, i) => `<div class="step ${i === files.length - 1 ? 'live' : ''}">${ic(i % 3 === 0 ? 'eye' : 'pencil', 'xs')}<span class="v">${i % 3 === 0 ? t('Okudu', 'Read') : i === files.length - 1 ? t('Düzenliyor', 'Editing') : t('Düzenledi', 'Edited')}</span><span class="f">para/${f}</span>${i % 3 ? `<span class="plus">+${(i * 7) % 31 + 2}</span><span class="minus">−${(i * 5) % 13 + 1}</span>` : ''}<span class="t">${i + 2} ${t('sn', 's')}</span></div>`).join('');
    const chat = `<div class="chat to-bottom fade-top">
      <button type="button" class="btn sm ghost earlier">${ic('chev-u', 'xs')}${t('Önceki 1.180 mesaj', 'Earlier 1,180 messages')}</button>
      ${agentFound()}
      <div class="row t-meta tx-2">${ic('layers', 'xs')}${t('47 araç adımı · 3 dakikada', '47 tool steps · in 3 minutes')}<button type="button" class="btn sm ghost">${t('Hepsini aç', 'Expand all')}</button></div>
      <div class="steps">${steps}</div>
    </div>`;
    const subs = SUBS().concat([
      { c: 'c3', ini: 'y3', name: t('KDV tablosu', 'VAT table'), state: 'done', line: t('Bitti · 2 dosya', 'Done · 2 files') },
      { c: 'c4', ini: 'y4', name: t('Kur dönüşümü', 'Currency conversion'), state: 'halt', line: t('Yarım kaldı · ağ hatası', 'Interrupted · network error') },
      { c: 'c8', ini: 'y5', name: t('Rapor biçimi', 'Report format'), state: 'run', line: t('Okuyor rapor.ts', 'Reading rapor.ts') },
    ]);
    return layout({
      chat, head: { state: 'run' }, titlebar: { bell: 9 },
      rail: { chats: D.CHATS.concat(D.MANY), counts: { bekleyenler: 9, inceleme: 23 } },
      shelfOpts: { subsList: subs, planMeta: t('6/11 bitti', '6/11 done'), steps: [
        ['done', t('Yuvarlamayı tek fonksiyona topla', 'Move rounding into one function'), null], ['done', t('Sepeti bağla', 'Wire the cart'), null], ['done', t('Faturayı bağla', 'Wire the invoice'), null],
        ['now', t('KDV ve indirim sırasını düzelt', 'Fix VAT and discount order'), t('5 alt adım', '5 sub-steps')], ['todo', t('Kur dönüşümünü taşı', 'Move currency conversion'), null], ['todo', t('Testleri çalıştır', 'Run tests'), null]] },
    });
  }

  F.screen({
    id: 'odak', no: '05', title: ['Odak · tek ajan', 'Focus · one agent'], css,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok', 'limit', 'alt-isler'],
    extra: { limit: ['Limit doldu', 'Limit reached'], 'alt-isler': ['Alt işler yürütülüyor', 'Sub-tasks running'] },
    render: s => ({ normal, bos: empty, yukleniyor: loading, hata: errorStates, cok: many, limit, 'alt-isler': subtasks })[s](),
  });
})();
