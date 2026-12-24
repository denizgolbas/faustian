/* 08 · İnceleme: bütün ajanların değişiklikleri tek akışta. Parça başına Y kabul · N ret · S sor; ajanın gerekçesi yanında.
   mnn733 (plan/13): kısmen yeniden yazılmış bir düzenleme geri alınınca eski satır sonraki ajanın satırının yanında
   yeniden belirir; arayüz bunu ret anında önizlemeyle söyler. Zincirleme geri alma asla varsayılan değil. */
(function () {
  const { t, ic, k, btn, ib, st, av, D } = F;
  const A = id => D.chat(id);
  const INV = () => ({ id: 'fatura', c: 'c3', ini: 'FT', name: t('Fatura', 'Invoice'), toolName: 'Codex', toolMark: 'CX', state: 'done' });

  // diff satırı
  const dl = (n, sign, code, cls = '') => `<div class="l ${cls}"><span class="n">${n}</span><span class="s">${sign}</span><span>${code}</span></div>`;

  /** Parça kartı. o: {a, file, range, plus, minus, why, lines, state:'pending'|'accepted'|'rejected'|'warn'|'stale', focus, idx} */
  function hunk(o) {
    const a = o.a;
    const head = `<div class="hk-h">${av(a, 'xs')}<b class="nowrap">${a.name}</b><span class="mono tx-2 ell">${o.file}</span><span class="tx-2 t-meta nowrap">${o.range}</span><span class="mono t-meta ink-ok">+${o.plus}</span><span class="mono t-meta ink-err">−${o.minus}</span><span class="ml-auto row" style="gap:6px">${o.badge || ''}<span class="t-meta tx-2 nowrap">${o.idx}</span></span></div>`;
    if (o.state === 'accepted' || o.state === 'rejected') {
      const ok = o.state === 'accepted';
      return `<article class="hk done" aria-label="${t('Parça', 'Hunk')} ${o.idx}: ${ok ? t('kabul edildi', 'accepted') : t('reddedildi', 'rejected')}"><div class="hk-h">${ic(ok ? 'check' : 'x', `sm ${ok ? 'ink-ok' : 'ink-err'}`)}<b class="nowrap">${ok ? t('Kabul edildi', 'Accepted') : t('Reddedildi', 'Rejected')}</b>${av(a, 'xs')}<span class="tx-2 nowrap">${a.name}</span><span class="mono tx-2 ell">${o.file}</span><span class="mono t-meta ink-ok">+${o.plus}</span><span class="mono t-meta ink-err">−${o.minus}</span><span class="ml-auto">${btn(t('Geri al', 'Undo'), { sm: true, kind: 'ghost', kbd: '⌘Z' })}</span></div></article>`;
    }
    const why = `<div class="hk-why"><span class="label">${t('Ajanın gerekçesi', 'Agent\'s reason')}</span><p>${o.why}</p></div>`;
    const diff = `<div class="mini-diff hk-diff">${o.lines}</div>`;
    let acts = `${btn(t('Kabul', 'Accept'), { kind: 'primary', sm: true, kbd: 'Y' })}${btn(t('Ret', 'Reject'), { sm: true, kbd: 'N' })}${btn(t('Sor', 'Ask'), { sm: true, kbd: 'S' })}<span class="grow"></span>${btn(t('Kodda aç', 'Open in Code'), { sm: true, kind: 'ghost', kbd: 'O' })}`;
    let extra = '';
    if (o.state === 'warn') {
      extra = `<div class="hk-warn" role="alert">
        <div class="row">${ic('alert', 'sm ink-halt')}<b>${t('Bu parçayı reddedersen eski satır geri gelir ama yalnız değil', 'If you reject this hunk the old line comes back, but not alone')}</b></div>
        <p class="tx-2">${t('Fatura (Codex) bu satırın bir kısmını sonradan yeniden yazdı. Ret, Ödeme akışı\'nın sildiği satırı geri getirir; Fatura\'nın satırı yerinde kalır. Sonuç:', 'Invoice (Codex) later rewrote part of this line. Rejecting restores the line Checkout flow deleted; Invoice\'s line stays where it is. Result:')}</p>
        <div class="mini-diff">${dl(20, ' ', `  <span class="k">const</span> toplam = Math.<span class="fn">round</span>(ara * (<span class="nu">1</span> − oran) * <span class="nu">100</span>) / <span class="nu">100</span>;`, 'add')}${dl(21, ' ', `  <span class="k">const</span> kdv = <span class="fn">paraYuvarla</span>(toplam * KDV_ORANI);`)}</div>
        <div class="row wrap">${btn(t('Yine de reddet', 'Reject anyway'), { sm: true, kind: 'primary', kbd: '↵' })}${btn(t('Fatura\'nın satırını da geri al', 'Also undo Invoice\'s line'), { sm: true, sr: t('(zincirleme; varsayılan değil)', '(cascade; not the default)') })}${btn(t('Vazgeç', 'Cancel'), { sm: true, kind: 'ghost', kbd: 'Esc' })}<span class="t-meta tx-2 ml-auto">${t('Zincirleme geri alınanlar sonra tek tek listelenir.', 'Anything undone in a cascade is listed afterwards.')}</span></div>
      </div>`;
      acts = '';
    }
    if (o.state === 'stale') {
      extra = `<div class="hk-stale" role="alert"><div class="row">${ic('alert', 'sm ink-err')}<b>${t('Bu parça artık uygulanamıyor', 'This hunk no longer applies')}</b></div>
        <p class="tx-2">${t('Dosya sen karar vermeden önce değişti (git pull, 3 dk önce). Ajanın satırları hâlâ burada; kaybolmadı.', 'The file changed before you decided (git pull, 3 min ago). The agent\'s lines are still here; nothing is lost.')}</p>
        <div class="row wrap">${btn(t('Ajana yeniden uygulat', 'Ask the agent to reapply'), { sm: true, kind: 'primary', kbd: 'R' })}${btn(t('Üç yönlü birleştir', 'Three-way merge'), { sm: true, kbd: 'M' })}${btn(t('Reddet', 'Reject'), { sm: true, kind: 'ghost', kbd: 'N' })}</div></div>`;
      acts = '';
    }
    return `<article class="hk ${o.focus ? 'is-focus' : ''} ${o.state === 'stale' ? 'stale' : ''} ${a.c}" tabindex="0" aria-label="${t('Parça', 'Hunk')} ${o.idx}: ${F.esc(F.stripTags(a.name))}, ${o.file}">
      ${head}<div class="hk-b">${diff}${why}</div>${extra}${acts ? `<div class="hk-a">${acts}</div>` : ''}</article>`;
  }

  const L1 = () => dl(20, '−', `  <span class="k">const</span> toplam = Math.<span class="fn">round</span>(ara * (<span class="nu">1</span> − oran) * <span class="nu">100</span>) / <span class="nu">100</span>;`, 'del')
    + dl(20, '+', `  <span class="k">const</span> toplam = <span class="fn">paraYuvarla</span>(ara * (<span class="nu">1</span> − oran));`, 'add')
    + dl(21, '+', `  <span class="k">if</span> (kod) olay.<span class="fn">yay</span>(<span class="s">'indirim'</span>, { kod, toplam });`, 'add');
  const L2 = () => dl(12, '−', `  <span class="k">await</span> <span class="fn">bekle</span>(<span class="nu">30_000</span>);`, 'del')
    + dl(12, '+', `  saat.<span class="fn">ilerlet</span>(<span class="nu">30_000</span>);`, 'add')
    + dl(13, '+', `  <span class="k">await</span> saat.<span class="fn">bitir</span>();`, 'add');
  const L3 = () => dl(41, '−', `  &lt;<span class="ty">input</span> placeholder=<span class="s">"Kart no"</span> /&gt;`, 'del')
    + dl(41, '+', `  &lt;<span class="ty">label</span> htmlFor=<span class="s">"kart"</span>&gt;{<span class="fn">t</span>(<span class="s">'kart.no'</span>)}&lt;/<span class="ty">label</span>&gt;`, 'add')
    + dl(42, '+', `  &lt;<span class="ty">input</span> id=<span class="s">"kart"</span> autoComplete=<span class="s">"cc-number"</span> /&gt;`, 'add');

  /* ---- sol liste: ajana göre ---- */
  function side(groups, o = {}) {
    return `<aside class="rv-side" aria-label="${t('Ajanlar ve dosyalar', 'Agents and files')}">
      <div class="rv-prog"><div class="row t-meta"><span class="grow">${o.prog || t('14 parçadan 3\'ü karara bağlandı', '3 of 14 hunks decided')}</span><span class="num tx-2">${o.pct || F.pct(21)}</span></div><span class="progress"><i style="width:${o.w || '21%'}"></i></span></div>
      ${groups.map(g => `<section class="rv-g ${g.a.c}" aria-label="${F.esc(F.stripTags(g.a.name))}">
        <div class="rv-gh">${av(g.a, 'sm')}<span class="col grow" style="min-width:0"><b class="ell">${g.a.name}</b><span class="t-meta tx-2 nowrap">${g.meta}</span></span>${btn(t('Hepsini kabul', 'Accept all'), { sm: true, kbd: '⌥⇧Y', sr: `, ${F.stripTags(g.a.name)}` })}</div>
        <ul class="col">${g.files.map(([f, p, m, s, sel]) => `<li><button type="button" class="list-row rv-f" ${sel ? 'aria-current="true"' : ''}>${s === 'ok' ? ic('check', 'xs ink-ok') : s === 'err' ? ic('alert', 'xs ink-err') : s === 'warn' ? ic('alert', 'xs ink-halt') : '<span class="dot wait" aria-hidden="true"></span>'}<span class="mono ell grow">${f}</span><span class="mono t-meta ink-ok">+${p}</span><span class="mono t-meta ink-err">−${m}</span>${s === 'ok' ? `<span class="sr-only">, ${t('kabul edildi', 'accepted')}</span>` : s === 'err' ? `<span class="sr-only">, ${t('uygulanamıyor', 'does not apply')}</span>` : `<span class="sr-only">, ${t('bekliyor', 'pending')}</span>`}</button></li>`).join('')}</ul>
      </section>`).join('')}
    </aside>`;
  }
  const GROUPS = () => [
    { a: A('odeme'), meta: t('3 dosya · 6 parça', '3 files · 6 hunks'), files: [['sepet/sepet.ts', 3, 1, 'wait', true], ['para/yuvarla.ts', 18, 2, 'ok'], ['sepet/olay.ts', 4, 0, 'wait']] },
    { a: A('test'), meta: t('1 dosya · 2 parça', '1 file · 2 hunks'), files: [['api/odeme.test.ts', 4, 4, 'wait']] },
    { a: A('erisim'), meta: t('3 dosya · 6 parça', '3 files · 6 hunks'), files: [['form/OdemeFormu.tsx', 24, 11, 'wait'], ['tema/renkler.ts', 2, 2, 'ok'], ['form/odak.test.tsx', 38, 0, 'ok']] },
  ];

  function bar(o = {}) {
    return {
      title: t('İnceleme', 'Review'),
      meta: o.meta !== undefined ? o.meta : t('3 ajan · 7 dosya · 14 parça', '3 agents · 7 files · 14 hunks'),
      right: `${F.seg(t('Süz', 'Filter'), [['wait', t('Bekleyen', 'Pending')], ['all', t('Tümü', 'All')], ['done', t('Karara bağlanan', 'Decided')]], 'wait')}
        ${F.seg(t('Grupla', 'Group by'), [['agent', t('Ajana göre', 'By agent')], ['file', t('Dosyaya göre', 'By file')]], 'agent')}
        ${btn(t('Hepsini kabul et', 'Accept everything'), { sm: true, kbd: '⌘⇧↵' })}`,
    };
  }

  const keyline = () => `<div class="rv-keys" aria-hidden="true">${[['J', t('sonraki', 'next')], ['K', t('önceki', 'previous')], ['Y', t('kabul', 'accept')], ['N', t('ret', 'reject')], ['S', t('sor', 'ask')], ['⇧Y', t('dosyanın hepsi', 'whole file')], ['O', t('Kodda aç', 'open in Code')], ['⌘Z', t('kararı geri al', 'undo decision')]].map(([x, l]) => `<span class="row" style="gap:4px">${k(x)}${l}</span>`).join('')}</div>`;

  function frame(sideHtml, stream, o = {}) {
    return F.win({
      rail: Object.assign({ active: 'inceleme', current: 'odeme' }, o.rail || {}), titlebar: { bell: o.bell || 2 }, bar: bar(o.bar),
      body: `<div class="rv">${sideHtml}<section class="rv-stream" aria-label="${t('Parçalar', 'Hunks')}">${o.banner || ''}<div class="rv-list">${stream}</div>${keyline()}</section></div>`,
    });
  }

  function normal() {
    const a = A('odeme'), b = A('test'), c = A('erisim');
    return frame(side(GROUPS()), [
      hunk({ a, file: 'sepet/sepet.ts', range: t('satır 20–21', 'lines 20–21'), plus: 2, minus: 1, idx: '1/14', focus: true, lines: L1(), why: t('Yuvarlama üç yerde farklı sırayla yapılıyordu; 1 kuruşluk sapma buradan. İndirim olayı artık toplamı da taşıyor, fatura onu kullanacak.', 'Rounding happened in three places in different orders; that caused the one-cent drift. The discount event now carries the total so the invoice can use it.') }),
      hunk({ a: b, file: 'api/odeme.test.ts', range: t('satır 12–13', 'lines 12–13'), plus: 2, minus: 1, idx: '2/14', lines: L2(), why: t('Test gerçekten 30 sn bekliyordu; CI\'da 20 sn sınırına takılıyordu. Sahte saati ilerletiyorum.', 'The test really waited 30 s and hit the 20 s CI limit. I advance the fake clock instead.') }),
      hunk({ a: c, file: 'tema/renkler.ts', range: t('satır 8', 'line 8'), plus: 2, minus: 2, idx: '3/14', state: 'accepted' }),
      hunk({ a: c, file: 'form/OdemeFormu.tsx', range: t('satır 41–42', 'lines 41–42'), plus: 2, minus: 1, idx: '4/14', lines: L3(), why: t('Alanın etiketi yoktu; ekran okuyucu "metin alanı" diyordu. Görünür etiket ve otomatik doldurma ekledim.', 'The field had no label; screen readers said "edit text". Added a visible label and autofill.') }),
    ].join(''));
  }

  function warn() {
    const a = A('odeme');
    return frame(side(GROUPS()), [
      hunk({ a, file: 'sepet/sepet.ts', range: t('satır 20', 'line 20'), plus: 1, minus: 1, idx: '1/14', focus: true, state: 'warn', badge: `<span class="tag halt">${t('sonradan yeniden yazıldı', 'later rewritten')}</span>`, lines: dl(20, '−', `  <span class="k">const</span> toplam = Math.<span class="fn">round</span>(ara * (<span class="nu">1</span> − oran) * <span class="nu">100</span>) / <span class="nu">100</span>;`, 'del') + dl(20, '+', `  <span class="k">const</span> toplam = <span class="fn">paraYuvarla</span>(ara * (<span class="nu">1</span> − oran));`, 'add'), why: t('Yuvarlama tek yerde olsun.', 'Rounding in one place.') }),
      hunk({ a: INV(), file: 'sepet/sepet.ts', range: t('satır 21', 'line 21'), plus: 1, minus: 0, idx: '2/14', lines: dl(21, '+', `  <span class="k">const</span> kdv = <span class="fn">paraYuvarla</span>(toplam * KDV_ORANI);`, 'add'), why: t('KDV, yuvarlanmış toplamdan hesaplanmalı.', 'VAT must be computed from the rounded total.') }),
    ].join(''));
  }

  function empty() {
    return F.win({
      rail: { active: 'inceleme', counts: { bekleyenler: 0, inceleme: 0 } }, titlebar: {}, bar: bar({ meta: t('Bekleyen değişiklik yok', 'No pending changes') }),
      body: F.empty({
        icon: 'checks', tone: 'ok', title: t('İncelenecek bir şey yok', 'Nothing to review'),
        text: t('Ajanların bütün değişiklikleri karara bağlandı. Yeni bir değişiklik gelince burada ve Bekleyenler\'de görünür.', 'Every agent change has been decided. New changes appear here and in Waiting on you.'),
        acts: `${btn(t('Karara bağlananları göster', 'Show decided changes'))}${btn(t('Ajanlara dön', 'Back to agents'), { kind: 'ghost', kbd: '⌃⌘2' })}`,
        extra: `<div class="col gap-1" style="margin-top:18px;width:420px;text-align:left"><div class="label">${t('Bugün', 'Today')}</div>
          ${[[A('erisim'), t('3 dosya kabul edildi', '3 files accepted'), '14:02'], [A('test'), t('1 parça reddedildi', '1 hunk rejected'), '13:40']].map(([a, x, tm]) => `<div class="list-row card">${av(a, 'xs')}<span class="w-med">${a.name}</span><span class="tx-2">· ${x}</span><span class="ml-auto t-meta tx-2 num">${tm}</span></div>`).join('')}</div>`,
      }),
    });
  }

  function loading() {
    const sk = `<aside class="rv-side" aria-label="${t('Ajanlar ve dosyalar', 'Agents and files')}" aria-busy="true">${F.loadingBlock(t('Değişiklikler yükleniyor', 'Loading changes'))}</aside>`;
    const card = `<div class="hk" aria-hidden="true"><div class="hk-h">${F.skel('22%')}</div><div class="hk-b" style="display:block;padding:12px">${F.skel('100%', 'blk')}</div></div>`;
    return frame(sk, `<div role="status" class="banner info" style="border-radius:var(--r-md)">${ic('refresh', 'sm')}<span>${t('Hub\'daki inceleme defterinden 14 parça okunuyor…', 'Reading 14 hunks from the review ledger in the hub…')}</span></div>${card}${card}${card}`, { bar: { meta: t('Yükleniyor…', 'Loading…') } });
  }

  function error() {
    const a = A('odeme'), b = A('test');
    const groups = GROUPS(); groups[0].files[0][3] = 'err';
    return frame(side(groups), [
      hunk({ a, file: 'sepet/sepet.ts', range: t('satır 20–21', 'lines 20–21'), plus: 2, minus: 1, idx: '1/14', focus: true, state: 'stale', badge: `<span class="tag err">${t('uygulanamıyor', 'does not apply')}</span>`, lines: L1(), why: t('Yuvarlama tek yerde olsun; indirim olayı toplamı taşısın.', 'Rounding in one place; the discount event carries the total.') }),
      hunk({ a: b, file: 'api/odeme.test.ts', range: t('satır 12–13', 'lines 12–13'), plus: 2, minus: 1, idx: '2/14', lines: L2(), why: t('Sahte saati ilerletiyorum.', 'Advancing the fake clock instead.') }),
    ].join(''), { banner: `<div class="banner err" role="alert" style="border-radius:var(--r-md)">${ic('alert', 'sm')}<span><b>${t('1 parça artık uygulanamıyor.', '1 hunk no longer applies.')}</b> ${t('Ötekiler etkilenmedi; karar vermeye devam edebilirsin.', 'The others are unaffected; you can keep deciding.')}</span></div>` });
  }

  function many() {
    const names = [A('odeme'), A('test'), A('erisim'), A('harita'), A('belge'), A('bagimlilik')];
    const files = [
      ['sepet/sepet.ts', 3, 1], ['para/yuvarla.ts', 18, 2], ['para/kur.ts', 40, 0], ['fatura/fatura.ts', 31, 12], ['fatura/pdf.ts', 88, 0], ['form/OdemeFormu.tsx', 24, 11], ['form/odak.test.tsx', 38, 0],
    ];
    const groups = names.map((a, i) => ({ a, meta: t(`${7 - i} dosya · ${16 - 2 * i} parça`, `${7 - i} files · ${16 - 2 * i} hunks`), files: files.slice(0, i === 0 ? 4 : 2).map((f, j) => [f[0], f[1], f[2], j % 3 === 2 ? 'ok' : 'wait', i === 0 && j === 0]) }));
    const compact = (a, f, p, m, idx, why) => `<article class="hk compact ${a.c}" tabindex="0" aria-label="${t('Parça', 'Hunk')} ${idx}: ${F.esc(F.stripTags(a.name))}, ${f}"><div class="hk-h">${av(a, 'xs')}<b class="nowrap">${a.name}</b><span class="mono tx-2 ell">${f}</span><span class="mono t-meta ink-ok">+${p}</span><span class="mono t-meta ink-err">−${m}</span><span class="tx-2 t-meta ell grow">${why}</span><span class="row" style="gap:4px">${btn(t('Kabul', 'Accept'), { sm: true, kbd: 'Y' })}${btn(t('Ret', 'Reject'), { sm: true, kind: 'ghost', kbd: 'N' })}</span><span class="t-meta tx-2 nowrap">${idx}</span></div></article>`;
    const why = [t('yuvarlama tek yerde', 'rounding in one place'), t('sahte saat ilerliyor', 'advance fake clock'), t('etiket ve otomatik doldurma', 'label and autofill'), t('işaret anahtarı kimlikten', 'marker key from id'), t('API örnekleri güncel', 'API samples updated'), t('kırılan sürüm düzeltildi', 'fixed breaking version')];
    const stream = hunk({ a: names[0], file: 'sepet/sepet.ts', range: t('satır 20–21', 'lines 20–21'), plus: 2, minus: 1, idx: '13/96', focus: true, lines: L1(), why: t('Yuvarlama üç yerde farklı sırayla yapılıyordu; 1 kuruşluk sapma buradan.', 'Rounding happened in three places in different orders; that caused the one-cent drift.') })
      + Array.from({ length: 11 }, (_, i) => compact(names[(i + 1) % 6], files[i % 7][0], files[i % 7][1], files[i % 7][2], `${14 + i}/96`, why[(i + 1) % 6])).join('');
    return frame(side(groups, { prog: t('96 parçadan 12\'si karara bağlandı', '12 of 96 hunks decided'), pct: F.pct(13), w: '13%' }), stream, {
      bar: { meta: t('6 ajan · 40 dosya · 96 parça', '6 agents · 40 files · 96 hunks') }, bell: 9,
      rail: { chats: D.CHATS.concat(D.MANY), counts: { bekleyenler: 9, inceleme: 84 } },
    });
  }

  F.reviewHunk = hunk;

  F.screen({
    id: 'inceleme', no: '08', title: ['İnceleme', 'Review'],
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok', 'ret-uyarisi'],
    extra: { 'ret-uyarisi': ['Ret uyarısı (kısmen yeniden yazılmış)', 'Reject warning (partly rewritten)'] },
    css: `
      .rv { flex: 1; min-height: 0; display: grid; grid-template-columns: 300px minmax(0, 1fr); gap: var(--s2); padding: var(--s2); }
      .rv-side { background: var(--bg-2); border: 1px solid var(--line-1); border-radius: var(--r-lg); min-height: 0; overflow: hidden; display: flex; flex-direction: column; }
      .rv-prog { padding: 12px 14px; border-bottom: 1px solid var(--line-1); display: flex; flex-direction: column; gap: 8px; flex: none; }
      .rv-g { padding: 8px 8px 4px; border-bottom: 1px solid var(--line-1); }
      .rv-gh { display: flex; align-items: center; gap: 10px; padding: 4px 4px 6px; }
      .rv-f { min-height: 28px; gap: 8px; }
      .rv-f .mono { font-size: 11.5px; }
      .rv-stream { min-height: 0; display: flex; flex-direction: column; gap: var(--s2); overflow: hidden; }
      .rv-list { flex: 1; min-height: 0; overflow: hidden; display: flex; flex-direction: column; gap: var(--s2); }
      .hk { background: var(--bg-2); border: 1px solid var(--line-1); border-radius: var(--r-lg); flex: none; overflow: hidden; }
      .hk.is-focus { outline: 2px solid var(--focus); outline-offset: -2px; }
      .hk.stale { border-color: color-mix(in srgb, var(--err) 50%, transparent); }
      .hk-h { display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 12px; border-bottom: 1px solid var(--line-1); white-space: nowrap; min-width: 0; }
      .hk.done .hk-h, .hk.compact .hk-h { border-bottom: 0; }
      .hk.done { background: var(--bg-1); }
      .hk-h .mono { font-size: 11.5px; }
      .hk-b { display: grid; grid-template-columns: minmax(0, 1fr) 300px; gap: 12px; padding: 12px; }
      .hk-diff { min-width: 0; }
      .hk-why { display: flex; flex-direction: column; gap: 4px; padding: 8px 10px; border-left: 2px solid var(--c); background: var(--bg-1); border-radius: 0 var(--r-sm) var(--r-sm) 0; }
      .hk-why p { color: var(--tx-1); font-size: var(--t-ui); line-height: 19px; }
      .hk-a { display: flex; align-items: center; gap: 6px; padding: 0 12px 12px; }
      .hk-warn, .hk-stale { margin: 0 12px 12px; padding: 12px; border-radius: var(--r-md); display: flex; flex-direction: column; gap: 10px; }
      .hk-warn { background: var(--halt-soft); border: 1px solid color-mix(in srgb, var(--halt) 40%, transparent); }
      .hk-stale { background: var(--err-soft); border: 1px solid color-mix(in srgb, var(--err) 40%, transparent); }
      .rv-keys { display: flex; flex-wrap: wrap; gap: 6px 16px; padding: 8px 12px; border-radius: var(--r-md); background: var(--bg-2); border: 1px solid var(--line-1); font-size: var(--t-meta); color: var(--tx-2); flex: none; }
    `,
    render: s => ({ normal, bos: empty, yukleniyor: loading, hata: error, cok: many, 'ret-uyarisi': warn })[s](),
  });
})();
