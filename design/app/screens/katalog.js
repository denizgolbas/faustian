/* Bileşen kataloğu (0mf43w). Ekranlarda kullanılan bileşenlerin her biri altı durumda çizilir:
   varsayılan, üzerinde, basılı, odakta, devre dışı, hata. Tanım: catalogue/components.json; kural: components.md.
   Üzerinde, basılı ve odak gerçek CSS durumlarıdır: tools/catalogue.mjs sayfa açılınca CDP ile :hover, :active, :focus-visible
   zorlar (data-force). Bu dosya yalnız çizer; bir durumun çizicisi yoksa tanımda "na" gerekçesi olmalıdır (check.mjs denetler).
   Her örnek ve her etkileşimli öğe data-test-id taşır: <kapsam>.<bileşen>.<ad> (components.md). */
(function () {
  const { t, esc, ic, attrs } = F;
  const STATES = ['default', 'hover', 'pressed', 'focused', 'disabled', 'error'];
  const SNAME = { default: ['Varsayılan', 'Default'], hover: ['Üzerinde', 'Hover'], pressed: ['Basılı', 'Pressed'], focused: ['Odakta', 'Focused'], disabled: ['Devre dışı', 'Disabled'], error: ['Hata', 'Error'] };
  const FORCE = { hover: 'hover', pressed: 'hover active', focused: 'focus focus-visible' };
  const idOf = tid => tid.replace(/\./g, '-');
  const help = (tid, text) => `<div class="help err" id="${idOf(tid)}-e">${ic('alert', 'xs')}<span>${text}</span></div>`;
  const FAIL = () => t('Olmadı, yeniden dene', 'Failed, try again');
  // ortak: durum → öznitelikler
  const base = (st, tid, extra = {}) => attrs({ 'data-test-id': tid, 'data-force': FORCE[st], 'aria-disabled': st === 'disabled' ? 'true' : undefined, 'aria-describedby': st === 'error' ? idOf(tid) + '-e' : undefined, ...extra });
  const wrap = (st, tid, inner) => `<div class="col gap-1" style="align-items:flex-start;max-width:100%">${inner}${st === 'error' ? help(tid, FAIL()) : ''}</div>`;

  const btnOf = kind => (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `btn ${kind} ${st === 'error' ? 'err' : ''}` })}>${st === 'error' ? ic('alert', 'sm') : ''}<span>${{ '': t('Kaydet', 'Save'), primary: t('Gönder', 'Send'), ghost: t('Atla', 'Skip'), danger: t('Sil', 'Delete') }[kind]}</span></button>`);

  const R = {
    'button': btnOf(''),
    'button-primary': btnOf('primary'),
    'button-ghost': btnOf('ghost'),
    'button-danger': btnOf('danger'),
    'icon-button': (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `ibtn ${st === 'error' ? 'err' : ''}`, 'aria-label': t('Ayarlar', 'Settings'), title: t('Ayarlar', 'Settings') })}>${ic(st === 'error' ? 'alert' : 'gear')}</button>`),
    'chip-toggle': (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `chip ${st === 'error' ? 'err' : ''}`, 'aria-pressed': 'false' })}>${st === 'error' ? ic('alert', 'xs') : ic('filter', 'xs')}${t('Yalnız açıklar', 'Open only')}</button>`),
    'segmented': (st, tid) => {
      const b = (n, txt, on) => `<button${attrs({ type: 'button', role: 'radio', 'aria-checked': on ? 'true' : 'false', 'aria-disabled': st === 'disabled' ? 'true' : undefined, 'data-test-id': `${tid}.${n}`, 'data-force': !on ? FORCE[st] : undefined })}>${txt}</button>`;
      return wrap(st, tid, `<div${attrs({ class: `seg ${st === 'error' ? 'err' : ''}`, role: 'radiogroup', 'aria-label': t('Görünüm', 'View'), 'aria-invalid': st === 'error' ? 'true' : undefined, 'aria-describedby': st === 'error' ? idOf(tid) + '-e' : undefined, 'data-test-id': tid })}>${b(1, t('Liste', 'List'), true)}${b(2, t('Pano', 'Board'), false)}</div>`);
    },
    'text-field': (st, tid) => {
      const id = idOf(tid) + '-i';
      return `<div class="col gap-1" style="width:100%"><label class="label" for="${id}">${t('Ad', 'Name')}</label><div${attrs({ class: `field ${st === 'error' ? 'err' : ''}`, 'data-force': st === 'focused' ? 'focus-within' : FORCE[st] })}><input${attrs({ id, value: st === 'default' ? '' : t('kumbara', 'piggy-bank'), placeholder: t('Proje adı', 'Project name'), disabled: st === 'disabled', 'aria-invalid': st === 'error' ? 'true' : undefined, 'aria-describedby': st === 'error' ? idOf(tid) + '-e' : undefined, 'data-test-id': tid })}></div>${st === 'error' ? help(tid, t('Bu ad kullanılıyor', 'This name is taken')) : ''}</div>`;
    },
    'select': (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `field select ${st === 'error' ? 'err' : ''}`, 'aria-haspopup': 'listbox', 'aria-expanded': 'false', style: 'width:100%' })}><span class="sr-only">${t('Model', 'Model')}:</span><span class="grow ell" style="text-align:left">${t('Otomatik', 'Automatic')}</span>${ic(st === 'error' ? 'alert' : 'chev-d', 'sm')}</button>`),
    'toggle': (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `toggle ${st === 'error' ? 'err' : ''}`, role: 'switch', 'aria-checked': 'true', 'aria-label': t('Bildirimler', 'Notifications') })}></button>`),
    'checkbox': (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `check ${st === 'error' ? 'err' : ''}`, role: 'checkbox', 'aria-checked': st === 'error' ? 'false' : 'true', 'aria-label': t('Koşulları kabul et', 'Accept the terms') })}>${st === 'error' ? '' : ic('check', 'xs')}</button>`),
    'radio': (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `radio ${st === 'error' ? 'err' : ''}`, role: 'radio', 'aria-checked': st === 'error' ? 'false' : 'true', 'aria-label': t('Her zaman sor', 'Always ask') })}></button>`),
    'option-card': (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `opt ${st === 'error' ? 'err' : ''}`, role: 'radio', 'aria-checked': 'false', style: 'width:100%' })}><span class="ell">${t('Worktree aç', 'Open a worktree')}</span>${st === 'error' ? ic('alert', 'sm') : ''}</button>`),
    'nav-item': (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `nav ${st === 'error' ? 'err' : ''}`, style: 'width:100%' })}>${ic(st === 'error' ? 'alert' : 'inbox')}<span>${t('Bekleyenler', 'Pending')}</span></button>`),
    'chat-row': (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `chatrow c2`, style: 'width:100%' })}><span class="av sm c2" aria-hidden="true">TO</span><span class="nm">${t('Test onarımı', 'Test fix')}</span><span class="end"></span><span class="ln ${st === 'error' ? 'err' : ''}">${st === 'error' ? t('Hata: test başarısız', 'Error: a test failed') : t('Çalışıyor', 'Running')}</span></button>`),
    'tab': (st, tid) => wrap(st, tid, `<div role="tablist" aria-label="${t('Sekmeler', 'Tabs')}" style="display:flex;max-width:100%"><button${base(st, tid, { type: 'button', class: `tab c3 ${st === 'error' ? 'err' : ''}`, role: 'tab', 'aria-selected': 'false', style: 'min-width:0;border-right:0' })}>${st === 'error' ? ic('alert', 'xs') : ''}<span class="ell">${t('Belge yazımı', 'Docs')}</span></button></div>`),
    'list-row': (st, tid) => wrap(st, tid, `<button${base(st, tid, { type: 'button', class: `list-row ${st === 'error' ? 'err' : ''}` })}>${ic(st === 'error' ? 'alert' : 'file', 'sm')}<span class="grow ell">${t('odeme.test.ts', 'payment.test.ts')}</span></button>`),
    'menu-item': (st, tid) => wrap(st, tid, `<div class="menu" role="listbox" aria-label="${t('Eylemler', 'Actions')}" style="min-width:0;width:100%;padding:2px"><div${base(st, tid, { class: `it ${st === 'error' ? 'err' : ''}`, role: 'option', 'aria-selected': 'false', tabindex: '-1' })}>${ic(st === 'error' ? 'alert' : 'copy', 'sm')}<span class="ell">${t('Yolu kopyala', 'Copy path')}</span></div></div>`),
    'kbd': (st, tid) => `<kbd class="kbd" aria-hidden="true" data-test-id="${tid}">⌘N</kbd>`,
    'badge': (st, tid) => `<span class="badge" data-test-id="${tid}">3</span>`,
    'tag': (st, tid) => `<span class="tag ${st === 'error' ? 'err' : ''}" data-test-id="${tid}">${st === 'error' ? ic('alert', 'xs') : ''}${st === 'error' ? t('Hata', 'Error') : t('varsayılan', 'default')}</span>`,
    'status-pill': (st, tid) => st === 'error' ? `<span class="st err" data-test-id="${tid}">${ic('alert')}${t('Hata', 'Error')}</span>` : `<span class="st run c2" data-test-id="${tid}"><span class="dot run" aria-hidden="true"></span>${t('Çalışıyor', 'Running')}</span>`,
    'avatar': (st, tid) => `<span class="av c4" aria-hidden="true" data-test-id="${tid}">DE<span class="tool">CC</span></span>`,
    'meter': (st, tid) => `<div class="col gap-1" style="width:100%"><div class="meter ok" role="meter" aria-valuemin="0" aria-valuemax="100" aria-valuenow="62" aria-label="${t('5 saatlik limit', '5-hour limit')}" data-test-id="${tid}"><i style="width:62%"></i></div><span class="t-meta tx-2">${t('%62 kullanıldı', '62% used')}</span></div>`,
    'banner': (st, tid) => st === 'error' ? `<div class="banner err" role="alert" data-test-id="${tid}" style="width:100%">${ic('alert', 'sm')}<span>${t('Bağlantı koptu', 'Connection lost')}</span></div>` : `<div class="banner info" role="status" data-test-id="${tid}" style="width:100%">${ic('info', 'sm')}<span>${t('Güncelleme hazır', 'Update ready')}</span></div>`,
    'permission-card': (st, tid) => {
      const b = (n, txt, o) => F.btn(txt, { sm: true, disabled: st === 'disabled', ...o, attrs: { 'data-test-id': `${tid}.${n}`, ...(o && o.attrs) } });
      return `<div${attrs({ class: `perm ${st === 'disabled' ? 'done' : ''} ${st === 'focused' ? 'focus' : ''} ${st === 'error' ? 'err' : ''}`, role: 'group', 'aria-label': t('İzin isteği', 'Permission request'), 'data-test-id': tid, 'data-force': st === 'focused' ? 'focus-within' : undefined })}><div class="hd">${ic(st === 'error' ? 'alert' : 'terminal', 'sm')}<span>${st === 'error' ? t('Yanıt iletilemedi', 'The answer was not delivered') : t('Komut çalıştırmak istiyor', 'Wants to run a command')}</span></div><div class="acts">${b('allow', t('İzin ver', 'Allow'), { kind: 'primary' })}${b('deny', t('Reddet', 'Deny'), { kind: 'ghost' })}</div></div>`;
    },
  };
  /** Yalnız belirtilen durumlarda çizer; ötekilerde '' (tanımda "na" gerekçesi olmalı). */
  const only = (states, fn) => (st, tid) => (states.includes(st) ? fn(st, tid) : '');
  for (const id of ['kbd', 'badge', 'avatar', 'meter']) R[id] = only(['default'], R[id]);
  for (const id of ['tag', 'status-pill', 'banner']) R[id] = only(['default', 'error'], R[id]);
  R['permission-card'] = only(['default', 'focused', 'disabled', 'error'], R['permission-card']);
  /** Bir bileşenin bir durumdaki çizimi; çizilmiyorsa '' (kataloğun "eksik durum" denetimi bunu okur). */
  const render = (id, st, scope = 'katalog') => (R[id] ? R[id](st, `${scope}.${id}.${st}`) : '');

  const GROUP_IDS = ['dugmeler', 'girdiler', 'gezinme', 'gosterim'];
  F.catalogue = { STATES, renderers: R, render };

  function table(group) {
    const comps = (window.__COMPONENTS || []).filter(c => c.group === group);
    const na = (c, st) => `<span class="t-meta tx-3" data-na="${st}">${t('Yok', 'n/a')}<span class="sr-only">: ${esc((c.na && c.na[st]) || '')}</span></span>`;
    const rows = comps.map(c => {
      const cells = STATES.map(st => {
        const html = render(c.id, st);
        return `<td class="cat-cell" data-component="${c.id}" data-state="${st}">${html || (c.na && c.na[st] ? na(c, st) : '')}</td>`;
      }).join('');
      return `<tr><th scope="row"><span class="w-med">${t(...c.title)}</span><span class="t-micro tx-3 mono" style="display:block">${c.role}</span></th>${cells}</tr>`;
    }).join('');
    return `<table class="cat-tbl"><caption class="sr-only">${t('Bileşenler ve altı durum', 'Components and their six states')}</caption><thead><tr><th scope="col">${t('Bileşen', 'Component')}</th>${STATES.map(s => `<th scope="col">${t(...SNAME[s])}</th>`).join('')}</tr></thead><tbody>${rows}</tbody></table>`;
  }

  F.screen({
    id: 'katalog', no: '21', hidden: true,
    title: ['Bileşen kataloğu', 'Component catalogue'],
    states: GROUP_IDS,
    extra: { dugmeler: ['Düğmeler', 'Buttons'], girdiler: ['Girdiler', 'Inputs'], gezinme: ['Gezinme ve listeler', 'Navigation and lists'], gosterim: ['Gösterim ve kartlar', 'Display and cards'] },
    css: `.cat { padding: 14px 20px; height: 100vh; overflow: hidden; background: var(--bg-1); }
      .cat h1 { margin-bottom: 8px; }
      .cat .help { display: flex; align-items: center; gap: 4px; }
      .cat-tbl { width: 100%; border-collapse: collapse; table-layout: fixed; }
      .cat-tbl th { text-align: left; font-size: var(--t-meta); font-weight: var(--w-semi); color: var(--tx-2); padding: 4px 10px; border-bottom: 1px solid var(--line-2); }
      .cat-tbl th[scope="row"] { width: 168px; border-bottom: 1px solid var(--line-1); vertical-align: middle; color: var(--tx-1); font-size: var(--t-ui); }
      .cat-tbl td { padding: 6px 10px; border-bottom: 1px solid var(--line-1); vertical-align: middle; min-width: 0; overflow: visible; }
      .cat-tbl th:first-child { width: 168px; }`,
    render: state => `<main class="cat" aria-label="${t('Bileşen kataloğu', 'Component catalogue')}"><h1 class="t-h3">${t('Bileşen kataloğu', 'Component catalogue')}: ${t(...((window.__GROUPS || {})[state] || ['', '']))}</h1>${table(state)}</main>`,
  });
})();
