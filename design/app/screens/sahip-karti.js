/* 21 · Sahip kartı (98k3ly kutu 5b): pencerenin dışından gelen bir istek (terminaldeki faustian komutu ya da bir MCP
   istemcisi) ajanlara verilen MCP sunucularını değiştirmek isteyince hub bir kart açar; kartı yalnız kanıtlı pencere görür
   ve cevaplar (plan/19 §3 "Sahip kartı"). Kart hub'ın `owner.card` olayıyla gelir, `owner.answer {card, allow}` ile cevaplanır.

   Yeri: kendi katmanı (Bekleyenler değil). Gerekçe:
   - Hangi sayfada olursan ol görünmeli. Bekleyenler bir sayfa; oradaki kart ancak oraya gidince görülür, 2 dakikalık süre
     de çoğu zaman sen oraya gitmeden dolar.
   - Bekleyenler bir sohbetin izinleri ve soruları içindir ve tek tuşla cevaplanır (Y bir kez izin ver). Sahip kartı hiçbir
     sohbete bağlı değil ve tek tıkla, tek tuşla onaylanmamalı.
   - Katman açıkken pencere `inert`, alttaki sohbet adaları donuk görüntüdür (bildirim merkezi gibi): web görünümünün
     üstüne yerel bir şey çizilmez ve kartın arkasında bir yere tıklanmaz.

   Kartta: kim istedi (Terminal ya da istemcinin adı), işlem, maskeli hedef (hub'ın `what`'ı: değerler hiç gelmez, anahtara
   benzeyen kısım ••••, değişkenlerin yalnız adı), cevapsız kalırsa ne zaman reddedileceği. "Onayla", hub `armed`
   diyene kadar pasif (kart açıldıktan 1 sn sonra; sayfa zamanlayıcısı değil, olay). Odak "Reddet"te başlar; Onayla'nın
   kısayolu yok. Esc odaktaki kartı reddeder (kapat = vazgeç). Bitmiş kart (süresi doldu, isteyen gitti) "Kapat"la kalkar.

   Dış MCP istemcileri (g19yb1, plan/19 §3c): terminaldeki `faustian mcp clients add | grants | remove` da aynı kartı açar
   (hub'ın `mcpClients.add | update | remove`'u; yalnız kullanıcının terminali, dış istemci bunları isteyemez). Kartta
   istemcinin adı ve yapabilecekleri (ayarlardaki adlarıyla), kaldırmada ne olacağı yazar. Anahtar (jeton) kartta hiç
   yoktur: hub onu onaydan sonra üretir ve yalnız isteyen terminale bir kez yazar; kart bunu "Anahtar" satırında söyler.
   Katmanın alt yazısı kartların işine göredir: sunucular, istemciler ya da ikisi birden. */
(function () {
  const { t, ic, btn, D } = F;

  const css = `
  .okw { position: absolute; z-index: 22; left: 0; right: 0; top: var(--h-titlebar); bottom: 0; display: flex; justify-content: center; align-items: flex-start; padding: 56px 16px 16px; }
  .okd { width: 540px; max-width: 100%; max-height: 100%; }
  .okd .dialog-h { align-items: flex-start; }
  .okd .dialog-h > .ic { color: var(--ember-ink); margin-top: 3px; }
  .okd .dialog-h .col { gap: 2px; min-width: 0; }
  .okd .dialog-h p { margin: 0; font-size: var(--t-meta); color: var(--tx-2); }
  .okd .dialog-b { gap: 10px; overflow: auto; }
  .okc .by { display: flex; align-items: center; gap: 8px; min-width: 0; font-size: var(--t-meta); color: var(--tx-2); }
  .okc .by b { color: var(--tx-1); font-weight: var(--w-medium); }
  .okc .kv { font-size: var(--t-meta); }
  .okc .kv dd.mono { font-family: var(--font-mono); font-size: 12px; overflow-wrap: anywhere; }
  .okc .when { font-size: var(--t-meta); color: var(--tx-2); display: flex; align-items: center; gap: 6px; }
  .okc .arm { font-size: var(--t-meta); color: var(--tx-2); display: flex; align-items: center; gap: 6px; }
  .okc .acts .grow { flex: 1; }
  .okc.done .hd .ic { color: var(--tx-2); }
  .okc.done .ended { font-size: var(--t-ui); color: var(--tx-1); }
  .ok-narrow { position: relative; width: 640px; height: 100vh; overflow: hidden; border-right: 1px solid var(--line-2); }
  .ok-narrow .win { width: 640px; }
  .ok-narrow .okd .acts { flex-wrap: wrap; }
  `;

  // Hub'ın `by`'ı: {kind: 'terminal'} ya da {kind: 'client', name}. Ürün adı yalnız düz yazı.
  const BY = {
    term: () => ({ icon: 'terminal', name: t('Terminal', 'Terminal'), what: t('bu bilgisayardaki faustian komutu', 'the faustian command on this computer') }),
    desk: () => ({ icon: 'link', name: 'Claude Desktop', what: t('MCP istemcisi', 'MCP client') }),
  };
  // İşlemler (CARD_OPS), kartın başlığı.
  const OP = {
    'mcpServers.add': () => t('MCP sunucusu eklemek istiyor', 'Wants to add an MCP server'),
    'mcpServers.edit': () => t('MCP sunucusunu değiştirmek istiyor', 'Wants to change an MCP server'),
    'mcpServers.set': () => t('MCP sunucusunun kime verildiğini değiştirmek istiyor', 'Wants to change who gets an MCP server'),
    'mcpServers.remove': () => t('MCP sunucusunu kaldırmak istiyor', 'Wants to remove an MCP server'),
    'chat.mcpSet': () => t('Bir sohbete MCP sunucusu vermek ya da almak istiyor', 'Wants to give a chat an MCP server or take it away'),
    'mcpClients.add': () => t('Bir MCP istemcisi bağlamak istiyor', 'Wants to connect an MCP client'),
    'mcpClients.update': () => t('Bir MCP istemcisinin yapabileceklerini değiştirmek istiyor', 'Wants to change what an MCP client may do'),
    'mcpClients.remove': () => t('Bir MCP istemcisini kaldırmak istiyor', 'Wants to remove an MCP client'),
  };
  // Yapabilecekleri, ayarlardaki (ayarlar.js, MCP istemcileri) adlarıyla.
  const G = {
    read: () => t('Okuma', 'Reading'), message: () => t('Mesaj', 'Messages'), start: () => t('Ajan başlatma', 'Starting agents'),
    jobs: () => t('Görevler', 'Jobs'),
  };
  const grants = (...g) => g.map(k => G[k]()).join(', ');
  // Anahtar satırı: jeton kartta hiç yok.
  const KEY = () => [t('Anahtar', 'Key'), t('Burada hiç gösterilmez. Onaylarsan yalnız isteyen terminale bir kez yazılır; Faustian yalnız özetini saklar.', 'Never shown here. If you approve, it is written once to the terminal that asked; Faustian keeps only its hash.')];

  // Uydurma kartlar. what: [ad, değer, mono?]
  const CARDS = () => ({
    add: {
      id: 'k1', by: BY.term(), op: 'mcpServers.add', until: '14:34',
      what: [[t('Ad', 'Name'), 'notlar', true], [t('Nasıl ulaşılır', 'How it is reached'), t('Komut', 'Command')], [t('Komut', 'Command'), 'notlar-mcp --dizin ~/notlar --key ••••', true],
        [t('Ortam değişkenleri', 'Environment variables'), t('NOTLAR_ANAHTARI (yalnız adı)', 'NOTLAR_ANAHTARI (name only)')], [t('Nerede', 'Where'), t('Her yerde', 'Everywhere')]],
    },
    edit: {
      id: 'k2', by: BY.desk(), op: 'mcpServers.edit', until: '14:35',
      what: [[t('Sunucu', 'Server'), t('takvim (Faustian\'da eklendi)', 'takvim (added in Faustian)')], [t('Adres', 'Address'), 'https://takvim.example/mcp', true],
        [t('Değişen başlık', 'Header changed'), t('Authorization (değeri gösterilmez)', 'Authorization (its value is not shown)')], [t('Kaldırılan', 'Removed'), t('yok', 'none')]],
    },
    // Dış MCP istemcileri: terminalden.
    clientAdd: {
      id: 'k3', by: BY.term(), op: 'mcpClients.add', until: '14:36',
      what: [[t('Ad', 'Name'), 'Cursor'], [t('Yapabilecekleri', 'May do'), grants('read', 'message', 'start')], KEY()],
    },
    clientUpdate: {
      id: 'k4', by: BY.term(), op: 'mcpClients.update', until: '14:37',
      what: [[t('İstemci', 'Client'), 'Claude Desktop'], [t('Bundan sonra yapabilecekleri', 'From now on it may do'), grants('read', 'message', 'jobs')]],
    },
    clientRemove: {
      id: 'k5', by: BY.term(), op: 'mcpClients.remove', until: '14:38',
      what: [[t('İstemci', 'Client'), 'Claude Desktop'], [t('Ne olur', 'What happens'), t('Anahtarı bir daha hiçbir şey açmaz; açık bağlantısı hemen kesilir.', 'Its key opens nothing from then on; its open connection is cut at once.')]],
    },
  });

  /** Bir kart. o: {armed, focus (Reddet'te odak ve Esc), end: 'expired'|'gone'} */
  function card(c, o = {}) {
    const title = OP[c.op]();
    const kv = `<dl class="kv">${c.what.map(([n, v, mono]) => `<dt>${n}</dt><dd${mono ? ' class="mono"' : ''}>${v}</dd>`).join('')}</dl>`;
    const by = `<div class="by">${ic(c.by.icon, 'sm')}<b>${c.by.name}</b><span>· ${c.by.what}</span></div>`;
    const label = `${c.by.name}: ${title}`;
    if (o.end) {
      const ended = o.end === 'expired'
        ? [`<span class="st halt">${ic('clock')}${t('Süresi doldu', 'Expired')}</span>`, t('2 dakika içinde cevap gelmedi; istek reddedildi, hiçbir şey değişmedi.', 'No answer came in 2 minutes; the request was refused and nothing changed.')]
        : [F.st('idle', t('İsteyen gitti', 'The asker left')), t('Terminal kapandı; istek düştü, hiçbir şey değişmedi.', 'The terminal closed; the request was dropped and nothing changed.')];
      return `<div class="perm okc done" role="group" aria-label="${F.esc(label)}">
        <div class="hd">${ic('shield', 'sm')}<span>${title}</span><span class="ml-auto"></span>${ended[0]}</div>
        ${by}${kv}
        <p class="ended">${ended[1]}</p>
        <div class="acts"><span class="grow"></span>${btn(t('Kapat', 'Close'), { kbd: o.focus ? 'Esc' : undefined })}</div>
      </div>`;
    }
    const arm = o.armed ? '' : `<span class="arm"><span class="spin" aria-hidden="true"></span>${t('Onayla birazdan açılır: kart açılır açılmaz gelen tıklama sayılmaz.', 'Approve opens in a moment: a click as the card opens does not count.')}</span>`;
    return `<div class="perm okc${o.focus ? ' focus' : ''}" role="group" aria-label="${F.esc(label)}">
      <div class="hd">${ic('shield', 'sm')}<span>${title}</span></div>
      ${by}${kv}
      <span class="when">${ic('clock', 'xs')}${t(`Cevapsız kalırsa reddedilir: ${c.until}`, `If unanswered, refused at ${c.until}`)}</span>
      ${arm}
      <div class="acts">${btn(t('Reddet', 'Reject'), { kbd: o.focus ? 'Esc' : undefined, attrs: o.focus ? { 'data-focus': 'start' } : undefined })}<span class="grow"></span>${btn(t('Onayla', 'Approve'), { kind: 'primary', disabled: !o.armed, sr: o.armed ? undefined : t(', birazdan açılır', ', opens in a moment') })}</div>
    </div>`;
  }

  /** Katman: başlık, kartlar (en eskisi üstte; yeni kart alta eklenir, üstteki düğmeler yer değiştirmez), canlı bölge. */
  function layer(cards, o = {}) {
    const n = cards.length;
    const open = o.open === undefined ? n : o.open;
    // Açık kartların işine göre: sunucular, istemciler ya da ikisi.
    const sub = open === 0
      ? t('Bekleyen istek kalmadı. Kapatınca pencere kaldığı yerden devam eder.', 'No request is left. Close and the window goes on where it was.')
      : o.kind === 'clients'
        ? t('Bu pencerenin dışından gelen bir istek Faustian\'a bağlanan MCP istemcilerini değiştirmek istiyor. Yalnız bu pencere cevaplar; ajanlar bu kartı görmez.', 'A request from outside this window wants to change the MCP clients connected to Faustian. Only this window answers; agents never see this card.')
        : o.kind === 'both'
          ? t('Bu pencerenin dışından gelen istekler MCP sunucularını ve istemcilerini değiştirmek istiyor. Yalnız bu pencere cevaplar; ajanlar bu kartları görmez.', 'Requests from outside this window want to change the MCP servers and clients. Only this window answers; agents never see these cards.')
          : t('Bu pencerenin dışından gelen bir istek ajanlara verilen MCP sunucularını değiştirmek istiyor. Yalnız bu pencere cevaplar; ajanlar bu kartı görmez.', 'A request from outside this window wants to change the MCP servers given to the agents. Only this window answers; agents never see this card.');
    return `<div class="scrim" aria-hidden="true"></div><div class="okw"><div class="dialog okd" role="alertdialog" aria-modal="true" aria-labelledby="ok-h" aria-describedby="ok-p">
      <div class="dialog-h">${ic('shield')}<div class="col"><h2 class="t-h3" id="ok-h">${n > 1 ? t(`Onayın gerekiyor · ${n} istek`, `Your approval is needed · ${n} requests`) : t('Onayın gerekiyor', 'Your approval is needed')}</h2><p id="ok-p">${sub}</p></div></div>
      <div class="dialog-b">${cards.join('')}</div>
      <div class="sr-only" role="status" aria-live="polite">${o.said || ''}</div>
    </div></div>`;
  }

  /** Alttaki pencere: Ajanlar; katman açıkken etkileşimsiz ve adalar donuk. */
  const base = () => F.screens.ajanlar.render('normal').replace('<div class="win">', '<div class="win" inert>');
  const narrowBase = () => {
    const a = D.chat('odeme');
    return (over) => `<div class="ok-narrow">${F.win({ railSide: 'mini', rail: { current: 'odeme' }, titlebar: { bare: true }, body: F.chatPane(a, { focused: true, body: '' }) }).replace('<div class="win">', '<div class="win" inert>')}${over}</div>`;
  };
  const N = (text, style) => F.note(text, style);
  const frozen = () => N(t('Katman açıkken pencere etkisiz, sohbet adaları son karelerinin donuk görüntüsü. Hangi sayfada olursan ol aynı yerde açılır.', 'While the layer is open the window is inert and the chat islands are frozen snapshots. It opens in the same place on any page.'), 'left:300px;bottom:24px;max-width:460px');

  const C = CARDS();
  const views = {
    // Kurulmuş: Onayla açık.
    normal: () => base() + layer([card(C.add, { armed: true, focus: true })]) + frozen(),
    // Kurulmamış: kart yeni açıldı, hub henüz `armed` demedi.
    kurulmamis: () => base() + layer([card(C.add, { focus: true })], { said: t('Yeni istek: Terminal, MCP sunucusu eklemek istiyor', 'New request: Terminal wants to add an MCP server') })
      + N(t('Onayla, hub\'ın armed olayı gelene kadar pasif (1 sn). Sayfanın zamanlayıcısına bağlı değil: pencere arkadayken de doğru.', 'Approve stays off until the hub\'s armed event (1 s). It does not hang on a page timer, so it holds with the window in the background too.'), 'left:300px;bottom:24px;max-width:460px'),
    // Süresi doldu: hub `owner.card {state: expired}` gönderdi.
    sure: () => base() + layer([card(C.add, { end: 'expired', focus: true })], { open: 0 }) + frozen(),
    // İsteyen gitti: terminalin bağlantısı koptu (`state: gone`). İstemcide bu bilinmez: istemcinin kartı süresi dolana dek normal görünür.
    gitti: () => base() + layer([card(C.add, { end: 'gone', focus: true })], { open: 0 })
      + N(t('"İsteyen gitti" yalnız terminalde: hub terminalin bağlantısının koptuğunu bilir. Bir MCP istemcisinin gittiğini bilemez; onun kartı süresi dolana kadar normal görünür (plan/19 §3).', '"The asker left" is the terminal\'s only: the hub knows its connection ended. It cannot know an MCP client left; that card looks normal until it expires (plan/19 §3).'), 'left:300px;bottom:24px;max-width:460px'),
    // İki istekçi: terminalin kartı kurulmuş, Claude Desktop'unki yeni geldi ve kurulmamış.
    iki: () => base() + layer([card(C.add, { armed: true, focus: true }), card(C.edit)], { said: t('Yeni istek: Claude Desktop, MCP sunucusunu değiştirmek istiyor', 'New request: Claude Desktop wants to change an MCP server') })
      + N(t('Her istekçinin tek kartı olur; iki istekçi iki kart. Yeni kart alta eklenir, odak olduğu yerde kalır, ekran okuyucuya "yeni istek" denir. Her kartın Onayla\'sı kendi armed olayıyla açılır.', 'Each asker has one card; two askers, two cards. A new card goes below, focus stays where it is and a screen reader hears "new request". Each card\'s Approve opens on its own armed event.'), 'left:300px;bottom:24px;max-width:460px'),
    // Dar pencere: kart pencerenin genişliğine iner, düğmeler alt alta geçebilir.
    dar: () => narrowBase()(layer([card(C.add, { armed: true, focus: true })])),
    // Dış MCP istemcisi bağlamak: terminaldeki `faustian mcp clients add`. Anahtar kartta yok.
    istemci: () => base() + layer([card(C.clientAdd, { armed: true, focus: true })], { kind: 'clients' })
      + N(t('Anahtar kartta hiç yok: hub onu yalnız onaydan sonra üretir ve isteyen terminale bir kez yazar; günlüğe, olaylara, bu pencereye gelmez. Reddedilir ya da süresi dolarsa hiçbir şey yazılmaz, terminal reddedildiğini söyler.', 'The key is never on the card: the hub makes it only once approved and writes it once to the terminal that asked; it never reaches the log, the events or this window. Rejected or expired, nothing is written and the terminal says it was refused.'), 'left:300px;bottom:24px;max-width:460px'),
    // Yapabileceklerini değiştirmek: `faustian mcp clients grants`. Kart sonraki hâlini yazar.
    'istemci-yetki': () => base() + layer([card(C.clientUpdate, { armed: true, focus: true })], { kind: 'clients' }),
    // Kaldırmak: `faustian mcp clients remove`. Ne olacağını yazar (v2: "Bağlantısı hemen kesilir").
    'istemci-kaldir': () => base() + layer([card(C.clientRemove, { armed: true, focus: true })], { kind: 'clients' }),
  };

  F.screen({
    id: 'sahip-karti', no: '21', title: ['Sahip kartı', 'Owner card'], css: (F.screens.ajanlar.css || '') + css,
    states: ['normal', 'kurulmamis', 'sure', 'gitti', 'iki', 'dar', 'istemci', 'istemci-yetki', 'istemci-kaldir'],
    extra: {
      normal: ['Kurulmuş kart', 'Armed card'], kurulmamis: ['Kurulmamış kart', 'Card not yet armed'], sure: ['Süresi doldu', 'Expired'],
      gitti: ['İsteyen gitti', 'The asker left'], iki: ['İki istekçi, iki kart', 'Two askers, two cards'], dar: ['Dar pencere', 'Narrow window'],
      istemci: ['İstemci bağlamak', 'Connecting a client'], 'istemci-yetki': ['İstemcinin yapabilecekleri', 'What a client may do'],
      'istemci-kaldir': ['İstemciyi kaldırmak', 'Removing a client'],
    },
    render: s => views[s](),
  });
})();
