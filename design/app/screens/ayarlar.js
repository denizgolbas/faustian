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
  .set .ctl .row { justify-content: flex-end; }
  .set .ctl .sel { width: 280px; }
  .nf { display: inline-flex; align-items: center; gap: 6px; font-size: var(--t-meta); color: var(--tx-2); }
  .nf .field { height: 26px; width: 72px; }
  .mt .tbl td, .mt .tbl th { padding-top: 5px; padding-bottom: 5px; }
  .mt .tbl td.c, .mt .tbl th.c { text-align: center; width: 92px; }
  .mt .tbl .check { margin: 0 auto; }
  .lockd { display: inline-flex; align-items: center; gap: 4px; font-size: var(--t-meta); color: var(--tx-2); }
  .sx-in > .banner { border: 1px solid var(--line-1); border-radius: var(--r-md); margin: 4px 0; }
  .paths { display: flex; flex-wrap: wrap; gap: 4px; justify-content: flex-end; max-width: 420px; }
  /* MCP sunucuları (98k3ly): kapsama göre gruplu satırlar; satır açılınca ayrıntı; ekle formu; kaldırma kartı */
  .ms-grp { font-size: var(--t-meta); color: var(--tx-2); font-weight: var(--w-medium); margin: 14px 0 4px; }
  .ms { border: 1px solid var(--line-1); border-radius: var(--r-md); overflow: hidden; }
  .ms-row { display: grid; grid-template-columns: 8px minmax(0, 1fr) auto; align-items: center; gap: 4px 10px; padding: 8px 12px; }
  .ms > [role="listitem"] + [role="listitem"] { border-top: 1px solid var(--line-1); }
  .ms-row.off .nm { color: var(--tx-2); font-weight: var(--w-regular); }
  .ms-open { all: unset; display: flex; flex-direction: column; gap: 2px; min-width: 0; cursor: pointer; border-radius: var(--r-sm); }
  .ms-open:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  .ms-open .l1 { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .ms-open .nm { font-weight: var(--w-medium); }
  .ms-open .meta { font-size: var(--t-meta); color: var(--tx-2); }
  .ms-open .tgt { font-family: var(--mono); font-size: var(--t-meta); color: var(--tx-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ms-open .miss { color: var(--err); }
  .ms-row > .seg { flex: none; }
  .ms-note { grid-column: 2 / 4; display: flex; align-items: center; gap: 6px; font-size: var(--t-meta); color: var(--ember-ink); }
  .ms-det { grid-column: 2 / 4; display: flex; flex-direction: column; gap: 10px; padding: 8px 0 4px; }
  .ms-det .kv { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 4px 14px; font-size: var(--t-meta); }
  .ms-det .kv > span:nth-child(odd) { color: var(--tx-2); }
  .ms-det .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .ms-det .chip[aria-disabled="true"] { opacity: 1; border-style: dashed; cursor: default; }
  .ms-det .acts { display: flex; gap: 6px; flex-wrap: wrap; }
  .ms-form { padding: 14px; display: flex; flex-direction: column; gap: 10px; margin-bottom: 6px; }
  .ms-form .two { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 10px; }
  .ms-pair { display: grid; grid-template-columns: 200px minmax(0, 1fr) auto; gap: 6px; align-items: center; }
  .ms-form .btn.ghost { align-self: flex-start; }
  .ms-form .foot { display: flex; align-items: center; gap: 8px; }
  .dlg-wrap { position: absolute; inset: 0; display: grid; place-items: center; z-index: 22; }
  .sx.dar { grid-template-columns: minmax(0, 1fr); max-width: 560px; border-right: 1px solid var(--line-1); }
  .sx.dar .sx-nav { display: none; }
  .sx.dar .sx-h { flex-wrap: wrap; }
  .sx.dar .sx-h h2 { white-space: nowrap; }
  .sx.dar .ms-form .two, .sx.dar .ms-pair { grid-template-columns: minmax(0, 1fr); }
  .sx.dar .ms-pair { grid-template-columns: minmax(0, 1fr) auto; }
  .sx.dar .ms-pair > :first-child { grid-column: 1 / 3; }
  .sx.dar .ms-row > .seg { grid-column: 2 / 4; justify-self: start; }
  /* MCP istemcileri (98k3ly 5b): istemci başına izinler; mcpServers izni bir gevşetme */
  .mc { border: 1px solid var(--line-1); border-radius: var(--r-md); padding: 12px 14px; display: flex; flex-direction: column; gap: 10px; }
  .mc-h { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .mc-h .nm { font-weight: var(--w-medium); }
  .mc-g { display: flex; flex-direction: column; gap: 2px; }
  .mc-g .g { display: grid; grid-template-columns: 16px minmax(0, 1fr); gap: 2px 10px; align-items: start; padding: 5px 0; }
  .mc-g .g .check { margin-top: 2px; }
  .mc-g .g .hl { grid-column: 2; font-size: var(--t-meta); color: var(--tx-2); }
  .mc-g .g.loose { border-top: 1px solid var(--line-1); margin-top: 4px; padding-top: 9px; }
  .mc-g .g .warn { grid-column: 2; display: flex; gap: 6px; align-items: flex-start; font-size: var(--t-meta); color: var(--ember-ink); }
  .mc-g .g .warn .ic { margin-top: 2px; flex: none; }
  `;

  const SECT = () => [
    ['pano', 'sliders', t('Görünüm', 'Appearance')], ['keyboard', 'keyboard', t('Klavye', 'Keyboard')], ['ajan', 'spark', t('Ajanlar ve hesaplar', 'Agents and accounts')], ['mcp', 'tool', t('MCP sunucuları', 'MCP servers')], ['ist', 'link', t('MCP istemcileri', 'MCP clients')],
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
    const th = (cls, label, on) => `<button type="button" role="radio" class="th" aria-checked="${on}"${on ? '' : ' tabindex="-1"'}><span class="pv ${cls}" data-theme="${cls === 'l' ? 'light' : 'dark'}" aria-hidden="true"><i></i><span><b></b><b></b></span>${cls === 's' ? '<span data-theme="light" class="pv-l"></span>' : ''}</span>${label}</button>`;
    return `<div class="sx-h"><h2 class="t-h2">${t('Görünüm', 'Appearance')}</h2><span class="t-meta tx-2">${t('Değişiklik hemen uygulanır; bütün pencerelere ve telefona eşitlenir.', 'Changes apply at once and sync to every window and the phone.')}</span></div>
      ${set(t('Tema', 'Theme'), t('Tek belirteç dosyasından; kendi temanı da yükleyebilirsin.', 'From a single token file; you can load your own theme too.'), 'faustian ui theme set system',
        `<div class="themes" role="radiogroup" aria-label="${t('Tema', 'Theme')}">${th('l', t('Açık', 'Light'), false)}${th('d', t('Koyu', 'Dark'), false)}${th('s', t('Sistem', 'System'), true)}</div>`, (F.P.theme === 'light' ? t('Kullanılan: Açık (sistemden)', 'In use: Light (from system)') : t('Kullanılan: Koyu (sistemden)', 'In use: Dark (from system)')))}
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
      ${set(t('Dil', 'Language'), t('Arayüz, bildirimler ve sesli kip.', 'Interface, notifications and voice mode.'), `faustian settings set ui.lang ${F.EN ? 'en' : 'tr'}`,
        `<div style="width:200px">${F.select(t('Dil', 'Language'), t('Türkçe', 'English'), { hideLabel: true })}</div>`, t('Kullanılan: sistemden', 'In use: from system'))}`;
  }

  const LIMITS = () => [
    [t('Bölme sayısı', 'Panes per window'), 'ui.maxPanes', 12, 6, '1–64', t('Pencere', 'Window')],
    [t('Canlı sohbet adası', 'Live chat islands'), 'ui.liveIslands', 6, 6, '1–16', t('Pencere', 'Window')],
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
        <td><div class="field ${err ? 'err' : ''}"><input class="num" aria-label="${F.stripTags(n)}" value="${err ? 80 : v}" ${err ? 'aria-invalid="true" aria-describedby="lim-err"' : ''}></div></td>
        <td class="t-meta tx-2">${d}</td><td class="t-meta tx-2 num">${r}</td><td class="t-meta tx-2">${sc}</td></tr>
        ${err ? `<tr><td colspan="5" style="border-bottom:0;padding-top:0"><div class="help err row" id="lim-err" role="alert">${ic('alert', 'xs')}<span>${t('80 kabul edilmedi: 1–64 arası olmalı. Değer 12 olarak kaldı; hiçbir şey değişmedi.', '80 was rejected: must be 1–64. The value stays 12; nothing changed.')}</span></div></td></tr>` : ''}`;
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
      [t('Yeni sohbet', 'New chat'), '⌘J', 'v2'], [t('Yeni sohbet (ikinci tuş)', 'New chat (second key)'), '⌘⇧J', 'v2'], [t('Sohbetlerde ara', 'Search chats'), '⌥⌘J', 'v2'],
      [t('Sonraki / önceki bölme', 'Next / previous pane'), '⌥⌘→ / ⌥⌘←', t('Varsayılan', 'Default')],
    ];
    return `<div class="sx-h"><h2 class="t-h2">${t('Klavye', 'Keyboard')}</h2><span class="t-meta tx-2">${t('Taban VS Code düzeni; üstüne Faustian\'ın tuşları, en üstte seninkiler.', 'Base is the VS Code layout; Faustian\'s keys on top, yours above all.')}</span><span class="grow"></span>${btn(t('keymap.json\'u aç', 'Open keymap.json'), { sm: true, icon: 'file' })}</div>
      <div class="banner halt" style="border:0;border-radius:var(--r-md);margin-bottom:8px">${ic('alert', 'sm')}<span><b>${t('1 çakışma:', '1 conflict:')}</b> ${t('⌘I hem Bekleyenler (Faustian, ayrılmış) hem Satır içi sohbet (VS Code). Ayrılmış tuş her yerde kazanır; Satır içi sohbet Kod\'da varsayılan tuş almaz; seçimi ⌘L ile ajana ver.', '⌘I is both Waiting on you (Faustian, reserved) and Inline chat (VS Code). Reserved keys win everywhere; Inline chat gets no default key in Code; send the selection to an agent with ⌘L.')}</span><span class="end">${btn(t('Başka tuş ata', 'Assign another key'), { sm: true })}</span></div>
      <div class="field focus" style="margin-bottom:6px">${ic('search', 'sm tx-2')}<input aria-label="${t('Eylem ya da tuş ara', 'Search action or key')}" placeholder="${t('Eylem ya da tuş ara…', 'Search action or key…')}"></div>
      <div class="km"><table class="tbl" aria-label="${t('Kısayollar', 'Shortcuts')}"><thead><tr><th>${t('Eylem', 'Action')}</th><th>${t('Kısayol', 'Shortcut')}</th><th>${t('Kaynak', 'Source')}</th><th><span class="sr-only">${t('Düzenle', 'Edit')}</span></th></tr></thead><tbody>
        ${R.map(([a, key, src, conf], i) => `<tr ${i === 6 ? 'aria-selected="true"' : ''}><td>${a}${conf ? ` <span class="tag halt">${t('çakışma', 'conflict')}</span>` : ''}</td><td>${i === 6 ? `<span class="chip rec">${ic('keyboard', 'xs')}${t('Yeni tuşa bas… (Esc vazgeç)', 'Press new keys… (Esc cancels)')}</span>` : `<kbd class="kbd">${key}</kbd>`}</td><td class="t-meta tx-2">${src}</td><td>${btn(t('Değiştir', 'Change'), { sm: true, kind: 'ghost', sr: a })}</td></tr>`).join('')}
      </tbody></table></div>
      <p class="t-meta tx-2" style="margin-top:8px">${t('Tek harfli tuşlar (Y, A, N, J, K, S, R) yalnız bir kart ya da liste odaktayken çalışır, yazı alanında asla.', 'Single-letter keys (Y, A, N, J, K, S, R) only work when a card or list has focus, never in a text field.')} <span class="mono nowrap">faustian ui keymap check keymap.json</span></p>`;
  }


  // --- yardımcılar: bölüm başlığı, sayı alanı, seçici ilkesi ---
  const head = (title, meta, right = '') => `<div class="sx-h"><h2 class="t-h2">${title}</h2>${meta ? `<span class="t-meta tx-2">${meta}</span>` : ''}${right ? `<span class="grow"></span>${right}` : ''}</div>`;
  const numf = (label, value, unit) => `<span class="nf"><span class="field"><input class="num" aria-label="${F.stripTags(label)}" value="${value}"></span>${unit}</span>`;
  const sel = (label, value) => `<div class="sel">${F.select(label, value, { hideLabel: true })}</div>`;
  const backAuto = sr => btn(t('Otomatik\'e dön', 'Back to Automatic'), { sm: true, kind: 'ghost', sr });
  const lockd = text => `<span class="lockd">${ic('lock', 'xs')}${text}</span>`;
  const G = () => ` <span class="tag info">${ic('shield', 'xs')}${t('güvenlik', 'security')}</span>`;

  // Ajanlar ve hesaplar: yeni sohbetlerin varsayılanları (plan/13 seçici tablosu)
  function agents() {
    const rows = D.ACCOUNTS.map((a, i) => `<tr><td><span class="w-med">${a.name}</span></td><td class="t-meta tx-2">${D.TOOLS && D.TOOLS[a.tool] ? D.TOOLS[a.tool].name : a.tool}</td><td style="width:260px">${F.select(t('Varsayılan model', 'Default model') + ' · ' + F.stripTags(a.name), i === 3 ? `${t('Otomatik', 'Automatic')} <span class="tx-2">→ ${a.model}</span>` : a.model, { hideLabel: true })}</td></tr>`).join('');
    return head(t('Ajanlar ve hesaplar', 'Agents and accounts'), t('Yeni sohbetlerin varsayılanları; her sohbet kendi seçimini değiştirebilir.', 'Defaults for new chats; every chat can change its own choice.'))
      + set(t('Hesap başına varsayılan model', 'Default model per account'), t('Hesap ve kullanım Hesaplar sayfasında.', 'Accounts and usage live on the Accounts page.'), t('faustian account model &lt;hesap&gt; &lt;model&gt;', 'faustian account model &lt;account&gt; &lt;model&gt;'),
        btn(t('Hesaplar\'ı aç', 'Open Accounts'), { sm: true, icon: 'user' }), '')
      + `<div class="mt"><table class="tbl" aria-label="${t('Hesap başına varsayılan model', 'Default model per account')}"><thead><tr><th>${t('Hesap', 'Account')}</th><th>${t('Araç', 'Tool')}</th><th>${t('Varsayılan model', 'Default model')}</th></tr></thead><tbody>${rows}</tbody></table></div>`
      + set(t('Worktree, başlarken', 'Worktree, on start'), t('Otomatik, aynı projede başka ajan çalışıyorsa kendisi yeni worktree açar.', 'Automatic opens a new worktree itself when another agent works in the same project.'), 'faustian start --worktree auto',
        sel(t('Worktree, başlarken', 'Worktree, on start'), `${t('Otomatik', 'Automatic')} <span class="tx-2">→ ${t('Aynı klasör', 'Same folder')}</span>`), t('Şu an: Aynı klasör (kumbara\'da başka ajan yok) · varsayılan Otomatik', 'Now: Same folder (no other agent in kumbara) · default Automatic'))
      + set(t('Worktree, sohbet kapanınca ya da devredilince', 'Worktree, when the chat closes or is handed over'), t('Bekleyen değişiklik varsa Temizle yine sorar.', 'Clean still asks when changes are pending.'), 'faustian limit set worktree.onClose ask',
        F.seg(t('Worktree, sohbet kapanınca', 'Worktree, when the chat closes'), [['ask', t('Sor', 'Ask')], ['keep', t('Tut', 'Keep')], ['clean', t('Temizle', 'Clean')]], 'ask'), t('Varsayılan: Sor', 'Default: Ask'))
      + set(t('Ajanın çalıştığı yer', 'Where the agent runs'), t('Konteynerde: proje klasörü bağlanır, geri kalan her şey yalıtılır.', 'In a container: the project folder is mounted, everything else is isolated.'), 'faustian start --in host',
        F.seg(t('Ajanın çalıştığı yer', 'Where the agent runs'), [['host', t('Bu bilgisayarda', 'On this computer')], ['box', t('Konteynerde', 'In a container')]], 'host'), t('Varsayılan: Bu bilgisayarda', 'Default: On this computer'))
      + set(t('Docker motoru', 'Docker engine'), t('Docker Desktop, OrbStack, Colima, Podman ya da Bilgisayarlar altındaki bir sunucu.', 'Docker Desktop, OrbStack, Colima, Podman or a server under Computers.'), 'faustian docker engine auto',
        sel(t('Docker motoru', 'Docker engine'), `${t('Otomatik', 'Automatic')} <span class="tx-2">→ OrbStack 1.9</span>`), t('Kullanılan: OrbStack (çalışan tek motor)', 'In use: OrbStack (the only engine running)'))
      + set(t('Ajan web sayfası açınca', 'When an agent opens a web page'), t('Ajan tarayıcısı ayrı ve geçici profil kullanır; senin tarayıcına dokunmaz.', 'The agent browser uses a separate, temporary profile; it never touches your browser.'), 'faustian settings set agents.web preview',
        `<div class="row gap-2">${backAuto(t('Ajan web sayfası açınca', 'When an agent opens a web page'))}${F.seg(t('Ajan web sayfası açınca', 'When an agent opens a web page'), [['auto', t('Otomatik', 'Automatic')], ['br', t('Ajan tarayıcısı', 'Agent browser')], ['pv', t('Önizleme', 'Preview')]], 'pv')}</div>`,
        t('Elle seçildi: Önizleme · Otomatik olsa: Ajan tarayıcısı', 'Chosen by you: Preview · Automatic would use: Agent browser'));
  }

  // Bağlantı ve telefon: yol seçicisi cihaz başına, Cloudflare ön hazırlığı (plan/13), telefon limitleri (plan/18)
  function connection() {
    const dev = [
      [t('iPhone 16 · telefon', 'iPhone 16 · phone'), `${t('Otomatik', 'Automatic')} <span class="tx-2">→ iroh ${t('doğrudan', 'direct')}</span>`, `<span class="tag ok">iroh ${t('doğrudan', 'direct')}</span>`, false],
      [t('Pixel 9 · telefon', 'Pixel 9 · phone'), 'Cloudflare ' + t('adlı tünel', 'named tunnel'), `<span class="tag info">Cloudflare</span>`, true],
      [t('Ofis Linux · bilgisayar', 'Office Linux · computer'), `${t('Otomatik', 'Automatic')} <span class="tx-2">→ Wi-Fi</span>`, `<span class="tag ok">Wi-Fi</span>`, false],
    ];
    return head(t('Bağlantı ve telefon', 'Connection and phone'), t('Önce aynı Wi-Fi, sonra iroh, en son Cloudflare.', 'Same Wi-Fi first, then iroh, Cloudflare last.'), btn(t('Cihaz eşle', 'Pair a device'), { sm: true, icon: 'qr' }))
      + set(t('Telefon erişimi', 'Phone access'), t('Yerel ağ kapısı yalnız bu açıkken dinler; eşleme 5 dakikalık pencerede.', 'The local network port only listens while this is on; pairing has a 5-minute window.'), 'faustian phone access on',
        F.toggle(t('Telefon erişimi', 'Phone access'), true), t('Açık · 3 cihaz eşli', 'On · 3 devices paired'))
      + `<div class="mt"><table class="tbl" aria-label="${t('Cihaz başına bağlantı yolu', 'Connection route per device')}"><thead><tr><th>${t('Cihaz', 'Device')}</th><th>${t('Bağlantı yolu', 'Connection route')}</th><th>${t('Şu an', 'Now')}</th><th><span class="sr-only">${t('Eylem', 'Action')}</span></th></tr></thead><tbody>
        ${dev.map(([n, r, b, man]) => `<tr><td class="w-med">${n}</td><td style="width:280px">${F.select(t('Bağlantı yolu', 'Connection route') + ' · ' + F.stripTags(n), r, { hideLabel: true })}</td><td>${b}</td><td>${man ? backAuto(F.stripTags(n)) : ''}</td></tr>`).join('')}
      </tbody></table></div>`
      + set(t('Cloudflare yedeğini önceden hazırla', 'Prepare the Cloudflare fallback in advance'), t('Yedek tünel arka planda açılır; düşüldüğünde adres zaten çalışır.', 'The fallback tunnel opens in the background; when it is needed the address already works.'), 'faustian phone prewarm paired',
        F.seg(t('Cloudflare yedeğini önceden hazırla', 'Prepare the Cloudflare fallback in advance'), [['off', t('Kapalı', 'Off')], ['paired', t('Yalnız telefon eşliyken', 'Only while a phone is paired')], ['always', t('Her zaman', 'Always')]], 'paired'),
        `<span class="tag ok">${ic('check', 'xs')}${t('Cloudflare hazır', 'Cloudflare ready')}</span>`)
      + set(t('Hub açılışta başlasın', 'Start the hub at login'), t('İlk telefon eşlenince bir kez soruldu; cevabın "Hayır".', 'Asked once when the first phone was paired; you said "No".'), 'faustian service install',
        F.toggle(t('Hub açılışta başlasın', 'Start the hub at login'), false), t('Kapalı (varsayılan)', 'Off (default)'))
      + set(t('Telefon erişimi süresi', 'Phone access lifetime') + G(), t('Süre dolunca erişim kapanır; yeniden açmak bu bilgisayardan.', 'When it runs out, access closes; reopen it from this computer.'), 'faustian limit set remote.expiryHours 12',
        numf(t('Telefon erişimi süresi (saat)', 'Phone access lifetime (hours)'), 12, t('sa', 'h')), t('Varsayılan 12 · aralık 1–720', 'Default 12 · range 1–720'))
      + set(t('Bağlanmayan eşleşme düşer', 'Unused pairings expire') + G(), '', 'faustian limit set phone.pairingExpiryDays 90',
        numf(t('Bağlanmayan eşleşme düşer (gün)', 'Unused pairings expire (days)'), 90, t('gün', 'days')), t('Varsayılan 90 · aralık 7–365', 'Default 90 · range 7–365'))
      + set(t('Telefonda terminal', 'Terminal on the phone'), t('3.0\'dan sonra yazma, biyometriyle açılabilecek.', 'After 3.0, typing can be unlocked with biometrics.'), '',
        lockd(t('Yalnız okunur', 'Read-only')), '');
  }

  // Güncellemeler: kanal seçicisi (plan/13), updates.* (plan/18), sessiz kurulum (karar 21)
  function updates() {
    return head(t('Güncellemeler', 'Updates'), t('Faustian 3.0.0-beta.4 · son denetim 14 dk önce', 'Faustian 3.0.0-beta.4 · last checked 14 min ago'), btn(t('Şimdi denetle', 'Check now'), { sm: true, icon: 'refresh', kbd: '⌘R' }))
      + `<div class="banner">${ic('download', 'sm tx-2')}<span><b>3.0.0-beta.5</b> ${t('indirildi. 2 ajan çalışıyor; turları bitince sessizce kurulur, üst çubukta rozet çıkar.', 'is downloaded. 2 agents are working; it installs quietly when their turns end, with a badge in the top bar.')}</span><span class="end">${btn(t('Sürüm notları', 'Release notes'), { sm: true, kind: 'ghost' })}</span></div>`
      + set(t('Güncellemeleri denetle', 'Check for updates'), t('Dosyalar GitHub\'da; akış imzalı ve 30 gün geçerli.', 'Files are on GitHub; the feed is signed and valid for 30 days.'), 'faustian limit set updates.check on',
        F.toggle(t('Güncellemeleri denetle', 'Check for updates'), true), t('Açık (varsayılan)', 'On (default)'))
      + set(t('Kanal', 'Channel'), t('Beta yeni özellikleri önce alır.', 'Beta gets new features first.'), 'faustian update channel beta',
        F.seg(t('Kanal', 'Channel'), [['stable', t('Kararlı', 'Stable')], ['beta', 'Beta']], 'beta'), t('Varsayılan: Beta', 'Default: Beta'))
      + set(t('Ne zaman kurulur', 'When it installs'), t('Ajan turu sürerken kurulmaz. Ana sürüm geçişi (ör. 3 → 4) her zaman sorulur.', 'Never during an agent turn. A major version change (e.g. 3 → 4) is always asked.'), '',
        lockd(t('Tur bitince, sessizce', 'After the turn, quietly')), '')
      + set(t('Denetim aralığı', 'Check interval'), '', 'faustian limit set updates.interval 6',
        numf(t('Denetim aralığı (saat)', 'Check interval (hours)'), 6, t('sa', 'h')), t('Varsayılan 6 · aralık 1–168', 'Default 6 · range 1–168'))
      + set(t('İndirme takılırsa bırak', 'Give up a stalled download after'), t('Kaldığı yerden sürer; sonraki denetimde yeniden dener.', 'It resumes where it stopped; the next check tries again.'), 'faustian limit set updates.downloadStall 60',
        numf(t('İndirme takılırsa bırak (saniye)', 'Give up a stalled download after (seconds)'), 60, t('sn', 's')), t('Varsayılan 60 · aralık 10–600', 'Default 60 · range 10–600'));
  }

  // Bildirimler: kanal × olay tablosu (bildirim kanalları seçicisi, plan/13); karar 27 ve plan/16 kuralları
  function notifications() {
    const CH = [t('Masaüstü', 'Desktop'), t('Telefon', 'Phone'), t('Ses', 'Voice'), t('Uygulama içi', 'In the app')];
    const EV = [
      [t('İzin istiyor', 'Needs permission'), [1, 1, 1, 1]], [t('Soru soruyor', 'Asking a question'), [1, 1, 1, 1]],
      [t('Bitti (alt işler dahil)', 'Done (sub-tasks included)'), [1, 0, 0, 1]], [t('Hata', 'Error'), [1, 1, 0, 1]],
      [t('Limit doldu', 'Limit reached'), [1, 1, 0, 1]], [t('Zamanlanmış iş düştü (toplu)', 'Scheduled job failed (grouped)'), [0, 1, 0, 1]],
      [t('Yeni cihaz eşlendi', 'New device paired'), [1, 1, 1, 1], true],
    ];
    const cell = (ev, ch, on, locked) => locked
      ? `<td class="c"><span class="check" role="checkbox" aria-checked="true" aria-disabled="true" tabindex="0" aria-label="${F.stripTags(ev)} · ${ch}">${ic('lock', 'xs')}</span></td>`
      : `<td class="c">${F.check(`${F.stripTags(ev)} · ${ch}`, !!on)}</td>`;
    return head(t('Bildirimler', 'Notifications'), t('Bildirim, ses ve sesli mod aynı sözcükleri kullanır.', 'Notifications, voice and voice mode use the same words.'), btn(t('Deneme bildirimi gönder', 'Send a test notification'), { sm: true, icon: 'bell' }))
      + `<div class="mt"><table class="tbl" aria-label="${t('Bildirim kanalları', 'Notification channels')}"><thead><tr><th>${t('Olay', 'Event')}</th>${CH.map(c => `<th class="c">${c}</th>`).join('')}</tr></thead><tbody>
        ${EV.map(([ev, on, locked]) => `<tr><td>${ev}${locked ? G() : ''}</td>${CH.map((c, i) => cell(ev, c, on[i], locked)).join('')}</tr>`).join('')}
      </tbody></table></div>`
      + `<p class="t-meta tx-2" style="margin:6px 0 4px">${t('Başarılı yeniden deneme bildirim göndermez; başarısızlar tek toplu bildirimdir. Alt işler bitmeden "Bitti" gelmez. Yeni cihaz bildirimi kapatılamaz.', 'A retry that succeeds sends nothing; failures come as one grouped notification. "Done" never arrives before the sub-tasks finish. The new-device notice cannot be turned off.')} <span class="mono nowrap">faustian notify set waiting.phone on</span></p>`
      + set(t('Rahatsız etme', 'Do not disturb'), t('Açıkken yalnız izin ve soru bildirimleri gelir.', 'While on, only permission and question notifications arrive.'), 'faustian notify dnd system',
        F.seg(t('Rahatsız etme', 'Do not disturb'), [['off', t('Kapalı', 'Off')], ['system', t('Sistemi izle', 'Follow system')], ['hours', t('Saat aralığı', 'Hours')]], 'system'), t('Kullanılan: Kapalı (sistemde Odak kapalı)', 'In use: Off (system Focus is off)'))
      + set(t('Ekranda en çok açılır kart', 'Most pop-up cards on screen'), t('Fazlası Bekleyenler\'de sıraya girer.', 'The rest queue in Waiting on you.'), 'faustian limit set ui.popupCards 24',
        numf(t('Ekranda en çok açılır kart', 'Most pop-up cards on screen'), 24, t('kart', 'cards')), t('Varsayılan 24 · aralık 4–100', 'Default 24 · range 4–100'));
  }

  // Ses: STT motoru ve TTS sesi seçicisi (plan/13, plan/14); sessiz düşüş yok örneği; voice.* (plan/18)
  function voice() {
    return head(t('Ses', 'Voice'), t('Ses tamamen bu bilgisayarda işlenir · mikrofon izni verildi', 'Voice is processed entirely on this computer · microphone permission granted'))
      + set(t('Sesli mod', 'Voice mode'), t('Bas-konuş: mikrofon yalnız tuşla ya da Faustian bir şey sorduktan sonraki cevap penceresinde açılır.', 'Push to talk: the microphone only opens on the key, or in the answer window after Faustian asks something.'), 'faustian voice on',
        F.toggle(t('Sesli mod', 'Voice mode'), true), `<span class="st halt">${ic('pause')}${t('Beklemede', 'On hold')}</span>`)
      + set(t('Konuşma tanıma motoru', 'Speech recognition engine'), t('Apple dikte, whisper.cpp ya da Vosk.', 'Apple dictation, whisper.cpp or Vosk.'), 'faustian voice stt whisper',
        `<div class="row gap-2">${backAuto(t('Konuşma tanıma motoru', 'Speech recognition engine'))}${sel(t('Konuşma tanıma motoru', 'Speech recognition engine'), 'whisper.cpp · large-v3-turbo')}</div>`, t('Elle seçildi · Otomatik olsa: Apple dikte', 'Chosen by you · Automatic would use: Apple dictation'))
      + `<div class="banner err" role="alert">${ic('alert', 'sm')}<span>${t('<b>whisper.cpp açılamadı:</b> large-v3-turbo modeli indirilmedi (1,6 GB). Başka motora geçilmedi; sesli mod beklemede.', '<b>whisper.cpp could not start:</b> the large-v3-turbo model is not downloaded (1.6 GB). Nothing else was switched in; voice mode is on hold.')}</span><span class="end row gap-2">${btn(t('Modeli indir', 'Download the model'), { sm: true, icon: 'download' })}${backAuto(t('Konuşma tanıma motoru', 'Speech recognition engine'))}</span></div>`
      + set(t('Güvenlik kelimeleri', 'Safety words'), t('onayla, evet, reddet, hayır, sonra, tekrar, anlamadım, dur, iptal. İki motor aynı sonucu vermezse hiçbir işlem yapılmaz.', 'approve, yes, reject, no, later, again, didn\'t understand, stop, cancel. If the two engines disagree, nothing is done.'), '',
        lockd(t('Vosk small-tr · her zaman açık', 'Vosk small-tr · always on')), '')
      + set(t('Okuyan ses', 'Reading voice'), t('Sistem sesleri; bulut ses yok.', 'System voices; no cloud voice.'), 'faustian voice tts auto',
        `<div class="row gap-2">${btn(t('Dinle', 'Listen'), { sm: true, icon: 'play' })}${sel(t('Okuyan ses', 'Reading voice'), `${t('Otomatik', 'Automatic')} <span class="tx-2">→ Yelda (${t('geliştirilmiş', 'enhanced')})</span>`)}</div>`, t('Kullanılan: Yelda (geliştirilmiş), macOS', 'In use: Yelda (enhanced), macOS'))
      + set(t('Bas-konuş tetiği', 'Push-to-talk trigger'), t('Sürekli açık mikrofon yok.', 'No always-on microphone.'), '',
        `<div class="row gap-2">${btn(t('Tuş ata', 'Assign a key'), { sm: true, icon: 'keyboard' })}<span class="t-ui">${t('Kulaklık medya tuşu', 'Headset media button')}</span></div>`, t('Varsayılan: kulaklık medya tuşu', 'Default: headset media button'))
      + set(t('Cevap penceresi, yeniden sorma, soru uzunluğu', 'Answer window, re-asks, question length'), t('Anlaşılmayan cevapta soru kaybolmaz; yeniden sorar.', 'An unclear answer never loses the question; it asks again.'), 'faustian limit set voice.answerWindow 8',
        `<div class="row gap-2">${numf(t('Cevap penceresi (saniye)', 'Answer window (seconds)'), 8, t('sn', 's'))}${numf(t('Yeniden sorma (kez)', 'Re-asks (times)'), 2, t('kez', 'times'))}${numf(t('Okunan soru en çok (kelime)', 'Spoken question at most (words)'), 12, t('kelime', 'words'))}</div>`,
        t('Varsayılanlar 8 sn · 2 kez · 12 kelime', 'Defaults 8 s · 2 times · 12 words'));
  }

  // Gizlilik ve güvenlik: çökme raporu, ekran görüntüsü, otomatik kabul, hassas dosyalar, saklama (plan/13, plan/18 G sınıfı)
  function privacy() {
    const SENS = ['~/.zshrc', '~/.bashrc', '~/.ssh/', '~/Library/LaunchAgents', 'systemd --user', '.git/hooks', '.github/workflows', '~/.faustian/settings'];
    return head(t('Gizlilik ve güvenlik', 'Privacy and security'), t('"Güvenlik" işaretli bir ayarı ajan yalnız sıkılaştırabilir; gevşetmek her zaman kartla senin onayını ister.', 'An agent can only tighten a setting marked "security"; loosening it always needs your approval on a card.'))
      + set(t('Çökme raporları', 'Crash reports') + G(), t('İlk çökmede bir kez sorulur. Bellek dökümü asla kendiliğinden gitmez.', 'Asked once, at the first crash. A memory dump is never sent on its own.'), 'faustian limit set crash.send ask',
        F.seg(t('Çökme raporları', 'Crash reports'), [['ask', t('Sor', 'Ask')], ['always', t('Her zaman', 'Always')], ['never', t('Asla', 'Never')]], 'ask'), t('Varsayılan: Sor · hiç rapor gönderilmedi', 'Default: Ask · no report sent yet'))
      + set(t('Ajanlara ekran görüntüsü', 'Screenshots for agents') + G(), t('Yalnız Faustian penceresinden; öbür sohbet bölmeleri bulanık.', 'Only from the Faustian window; other chat panes are blurred.'), 'faustian settings set agents.screenshots off',
        F.toggle(t('Ajanlara ekran görüntüsü', 'Screenshots for agents'), false), t('Kapalı · 1 projede hatırlandı: harita-servisi', 'Off · remembered in 1 project: harita-servisi'))
      + set(t('Otomatik kabul (proje: kumbara)', 'Auto-accept (project: kumbara)') + G(), t('Hassas dosyalar yine bekler; her şey defterde kalır ve geri alınır. Yalnız sen değiştirirsin.', 'Sensitive files still wait; everything stays in the ledger and can be undone. Only you can change it.'), 'faustian project auto-accept kumbara off',
        F.toggle(t('Otomatik kabul (proje: kumbara)', 'Auto-accept (project: kumbara)'), false), t('Kapalı (varsayılan)', 'Off (default)'))
      + set(t('Hassas dosyalar her zaman bekler', 'Sensitive files always wait'), t('Ajan bunlara dokunursa kart çıkar; denetim günlüğüne işaretli yazılır.', 'If an agent touches one, a card appears; it is logged and marked.'), '',
        `<span class="paths">${SENS.map(x => `<span class="tag mono">${x}</span>`).join('')}</span>`, '')
      + set(t('Push ve yıkıcı Docker işleri onay ister', 'Push and destructive Docker work need approval'), t('Push, force push, dal silme, geçmiş yazma; konteyner, imaj ve volume silme.', 'Push, force push, branch delete, history rewrite; deleting containers, images and volumes.'), '',
        lockd(t('Açık · ajan için kapatılamaz', 'On · cannot be turned off for agents')), '')
      + set(t('Sohbet kopyaları diskte', 'Chat copies on disk'), t('Yalnız sana açık. Sohbet silinince gövde önbelleği de silinir.', 'Only open to you. Deleting a chat deletes its body cache too.'), 'faustian limit set chats.transcriptRetentionDays 30',
        numf(t('Sohbet kopyaları diskte (gün)', 'Chat copies on disk (days)'), 30, t('gün', 'days')), `<span class="tag ok">${ic('lock', 'xs')}${t('Disk şifrelemesi açık', 'Disk encryption on')}</span>`)
      + set(t('Denetim günlüğü', 'Audit log'), t('Yalnız bu bilgisayarda tutulur. "Sorun bildir" dosyası temizlenir ve göndermeden önce gösterilir.', 'Kept only on this computer. The "Report a problem" file is cleaned and shown before it is sent.'), 'faustian audit --since 24h',
        `<div class="row gap-2">${btn(t('Son 24 saatte uzaktan yapılanlar', 'Done remotely in the last 24 hours'), { sm: true, icon: 'clock' })}${btn(t('Sorun bildir', 'Report a problem'), { sm: true, kind: 'ghost' })}</div>`, '');
  }

  // Gelişmiş: yüzey türü (geliştirici seçeneği, plan/13), hub ve MCP limitleri (plan/18), veri ve tanı
  function advanced() {
    const SURF = [[t('Sohbet', 'Chat'), true, t('Web adası', 'Web island')], [t('Terminal', 'Terminal'), false, 'GPUI'], [t('Önizleme', 'Preview'), true, t('Web adası', 'Web island')], [t('Kod', 'Code'), false, 'GPUI']];
    return head(t('Gelişmiş', 'Advanced'), t('Geliştirici seçenekleri; düzenleri bozmaz.', 'Developer options; they never break your layouts.'), btn(t('faustian doctor çalıştır', 'Run faustian doctor'), { sm: true, icon: 'checks' }))
      + set(t('Panel yüzey türü', 'Panel surface type'), t('Her panel türü için web adası ya da GPUI. Otomatik, panel türünün varsayılanıdır.', 'Web island or GPUI for each panel type. Automatic is the panel type\'s default.'), 'faustian ui surface chat auto', '', '')
      + `<div class="mt"><table class="tbl" aria-label="${t('Panel yüzey türü', 'Panel surface type')}"><thead><tr><th>${t('Panel', 'Panel')}</th><th>${t('Yüzey', 'Surface')}</th><th>${t('Kullanılan', 'In use')}</th></tr></thead><tbody>
        ${SURF.map(([p, auto, now]) => `<tr><td class="w-med">${p}</td><td style="width:260px">${F.select(t('Yüzey', 'Surface') + ' · ' + F.stripTags(p), auto ? `${t('Otomatik', 'Automatic')} <span class="tx-2">→ ${now}</span>` : now, { hideLabel: true })}</td><td class="t-meta tx-2">${now}${auto ? '' : ' · ' + t('elle', 'by you')}</td></tr>`).join('')}
      </tbody></table></div>`
      + set(t('Hub boşta kapanır', 'Hub stops when idle'), t('Hiç pencere, telefon ve ajan yokken.', 'When there is no window, phone or agent.'), 'faustian limit set hub.idleShutdown 30',
        numf(t('Hub boşta kapanır (dakika)', 'Hub stops when idle (minutes)'), 30, t('dk', 'min')), t('Varsayılan 30 · 0 = hiç', 'Default 30 · 0 = never'))
      + set(t('MCP araç çağrısı zaman aşımı', 'MCP tool call timeout'), '', 'faustian limit set mcp.callTimeout 150',
        numf(t('MCP araç çağrısı zaman aşımı (saniye)', 'MCP tool call timeout (seconds)'), 150, t('sn', 's')), t('Varsayılan 150 · aralık 10–900', 'Default 150 · range 10–900'))
      + set(t('Günlük dosyası', 'Log file'), t('Hub günlüğü temizlenir; sırlar yazılmaz.', 'The hub log is cleaned; secrets are never written.'), 'faustian logs',
        `<div class="row gap-2">${btn(t('Günlüğü aç', 'Open the log'), { sm: true, icon: 'file' })}<span class="t-meta tx-2 num">10 MB × 3</span></div>`, t('Varsayılan 10 MB × 3', 'Default 10 MB × 3'))
      + set(t('Veri klasörü', 'Data folder'), t('Sohbetler, ayarlar ve denetim günlüğü burada.', 'Chats, settings and the audit log live here.'), 'faustian settings path',
        `<div class="row gap-2">${btn(t('Klasörü göster', 'Show folder'), { sm: true, icon: 'folder' })}<span class="mono t-meta">~/.faustian</span></div>`, '')
      + set(t('Bütün ayarları sıfırla', 'Reset all settings'), t('Hesaplar, eşleşmeler ve sohbetler kalır.', 'Accounts, pairings and chats stay.'), 'faustian settings reset',
        btn(t('Sıfırla…', 'Reset…'), { sm: true, kind: 'danger' }), '');
  }


  // MCP sunucuları (98k3ly): ajanlara verilen sunucular, v2'nin MCP paneli gibi. Değer hiçbir yerde
  // görünmez: hedefte anahtara benzeyen parça ••••, değişken ve başlıkların yalnız adı; ekle
  // formunun değer alanları gizli ve kaydedince boşalır. Kaldırma uygulamanın kendi kartıyla sorulur.
  const MS = () => [
    { key: 'builtin::faustian', name: 'faustian', kind: 'stdio', src: t('Faustian\'ın kendisi', 'Faustian\'s own'), who: t('tüm hesaplar', 'all accounts'), target: '', on: true },
    { key: 'faustian::takvim', name: 'takvim', kind: 'http', src: t('Faustian\'da eklendi', 'Added in Faustian'), who: t('tüm hesaplar', 'all accounts'), target: 'https://takvim.example/mcp', on: true, only: true, own: true, file: '~/.faustian-preview/mcp.json', headers: ['Authorization'], acc: ['kc', 'ic', 'ix', 'gk', 'ds'] },
    { key: 'claude::belgeler', name: 'belgeler', kind: 'http', src: t('Claude ayarları', 'Claude settings'), who: t('2/5 hesap', '2 of 5 accounts'), target: 'https://belgeler.example/mcp', on: true, file: '~/.claude.json', acc: ['kc', 'ic'], native: ['kc'] },
    { key: 'codex::arama', name: 'arama', kind: 'stdio', src: 'Codex', who: t('1/5 hesap', '1 of 5 accounts'), target: 'arama-mcp --key ••••', on: true, file: '~/.codex/config.toml', env: ['ARAMA_BOLGE'], acc: ['ix'] },
    { key: 'gemini::eski', name: 'eski', kind: 'sse', src: 'Gemini', who: t('kapalı', 'off'), target: 'https://eski.example/sse', on: false, file: '~/.gemini/settings.json', acc: ['gk'] },
    { key: 'mcpjson:kumbara:veritabani', name: 'veritabani', kind: 'stdio', src: t('Projenin .mcp.json\'u', 'The project\'s .mcp.json'), who: t('tüm hesaplar', 'all accounts'), target: 'db-mcp --dsn ••••', on: true, miss: true, scope: 'kumbara', file: '~/Projeler/kumbara/.mcp.json', env: ['DB_SIFRE'], acc: ['kc', 'ic', 'ix', 'gk', 'ds'] },
  ];
  const kindName = k => (k === 'stdio' ? t('Komut', 'Command') : t('Adres', 'Address'));

  function msDetail(s) {
    const names = (l) => l.map(n => `<span class="mono">${n}</span>`).join(', ');
    const chips = D.ACCOUNTS.map(a => {
      const nat = (s.native || []).includes(a.id);
      const on = nat || (s.acc || []).includes(a.id);
      return nat
        ? `<button type="button" class="chip on" aria-pressed="true" aria-disabled="true">${a.name}<span class="sr-only">, ${t('kendisi okuyor', 'reads it itself')}</span></button>`
        : `<button type="button" class="chip ${on ? 'on' : ''}" aria-pressed="${on}">${a.name}</button>`;
    }).join('');
    const nat = (s.native || []).map(id => D.ACCOUNTS.find(a => a.id === id).name);
    return `<div class="ms-det" id="ms-d-${s.name}">
      <div class="kv"><span>${t('Dosya', 'File')}</span><span class="mono">${s.file}</span><span>${t('Nerede', 'Where')}</span><span>${s.scope ? t(`${s.scope} projesinde`, `In ${s.scope}`) : t('Her yerde', 'Everywhere')}</span>
        ${s.env ? `<span>${t('Ortam değişkenleri', 'Environment variables')}</span><span>${names(s.env)}</span>` : ''}${s.headers ? `<span>${t('Başlıklar', 'Headers')}</span><span>${names(s.headers)}</span>` : ''}</div>
      <div class="col gap-1"><span class="label">${t('Hangi hesaplar alır', 'Which accounts get it')}</span><div class="chips" role="group" aria-label="${t('Hesaplar', 'Accounts')}">${chips}</div>
        ${nat.length ? `<span class="t-meta tx-2">${t(`${nat.join(', ')} bunu kendisi okuyor; ona ayrıca verilmez.`, `${nat.join(', ')} reads it itself; it is not given again.`)}</span>` : ''}</div>
      <div class="acts">${btn(t('Klasörde göster', 'Show in folder'), { sm: true, icon: 'folder' })}${s.own ? btn(t('Kaldır', 'Remove'), { sm: true, kind: 'danger', icon: 'trash', sr: s.name, popup: 'dialog' }) : ''}</div>
    </div>`;
  }

  // Kime verilir (98k3ly): kapalı, her sohbete ya da yalnız sohbet panelinden verildiği sohbetlere (onlyChats). v2 bu
  // seçimi bilmez: v2 penceresi böyle bir sunucuyu her sohbete verir; seçeneğin altında yazılı.
  const mode = s => (!s.on ? 'off' : s.only ? 'only' : 'all');
  const modes = () => [['off', t('Kapalı', 'Off')], ['all', t('Tüm sohbetler', 'Every chat')], ['only', t('Yalnız izin verdiklerim', 'Only those I allow')]];

  function msRow(s, open) {
    const meta = `${s.src} · ${!s.on ? t('kapalı', 'off') : s.only ? `${s.who}, ${t('yalnız izin verilen sohbetler', 'only the chats it is given to')}` : s.who}${s.miss ? ` · <span class="miss">${t('komut bulunamadı', 'command not found')}</span>` : ''}`;
    return `<div class="ms-row ${s.on ? '' : 'off'}">
      <span class="dot ${s.on ? 'done' : ''}" aria-hidden="true"></span>
      <button type="button" class="ms-open" aria-expanded="${open ? 'true' : 'false'}" aria-controls="ms-d-${s.name}">
        <span class="l1"><span class="nm">${s.name}</span>${F.tag(kindName(s.kind))}</span>
        <span class="meta">${meta}</span>${s.target ? `<span class="tgt">${s.target}</span>` : ''}
      </button>
      ${F.seg(t(`${s.name} hangi sohbetlere verilsin`, `Which chats get ${s.name}`), modes(), mode(s))}
      ${s.only ? `<span class="ms-note">${ic('alert', 'xs')}${t('v2 penceresi bu ayarı bilmez; orada her sohbete verilir. Bir sohbete o sohbetin MCP panelinden verilir.', 'A v2 window does not know this setting and gives it to every chat. Give it to a chat from that chat\'s MCP panel.')}</span>` : ''}
      ${open ? msDetail(s) : ''}
    </div>`;
  }

  function msForm() {
    const pair = (n, v) => `<div class="ms-pair">${F.field(t('Değişkenin adı', 'Variable name'), { hideLabel: true, value: n, mono: true })}
      <div class="col gap-1"><div class="field"><input type="password" class="mono" aria-label="${t(`${n} değeri`, `${n} value`)}" value="${v}" autocomplete="off"></div></div>${ib('x', t(`${n} satırını sil`, `Delete the ${n} row`), { sm: true })}</div>`;
    return `<div class="card ms-form" role="group" aria-label="${t('Sunucu ekle', 'Add a server')}">
      <div class="two">${F.field(t('Ad', 'Name'), { value: 'notlar', mono: true, focus: true, help: t('Harf, rakam, _, . ve -', 'Letters, digits, _, . and -') })}
        <div class="col gap-1"><span class="label">${t('Nasıl ulaşılır', 'How it is reached')}</span>${F.seg(t('Nasıl ulaşılır', 'How it is reached'), [['stdio', t('Komut', 'Command')], ['http', t('Adres', 'Address')]], 'stdio')}</div></div>
      ${F.field(t('Komut', 'Command'), { value: 'notlar-mcp --dizin ~/notlar', mono: true })}
      <div class="col gap-1"><span class="label">${t('Ortam değişkenleri', 'Environment variables')}</span>${pair('NOTLAR_ANAHTARI', 'xxxxxxxxxxxxxxxx')}${btn(t('Değişken ekle', 'Add a variable'), { sm: true, kind: 'ghost', icon: 'plus' })}
        <span class="help">${t('Değerler bu bilgisayardaki mcp.json\'a yazılır; kaydedince bu alanlar boşalır ve değer ekrana bir daha gelmez.', 'Values are written to mcp.json on this computer; once saved these fields empty and the value is never shown again.')}</span></div>
      ${F.select(t('Nerede', 'Where'), t('Her yerde', 'Everywhere'))}
      <div class="foot"><span class="grow"></span>${btn(t('Vazgeç', 'Cancel'), { kind: 'ghost', kbd: 'Esc' })}${btn(t('Kaydet', 'Save'), { kind: 'primary', kbd: '⌘↵' })}</div>
    </div>`;
  }

  function servers(o = {}) {
    const list = MS();
    const groups = [[t('Her yerde', 'Everywhere'), list.filter(s => !s.scope)], [t('kumbara projesinde', 'In kumbara'), list.filter(s => s.scope)]];
    const body = groups.map(([g, l]) => `<div class="ms-grp">${g}</div><div class="ms" role="list" aria-label="${g}">${l.map(s => `<div role="listitem">${msRow(s, o.open === s.name)}</div>`).join('')}</div>`).join('');
    return head(t('MCP sunucuları', 'MCP servers'), t('Ajanlara verilen sunucular; değişiklik sohbetin bir sonraki oturumunda geçerli olur.', 'The servers given to the agents; a change applies from a chat\'s next session.'),
      o.adding ? '' : btn(t('Sunucu ekle', 'Add a server'), { sm: true, kind: 'primary', icon: 'plus' }))
      + (o.adding ? msForm() : '')
      + body
      + `<p class="t-meta tx-2" style="margin-top:10px">${t('Bir anahtarın değeri burada hiç gösterilmez: adreste ve komutta anahtara benzeyen kısım ••••, değişken ve başlıkların yalnız adı görünür.', 'A key\'s value is never shown here: what looks like a key in an address or command is ••••, and only the names of variables and headers show.')} ${t('Tek bir sohbete o sohbetin MCP panelinden verilir ya da kapatılır.', 'One chat is given a server or spared it from that chat\'s MCP panel.')}</p>`;
  }

  // MCP istemcileri (HUB-31, 98k3ly 5b): uygulamadaki ekran (settings.js) ve yeni mcpServers izni. İzin kapalı başlar;
  // açmak bir gevşetmedir. Açıkken de her değişiklik sahip kartıyla sorulur (21 · Sahip kartı).
  const GR = () => [
    ['read', t('Okuma', 'Reading'), t('sohbetleri listele ve oku; hesapları, projeleri ve MCP sunucularını listele', 'list and read chats; list accounts, projects and MCP servers'), true],
    ['message', t('Mesaj', 'Messages'), t('mesaj gönder, cevap bekle, bir turu durdur', 'send a message, wait for the reply, stop a turn'), true],
    ['autoChats', t('Otomatik sohbetlere mesaj', 'Messages to automatic chats'), t('izin sormadan çalışan sohbetlere mesaj gönder', 'message chats that run without asking'), false],
    ['start', t('Ajan başlatma', 'Starting agents'), t('hesaplarından biriyle bir ajan başlat', 'start an agent with one of your accounts'), false],
    ['permissions', t('İzinleri yanıtlama', 'Answering permissions'), t('bir sohbetin izin sorusuna bir kez izin ver ya da reddet', 'allow once or reject a chat\'s permission question'), false],
    ['jobs', t('Görevler', 'Jobs'), t('görevleri ve çalışmalarını listele, görev çalıştır, çalışma iptal et', 'list jobs and runs, run a job, cancel a run'), false],
    ['jobsAdmin', t('Görevleri değiştir', 'Change jobs'), t('görev oluştur, değiştir, duraklat ve sil (kapalı başlarlar)', 'create, change, pause and delete jobs (they start off)'), false],
  ];
  function clients(o = {}) {
    const loose = !!o.loose;
    const g = ([id, n, h, on]) => `<div class="g">${F.check(n, on)}<span>${n}</span><span class="hl">${h}</span></div>`;
    const mcp = `<div class="g loose">${F.check(t('MCP sunucularını değiştirme', 'Changing MCP servers'), loose)}<span>${t('MCP sunucularını değiştirme', 'Changing MCP servers')}${G()}</span>
      <span class="hl">${t('sunucu ekle, değiştir, kaldır; bir sohbete ver ya da al', 'add, change and remove servers; give one to a chat or take it away')}</span>
      <span class="warn">${ic('alert', 'xs')}<span>${t('Açmak bir gevşetmedir: bu istemci ajanlarının ulaştığı araçları değiştirebilir. Her değişiklik yine bu pencerede bir kartla sorulur; onaylamadıkça hiçbir şey değişmez.', 'Turning this on loosens things: this client can change the tools your agents reach. Each change is still asked on a card in this window; nothing changes unless you approve.')}</span></span></div>`;
    const card = (name, seen, open) => `<div class="mc" role="group" aria-label="${name}">
      <div class="mc-h">${ic('link', 'sm tx-2')}<span class="nm">${name}</span>${F.st(seen === 'on' ? 'done' : 'idle', seen === 'on' ? t('bağlı', 'connected') : t('son bağlantı 3 gün önce', 'last connected 3 days ago'))}<span class="grow"></span>${btn(t('Kaldır', 'Remove'), { sm: true, kind: 'ghost', icon: 'trash', sr: name, popup: 'dialog' })}</div>
      ${open ? `<div class="col gap-1"><span class="label">${t('Neler yapabilsin', 'What it may do')}</span><div class="mc-g" role="group" aria-label="${t(`${name} neler yapabilsin`, `What ${name} may do`)}">${GR().map(g).join('')}${mcp}</div></div>` : ''}
    </div>`;
    return head(t('MCP istemcileri', 'MCP clients'), t('Faustian\'ın dışındaki MCP istemcileri buradan bağlanır; her biri yalnız ona verdiklerini yapar.', 'MCP clients outside Faustian connect here; each does only what you give it.'), btn(t('İstemci bağla', 'Connect a client'), { sm: true, kind: 'primary', icon: 'plus' }))
      + `<div class="col gap-2">${card('Claude Desktop', 'on', true)}${card('Cursor', 'off', false)}</div>`;
  }

  function removeCard() {
    return `<div class="scrim" aria-hidden="true"></div><div class="dlg-wrap"><div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="ms-rm-h" aria-describedby="ms-rm-b" style="width:440px">
      <div class="dialog-h"><h2 class="t-h3" id="ms-rm-h">${t('takvim kaldırılsın mı?', 'Remove takvim?')}</h2></div>
      <div class="dialog-b"><p id="ms-rm-b">${t('Faustian\'da eklenmişti; seçimleriyle birlikte silinir. Açık sohbetler bir sonraki oturumlarına kadar kullanmaya devam eder.', 'It was added in Faustian; it goes with its choices. Open chats keep it until their next session.')}</p></div>
      <div class="dialog-f"><span class="grow"></span>${btn(t('Vazgeç', 'Cancel'), { kind: 'ghost', kbd: 'Esc' })}${btn(t('Kaldır', 'Remove'), { kind: 'danger', icon: 'trash' })}</div>
    </div></div>`;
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
      body: `<div class="sx${o.dar ? ' dar' : ''}">${nav(cur, o)}<section class="sx-main" aria-label="${t('Ayar içeriği', 'Settings content')}"><div class="sx-in">${content}</div></section></div>`,
      overlay: o.over,
    });
  }

  F.screen({
    id: 'ayarlar', no: '19', title: ['Ayarlar', 'Settings'], css,
    states: ['normal', 'bos', 'yukleniyor', 'hata', 'cok', 'klavye', 'ajanlar', 'baglanti', 'guncelleme', 'bildirim', 'ses', 'gizlilik', 'gelismis', 'mcp', 'mcpAcik', 'mcpEkle', 'mcpKaldir', 'mcpDar', 'istemci', 'istemciAcik'],
    extra: {
      klavye: ['Klavye ayarları', 'Keyboard settings'], ajanlar: ['Ajanlar ve hesaplar', 'Agents and accounts'], baglanti: ['Bağlantı ve telefon', 'Connection and phone'],
      guncelleme: ['Güncellemeler', 'Updates'], bildirim: ['Bildirimler', 'Notifications'], ses: ['Ses', 'Voice'], gizlilik: ['Gizlilik ve güvenlik', 'Privacy and security'], gelismis: ['Gelişmiş', 'Advanced'],
      mcp: ['MCP sunucuları', 'MCP servers'], mcpAcik: ['MCP sunucuları · açılmış satır', 'MCP servers · an opened row'], mcpEkle: ['MCP sunucuları · ekle', 'MCP servers · add'],
      mcpKaldir: ['MCP sunucuları · kaldırma kartı', 'MCP servers · remove card'], mcpDar: ['MCP sunucuları · dar bölme', 'MCP servers · narrow pane'],
      istemci: ['MCP istemcileri · sunucu izni kapalı', 'MCP clients · server grant off'], istemciAcik: ['MCP istemcileri · sunucu izni açık', 'MCP clients · server grant on'],
    },
    render: s => ({
      normal: () => page('pano', appearance()),
      bos: () => page('pano', F.empty({ icon: 'search', title: t('"kuantum" için ayar bulunamadı', 'No setting matches "quantum"'), text: t('Ayar adlarında, açıklamalarda ve anahtarlarda (örn. ui.maxPanes) aradım.', 'Searched setting names, descriptions and keys (e.g. ui.maxPanes).'), acts: `${btn(t('Aramayı temizle', 'Clear search'), { kbd: 'Esc' })}${btn(t('Komut paletinde ara', 'Search in the command palette'), { kind: 'ghost', kbd: '⌘K' })}` }), { search: t('kuantum', 'quantum'), meta: t('Arama: 0 sonuç', 'Search: 0 results') }),
      yukleniyor: () => page('pano', F.loadingBlock(t('Ayarlar yükleniyor', 'Loading settings')), { meta: t('Ayarlar hub\'dan okunuyor…', 'Reading settings from the hub…') }),
      hata: () => page('limit', limits({ short: true, err: true }), { meta: t('1 değer reddedildi', '1 value rejected') }),
      cok: () => page('limit', limits()),
      klavye: () => page('keyboard', keymap()),
      ajanlar: () => page('ajan', agents()),
      baglanti: () => page('bag', connection(), { meta: t('Bu Mac · 3 cihaz eşli', 'This Mac · 3 devices paired') }),
      guncelleme: () => page('gun', updates()),
      bildirim: () => page('bil', notifications()),
      ses: () => page('ses', voice(), { meta: t('Bu Mac · sesli mod beklemede', 'This Mac · voice mode on hold') }),
      gizlilik: () => page('giz', privacy()),
      gelismis: () => page('gel', advanced()),
      mcp: () => page('mcp', servers()),
      mcpAcik: () => page('mcp', servers({ open: 'belgeler' })),
      mcpEkle: () => page('mcp', servers({ adding: true })),
      mcpKaldir: () => page('mcp', servers({ open: 'takvim' }), { over: removeCard() }),
      mcpDar: () => page('mcp', servers({ open: 'takvim' }), { dar: true }),
      istemci: () => page('ist', clients()),
      istemciAcik: () => page('ist', clients({ loose: true })),
    })[s](),
  });
})();
