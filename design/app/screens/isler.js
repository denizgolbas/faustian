/* 12 · İşler: zamanlanmış ajan işleri, çalışma geçmişi ve kurallar. Limit dolunca iş düşmez, kuyrukta bekler (sessiz düşüş yok). */
(function () {
  const { t, ic, k, btn, ib, st, D } = F;

  const css = `
  .banner { flex-wrap: nowrap; }
  .banner > span:not(.end) { flex: 1 1 auto; min-width: 0; }
  .jb { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 420px; }
  .jb-main { min-width: 0; min-height: 0; overflow: hidden; display: flex; flex-direction: column; }
  .jb-main .tbl { table-layout: fixed; }
  .jb-main .tbl td { overflow: hidden; }
  .jb-name { display: flex; flex-direction: column; min-width: 0; }
  .jb-name .s { font-size: var(--t-meta); color: var(--tx-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tbl tr.sel td { background: var(--bg-3); }
  .tbl tr.sel td:first-child { box-shadow: inset 3px 0 0 var(--ember); }
  .tbl tr.off td { color: var(--tx-2); }
  .jb-det { border-left: 1px solid var(--line-1); background: var(--bg-2); min-height: 0; overflow: hidden; display: flex; flex-direction: column; }
  .jb-det .in { padding: 16px; display: flex; flex-direction: column; gap: 14px; min-height: 0; }
  .jb-prompt { background: var(--bg-1); border: 1px solid var(--line-1); border-radius: var(--r-sm); padding: 8px 10px; font-size: var(--t-ui); color: var(--tx-1); }
  .runs { display: flex; flex-direction: column; }
  .runs .r { display: grid; grid-template-columns: 16px minmax(0, 1fr) auto auto; gap: 8px; align-items: center; min-height: 28px; font-size: var(--t-meta); border-bottom: 1px solid var(--line-1); }
  .log { font: 11.5px/18px var(--font-mono); background: var(--bg-1); border: 1px solid var(--line-1); border-radius: var(--r-sm); padding: 8px 10px; white-space: pre-wrap; word-break: break-word; overflow: hidden; color: var(--tx-1); }
  .log .e { color: var(--err); }
  .log .d { color: var(--tx-2); }
  .tpl { display: grid; grid-template-columns: repeat(3, 220px); gap: 10px; margin-top: 18px; text-align: left; }
  .tpl .card { padding: 12px; display: flex; flex-direction: column; gap: 4px; }
  `;

  const JOBS = () => [
    { id: 'gece', name: t('Gece testleri', 'Nightly tests'), sched: t('Her gün 02:00', 'Every day 02:00'), who: 'ic', next: t('Yarın 02:00', 'Tomorrow 02:00'), last: ['done', t('Başarılı · 6 dk', 'Succeeded · 6 min')], on: true },
    { id: 'tarama', name: t('Bağımlılık taraması', 'Dependency audit'), sched: t('Pazartesi 09:00', 'Mondays 09:00'), who: 'ix', next: t('19:50 (kuyrukta)', '19:50 (queued)'), last: ['limit', t('Kuyrukta · limit doldu', 'Queued · limit reached')], on: true },
    { id: 'ozet', name: t('Sabah özeti', 'Morning summary'), sched: t('Hafta içi 08:30', 'Weekdays 08:30'), who: 'ds', next: t('Pzt 08:30', 'Mon 08:30'), last: ['done', t('Başarılı · 1 dk', 'Succeeded · 1 min')], on: true },
    { id: 'pr', name: t('PR inceleme turu', 'PR review round'), sched: t('Her saat başı', 'Every hour'), who: 'kc', next: t('15:00', '15:00'), last: ['run', t('Çalışıyor · 3 dk', 'Running · 3 min')], on: true },
    { id: 'dal', name: t('Eski dalları temizle', 'Prune stale branches'), sched: t('Ayın 1\'i 10:00', '1st of month 10:00'), who: 'kc', next: t('Kapalı', 'Off'), last: ['idle', t('Hiç çalışmadı', 'Never ran')], on: false },
  ];

  function row(j, sel, o = {}) {
    const a = D.acc(j.who);
    const last = o.fail && j.id === 'gece' ? ['err', t('Başarısız · 2 test düştü', 'Failed · 2 tests failed')] : j.last;
    return `<tr class="${sel ? 'sel' : ''} ${j.on ? '' : 'off'}" ${sel ? 'aria-selected="true"' : ''}>
      <td><span class="jb-name"><button type="button" class="ell w-med" style="display:block;max-width:100%;text-align:left">${j.name}</button><span class="s">${j.sched} · ${a.name}</span></span></td>
      <td><span class="t-meta">${j.next}</span></td>
      <td>${st(last[0], last[1])}</td>
      <td>${F.toggle(t(`${F.stripTags(j.name)} açık`, `${F.stripTags(j.name)} enabled`), j.on)}</td>
    </tr>`;
  }
  function table(jobs, o = {}) {
    return `<table class="tbl" aria-label="${t('Zamanlanmış işler', 'Scheduled jobs')}"><colgroup><col><col style="width:150px"><col style="width:220px"><col style="width:64px"></colgroup>
      <thead><tr><th>${t('İş', 'Job')}</th><th>${t('Sıradaki', 'Next run')}</th><th>${t('Son çalışma', 'Last run')}</th><th>${t('Açık', 'On')}</th></tr></thead>
      <tbody>${jobs.map((j, i) => row(j, i === 0, o)).join('')}</tbody></table>`;
  }

  function detail(o = {}) {
    const a = D.acc('ic');
    const runs = [
      o.fail ? ['alert', 'ink-err', t('Bugün 02:00', 'Today 02:00'), t('2 test düştü', '2 tests failed'), '7 dk'] : ['check', 'ink-ok', t('Bugün 02:00', 'Today 02:00'), t('412 test geçti', '412 tests passed'), '6 dk'],
      ['check', 'ink-ok', t('Dün 02:00', 'Yesterday 02:00'), t('412 test geçti', '412 tests passed'), '6 dk'],
      ['clock', 'ink-info', t('23 Ara 02:00', 'Dec 23 02:00'), t('Kuyrukta bekledi, 07:00\'de çalıştı', 'Waited in queue, ran at 07:00'), '6 dk'],
      ['check', 'ink-ok', t('22 Ara 02:00', 'Dec 22 02:00'), t('410 test geçti', '410 tests passed'), '5 dk'],
    ];
    return `<aside class="jb-det" aria-label="${t('İş ayrıntısı', 'Job details')}"><div class="in">
      <div class="row"><h2 class="t-h3">${t('Gece testleri', 'Nightly tests')}</h2><span class="grow"></span>${btn(t('Şimdi çalıştır', 'Run now'), { sm: true, icon: 'play', kbd: '⌘↵' })}${ib('more', t('İş menüsü', 'Job menu'), { sm: true, popup: 'menu' })}</div>
      ${o.fail ? `<div class="errbox">${ic('alert')}<div class="col gap-1"><b>${t('Son çalışma başarısız: 2 test düştü', 'Last run failed: 2 tests failed')}</b><span class="t-meta tx-2">${t('Bugün 02:00 · 7 dk · sohbeti açık, ajan nedenini yazdı', 'Today 02:00 · 7 min · chat open, the agent wrote why')}</span>
        <div class="log" role="log" aria-label="${t('Çalışma kaydı', 'Run log')}"><span class="d">02:06:41</span> pnpm test --filter api
<span class="d">02:07:12</span> <span class="e">✗ odeme › indirim kodu toplamı yeniden hesaplar</span>
<span class="d">02:07:12</span> <span class="e">✗ odeme › fatura kuruşu sepetle aynı</span>
<span class="d">02:07:13</span> 410 ${t('geçti', 'passed')}, 2 ${t('düştü', 'failed')}</div>
        <div class="row" style="margin-top:4px;flex-wrap:wrap">${btn(t('Ajana düzelttir', 'Have an agent fix it'), { sm: true, kind: 'primary' })}${btn(t('Sohbeti aç', 'Open chat'), { sm: true })}${btn(t('Yeniden çalıştır', 'Run again'), { sm: true, kind: 'ghost' })}</div></div></div>` : ''}
      <div class="col gap-1"><span class="label">${t('Ajana verilen iş', 'Task for the agent')}</span><div class="jb-prompt">${t('Bütün test paketini çalıştır. Düşen test varsa nedenini bul, düzeltmeyi yeni bir dalda öner; birleştirme.', 'Run the full test suite. If a test fails, find out why and propose a fix on a new branch; do not merge.')}</div></div>
      <dl class="kv"><dt>${t('Zaman', 'Schedule')}</dt><dd>${t('Her gün 02:00', 'Every day 02:00')} <span class="mono tx-2" style="font-size:11.5px">0 2 * * *</span></dd><dt>${t('Proje', 'Project')}</dt><dd>kumbara · <span class="tx-2">${t('worktree: Otomatik', 'worktree: Automatic')}</span></dd><dt>${t('Bilgisayar', 'Computer')}</dt><dd>${t('Bu Mac', 'This Mac')}</dd></dl>
      <div class="col gap-1"><span class="label">${t('Hesap ve model · kullanılan', 'Account and model · in use')}</span><div class="row">${F.select(t('Hesap', 'Account'), a.name, { hideLabel: true })}${F.select(t('Model', 'Model'), a.model, { hideLabel: true })}</div></div>
      <div class="col gap-1"><span class="label">${t('Kurallar', 'Rules')}</span>
        ${F.select(t('Limit dolunca', 'When the limit is reached'), t('Kuyrukta beklet, açılınca çalıştır', 'Keep in queue, run when it resets'))}
        ${F.select(t('Bilgisayar uyurken', 'While the computer sleeps'), t('Uyanınca bir kez çalıştır', 'Run once on wake'))}
        ${F.select(t('Bildirim', 'Notify'), t('Yalnız başarısız olursa', 'Only on failure'))}</div>
      <div class="col"><span class="label" style="margin-bottom:4px">${t('Son çalışmalar', 'Recent runs')}</span><div class="runs">
        ${runs.map(([i, cl, w, r, d]) => `<div class="r"><span class="${cl}">${ic(i, 'xs')}</span><span class="ell">${w} · ${r}</span><span class="tx-2 num">${d}</span>${btn(t('Sohbet', 'Chat'), { sm: true, kind: 'ghost', sr: w })}</div>`).join('')}</div></div>
    </div></aside>`;
  }

  function bar(o = {}) {
    return {
      title: t('İşler', 'Jobs'),
      meta: o.meta !== undefined ? o.meta : t('5 iş · 4 açık · 1 kuyrukta (limit)', '5 jobs · 4 on · 1 queued (limit)'),
      right: `${F.seg(t('Görünüm', 'View'), [['list', t('Liste', 'List'), 'list'], ['cal', t('Takvim', 'Calendar'), 'calendar']], 'list')}${btn(t('Yeni iş', 'New job'), { sm: true, icon: 'plus', kbd: '⌥⌘N' })}`,
    };
  }

  function page(o = {}) {
    return F.win({
      rail: { active: 'isler', current: 'odeme' }, titlebar: { bell: o.fail ? 3 : 2 },
      bar: bar(o),
      body: `<div class="jb"><section class="jb-main" aria-label="${t('İş listesi', 'Job list')}">${o.banner || ''}${o.main || table(JOBS(), o)}
        ${o.main ? '' : `<div class="banner info" style="border-top:1px solid var(--line-1);margin-top:auto">${ic('info', 'sm')}<span>${t('Bir iş, hesabın limiti dolduğunda düşmez: kuyrukta bekler ve limit açılınca çalışır. Neden beklediği satırında yazar.', 'A job never drops when its account hits a limit: it waits in the queue and runs when the limit resets. Its row says why it is waiting.')}</span></div>`}</section>${o.det !== undefined ? o.det : detail(o)}</div>`,
    });
  }

  function empty() {
    const tp = [['check', t('Gece testleri', 'Nightly tests'), t('Her gece testleri çalıştırır, düşeni raporlar.', 'Runs tests every night and reports failures.')], ['spark', t('Sabah özeti', 'Morning summary'), t('Dün ne değişti, bugün ne bekliyor.', 'What changed yesterday, what waits today.')], ['refresh', t('Bağımlılık taraması', 'Dependency audit'), t('Haftada bir güvenlik güncellemelerini arar.', 'Looks for security updates weekly.')]];
    return F.win({
      rail: { active: 'isler', current: 'odeme' }, titlebar: {},
      bar: bar({ meta: t('Zamanlanmış iş yok', 'No scheduled jobs') }),
      body: F.empty({
        icon: 'clock', title: t('Henüz zamanlanmış iş yok', 'No scheduled jobs yet'),
        text: t('Bir ajana düzenli yapacağı bir iş ver: zamanı sen seç, hangi hesap ve modelle çalışacağı hep görünür.', 'Give an agent a recurring task: you pick the time, and the account and model it uses are always visible.'),
        acts: btn(t('Yeni iş', 'New job'), { kind: 'primary', kbd: '⌥⌘N' }),
        extra: `<div class="tpl">${tp.map(([i, n, d]) => `<button type="button" class="card">${ic(i, 'sm tx-2')}<b>${n}</b><span class="t-meta tx-2">${d}</span></button>`).join('')}</div>`,
      }),
    });
  }

  function loading() {
    return page({ meta: t('İşler yükleniyor…', 'Loading jobs…'), main: F.loadingBlock(t('İşler yükleniyor', 'Loading jobs')), det: `<aside class="jb-det" aria-label="${t('İş ayrıntısı', 'Job details')}" aria-busy="true">${F.loadingBlock(t('Ayrıntı yükleniyor', 'Loading details'))}</aside>` });
  }

  function error() {
    return page({ fail: true, meta: t('5 iş · son gece testi başarısız', '5 jobs · last nightly run failed') });
  }

  function many() {
    const base = JOBS();
    const names = D.MANY.map(m => m.name);
    const accs = ['kc', 'ic', 'ix', 'gk', 'ds'];
    const lasts = [['done', t('Başarılı', 'Succeeded')], ['done', t('Başarılı', 'Succeeded')], ['err', t('Başarısız', 'Failed')], ['limit', t('Kuyrukta · limit', 'Queued · limit')], ['run', t('Çalışıyor', 'Running')], ['done', t('Başarılı', 'Succeeded')]];
    const sch = [t('Her gün 02:00', 'Every day 02:00'), t('Her saat', 'Every hour'), t('Hafta içi 09:00', 'Weekdays 09:00'), t('Cuma 17:00', 'Fridays 17:00'), t('Her 15 dk', 'Every 15 min')];
    const jobs = base.concat(names.map((n, i) => ({ id: 'm' + i, name: n, sched: sch[i % sch.length], who: accs[i % accs.length], next: `${(i % 12) + 8}:${i % 2 ? '30' : '00'}`, last: lasts[i % lasts.length], on: i % 7 !== 3 })));
    return page({ meta: t('23 iş · 20 açık · 2 kuyrukta · 3 başarısız', '23 jobs · 20 on · 2 queued · 3 failed'), main: `<div style="flex:1;min-height:0;overflow:hidden">${table(jobs)}</div>` });
  }

  F.screen({
    id: 'isler', no: '12', title: ['İşler', 'Jobs'], css,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok'],
    render: s => ({ normal: () => page(), bos: empty, yukleniyor: loading, hata: error, cok: many })[s](),
  });
})();
