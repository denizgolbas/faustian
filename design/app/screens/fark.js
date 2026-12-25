/* 09 · Fark: yan yana ya da satır içi, sözcük düzeyinde vurgu, parça gezinmesi (F7 / ⇧F7, VS Code ile aynı),
   boşluk anahtarı, yazarlı dosya başlığı. Çok büyük dosyada sınır, limit kaydındaki bir değerdir (plan/18). */
(function () {
  const { t, ic, k, btn, ib, st, av, D } = F;
  const A = id => D.chat(id);

  // yan yana satır: [sol no, sol işaret, sol kod, sol sınıf] [sağ ...]
  const cell = (n, s, code, cls) => `<div class="l ${cls || ''}"><span class="n">${n === null ? '' : n}</span><span class="s">${s || ''}</span><span>${code || ''}</span></div>`;
  const row = (L, R) => cell(L[0], L[1], L[2], (L[3] || '') + ' lft') + cell(...R);
  const same = (nl, nr, code) => row([nl, ' ', code], [nr, ' ', code]);
  const fold = (n, o = {}) => `<div class="fold" role="presentation"><button type="button" class="btn ghost sm">${ic('expand', 'xs')}<span>${t(`${n} değişmeyen satır`, `${n} unchanged lines`)}</span><span class="sr-only">${t('göster', 'show')}</span></button>${o.ctx ? `<span class="mono t-meta tx-2 ell">${o.ctx}</span>` : ''}</div>`;
  const wdel = x => `<span class="wd-del">${x}</span>`;
  const wadd = x => `<span class="wd-add">${x}</span>`;
  const hh = (txt, idx) => `<div class="hunk-h fhh" role="heading" aria-level="3"><span class="ell">${txt}</span><span class="ml-auto t-meta nowrap">${idx}</span></div>`;

  function sideBySide(o = {}) {
    const k1 = `<span class="k">const</span>`;
    return `<div class="fcols" aria-hidden="true"><span>${t('Önce', 'Before')} · <span class="mono">main</span></span><span>${t('Sonra', 'After')} · <span class="mono">ajan/odeme-akisi</span></span></div>
      <div class="diffgrid fgrid" role="group" aria-label="${t('Yan yana fark', 'Side-by-side diff')}: sepet/sepet.ts">
        ${fold(16, { ctx: 'import … indirimOrani()' })}
        ${hh('@@ -17,8 +17,10 @@ export function sepetToplami(sepet, kod?)', t('parça 1/3', 'hunk 1/3'))}
        ${same(17, 17, `<span class="k">export function</span> <span class="fn">sepetToplami</span>(sepet: <span class="ty">Sepet</span>, kod?: <span class="ty">string</span>) {`)}
        ${same(18, 18, `  ${k1} ara = sepet.kalemler.<span class="fn">reduce</span>((top, k) =&gt; top + <span class="fn">kalemTutari</span>(k), <span class="nu">0</span>);`)}
        ${same(19, 19, `  ${k1} oran = <span class="fn">indirimOrani</span>(kod);`)}
        ${row([20, '−', `  ${k1} toplam = ${wdel(`Math.<span class="fn">round</span>(`)}ara * (<span class="nu">1</span> − oran)${wdel(` * <span class="nu">100</span>) / <span class="nu">100</span>`)};`, 'del'], [20, '+', `  ${k1} toplam = ${wadd(`<span class="fn">paraYuvarla</span>(`)}ara * (<span class="nu">1</span> − oran)${wadd(')')};`, 'add'])}
        ${row([null, '', '', 'pad'], [21, '+', `  <span class="k">if</span> (kod) olay.<span class="fn">yay</span>(<span class="s">'indirim'</span>, { kod, toplam });`, 'add'])}
        ${row([21, '−', `  <span class="k">return</span> ${wdel('toplam')};`, 'del'], [22, '+', `  <span class="k">return</span> ${wadd('{ ara, toplam }')};`, 'add'])}
        ${same(22, 23, `}`)}
        ${fold(9)}
        ${hh('@@ -32,4 +34,5 @@ const KODLAR', t('parça 2/3', 'hunk 2/3'))}
        ${same(32, 34, `<span class="cm">// ${t('Kupon kodları büyük harfle saklanır.', 'Coupon codes are stored upper-case.')}</span>`)}
        ${row([33, '−', `${k1} KODLAR = <span class="k">new</span> <span class="ty">Map</span>&lt;<span class="ty">string</span>, ${wdel('<span class="ty">number</span>')}&gt;();`, 'del'], [35, '+', `${k1} KODLAR = <span class="k">new</span> <span class="ty">Map</span>&lt;<span class="ty">string</span>, ${wadd('<span class="ty">Kupon</span>')}&gt;();`, 'add'])}
        ${row([null, '', '', 'pad'], [36, '+', `<span class="k">type</span> <span class="ty">Kupon</span> = { oran: <span class="ty">number</span>; bitis: <span class="ty">Date</span> };`, 'add'])}
        ${same(34, 37, ``)}
        ${o.ws ? '' : `${hh('@@ -40,3 +43,3 @@', t('parça 3/3 · yalnız boşluk', 'hunk 3/3 · whitespace only'))}
        ${row([40, '−', `<span class="k">export</span> { sepetToplami,indirimOrani };`, 'del'], [43, '+', `<span class="k">export</span> { sepetToplami, indirimOrani };`, 'add'])}`}
        ${fold(48)}
      </div>`;
  }

  function inline() {
    const il = (a, b, s, code, cls = '') => `<div class="l ${cls}"><span class="n">${a === null ? '' : a}</span><span class="n">${b === null ? '' : b}</span><span class="s">${s}</span><span>${code}</span></div>`;
    const k1 = `<span class="k">const</span>`;
    return `<div class="iline" role="group" aria-label="${t('Satır içi fark', 'Inline diff')}: sepet/sepet.ts">
      ${fold(16, { ctx: 'import … indirimOrani()' })}
      ${hh('@@ -17,8 +17,10 @@ export function sepetToplami(sepet, kod?)', t('parça 1/3', 'hunk 1/3'))}
      ${il(17, 17, ' ', `<span class="k">export function</span> <span class="fn">sepetToplami</span>(sepet: <span class="ty">Sepet</span>, kod?: <span class="ty">string</span>) {`)}
      ${il(18, 18, ' ', `  ${k1} ara = sepet.kalemler.<span class="fn">reduce</span>((top, k) =&gt; top + <span class="fn">kalemTutari</span>(k), <span class="nu">0</span>);`)}
      ${il(19, 19, ' ', `  ${k1} oran = <span class="fn">indirimOrani</span>(kod);`)}
      ${il(20, null, '−', `  ${k1} toplam = ${wdel(`Math.<span class="fn">round</span>(`)}ara * (<span class="nu">1</span> − oran)${wdel(` * <span class="nu">100</span>) / <span class="nu">100</span>`)};`, 'del')}
      ${il(null, 20, '+', `  ${k1} toplam = ${wadd(`<span class="fn">paraYuvarla</span>(`)}ara * (<span class="nu">1</span> − oran)${wadd(')')};`, 'add')}
      ${il(null, 21, '+', `  <span class="k">if</span> (kod) olay.<span class="fn">yay</span>(<span class="s">'indirim'</span>, { kod, toplam });`, 'add')}
      ${il(21, null, '−', `  <span class="k">return</span> ${wdel('toplam')};`, 'del')}
      ${il(null, 22, '+', `  <span class="k">return</span> ${wadd('{ ara, toplam }')};`, 'add')}
      ${il(22, 23, ' ', '}')}
      ${fold(9)}
      ${hh('@@ -32,4 +34,5 @@ const KODLAR', t('parça 2/3', 'hunk 2/3'))}
      ${il(32, 34, ' ', `<span class="cm">// ${t('Kupon kodları büyük harfle saklanır.', 'Coupon codes are stored upper-case.')}</span>`)}
      ${il(33, null, '−', `${k1} KODLAR = <span class="k">new</span> <span class="ty">Map</span>&lt;<span class="ty">string</span>, ${wdel('<span class="ty">number</span>')}&gt;();`, 'del')}
      ${il(null, 35, '+', `${k1} KODLAR = <span class="k">new</span> <span class="ty">Map</span>&lt;<span class="ty">string</span>, ${wadd('<span class="ty">Kupon</span>')}&gt;();`, 'add')}
      ${il(null, 36, '+', `<span class="k">type</span> <span class="ty">Kupon</span> = { oran: <span class="ty">number</span>; bitis: <span class="ty">Date</span> };`, 'add')}
      ${fold(48)}
    </div>`;
  }

  /** Dosya başlığı: yol, yazar, sayılar, dosya kararı. */
  function fileHead(o = {}) {
    const a = o.a || A('odeme');
    return `<div class="fhead">${ic('file', 'sm tx-2')}<h2 class="mono t-ui nowrap">${o.path || 'src/sepet/sepet.ts'}</h2>
      ${o.plain ? '' : `<span class="row t-meta tx-2 nowrap" style="gap:6px">${av(a, 'xs')}<span>${t(`${F.stripTags(a.name)} yazdı`, `by ${F.stripTags(a.name)}`)} · ${t('4. tur · 3 dk önce', 'turn 4 · 3 min ago')}</span></span>`}
      ${o.counts !== false ? `<span class="mono t-meta ink-ok">+${o.plus || 6}</span><span class="mono t-meta ink-err">−${o.minus || 4}</span>` : ''}
      <span class="ml-auto row" style="gap:6px">${o.acts !== undefined ? o.acts : `${btn(t('Dosyanın hepsini kabul', 'Accept whole file'), { sm: true, kbd: '⇧Y' })}${btn(t('Kodda aç', 'Open in Code'), { sm: true, kind: 'ghost', kbd: 'O' })}`}</span></div>`;
  }

  function bar(o = {}) {
    return {
      title: t('Fark', 'Diff'),
      meta: o.meta !== undefined ? o.meta : `sepet/sepet.ts · main ↔ ajan/odeme-akisi`,
      right: `${F.seg(t('Görünüm', 'View'), [['side', t('Yan yana', 'Side by side'), 'split'], ['inline', t('Satır içi', 'Inline'), 'list']], o.mode || 'side')}
        <span class="row" style="gap:6px">${F.toggle(t('Boşlukları yok say', 'Ignore whitespace'), !!o.ws)}<span class="t-meta tx-2 nowrap" aria-hidden="true">${t('Boşlukları yok say', 'Ignore whitespace')}</span></span>
        <span class="sep"></span>
        <span class="t-meta tx-2 nowrap">${o.nav || t('Parça 1 / 3', 'Hunk 1 / 3')}</span>${ib('chev-u', t('Önceki parça', 'Previous hunk'), { sm: true, kbd: '⇧F7' })}${ib('chev-d', t('Sonraki parça', 'Next hunk'), { sm: true, kbd: 'F7' })}`,
    };
  }

  function frame(inner, o = {}) {
    return F.win({
      rail: Object.assign({ active: 'inceleme', current: 'odeme' }, o.rail || {}), titlebar: { bell: o.bell || 2 }, bar: bar(o.bar),
      body: `<div class="fwrap"><section class="pane fpane" aria-label="${t('Fark', 'Diff')}">${o.head !== undefined ? o.head : fileHead(o.headOpts)}${o.banner || ''}<div class="pane-body">${inner}</div></section>${o.map || ''}</div>`,
    });
  }

  const normal = () => frame(sideBySide());
  const inl = () => frame(inline(), { bar: { mode: 'inline' } });

  function empty() {
    return frame(F.empty({
      icon: 'checks', tone: 'ok', title: t('Fark yok', 'No differences'),
      text: t('İki sürüm aynı. Yalnız boşluk farkı olan 1 satır gizli; görmek için "Boşlukları yok say"ı kapat.', 'Both versions are identical. 1 line that differs only in whitespace is hidden; turn off "Ignore whitespace" to see it.'),
      acts: `${btn(t('Boşlukları göster', 'Show whitespace'))}${btn(t('Başka sürümle karşılaştır', 'Compare with another version'), { kind: 'ghost', kbd: '⌘⇧D' })}`,
    }), { bar: { ws: true, nav: t('Parça 0 / 0', 'Hunk 0 / 0'), meta: `tema/renkler.ts · main ↔ ajan/erisim` }, head: fileHead({ path: 'src/tema/renkler.ts', a: A('erisim'), counts: false, acts: '' }) });
  }

  function loading() {
    const j = (id, tut) => `    { <span class="s">"id"</span>: <span class="s">"${id}"</span>, <span class="s">"tutar"</span>: ${tut}, <span class="s">"birim"</span>: <span class="s">"TRY"</span> },`;
    const grid = `<div class="fcols" aria-hidden="true"><span>${t('Önce', 'Before')} · <span class="mono">main</span></span><span>${t('Sonra', 'After')} · <span class="mono">ajan/bagimlilik</span></span></div>
      <div class="diffgrid fgrid" role="group" aria-label="${t('Yan yana fark', 'Side-by-side diff')}: kayit/islem-kaydi.json" aria-busy="true">
        ${hh('@@ -1,8 +1,8 @@', t('parça 1/…', 'hunk 1/…'))}
        ${same(1, 1, '{')}
        ${row([2, '−', `  <span class="s">"surum"</span>: ${wdel('<span class="nu">2</span>')},`, 'del'], [2, '+', `  <span class="s">"surum"</span>: ${wadd('<span class="nu">3</span>')},`, 'add'])}
        ${same(3, 3, `  <span class="s">"islemler"</span>: [`)}
        ${row([4, '−', j('a91f', wdel('<span class="s">"129.90"</span>')), 'del'], [4, '+', j('a91f', wadd('<span class="nu">129.90</span>')), 'add'])}
        ${row([5, '−', j('a920', wdel('<span class="s">"42.50"</span>')), 'del'], [5, '+', j('a920', wadd('<span class="nu">42.50</span>')), 'add'])}
        ${row([6, '−', j('a921', wdel('<span class="s">"7.00"</span>')), 'del'], [6, '+', j('a921', wadd('<span class="nu">7.00</span>')), 'add'])}
      </div>`;
    return frame(`${grid}<div class="col gap-3" style="padding:16px 20px" aria-hidden="true">${['60%', '80%', '45%', '70%', '62%'].map(w => F.skel(w)).join('')}</div>`, {
      bar: { nav: t('Parça 1 / …', 'Hunk 1 / …'), meta: `kayit/islem-kaydi.json · main ↔ ajan/bagimlilik` },
      head: fileHead({ path: 'kayit/islem-kaydi.json', a: A('bagimlilik'), plus: F.num(12408), minus: F.num(11950) }),
      banner: `<div class="banner info" role="status">${ic('refresh', 'sm')}<span><b>${t('Büyük fark hesaplanıyor', 'Computing a large diff')}</b> · ${t('24.358 satırın 4.200\'ü; hazır olan parçalar şimdiden gösteriliyor.', '4,200 of 24,358 lines; ready hunks are shown already.')}</span><span class="end"><span class="progress" style="width:140px"><i style="width:17%"></i></span>${btn(t('Vazgeç', 'Cancel'), { sm: true, kind: 'ghost', kbd: 'Esc' })}</span></div>`,
    });
  }

  function error() {
    const card = (icon, title, text, acts) => `<div class="card ferr" role="group" aria-label="${F.esc(F.stripTags(title))}"><div class="row gap-3">${ic(icon, 'lg tx-2')}<div class="col gap-1 grow"><h3 class="t-h3">${title}</h3><p class="tx-2">${text}</p></div></div><div class="row wrap" style="margin-top:12px">${acts}</div></div>`;
    return frame(`<div class="col gap-4" style="padding:24px;max-width:860px">
      ${card('image', t('assets/logo.png ikili bir dosya', 'assets/logo.png is a binary file'), t('Metin farkı gösterilemez. PNG · 240 KB → 198 KB · 512×512 (değişmedi).', 'A text diff cannot be shown. PNG · 240 KB → 198 KB · 512×512 (unchanged).'), `${btn(t('Resimleri yan yana gör', 'Compare images side by side'), { sm: true, kind: 'primary' })}${btn(t('Önceki sürümü aç', 'Open previous version'), { sm: true })}${btn(t('Kabul', 'Accept'), { sm: true, kind: 'ghost', kbd: 'Y' })}`)}
      ${card('alert', t('kayit/islem-kaydi.json fark sınırını aşıyor', 'kayit/islem-kaydi.json exceeds the diff limit'), t('Dosya 180 MB; fark sınırı 50 MB (limit: <span class="mono">diff.maxFileMb</span>). Hesaplamak uygulamayı yavaşlatabilir; ajanın değişikliği yine incelemede duruyor.', 'The file is 180 MB; the diff limit is 50 MB (limit: <span class="mono">diff.maxFileMb</span>). Computing it may slow the app; the agent\'s change still waits in Review.'), `${btn(t('Bu sefer yine de hesapla', 'Compute anyway this time'), { sm: true })}${btn(t('Sınırı değiştir', 'Change the limit'), { sm: true, kind: 'ghost', kbd: '⌘,' })}${btn(t('Terminalde git diff', 'git diff in terminal'), { sm: true, kind: 'ghost' })}`)}
    </div>`, {
      bar: { nav: t('Parça — / —', 'Hunk — / —'), meta: t('2 dosya gösterilemiyor', '2 files cannot be shown') },
      head: fileHead({ path: 'assets/logo.png', a: A('bagimlilik'), counts: false, acts: '' }),
      banner: `<div class="banner err" role="alert">${ic('alert', 'sm')}<span>${t('Bu değişiklikteki 2 dosyanın farkı metin olarak gösterilemiyor. Ne yapabileceğin aşağıda.', 'The diff of 2 files in this change cannot be shown as text. What you can do is below.')}</span></div>`,
    });
  }

  function many() {
    const k1 = `<span class="k">const</span>`;
    let rows = '';
    const marks = [];
    for (let h = 0; h < 6; h++) {
      const base = 120 + h * 210;
      rows += fold(40 + h * 31, { ctx: ['function kurCevir()', 'class FaturaPdf', 'const SATIRLAR', 'export async function gonder()', 'function vergiHesapla()', 'test(\'kur yuvarlama\')'][h] });
      rows += hh(`@@ -${base},6 +${base + h * 3},${7 + (h % 3)} @@`, t(`parça ${h + 6}/38`, `hunk ${h + 6}/38`));
      rows += same(base, base + h * 3, `  ${k1} satir${h} = <span class="fn">oku</span>(kaynak, <span class="nu">${h}</span>);`);
      rows += row([base + 1, '−', `  ${k1} tutar = ${wdel(`<span class="fn">parseFloat</span>(satir${h}.tutar)`)};`, 'del'], [base + h * 3 + 1, '+', `  ${k1} tutar = ${wadd(`<span class="ty">Para</span>.<span class="fn">ayrıştır</span>(satir${h}.tutar)`)};`, 'add']);
      if (h % 2 === 0) rows += row([null, '', '', 'pad'], [base + h * 3 + 2, '+', `  <span class="k">if</span> (!tutar.<span class="fn">gecerli</span>()) <span class="k">throw</span> <span class="k">new</span> <span class="ty">Hata</span>(<span class="s">'tutar'</span>);`, 'add']);
      marks.push(h);
    }
    const map = `<div class="fmap" aria-hidden="true">${Array.from({ length: 38 }, (_, i) => `<i class="${i % 3 === 0 ? 'add' : i % 3 === 1 ? 'del' : 'mix'} ${i >= 5 && i <= 10 ? 'vis' : ''}" style="top:${(i / 38) * 96 + 1}%"></i>`).join('')}<span class="fmap-v" style="top:14%;height:18%"></span></div>`;
    return frame(`<div class="fcols" aria-hidden="true"><span>${t('Önce', 'Before')} · <span class="mono">main</span></span><span>${t('Sonra', 'After')} · <span class="mono">ajan/fatura</span></span></div><div class="diffgrid fgrid" role="group" aria-label="${t('Yan yana fark', 'Side-by-side diff')}: fatura/fatura.ts">${rows}</div>`, {
      bar: { nav: t('Parça 6 / 38', 'Hunk 6 / 38'), meta: `fatura/fatura.ts · 4.812 ${t('satır', 'lines')} · main ↔ ajan/fatura` },
      head: fileHead({ path: 'src/fatura/fatura.ts', a: { c: 'c3', ini: 'FT', name: t('Fatura', 'Invoice') }, plus: 412, minus: 287 }),
      map, rail: { chats: D.CHATS.concat(D.MANY), counts: { bekleyenler: 9, inceleme: 84 } }, bell: 9,
    });
  }

  F.screen({
    id: 'fark', no: '09', title: ['Fark', 'Diff'],
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok', 'satir-ici'],
    extra: { 'satir-ici': ['Satır içi görünüm', 'Inline view'] },
    css: `
      .fwrap { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: var(--s2); padding: var(--s2); }
      .fpane .pane-body { overflow: hidden; }
      .fhead { display: flex; align-items: center; gap: 10px; height: 44px; padding: 0 12px; border-bottom: 1px solid var(--line-1); flex: none; min-width: 0; white-space: nowrap; }
      .fhead h2 { font-family: var(--font-mono); font-size: 12.5px; }
      .fcols { display: grid; grid-template-columns: 1fr 1fr; height: 28px; align-items: center; border-bottom: 1px solid var(--line-1); font-size: var(--t-meta); color: var(--tx-2); flex: none; }
      .fcols > span { padding: 0 12px; }
      .fcols > span + span { border-left: 1px solid var(--line-1); }
      .fgrid > .l:nth-child(odd) { }
      .fgrid .l { min-height: 20px; }
      .fgrid .l.lft { border-right: 1px solid var(--line-1); }
      .fold .btn { font-family: var(--font-ui); font-weight: var(--w-medium); }
      .fgrid .hunk-h, .fgrid .fold { grid-column: 1 / -1; }
      .fold { display: flex; align-items: center; gap: 10px; height: 30px; padding: 0 8px; background: var(--bg-1); border-top: 1px solid var(--line-1); border-bottom: 1px solid var(--line-1); }
      .fhh { font-size: 11.5px; }
      .wd-add { background: var(--diff-add-strong); border-radius: 2px; }
      .wd-del { background: var(--diff-del-strong); border-radius: 2px; }
      .iline { font: var(--t-code)/var(--lh-code) var(--font-mono); color: var(--syn-var); }
      .iline .l { display: grid; grid-template-columns: 44px 44px 14px minmax(0, 1fr); white-space: pre; overflow: hidden; min-height: 20px; }
      .iline .l > .n { color: var(--tx-3); text-align: right; padding-right: 8px; }
      .iline .l.add { background: var(--diff-add); --tx-3: var(--tx-2); } .iline .l.del { background: var(--diff-del); --tx-3: var(--tx-2); }
      .iline .l.add > .s { color: var(--ok); } .iline .l.del > .s { color: var(--err); }
      .ferr { padding: 16px; }
      .ferr p { max-width: 640px; }
      .fmap { position: relative; width: 14px; border-radius: var(--r-sm); background: var(--bg-2); border: 1px solid var(--line-1); }
      .fmap i { position: absolute; left: 3px; right: 3px; height: 3px; border-radius: 1px; background: var(--tx-3); }
      .fmap i.add { background: var(--ok); } .fmap i.del { background: var(--err); } .fmap i.mix { background: var(--info); }
      .fmap-v { position: absolute; left: 0; right: 0; border: 1px solid var(--line-3); background: var(--line-1); border-radius: 3px; }
    `,
    render: s => ({ normal, bos: empty, yukleniyor: loading, hata: error, cok: many, 'satir-ici': inl })[s](),
  });
})();
