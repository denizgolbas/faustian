/* 13 · Hesaplar: 5 saatlik ve haftalık ölçer, "bu hızla … dolar" tahmini, hesap başına varsayılan model,
   devretme kuralları, DeepSeek'in kendi ekleme yolu (anahtar kaydederken denenir), yönlendirici araçta model sahibinin işareti. */
(function () {
  const { t, ic, k, btn, ib, st, D, pct } = F;

  const css = `
  .banner { flex-wrap: nowrap; }
  .banner > span:not(.end) { flex: 1 1 auto; min-width: 0; }
  .ac-page { flex: 1; min-height: 0; overflow: hidden; padding: 16px; display: flex; flex-direction: column; gap: 14px; }
  .ac-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  .ac { display: flex; flex-direction: column; }
  .ac .card-h .mk { width: 26px; height: 26px; border-radius: 7px; display: grid; place-items: center; font: 700 10px/1 var(--font-mono); background: var(--bg-4); color: var(--tx-1); flex: none; }
  .ac .card-b { display: flex; flex-direction: column; gap: 10px; }
  .mrow { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 4px 8px; font-size: var(--t-meta); color: var(--tx-2); }
  .mrow .meter { grid-column: 1 / 3; }
  .mrow b { color: var(--tx-1); font-weight: var(--w-medium); }
  .fc { font-size: var(--t-meta); display: flex; gap: 6px; align-items: center; }
  .models { display: flex; flex-direction: column; gap: 4px; }
  .models .m { display: flex; align-items: center; gap: 8px; font-size: var(--t-meta); min-height: 24px; }
  .own { width: 18px; height: 18px; border-radius: 5px; display: grid; place-items: center; font: 700 8.5px/1 var(--font-mono); background: var(--bg-4); color: var(--tx-1); flex: none; }
  .rules { display: grid; grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr); gap: 12px; }
  .rule { display: flex; align-items: center; gap: 10px; padding: 8px 0; border-bottom: 1px solid var(--line-1); font-size: var(--t-ui); }
  .rule:last-child { border-bottom: 0; }
  .dlg-wrap { position: absolute; inset: 0; display: grid; place-items: center; z-index: 22; }
  `;

  const meter = (v, label, when) => {
    const cls = v >= 100 ? 'full' : v >= 85 ? 'hi' : 'ok';
    return `<div class="mrow" role="group" aria-label="${label}"><span>${label}</span><span class="num"><b class="${v >= 85 ? 'ink-ember' : ''}">${pct(v)}</b>${when ? ` · ${when}` : ''}</span><span class="meter tall ${cls}" role="meter" aria-valuenow="${v}" aria-valuemin="0" aria-valuemax="100" aria-label="${label}"><i style="width:${Math.min(v, 100)}%"></i></span></div>`;
  };

  const ACC = () => [
    { id: 'kc', mk: 'CC', name: t('Kişisel · Claude', 'Personal · Claude'), tool: 'Claude Code', h5: 62, wk: 41, r5: t('21:40\'ta yenilenir', 'resets 21:40'), rw: t('Pzt yenilenir', 'resets Mon'), fc: ['ok', 'clock', t('Bu hızla dolmaz; 21:40\'ta %78\'de olur', 'At this pace it will not fill; 78% by 21:40')], model: 'opus-5.5', agents: 2, tag: ['ok', t('Girişli', 'Signed in')] },
    { id: 'ic', mk: 'CC', name: t('İş · Claude', 'Work · Claude'), tool: 'Claude Code', h5: 18, wk: 33, r5: t('23:10\'da yenilenir', 'resets 23:10'), rw: t('Çar yenilenir', 'resets Wed'), fc: ['ok', 'clock', t('Bu hızla dolmaz', 'At this pace it will not fill')], model: 'sonnet-5.5', agents: 2, tag: ['ok', t('Girişli', 'Signed in')] },
    { id: 'gk', mk: 'GM', name: t('Kişisel · Gemini', 'Personal · Gemini'), tool: 'Gemini CLI', h5: 12, wk: 9, r5: t('günlük kota', 'daily quota'), rw: t('Pzt yenilenir', 'resets Mon'), fc: ['ok', 'clock', t('Bu hızla dolmaz', 'At this pace it will not fill')], model: 'gemini-3-pro', agents: 1, tag: ['ok', t('Girişli', 'Signed in')] },
    { id: 'ix', mk: 'CX', name: t('İş · Codex', 'Work · Codex'), tool: 'Codex', h5: 91, wk: 77, r5: t('19:50\'de yenilenir', 'resets 19:50'), rw: t('Cum yenilenir', 'resets Fri'), fc: ['ember', 'alert', t('Bu hızla 18:05\'te dolar · 1 iş kuyrukta', 'At this pace full at 18:05 · 1 job queued')], model: 'gpt-5-codex', agents: 2, tag: ['ember', t('Dolmak üzere', 'Nearly full')] },
  ];

  function accCard(a, o = {}) {
    return `<section class="card ac" aria-labelledby="ac-${a.id}">
      <div class="card-h"><span class="mk" aria-hidden="true">${a.mk}</span><div class="col" style="min-width:0"><h2 class="t-ui w-semi ell" id="ac-${a.id}">${a.name}</h2><span class="t-meta tx-2">${a.tool}</span></div><span class="end">${o.tag || F.tag(a.tag[1], a.tag[0])}${ib('more', t(`${F.stripTags(a.name)} menüsü`, `${F.stripTags(a.name)} menu`), { sm: true, popup: 'menu' })}</span></div>
      <div class="card-b">${o.body || `
        ${meter(a.h5, t('5 saatlik', '5-hour'), a.r5)}
        ${meter(a.wk, t('Haftalık', 'Weekly'), a.rw)}
        <div class="fc ${a.fc[0] === 'ember' ? 'ink-ember' : 'tx-2'}">${ic(a.fc[1], 'xs')}<span>${a.fc[2]}</span></div>
        ${F.select(t('Varsayılan model', 'Default model'), a.model)}
        <div class="row t-meta tx-2">${ic('spark', 'xs')}<span>${t(`Bu hesapta ${a.agents} ajan çalışıyor`, `${a.agents} agents running on this account`)}</span></div>`}</div>
    </section>`;
  }

  function routerCard() {
    const ms = [['DS', 'deepseek-v4.1-flash-free', t('ücretsiz · anahtar gerekmez', 'free · no key needed'), true], ['DS', 'deepseek-v4.1', t('bakiye: 0 · ücretsize düşer', 'balance: 0 · falls back to free')], ['QW', 'qwen-3-coder', t('anahtar yok', 'no key')]];
    return accCard({ id: 'ds', mk: 'OC', name: t('DeepSeek · ücretsiz', 'DeepSeek · free'), tool: 'OpenCode', tag: ['info', t('Ücretsiz', 'Free')] }, {
      body: `<div class="t-meta tx-2">${t('Yönlendirici araç: her modelin yanında sahibinin işareti var.', 'Router tool: each model shows its owner\'s mark.')}</div>
        <div class="models" role="radiogroup" aria-label="${t('Varsayılan model', 'Default model')}">${ms.map(([o, m, d, on]) => `<button type="button" class="m list-row" role="radio" aria-checked="${on ? 'true' : 'false'}" style="padding:2px 6px"><span class="radio" aria-hidden="true" ${on ? 'style="border:5px solid var(--ember)"' : ''}></span><span class="own" aria-hidden="true">${o}</span><span class="mono w-med nowrap" style="font-size:11.5px">${m}</span><span class="tx-2 ell">${d}</span></button>`).join('')}</div>
        <div class="fc tx-2">${ic('info', 'xs')}<span>${t('Bakiye bitince yalnız DeepSeek\'in ücretsiz modeline düşer; başka bir modele asla.', 'When the balance runs out it falls back only to DeepSeek\'s free model, never to another one.')}</span></div>`,
    });
  }

  function rules() {
    return `<div class="rules">
      <section class="card" aria-labelledby="rl-h"><div class="card-h"><h2 class="t-ui w-semi" id="rl-h">${t('Devretme kuralları', 'Handover rules')}</h2><span class="end">${btn(t('Kural ekle', 'Add rule'), { sm: true, icon: 'plus' })}</span></div>
        <div class="card-b" style="padding-top:4px;padding-bottom:4px">
          <div class="rule">${ic('swap', 'sm tx-2')}<span class="grow">${t('Kişisel · Claude <b>%95</b>\'e gelince yeni işleri <b>İş · Claude</b>\'a ver', 'When Personal · Claude reaches <b>95%</b>, give new tasks to <b>Work · Claude</b>')}</span>${F.toggle(t('Kural 1 açık', 'Rule 1 on'), true)}</div>
          <div class="rule">${ic('clock', 'sm tx-2')}<span class="grow">${t('Limit dolunca çalışan ajan için', 'When a running agent hits the limit')}</span><span style="width:170px">${F.select(t('Limit dolunca', 'On limit'), t('Bana sor', 'Ask me'), { hideLabel: true })}</span></div>
          <div class="rule">${ic('calendar', 'sm tx-2')}<span class="grow">${t('Zamanlanmış işler limit dolunca kuyrukta bekler', 'Scheduled jobs wait in the queue on limit')}</span>${F.toggle(t('Kural 3 açık', 'Rule 3 on'), true)}</div>
        </div></section>
      <section class="card" aria-labelledby="lm-h"><div class="card-h"><h2 class="t-ui w-semi" id="lm-h">${t('Limitler', 'Limits')}</h2></div>
        <div class="card-b col gap-3"><p class="t-ui tx-2">${t('Her limit her yerden ayarlanır: Ayarlar, <span class="mono">faustian limit</span>, telefon ve MCP. Değer ve varsayılan hep görünür.', 'Every limit is adjustable from everywhere: Settings, <span class="mono">faustian limit</span>, the phone and MCP. Value and default are always shown.')}</p>
          <div class="row t-meta tx-2"><span>${t('accounts.handoverAt', 'accounts.handoverAt')}</span><span class="ml-auto"><b class="tx-1">${pct(95)}</b> · ${t('varsayılan', 'default')} ${pct(90)}</span></div>
          <div>${btn(t('Bütün limitler', 'All limits'), { sm: true, icon: 'sliders', after: ic('arrow-r', 'xs') })}</div></div></section>
    </div>`;
  }

  function bar(o = {}) {
    return {
      title: t('Hesaplar', 'Accounts'),
      meta: o.meta !== undefined ? o.meta : t('4 hesap · 1 dolmak üzere · tahminler son 1 saate göre', '5 accounts · 1 nearly full · forecasts use the last hour'),
      right: `${btn(t('Kullanımı yenile', 'Refresh usage'), { sm: true, icon: 'refresh', kbd: '⌘R' })}${btn(t('Hesap ekle', 'Add account'), { sm: true, kind: 'primary', icon: 'plus', popup: 'menu' })}`,
    };
  }

  function page(o = {}) {
    const A = ACC();
    const addTile = `<button type="button" class="card" style="border-style:dashed;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:6px;color:var(--tx-2);min-height:200px">${ic('plus', 'lg')}<b class="tx-1">${t('Hesap ekle', 'Add account')}</b><span class="t-meta">Claude Code · Codex · Gemini CLI · OpenCode · DeepSeek</span></button>`;
    const cards = o.cards !== undefined ? o.cards : [A[0], A[1], A[3]].map(a => accCard(a)).join('') + routerCard() + accCard(A[2]) + addTile;
    return F.win({
      rail: { active: null, current: 'odeme' }, titlebar: { bell: 2 },
      bar: bar(o),
      body: `<div class="ac-page">${o.banner || ''}<div class="ac-grid">${cards}</div>${o.rules === false ? '' : rules()}</div>`,
      overlay: o.overlay,
    });
  }

  function empty() {
    const tools = [['CC', 'Claude Code', t('Tarayıcıyla giriş', 'Sign in with browser')], ['CX', 'Codex', t('Tarayıcıyla giriş', 'Sign in with browser')], ['GM', 'Gemini CLI', t('Google hesabıyla', 'With a Google account')], ['OC', 'OpenCode', t('Sağlayıcı anahtarıyla', 'With a provider key')], ['DS', 'DeepSeek', t('Anahtarla ya da ücretsiz, anahtarsız', 'With a key, or free without one')]];
    return F.win({
      rail: { active: null, chats: [], counts: { bekleyenler: 0, inceleme: 0 }, foot: '' }, titlebar: {},
      bar: bar({ meta: t('Hesap yok', 'No accounts') }),
      body: F.empty({
        icon: 'user', title: t('Henüz hesap yok', 'No accounts yet'),
        text: t('Ajanlar senin hesaplarınla çalışır. Bir araç seç; giriş, aracın kendi yoluyla yapılır ve Faustian şifreni görmez.', 'Agents run on your own accounts. Pick a tool; sign-in happens through the tool\'s own flow and Faustian never sees your password.'),
        extra: `<div class="col" style="gap:6px;width:440px;margin-top:10px;text-align:left">${tools.map(([m, n, d]) => `<button type="button" class="card list-row" style="padding:8px 12px"><span class="own" aria-hidden="true" style="width:26px;height:26px;border-radius:7px">${m}</span><span class="col"><b>${n}</b><span class="t-meta tx-2">${d}</span></span><span class="ml-auto">${ic('chev-r', 'sm tx-2')}</span></button>`).join('')}
          <p class="t-meta tx-2" style="margin-top:6px">${t('Ekransız sunucuda:', 'On a headless server:')} <span class="mono">faustian account add claude</span></p></div>`,
      }),
    });
  }

  function loading() {
    const sk = a => accCard(a, { tag: `<span class="st idle"><span class="spin" aria-hidden="true"></span>${t('Soruluyor', 'Checking')}</span>`, body: `<div class="col gap-3" role="status"><span class="sr-only">${t('Kullanım soruluyor', 'Checking usage')}</span>${F.skel('40%')}${F.skel('100%')}${F.skel('35%')}${F.skel('100%')}${F.skel('70%')}</div>` });
    return page({ meta: t('Kullanım hesaplardan soruluyor…', 'Asking accounts for usage…'), cards: ACC().map(sk).join('') });
  }

  function error() {
    const acc = ACC();
    const expired = accCard(acc[0], {
      tag: F.tag(t('Oturum bitti', 'Session expired'), 'err'),
      body: `<div class="errbox">${ic('alert')}<div class="col gap-1"><b>${t('Oturum süresi doldu', 'Session expired')}</b><span class="t-meta tx-2">${t('Bu hesaptaki 2 ajan duraklatıldı; yeniden girince kaldıkları yerden sürer.', 'The 2 agents on this account are paused; they resume where they stopped once you sign in again.')}</span></div></div>
        <div class="row wrap">${btn(t('Yeniden giriş yap', 'Sign in again'), { kind: 'primary', sm: true })}${btn(t('Ajanları İş · Claude\'a devret', 'Hand agents over to Work · Claude'), { sm: true })}</div>`,
    });
    const dlg = `<div class="scrim" aria-hidden="true"></div><div class="dlg-wrap"><div class="dialog" role="dialog" aria-modal="true" aria-labelledby="ds-h" style="width:520px">
      <div class="dialog-h"><span class="own" aria-hidden="true" style="width:26px;height:26px;border-radius:7px">DS</span><h2 class="t-h3" id="ds-h">${t('DeepSeek hesabı ekle', 'Add a DeepSeek account')}</h2><span class="grow"></span>${ib('x', t('Kapat', 'Close'), { sm: true, kbd: 'Esc' })}</div>
      <div class="dialog-b">
        ${F.field(t('API anahtarı', 'API key'), { value: 'sk-••••••••••••••••3f9a', err: true, mono: true, help: t('Anahtar kaydederken denendi: DeepSeek 401 döndü (geçersiz anahtar). Hesap girişli sayılmadı. Anahtarı DeepSeek panelinden yeniden kopyala.', 'The key was tested on save: DeepSeek returned 401 (invalid key). The account is not marked as signed in. Copy the key again from the DeepSeek console.') })}
        ${F.field(t('Hesap adı', 'Account name'), { value: t('Kişisel · DeepSeek', 'Personal · DeepSeek') })}
        <div class="banner info" style="border:0;border-radius:var(--r-md)">${ic('info', 'sm')}<span>${t('Ücretsiz model (<span class="mono">deepseek-v4.1-flash-free</span>) için anahtar gerekmez.', 'The free model (<span class="mono">deepseek-v4.1-flash-free</span>) needs no key.')}</span></div>
      </div>
      <div class="dialog-f">${btn(t('Anahtarsız, ücretsiz ekle', 'Add free, without a key'))}<span class="grow"></span>${btn(t('Vazgeç', 'Cancel'), { kind: 'ghost', kbd: 'Esc' })}${btn(t('Dene ve kaydet', 'Test and save'), { kind: 'primary', kbd: '⌘↵' })}</div>
    </div></div>`;
    return page({ meta: t('1 hesapta oturum bitti', '1 account session expired'), cards: expired + accCard(acc[1]) + accCard(acc[3]), overlay: dlg });
  }

  function many() {
    const names = [['CC', t('Kişisel · Claude', 'Personal · Claude')], ['CC', t('İş · Claude', 'Work · Claude')], ['CC', t('Ekip · Claude 1', 'Team · Claude 1')], ['CC', t('Ekip · Claude 2', 'Team · Claude 2')], ['CX', t('İş · Codex', 'Work · Codex')], ['CX', t('Kişisel · Codex', 'Personal · Codex')], ['GM', t('Kişisel · Gemini', 'Personal · Gemini')], ['GM', t('İş · Gemini', 'Work · Gemini')], ['OC', t('DeepSeek · ücretsiz', 'DeepSeek · free')], ['OC', t('DeepSeek · bakiye', 'DeepSeek · balance')], ['OC', t('OpenRouter', 'OpenRouter')], ['CC', t('Deneme · Claude', 'Trial · Claude')]];
    const h5 = [62, 18, 100, 44, 91, 7, 12, 0, 0, 23, 51, 96];
    const rows = names.map(([m, n], i) => {
      const v = h5[i], w = Math.min(100, Math.round(v * 0.7 + (i * 7) % 30));
      const state = v >= 100 ? ['limit', t('Limit doldu · 19:10\'da açılır', 'Limit reached · resets 19:10')] : v >= 85 ? ['wait', t('Dolmak üzere', 'Nearly full')] : i === 8 ? ['limit', t('Ücretsiz', 'Free')] : ['done', t('Girişli', 'Signed in')];
      return `<tr><td><span class="row"><span class="own" aria-hidden="true">${m}</span><b class="ell">${n}</b></span></td><td><span class="mrow" style="width:160px"><span class="num">${pct(v)}</span><span></span><span class="meter ${v >= 100 ? 'full' : v >= 85 ? 'hi' : 'ok'}" role="meter" aria-valuenow="${v}" aria-valuemin="0" aria-valuemax="100" aria-label="${t('5 saatlik', '5-hour')}"><i style="width:${v}%"></i></span></span></td><td><span class="mrow" style="width:160px"><span class="num">${pct(w)}</span><span></span><span class="meter" role="meter" aria-valuenow="${w}" aria-valuemin="0" aria-valuemax="100" aria-label="${t('Haftalık', 'Weekly')}"><i style="width:${w}%"></i></span></span></td><td>${st(state[0], state[1])}</td><td class="mono t-meta">${{ CC: i % 2 ? 'sonnet-5.5' : 'opus-5.5', CX: 'gpt-5-codex', GM: 'gemini-3-pro', OC: i === 10 ? 'qwen-3-coder' : 'deepseek-v4.1-flash-free' }[m]}</td><td class="num t-meta">${i % 4}</td></tr>`;
    }).join('');
    return page({
      meta: t('12 hesap · 1 limitte · 2 dolmak üzere', '12 accounts · 1 at limit · 2 nearly full'), router: false,
      cards: '', banner: `<table class="tbl card" aria-label="${t('Hesaplar', 'Accounts')}"><thead><tr><th>${t('Hesap', 'Account')}</th><th>${t('5 saatlik', '5-hour')}</th><th>${t('Haftalık', 'Weekly')}</th><th>${t('Durum', 'Status')}</th><th>${t('Varsayılan model', 'Default model')}</th><th>${t('Ajan', 'Agents')}</th></tr></thead><tbody>${rows}</tbody></table>`,
    }).replace('<div class="ac-grid"></div>', '');
  }

  F.screen({
    id: 'hesaplar', no: '13', title: ['Hesaplar', 'Accounts'], css,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok'],
    render: s => ({ normal: () => page(), bos: empty, yukleniyor: loading, hata: error, cok: many })[s](),
  });
})();
