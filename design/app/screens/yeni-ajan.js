/* 06 · Yeni ajan (⌘N). Seçici ilkesi (plan/13): her otomatik seçimin elle seçeneği var, kullanılan değer hep görünür,
   zorlanan seçim başarısız olursa sessizce başka şeye geçilmez; nedeni söylenir ve "Otomatik'e dön" önerilir.
   Seçiciler: araç, hesap, model, efor, kip, çalıştığı yer, worktree (Otomatik varsayılan). */
(function () {
  const { t, ic, k, btn, D, pct } = F;

  const css = `
  .na { position: absolute; z-index: 21; left: 50%; top: 64px; transform: translateX(-50%); width: 820px; max-height: calc(100vh - 96px); }
  .na .dialog-b { gap: 16px; }
  .na-task { font-size: var(--t-read); line-height: var(--lh-read); }
  .na-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px 14px; }
  .na-grid.two { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .na .select { height: 32px; }
  .na .seg > * { height: 26px; }
  .na .select .tag { margin-left: 4px; }
  .na-wt { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; }
  .na-wt .opt { flex-direction: column; align-items: flex-start; gap: 2px; height: 100%; text-align: left; }
  .na-wt .opt b { font-weight: var(--w-medium); display: flex; align-items: center; gap: 6px; }
  .na-wt .opt span.d { font-size: var(--t-meta); color: var(--tx-2); line-height: var(--lh-meta); }
  .na-sum { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; font-size: var(--t-meta); color: var(--tx-2); }
  .na-sum b { color: var(--tx-1); font-weight: var(--w-medium); }
  .na-pop { position: absolute; z-index: 23; width: 380px; }
  .na-pop .menu { max-height: 470px; overflow: hidden; }
  .na-pop .it { min-height: 40px; }
  .na-pop .it .d { display: block; font-size: var(--t-meta); color: var(--tx-2); }
  .na-steps { display: flex; flex-direction: column; gap: 10px; }
  .na-steps li { display: grid; grid-template-columns: 18px minmax(0, 1fr) auto; gap: 10px; align-items: center; }
  .na-acc { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
  .na-acc .opt { flex-direction: column; align-items: flex-start; gap: 4px; }
  `;

  const under = () => `<div inert aria-hidden="true">${F.screens.ajanlar.render('normal')}</div><div class="scrim"></div>`;
  // Otomatik seçimde alanda çözülen değer yazar, yanında "otomatik" etiketi; nedeni alanın altında.
  const auto = (resolved, why) => ({ v: `${resolved}<span class="sr-only"> (${t('otomatik', 'automatic')})</span>`, why });
  const AUTO_TAG = () => `<span aria-hidden="true">${F.tag(t('otomatik', 'auto'), 'info')}</span>`;
  const pick = (label, value, o = {}) => F.select(label, value, { badge: o.auto ? AUTO_TAG() : o.badge || '', help: o.help, err: o.err, icon: o.icon });

  function dialog(o = {}) {
    const p = D.proj('kumbara');
    const sel = Object.assign({
      tool: pick(t('Araç', 'Tool'), auto('Claude Code').v, { auto: true, help: t('Otomatik: projede en çok kullanılan', 'Automatic: most used in this project') }),
      acc: pick(t('Hesap', 'Account'), auto(`${D.ACCOUNTS[0].name} <span class="tx-2">· ${pct(62)}</span>`).v, { auto: true, help: t('Otomatik: en çok boş limiti olan', 'Automatic: most limit left') }),
      model: pick(t('Model', 'Model'), `opus-5.5`, { badge: F.tag(t('hesabın varsayılanı', 'account default')), help: t('Kişisel · Claude için varsayılan', 'default for Personal · Claude') }),
      effort: pick(t('Efor', 'Effort'), t('yüksek', 'high')),
      mode: pick(t('Kip', 'Mode'), t('Düzenlemeleri onayla', 'Ask before edits'), { icon: 'shield' }),
      where: `<div class="col gap-1"><span class="label">${t('Çalıştığı yer', 'Runs')}</span>${F.seg(t('Çalıştığı yer', 'Runs'), [['here', t('Bu bilgisayarda', 'On this computer'), 'laptop'], ['box', t('Konteynerde', 'In a container'), 'docker']], 'here').replace('class="seg"', 'class="seg" style="flex-wrap:wrap;height:auto;row-gap:2px"')}</div>`,
    }, o.sel || {});
    const wt = o.wt || 'auto';
    const W = [
      ['auto', t('Otomatik', 'Automatic'), o.wtAuto || t('→ yeni worktree: <span class="mono">ajan/apple-pay</span> (bu klasörde başka ajan çalışıyor)', '→ new worktree: <span class="mono">ajan/apple-pay</span> (another agent works in this folder)')],
      ['same', t('Aynı klasör', 'Same folder'), `<span class="mono">${p.path}</span>`],
      ['new', t('Yeni worktree', 'New worktree'), t('yeni dal; adı sen verirsin', 'new branch; you name it')],
      ['have', t('Var olan worktree', 'Existing worktree'), t('3 worktree var', '3 worktrees exist')],
    ];
    return `<div class="na dialog" role="dialog" aria-modal="true" aria-labelledby="na-h">
      <div class="dialog-h">${ic('spark', 'sm ink-ember')}<h2 id="na-h" class="t-h3">${t('Yeni ajan', 'New agent')}</h2>${k('⌘N')}<span class="grow"></span>
        <span class="t-meta tx-2">${t('Proje', 'Project')}</span><button type="button" class="chip" aria-haspopup="listbox"><span class="mark ${p.c}" aria-hidden="true" style="width:14px;height:14px;font-size:8px">${p.mark}</span><span class="sr-only">${t('Proje', 'Project')}:</span>${p.name}${ic('chev-d', 'xs')}</button>
        ${F.ib('x', t('Kapat', 'Close'), { kbd: 'Esc', sm: true })}</div>
      <div class="dialog-b">
        ${o.top || ''}
        ${F.field(t('Görev', 'Task'), { area: true, rows: 3, focus: !o.noFocus, value: t('Ödeme sayfasına Apple Pay ekle. Önce planı göster, sonra uygula; mevcut kart akışını bozma.', 'Add Apple Pay to the checkout page. Show me the plan first, then build it; do not break the existing card flow.'), help: t('<b>@</b> ile dosya an, <b>#</b> ile iş maddesi bağla. ⌘↵ başlatır.', 'Mention files with <b>@</b>, link a work item with <b>#</b>. ⌘↵ starts.') }).replace('<textarea', '<textarea class="na-task"')}
        ${o.body || `<div class="na-grid">${sel.tool}${sel.acc}${sel.model}${sel.effort}${sel.mode}${sel.where}</div>
        <fieldset class="col gap-1" style="border:0"><legend class="label" style="margin-bottom:4px">Worktree</legend>
          <div class="na-wt" role="radiogroup" aria-label="Worktree">${W.map(([v, a, d]) => `<button type="button" class="opt" role="radio" aria-checked="${v === wt}"><b>${a}${v === 'auto' ? F.tag(t('varsayılan', 'default')) : ''}</b><span class="d">${d}</span></button>`).join('')}</div></fieldset>`}
      </div>
      <div class="dialog-f">${o.foot || `<div class="na-sum grow"><span>${t('Kullanılacak', 'Will use')}:</span><b>Claude Code</b>·<b>${D.ACCOUNTS[0].name}</b>·<b>opus-5.5</b>·<b>${t('yüksek', 'high')}</b>·<b>${t('bu bilgisayar', 'this computer')}</b>·<b class="mono">ajan/apple-pay</b></div>
        ${btn(t('İptal', 'Cancel'), { kind: 'ghost', kbd: 'Esc' })}${btn(t('Başlat', 'Start'), { kind: 'primary', kbd: '⌘↵', disabled: o.startOff })}`}</div>
    </div>`;
  }

  const normal = () => under() + dialog();

  function bos() {
    const top = `<div class="banner wait" style="border-radius:var(--r-md);border:1px solid var(--ember-line)">${ic('user', 'sm')}<span><b>${t('Henüz bağlı hesap yok.', 'No account connected yet.')}</b> ${t('Ajanı başlatmak için bir ajan CLI\'ına giriş yap; giriş burada, pencereden çıkmadan olur.', 'Sign in to an agent CLI to start; it happens right here.')}</span></div>`;
    const acc = (m, n, d, b) => `<div class="opt" style="flex-direction:column;align-items:flex-start;gap:6px"><span class="row"><span class="av sm" style="--c:var(--tx-2)" aria-hidden="true">${m}</span><b class="w-med">${n}</b></span><span class="t-meta tx-2">${d}</span>${b}</div>`;
    const body = `<div class="col gap-1"><span class="label">${t('Hesap ekle', 'Add an account')}</span><div class="na-acc">
      ${acc('CC', 'Claude Code', t('Tarayıcıda giriş ya da cihaz kodu', 'Browser sign-in or device code'), btn(t('Claude ile giriş yap', 'Sign in with Claude'), { sm: true, kind: 'primary' }))}
      ${acc('CX', 'Codex', t('ChatGPT hesabıyla giriş', 'Sign in with a ChatGPT account'), btn(t('Codex ile giriş yap', 'Sign in with Codex'), { sm: true }))}
      ${acc('OC', 'OpenCode · DeepSeek', t('Ücretsiz model için anahtar gerekmez', 'No key needed for the free model'), btn(t('Ücretsiz modelle ekle', 'Add with the free model'), { sm: true }))}
    </div><span class="help">${t('CLI: <span class="mono">faustian account add &lt;araç&gt;</span>. Eklenen hesap denenir; giriş geçersizse “girişli” görünmez ve ne yapılacağı yazılır.', 'CLI: <span class="mono">faustian account add &lt;tool&gt;</span>. A new account is tested; if sign-in fails it never shows as signed in, and you are told what to do.')}</span></div>
      <div class="na-grid">${pick(t('Araç', 'Tool'), `<span class="tx-2">${t('Hesap ekleyince seçilir', 'Picked once an account exists')}</span>`)}${pick(t('Hesap', 'Account'), `<span class="tx-2">${t('Hesap yok', 'No account')}</span>`)}${pick(t('Model', 'Model'), '<span class="tx-2">—</span>')}</div>`;
    return under() + dialog({ top, body, startOff: true, noFocus: true, foot: `<div class="na-sum grow">${ic('info', 'sm')}<span>${t('Başlatmak için en az bir hesap gerekli.', 'At least one account is needed to start.')}</span></div>${btn(t('İptal', 'Cancel'), { kind: 'ghost', kbd: 'Esc' })}${btn(t('Başlat', 'Start'), { kind: 'primary', kbd: '⌘↵', disabled: true })}` });
  }

  function yukleniyor() {
    const row = (s, a, d) => `<li>${s === 'done' ? ic('check', 'sm ink-ok') : s === 'run' ? '<span class="spin" aria-hidden="true"></span>' : ic('clock', 'sm tx-2')}<span>${a}${s === 'done' ? `<span class="sr-only">, ${t('tamam', 'done')}</span>` : ''}</span><span class="t-meta tx-2 num">${d}</span></li>`;
    const body = `<section aria-labelledby="na-s" class="card"><div class="card-h"><h3 id="na-s" class="t-h3">${t('Başlatılıyor', 'Starting')}</h3><span class="end t-meta tx-2">Claude Code · ${D.ACCOUNTS[0].name} · opus-5.5</span></div>
      <div role="status" aria-live="polite"><ol class="card-b na-steps">
        ${row('done', t('Worktree açıldı: <span class="mono">ajan/apple-pay</span> (<span class="mono">main</span>\'den)', 'Worktree created: <span class="mono">ajan/apple-pay</span> (from <span class="mono">main</span>)'), '0,4 ' + t('sn', 's'))}
        ${row('done', t('Hesap denendi: Kişisel · Claude, 5 saatlik limitin %62\'si dolu', 'Account checked: Personal · Claude, 62% of the 5-hour limit used'), '0,2 ' + t('sn', 's'))}
        ${row('run', t('Claude Code başlatılıyor…', 'Starting Claude Code…'), '')}
        ${row('wait', t('İlk mesaj gönderilecek', 'First message will be sent'), '')}
      </ol></div></section>
      <p class="t-meta tx-2">${t('Pencereyi kapatabilirsin; ajan hub\'da başlar ve Ajanlar\'da görünür.', 'You can close this; the agent starts in the hub and shows up in Agents.')}</p>`;
    return under() + dialog({ body, noFocus: true, foot: `<div class="grow"></div>${btn(t('Arka planda sürdür', 'Continue in background'), { kind: 'primary', kbd: '↵' })}${btn(t('Vazgeç', 'Cancel start'), { kind: 'ghost' })}` }).replace('<textarea', '<textarea readonly');
  }

  function hata() {
    const sel = {
      acc: pick(t('Hesap', 'Account'), `${D.ACCOUNTS[2].name}`, { badge: F.tag(t('elle', 'manual')), err: true, help: t('Limit doldu · 19:50\'de açılır', 'Limit reached · resets 19:50') }),
      tool: pick(t('Araç', 'Tool'), 'Codex', { badge: F.tag(t('hesaptan', 'from account')) }),
      model: pick(t('Model', 'Model'), 'gpt-5-codex', { badge: F.tag(t('hesabın varsayılanı', 'account default')) }),
    };
    const top = `<div class="errbox" role="alert">${ic('alert', 'sm')}<div class="col gap-3"><b>${t('Seçtiğin hesap kullanılamıyor: İş · Codex limitte.', 'The account you chose is unavailable: Work · Codex is at its limit.')}</b>
      <span class="t-ui">${t('5 saatlik limit 19:50\'de açılır. Faustian seçimini kendiliğinden değiştirmez; ne yapılacağını sen seç.', 'The 5-hour limit resets at 19:50. Faustian does not change your choice on its own; you decide.')}</span>
      <div class="row wrap">${btn(t('Otomatik\'e dön (Kişisel · Claude)', 'Back to Automatic (Personal · Claude)'), { kind: 'primary', sm: true, icon: 'refresh' })}${btn(t('19:50\'de başlat', 'Start at 19:50'), { sm: true, icon: 'clock' })}${btn(t('Başka hesap seç', 'Choose another account'), { sm: true, kind: 'ghost' })}</div></div></div>`;
    return under() + dialog({ top, sel, noFocus: true, foot: `<div class="na-sum grow"><span>${t('Kullanılacak', 'Will use')}:</span><b>Codex</b>·<b class="ink-err">${D.ACCOUNTS[2].name} · ${t('limitte', 'at limit')}</b></div>${btn(t('İptal', 'Cancel'), { kind: 'ghost', kbd: 'Esc' })}${btn(t('Başlat', 'Start'), { kind: 'primary', kbd: '⌘↵', disabled: true })}` });
  }

  function cok() {
    const grp = (name, items) => `<li role="presentation"><div class="grp" role="presentation">${name}</div></li>` + items.map(([n, d, sel, warn]) => `<li role="option" aria-selected="${sel ? 'true' : 'false'}" class="it ${sel ? 'on' : ''}"><span class="grow" style="min-width:0"><span class="ell" style="display:block">${n}</span><span class="d">${d}</span></span><span class="end">${warn ? F.tag(warn, warn.indexOf('%') >= 0 || warn.indexOf('9') >= 0 ? 'ember' : 'ok') : ''}${sel ? ic('check', 'sm') : ''}</span></li>`).join('');
    const pop = `<div class="na-pop layer" id="na-pop" style="left:calc(50% - 410px + 16px + 267px);top:338px"><div class="menu">
      <div style="padding:4px">${F.field(t('Hesap ara', 'Search accounts'), { hideLabel: true, ph: t('Hesap, araç ya da model ara…', 'Search account, tool or model…'), icon: 'search', focus: true })}</div>
      <ul role="listbox" aria-label="${t('Hesap', 'Account')}" class="col">
        <li role="option" aria-selected="false" class="it"><span class="grow"><span>${t('Otomatik', 'Automatic')}</span><span class="d">${t('şu an → Kişisel · Claude (en çok boş limit)', 'now → Personal · Claude (most limit left)')}</span></span></li>
        ${grp('Claude Code', [[D.ACCOUNTS[0].name, 'opus-5.5 · ' + t('5 sa', '5 h') + ' ' + pct(62), true, null], [D.ACCOUNTS[1].name, 'sonnet-5.5 · ' + t('5 sa', '5 h') + ' ' + pct(18)], [t('Ekip · Claude', 'Team · Claude'), 'opus-5.5 · ' + t('5 sa', '5 h') + ' ' + pct(74), false, pct(74)]])}
        ${grp('Codex', [[D.ACCOUNTS[2].name, 'gpt-5-codex · ' + t('19:50\'de açılır', 'resets 19:50'), false, pct(91)], [t('Ekip · Codex', 'Team · Codex'), 'gpt-5-codex · ' + pct(12)]])}
        ${grp('Gemini CLI', [[D.ACCOUNTS[3].name, 'gemini-3-pro · ' + pct(12)]])}
        ${grp('OpenCode', [[D.ACCOUNTS[4].name, 'deepseek-v4.1-flash-free', false, t('ücretsiz', 'free')]])}
      </ul></div></div>`;
    const sel = { acc: F.select(t('Hesap', 'Account'), `${D.ACCOUNTS[0].name} <span class="tx-2">· ${pct(62)}</span>`, { help: t('12 hesap · 4 araç', '12 accounts · 4 tools') }).replace('aria-expanded="false"', 'aria-expanded="true" aria-controls="na-pop"').replace('class="field select"', 'class="field select focus"') };
    return under() + dialog({ sel, noFocus: true }) + pop;
  }

  F.screen({
    id: 'yeni-ajan', no: '06', title: ['Yeni ajan', 'New agent'],
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok'], css,
    render: s => ({ normal, bos, yukleniyor, hata, cok })[s](),
  });
})();
