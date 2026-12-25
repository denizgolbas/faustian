/* 10 · Bekleyenler (⌘I): senden ne bekleniyorsa tek kuyrukta. İzin, soru, hata, dolan hesap, alt ajan isteği.
   Kuyruk listesi odaktayken: J/K gezin, Y bir kez izin ver, A hep, N reddet, S sor, R cevap yaz, ↵ sohbeti aç.
   Burada verilen cevap sohbetteki kartı da kapatır (ve tersi). Seni bekleyen alt sohbet hiç gizlenmez (plan/16). */
(function () {
  const { t, ic, k, btn, ib, st, D, esc } = F;

  const css = `
  .wq { flex: 1; min-height: 0; display: grid; grid-template-columns: 400px minmax(0, 1fr); }
  .wq-list { border-right: 1px solid var(--line-1); display: flex; flex-direction: column; min-height: 0; background: var(--bg-1); }
  .wq-list .lb { flex: 1; min-height: 0; overflow: hidden; padding: 6px; display: flex; flex-direction: column; gap: 2px; }
  .lb [role=group] { display: flex; flex-direction: column; gap: 2px; }
  .wq-grp { padding: 10px 10px 4px; font-size: var(--t-meta); font-weight: var(--w-semi); color: var(--tx-2); display: flex; gap: 6px; align-items: center; }
  .qi { display: grid; grid-template-columns: 22px minmax(0, 1fr) auto; gap: 2px 10px; padding: 8px 10px; border-radius: var(--r-md); border: 1px solid transparent; position: relative; }
  .qi:hover { background: var(--bg-2); }
  .qi[aria-selected="true"] { background: var(--bg-2); border-color: var(--line-3); }
  .qi[aria-selected="true"]::before { content: ""; position: absolute; left: -6px; top: 10px; bottom: 10px; width: 3px; border-radius: 0 3px 3px 0; background: var(--ember); }
  .qi .av { grid-row: 1 / 3; margin-top: 1px; }
  .qi .tt { font-weight: var(--w-medium); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .qi .sub { grid-column: 2 / 4; font-size: var(--t-meta); color: var(--tx-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .qi .when { font-size: var(--t-meta); color: var(--tx-3); white-space: nowrap; }
  .qi.done { opacity: .75; }
  .wq-foot { border-top: 1px solid var(--line-1); padding: 8px 12px; display: flex; flex-wrap: wrap; gap: 6px 12px; font-size: var(--t-meta); color: var(--tx-2); }
  .wq-foot span { display: inline-flex; gap: 4px; align-items: center; }
  .wq-det { min-height: 0; overflow: hidden; display: flex; flex-direction: column; }
  .wq-det .in { padding: 20px 28px; display: flex; flex-direction: column; gap: 16px; max-width: 820px; width: 100%; min-height: 0; }
  .wq-ctx { border: 1px solid var(--line-1); border-radius: var(--r-md); background: var(--bg-2); padding: 12px 14px; display: flex; flex-direction: column; gap: 8px; font-size: var(--t-ui); }
  .wq-path { display: inline-flex; align-items: center; gap: 6px; color: var(--tx-2); font-size: var(--t-meta); flex-wrap: wrap; }
  .wq-det .perm { padding: 16px; gap: 12px; }
  .wq-det .perm .what { font-size: 13px; }
  .wq-also { font-size: var(--t-meta); color: var(--tx-2); display: flex; gap: 6px; align-items: center; }
  .banner { flex-wrap: nowrap; }
  .banner > span:not(.end) { flex: 1 1 auto; min-width: 0; }
  .wq-grid { flex: 1; min-height: 0; overflow: hidden; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; padding: 8px; align-content: start; }
  .wq-grid .qi { background: var(--bg-2); border-color: var(--line-1); }
  .wq-grid .qi[aria-selected="true"] { border-color: var(--focus); box-shadow: inset 0 0 0 1px var(--focus); }
  `;

  // Uydurma kuyruk. kind: perm | q | err | limit | net | write
  const Q = () => [
    { id: 'q1', chat: 'test', kind: 'perm', title: t('Komut çalıştırmak istiyor', 'Wants to run a command'), sub: 'pnpm test --filter api -- odeme', risk: 'low', when: t('2 dk', '2 min') },
    { id: 'q2', chat: 'belge', child: t('Örnek kodlar', 'Code samples'), kind: 'write', title: t('Dosya yazmak istiyor', 'Wants to write a file'), sub: 'docs/ornekler/odeme.md', risk: 'mid', when: t('4 dk', '4 min') },
    { id: 'q3', chat: 'notlar', kind: 'q', title: t('Soru: notlar kime göre?', 'Question: notes for whom?'), sub: t('Kullanıcıya göre mi, geliştiriciye göre mi', 'For users or for developers'), when: t('6 dk', '6 min') },
    { id: 'q4', chat: 'harita', kind: 'net', title: t('Ağa çıkmak istiyor', 'Wants network access'), sub: 'https://karo.ornek-harita.dev/12/2/1.png', risk: 'mid', when: t('9 dk', '9 min') },
    { id: 'q5', chat: 'bagimlilik', kind: 'limit', title: t('Hesap limiti doldu', 'Account limit reached'), sub: t('İş · Codex · 19:50\'de açılır', 'Work · Codex · resets 19:50'), when: t('12 dk', '12 min') },
    { id: 'q6', chat: 'onbellek', kind: 'halt', title: t('Yarım kaldı', 'Interrupted'), sub: t('Uygulama kapandı · ofis-linux', 'App closed · ofis-linux'), when: t('1 sa', '1 h') },
  ];
  const KIND = {
    perm: ['terminal', 'wait'], write: ['pencil', 'wait'], net: ['globe', 'wait'], q: ['question', 'wait'], limit: ['clock', 'limit'], halt: ['pause', 'halt'], err: ['alert', 'err'],
  };
  const riskTag = r => (r === 'low' ? `<span class="risk low">${ic('shield', 'xs')}${t('Düşük risk', 'Low risk')}</span>` : r === 'mid' ? `<span class="risk mid">${ic('shield', 'xs')}${t('Orta risk', 'Medium risk')}</span>` : r === 'high' ? `<span class="risk high">${ic('alert', 'xs')}${t('Yüksek risk', 'High risk')}</span>` : '');

  function item(q, o = {}) {
    const c = D.chat(q.chat) || q.c;
    const [icon, tone] = KIND[q.kind];
    const who = q.child ? `${c.name} › ${q.child}` : c.name;
    return `<div role="option" class="qi ${c.c} ${o.done ? 'done' : ''}" aria-selected="${o.sel ? 'true' : 'false'}" tabindex="${o.sel ? 0 : -1}">
      <span class="av sm ${c.c}" aria-hidden="true">${q.child ? c.ini.slice(0, 1) + '2' : c.ini}</span>
      <span class="tt"><span class="${tone === 'wait' ? 'ink-ember' : tone === 'limit' ? 'ink-info' : tone === 'halt' ? 'ink-halt' : 'ink-err'}" aria-hidden="true">${ic(icon, 'xs')}</span> ${q.title}</span>
      <span class="when"><span class="sr-only">, </span>${q.when}</span>
      <span class="sub"><span class="sr-only">, </span>${who} · ${q.sub}</span>
    </div>`;
  }

  function bar(o = {}) {
    return {
      title: t('Bekleyenler', 'Waiting on you'),
      meta: o.meta !== undefined ? o.meta : t('6 karar bekliyor · en eskisi 1 sa', '6 decisions waiting · oldest 1 h'),
      right: `${F.seg(t('Süz', 'Filter'), [['all', t('Hepsi', 'All')], ['perm', t('İzin', 'Permission')], ['q', t('Soru', 'Question')], ['err', t('Sorun', 'Problem')]], 'all')}
        ${F.seg(t('Kapsam', 'Scope'), [['p', 'kumbara'], ['all', t('Tüm projeler', 'All projects')]], 'all')}
        ${btn(t('Düşük riskli hepsine izin ver', 'Allow all low-risk'), { sm: true, disabled: o.offline, kbd: '⌘⇧Y' })}`,
    };
  }

  const keys = () => `<div class="wq-foot" aria-label="${t('Kuyruk kısayolları', 'Queue shortcuts')}" role="note">
      <span>${k('J')}${k('K')} ${t('gezin', 'move')}</span><span>${k('Y')} ${t('bir kez', 'once')}</span><span>${k('A')} ${t('hep', 'always')}</span><span>${k('N')} ${t('reddet', 'deny')}</span><span>${k('S')} ${t('sor', 'ask')}</span><span>${k('R')} ${t('cevap yaz', 'reply')}</span><span>${k('↵')} ${t('sohbeti aç', 'open chat')}</span>
    </div>`;

  function detail(o = {}) {
    const c = D.chat('test');
    const dis = o.offline;
    return `<section class="wq-det" aria-label="${t('Seçili istek', 'Selected request')}">
      ${o.offline ? `<div class="banner err" role="alert">${ic('alert', 'sm')}<span><b>${t('Şu an cevap verilemiyor.', 'You cannot answer right now.')}</b> ${t('Hub\'a bağlantı yok; cevabın ajana ulaşmaz. Kartlar son bilinen hâliyle duruyor, ajanlar bekliyor.', 'No connection to the hub; your answer would not reach the agent. Cards show their last known state and agents keep waiting.')}</span><span class="end">${btn(t('Şimdi dene', 'Retry now'), { sm: true, kbd: '⌘R' })}</span></div>` : ''}
      <div class="in">
        <div class="row" style="flex-wrap:wrap">${F.av(c, 'lg')}<div class="col"><h2 class="t-h2">${c.name}</h2><span class="wq-path">${ic('folder', 'xs')}kumbara<span class="wt">${ic('branch', 'xs')}<span class="ell">${c.wt}</span></span>· ${c.accName} · ${c.model}</span></div><span class="grow"></span>${btn(t('Sohbeti aç', 'Open chat'), { icon: 'message', kbd: '↵' })}</div>
        <div class="wq-ctx"><span class="label">${t('Bağlam: ajanın son sözü', 'Context: the agent\'s last words')}</span>
          <span>${t('Sahte saat 30 sn ilerlemiyordu, düzelttim. Şimdi yalnız API paketinin testlerini çalıştırıp düzeldiğini görmek istiyorum.', 'The fake clock did not advance 30 s; fixed. Now I want to run only the API package tests to confirm.')}</span></div>
        <div class="perm" role="group" aria-label="${t('İzin isteği: komut çalıştırmak', 'Permission request: run a command')}">
          <div class="hd">${ic('terminal', 'sm')}<span>${t('Komut çalıştırmak istiyor', 'Wants to run a command')}</span><span class="ml-auto"></span>${riskTag('low')}</div>
          <div class="what">pnpm test --filter api -- odeme</div>
          <dl class="kv"><dt>${t('Klasör', 'Folder')}</dt><dd class="mono" style="font-size:12px">~/kod/kumbara/.worktrees/test-onarimi</dd><dt>${t('Neden düşük', 'Why low')}</dt><dd>${t('Yalnız test çalıştırır; ağa çıkmaz, dosya silmez.', 'Only runs tests; no network, deletes nothing.')}</dd><dt>${t('Kip', 'Mode')}</dt><dd>${t('Düzenlemeleri onayla', 'Ask before edits')}</dd></dl>
          <div class="acts">${btn(t('Bir kez izin ver', 'Allow once'), { kind: 'primary', kbd: 'Y', disabled: dis })}${btn(t('Bu komuta hep izin ver', 'Always allow this command'), { kbd: 'A', disabled: dis })}${btn(t('Reddet', 'Deny'), { kind: 'ghost', kbd: 'N', disabled: dis })}<span class="grow"></span>${btn(t('Sor', 'Ask'), { kind: 'ghost', kbd: 'S', disabled: dis, sr: t('neden gerekli', 'why it is needed') })}${btn(t('Cevap yaz', 'Reply'), { kind: 'ghost', kbd: 'R', disabled: dis })}</div>
        </div>
        <div class="col gap-1"><span class="label">${t('Bu sohbette önceki kararların', 'Your earlier decisions in this chat')}</span>
          ${[['check', 'ink-ok', t('Bir kez izin verildi', 'Allowed once'), 'pnpm lint', t('14 dk önce', '14 min ago')], ['check', 'ink-ok', t('Hep izinli', 'Always allowed'), 'git status', t('22 dk önce', '22 min ago')], ['x', 'ink-err', t('Reddedildi', 'Denied'), 'rm -rf node_modules', t('31 dk önce', '31 min ago')]].map(([i, cl, a, cmd, w]) => `<div class="row t-meta"><span class="${cl}">${ic(i, 'xs')}</span><span class="w-med">${a}</span><span class="mono tx-2" style="font-size:11.5px">${cmd}</span><span class="ml-auto tx-3">${w}</span></div>`).join('')}</div>
        <div class="wq-also">${ic('info', 'sm')}<span>${t('Bu kart sohbette de açık; hangisinden cevaplarsan öbürü kapanır. Telefon ve sesli kip aynı kuyruğu görür.', 'This card is also open in the chat; answering either closes the other. The phone and voice mode see the same queue.')}</span></div>
      </div>
    </section>`;
  }

  function page(o = {}) {
    const qs = Q();
    const list = `<section class="wq-list" aria-label="${t('Kuyruk', 'Queue')}">
        <div class="lb" role="listbox" aria-label="${t('Bekleyen kararlar', 'Pending decisions')}">
          <div role="group" aria-labelledby="g1"><div id="g1" class="wq-grp">${t('İzin ve soru', 'Permissions and questions')} · 4</div>
          ${qs.slice(0, 4).map((q, i) => item(q, { sel: i === 0 })).join('')}</div>
          <div role="group" aria-labelledby="g2"><div id="g2" class="wq-grp">${t('Sorunlar', 'Problems')} · 2</div>
          ${qs.slice(4).map(q => item(q)).join('')}</div>
        </div>${keys()}</section>`;
    return F.win({
      rail: { active: 'bekleyenler', current: 'test', counts: { bekleyenler: 6, inceleme: 7 } },
      titlebar: { bell: 2, phone: o.offline ? `<span class="st err">${ic('alert')}${t('Hub bağlantısı yok', 'Hub disconnected')}</span>` : undefined },
      bar: bar(o),
      body: `<div class="wq">${list}${detail(o)}</div>`,
    });
  }

  function empty() {
    return F.win({
      rail: { active: 'bekleyenler', counts: { bekleyenler: 0, inceleme: 7 }, chats: D.CHATS.filter(c => !['test', 'notlar', 'belge'].includes(c.id)) }, titlebar: {},
      bar: bar({ meta: t('Bekleyen karar yok', 'Nothing waiting'), offline: true }),
      body: F.empty({
        icon: 'check', tone: 'ok', title: t('Her şey yolunda', 'All clear'),
        text: t('Seni bekleyen izin ya da soru yok. 3 ajan çalışıyor; biri bir şey isterse burada, sohbetinde ve bildirimde aynı anda görünür.', 'No permission or question is waiting. 3 agents are working; if one needs something it shows here, in its chat and as a notification at once.'),
        acts: `${btn(t('Ajanlara dön', 'Back to agents'), { kbd: '⌃⌘2' })}${btn(t('İzin kurallarını düzenle', 'Edit permission rules'), { kind: 'ghost' })}`,
      }),
    });
  }

  function loading() {
    return F.win({
      rail: { active: 'bekleyenler', counts: { bekleyenler: 6, inceleme: 7 } }, titlebar: {},
      bar: bar({ meta: t('Kuyruk yükleniyor…', 'Loading queue…') }),
      body: `<div class="wq"><section class="wq-list" aria-label="${t('Kuyruk', 'Queue')}" aria-busy="true">${F.loadingBlock(t('Kuyruk yükleniyor', 'Loading queue'))}</section><section class="wq-det" aria-label="${t('Seçili istek', 'Selected request')}" aria-busy="true">${F.loadingBlock(t('İstek yükleniyor', 'Loading request'))}</section></div>`,
    });
  }

  function many() {
    const names = D.CHATS.concat(D.MANY);
    const kinds = ['perm', 'write', 'q', 'net', 'perm', 'limit', 'err', 'perm', 'halt', 'write'];
    const subs = { perm: 'pnpm test', write: 'src/…/ayarlar.ts', q: t('İki seçenek', 'Two options'), net: 'https://api.ornek.dev', limit: t('İş · Codex', 'Work · Codex'), err: t('API hatası 529 · 3 deneme', 'API error 529 · 3 tries'), halt: t('Ajan durdu', 'Agent stopped') };
    const titles = { perm: t('Komut çalıştırmak istiyor', 'Wants to run a command'), write: t('Dosya yazmak istiyor', 'Wants to write a file'), q: t('Soru soruyor', 'Asking a question'), net: t('Ağa çıkmak istiyor', 'Wants network access'), limit: t('Hesap limiti doldu', 'Account limit reached'), err: t('Hata', 'Error'), halt: t('Yarım kaldı', 'Interrupted') };
    const groups = D.PROJECTS.map((p, gi) => {
      const items = Array.from({ length: 10 }, (_, i) => {
        const c = names[(gi * 10 + i) % names.length];
        const kd = kinds[(i + gi) % kinds.length];
        return item({ chat: null, c, kind: kd, title: titles[kd], sub: subs[kd], risk: 'low', when: `${(i + 1) * 3 + gi} ${t('dk', 'min')}` }, { sel: gi === 0 && i === 0 });
      }).join('');
      return `<section class="col" style="min-height:0" aria-labelledby="gp${gi}"><div class="wq-grp" id="gp${gi}"><span class="mark ${p.c}" aria-hidden="true">${p.mark}</span>${p.name} · 10</div><div role="listbox" aria-labelledby="gp${gi}" class="col" style="gap:4px;overflow:hidden">${items}</div></section>`;
    }).join('');
    return F.win({
      rail: { active: 'bekleyenler', current: 'test', chats: D.CHATS.concat(D.MANY), counts: { bekleyenler: 30, inceleme: 23 } }, titlebar: { bell: 9 },
      bar: bar({ meta: t('30 karar bekliyor · 3 proje · en eskisi 2 sa', '30 decisions waiting · 3 projects · oldest 2 h') }),
      body: `<div class="banner wait">${ic('inbox', 'sm')}<span>${t('Çok sayıda istek var. Projeye göre gruplandı; düşük riskli 14 isteği tek seferde onaylayabilirsin.', 'Many requests. Grouped by project; you can approve the 14 low-risk ones at once.')}</span><span class="end">${btn(t('Düşük riskli 14 isteğe izin ver', 'Allow 14 low-risk requests'), { sm: true, kind: 'primary', kbd: '⌘⇧Y' })}${btn(t('Ajana göre grupla', 'Group by agent'), { sm: true, kind: 'ghost' })}</span></div>
        <div class="wq-grid">${groups}</div>${keys()}`,
    });
  }

  F.screen({
    id: 'bekleyenler', no: '10', title: ['Bekleyenler', 'Waiting on you'], css,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok'],
    render: s => ({ normal: () => page(), bos: empty, yukleniyor: loading, hata: () => page({ offline: true, meta: t('Çevrimdışı · son bilinen 6 karar', 'Offline · last known 6 decisions') }), cok: many })[s](),
  });
})();
