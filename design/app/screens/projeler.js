/* 11 · Projeler: sahibin proje ekranı. İş maddeleri, durum, sahibi ajan, PR, kabul ölçütleri, bağımlılıklar; ajana verme.
   Durumlar yalnız: todo, running, toReview, done, accepted, reopened, dropped. Okunamayan madde gizlenmez, hatasıyla görünür. */
(function () {
  const { t, ic, k, btn, ib, st, D } = F;

  const css = `
  .banner { flex-wrap: nowrap; }
  .banner > span:not(.end) { flex: 1 1 auto; min-width: 0; }
  .pj { flex: 1; min-height: 0; display: grid; grid-template-columns: 232px minmax(0, 1fr) 392px; }
  .pj-tree { border-right: 1px solid var(--line-1); padding: 10px 8px; display: flex; flex-direction: column; gap: 1px; background: var(--bg-1); min-height: 0; overflow: hidden; }
  .pj-tree .list-row { font-size: var(--t-ui); }
  .pj-tree .list-row .end { margin-left: auto; color: var(--tx-2); font-size: var(--t-meta); }
  .pj-main { min-width: 0; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
  .pj-main .tbl td { font-size: var(--t-ui); }
  .pj-main .tbl td.id { font: var(--t-meta) var(--font-mono); color: var(--tx-2); }
  .pj-main .tbl { table-layout: fixed; }
  .pj-main .tbl td.ttl { overflow: hidden; padding-top: 6px; padding-bottom: 6px; }
  .pj-sub { display: flex; align-items: center; gap: 6px; font-size: var(--t-meta); color: var(--tx-2); min-width: 0; margin-top: 1px; }
  .pj-sub .mono { font-size: 11px; }
  .pj-grp td { background: var(--bg-1); font-size: var(--t-meta) !important; font-weight: var(--w-semi); color: var(--tx-2); padding-top: 10px !important; }
  .acc { display: inline-flex; align-items: center; gap: 6px; font-size: var(--t-meta); color: var(--tx-2); }
  .acc .meter { width: 44px; }
  .pj-det { border-left: 1px solid var(--line-1); background: var(--bg-2); display: flex; flex-direction: column; min-height: 0; overflow: hidden; }
  .pj-det .in { padding: 16px; display: flex; flex-direction: column; gap: 14px; min-height: 0; }
  .pj-det .crit { display: flex; gap: 8px; align-items: center; font-size: var(--t-ui); min-height: 26px; width: 100%; border-radius: var(--r-sm); padding: 0 4px; }
  .pj-det .crit:hover { background: var(--bg-3); }
  .pj-det .crit .check { margin-top: 1px; }
  .pj-det .asg { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .pj-det .asg > * { min-width: 0; }
  .strike { text-decoration: line-through; color: var(--tx-2); }
  .pj-main .tbl tbody tr:not(.pj-grp) { cursor: default; }
  .pj-main .tbl tbody tr:not(.pj-grp):not(.sel):hover td { background: var(--bg-2); }
  .tbl tr.sel td { background: var(--bg-3); }
  /* seocgl: an item's sub-items, as many as are done of all (the hub's "3/5 ▰▰▰▱▱"): five blocks and the words,
     never the criteria's thin meter. On a phase's row beside its name; on an item with sub-items in its line. */
  .pj-prog { display: inline-flex; align-items: center; gap: 6px; flex: none; font-size: var(--t-meta); font-weight: var(--w-regular); color: var(--tx-2); white-space: nowrap; }
  .pj-segs { display: inline-flex; gap: 2px; }
  .pj-segs > i { width: 7px; height: 9px; border-radius: 2px; background: var(--bg-4); box-shadow: inset 0 0 0 1px var(--line-2); }
  .pj-segs > i.on { background: var(--tx-2); box-shadow: none; }
  .pj-segs.ok > i.on { background: var(--ok); }
  .pj-grp-in { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .pj-grp-in > .ell { min-width: 0; }
  /* 3ihw46: the chat of an item that closed by itself when it was done; Sürdür opens it again and the mark goes. */
  .pj-closed { display: inline-flex; align-items: center; gap: 4px; flex: none; color: var(--tx-2); white-space: nowrap; }
  .pj-sub > .pj-prog { margin-left: 2px; }
  .pj-sub:has(> .pj-prog) { flex-wrap: wrap; row-gap: 2px; }
  /* Narrow: the table alone, the details under it (as the app is beside the rail in a narrow window). */
  .pj.dar { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(0, 1fr) minmax(0, 46%); max-width: 720px; border-right: 1px solid var(--line-1); }
  .pj.dar .pj-tree { display: none; }
  .pj.dar .pj-det { border-left: 0; border-top: 1px solid var(--line-1); }
  .pj.dar .tbl td, .pj.dar .tbl th { padding-left: 8px; padding-right: 8px; }
  .pj-main .tbl tr.sel td:first-child { box-shadow: inset 3px 0 0 var(--ember); }
  `;

  const S = {
    todo: ['idle', () => t('Yapılacak', 'To do')],
    running: ['run', () => t('Çalışıyor', 'Running')],
    toReview: ['wait', () => t('İncelemede', 'To review')],
    done: ['done', () => t('Bitti', 'Done')],
    accepted: ['done', () => t('Kabul edildi', 'Accepted')],
    reopened: ['halt', () => t('Yeniden açıldı', 'Reopened')],
    dropped: ['idle', () => t('Bırakıldı', 'Dropped')],
    bad: ['err', () => t('Okunamadı', 'Unreadable')],
  };
  const stp = s => `<span class="st ${S[s][0]}">${s === 'accepted' ? ic('checks') : s === 'reopened' ? ic('refresh') : s === 'dropped' ? ic('x') : s === 'bad' ? ic('alert') : s === 'toReview' ? ic('diff') : s === 'done' ? ic('check') : `<span class="dot ${S[s][0]}" aria-hidden="true"></span>`}${S[s][1]()}</span>`;

  /** seocgl: how many of the sub-items are done (complete: accepted, or all of theirs), of all not dropped. */
  const prog = (d, n) => {
    const on = Math.round((d / n) * 5);
    return `<span class="pj-prog"><span class="pj-segs${d === n ? ' ok' : ''}" aria-hidden="true">${[0, 1, 2, 3, 4].map(i => `<i${i < on ? ' class="on"' : ''}></i>`).join('')}</span><span class="num">${d}/${n}</span><span>${t('alt madde', 'sub-items')}</span></span>`;
  };
  /** 3ihw46: v2's "sohbet kapandı". */
  const closedMark = (lead) => `<span class="pj-closed">${lead ? '· ' : ''}${ic('message', 'xs')}${t('sohbet kapandı', 'chat closed')}</span>`;

  const ITEMS = () => [
    { grp: t('Ödeme yenileme', 'Checkout rework'), id: 'k3x9pa', title: t('Sepet toplamı tek yuvarlama', 'Single rounding for cart total'), s: 'running', who: 'odeme', acc: [2, 5], pr: '#212', deps: 0 },
    { id: 'v8m2qe', title: t('Ödeme testi ara sıra düşüyor', 'Payment test fails now and then'), s: 'toReview', who: 'test', acc: [3, 3], pr: '#209', deps: 0 },
    { id: 'p4c7wz', title: t('İndirim kodu olayları', 'Discount code events'), s: 'todo', who: null, acc: [0, 4], pr: null, deps: 1 },
    { id: 'g1h6tn', title: t('Fatura PDF\'inde kuruş sapması', 'Cent drift in invoice PDF'), s: 'reopened', who: 'odeme', acc: [3, 4], pr: '#198', deps: 0 },
    { grp: t('Erişilebilirlik', 'Accessibility'), id: 'r5d2kf', title: t('Ödeme formu etiketleri', 'Payment form labels'), s: 'done', who: 'erisim', acc: [4, 4], pr: '#211', deps: 0 },
    { id: 'm7q3sb', title: t('Odak sırası denetimi CI\'da', 'Focus order check in CI'), s: 'accepted', who: 'erisim', acc: [2, 2], pr: '#204', deps: 0 },
    { id: 'z2w8yh', title: t('Yüksek kontrast teması', 'High contrast theme'), s: 'dropped', who: null, acc: [0, 3], pr: null, deps: 0 },
    { grp: t('Sürüm 2.4', 'Release 2.4'), id: 'b6n1ux', title: t('Bağımlılıkları yükselt', 'Upgrade dependencies'), s: 'running', who: 'bagimlilik', acc: [1, 3], pr: null, deps: 0 },
    { id: 'h9e4ld', title: t('Sürüm notları', 'Release notes'), s: 'todo', who: null, acc: [0, 2], pr: null, deps: 2 },
  ];

  function row(it, sel) {
    const c = it.who && D.chat(it.who);
    const pctv = Math.round((it.acc[0] / it.acc[1]) * 100);
    return `<tr class="${sel ? 'sel' : ''}" ${sel ? 'aria-selected="true"' : ''}>
      <td class="ttl"><button type="button" class="ell ${it.s === 'dropped' ? 'strike' : ''}" style="font-weight:var(--w-medium);display:block;max-width:100%">${it.title}</button>
        <span class="pj-sub"><span class="mono">${it.id}</span>${c ? `<span class="av xs ${c.c}" aria-hidden="true">${c.ini}</span><span class="ell">${c.name}</span>` : `<span>${t('Atanmadı', 'Unassigned')}</span>`}${it.closed ? closedMark(true) : ''}${it.kids ? prog(it.kids[0], it.kids[1]) : ''}${it.deps ? `<span class="nowrap">· ${ic('link', 'xs')} ${t(`${it.deps} maddeyi bekliyor`, `waits for ${it.deps}`)}</span>` : ''}</span></td>
      <td>${stp(it.s)}</td>
      <td><span class="acc"><span class="meter ${pctv === 100 ? 'ok' : ''}"><i style="width:${pctv}%"></i></span><span class="num">${it.acc[0]}/${it.acc[1]}</span></span></td>
      <td>${it.pr ? `<a href="#" class="t-meta ink-info row" style="gap:4px">${ic('pr', 'xs')}${it.pr}</a>` : '<span class="tx-3" aria-hidden="true">—</span>'}</td>
    </tr>`;
  }

  function table(items, selId) {
    return `<table class="tbl" aria-label="${t('İş maddeleri', 'Work items')}"><colgroup><col><col style="width:136px"><col style="width:96px"><col style="width:70px"></colgroup><thead><tr><th>${t('Madde', 'Item')}</th><th>${t('Durum', 'Status')}</th><th>${t('Ölçüt', 'Criteria')}</th><th>PR</th></tr></thead><tbody>
      ${items.map(it => (it.grp ? `<tr class="pj-grp"><td colspan="4">${it.gp ? `<span class="pj-grp-in"><span class="ell">${it.grp}</span>${prog(it.gp[0], it.gp[1])}</span>` : it.grp}</td></tr>` : '') + row(it, it.id === selId)).join('')}</tbody></table>`;
  }

  function tree(o = {}) {
    const m = o.n && o.n !== 12 ? 1 : 0;
    const rows = [['board', t('Hepsi', 'All'), o.n || 9, true], ['wallet', t('Ödeme yenileme', 'Checkout rework'), m ? 41 : 4], ['a11y', t('Erişilebilirlik', 'Accessibility'), m ? 37 : 3], ['flag', t('Sürüm 2.4', 'Release 2.4'), m ? 28 : o.n === 12 ? 5 : 2]].concat(m ? [['globe', t('Harita', 'Map'), 24], ['file', t('Belgeler', 'Docs'), 18]] : []);
    const views = [['diff', t('İncelemem gereken', 'Needs my review'), m ? 9 : 1], ['run', t('Ajanda olan', 'With an agent'), m ? 31 : 3], ['user', t('Atanmamış', 'Unassigned'), m ? 52 : 3]];
    return `<nav class="pj-tree" aria-label="${t('Proje ağacı', 'Project tree')}">
      <div class="label" style="padding:4px 10px">${t('Aşamalar', 'Phases')}</div>
      ${rows.map(([i, n, c, on]) => `<button type="button" class="list-row" ${on ? 'aria-current="true"' : ''}>${ic(i === 'wallet' ? 'box' : i, 'sm tx-3')}<span>${n}</span><span class="end"><span class="sr-only">, </span>${c}</span></button>`).join('')}
      <div class="label" style="padding:14px 10px 4px">${t('Görünümler', 'Views')}</div>
      ${views.map(([i, n, c]) => `<button type="button" class="list-row">${ic(i === 'run' ? 'spark' : i, 'sm tx-3')}<span>${n}</span><span class="end"><span class="sr-only">, </span>${c}</span></button>`).join('')}
      <div class="grow"></div>
      <div class="t-meta tx-2" style="padding:8px 10px;display:flex;gap:6px;align-items:center">${ic('folder', 'xs')}<span class="mono" style="font-size:11px">.faustian/project</span></div>
    </nav>`;
  }

  function detail(o = {}) {
    const c = D.chat('odeme');
    const crit = [[true, t('Yuvarlama tek fonksiyonda', 'Rounding lives in one function')], [true, t('Sepet ve fatura ona bağlı', 'Cart and invoice use it')], [false, t('1 kuruş sapma testi yeşil', 'One-cent drift test is green')], [false, t('Eski üç yuvarlama silindi', 'The three old roundings are removed')], [false, t('PR incelendi', 'PR reviewed')]];
    return `<aside class="pj-det" aria-label="${t('Madde ayrıntısı', 'Item details')}"><div class="in">
      <div class="row"><span class="mono t-meta tx-2">k3x9pa</span>${stp('running')}<span class="grow"></span>${ib('external', t('Madde dosyasını aç', 'Open item file'), { sm: true })}${ib('more', t('Madde menüsü', 'Item menu'), { sm: true, popup: 'menu' })}</div>
      <h2 class="t-h3">${t('Sepet toplamı tek yuvarlama', 'Single rounding for cart total')}</h2>
      <p class="t-ui tx-2">${t('İndirim ve KDV üç yerde farklı sırayla yuvarlanıyor; toplam bazen 1 kuruş sapıyor. Yuvarlama tek yere toplanacak.', 'Discount and VAT are rounded in a different order in three places; the total is sometimes one cent off. Rounding moves to one place.')}</p>
      <div class="col gap-1"><div class="row"><span class="label">${t('Kabul ölçütleri', 'Acceptance criteria')}</span><span class="t-meta tx-2 ml-auto">2/5</span></div>
        ${crit.map(([on, x]) => `<button type="button" class="crit" role="checkbox" aria-checked="${on}"><span class="check" aria-hidden="true" ${on ? 'style="background:var(--ember);border-color:var(--ember)"' : ''}>${on ? ic('check', 'xs') : ''}</span><span class="${on ? 'tx-2' : ''}">${x}</span></button>`).join('')}</div>
      <div class="col gap-1"><span class="label">${t('Atama · kullanılan değerler', 'Assignment · values in use')}</span>
        <div class="asg">${F.select(t('Araç', 'Tool'), 'Claude Code', { hideLabel: true })}${F.select(t('Hesap', 'Account'), c.accName, { hideLabel: true })}${F.select(t('Model', 'Model'), `${c.model} <span class="tx-3">· ${t('hesap varsayılanı', 'account default')}</span>`, { hideLabel: true })}${F.select(t('Efor', 'Effort'), t('yüksek', 'high'), { hideLabel: true })}</div>
        ${F.select(t('Kip', 'Mode'), t('Düzenlemeleri onayla', 'Ask before edits'), { hideLabel: true })}</div>
      <div class="row t-ui" style="gap:10px"><span class="av sm ${c.c}" aria-hidden="true">${c.ini}</span><div class="col"><span class="w-med">${c.name}</span><span class="t-meta tx-2">${t('Çalışıyor · 12 dk', 'Running · 12 min')}</span></div><span class="grow"></span>${btn(t('Sohbete git', 'Go to chat'), { sm: true, kbd: '⌘1' })}</div>
      <div class="row t-meta tx-2">${ic('link', 'xs')}<span>${t('Bunu bekleyen: p4c7wz İndirim kodu olayları', 'Blocking: p4c7wz Discount code events')}</span></div>
      ${o.give !== false ? `<div class="row wrap">${btn(t('Başka ajana da ver', 'Also give to another agent'), { kbd: '⌘↵' })}${btn(t('İncelemeye gönder', 'Send to review'), { kind: 'ghost' })}</div>` : ''}
    </div></aside>`;
  }

  function bar(o = {}) {
    return {
      title: t('Projeler', 'Projects'),
      meta: o.meta !== undefined ? o.meta : t('kumbara · 9 madde · 2 çalışıyor · 1 incelemende', 'kumbara · 9 items · 2 running · 1 to review'),
      right: `${F.seg(t('Görünüm', 'View'), [['list', t('Liste', 'List'), 'list'], ['board', t('Pano', 'Board'), 'board'], ['plan', t('Plan', 'Plan'), 'calendar']], 'list')}
        ${btn(t('Süz', 'Filter'), { sm: true, icon: 'filter' })}${btn(t('Yeni madde', 'New item'), { sm: true, icon: 'plus', kbd: '⌥⌘N' })}`,
    };
  }

  function page(o = {}) {
    return F.win({
      rail: { active: 'projeler', current: 'odeme' }, titlebar: { bell: 2 },
      bar: bar(o),
      body: `<div class="pj">${tree(o)}<section class="pj-main" aria-label="${t('Maddeler', 'Items')}">${o.banner || ''}${o.main || table(ITEMS(), 'k3x9pa')}</section>${o.det !== undefined ? o.det : detail()}</div>`,
    });
  }

  function empty() {
    return F.win({
      rail: { active: 'projeler', current: 'odeme' }, titlebar: {},
      bar: bar({ meta: t('belge-sitesi · madde yok', 'belge-sitesi · no items') }),
      body: F.empty({
        icon: 'board', title: t('Bu projede iş maddesi yok', 'No work items in this project'),
        text: t('Maddeler projenin .faustian/project klasöründe düz dosyalardır; ajanlar ve CLI de okur. Bir madde ekle ya da bir plan belgesinden maddeleri çıkart.', 'Items are plain files in the project\'s .faustian/project folder; agents and the CLI read them too. Add an item or extract items from a plan document.'),
        acts: `${btn(t('Madde ekle', 'Add item'), { kind: 'primary', kbd: '⌥⌘N' })}${btn(t('Plandan maddeler çıkart', 'Extract items from a plan'))}`,
        extra: `<p class="t-meta tx-2 mono" style="margin-top:8px">faustian project item add "…"</p>`,
      }),
    });
  }

  function loading() {
    return page({ meta: t('Maddeler okunuyor…', 'Reading items…'), main: F.loadingBlock(t('Maddeler yükleniyor', 'Loading items')), det: `<aside class="pj-det" aria-label="${t('Madde ayrıntısı', 'Item details')}" aria-busy="true">${F.loadingBlock(t('Ayrıntı yükleniyor', 'Loading details'))}</aside>` });
  }

  function error() {
    const banner = `<div class="banner err" role="alert">${ic('alert', 'sm')}<span><b>${t('1 madde okunamadı.', '1 item could not be read.')}</b> ${t('Gizlenmedi; aşağıda hatasıyla duruyor. Ötekiler etkilenmedi.', 'It is not hidden; it is listed below with its error. Others are unaffected.')}</span></div>
      <div class="errbox" style="margin:12px 16px 0">${ic('file')}<div class="col gap-1"><b>items/h9e4ld.md · ${t('satır 7', 'line 7')}</b><span class="t-ui">${t('Bilinmeyen durum "review". Geçerli olanlar: todo, running, toReview, done, accepted, reopened, dropped.', 'Unknown status "review". Valid values: todo, running, toReview, done, accepted, reopened, dropped.')}</span>
        <code class="mono" style="font-size:12px;margin-top:4px;color:var(--tx-1)">status: review</code>
        <div class="row" style="margin-top:6px">${btn(t('"toReview" olarak düzelt', 'Fix as "toReview"'), { sm: true, kind: 'primary' })}${btn(t('Dosyayı aç', 'Open file'), { sm: true })}${btn(t('Değişiklik geçmişi', 'Change history'), { sm: true, kind: 'ghost' })}</div></div></div>`;
    return page({ meta: t('kumbara · 9 madde · 1 okunamadı', 'kumbara · 9 items · 1 unreadable'), banner, main: table(ITEMS().map(it => (it.id === 'h9e4ld' ? { ...it, s: 'bad' } : it)), 'k3x9pa') });
  }

  function many() {
    const st8 = ['running', 'todo', 'toReview', 'done', 'accepted', 'todo', 'reopened', 'running', 'dropped', 'todo'];
    const groups = [t('Ödeme yenileme', 'Checkout rework'), t('Erişilebilirlik', 'Accessibility'), t('Sürüm 2.4', 'Release 2.4'), t('Harita', 'Map'), t('Belgeler', 'Docs')];
    const chats = D.CHATS.concat(D.MANY);
    const items = [];
    for (let i = 0; i < 48; i++) {
      const c = chats[i % chats.length];
      const s = st8[i % st8.length];
      const it = { id: ((i * 7919 + 1100003) * 31).toString(36).slice(-6), title: c.name, s, who: s === 'todo' || s === 'dropped' ? null : c.id, acc: [s === 'done' || s === 'accepted' ? 3 : i % 3, 3], pr: s === 'toReview' || s === 'done' || s === 'accepted' ? '#' + (150 + i) : null, deps: i % 7 === 0 ? 1 : 0 };
      if (i % 10 === 0) it.grp = groups[i / 10];
      items.push(it);
    }
    // MANY sohbetlerini de D.chat bulsun diye yerel arama
    const orig = D.chat;
    D.chat = id => orig(id) || D.MANY.find(m => m.id === id);
    const html = page({ meta: t('kumbara · 148 madde · 31 çalışıyor · 9 incelemende · 48 gösteriliyor', 'kumbara · 148 items · 31 running · 9 to review · 48 shown'), n: 148, main: `<div style="overflow:hidden;min-height:0;flex:1">${table(items, items[0].id)}</div>`, det: '' });
    D.chat = orig;
    return html.replace('grid-template-columns: 232px minmax(0, 1fr) 392px', '');
  }

  /** seocgl + 3ihw46: the phases and an item with sub-items say how many of them are done; the item
   *  sent to review closed its chat by itself, and its detail offers Sürdür beside the mark. */
  const PROG = () => {
    const by = Object.fromEntries(ITEMS().map(it => [it.id, it]));
    return [
      { ...by.k3x9pa, gp: [0, 4] }, { ...by.v8m2qe, closed: true }, by.p4c7wz, by.g1h6tn,
      { ...by.r5d2kf, gp: [1, 2] }, by.m7q3sb, by.z2w8yh,
      { ...by.b6n1ux, gp: [0, 2], acc: [0, 2], kids: [1, 3] },
      { id: 'c4t7rv', title: t('Rust araç zincirini yükselt', 'Upgrade the Rust toolchain'), s: 'accepted', who: 'bagimlilik', acc: [2, 2], pr: '#207', deps: 0 },
      { id: 'n2f8kd', title: t('npm paketlerini yükselt', 'Upgrade the npm packages'), s: 'running', who: 'bagimlilik', acc: [1, 3], pr: null, deps: 0 },
      { id: 'y6j3wq', title: t('CI imajını yükselt', 'Upgrade the CI image'), s: 'todo', who: null, acc: [0, 2], pr: null, deps: 1 },
      by.h9e4ld,
    ];
  };

  function detailClosed() {
    const c = D.chat('test');
    const crit = [t('Düşüşün nedeni bulundu', 'The cause of the failure is found'), t('Test 50 koşuda yeşil', 'The test is green in 50 runs'), t('Bekleme süresi yok', 'No sleeps in the test')];
    return `<aside class="pj-det" aria-label="${t('Madde ayrıntısı', 'Item details')}"><div class="in">
      <div class="row"><span class="mono t-meta tx-2">v8m2qe</span>${stp('toReview')}<span class="grow"></span>${ib('external', t('Madde dosyasını aç', 'Open item file'), { sm: true })}${ib('more', t('Madde menüsü', 'Item menu'), { sm: true, popup: 'menu' })}</div>
      <h2 class="t-h3">${t('Ödeme testi ara sıra düşüyor', 'Payment test fails now and then')}</h2>
      <div class="col gap-1"><div class="row"><span class="label">${t('Kabul ölçütleri', 'Acceptance criteria')}</span><span class="t-meta tx-2 ml-auto">3/3</span></div>
        ${crit.map(x => `<button type="button" class="crit" role="checkbox" aria-checked="true"><span class="check" aria-hidden="true" style="background:var(--ember);border-color:var(--ember)">${ic('check', 'xs')}</span><span class="tx-2">${x}</span></button>`).join('')}</div>
      <div class="row t-ui" style="gap:10px"><span class="av sm ${c.c}" aria-hidden="true">${c.ini}</span><div class="col" style="min-width:0"><span class="w-med ell">${c.name}</span><span class="t-meta tx-2 row" style="gap:6px">${t('Bu maddede çalıştı', 'Worked on this item')}${closedMark(true)}</span></div><span class="grow"></span>${btn(t('Sürdür', 'Resume'), { sm: true, attrs: { title: t('İşi bitince kapanan sohbeti kaldığı yerden aç', 'Open the chat that closed when the work was done, where it left off') } })}</div>
      <div class="row t-meta tx-2">${ic('pr', 'xs')}<span>#209</span></div>
      <div class="row wrap">${btn(t('Kabul et', 'Accept'), { kind: 'primary' })}${btn(t('Yeniden aç', 'Reopen'))}</div>
    </div></aside>`;
  }

  function progress(dar) {
    const html = page({ meta: t('kumbara · 12 madde · 2 çalışıyor · 1 incelemende', 'kumbara · 12 items · 2 running · 1 to review'), n: 12, main: table(PROG(), 'v8m2qe'), det: detailClosed() });
    return dar ? html.replace('<div class="pj">', '<div class="pj dar">') : html;
  }

  F.screen({
    id: 'projeler', no: '11', title: ['Projeler', 'Projects'], css: css + `\n.pj.wide { grid-template-columns: 232px minmax(0, 1fr); }`,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok', 'ilerleme', 'ilerlemeDar'],
    extra: { ilerleme: ['Alt madde ilerlemesi · kapanan sohbet', 'Sub-item progress · closed chat'], ilerlemeDar: ['Alt madde ilerlemesi · kapanan sohbet · dar', 'Sub-item progress · closed chat · narrow'] },
    render: s => {
      if (s === 'cok') return many().replace('<div class="pj">', '<div class="pj wide">');
      return ({ normal: () => page(), bos: empty, yukleniyor: loading, hata: error, ilerleme: () => progress(false), ilerlemeDar: () => progress(true) })[s]();
    },
  });
})();
