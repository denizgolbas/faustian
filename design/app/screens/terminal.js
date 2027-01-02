/* 16 · Terminal: taşınabilir alt çekmece (plan/13: çekmece taşınır). Kullanıcı terminalleri, ajan terminalleri
   (salt okunur, m8yolw), uzak bilgisayar (bağlantı yolu görünür) ve konteyner terminali (Docker birinci sınıf).
   Ajan terminali: sohbet başına bir sekme; ajanın kendisi çalıştırdığı komutlar "$ komut" başlığıyla, başarısız
   olanın çıkışı "[exit N]" ile görünür. Yazılamaz, yeniden çalıştırılamaz; devralma (⌥⌘T) dazsx9'u bekliyor.
   Tuşlar VS Code ile aynı: ⌃` aç/kapat, ⌃⇧` yeni, ⌘\ böl. */
(function () {
  const { t, ic, k, btn, ib, st, av, D } = F;
  const A = id => D.chat(id);

  const P = (path) => `<span class="tp">${path}</span> <span class="tq">❯</span> `;
  const o = (cls, txt) => `<div class="${cls || ''}">${txt}</div>`;

  /** Terminal sekmeleri. list: [kind, label, {sel, state}] kind: user|agent|remote|docker */
  function tabs(list, extra = '') {
    if (!list.length) return '<span class="grow"></span>';
    const icon = { user: 'terminal', agent: 'lock', remote: 'laptop', docker: 'docker' };
    return `<div role="tablist" aria-label="${t('Terminaller', 'Terminals')}" class="dr-tabs">${list.map(([kind, label, x = {}]) => `<button type="button" role="tab" class="dr-tab ${x.c || ''}" aria-selected="${x.sel ? 'true' : 'false'}">${kind === 'agent' && x.a ? av(x.a, 'xs') + ic('lock', 'xs tx-2') : ic(icon[kind], 'xs tx-2')}<span class="ell">${label}</span>${x.dot ? `<span class="dot ${x.dot}" aria-hidden="true"></span><span class="sr-only">, ${x.dotText}</span>` : ''}${kind === 'agent' ? `<span class="sr-only">, ${t('salt okunur', 'read-only')}</span>` : ''}</button>`).join('')}${extra}</div>`;
  }
  const TABS = () => [
    ['user', 'zsh · kumbara', { sel: true }],
    ['agent', t('Ödeme akışı · pnpm test', 'Checkout flow · pnpm test'), { a: A('odeme'), dot: 'run c1', dotText: t('çalışıyor', 'running') }],
    ['remote', 'ofis-linux', {}],
    ['docker', 'kumbara-db', {}],
  ];

  function drawer(o2) {
    return `<section class="drawer ${o2.side ? 'side' : ''} ${o2.max ? 'max' : ''}" aria-label="${t('Terminal çekmecesi', 'Terminal drawer')}" data-region="4">
      <div class="dr-h">${tabs(o2.tabs || TABS())}${o2.more || ''}
        <span class="dr-acts">${ib('plus', t('Yeni terminal', 'New terminal'), { sm: true, kbd: '⌃⇧`' })}${ib('chev-d', t('Terminal türü: yerel, uzak, konteyner', 'Terminal type: local, remote, container'), { sm: true, popup: 'menu' })}${ib('split', t('Terminali böl', 'Split terminal'), { sm: true, kbd: '⌘\\' })}<span class="sep" style="margin:4px 2px"></span>${ib(o2.side ? 'dock-b' : 'dock-r', o2.side ? t('Çekmeceyi alta taşı', 'Move drawer to bottom') : t('Çekmeceyi sağa taşı', 'Move drawer to the right'), { sm: true })}${ib(o2.max ? 'collapse' : 'expand', o2.max ? t('Çekmeceyi küçült', 'Restore drawer') : t('Çekmeceyi büyüt', 'Maximise drawer'), { sm: true, kbd: '⇧Esc' })}${ib('x', t('Çekmeceyi kapat', 'Close drawer'), { sm: true, kbd: '⌃`' })}</span></div>
      <div class="dr-b" style="${o2.grid || ''}">${o2.body}</div>
    </section>`;
  }

  /** Tek terminal bölmesi. */
  function term(o2) {
    return `<div class="term ${o2.focus ? 'focus' : ''} ${o2.c || ''}">
      <div class="term-h">${o2.icon || ic('terminal', 'xs tx-2')}<b class="nowrap">${o2.title}</b><span class="t-meta tx-2 ell grow">${o2.meta || ''}</span>${o2.status || ''}${o2.acts || ''}</div>
      ${o2.banner || ''}
      <div class="tout" role="textbox" aria-multiline="true" tabindex="0" ${o2.ro ? 'aria-readonly="true"' : ''} aria-label="${t('Terminal', 'Terminal')}: ${F.esc(F.stripTags(o2.title))}">${o2.lines}</div>
    </div>`;
  }

  const userLines = () => [
    o('', `${P('~/kod/kumbara')}pnpm dev`),
    o('tx2', `  VITE v7.1  ${t('hazır', 'ready')} 412 ms`),
    o('', `  ➜  Local:   <span class="tu">http://localhost:5173/</span>`),
    o('tx2', `  ➜  Network: ${t('kapalı (--host ile aç)', 'off (use --host)')}`),
    o('tx2', `14:21:07 [vite] hmr update /src/sepet/sepet.ts`),
    o('tx2', `14:21:09 [vite] hmr update /src/para/yuvarla.ts`),
    o('', `14:21:12 [vite] <span class="tw">${t('uyarı', 'warning')}</span> src/sepet/sepet.ts:21 ${t('kullanılmayan içe aktarma: olay', 'unused import: olay')}`),
    o('', `<span class="tcur"></span>`),
  ].join('');
  /** Ajanın bir komutu, hub'ın yazdığı gibi: kalın "$ komut" başlığı (istem yolu yok, kabuk yok). */
  const cmd = c => o('tcmd', `$ ${c}`);
  const lintLines = () => [
    cmd('pnpm lint src/sepet'),
    o('', ` <span class="terr">✗</span> src/sepet/sepet.ts:21  ${t('kullanılmayan içe aktarma: olay', 'unused import: olay')}`),
    o('tx2', '[exit 1]'),
  ];
  const testLines = (done) => [
    cmd('pnpm test --filter api -- odeme'),
    o('tx2', ` RUN  v3.2  ~/kod/kumbara/api`),
    o('', ` <span class="tok">✓</span> odeme.test.ts &gt; ${t('indirim toplamı yuvarlar', 'discount total rounds')} <span class="tx2">4 ms</span>`),
    o('', ` <span class="tok">✓</span> odeme.test.ts &gt; ${t('KDV toplamdan hesaplanır', 'VAT from the total')} <span class="tx2">2 ms</span>`),
    o('', ` <span class="tok">✓</span> odeme.test.ts &gt; ${t('süresi dolan kupon', 'expired coupon')} <span class="tx2">1 ms</span>`),
    done
      ? o('', ` <span class="tok">✓</span> sepet.test.ts &gt; ${t('1 kuruş sapma', 'one-cent drift')} <span class="tx2">3 ms</span>`)
      : o('', ` <span class="tin">⟳</span> sepet.test.ts &gt; ${t('1 kuruş sapma', 'one-cent drift')}…`),
  ].concat(done ? [o('', ` Tests  <span class="tok">4 passed</span> (4)`)] : []);
  const agentLines = () => lintLines().concat(testLines(false)).join('');

  /** Ajan terminalinin bandı: neden yazılamadığı ve ne yapılacağı. Düğmesi yok (devralma dazsx9'u bekliyor). */
  const agentBanner = (ended) => `<div class="term-ro" role="note">${ic('lock', 'xs')}<span>${ended
    ? t(`Ajan kapandı · bu terminal yalnız gösterdiklerini tutar. Kendi işin için yeni terminal aç <span class="nowrap">(${k('⌃⇧`')}).</span>`, `The agent ended · this terminal only keeps what it showed. For your own work, open a new terminal <span class="nowrap">(${k('⌃⇧`')}).</span>`)
    : t(`Ajanın terminali · salt okunur. Komutları ajan kendisi çalıştırıyor; kendi işin için yeni terminal aç <span class="nowrap">(${k('⌃⇧`')}).</span>`, `The agent's terminal · read-only. The agent runs these commands itself; for your own work, open a new terminal <span class="nowrap">(${k('⌃⇧`')}).</span>`)}</span></div>`;
  /** Ajan bölmesinin başlığındaki kilit: ekran okuyucuya da söylenir. */
  const roTag = () => `<span class="tag">${ic('lock', 'xs')}${t('Salt okunur', 'Read-only')}</span>`;
  /** Ajan bölmesi. state: run (komut sürüyor) | ended (ajan kapandı) | fresh (yeniden açıldı, komutu bitti). */
  function agentTerm(state, o2 = {}) {
    const meta = { run: 'pnpm test --filter api -- odeme', ended: 'pnpm test --filter api -- odeme', fresh: 'git status -sb' }[state];
    // Hub'ın busy alanı: "Çalışıyor" yalnız ajanın bir komutu sürerken; komut bitince kalkar.
    const status = state === 'ended' ? st('idle', t('Ajan kapandı', 'Agent ended')) : state === 'run' ? st('run', t('Çalışıyor', 'Running')) : '';
    const lines = state === 'fresh'
      ? [cmd('git status -sb'), o('', `## <span class="tok">ajan/odeme-akisi</span>...origin/ajan/odeme-akisi [ahead 3]`), o('', ' M src/sepet/sepet.ts'), o('', ' M src/para/yuvarla.ts')].join('')
      : state === 'ended' ? lintLines().concat(testLines(true)).join('') : agentLines();
    return term(Object.assign({ title: D.chat('odeme').name, c: 'c1', icon: av(A('odeme'), 'xs'), meta, status: roTag() + status, ro: true, banner: agentBanner(state === 'ended'), lines }, o2));
  }

  /** Üst alan: Kod editörü (yan sohbetsiz). */
  function upper(narrow) {
    const C = F.codeView;
    return C.layout({ tree: C.tree(), tabs: C.tabs(C.TABS()), crumbs: C.crumbs(narrow ? { lang: '<span></span>' } : {}), editor: C.editor(), cols: '212px minmax(0,1fr)' });
  }

  function frame(dr, o2 = {}) {
    return F.win({
      rail: Object.assign({ active: 'kod', current: 'odeme' }, o2.rail || {}), titlebar: { bell: o2.bell || 2 },
      bar: { title: t('Kod', 'Code'), meta: o2.meta || t('Terminal çekmecesi açık · ⌃` ile aç/kapat', 'Terminal drawer open · ⌃` toggles it'), right: `${btn(t('İnceleme', 'Review'), { sm: true, icon: 'diff', kbd: '⌃⌘4' })}` },
      body: o2.side ? `<div class="tside">${upper(true)}${dr}</div>` : o2.max ? dr : `<div class="tup">${upper()}</div>`,
      drawer: o2.side || o2.max ? '' : dr,
    });
  }

  function normal() {
    return frame(drawer({
      grid: 'grid-template-columns: 1fr 1fr',
      body: term({ title: 'zsh · kumbara', meta: '~/kod/kumbara', focus: true, lines: userLines(), acts: ib('more', t('Terminal menüsü', 'Terminal menu'), { sm: true, popup: 'menu' }) })
        + agentTerm('run'),
    }));
  }

  function empty() {
    return frame(drawer({
      tabs: [], body: F.empty({
        icon: 'terminal', title: t('Açık terminal yok', 'No open terminals'),
        text: t('Bu bilgisayarda, eşleşmiş bir bilgisayarda ya da bir konteynerde terminal aç. Ajanların çalıştırdığı komutlar burada salt okunur sekmeler olarak görünür.', 'Open a terminal on this computer, on a paired computer or in a container. Commands agents run show up here as read-only tabs.'),
        acts: `${btn(t('Yeni terminal', 'New terminal'), { kind: 'primary', kbd: '⌃⇧`' })}${btn(t('ofis-linux\'ta aç', 'Open on ofis-linux'), { icon: 'laptop' })}${btn(t('Konteynerde aç', 'Open in a container'), { icon: 'docker' })}`,
      }),
    }), { meta: t('Terminal yok', 'No terminals') });
  }

  function loading() {
    const steps = [
      ['ok', t('Hub\'a bağlandı', 'Connected to the hub'), ''],
      ['ok', t('ofis-linux bulundu', 'Found ofis-linux'), `<span class="tag info">${t('iroh doğrudan', 'iroh direct')}</span>`],
      ['run', t('Kabuk açılıyor…', 'Opening a shell…'), '<span class="t-meta tx-2">2,1 sn</span>'],
    ];
    return frame(drawer({
      tabs: [['user', 'zsh · kumbara', {}], ['remote', 'ofis-linux', { sel: true, dot: 'sub', dotText: t('bağlanıyor', 'connecting') }]],
      body: `<div class="term focus"><div class="term-h">${ic('laptop', 'xs tx-2')}<b>ofis-linux</b><span class="t-meta tx-2 grow">${t('yol: Otomatik → iroh doğrudan', 'route: Automatic → iroh direct')}</span><span class="st idle"><span class="spin" aria-hidden="true"></span>${t('Bağlanıyor', 'Connecting')}</span></div>
        <div class="col gap-3" style="padding:16px 18px" role="status" aria-live="polite">${steps.map(([s, x, e]) => `<div class="row">${s === 'ok' ? ic('check', 'sm ink-ok') : '<span class="spin" aria-hidden="true"></span>'}<span class="${s === 'ok' ? 'tx-2' : 'w-med'}">${x}</span>${e}</div>`).join('')}
        <div class="col" style="margin-top:8px;gap:8px" aria-hidden="true">${F.skel('40%')}${F.skel('62%')}</div>
        <div class="row" style="margin-top:4px">${btn(t('Vazgeç', 'Cancel'), { sm: true, kind: 'ghost', kbd: 'Esc' })}${btn(t('Bağlantı yolunu seç', 'Choose route'), { sm: true, kind: 'ghost' })}</div></div></div>`,
    }), { meta: t('ofis-linux\'a bağlanıyor', 'Connecting to ofis-linux') });
  }

  function error() {
    const exited = [
      o('', `${P('~/kod/kumbara')}pnpm build`),
      o('tx2', `vite v7.1 building for production…`),
      o('', `<span class="terr">✗</span> [vite]: Rollup failed to resolve import "../olay" from "src/sepet/sepet.ts".`),
      o('tx2', `    at viteResolve (node_modules/vite/dist/node.js:6512:17)`),
      o('', `<span class="terr">ELIFECYCLE</span> Command failed with exit code 1.`),
    ].join('');
    return frame(drawer({
      grid: 'grid-template-columns: 1fr 1fr',
      tabs: [['user', 'zsh · kumbara', { sel: true, dot: 'err', dotText: t('hata ile çıktı', 'exited with error') }], ['remote', 'ofis-linux', { dot: 'err', dotText: t('bağlantı koptu', 'disconnected') }], ['docker', 'kumbara-db', {}]],
      body: term({
        title: 'zsh · kumbara', meta: 'pnpm build', focus: true, status: st('err', t('Çıkış kodu 1', 'Exit code 1')), lines: exited,
        banner: `<div class="term-ro err" role="alert">${ic('alert', 'xs')}<span>${t('Süreç 1 koduyla çıktı.', 'The process exited with code 1.')}</span>${btn(t('Yeniden çalıştır', 'Run again'), { sm: true, kbd: '⌘R' })}${btn(t('Hatayı ajana ver', 'Give the error to an agent'), { sm: true, kind: 'ghost', kbd: '⌘L' })}</div>`,
      }) + `<div class="term"><div class="term-h">${ic('laptop', 'xs tx-2')}<b>ofis-linux</b><span class="t-meta tx-2 grow ell">${t('yol: iroh röle', 'route: iroh relay')}</span>${st('err', t('Bağlantı koptu', 'Disconnected'))}</div>
        ${F.empty({ icon: 'wifi', tone: 'err', title: t('ofis-linux ile bağlantı koptu', 'Lost the connection to ofis-linux'), text: t('Kabuk orada çalışmaya devam ediyor; bağlanınca kaldığı yerden görünür. 40 sn önce koptu, yeniden deniyor (2/5).', 'The shell keeps running there; it reappears where it was once connected. Lost 40 s ago, retrying (2/5).'), acts: `${btn(t('Şimdi bağlan', 'Reconnect now'), { sm: true, kind: 'primary' })}${btn(t('Bağlantı yolunu seç', 'Choose route'), { sm: true })}` })}</div>`,
    }), { meta: t('1 terminal hata ile çıktı · 1 bağlantı koptu', '1 terminal exited with an error · 1 connection lost'), bell: 3 });
  }

  /** Giriş terminali 0 dışında bir kodla bitti: bant girişin tamamlanmadığını söyler, "Tekrar dene" aynı girişi
      aynı sekmede yeniden başlatır (hub'ın term.rerun'u). Yanında bir konteyner kabuğu: kendi simgesi, kabın adı. */
  function signInFailed() {
    const lines = [
      o('tx2', t('Claude Code · giriş', 'Claude Code · sign-in')),
      o('', t('Tarayıcıda giriş sayfası açıldı; yanıt bekleniyor…', 'Opened the sign-in page in the browser; waiting for the answer…')),
      o('', `<span class="terr">✗</span> ${t('Giriş yanıtı gelmedi (zaman aşımı).', 'No answer to the sign-in (timed out).')}`),
    ].join('');
    return frame(drawer({
      tabs: [['user', 'zsh · kumbara', {}], ['user', t('İş · Claude', 'Work · Claude'), { sel: true, dot: 'err', dotText: t('hata ile çıktı', 'exited with error') }], ['docker', 'kumbara-db', {}]],
      body: term({
        title: t('İş · Claude', 'Work · Claude'), meta: t('giriş', 'sign-in'), focus: true, status: st('err', t('Çıkış kodu 1', 'Exit code 1')), lines,
        banner: `<div class="term-ro err" role="alert">${ic('alert', 'xs')}<span>${t('Giriş tamamlanmadı: süreç 1 koduyla çıktı.', 'The sign-in did not finish: the process exited with code 1.')}</span>${btn(t('Tekrar dene', 'Try again'), { sm: true, kbd: '⌘R' })}${btn(t('Hatayı ajana ver', 'Give the error to an agent'), { sm: true, kind: 'ghost', kbd: '⌘L' })}</div>`,
      }),
    }), { meta: t('Giriş tamamlanmadı · Tekrar dene aynı sekmede yeniden başlatır', 'The sign-in did not finish · Try again starts it again in the same tab') });
  }

  function many() {
    const dbLines = [
      o('', `${P('kumbara-db')}psql -U uygulama kumbara`),
      o('tx2', `psql (17.2)`),
      o('', `kumbara=# <span class="tq">select</span> count(*) <span class="tq">from</span> sepet;`),
      o('', ` count `), o('', `-------`), o('', `  1284`),
      o('', `kumbara=# <span class="tcur"></span>`),
    ].join('');
    const remote = [
      o('', `${P('ofis-linux:~/kod/kumbara')}cargo bench --bench karo`),
      o('tx2', `   Compiling karo v0.3.1`),
      o('', `karo/oku_1k    time: [<span class="tin">2.41 ms</span> 2.44 ms 2.48 ms]`),
      o('', `karo/oku_10k   time: [<span class="tin">23.9 ms</span> 24.1 ms 24.6 ms]`),
    ].join('');
    const t3 = [o('', `${P('~/kod/kumbara')}git status -sb`), o('', `## <span class="tok">ajan/odeme-akisi</span>...origin/ajan/odeme-akisi [ahead 3]`), o('', ` M src/sepet/sepet.ts`), o('', ` M src/para/yuvarla.ts`), o('', `<span class="tcur"></span>`)].join('');
    const tabsList = [
      ['user', 'zsh · kumbara', { sel: true }],
      ['agent', t('Ödeme akışı · pnpm test', 'Checkout flow · pnpm test'), { a: A('odeme'), dot: 'run c1', dotText: t('çalışıyor', 'running') }],
      ['agent', t('Fatura · tsc -w', 'Invoice · tsc -w'), { a: { c: 'c3', ini: 'FT' }, dot: 'run c3', dotText: t('çalışıyor', 'running') }],
      ['remote', 'ofis-linux', {}],
      ['docker', 'kumbara-db', {}],
      ['docker', 'kumbara-redis', {}],
    ];
    return frame(drawer({
      max: true, tabs: tabsList, more: `<button type="button" class="btn ghost sm" style="align-self:center">+8<span class="sr-only"> ${t('terminal daha', 'more terminals')}</span></button>`,
      grid: 'grid-template-columns: 1fr 1fr; grid-template-rows: 1fr 1fr',
      body: term({ title: 'zsh · kumbara', meta: '~/kod/kumbara', focus: true, lines: t3 })
        + agentTerm('run')
        + term({ title: 'kumbara-db', icon: ic('docker', 'xs tx-2'), meta: `postgres:17 · ${t('konteyner', 'container')}`, status: `<span class="tag ok">${t('sağlıklı', 'healthy')}</span>`, lines: dbLines })
        + term({ title: 'ofis-linux', icon: ic('laptop', 'xs tx-2'), meta: t('yol: iroh doğrudan', 'route: iroh direct'), status: `<span class="tag info">iroh</span>`, lines: remote }),
    }), { max: true, meta: t('Çekmece büyütüldü · 14 terminal · 3\'ü ajanların · 4 bölme', 'Drawer maximised · 14 terminals · 3 by agents · 4 panes'), bell: 9, rail: { chats: D.CHATS.concat(D.MANY), counts: { bekleyenler: 9, inceleme: 23 } } });
  }

  function side() {
    return frame(drawer({
      side: true, grid: 'grid-template-rows: 1fr 1fr', tabs: TABS().slice(0, 2),
      more: `<button type="button" class="btn ghost sm" style="align-self:center">+2<span class="sr-only"> ${t('terminal daha', 'more terminals')}</span></button>`,
      body: term({ title: 'zsh · kumbara', meta: '~/kod/kumbara', focus: true, lines: userLines() })
        + agentTerm('run'),
    }), { side: true, meta: t('Çekmece sağda · yeri pencere başına saklanır', 'Drawer on the right · position is saved per window') });
  }

  const agentTab = (dot) => ['agent', t('Ödeme akışı · ', 'Checkout flow · ') + dot[0], Object.assign({ a: A('odeme'), sel: true }, dot[1])];

  /** Ajan sekmesi seçili, ajanın komutu sürüyor (busy). */
  function agentRun() {
    return frame(drawer({
      tabs: [['user', 'zsh · kumbara', {}], agentTab(['pnpm test', { dot: 'run c1', dotText: t('çalışıyor', 'running') }]), ['remote', 'ofis-linux', {}]],
      body: agentTerm('run', { focus: true }),
    }), { meta: t('Ajanın terminali · salt okunur · komut sürüyor', 'The agent\'s terminal · read-only · a command is running') });
  }

  /** Ajan kapandı: sekme çıkışıyla kalır, kapatılana kadar. */
  function agentEnded() {
    return frame(drawer({
      tabs: [['user', 'zsh · kumbara', {}], agentTab(['pnpm test', { dot: 'idle', dotText: t('ajan kapandı', 'agent ended') }]), ['remote', 'ofis-linux', {}]],
      body: agentTerm('ended', { focus: true, acts: ib('x', t('Terminali kapat', 'Close terminal'), { sm: true }) }),
    }), { meta: t('Ajan kapandı · sekme kapatılana kadar kalır', 'The agent ended · the tab stays until it is closed') });
  }

  /** Kapatılan ajan terminali, ajanın sonraki komutuyla yeni ve boş açılır. */
  function agentAgain() {
    return frame(drawer({
      tabs: [['user', 'zsh · kumbara', {}], agentTab(['git status', {}]), ['remote', 'ofis-linux', {}]],
      body: agentTerm('fresh', { focus: true }),
    }), { meta: t('Ajan terminali yeniden açıldı · yalnız kapattıktan sonraki komutlar', 'The agent\'s terminal opened again · only the commands after it was closed') })
      + F.note(t('Kapatılan ajan terminali, ajanın sonraki komutunda yeni bir sekme olarak boş açılır. Önceki çıktı geri gelmez; sohbetteki araç kartlarında durur.', 'A closed agent terminal opens again, empty, as a new tab with the agent\'s next command. Earlier output does not come back; it stays in the chat\'s tool cards.'), 'left:720px;top:780px;max-width:420px');
  }

  // Çekmecenin ve terminal bölmesinin stili; ekran 04'ün "ipucu, yan yana" durumu da çekmeceyi çizer (F.termDrawer).
  const DRAWER_CSS = `
      .drawer { height: var(--h-drawer, 240px); height: 330px; flex: none; margin: var(--s2); margin-top: var(--s2); background: var(--bg-2); border: 1px solid var(--line-1); border-radius: var(--r-lg); display: flex; flex-direction: column; overflow: hidden; }
      .drawer.max { height: auto; flex: 1; min-height: 0; }
      .drawer.side { height: auto; margin: var(--s2); }
      .dr-h { display: flex; align-items: center; gap: 6px; height: 36px; padding: 0 6px 0 4px; border-bottom: 1px solid var(--line-1); flex: none; min-width: 0; }
      .dr-tabs { display: flex; align-items: stretch; height: 100%; min-width: 0; overflow: hidden; flex: 1; }
      .dr-tab { display: flex; align-items: center; gap: 6px; padding: 0 10px; color: var(--tx-2); white-space: nowrap; position: relative; flex: none; max-width: 230px; font-size: var(--t-meta); font-weight: var(--w-medium); }
      .dr-tab[aria-selected="true"] { color: var(--tx-1); }
      .dr-tab[aria-selected="true"]::after { content: ""; position: absolute; left: 8px; right: 8px; bottom: 0; height: 2px; border-radius: 2px; background: var(--ember); }
      .dr-tab .dot { width: 6px; height: 6px; box-shadow: none; }
      .dr-acts { display: flex; align-items: center; gap: 1px; flex: none; margin-left: auto; }
      .dr-b { flex: 1; min-height: 0; display: grid; gap: 1px; background: var(--line-1); }
      .term { background: var(--bg-1); display: flex; flex-direction: column; min-height: 0; min-width: 0; }
      .term.focus { box-shadow: inset 0 0 0 1px var(--line-3); }
      .term-h { display: flex; align-items: center; gap: 8px; height: 30px; padding: 0 8px 0 10px; border-bottom: 1px solid var(--line-1); flex: none; min-width: 0; font-size: var(--t-meta); }
      .term-ro { display: flex; align-items: center; gap: 8px; padding: 6px 10px; background: var(--bg-3); border-bottom: 1px solid var(--line-1); font-size: var(--t-meta); color: var(--tx-2); flex: none; flex-wrap: wrap; }
      .term-ro > span { flex: 1 1 200px; min-width: 0; }
      .term-ro.err { background: var(--err-soft); color: var(--tx-1); }
      .term-ro.err > .ic { color: var(--err); }
      .tout { flex: 1; min-height: 0; overflow: hidden; padding: 8px 12px; font: var(--t-code)/var(--lh-code) var(--font-mono); color: var(--tx-1); white-space: pre; }
      .tout .tx2 { color: var(--tx-2); }
      .tp { color: var(--a2); } .tq { color: var(--ember-ink); } .tu { color: var(--info); text-decoration: underline; }
      .tcmd { font-weight: 700; } .tcmd ~ .tcmd { margin-top: 4px; }
      .tout .kbd, .term-ro .kbd { vertical-align: 1px; }
      .tok { color: var(--ok); } .terr { color: var(--err); } .tin { color: var(--info); } .tw { color: var(--halt); }
      .tcur { display: inline-block; width: 8px; height: 15px; background: var(--tx-1); vertical-align: -2px; }
      .drawer .empty { padding: var(--s4); }
      .drawer.side .dr-tab { flex: 0 1 auto; min-width: 0; }
  `;
  F.termDrawer = { drawer, term, userLines, CSS: DRAWER_CSS };

  F.screen({
    id: 'terminal', no: '16', title: ['Terminal', 'Terminal'],
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'giris-hata', 'cok', 'sag', 'ajan', 'ajan-bitti', 'ajan-yeniden'],
    extra: { 'giris-hata': ['Giriş tamamlanmadı', 'Sign-in did not finish'], sag: ['Çekmece sağda', 'Drawer on the right'], ajan: ['Ajan komutu sürüyor', 'Agent command running'], 'ajan-bitti': ['Ajan kapandı', 'Agent ended'], 'ajan-yeniden': ['Kapatılıp yeniden açıldı', 'Closed, then opened again'] },
    css: F.codeView.CSS + `
      .tup { flex: 1; min-height: 0; display: flex; }
      .tup .kwrap { flex: 1; padding-bottom: 0; }
      .tside { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 480px; }
      .tside .kwrap { padding-right: 0; }
    ` + DRAWER_CSS,
    render: s => ({ normal, bos: empty, yukleniyor: loading, hata: error, 'giris-hata': signInFailed, cok: many, sag: side, ajan: agentRun, 'ajan-bitti': agentEnded, 'ajan-yeniden': agentAgain })[s](),
  });
})();
