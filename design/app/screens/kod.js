/* 07 · Kod: yerel editör, ajanların canlı değişiklikleri. Her satırın bir yazarı var (şerit), ajanın imleci
   adıyla görünür; parça parça kabul (Y) · ret (N) · sor (S). Kısayol tabanı VS Code; Faustian eklemeleri KLAVYE.md'de. */
(function () {
  const { t, ic, k, btn, ib, st, av, D } = F;
  const A = id => D.chat(id);

  /* ---- editör satırları ---- */
  // L(n, html, {au:'c1', cls:'add|del|cur|ghost', tag:'Ad'})
  const L = (n, code, o = {}) => `<div class="l ${o.cls || ''} ${o.au || ''}">${o.tag ? `<span class="cursor-tag" style="left:${o.tagX || 60}px" aria-hidden="true">${o.tag}</span>` : ''}<span class="au ${o.au ? 'on' : ''}"></span><span class="n">${n}</span><span>${code}</span></div>`;

  const SRC = () => [
    [1, `<span class="k">import</span> { paraYuvarla } <span class="k">from</span> <span class="s">'../para/yuvarla'</span>;`],
    [2, `<span class="k">import</span> <span class="k">type</span> { <span class="ty">Sepet</span>, <span class="ty">Kalem</span> } <span class="k">from</span> <span class="s">'./tipler'</span>;`],
    [3, `<span class="k">import</span> { olay } <span class="k">from</span> <span class="s">'../olay'</span>;`, { au: 'c1' }],
    [4, ``],
    [5, `<span class="cm">/** ${t('Sepetin ara toplamı; indirim ve KDV dahil.', 'Cart subtotal, including discount and VAT.')} */</span>`],
    [6, `<span class="k">export function</span> <span class="fn">kalemTutari</span>(k: <span class="ty">Kalem</span>): <span class="ty">number</span> {`],
    [7, `  <span class="k">return</span> k.fiyat * k.adet;`],
    [8, `}`],
    [9, ``],
    [10, `<span class="k">export function</span> <span class="fn">indirimOrani</span>(kod?: <span class="ty">string</span>): <span class="ty">number</span> {`],
    [11, `  <span class="k">if</span> (!kod) <span class="k">return</span> <span class="nu">0</span>;`],
    [12, `  <span class="k">const</span> kayit = KODLAR.<span class="fn">get</span>(kod.<span class="fn">toUpperCase</span>());`, { au: 'c2' }],
    [13, `  <span class="k">if</span> (!kayit || kayit.bitis &lt; <span class="fn">simdi</span>()) <span class="k">return</span> <span class="nu">0</span>;`, { au: 'c2' }],
    [14, `  <span class="k">return</span> kayit.oran;`],
    [15, `}`],
    [16, ``],
    [17, `<span class="k">export function</span> <span class="fn">sepetToplami</span>(sepet: <span class="ty">Sepet</span>, kod?: <span class="ty">string</span>) {`],
    [18, `  <span class="k">const</span> ara = sepet.kalemler.<span class="fn">reduce</span>((top, k) =&gt; top + <span class="fn">kalemTutari</span>(k), <span class="nu">0</span>);`],
    [19, `  <span class="k">const</span> oran = <span class="fn">indirimOrani</span>(kod);`],
  ];

  /** Editör gövdesi: sepet.ts, Ödeme akışı canlı yazıyor. o.many: üç ajan aynı dosyada. */
  function editor(o = {}) {
    const a = A('odeme');
    const lines = SRC().map(([n, c, x]) => L(n, c, x || {}));
    let hunk = '';
    if (o.many) {
      hunk = [
        L(20, `  <span class="k">const</span> toplam = <span class="fn">paraYuvarla</span>(ara * (<span class="nu">1</span> − oran));`, { au: 'c1' }),
        L(21, `  <span class="k">const</span> kdv = <span class="fn">paraYuvarla</span>(toplam * KDV_ORANI);<span class="caret c3"></span>`, { au: 'c3', cls: 'ghost c3', tag: t('Fatura · Codex', 'Invoice · Codex'), tagX: 300 }),
        L(22, `  <span class="k">if</span> (kod) olay.<span class="fn">yay</span>(<span class="s">'indirim'</span>, { kod, toplam });<span class="caret c1"></span>`, { au: 'c1', cls: 'ghost c1', tag: t('Ödeme akışı', 'Checkout flow'), tagX: 420 }),
        L(23, `  <span class="k">return</span> { ara, toplam, kdv };`),
        L(24, `}`),
        L(25, ``),
        L(26, `<span class="cm">// ${t('Sepet boşsa toplam sıfırdır; para birimi korunur.', 'An empty cart totals zero; the currency is kept.')}</span>`, { au: 'c4' }),
        L(27, `<span class="k">export const</span> BOS_SEPET: <span class="ty">Sepet</span> = { kalemler: [], birim: <span class="s">'TRY'</span> };<span class="caret c4"></span>`, { au: 'c4', cls: 'ghost c4', tag: t('Belge güncelleme', 'Docs refresh'), tagX: 470 }),
      ].join('');
    } else {
      hunk = `${L(20, `  <span class="k">const</span> toplam = Math.<span class="fn">round</span>(ara * (<span class="nu">1</span> − oran) * <span class="nu">100</span>) / <span class="nu">100</span>;`, { cls: 'del' })}
        ${L(20, `  <span class="k">const</span> toplam = <span class="fn">paraYuvarla</span>(ara * (<span class="nu">1</span> − oran));`, { cls: 'add', au: 'c1' })}
        ${L(21, `  <span class="k">if</span> (kod) olay.<span class="fn">yay</span>(<span class="s">'indirim'</span>, { kod, toplam });<span class="caret"></span>`, { cls: 'add ghost c1', au: 'c1', tag: t('Ödeme akışı yazıyor', 'Checkout flow is typing'), tagX: 430 })}
        ${hunkBar(a, o)}
        ${L(22, `  <span class="k">return</span> toplam;`, { cls: 'cur' })}
        ${L(23, `}`)}
        ${L(24, ``)}
        ${L(25, `<span class="k">export const</span> KDV_ORANI = <span class="nu">0.20</span>;`)}
        ${L(26, ``)}
        ${L(27, `<span class="cm">// ${t('Kupon kodları büyük harfle saklanır.', 'Coupon codes are stored upper-case.')}</span>`)}
        ${L(28, `<span class="k">const</span> KODLAR = <span class="k">new</span> <span class="ty">Map</span>&lt;<span class="ty">string</span>, <span class="ty">Kupon</span>&gt;();`)}`;
    }
    return `<div class="code" role="textbox" aria-multiline="true" aria-readonly="false" tabindex="0" aria-label="${t('Editör', 'Editor')}: sepet/sepet.ts">${lines.join('')}${hunk}</div>`;
  }

  /** Parça çubuğu: yazar, neden, Y/N/S. */
  function hunkBar(a, o = {}) {
    return `<div class="hunkbar ${a.c}" role="group" aria-label="${t('Değişiklik parçası', 'Change hunk')} 1/2 · ${F.esc(F.stripTags(a.name))}">
      ${av(a, 'xs')}<b class="nowrap">${a.name}</b><span class="tx-2 grow ell">${t('Neden: yuvarlama tek yerde olsun, indirim olayı toplamı taşısın.', 'Why: rounding in one place, the discount event carries the total.')}</span>
      ${btn(t('Kabul', 'Accept'), { sm: true, kind: 'primary', kbd: 'Y' })}${btn(t('Ret', 'Reject'), { sm: true, kbd: 'N' })}${btn(t('Sor', 'Ask'), { sm: true, kind: 'ghost', kbd: 'S' })}
    </div>`;
  }

  /* ---- dosya ağacı ---- */
  const TREE = () => [
    [1, 'folder', 'src', { open: true }],
    [2, 'folder', 'para', { open: true }],
    [3, 'file', 'yuvarla.ts', { mark: ['c1', '+18 −2'] }],
    [2, 'folder', 'sepet', { open: true }],
    [3, 'file', 'sepet.ts', { sel: true, mark: ['c1', t('yazıyor', 'typing')] }],
    [3, 'file', 'tipler.ts', {}],
    [3, 'file', 'sepet.test.ts', { mark: ['c2', '+4 −4'] }],
    [2, 'folder', 'form', {}],
    [2, 'folder', 'api', {}],
    [1, 'file', 'package.json', {}],
    [1, 'file', 'README.md', {}],
  ];
  function tree(o = {}) {
    const items = (o.items || TREE()).map(([lv, kind, name, x]) => {
      const mark = x.mark ? `<span class="tmark ${x.mark[0]}"><span class="dot run" aria-hidden="true"></span>${x.mark[1]}</span>` : '';
      return `<li role="treeitem" aria-level="${lv}" ${kind === 'folder' ? `aria-expanded="${x.open ? 'true' : 'false'}"` : ''} aria-selected="${x.sel ? 'true' : 'false'}" tabindex="${x.sel ? 0 : -1}" class="titem ${x.sel ? 'sel' : ''}" style="padding-left:${8 + (lv - 1) * 14}px">${kind === 'folder' ? ic(x.open ? 'chev-d' : 'chev-r', 'xs tx-3') : '<span style="width:12px;flex:none"></span>'}${ic(kind, 'sm tx-3')}<span class="ell grow">${name}</span>${mark}</li>`;
    }).join('');
    return `<aside class="ktree" aria-label="${t('Dosyalar', 'Files')}">
      <div class="ktree-h"><b class="ell">kumbara</b><span class="tag ember" style="flex:none">${t('3 değişen', '3 changed')}</span><span class="ml-auto row" style="gap:2px;flex:none">${ib('search', t('Dosyalarda ara', 'Search files'), { sm: true, kbd: '⌘⇧F' })}${ib('plus', t('Yeni dosya', 'New file'), { sm: true })}</span></div>
      <ul role="tree" aria-label="${t('Dosya ağacı', 'File tree')}" class="col">${items}</ul>
      ${o.foot || ''}
    </aside>`;
  }

  /* ---- sekmeler ---- */
  function tabs(list, o = {}) {
    return `<div class="tabs"><div role="tablist" aria-label="${t('Açık dosyalar', 'Open files')}" style="display:flex;min-width:0;overflow:hidden">${list.map(([name, x]) => `<button type="button" role="tab" class="tab ${x.c || ''}" aria-selected="${x.sel ? 'true' : 'false'}">${ic('file', 'xs tx-3')}<span class="ell">${name}</span>${x.agent ? `<span class="dot run ${x.agent}" aria-hidden="true"></span><span class="sr-only">, ${t('ajan yazıyor', 'agent typing')}</span>` : ''}${x.dirty ? `<span class="dot" aria-hidden="true"></span><span class="sr-only">, ${t('kaydedilmedi', 'unsaved')}</span>` : ''}</button>`).join('')}</div>
      <span class="more">${o.more || ''}${ib('split', t('Editörü böl', 'Split editor'), { sm: true, kbd: '⌘\\' })}${ib('more', t('Editör menüsü', 'Editor menu'), { sm: true, popup: 'menu' })}</span></div>`;
  }
  const TABS = () => [['sepet.ts', { sel: true, agent: 'c1', c: 'c1' }], ['yuvarla.ts', {}], ['OdemeFormu.tsx', { dirty: true }]];

  /** Editör bölmesi başlığı: yol, yazarlar, dil durumu (durum çubuğu yok; bilgi bölme başlığında). */
  function crumbs(o = {}) {
    const authors = o.authors || [['', t('Sen', 'You')], ['c1', D.chat('odeme').name], ['c2', D.chat('test').name]];
    return `<div class="kcrumb"><span class="mono tx-2 nowrap">${o.path || 'src › sepet › <b class="tx-1">sepet.ts</b>'}</span>
      <span class="kauthors" aria-label="${t('Bu dosyanın yazarları', 'Authors of this file')}" role="group">${authors.map(([c, n]) => `<span class="kau ${c}"><i aria-hidden="true"></i>${n}</span>`).join('')}</span>
      <span class="ml-auto row t-meta tx-2 nowrap" style="gap:10px;min-width:0;flex:0 1 auto">${o.lang || `<span class="ell">TypeScript · ${t('LSP hazır', 'LSP ready')}</span>`}</span></div>`;
  }

  /* ---- yan sohbet ---- */
  function dock(o = {}) {
    const a = A('odeme');
    return `<section class="pane kdock ${a.c}" aria-label="${t('Yan sohbet', 'Side chat')}: ${F.esc(F.stripTags(a.name))}">
      <div class="pane-head">${av(a, 'sm')}<h2 class="nm t-ui">${a.name}</h2>${st(a.state, D.STATE_TEXT[a.state]())}<span class="acts">${ib('expand', t('Odakta aç', 'Open in focus'), { sm: true, kbd: '⌘⇧↵' })}${ib('x', t('Yan sohbeti kapat', 'Close side chat'), { sm: true })}</span></div>
      <div class="pane-body">${o.body || `<div class="chat tight to-bottom fade-top">
        <div class="m-agent">${t('Yuvarlama artık <code>paraYuvarla()</code> içinde. Sepet ve faturada hâlâ eski hesap var.', 'Rounding now lives in <code>paraYuvarla()</code>. Cart and invoice still use the old maths.')}</div>
        <div class="m-user">${t('Seçimi gönderdim: satır 18–21. Yuvarlamayı burada da <code>paraYuvarla</code>\'ya bağla.', 'Sent the selection: lines 18–21. Use <code>paraYuvarla</code> for rounding here too.')}</div>
        <div class="m-agent">${t('Tamam. Önce 20. satırı değiştiriyorum, sonra indirim olayına toplamı ekliyorum.', 'OK. I am changing line 20 first, then adding the total to the discount event.')}</div>
        <div class="steps">
          <div class="step">${ic('pencil', 'xs')}<span class="v">${t('Düzenledi', 'Edited')}</span><span class="f">para/yuvarla.ts</span><span class="plus">+18</span><span class="minus">−2</span></div>
          <div class="step live">${ic('pencil', 'xs')}<span class="v">${t('Düzenliyor', 'Editing')}</span><span class="f">sepet/sepet.ts</span><span class="plus">+2</span><span class="minus">−1</span></div>
        </div>
        <div class="kpending"><span class="label">${t('Bu dosyada bekleyen', 'Pending in this file')}</span><div class="row t-meta"><span class="grow">${t('2 parça · 3 satır', '2 hunks · 3 lines')}</span>${btn(t('Hepsini kabul', 'Accept all'), { sm: true, kbd: '⇧Y' })}</div></div>
      </div>${F.composer(a, { sm: true, ph: t('Ajana yaz… (⌘L seçimi gönderir)', 'Message the agent… (⌘L sends the selection)') })}`}</div>
    </section>`;
  }

  function bar(o = {}) {
    return {
      title: t('Kod', 'Code'),
      meta: o.meta !== undefined ? o.meta : t('3 ajan bu projede yazıyor · 5 parça bekliyor', '3 agents writing in this project · 5 hunks pending'),
      right: `${F.seg(t('Ajan izi', 'Agent trace'), [['on', t('Yazarları göster', 'Show authors')], ['off', t('Gizle', 'Hide')]], 'on')}
        ${btn(t('İnceleme', 'Review'), { sm: true, icon: 'diff', kbd: '⌃⌘4' })}${ib('sidebar', t('Yan sohbeti aç/kapat', 'Toggle side chat'), { kbd: '⌥⌘B' })}`,
    };
  }

  function layout(o) {
    return `<div class="kwrap" style="grid-template-columns:${o.cols || '212px minmax(0,1fr) 320px'}">
      ${o.tree}
      <section class="pane kedit" aria-label="${t('Editör', 'Editor')}">${o.tabs || ''}${o.crumbs || ''}${o.banner || ''}<div class="pane-body">${o.editor}</div></section>
      ${o.dock || ''}
    </div>`;
  }

  function normal() {
    return F.win({
      rail: { active: 'kod', current: 'odeme' }, titlebar: { bell: 2, crumb: t('4 ajan dalı', '4 agent branches') }, bar: bar(),
      body: layout({ tree: tree(), tabs: tabs(TABS()), crumbs: crumbs(), editor: editor(), dock: dock() }),
    });
  }

  function empty() {
    const recent = [['folder', 'kumbara', '~/kod/kumbara'], ['folder', 'harita-servisi', '~/kod/harita-servisi'], ['folder', 'belge-sitesi', '~/kod/belge-sitesi']];
    return F.win({
      rail: { active: 'kod', chats: [], counts: { bekleyenler: 0, inceleme: 0 } }, titlebar: { crumb: '' },
      bar: bar({ meta: t('Açık klasör yok', 'No folder open') }),
      body: F.empty({
        icon: 'code', title: t('Açık dosya yok', 'No file open'),
        text: t('Bir klasör aç ya da ajana iş ver. Ajanlar yazmaya başlayınca değişiklikleri burada satır satır, yazarıyla birlikte canlı görürsün.', 'Open a folder or give an agent a task. When agents start writing you see their changes here live, line by line, with the author.'),
        acts: `${btn(t('Klasör aç', 'Open folder'), { kind: 'primary', kbd: '⌘O' })}${btn(t('Dosyaya git', 'Go to file'), { kbd: '⌘P' })}${btn(t('Ajana iş ver', 'Give an agent a task'), { kbd: '⌘N' })}`,
        extra: `<div class="col gap-1" style="margin-top:18px;width:380px;text-align:left"><div class="label">${t('Son klasörler', 'Recent folders')}</div>
          ${recent.map(([i, n, p]) => `<button type="button" class="list-row card">${ic(i, 'sm tx-3')}<span class="w-med">${n}</span><span class="tx-2 t-meta ml-auto mono">${p}</span></button>`).join('')}</div>`,
      }),
    });
  }

  function loading() {
    const big = `<div class="code" role="textbox" aria-multiline="true" aria-readonly="true" tabindex="0" aria-label="${t('Editör', 'Editor')}: kayit/islem-kaydi.json" aria-busy="true">
      ${[
        `{`, `  <span class="s">"surum"</span>: <span class="nu">3</span>,`, `  <span class="s">"islemler"</span>: [`,
        `    { <span class="s">"id"</span>: <span class="s">"a91f"</span>, <span class="s">"tutar"</span>: <span class="nu">129.90</span>, <span class="s">"birim"</span>: <span class="s">"TRY"</span> },`,
        `    { <span class="s">"id"</span>: <span class="s">"a920"</span>, <span class="s">"tutar"</span>: <span class="nu">42.50</span>, <span class="s">"birim"</span>: <span class="s">"TRY"</span> },`,
        `    { <span class="s">"id"</span>: <span class="s">"a921"</span>, <span class="s">"tutar"</span>: <span class="nu">7.00</span>, <span class="s">"birim"</span>: <span class="s">"TRY"</span> },`,
      ].map((c, i) => L(i + 1, c)).join('')}
      <div class="col gap-3" style="padding:12px 70px" aria-hidden="true">${['62%', '74%', '58%', '70%', '66%', '48%', '72%'].map(w => F.skel(w)).join('')}</div></div>`;
    return F.win({
      rail: { active: 'kod', current: 'odeme' }, titlebar: { bell: 2 },
      bar: bar({ meta: t('Dizinleniyor · 18.400 / 52.000 dosya', 'Indexing · 18,400 / 52,000 files') }),
      body: layout({
        tree: tree({ foot: `<div class="ktree-foot" role="status"><span class="spin" aria-hidden="true"></span><span>${t('Dosyalar dizinleniyor · %35', 'Indexing files · 35%')}</span></div>` }),
        tabs: tabs([['islem-kaydi.json', { sel: true }], ['sepet.ts', {}], ['yuvarla.ts', {}]]),
        crumbs: crumbs({ path: 'kayit › <b class="tx-1">islem-kaydi.json</b>', authors: [['', t('Sen', 'You')]], lang: `<span class="row" style="gap:6px"><span class="spin" aria-hidden="true"></span>JSON · ${t('sözdizimi hazırlanıyor', 'preparing syntax')}</span>` }),
        banner: `<div class="banner info" role="status">${ic('info', 'sm')}<span><b>${t('Büyük dosya açılıyor · 180 MB', 'Opening a large file · 180 MB')}</b> · ${t('parça parça okunuyor, baştan gösteriyorum. Sözdizimi renkleri ilk 2 MB\'tan sonra kapalı.', 'read in chunks, showing from the top. Syntax colours are off after the first 2 MB.')}</span><span class="end"><span class="progress" style="width:120px"><i style="width:62%"></i></span><span class="t-meta num">${F.pct(62)}</span>${btn(t('Vazgeç', 'Cancel'), { sm: true, kind: 'ghost', kbd: 'Esc' })}</span></div>`,
        editor: big, dock: dock(),
      }),
    });
  }

  function error() {
    return F.win({
      rail: { active: 'kod', current: 'odeme' }, titlebar: { bell: 3 }, bar: bar({ meta: t('1 dosyada çakışma', 'Conflict in 1 file') }),
      body: layout({
        tree: tree(), tabs: tabs(TABS()), crumbs: crumbs({ lang: `<span class="ink-halt row" style="gap:4px;min-width:0">${ic('alert', 'xs')}<span class="ell">TypeScript · ${t('LSP yeniden başladı (2/3)', 'LSP restarted (2/3)')}</span></span>` }),
        banner: `<div class="banner err" role="alert">${ic('alert', 'sm')}<span><b>${t('sepet.ts diskte değişti.', 'sepet.ts changed on disk.')}</b> ${t('Bu sırada Ödeme akışı aynı dosyaya yazıyordu; ajanı bu dosyada durdurdum. Hangisi kalsın?', 'Checkout flow was writing to the same file, so I paused the agent in this file. Which one should stay?')}</span>
          <span class="end">${btn(t('Farkı göster', 'Show diff'), { sm: true, kbd: '⌘K D' })}${btn(t('Diskteki kalsın', 'Keep disk version'), { sm: true })}${btn(t('Editördeki kalsın', 'Keep editor version'), { sm: true, kind: 'primary' })}</span></div>
          <div class="banner halt" role="status">${ic('pause', 'sm')}<span>${t('Ajanın bu dosyadaki 2 parçası incelemede bekliyor; hangisini seçersen seç kaybolmaz.', 'The agent\'s 2 hunks in this file wait in Review; nothing is lost whichever you choose.')}</span><span class="end">${btn(t('Dil sunucusu kaydı', 'Language server log'), { sm: true, kind: 'ghost' })}</span></div>`,
        editor: editor(), dock: dock(),
      }),
    });
  }

  function many() {
    const items = [
      [1, 'folder', 'src', { open: true }],
      [2, 'folder', 'para', { open: true }], [3, 'file', 'yuvarla.ts', { mark: ['c1', '+18 −2'] }], [3, 'file', 'kur.ts', { mark: ['c6', '+40'] }],
      [2, 'folder', 'sepet', { open: true }], [3, 'file', 'sepet.ts', { sel: true, mark: ['c1', t('3 ajan', '3 agents')] }], [3, 'file', 'tipler.ts', { mark: ['c3', '+6 −1'] }], [3, 'file', 'sepet.test.ts', { mark: ['c2', '+4 −4'] }],
      [2, 'folder', 'fatura', { open: true }], [3, 'file', 'fatura.ts', { mark: ['c3', '+31 −12'] }], [3, 'file', 'pdf.ts', { mark: ['c3', '+88'] }],
      [2, 'folder', 'form', { open: true }], [3, 'file', 'OdemeFormu.tsx', { mark: ['c5', '+24 −11'] }], [3, 'file', 'odak.test.tsx', { mark: ['c5', '+38'] }],
      [2, 'folder', 'belge', { open: true }], [3, 'file', 'api.md', { mark: ['c4', '+120 −40'] }], [3, 'file', 'ornekler.md', { mark: ['c4', '+64'] }],
      [2, 'folder', 'api', {}], [1, 'file', 'package.json', { mark: ['c6', '+3 −3'] }],
    ];
    const authors = [['', t('Sen', 'You')], ['c1', D.chat('odeme').name], ['c3', t('Fatura', 'Invoice')], ['c4', D.chat('belge').name]];
    const writers = [['c1', D.chat('odeme').name, t('satır 22', 'line 22'), '+3 −1', 'ÖA'], ['c3', t('Fatura · Codex', 'Invoice · Codex'), t('satır 21', 'line 21'), '+1', 'FT'], ['c4', D.chat('belge').name, t('satır 26–27', 'lines 26–27'), '+2', 'BG']];
    const side = `<section class="pane kdock" aria-label="${t('Bu dosyada yazanlar', 'Writing in this file')}">
      <div class="pane-head">${ic('layers', 'sm tx-2')}<h2 class="nm t-ui">${t('Bu dosyada 3 ajan', '3 agents in this file')}</h2></div>
      <div class="pane-body"><div class="col gap-3" style="padding:12px">
        <div class="banner wait" style="border-radius:var(--r-md);border:0">${ic('shield', 'sm')}<span>${t('Aynı satırlara yazan iki ajan olursa ikincisi beklemeye alınır ve sana sorulur.', 'If two agents target the same lines, the second waits and you are asked.')}</span></div>
        ${writers.map(([c, n, where, d, ini]) => `<div class="card ${c}" style="padding:10px 12px"><div class="row"><span class="av sm ${c} run" aria-hidden="true">${ini}</span><b class="grow ell">${n}</b><span class="mono t-meta ink-ok">${d}</span></div><div class="row t-meta tx-2" style="margin:6px 0 8px 32px">${t('Yazıyor', 'Writing')} · ${where}</div><div class="row" style="margin-left:32px">${btn(t('İmlece git', 'Go to cursor'), { sm: true })}${btn(t('Durdur', 'Pause'), { sm: true, kind: 'ghost', kbd: '⌘⇧.' })}</div></div>`).join('')}
        <div class="label" style="margin-top:6px">${t('Projede yazan ajanlar · 6', 'Agents writing in the project · 6')}</div>
        <div class="col gap-1 t-meta">${[['c2', D.chat('test').name, t('1 dosya', '1 file')], ['c5', D.chat('erisim').name, t('2 dosya', '2 files')], ['c6', D.chat('bagimlilik').name, t('2 dosya', '2 files')]].map(([c, n, f]) => `<div class="row"><span class="dot run ${c}" aria-hidden="true"></span><span class="grow ell">${n}</span><span class="tx-2">${f}</span></div>`).join('')}</div>
      </div></div></section>`;
    return F.win({
      rail: { active: 'kod', current: 'odeme', chats: D.CHATS.concat(D.MANY), counts: { bekleyenler: 9, inceleme: 23 } }, titlebar: { bell: 9 },
      bar: bar({ meta: t('6 ajan bu projede yazıyor · 14 dosya · 31 parça bekliyor', '6 agents writing in this project · 14 files · 31 hunks pending') }),
      body: layout({
        tree: tree({ items }),
        tabs: tabs([['sepet.ts', { sel: true, agent: 'c1', c: 'c1' }], ['fatura.ts', { agent: 'c3' }], ['pdf.ts', { agent: 'c3' }], ['api.md', { agent: 'c4' }]], { more: `<button type="button" class="btn ghost sm">+8<span class="sr-only"> ${t('sekme daha', 'more tabs')}</span></button>` }),
        crumbs: crumbs({ authors }), editor: editor({ many: true }), dock: side,
      }),
    });
  }

  const CSS = `
      .kwrap { flex: 1; min-height: 0; display: grid; gap: var(--s2); padding: var(--s2); }
      .ktree { background: var(--bg-2); border: 1px solid var(--line-1); border-radius: var(--r-lg); display: flex; flex-direction: column; min-height: 0; overflow: hidden; }
      .ktree-h { display: flex; align-items: center; gap: 6px; height: var(--h-pane-head); padding: 0 6px 0 12px; border-bottom: 1px solid var(--line-1); white-space: nowrap; flex: none; min-width: 0; overflow: hidden; }
      .ktree ul { padding: 6px; gap: 1px; flex: 1; min-height: 0; overflow: hidden; }
      .titem { display: flex; align-items: center; gap: 6px; height: 26px; padding-right: 6px; border-radius: var(--r-sm); color: var(--tx-2); white-space: nowrap; min-width: 0; }
      .titem:hover { background: var(--bg-3); }
      .titem.sel { background: var(--bg-sel); color: var(--tx-1); }
      .tmark { display: inline-flex; align-items: center; gap: 5px; font: var(--w-medium) var(--t-micro)/1 var(--font-mono); color: var(--tx-2); flex: none; }
      .tmark .dot { width: 6px; height: 6px; box-shadow: none; }
      .ktree-foot { display: flex; align-items: center; gap: 8px; padding: 10px 12px; border-top: 1px solid var(--line-1); font-size: var(--t-meta); color: var(--tx-2); }
      .kedit .tabs { background: var(--bg-1); }
      .kcrumb { display: flex; align-items: center; gap: 12px; height: 30px; padding: 0 12px; border-bottom: 1px solid var(--line-1); flex: none; min-width: 0; font-size: var(--t-meta); }
      .kcrumb .mono { font-size: 11.5px; }
      .kauthors { display: inline-flex; gap: 10px; align-items: center; white-space: nowrap; color: var(--tx-2); }
      .kau { display: inline-flex; align-items: center; gap: 5px; }
      .kau i { width: 3px; height: 12px; border-radius: 1px; background: var(--c, var(--line-3)); display: inline-block; }
      .kedit .code { padding-top: 10px; }
      .kedit .code .l { min-height: 20px; }
      .hunkbar { display: flex; align-items: center; gap: 8px; margin: 2px 12px 6px 54px; padding: 6px 8px 6px 10px; border-radius: var(--r-md); background: var(--bg-3); border: 1px solid color-mix(in srgb, var(--c) 45%, var(--line-2)); font: var(--t-meta)/var(--lh-meta) var(--font-ui); min-width: 0; }
      .kdock .chat { padding-top: 10px; }
      .kpending { border: 1px solid var(--line-2); border-radius: var(--r-md); padding: 8px 10px; display: flex; flex-direction: column; gap: 6px; background: var(--bg-1); flex: none; }
      .caret.c3, .caret.c1, .caret.c4 { background: var(--c); }
      .kedit .banner > span:not(.end), .kdock .banner > span:not(.end) { flex: 1 1 260px; min-width: 0; }
      .kedit .banner > .ic, .kdock .banner > .ic { align-self: flex-start; margin-top: 2px; }
      .kedit .banner .end { margin-left: auto; }
    `;
  F.codeView = { editor, tree, tabs, crumbs, TABS, layout, L, CSS };

  F.screen({
    id: 'kod', no: '07', title: ['Kod · canlı ajan değişiklikleri', 'Code · live agent changes'],
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok'],
    css: CSS,
    render: s => ({ normal, bos: empty, yukleniyor: loading, hata: error, cok: many })[s](),
  });
})();
