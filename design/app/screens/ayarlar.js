/* 19 · Ayarlar: her seçici kullanılan değeri ve varsayılanı gösterir; her ayarın CLI karşılığı yazılı.
   Limitler (plan/18) tek kayıttan: değer, varsayılan, aralık; aralık dışı değer reddedilir, geçmiş geri alınır. */
(function () {
  const { t, ic, k, btn, ib, D, pct, num } = F;

  const css = `
  .banner { flex-wrap: nowrap; }
  .banner > span:not(.end) { flex: 1 1 auto; min-width: 0; }
  .sx { flex: 1; min-height: 0; display: grid; grid-template-columns: 236px minmax(0, 1fr); }
  .sx-nav { border-right: 1px solid var(--line-1); background: var(--bg-1); padding: 10px 8px; display: flex; flex-direction: column; gap: 1px; min-height: 0; }
  .sx-nav .field { margin-bottom: 8px; }
  .sx-nav .list-row .end { margin-left: auto; }
  .sx-nav .list-row[aria-current="page"] { background: var(--bg-sel); color: var(--tx-1); font-weight: var(--w-medium); }
  .sx-main { min-height: 0; overflow: hidden; padding: 20px 32px; }
  .sx-in { max-width: 820px; display: flex; flex-direction: column; gap: 4px; }
  .sx-h { display: flex; align-items: baseline; gap: 10px; margin-bottom: 8px; }
  .set { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 4px 24px; align-items: center; padding: 12px 0; border-bottom: 1px solid var(--line-1); }
  .set .nm { font-weight: var(--w-medium); }
  .set .hl { font-size: var(--t-meta); color: var(--tx-2); }
  .set .cli { font: 11px/16px var(--font-mono); color: var(--tx-2); }
  .set .ctl { grid-row: 1 / 4; grid-column: 2; display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
  .set .now { font-size: var(--t-meta); color: var(--tx-2); }
  .themes { display: flex; gap: 10px; }
  .th { width: 104px; display: flex; flex-direction: column; gap: 6px; align-items: center; font-size: var(--t-meta); font-weight: var(--w-medium); color: var(--tx-2); padding: 6px; border-radius: var(--r-md); border: 1px solid var(--line-2); }
  .th[aria-checked="true"] { border-color: var(--focus); box-shadow: inset 0 0 0 1px var(--focus); color: var(--tx-1); }
  .th .pv { width: 90px; height: 56px; border-radius: 6px; display: grid; grid-template-columns: 22px 1fr; overflow: hidden; border: 1px solid var(--line-2); }
  .pv { background: var(--bg-2); } .pv i { background: var(--bg-0); } .pv b { margin: 8px; height: 6px; border-radius: 3px; background: var(--ember); display: block; } .pv b + b { width: 40%; background: var(--tx-3); margin-top: 0; }
  .pv.s { position: relative; } .pv.s .pv-l { position: absolute; inset: 0; background: var(--bg-2); clip-path: polygon(100% 0, 100% 100%, 0 100%); }
  .slider { width: 220px; height: 24px; position: relative; display: flex; align-items: center; }
  .slider .tr { position: absolute; left: 0; right: 0; height: 4px; border-radius: 2px; background: var(--bg-4); }
  .slider .fl { position: absolute; left: 0; height: 4px; border-radius: 2px; background: var(--ember); }
  .slider .kn { position: absolute; width: 16px; height: 16px; margin-left: -8px; border-radius: 50%; background: var(--tx-1); box-shadow: var(--shadow-1); }
  .ticks { width: 220px; display: flex; justify-content: space-between; font-size: var(--t-micro); color: var(--tx-2); }
  .lim .tbl td { vertical-align: middle; }
  .lim .field { height: 26px; width: 96px; }
  .lim .key { font: 11px var(--font-mono); color: var(--tx-2); }
  .km .tbl td { padding-top: 5px; padding-bottom: 5px; }
  .rec { border: 1px dashed var(--focus); background: var(--info-soft); }
  `;

  const SECT = () => [
    ['pano', 'sliders', t('Görünüm', 'Appearance')], ['keyboard', 'keyboard', t('Klavye', 'Keyboard')], ['ajan', 'spark', t('Ajanlar ve hesaplar', 'Agents and accounts')],
    ['limit', 'gauge', t('Limitler', 'Limits')], ['bag', 'wifi', t('Bağlantı ve telefon', 'Connection and phone')], ['gun', 'download', t('Güncellemeler', 'Updates')],
    ['bil', 'bell', t('Bildirimler', 'Notifications')], ['ses', 'mic', t('Ses', 'Voice')], ['giz', 'lock', t('Gizlilik ve güvenlik', 'Privacy and security')], ['gel', 'cpu', t('Gelişmiş', 'Advanced')],
  ];

  function nav(cur, o = {}) {
    return `<nav class="sx-nav" aria-label="${t('Ayar bölümleri', 'Settings sections')}">
      <div class="field ${o.search ? 'focus' : ''}">${ic('search', 'sm tx-2')}<input aria-label="${t('Ayarlarda ara', 'Search settings')}" placeholder="${t('Ayarlarda ara…', 'Search settings…')}" value="${o.search || ''}">${k('⌘F')}</div>
      ${SECT().map(([id, i, n]) => `<button type="button" class="list-row" ${id === cur && !o.search ? 'aria-current="page"' : ''}>${ic(i, 'sm tx-2')}<span>${n}</span>${id === 'limit' ? `<span class="end t-meta tx-2"><span class="sr-only">, </span>14</span>` : ''}</button>`).join('')}
      <div class="grow"></div>
      <button type="button" class="list-row t-meta tx-2">${ic('file', 'sm')}<span class="mono">settings.json</span></button>
    </nav>`;
  }

  // ayar satırı: ad, yardım, CLI; sağda denetim + kullanılan değer + varsayılan
  const set = (name, help, cli, ctl, now) => `<div class="set" role="group" aria-label="${F.stripTags(name)}"><span class="nm">${name}</span>${help ? `<span class="hl">${help}</span>` : ''}${cli ? `<span class="cli">${cli}</span>` : ''}<div class="ctl">${ctl}${now ? `<span class="now">${now}</span>` : ''}</div></div>`;

  function appearance() {
    const th = (cls, label, on) => `<button type="button" role="radio" class="th" aria-checked="${on}"><span class="pv ${cls}" data-theme="${cls === 'l' ? 'light' : 'dark'}" aria-hidden="true"><i></i><span><b></b><b></b></span>${cls === 's' ? '<span data-theme="light" class="pv-l"></span>' : ''}</span>${label}</button>`;
    return `<div class="sx-h"><h2 class="t-h2">${t('Görünüm', 'Appearance')}</h2><span class="t-meta tx-2">${t('Değişiklik hemen uygulanır; bütün pencerelere ve telefona eşitlenir.', 'Changes apply at once and sync to every window and the phone.')}</span></div>
      ${set(t('Tema', 'Theme'), t('Tek belirteç dosyasından; kendi temanı da yükleyebilirsin.', 'From a single token file; you can load your own theme too.'), 'faustian ui theme set system',
        `<div class="themes" role="radiogroup" aria-label="${t('Tema', 'Theme')}">${th('l', t('Açık', 'Light'), false)}${th('d', t('Koyu', 'Dark'), false)}${th('s', t('Sistem', 'System'), true)}</div>`, t('Kullanılan: Koyu (sistemden)', 'In use: Dark (from system)'))}
      ${set(t('Yoğunluk', 'Density'), t('Sıkı, satır ve denetim boylarını küçültür; yazı boyu aynı kalır.', 'Compact shrinks rows and controls; text size stays.'), 'faustian ui density comfortable',
        F.seg(t('Yoğunluk', 'Density'), [['c', t('Rahat', 'Comfortable')], ['s', t('Sıkı', 'Compact')]], 'c'), t('Varsayılan: Rahat', 'Default: Comfortable'))}
      ${set(t('Yazı boyutu', 'Text size'), t('Düzen yazıyla birlikte büyür. Sistemin büyük yazı ayarı da uygulanır.', 'Layout grows with the text. The system large-text setting also applies.'), 'faustian ui font-size 13',
        `<div class="slider" role="slider" tabindex="0" aria-label="${t('Yazı boyutu', 'Text size')}" aria-valuemin="12" aria-valuemax="18" aria-valuenow="13" aria-valuetext="13 px"><span class="tr"></span><span class="fl" style="width:16.6%"></span><span class="kn" style="left:16.6%"></span></div><div class="ticks" aria-hidden="true"><span>12</span><span>13</span><span>14</span><span>15</span><span>16</span><span>17</span><span>18</span></div>`, t('13 px · varsayılan 13', '13 px · default 13'))}
      ${set(t('Ray konumu', 'Rail position'), t('Sol liste; ⌘B ile gizle ya da göster.', 'The left list; hide or show with ⌘B.'), 'faustian ui rail left',
        F.seg(t('Ray konumu', 'Rail position'), [['l', t('Solda', 'Left')], ['r', t('Sağda', 'Right')], ['h', t('Gizli', 'Hidden')]], 'l'), t('Varsayılan: Solda', 'Default: Left'))}
      ${set(t('Alt çekmece', 'Bottom drawer'), t('Terminal ve çıktıların yeri.', 'Where terminals and output live.'), 'faustian ui drawer bottom',
        F.seg(t('Alt çekmece', 'Bottom drawer'), [['b', t('Altta', 'Bottom')], ['r', t('Sağda', 'Right')]], 'b'), t('Varsayılan: Altta', 'Default: Bottom'))}
      ${set(t('Hareket', 'Motion'), t('Azalt: bütün geçişler kapanır, çalışan ajanın noktası durur.', 'Reduce: all transitions off, the working dot stops.'), 'faustian ui motion system',
        F.seg(t('Hareket', 'Motion'), [['s', t('Sistemi izle', 'Follow system')], ['r', t('Azalt', 'Reduce')], ['f', t('Tam', 'Full')]], 's'), t('Kullanılan: Tam (sistemden)', 'In use: Full (from system)'))}
      ${set(t('Yüksek kontrast', 'High contrast'), t('Kenarlar ve odak halkası kalınlaşır, soluk metin koyulaşır.', 'Borders and the focus ring get thicker, faint text gets darker.'), 'faustian ui contrast auto',
        F.toggle(t('Yüksek kontrast', 'High contrast'), false), t('Kapalı · sistem ayarı açılırsa kendiliğinden açılır', 'Off · turns on with the system setting'))}
      ${set(t('Dil', 'Language'), t('Arayüz, bildirimler ve sesli kip.', 'Interface, notifications and voice mode.'), 'faustian config set ui.lang tr',
        `<div style="width:200px">${F.select(t('Dil', 'Language'), t('Türkçe', 'English'), { hideLabel: true })}</div>`, t('Kullanılan: sistemden', 'In use: from system'))}`;
  }

  const LIMITS = () => [
    [t('Bölme sayısı', 'Panes per window'), 'ui.maxPanes', 12, 12, '1–24', t('Pencere', 'Window')],
    [t('Canlı sohbet adası', 'Live chat islands'), 'ui.liveIslands', 6, 6, '1–12', t('Pencere', 'Window')],
    [t('Ada bellek bütçesi (MB)', 'Island memory budget (MB)'), 'islands.chat.budgetMb', 195, 195, '64–1024', t('Uygulama', 'App')],
    [t('Yüklü sohbet öğesi', 'Loaded chat items'), 'chat.loadedItems', 200, 200, '50–2000', t('Sohbet', 'Chat')],
    [t('Aynı anda çalışan ajan', 'Concurrent agents'), 'agents.maxConcurrent', 8, 8, '1–32', t('Bilgisayar', 'Computer'), true],
    [t('Hesap devri eşiği', 'Account handover at'), 'accounts.handoverAt', pct(95), pct(90), `${pct(50)}–${pct(100)}`, t('Hesap', 'Account')],
    [t('İş kuyruğu', 'Job queue size'), 'jobs.maxQueue', 50, 50, '1–500', t('Bilgisayar', 'Computer')],
    [t('Önizleme sekmesi', 'Preview tabs'), 'preview.maxTabs', 24, 24, '1–48', t('Pencere', 'Window')],
    [t('Terminal geçmişi (satır)', 'Terminal scrollback (lines)'), 'terminal.scrollback', num(10000), num(10000), `${num(1000)}–${num(100000)}`, t('Terminal', 'Terminal')],
    [t('Ajan dosya yazma boyutu (MB)', 'Agent file write size (MB)'), 'agents.maxWriteMb', 20, 20, '1–200', t('Ajan', 'Agent'), true],
    [t('Ajan ağ isteği / dk', 'Agent network requests / min'), 'agents.netPerMin', 60, 60, '0–600', t('Ajan', 'Agent'), true],
    [t('Bildirim / dk', 'Notifications / min'), 'notify.maxPerMinute', 6, 6, '1–60', t('Kullanıcı', 'User')],
    [t('Uzak oturum ömrü (gün)', 'Remote session lifetime (days)'), 'remote.sessionDays', 30, 30, '1–365', t('Telefon', 'Phone'), true],
    [t('Sesle onay katı', 'Voice approval tier'), 'voice.maxTier', 'T2', 'T2', 'T0–T2', t('Ses', 'Voice'), true],
  ];

  function limits(o = {}) {
    const rows = LIMITS().slice(0, o.short ? 6 : 99).map(([n, key, v, d, r, sc, prot], i) => {
      const err = o.err && key === 'ui.maxPanes';
      return `<tr><td><span class="col"><span class="w-med">${n}${prot ? ` <span class="tag ember" title="${t('Seni korur: gevşetmek kartla onay ister', 'Protects you: loosening needs a card approval')}">${ic('shield', 'xs')}${t('korur', 'protects')}</span>` : ''}</span><span class="key">${key}</span></span></td>
        <td><div class="field ${err ? 'err' : ''}"><input class="num" aria-label="${F.stripTags(n)}" value="${err ? 40 : v}" ${err ? 'aria-invalid="true" aria-describedby="lim-err"' : ''}></div></td>
        <td class="t-meta tx-2">${d}</td><td class="t-meta tx-2 num">${r}</td><td class="t-meta tx-2">${sc}</td></tr>
        ${err ? `<tr><td colspan="5" style="border-bottom:0;padding-top:0"><div class="help err row" id="lim-err" role="alert">${ic('alert', 'xs')}<span>${t('40 kabul edilmedi: 1–24 arası olmalı. Değer 12 olarak kaldı; hiçbir şey değişmedi.', '40 was rejected: must be 1–24. The value stays 12; nothing changed.')}</span></div></td></tr>` : ''}`;
    }).join('');
    return `<div class="sx-h"><h2 class="t-h2">${t('Limitler', 'Limits')}</h2><span class="t-meta tx-2">${t('14 limit · tek kayıt · CLI, telefon ve MCP aynı değerleri görür', '14 limits · one registry · the CLI, phone and MCP see the same values')}</span><span class="grow"></span>${btn(t('Geçmiş', 'History'), { sm: true, icon: 'clock' })}${btn(t('Hepsini varsayılana döndür', 'Reset all to defaults'), { sm: true, kind: 'ghost' })}</div>
      <div class="lim"><table class="tbl" aria-label="${t('Limitler', 'Limits')}"><thead><tr><th>${t('Limit', 'Limit')}</th><th>${t('Değer', 'Value')}</th><th>${t('Varsayılan', 'Default')}</th><th>${t('Aralık', 'Range')}</th><th>${t('Kapsam', 'Scope')}</th></tr></thead><tbody>${rows}</tbody></table></div>
      <div class="banner" style="border:1px solid var(--line-1);border-radius:var(--r-md);margin-top:10px">${ic('clock', 'sm tx-2')}<span>${t('Son değişiklik: <span class="mono">ui.maxPanes</span> 8 → 12 · sen, Ayarlar\'dan · 2 sa önce', 'Last change: <span class="mono">ui.maxPanes</span> 8 → 12 · you, from Settings · 2 h ago')}</span><span class="end">${btn(t('Geri al', 'Undo'), { sm: true })}</span></div>
      <p class="t-meta tx-2" style="margin-top:8px">${t('Ajanlar MCP ile bir limiti yalnız sıkılaştırabilir; "korur" işaretli bir limiti gevşetmek senin kartla onayını ister.', 'Agents can only tighten a limit over MCP; loosening one marked "protects" needs your approval on a card.')} <span class="mono nowrap">faustian limit set ui.maxPanes 12</span></p>`;
  }

  function keymap() {
    const R = [
      [t('Komut paleti', 'Command palette'), '⌘K', t('Varsayılan', 'Default')], [t('Komut çubuğu', 'Command bar'), '⌘⇧P', 'VS Code'], [t('Yeni ajan', 'New agent'), '⌘N', t('Varsayılan', 'Default')],
      [t('Bekleyenler', 'Waiting on you'), '⌘I', t('Varsayılan', 'Default'), true], [t('Ajana git 1…9', 'Go to agent 1…9'), '⌘1…⌘9', t('Varsayılan', 'Default')], [t('Pano', 'Home'), '⌃⌘1', t('Varsayılan', 'Default')],
      [t('Seçimi ajana gönder', 'Send selection to agent'), '⌘L', t('Sen', 'You')], [t('Ajanı durdur', 'Stop agent'), '⌘.', t('Varsayılan', 'Default')], [t('Terminal çekmecesi', 'Terminal drawer'), '⌃`', 'VS Code'],
      [t('Bölgeler arası', 'Next region'), 'F6', t('Varsayılan', 'Default')], [t('Ayarlar', 'Settings'), '⌘,', 'VS Code'],
    ];
    return `<div class="sx-h"><h2 class="t-h2">${t('Klavye', 'Keyboard')}</h2><span class="t-meta tx-2">${t('Taban VS Code düzeni; üstüne Faustian\'ın tuşları, en üstte seninkiler.', 'Base is the VS Code layout; Faustian\'s keys on top, yours above all.')}</span><span class="grow"></span>${btn(t('keymap.json\'u aç', 'Open keymap.json'), { sm: true, icon: 'file' })}</div>
      <div class="banner halt" style="border:0;border-radius:var(--r-md);margin-bottom:8px">${ic('alert', 'sm')}<span><b>${t('1 çakışma:', '1 conflict:')}</b> ${t('⌘I hem Bekleyenler (Faustian, ayrılmış) hem Satır içi sohbet (VS Code). Ayrılmış tuş her yerde kazanır; Satır içi sohbet Kod\'da ⌃I olur.', '⌘I is both Waiting on you (Faustian, reserved) and Inline chat (VS Code). Reserved keys win everywhere; Inline chat becomes ⌃I in Code.')}</span><span class="end">${btn(t('Başka tuş ata', 'Assign another key'), { sm: true })}</span></div>
      <div class="field focus" style="margin-bottom:6px">${ic('search', 'sm tx-2')}<input aria-label="${t('Eylem ya da tuş ara', 'Search action or key')}" placeholder="${t('Eylem ya da tuş ara…', 'Search action or key…')}"></div>
      <div class="km"><table class="tbl" aria-label="${t('Kısayollar', 'Shortcuts')}"><thead><tr><th>${t('Eylem', 'Action')}</th><th>${t('Kısayol', 'Shortcut')}</th><th>${t('Kaynak', 'Source')}</th><th><span class="sr-only">${t('Düzenle', 'Edit')}</span></th></tr></thead><tbody>
        ${R.map(([a, key, src, conf], i) => `<tr ${i === 6 ? 'aria-selected="true"' : ''}><td>${a}${conf ? ` <span class="tag halt">${t('çakışma', 'conflict')}</span>` : ''}</td><td>${i === 6 ? `<span class="chip rec">${ic('keyboard', 'xs')}${t('Yeni tuşa bas… (Esc vazgeç)', 'Press new keys… (Esc cancels)')}</span>` : `<kbd class="kbd">${key}</kbd>`}</td><td class="t-meta tx-2">${src}</td><td>${btn(t('Değiştir', 'Change'), { sm: true, kind: 'ghost', sr: a })}</td></tr>`).join('')}
      </tbody></table></div>
      <p class="t-meta tx-2" style="margin-top:8px">${t('Tek harfli tuşlar (Y, A, N, J, K, S, R) yalnız bir kart ya da liste odaktayken çalışır, yazı alanında asla.', 'Single-letter keys (Y, A, N, J, K, S, R) only work when a card or list has focus, never in a text field.')} <span class="mono nowrap">faustian ui keymap check keymap.json</span></p>`;
  }

  function bar(o = {}) {
    return {
      title: t('Ayarlar', 'Settings'),
      meta: o.meta !== undefined ? o.meta : t('Bu Mac · kullanıcı ayarları', 'This Mac · user settings'),
      right: `${F.seg(t('Kapsam', 'Scope'), [['u', t('Kullanıcı', 'User')], ['p', t('Proje: kumbara', 'Project: kumbara')]], 'u')}${btn(t('İçe aktar', 'Import'), { sm: true, icon: 'download' })}`,
    };
  }

  function page(cur, content, o = {}) {
    return F.win({
      rail: { active: null, current: 'odeme' }, titlebar: { bell: 2 },
      bar: bar(o),
      body: `<div class="sx">${nav(cur, o)}<section class="sx-main" aria-label="${t('Ayar içeriği', 'Settings content')}"><div class="sx-in">${content}</div></section></div>`,
    });
  }

  F.screen({
    id: 'ayarlar', no: '19', title: ['Ayarlar', 'Settings'], css,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok', 'klavye'],
    extra: { klavye: ['Klavye ayarları', 'Keyboard settings'] },
    render: s => ({
      normal: () => page('pano', appearance()),
      bos: () => page('pano', F.empty({ icon: 'search', title: t('"kuantum" için ayar bulunamadı', 'No setting matches "quantum"'), text: t('Ayar adlarında, açıklamalarda ve anahtarlarda (örn. ui.maxPanes) aradım.', 'Searched setting names, descriptions and keys (e.g. ui.maxPanes).'), acts: `${btn(t('Aramayı temizle', 'Clear search'), { kbd: 'Esc' })}${btn(t('Komut paletinde ara', 'Search in the command palette'), { kind: 'ghost', kbd: '⌘K' })}` }), { search: t('kuantum', 'quantum'), meta: t('Arama: 0 sonuç', 'Search: 0 results') }),
      yukleniyor: () => page('pano', F.loadingBlock(t('Ayarlar yükleniyor', 'Loading settings')), { meta: t('Ayarlar hub\'dan okunuyor…', 'Reading settings from the hub…') }),
      hata: () => page('limit', limits({ short: true, err: true }), { meta: t('1 değer reddedildi', '1 value rejected') }),
      cok: () => page('limit', limits()),
      klavye: () => page('keyboard', keymap()),
    })[s](),
  });
})();
