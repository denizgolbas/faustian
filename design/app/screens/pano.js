/* 03 · Pano: açılıştaki ev ekranı. Seni bekleyenler, çalışanlar (plan/16 durum adları), sen yokken bitenler,
   hesap limitleri ve son 24 saatte uzaktan yapılanlar (plan/13). İki varyant sahibe sunulur:
   A (normal) "dikkat akışı": tek sütun, önce senden ne bekleniyor. B (varyant-b) "genel bakış ızgarası": kartlar. */
(function () {
  const { t, ic, k, btn, st, av, D, pct } = F;
  const A = id => D.chat(id);

  const css = `
  .pn { flex: 1; min-height: 0; overflow: hidden; padding: var(--s5) var(--s6); }
  .pn-col { max-width: 920px; margin: 0 auto; display: flex; flex-direction: column; gap: var(--s4); }
  .pn-sec > h2 { display: flex; align-items: center; gap: 8px; font-size: var(--t-ui); margin-bottom: 8px; color: var(--tx-1); }
  .pn-sec > h2 .end { margin-left: auto; display: flex; gap: 6px; align-items: center; font-weight: var(--w-regular); }
  .pn-list { display: flex; flex-direction: column; border: 1px solid var(--line-1); border-radius: var(--r-lg); background: var(--bg-2); overflow: hidden; }
  .pn-row { display: grid; grid-template-columns: 22px minmax(0, 1fr) auto; gap: 2px 12px; align-items: center; padding: 8px 12px; border-bottom: 1px solid var(--line-1); min-width: 0; }
  .pn-row:last-child { border-bottom: 0; }
  .pn-row .av { grid-row: 1 / 3; align-self: start; margin-top: 1px; }
  .pn-row .tt { display: flex; align-items: center; gap: 8px; min-width: 0; white-space: nowrap; }
  .pn-row .tt b { font-weight: var(--w-medium); }
  .pn-row .sub { grid-column: 2; font-size: var(--t-meta); color: var(--tx-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .pn-row .acts { grid-row: 1 / 3; grid-column: 3; display: flex; gap: 6px; align-items: center; }
  .pn-row.one { grid-template-columns: 22px auto minmax(0, 1fr) auto; padding: 7px 12px; }
  .pn-row.one .av, .pn-row.one .acts { grid-row: auto; margin-top: 0; }
  .pn-row.one .sub, .pn-row.one .acts { grid-column: auto; }
  .pn-row.wait { background: linear-gradient(90deg, var(--ember-soft), transparent 40%); }
  .pn-row .cmd { font: var(--t-meta) var(--font-mono); color: var(--tx-1); background: var(--bg-1); border: 1px solid var(--line-1); border-radius: 4px; padding: 0 5px; }
  .pn-2 { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: var(--s5); }
  .pn-acc { display: grid; grid-template-columns: minmax(0, 1fr) 44px; gap: 4px 10px; align-items: center; padding: 10px 12px; border-bottom: 1px solid var(--line-1); font-size: var(--t-ui); }
  .pn-acc:last-child { border-bottom: 0; }
  .pn-acc .meter { grid-column: 1 / 3; }
  .pn-acc .r { text-align: right; }
  .pn-rm { display: grid; grid-template-columns: 16px minmax(0, 1fr) auto; gap: 10px; align-items: center; padding: 7px 12px; border-bottom: 1px solid var(--line-1); font-size: var(--t-ui); }
  .pn-rm:last-child { border-bottom: 0; }
  .pn-rm .w { color: var(--tx-2); font-size: var(--t-meta); white-space: nowrap; }
  .pn-greet { display: flex; align-items: baseline; gap: 12px; }
  /* B: ızgara */
  .pg { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); grid-auto-rows: min-content; gap: var(--s4); }
  .pg .card { display: flex; flex-direction: column; min-height: 0; }
  .pg .card-h h2 { font-size: var(--t-ui); }
  .pg .span2 { grid-column: span 2; }
  .pg-stat { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--s4); grid-column: 1 / 4; }
  .pg-stat .card { padding: 12px 14px; gap: 2px; }
  .pg-stat .v { font-size: var(--t-h2); line-height: var(--lh-h2); font-weight: var(--w-semi); font-variant-numeric: tabular-nums; }
  .pg-proj { display: grid; grid-template-columns: 20px minmax(0, 1fr) auto; gap: 2px 10px; align-items: center; padding: 9px 12px; border-bottom: 1px solid var(--line-1); }
  .pg-proj:last-child { border-bottom: 0; }
  .pg-proj .sub { grid-column: 2 / 4; font-size: var(--t-meta); color: var(--tx-2); }
  `;

  const wt = a => `<span class="wt">${ic('branch', 'xs')}<span class="ell">${a.wt}</span></span>`;
  const projName = a => D.proj(a.proj).name;

  /* ---- satırlar ---- */
  function waitRow(kind, a, o = {}) {
    const isQ = kind === 'q';
    return `<li class="pn-row wait ${a.c}">${av(a, 'sm')}
      <span class="tt"><b class="ell">${a.name}</b>${st(isQ ? 'q' : 'wait', isQ ? t('Soru soruyor', 'Asking') : t('İzin istiyor', 'Needs permission'))}<span class="t-meta tx-2">${o.ago || t('2 dk', '2 min')}</span></span>
      <span class="sub">${o.sub}</span>
      <span class="acts">${o.acts}</span></li>`;
  }
  const permActs = () => `${btn(t('Bir kez izin ver', 'Allow once'), { kind: 'primary', sm: true, kbd: 'Y' })}${btn(t('Reddet', 'Deny'), { sm: true, kbd: 'N' })}${F.ib('chev-r', t('Sohbete git', 'Go to chat'), { sm: true })}`;
  const W1 = () => waitRow('p', A('test'), { sub: `${t('Komut', 'Command')}: <span class="cmd">pnpm test --filter api -- odeme</span> · ${projName(A('test'))}`, acts: permActs() });
  const W2 = () => waitRow('q', A('notlar'), { ago: t('6 dk', '6 min'), sub: t('“Sürüm notlarını kullanıcıya göre mi, geliştiriciye göre mi yazayım?”', '“Should the release notes target users or developers?”'), acts: `${btn(t('Cevapla', 'Answer'), { kind: 'primary', sm: true, kbd: 'R' })}${F.ib('chev-r', t('Sohbete git', 'Go to chat'), { sm: true })}` });
  const W3 = () => waitRow('p', { ...A('belge'), name: t('Örnek kodlar', 'Code samples'), ini: 'b2' }, { ago: t('1 dk', '1 min'), sub: `${t('Alt ajan · Belge güncelleme', 'Sub-agent · Docs refresh')} · ${t('Dosya yazmak istiyor', 'Wants to write a file')}: <span class="cmd">docs/ornekler/odeme.md</span>`, acts: permActs() });

  function runRow(a, step, time) {
    return `<li class="pn-row one ${a.c}">${av(a, 'sm')}<span class="tt"><b class="ell">${a.name}</b>${st(a.state, a.state === 'sub' ? t('Alt işler yürütülüyor · 2', 'Sub-tasks running · 2') : D.STATE_TEXT[a.state]())}</span>
      <span class="sub">${step}</span><span class="acts">${wt(a)}<span class="t-meta tx-2 num">${time}</span>${F.ib('chev-r', t('Sohbete git', 'Go to chat'), { sm: true })}</span></li>`;
  }
  const R = () => [
    runRow(A('odeme'), `${t('Düzenliyor', 'Editing')} <span class="mono">sepet/sepet.ts</span>`, '18 ' + t('dk', 'min')),
    runRow(A('harita'), `${t('Okuyor', 'Reading')} <span class="mono">harita/MapView.tsx</span>`, '4 ' + t('dk', 'min')),
    runRow(A('belge'), `${t('bitince birleştirecek', 'merges when they finish')}`, '31 ' + t('dk', 'min')),
  ];
  function a2(id) { const a = A(id); return `${a.toolName} · ${a.accName}`; }

  function changedRows() {
    return [
      `<li class="pn-row ${A('erisim').c}">${av(A('erisim'), 'sm')}<span class="tt"><b class="ell">${A('erisim').name}</b>${st('done', t('Bitti · 14 dk önce', 'Done · 14 min ago'))}</span><span class="sub">${t('3 dosya değişti, testler geçti', '3 files changed, tests passed')} · <span class="mono">main</span></span><span class="acts">${btn(t('İncele', 'Review'), { sm: true, icon: 'diff' })}</span></li>`,
      `<li class="pn-row ${A('onbellek').c}">${av(A('onbellek'), 'sm')}<span class="tt"><b class="ell">${A('onbellek').name}</b>${st('halt', t('Yarım kaldı', 'Interrupted'))}</span><span class="sub">${t('ofis-linux · uygulama kapandı, son adım: cargo bench', 'ofis-linux · app closed, last step: cargo bench')}</span><span class="acts">${btn(t('Devam et', 'Resume'), { sm: true, icon: 'resume' })}</span></li>`,
      `<li class="pn-row ${A('bagimlilik').c}">${av(A('bagimlilik'), 'sm')}<span class="tt"><b class="ell">${A('bagimlilik').name}</b>${st('limit', t('Limit doldu · 19:50\'de açılır', 'Limit reached · resets 19:50'))}</span><span class="sub">${A('bagimlilik').accName}</span><span class="acts">${btn(t('Başka hesapla devam et', 'Continue with another account'), { sm: true, icon: 'swap' })}</span></li>`,
    ];
  }

  const ACC = () => [
    [D.ACCOUNTS[0].name, 62, 41, 'ok', t('5 sa', '5 h')],
    [D.ACCOUNTS[1].name, 18, 33, 'ok', t('5 sa', '5 h')],
    [D.ACCOUNTS[2].name, 91, 77, 'hi', t('5 sa', '5 h')],
    [D.ACCOUNTS[4].name, null, null, '', ''],
  ];
  function accRows(list) {
    return list.map(([n, h, w, cls, l]) => h === null
      ? `<li class="pn-acc"><span class="row">${ic('user', 'sm tx-2')}<span class="ell">${n}</span>${F.tag(t('ücretsiz model', 'free model'), 'ok')}</span><span class="r t-meta tx-2">—</span></li>`
      : `<li class="pn-acc"><span class="row">${ic('user', 'sm tx-2')}<span class="ell">${n}</span><span class="t-meta tx-2 nowrap">· ${t('hafta', 'week')} ${pct(w)}</span></span><span class="r num ${cls === 'hi' ? 'ink-ember' : ''}">${pct(h)}</span><span class="meter ${cls}" role="meter" aria-label="${F.esc(F.stripTags(n))} ${l}" aria-valuenow="${h}" aria-valuemin="0" aria-valuemax="100"><i style="width:${h}%"></i></span></li>`).join('');
  }
  const RM = () => [
    ['phone', t('Telefondan <b>Test onarımı</b>\'na bir kez izin verildi', 'From phone: allowed <b>Flaky test fix</b> once'), '09:12', t('Cep telefonu · Wi-Fi', 'Phone · Wi-Fi')],
    ['laptop', t('<b>Karo önbelleği</b> ofis-linux\'ta başlatıldı', '<b>Tile cache</b> started on ofis-linux'), '08:40', t('ofis-linux · iroh', 'ofis-linux · iroh')],
    ['terminal', t('CLI ile <b>Bağımlılık yükseltme</b> hesabı değişti', 'Account of <b>Dependency upgrade</b> changed via CLI'), '07:55', t('ofis-linux · CLI', 'ofis-linux · CLI')],
    ['phone', t('Telefondan <b>Sürüm notları</b>\'na mesaj', 'From phone: message to <b>Release notes</b>'), t('dün 23:18', 'yest. 23:18'), t('Cep telefonu · Cloudflare', 'Phone · Cloudflare')],
  ];
  const rmRows = list => list.map(([i, x, w, d]) => `<li class="pn-rm">${ic(i, 'sm tx-2')}<span class="ell">${x}<span class="t-meta tx-2"> · ${d}</span></span><span class="w num">${w}</span></li>`).join('');

  const sec = (id, title, count, body, end = '') => `<section class="pn-sec" aria-labelledby="pn-${id}"><h2 id="pn-${id}">${title}${count !== null && count !== undefined ? `<span class="badge ${id === 'w' ? '' : 'quiet'}">${count}</span>` : ''}<span class="end">${end}</span></h2>${body}</section>`;
  const list = rows => `<ul class="pn-list">${rows.join('')}</ul>`;

  const bar = (o = {}) => ({
    title: t('Pano', 'Home'),
    meta: o.meta !== undefined ? o.meta : t('3 seni bekliyor · 3 çalışıyor · sen yokken 1 bitti', '3 waiting on you · 3 working · 1 finished while you were away'),
    right: `${F.seg(t('Kapsam', 'Scope'), [['all', t('Tüm projeler', 'All projects')], ['p', 'kumbara']], 'all')}${btn(t('Ajana iş ver', 'Give a task'), { sm: true, kind: 'primary', icon: 'plus', kbd: '⌘N' })}`,
  });

  /* ---- A: dikkat akışı ---- */
  function A_page(o = {}) {
    const waiting = o.waiting || [W1(), W2(), W3()];
    return F.win({
      rail: { active: 'pano', ...(o.rail || {}) }, titlebar: { bell: o.bell !== undefined ? o.bell : 2 },
      bar: bar(o.bar || {}),
      body: `${o.banner || ''}<div class="pn"><div class="pn-col">
        ${sec('w', t('Seni bekleyen', 'Waiting on you'), waiting.length + (o.moreWaiting || 0), list(waiting) + (o.moreWaiting ? `<div style="margin-top:6px">${btn(t(`${o.moreWaiting} tane daha · Bekleyenler`, `${o.moreWaiting} more · Waiting on you`), { sm: true, kind: 'ghost', kbd: '⌘I' })}</div>` : ''), o.waitEnd !== undefined ? o.waitEnd : `<span class="t-meta tx-2">${t('Klavye: J/K gez, Y/N karar', 'Keys: J/K move, Y/N decide')}</span>`)}
        ${sec('c', t('Sen yokken değişenler', 'Changed while you were away'), null, list(o.changed || changedRows()), `${btn(t('Hepsini okundu say', 'Mark all as seen'), { sm: true, kind: 'ghost' })}`)}
        ${sec('r', t('Çalışıyor', 'Working'), o.runCount || 3, list(o.running || R()))}
        <div class="pn-2">
          ${sec('a', t('Hesaplar', 'Accounts'), null, `<ul class="pn-list">${o.acc || accRows(ACC())}</ul>`, `<span class="t-meta tx-2">${t('5 saatlik pencere', '5-hour window')}</span>`)}
          ${sec('rm', t('Son 24 saatte uzaktan yapılanlar', 'Remote actions, last 24 hours'), o.rmCount || 4, `<ul class="pn-list">${o.rm || rmRows(RM())}</ul>`)}
        </div>
      </div></div>`,
    });
  }

  /* ---- B: genel bakış ızgarası ---- */
  function B_page() {
    const stat = (v, l, cls = '') => `<div class="card"><span class="v ${cls}">${v}</span><span class="t-meta tx-2">${l}</span></div>`;
    const card = (id, title, body, end = '', cls = '') => `<section class="card ${cls}" aria-labelledby="pg-${id}"><div class="card-h"><h2 id="pg-${id}">${title}</h2><span class="end">${end}</span></div>${body}</section>`;
    const proj = (p, a, w, r) => `<li class="pg-proj ${p.c}"><span class="mark" aria-hidden="true">${p.mark}</span><b class="w-med">${p.name}</b><span class="t-meta tx-2 num">${pl3(a)}</span><span class="sub">${w} · ${r}</span></li>`;
    const pl3 = n => t(`${n} ajan`, `${n} agents`);
    return F.win({
      rail: { active: 'pano' }, titlebar: { bell: 2 },
      bar: bar(),
      body: `<div class="pn"><div class="pg">
        <div class="pg-stat">${stat('3', t('seni bekliyor', 'waiting on you'), 'ink-ember')}${stat('3', t('çalışıyor', 'working'))}${stat('7', t('incelenecek değişiklik', 'changes to review'))}${stat(pct(91), t('en dolu hesap · İş · Codex', 'fullest account · Work · Codex'), 'ink-ember')}</div>
        ${card('w', t('Seni bekleyen', 'Waiting on you'), `<ul>${[W1(), W2(), W3()].join('')}</ul>`, `${btn(t('Hepsi', 'All'), { sm: true, kind: 'ghost', kbd: '⌘I' })}`, 'span2')}
        ${card('a', t('Hesaplar', 'Accounts'), `<ul>${accRows(ACC())}</ul>`)}
        ${card('r', t('Çalışıyor', 'Working'), `<ul>${R().join('')}</ul>`, '', 'span2')}
        ${card('p', t('Projeler', 'Projects'), `<ul>${proj(D.PROJECTS[0], 5, t('1 bekliyor', '1 waiting'), t('7 inceleme', '7 to review'))}${proj(D.PROJECTS[1], 3, t('1 soru', '1 question'), t('yarım kalan 1', '1 interrupted'))}${proj(D.PROJECTS[2], 0, t('boşta', 'idle'), t('son iş 2 gün önce', 'last work 2 days ago'))}</ul>`)}
        ${card('c', t('Sen yokken değişenler', 'Changed while you were away'), `<ul>${changedRows().join('')}</ul>`, '', 'span2')}
        ${card('rm', t('Son 24 saat · uzaktan', 'Last 24 h · remote'), `<ul>${rmRows(RM().slice(0, 3))}</ul>`)}
      </div></div>`.replace(/class="pn-row/g, 'class="pn-row').replace(/<li class="pn-rm">/g, '<li class="pn-rm">'),
    });
  }

  function bos() {
    const step = (i, a, d, b, done) => `<li class="pn-row">${done ? `<span class="av sm c5" aria-hidden="true">${ic('check', 'xs')}</span>` : `<span class="av sm" style="--c:var(--tx-2)" aria-hidden="true">${i}</span>`}<span class="tt"><b>${a}</b>${done ? `<span class="sr-only">, ${t('tamam', 'done')}</span>` : ''}</span><span class="sub">${d}</span><span class="acts">${b}</span></li>`;
    return F.win({
      rail: { active: 'pano', chats: [], counts: { bekleyenler: 0, inceleme: 0 } }, titlebar: { phone: false },
      bar: bar({ meta: t('Henüz ajan yok', 'No agents yet') }),
      body: `<div class="pn"><div class="pn-col">
        <div class="pn-greet"><h2 class="t-h2">${t('Başlayalım', 'Let\'s get started')}</h2><span class="tx-2">${t('Pano, ajanların çalışmaya başlayınca dolar.', 'Home fills up once your agents start working.')}</span></div>
        ${sec('s', t('İlk adımlar', 'First steps'), null, `<ul class="pn-list">
          ${step('1', t('Bir hesap bağla', 'Connect an account'), t('Claude Code bağlı · Kişisel', 'Claude Code connected · Personal'), btn(t('Hesap ekle', 'Add account'), { sm: true }), true)}
          ${step('2', t('Bir projeyi aç', 'Open a project'), t('Ajanlar bu klasörde çalışır', 'Agents work in this folder'), btn(t('Proje aç', 'Open project'), { sm: true, kbd: '⌘O' }))}
          ${step('3', t('Ajana iş ver', 'Give an agent a task'), t('Ne istediğini yaz; araç, hesap ve modeli Faustian önerir', 'Describe what you want; Faustian suggests tool, account and model'), btn(t('Ajana iş ver', 'Give a task'), { sm: true, kind: 'primary', kbd: '⌘N' }))}
          ${step('4', t('Telefonu eşle', 'Pair your phone'), t('İzinleri yoldayken onayla', 'Approve permissions on the go'), btn(t('Eşle', 'Pair'), { sm: true, icon: 'qr' }))}
        </ul>`)}
        ${sec('w', t('Seni bekleyen', 'Waiting on you'), 0, `<div class="pn-list">${F.empty({ icon: 'check', tone: 'ok', title: t('Senden beklenen bir şey yok', 'Nothing is waiting on you'), text: t('Bir ajan izin ya da cevap isteyince burada, Bekleyenler\'de ve bildirimde görünür.', 'When an agent needs a permission or an answer it appears here, in Waiting on you and as a notification.') }).replace('class="empty"', 'class="empty" style="padding:24px"')}</div>`, '')}
        <div class="pn-2">
          ${sec('a', t('Hesaplar', 'Accounts'), null, `<ul class="pn-list">${accRows([[D.ACCOUNTS[0].name, 0, 0, 'ok', t('5 sa', '5 h')]])}</ul>`)}
          ${sec('rm', t('Son 24 saatte uzaktan yapılanlar', 'Remote actions, last 24 hours'), 0, `<div class="pn-list" style="padding:12px"><p class="t-meta tx-2">${t('Telefondan, CLI\'dan ya da başka bilgisayardan yapılan her iş burada listelenir. Henüz yok.', 'Anything done from your phone, the CLI or another computer is listed here. None yet.')}</p></div>`)}
        </div></div></div>`,
    });
  }

  function yukleniyor() {
    const sk = n => `<div class="pn-list" aria-hidden="true">${Array.from({ length: n }, () => `<div class="pn-row"><div class="skel" style="width:22px;height:22px;border-radius:6px"></div><div class="col gap-1">${F.skel('40%')}${F.skel('65%')}</div><span></span></div>`).join('')}</div>`;
    return F.win({
      rail: { active: 'pano', listLoading: true }, titlebar: {},
      bar: bar({ meta: t('Hub\'dan okunuyor…', 'Reading from the hub…') }),
      body: `<div class="pn" aria-busy="true"><div class="pn-col"><span class="sr-only" role="status">${t('Pano yükleniyor', 'Loading home')}</span>
        ${sec('w', t('Seni bekleyen', 'Waiting on you'), null, sk(2), '<span class="spin" aria-hidden="true"></span>')}
        ${sec('r', t('Çalışıyor', 'Working'), null, sk(3))}
        ${sec('c', t('Sen yokken değişenler', 'Changed while you were away'), null, sk(2))}
        <div class="pn-2">${sec('a', t('Hesaplar', 'Accounts'), null, sk(2))}${sec('rm', t('Son 24 saatte uzaktan yapılanlar', 'Remote actions, last 24 hours'), null, sk(2))}</div>
      </div></div>`,
    });
  }

  function hata() {
    return A_page({
      bell: 2,
      bar: { meta: t('Çevrimdışı · son bilinen durum, 14:21', 'Offline · last known state, 14:21') },
      banner: `<div class="banner err" role="alert">${ic('alert', 'sm')}<span><b>${t('Hub\'a bağlanılamıyor.', 'Cannot reach the hub.')}</b> ${t('Ajanlar çalışmaya devam ediyor. Kararlar bağlantı gelince gönderilir; şimdilik düğmeler kapalı.', 'Agents keep running. Decisions are sent once connected; buttons are off for now.')}</span><span class="end">${btn(t('Şimdi dene', 'Retry now'), { sm: true, kbd: '⌘R' })}</span></div>`,
      waiting: [W1(), W2()].map(x => x.replace(/class="btn primary sm"/g, 'class="btn primary sm" aria-disabled="true"').replace(/class="btn sm"/g, 'class="btn sm" aria-disabled="true"')),
      waitEnd: `<span class="t-meta tx-2">${t('son bilinen', 'last known')}</span>`,
      rm: `<li class="pn-rm">${ic('alert', 'sm ink-err')}<span class="ell">${t('Uzaktan işler listesi okunamadı (hub yok)', 'Remote actions could not be read (no hub)')}</span><span class="w"></span></li>`, rmCount: '—',
    });
  }

  function cok() {
    const extra = D.MANY.filter(m => m.state === 'run').slice(0, 2).map(m => runRow({ ...m, wt: m.wt }, `${t('Düzenliyor', 'Editing')} · ${m.toolName}`, '6 ' + t('dk', 'min')));
    const moreAcc = accRows([...ACC().slice(0, 3), [t('Ekip · Claude', 'Team · Claude'), 74, 58, 'hi', t('5 sa', '5 h')], [t('Ekip · Gemini', 'Team · Gemini'), 33, 21, 'ok', t('5 sa', '5 h')]]);
    return A_page({
      bell: 9, rail: { chats: D.CHATS.concat(D.MANY), counts: { bekleyenler: 12, inceleme: 23 } },
      bar: { meta: t('12 seni bekliyor · 14 çalışıyor · sen yokken 9 bitti', '12 waiting on you · 14 working · 9 finished while you were away') },
      waiting: [W1(), W2(), W3()], moreWaiting: 9,
      running: [...R().slice(0, 2), ...extra], runCount: 14,
      changed: changedRows().slice(0, 2),
      acc: moreAcc, rmCount: 41,
      rm: rmRows(RM().slice(0, 3)) + `<li class="pn-rm">${ic('more', 'sm tx-2')}<span>${btn(t('38 tane daha', '38 more'), { sm: true, kind: 'ghost' })}</span><span></span></li>`,
    });
  }

  F.screen({
    id: 'pano', no: '03', title: ['Pano', 'Home'],
    states: ['normal', 'varyant-b', 'bos', 'yukleniyor', 'hata', 'cok'],
    extra: { 'varyant-b': ['Varyant B: genel bakış ızgarası', 'Variant B: overview grid'] },
    css,
    render: s => ({ normal: () => A_page(), 'varyant-b': B_page, bos, yukleniyor, hata, cok })[s](),
  });
})();
