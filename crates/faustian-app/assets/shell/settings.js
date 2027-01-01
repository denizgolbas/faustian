// The settings (design/app/screens/ayarlar.js) beside the rail, opened with the window's ⌘, and
// its "Ayarlar…" (the page's `route: "settings"`). The nav has four sections. "Görünüm"
// (design/'s first): "Yazı boyutu", a slider from 12 to 18 px (`fontSizeSet {px}`, the limit
// registry's ui.fontSize; the pane's `fontSize`), the whole app drawn at it. "Ajanlar ve
// hesaplar": in it, "Hesap başına varsayılan model": the model each account's new chats start on
// (`accountModel {id, model}`, the card's `defaultModel` through `accounts.update`). And
// "Ajanlar arası erişim": the hub's reach setting
// (ask, linked, all; `reach.set`) and the pairs of chats the owner chose "Her zaman izin ver" for
// on a card, each with "Kaldır" (`reach.unlink`). Then "Ajanlar ajan başlatabilsin" (v2's
// switch; `reachMayStart {on}`, reach.set's `mayStart`) and "Ajanlar proje açabilsin" (v2's
// `faustian.projects.agentsMayCreate`; `reachMayCreate {on}`, reach.set's `mayCreateProjects`,
// off until turned on here). Under them "Projeler": "Biten maddenin sohbeti kapansın" (v2's
// `faustian.projects.closeFinishedChats`, on until turned off; `closeFinishedSet {on}`, the
// limit registry's limits.set). The data is the pane's `areaData.settings`
// ({reach: reach.get's {reach, always, chats}, error, busy, note, closeFinished,
// closeError}); a pair's names come from its
// `chats`. "MCP sunucuları" (98k3ly; v2's MCP panel): `servers` (mcpServers.list's: names,
// masked targets, never a key's value), each row on or off (`serversSet {key, enabled}`), opened
// with its accounts (`serversSet {key, accounts}` or `sourceAccounts`), "Klasörde göster"
// (`serversShow {key}`) and, for one added here, "Kaldır" asked on the app's own card
// (`serversRemove {key}`); "Sunucu ekle" (`serversAdd {server}`), its values typed in password
// fields and dropped once sent. "MCP istemcileri" (HUB-31; v2's "Faustian: Connect An MCP Client" and "MCP
// Clients"): `clients` (mcpClients.list's, never a token), "İstemci bağla" (`clientAdd {name,
// grants}`), each client's grants (`clientGrants {client, grants}`) and "Kaldır", asked once more
// (`clientRemove {client}`); the client just connected (`connected`) shows its settings to paste,
// its token in them this once, each with "Kopyala", until "Tamam" (`clientShown`) or the settings
// are left. Its words are in the page's language (`<html lang>`), as handover.js's are.
// Everything is built with el()/textContent.
(function () {
  'use strict';
  const FS = window.FaustianShell;
  if (!FS) { return; }
  const { el, svg } = FS;
  const tr = (document.documentElement.lang || 'tr').toLowerCase().startsWith('tr');
  const W = tr
    ? {
        title: 'Ayarlar', sections: 'Ayar bölümleri', content: 'Ayar içeriği', agents: 'Ajanlar ve hesaplar',
        reach: 'Ajanlar arası erişim',
        reachHelp: 'Bir ajan başka bir sohbete ulaşmak (okumak, mesaj göndermek, turu durdurmak) istediğinde ne olacağı.',
        options: [
          ['ask', 'Her seferinde sor', 'Her ulaşmada sohbette bir kart sorar.'],
          ['linked', 'Yalnız aynı işteki ajanlar', 'Aynı işteki ajanlar sormadan ulaşır; ötekiler için sorulur.'],
          ['all', 'Tüm ajanlar', 'Her ajan her sohbete sormadan ulaşır.'],
        ],
        always: 'Her zaman izin verilen sohbetler',
        none: 'Henüz yok. Bir kartta "Her zaman izin ver" dersen o iki sohbet burada görünür.',
        closed: '(kapalı)', unknown: 'Bilinmeyen sohbet', remove: 'Kaldır',
        removed: 'Kaldırıldı; bu iki sohbet arasında bir daha sorulur.',
        notRemoved: (why) => `Kaldırılamadı: ${why}`, reading: 'Okunuyor…',
        models: 'Hesap başına varsayılan model',
        modelsHelp: 'Model seçilmeden açılan yeni sohbetler bu modelle başlar; her sohbet kendi seçimini değiştirebilir.',
        account: 'Hesap', model: 'Varsayılan model', toolOwn: 'Aracın varsayılanı',
        noModels: 'Modeller, bu hesapla bir ajan açılınca burada görünür.',
        modelSaved: (a, m) => m ? `Kaydedildi; ${a} hesabının yeni sohbetleri ${m} ile başlar.` : `Kaydedildi; ${a} hesabının yeni sohbetleri aracın varsayılanıyla başlar.`,
        notSaved: (why) => `Kaydedilemedi: ${why}`,
        mayStart: 'Ajanlar ajan başlatabilsin', mayStartHelp: 'Kendi klasörlerinde ya da bilinen bir projede',
        mayCreate: 'Ajanlar proje açabilsin',
        mayCreateHelp: 'Yalnız var olan bir klasörde: kendi klasöründe, onun içindeki bir klasörde ya da ulaşabildiği bir sohbetin klasöründe',
        on: 'Açık', off: 'Kapalı',
        projects: 'Projeler', closeFinished: 'Biten maddenin sohbeti kapansın',
        appearance: 'Görünüm', fontSize: 'Yazı boyutu', fontSizeHelp: 'Düzen yazıyla birlikte büyür.',
        fontSizeNow: (px) => `${px} px · varsayılan 13`,
        closeFinishedHelp: 'Madde incelemeye ya da bitti durumuna geçince, son turu bitmiş ve senden bir şey beklemeyen sohbeti kapanır; konuşma saklanır. Senin kendi sohbetlerin hiç kapanmaz.',
        servers: 'MCP sunucuları',
        serversHelp: 'Ajanlara verilen sunucular; değişiklik sohbetin bir sonraki oturumunda geçerli olur.',
        serversNever: 'Bir anahtarın değeri burada hiç gösterilmez: adreste ve komutta anahtara benzeyen kısım ••••, değişken ve başlıkların yalnız adı görünür.',
        serverAdd: 'Sunucu ekle', everywhere: 'Her yerde', inProject: (n) => `${n} projesinde`,
        kindCommand: 'Komut', kindAddress: 'Adres',
        sources: { builtin: "Faustian'ın kendisi", faustian: "Faustian'da eklendi", mcpjson: "Projenin .mcp.json'u", claude: 'Claude ayarları', codex: 'Codex ayarları', gemini: 'Gemini ayarları' },
        allAccounts: 'tüm hesaplar', someAccounts: (n, m) => `${n}/${m} hesap`, serverOff: 'kapalı', missing: 'komut bulunamadı',
        giveTo: (n) => `${n} ajanlara verilsin`,
        modesOf: (n) => `${n} hangi sohbetlere verilsin`,
        modes: [['off', 'Kapalı'], ['all', 'Tüm sohbetler'], ['only', 'Yalnız izin verdiklerim']],
        onlyMeta: 'yalnız izin verilen sohbetler',
        onlyNote: 'v2 penceresi bu ayarı bilmez; orada her sohbete verilir. Bir sohbete o sohbetin MCP panelinden verilir.',
        file: 'Dosya', where: 'Nerede', envNames: 'Ortam değişkenleri', headerNames: 'Başlıklar',
        whoGets: 'Hangi hesaplar alır', readsItself: 'kendisi okuyor',
        nativeNote: (names) => `${names} bunu kendisi okuyor; ona ayrıca verilmez.`,
        showInFolder: 'Klasörde göster',
        name: 'Ad', nameHelp: 'Harf, rakam, _, . ve -', reachedBy: 'Nasıl ulaşılır', command: 'Komut', address: 'Adres',
        envAdd: 'Değişken ekle', headerAdd: 'Başlık ekle', pairName: 'Adı', pairValue: (n) => `${n || 'Değişkenin'} değeri`,
        pairDrop: (n) => `${n || 'Bu'} satırını sil`,
        valuesHelp: "Değerler bu bilgisayardaki mcp.json'a yazılır; kaydedince bu alanlar boşalır ve değer ekrana bir daha gelmez.",
        save: 'Kaydet', saving: 'Kaydediliyor…',
        serverAdded: (n) => `${n} eklendi.`, serverRemoved: (n) => `${n} kaldırıldı.`,
        removeTitle: (n) => `${n} kaldırılsın mı?`,
        removeText: "Faustian'da eklenmişti; seçimleriyle birlikte silinir. Açık sohbetler bir sonraki oturumlarına kadar kullanmaya devam eder.",
        noServers: 'Henüz sunucu yok.',
        mcp: 'MCP istemcileri',
        mcpHelp: "Faustian'ın dışındaki MCP istemcileri (Claude Desktop, terminaldeki Claude Code, Codex, Cursor) buradan bağlanır; her biri yalnız ona verdiklerini yapar.",
        connect: 'İstemci bağla', connecting: 'Bağlanıyor…', go: 'Bağla', cancel: 'Vazgeç',
        clientName: 'İstemcinin adı', clientNameHelp: 'Mesajları bu adla etiketlenir.', clientNameHint: 'Örneğin Claude Desktop',
        mayDo: 'Neler yapabilsin', noClients: 'Henüz bağlı bir MCP istemcisi yok.',
        grants: {
          read: ['Okuma', 'sohbetleri listele ve oku; hesapları, projeleri ve MCP sunucularını listele'],
          message: ['Mesaj', 'mesaj gönder, cevap bekle, bir turu durdur'],
          autoChats: ['Otomatik sohbetlere mesaj', 'izin sormadan çalışan sohbetlere mesaj gönder'],
          start: ['Ajan başlatma', 'hesaplarından biriyle bir ajan başlat'],
          permissions: ['İzinleri yanıtlama', 'bir sohbetin izin sorusuna bir kez izin ver ya da reddet'],
          jobs: ['Görevler', 'görevleri ve çalışmalarını listele, görev çalıştır, çalışma iptal et'],
          jobsAdmin: ['Görevleri değiştir', 'görev oluştur, değiştir, duraklat ve sil (kapalı başlarlar)'],
          mcpServers: ['MCP sunucularını değiştirme', 'sunucu ekle, değiştir, kaldır; bir sohbete ver ya da al'],
        },
        security: 'güvenlik',
        loose: 'Açmak bir gevşetmedir: bu istemci ajanlarının ulaştığı araçları değiştirebilir. Her değişiklik yine bu pencerede bir kartla sorulur; onaylamadıkça hiçbir şey değişmez.',
        notYet: 'Bu sürümde henüz bunun aracı yok.',
        online: 'bağlı', lastSeen: (when) => `son bağlantı ${when}`, never: 'hiç bağlanmadı',
        removeAsk: (n) => `${n} kaldırılsın mı? Bağlantısı hemen kesilir.`,
        clientRemoved: (n) => `${n} kaldırıldı.`, grantsSaved: 'Kaydedildi.',
        connected: (n) => `${n} bağlandı`,
        how: 'Bunlardan birini istemcinin ayarına yapıştır, sonra istemciyi yeniden başlat.',
        once: 'Anahtar yalnız şimdi gösteriliyor, bir daha gösterilmeyecek: Faustian yalnız özetini saklar. Kapatmadan kopyala.',
        copy: 'Kopyala', copied: 'Kopyalandı', done: 'Tamam',
        snippets: ['Claude Desktop: claude_desktop_config.json', 'Claude Code: terminalde çalıştır', 'Codex: ~/.codex/config.toml', 'Cursor ve diğerleri: bu komut ve değişken'],
      }
    : {
        title: 'Settings', sections: 'Settings sections', content: 'Settings content', agents: 'Agents and accounts',
        reach: 'Reach between agents',
        reachHelp: 'What happens when an agent wants to reach another chat (read it, send it a message, stop its turn).',
        options: [
          ['ask', 'Ask each time', 'A card in the chat asks you every time.'],
          ['linked', 'Only agents on the same work', 'Agents on the same work reach each other without asking; you are asked for the rest.'],
          ['all', 'All agents', 'Every agent reaches any chat without asking.'],
        ],
        always: 'Chats always allowed',
        none: 'None yet. Choose "Always allow" on a card and the two chats show here.',
        closed: '(closed)', unknown: 'Unknown chat', remove: 'Remove',
        removed: 'Removed; you will be asked again between these two chats.',
        notRemoved: (why) => `Could not remove: ${why}`, reading: 'Reading…',
        models: 'Default model per account',
        modelsHelp: 'New chats opened without a model start on this one; every chat can change its own choice.',
        account: 'Account', model: 'Default model', toolOwn: "The tool's default",
        noModels: 'Its models show here once a chat is opened with this account.',
        modelSaved: (a, m) => m ? `Saved; ${a}'s new chats start on ${m}.` : `Saved; ${a}'s new chats start on the tool's default.`,
        notSaved: (why) => `Could not save: ${why}`,
        mayStart: 'Agents may start agents', mayStartHelp: 'In their own folder or in a known project',
        mayCreate: 'Agents may create projects',
        mayCreateHelp: 'Only in a folder that exists: their own, one inside it, or the folder of a chat they may reach',
        on: 'On', off: 'Off',
        projects: 'Projects', closeFinished: "Close a finished item's chat",
        appearance: 'Appearance', fontSize: 'Text size', fontSizeHelp: 'Layout grows with the text.',
        fontSizeNow: (px) => `${px} px · default 13`,
        closeFinishedHelp: 'When an item goes to review or done, its chat closes once its last turn has ended and nothing waits for you; the conversation is kept. Your own chats never close.',
        servers: 'MCP servers',
        serversHelp: "The servers given to the agents; a change applies from a chat's next session.",
        serversNever: "A key's value is never shown here: what looks like a key in an address or command is ••••, and only the names of variables and headers show.",
        serverAdd: 'Add a server', everywhere: 'Everywhere', inProject: (n) => `In ${n}`,
        kindCommand: 'Command', kindAddress: 'Address',
        sources: { builtin: "Faustian's own", faustian: 'Added in Faustian', mcpjson: "The project's .mcp.json", claude: 'Claude settings', codex: 'Codex settings', gemini: 'Gemini settings' },
        allAccounts: 'all accounts', someAccounts: (n, m) => `${n} of ${m} accounts`, serverOff: 'off', missing: 'command not found',
        giveTo: (n) => `Give ${n} to the agents`,
        modesOf: (n) => `Which chats get ${n}`,
        modes: [['off', 'Off'], ['all', 'All chats'], ['only', 'Only those I allow']],
        onlyMeta: 'only the chats it is given to',
        onlyNote: "The v2 window does not know this setting; there every chat gets it. A chat gets it from that chat's MCP panel.",
        file: 'File', where: 'Where', envNames: 'Environment variables', headerNames: 'Headers',
        whoGets: 'Which accounts get it', readsItself: 'reads it itself',
        nativeNote: (names) => `${names} reads it itself; it is not given again.`,
        showInFolder: 'Show in folder',
        name: 'Name', nameHelp: 'Letters, digits, _, . and -', reachedBy: 'How it is reached', command: 'Command', address: 'Address',
        envAdd: 'Add a variable', headerAdd: 'Add a header', pairName: 'Name', pairValue: (n) => `${n || 'The variable'} value`,
        pairDrop: (n) => `Delete the ${n || 'empty'} row`,
        valuesHelp: 'Values are written to mcp.json on this computer; once saved these fields empty and the value is never shown again.',
        save: 'Save', saving: 'Saving…',
        serverAdded: (n) => `${n} is added.`, serverRemoved: (n) => `${n} is removed.`,
        removeTitle: (n) => `Remove ${n}?`,
        removeText: 'It was added in Faustian; it goes with its choices. Open chats keep it until their next session.',
        noServers: 'No servers yet.',
        mcp: 'MCP clients',
        mcpHelp: 'MCP clients outside Faustian (Claude Desktop, Claude Code in a terminal, Codex, Cursor) connect here; each does only what you give it.',
        connect: 'Connect a client', connecting: 'Connecting…', go: 'Connect', cancel: 'Cancel',
        clientName: "The client's name", clientNameHelp: 'Its messages are labelled with it.', clientNameHint: 'For example Claude Desktop',
        mayDo: 'What it may do', noClients: 'No MCP client is connected yet.',
        grants: {
          read: ['Read', 'list chats and read them; list accounts, projects and MCP servers'],
          message: ['Message', 'send messages, wait for replies, stop a turn'],
          autoChats: ['Message automatic chats', 'message chats that run without permission questions'],
          start: ['Start agents', 'start an agent with one of your accounts'],
          permissions: ['Answer permissions', "allow once or reject a chat's permission question"],
          jobs: ['Jobs', 'list jobs and their runs, run jobs, cancel runs'],
          jobsAdmin: ['Change jobs', 'create, change, pause and delete jobs (they start turned off)'],
          mcpServers: ['Change MCP servers', 'add, change and remove servers; give one to a chat or take it away'],
        },
        security: 'security',
        loose: 'Turning this on loosens things: this client can change the tools your agents reach. Each change is still asked on a card in this window; nothing changes unless you approve.',
        notYet: 'This version has no tool for it yet.',
        online: 'connected', lastSeen: (when) => `last connected ${when}`, never: 'never connected',
        removeAsk: (n) => `Remove ${n}? It is cut off at once.`,
        clientRemoved: (n) => `${n} is removed.`, grantsSaved: 'Saved.',
        connected: (n) => `${n} is connected`,
        how: "Paste one of these into the client's settings, then restart the client.",
        once: 'The token is shown only now and will not be shown again: Faustian keeps only a hash of it. Copy it before closing.',
        copy: 'Copy', copied: 'Copied', done: 'Done',
        snippets: ['Claude Desktop: claude_desktop_config.json', 'Claude Code: run in a terminal', 'Codex: ~/.codex/config.toml', 'Cursor and others: this command and variable'],
      };

  const ICONS = {
    spark: [['path', { d: 'M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z' }]],
    plug: [['path', { d: 'M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4' }]],
    // Lucide's wrench (ISC), design/'s MCP sunucuları.
    tool: [['path', { d: 'M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z' }]],
    folder: [['path', { d: 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z' }]],
    plus: [['path', { d: 'M12 5v14M5 12h14' }]],
    x: [['path', { d: 'M18 6 6 18M6 6l12 12' }]],
    trash: [['path', { d: 'M3 6h18M8 6V4h8v2M19 6l-1 14H6L5 6' }]],
    // Lucide's triangle-alert (ISC): the note beside "Yalnız izin verdiklerim".
    alert: [['path', { d: 'm21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3M12 9v4M12 17h.01' }]],
    // Lucide's sliders-horizontal (ISC), design/'s Görünüm.
    sliders: [['path', { d: 'M10 5H3M12 19H3M14 3v4M16 17v4M21 12h-9M21 19h-5M21 5h-7M8 10v4M8 12H3' }]],
  };
  const icon = (name, size) => {
    const s = svg('svg', { width: size || 14, height: size || 14, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, ICONS[name].map(([t, a]) => svg(t, a)));
    s.setAttribute('aria-hidden', 'true');
    return s;
  };

  /** The page's own: what it asked of the pane last ("set" or "unlink"), so a refusal is said
   * in that one's words. */
  let sent = null;

  /** A chat of a pair by its key: its nickname, "(kapalı)" when closed, else "Bilinmeyen sohbet". */
  function chatName(chats, key) {
    const c = chats.find((x) => x && x.chat === key);
    if (!c || !c.nickname) { return W.unknown; }
    return c.closed ? `${c.nickname} ${W.closed}` : c.nickname;
  }

  /** The three choices of the setting, as a radio group; none chosen while it is being read. */
  function choices(reach, busy, post) {
    const group = el('div', 'fa-sx-opts');
    group.setAttribute('role', 'radiogroup');
    group.setAttribute('aria-label', W.reach);
    const now = busy && busy.reach ? busy.reach : reach ? reach.reach : null;
    for (const [id, name, hint] of W.options) {
      const row = el('label', `fa-sx-opt${now === id ? ' on' : ''}`);
      const input = el('input');
      input.type = 'radio';
      input.name = 'fa-sx-reach';
      input.value = id;
      input.checked = now === id;
      input.disabled = !reach || !!busy;
      input.dataset.k = `reach:${id}`;
      input.addEventListener('change', () => {
        if (input.checked && reach && id !== reach.reach) { sent = 'set'; post({ op: 'reachSet', reach: id }); }
      });
      const txt = el('span', 'fa-sx-optt');
      txt.append(el('span', 'nm', name), el('span', 'hl', hint));
      row.append(input, txt);
      group.append(row);
    }
    return group;
  }

  /** The pairs always allowed, each with "Kaldır", or what is said while there are none. */
  function pairs(reach, busy, post) {
    const box = el('div', 'fa-sx-pairs');
    box.setAttribute('role', 'group');
    box.setAttribute('aria-label', W.always);
    box.append(el('h3', null, W.always));
    const always = (reach && Array.isArray(reach.always)) ? reach.always : [];
    const chats = (reach && Array.isArray(reach.chats)) ? reach.chats : [];
    if (!always.length) {
      box.append(el('p', 'quiet fa-sx-none', W.none));
      return box;
    }
    const list = el('ul', 'fa-sx-list');
    for (const pair of always) {
      if (!Array.isArray(pair) || pair.length !== 2) { continue; }
      const [a, b] = pair;
      const li = el('li', 'fa-sx-pair');
      li.dataset.pair = `${a} ${b}`;
      const text = `${chatName(chats, a)} ↔ ${chatName(chats, b)}`;
      const go = el('button', 'btn sm', W.remove);
      go.type = 'button';
      go.dataset.k = `unlink:${a}:${b}`;
      go.setAttribute('aria-label', `${W.remove}: ${text}`);
      go.disabled = !!busy;
      go.addEventListener('click', () => { sent = 'unlink'; post({ op: 'reachUnlink', chats: [a, b] }); });
      li.append(el('span', 'ell', text), go);
      list.append(li);
    }
    box.append(list);
    return box;
  }

  /** The model a choice names: its name among the account's models, else its value. */
  function modelName(a, value) {
    const m = (a.models || []).find((x) => x.value === value);
    return m ? m.name : value;
  }

  /** "Hesap başına varsayılan model": each account with the model its new chats start on, picked
   * among the models its agents offered ("" for the tool's own); one written at a time. */
  function models(accounts, busy, post) {
    const set = el('div', 'fa-sx-set fa-sx-models');
    set.setAttribute('role', 'group');
    set.setAttribute('aria-label', W.models);
    set.append(el('span', 'nm', W.models), el('span', 'hl', W.modelsHelp));
    const table = el('table', 'fa-sx-tbl');
    table.setAttribute('aria-label', W.models);
    const head = el('tr');
    head.append(el('th', null, W.account), el('th', null, W.model));
    const thead = el('thead');
    thead.append(head);
    const body = el('tbody');
    for (const a of accounts) {
      const tr = el('tr');
      tr.dataset.account = a.id;
      const pick = el('select');
      pick.dataset.k = `model:${a.id}`;
      pick.setAttribute('aria-label', `${W.model} · ${a.label}`);
      const now = busy && busy.model === a.id ? busy.to : (a.defaultModel || '');
      const offer = [['', W.toolOwn], ...(a.models || []).filter((m) => m.value !== 'default').map((m) => [m.value, m.name])];
      if (now && !offer.some(([v]) => v === now)) { offer.push([now, now]); }
      for (const [value, name] of offer) {
        const o = el('option', null, name);
        o.value = value;
        o.selected = value === now;
        pick.append(o);
      }
      pick.disabled = !!busy;
      pick.addEventListener('change', () => {
        sent = 'model';
        post({ op: 'accountModel', id: a.id, model: pick.value });
      });
      const cell = el('td', 'fa-sx-pick');
      cell.append(pick);
      if (!(a.models || []).some((m) => m.value !== 'default')) { cell.append(el('span', 'quiet', W.noModels)); }
      tr.append(el('td', 'ell', a.label), cell);
      body.append(tr);
    }
    table.append(thead, body);
    set.append(table);
    return set;
  }

  /** A switch of the reach setting (`key` in reach.get's answer, `op {on}` to the pane); none
   *  while it is being read. On as the hub has it, else as `fallback`: "Ajanlar ajan
   *  başlatabilsin" is on until turned off (v2), "Ajanlar proje açabilsin" off until turned on. */
  function toggle(reach, busy, post, { key, op, name, help, cls, fallback }) {
    const set = el('div', `fa-sx-set ${cls}`);
    set.setAttribute('role', 'group');
    set.setAttribute('aria-label', name);
    const text = el('span', 'fa-sx-optt');
    text.append(el('span', 'nm', name), el('span', 'hl', help));
    const had = typeof reach[key] === 'boolean' ? reach[key] : fallback;
    const on = busy && typeof busy[key] === 'boolean' ? busy[key] : had;
    const sw = el('button', `fa-sx-switch${on ? ' on' : ''}`);
    sw.type = 'button';
    sw.setAttribute('role', 'switch');
    sw.setAttribute('aria-checked', on ? 'true' : 'false');
    sw.setAttribute('aria-label', name);
    sw.dataset.k = key;
    sw.disabled = !!busy;
    sw.append(el('i'));
    sw.addEventListener('click', () => { sent = key; post({ op, on: !on }); });
    const row = el('div', 'fa-sx-row');
    row.append(text, el('span', 'fa-sx-now', on ? W.on : W.off), sw);
    set.append(row);
    return set;
  }

  /** What the last change said: the pair removed, the model written, or why it was not done. */
  function said(note, accounts) {
    if (!note) { return null; }
    if (note.removed) { return el('p', 'fa-sx-said', W.removed); }
    if (note.model && !note.error) {
      const a = accounts.find((x) => x.id === note.model) || { id: note.model, label: note.model };
      return el('p', 'fa-sx-said', W.modelSaved(a.label, a.defaultModel ? modelName(a, a.defaultModel) : ''));
    }
    if (note.error && note.model) {
      const p = el('p', 'fa-sx-err', W.notSaved(note.error));
      p.setAttribute('role', 'alert');
      return p;
    }
    if (note.error) {
      const p = el('p', 'fa-sx-err', sent === 'unlink' ? W.notRemoved(note.error) : note.error);
      p.setAttribute('role', 'alert');
      return p;
    }
    return null;
  }

  /** The section shown ("agents" or "mcp"), and "MCP istemcileri"'s own: "İstemci bağla" is
   * open, with what was typed and ticked in it (kept across redraws); the client whose "Kaldır"
   * asks (its id). */
  let section = 'agents';
  // Another page opens the settings at a section (the chat's MCP panel: "Ayarlar › MCP
  // sunucuları").
  window.addEventListener('faustian-settings', (e) => { const to = e.detail && e.detail.section; if (['appearance', 'agents', 'servers', 'mcp'].includes(to)) { section = to; asking = null; } });
  let adding = false;
  let draft = '';
  let ticked = null;
  let asking = null;
  /** "MCP sunucuları"'s own: the row opened (its key); "Sunucu ekle" open, with what was typed
   * (values too, until "Kaydet": then they are dropped); the server whose "Kaldır" card is open
   * (its key) and the button the keyboard goes back to. */
  let opened = null;
  let addingServer = false;
  let sdraft = null;
  let removing = null;
  /** The server's name just sent to be added (the form closes when it is), and the button the
   * keyboard goes to once the section is drawn again (after "Kaldır": "Sunucu ekle"). */
  let saving = null;
  let refocus = null;
  const blank = () => ({ name: '', type: 'stdio', command: '', url: '', pairs: [{ name: '', value: '' }], scope: '' });
  const GRANTS = ['read', 'message', 'autoChats', 'start', 'permissions', 'jobs', 'jobsAdmin', 'mcpServers'];
  /** The grants that loosen what reaches the agents (98k3ly): a row of their own, saying so. */
  const LOOSE = new Set(['mcpServers']);
  /** v2's defaults for a new client: reading and messaging. */
  const fresh = () => Object.fromEntries(GRANTS.map((g) => [g, g === 'read' || g === 'message']));
  /** The grants this version has no tool for yet (the hub keeps them, as v2's table has them). */
  const LATER = new Set(['permissions', 'jobs', 'jobsAdmin']);

  /** Copied as it is: the web view's own copy (a hidden text box selected, "copy" run within the
   * click) with the async clipboard as the fallback, as dialog.js's "Kopyala". */
  function copy(text, at) {
    const back = document.activeElement;
    const box = el('textarea');
    box.value = text;
    box.setAttribute('readonly', '');
    Object.assign(box.style, { position: 'fixed', opacity: '0', pointerEvents: 'none' });
    at.append(box);
    box.select();
    let done = false;
    try { done = document.execCommand('copy'); } catch (_) { done = false; }
    box.remove();
    if (back && typeof back.focus === 'function') { back.focus(); }
    if (!done && navigator.clipboard) { navigator.clipboard.writeText(text).catch(() => {}); }
  }

  /** The settings to paste for the client just connected (v2's four), each with "Kopyala". */
  function snippets(c) {
    const command = String(c.command || '');
    const args = Array.isArray(c.args) ? c.args.map(String) : [];
    const token = String(c.token || '');
    const shown = [command, ...args].map((a) => (/\s/.test(a) ? JSON.stringify(a) : a)).join(' ');
    const desktop = { command };
    if (args.length) { desktop.args = args; }
    desktop.env = { FAUSTIAN_MCP_TOKEN: token };
    return [
      JSON.stringify({ mcpServers: { faustian: desktop } }, null, 2),
      `claude mcp add faustian -e FAUSTIAN_MCP_TOKEN=${token} -- ${shown}`,
      `[mcp_servers.faustian]\ncommand = ${JSON.stringify(command)}\n${args.length ? `args = ${JSON.stringify(args)}\n` : ''}env = { FAUSTIAN_MCP_TOKEN = ${JSON.stringify(token)} }\ntool_timeout_sec = 660`,
      `command: ${shown}\nFAUSTIAN_MCP_TOKEN=${token}`,
    ].map((text, i) => [W.snippets[i], text]);
  }

  /** The client just connected: its settings to paste, its token in them shown this once. */
  function made(c, post) {
    const box = el('div', 'fa-sx-made');
    box.setAttribute('role', 'region');
    box.setAttribute('aria-label', W.connected(c.name || ''));
    box.append(el('h3', null, W.connected(c.name || '')), el('p', 'hl', W.how));
    const once = el('p', 'fa-sx-once', W.once);
    once.setAttribute('role', 'status');
    box.append(once);
    for (const [title, text] of snippets(c)) {
      const one = el('div', 'fa-sx-snip');
      const head = el('div', 'fa-sx-snip-h');
      const b = el('button', 'btn sm copy', W.copy);
      b.type = 'button';
      b.setAttribute('aria-label', `${W.copy}: ${title}`);
      b.addEventListener('click', () => {
        copy(text, box);
        b.textContent = W.copied;
        const live = document.getElementById('fa-live');
        if (live) { live.textContent = W.copied; }
        setTimeout(() => { if (b.isConnected) { b.textContent = W.copy; } }, 1500);
      });
      head.append(el('span', 'ell', title), b);
      one.append(head, el('pre', 'fa-sx-cmd', text));
      box.append(one);
    }
    const ok = el('button', 'btn sm fa-sx-ok', W.done);
    ok.type = 'button';
    ok.dataset.k = 'clientShown';
    ok.addEventListener('click', () => post({ op: 'clientShown' }));
    box.append(ok);
    return box;
  }

  /** A client's grants as checkboxes (`now`: each true or false); `change(grant, on)`. */
  function grantBoxes(now, disabled, key, change) {
    const list = el('div', 'fa-sx-grants');
    list.setAttribute('role', 'group');
    list.setAttribute('aria-label', W.mayDo);
    for (const g of GRANTS) {
      const [name, hint] = W.grants[g];
      const row = el('label', LOOSE.has(g) ? 'fa-sx-grant loose' : 'fa-sx-grant');
      const box = el('input');
      box.type = 'checkbox';
      box.checked = !!now[g];
      box.disabled = disabled;
      box.dataset.k = `${key}:${g}`;
      box.dataset.grant = g;
      box.addEventListener('change', () => change(g, box.checked));
      const txt = el('span', 'fa-sx-optt');
      txt.append(el('span', 'nm', name), el('span', 'hl', LATER.has(g) ? `${hint}. ${W.notYet}` : hint));
      if (LOOSE.has(g)) {
        txt.querySelector('.nm').append(el('span', 'fa-sx-sec', W.security));
        const warn = el('span', 'fa-sx-loose', W.loose);
        warn.id = `${key}:${g}:loose`;
        box.setAttribute('aria-describedby', warn.id);
        txt.append(warn);
      }
      row.append(box, txt);
      list.append(row);
    }
    return list;
  }

  /** "İstemci bağla": a button, or the box with the name and what it may do. */
  function connectBox(busy, post) {
    if (!adding) {
      const b = el('button', 'btn sm fa-sx-connect', W.connect);
      b.type = 'button';
      b.dataset.k = 'connect';
      b.disabled = !!busy;
      b.addEventListener('click', () => { adding = true; draft = ''; ticked = fresh(); FS.redraw(); });
      return b;
    }
    const going = !!(busy && busy.add);
    const form = el('form', 'fa-sx-form');
    form.setAttribute('aria-label', W.connect);
    const label = el('label', 'nm', W.clientName);
    label.htmlFor = 'fa-sx-client-name';
    const input = el('input');
    input.id = 'fa-sx-client-name';
    input.type = 'text';
    input.maxLength = 60;
    input.autocomplete = 'off';
    input.placeholder = W.clientNameHint;
    input.value = draft;
    input.disabled = going;
    const go = el('button', 'btn sm fa-sx-go', going ? W.connecting : W.go);
    go.type = 'submit';
    go.disabled = going || !draft.trim();
    input.addEventListener('input', () => { draft = input.value; go.disabled = going || !draft.trim(); });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !going) { e.preventDefault(); e.stopPropagation(); adding = false; FS.redraw(); }
    });
    const no = el('button', 'btn sm', W.cancel);
    no.type = 'button';
    no.disabled = going;
    no.addEventListener('click', () => { adding = false; FS.redraw(); });
    const acts = el('div', 'fa-sx-acts');
    acts.append(no, go);
    form.append(label, el('span', 'hl', W.clientNameHelp), input, el('span', 'nm', W.mayDo),
      grantBoxes(ticked || fresh(), going, 'new', (g, on) => { ticked = { ...(ticked || fresh()), [g]: on }; }), acts);
    form.addEventListener('submit', (e) => {
      e.preventDefault();
      const name = draft.trim();
      if (name && !going) { post({ op: 'clientAdd', name, grants: ticked || fresh() }); }
    });
    setTimeout(() => { if (adding && !input.disabled && input.isConnected && document.activeElement !== input && !form.contains(document.activeElement)) { input.focus(); } }, 0);
    return form;
  }

  /** When a client was last seen, in the page's language; never: said so. */
  function seen(c) {
    if (!c.lastSeen) { return W.never; }
    return W.lastSeen(new Date(c.lastSeen).toLocaleString(tr ? 'tr-TR' : 'en-GB'));
  }

  /** The clients connected: each with its name, when it was seen, its grants and "Kaldır". */
  function clientList(list, busy, note, post) {
    const ul = el('ul', 'fa-sx-list fa-sx-clients');
    ul.setAttribute('aria-label', W.mcp);
    for (const c of list) {
      const li = el('li', 'fa-sx-client');
      li.dataset.client = c.id;
      const head = el('div', 'fa-sx-row');
      const who = el('span', 'fa-sx-optt');
      who.append(el('span', 'nm ell', c.name || c.id), el('span', 'hl', c.online ? `${W.online} · ${seen(c)}` : seen(c)));
      head.append(who);
      if (asking === c.id) {
        const q = el('span', 'fa-sx-ask', W.removeAsk(c.name || c.id));
        q.setAttribute('role', 'alert');
        const yes = el('button', 'btn sm danger', W.remove);
        yes.type = 'button';
        yes.dataset.k = `remove-yes:${c.id}`;
        yes.disabled = !!busy;
        yes.addEventListener('click', () => post({ op: 'clientRemove', client: c.id }));
        const no = el('button', 'btn sm', W.cancel);
        no.type = 'button';
        no.addEventListener('click', () => { asking = null; FS.redraw(); });
        head.append(q, no, yes);
        setTimeout(() => { if (yes.isConnected && !yes.disabled) { yes.focus(); } }, 0);
      } else {
        const rm = el('button', 'btn sm', W.remove);
        rm.type = 'button';
        rm.dataset.k = `remove:${c.id}`;
        rm.setAttribute('aria-label', `${W.remove}: ${c.name || c.id}`);
        rm.disabled = !!busy;
        rm.addEventListener('click', () => { asking = c.id; FS.redraw(); });
        head.append(rm);
      }
      const pending = busy && busy.grants === c.id ? busy.to : null;
      const now = { ...(c.grants || {}), ...(pending || {}) };
      li.append(head, grantBoxes(now, !!busy, `grant:${c.id}`, (g, on) => post({ op: 'clientGrants', client: c.id, grants: { [g]: on } })));
      if (note && note.saved === c.id) { li.append(el('p', 'fa-sx-said', W.grantsSaved)); }
      ul.append(li);
    }
    return ul;
  }

  /** "MCP istemcileri": the client just connected (its token this once), "İstemci bağla", then
   * the clients, and what the last change said. */
  function clientsSection(v, post) {
    const inner = el('div', 'fa-sx-in fa-sx-mcp');
    const head = el('div', 'fa-sx-h');
    head.append(el('h2', null, W.mcp));
    inner.append(head, el('p', 'hl', W.mcpHelp));
    const busy = v.clientsBusy || null;
    const note = v.clientsNote || null;
    // Connected: the box closes; the settings to paste show instead.
    if (v.connected) { adding = false; }
    if (v.connected && v.connected.token) { inner.append(made(v.connected, post)); }
    inner.append(connectBox(busy, post));
    if (note && note.error) {
      const p = el('p', 'fa-sx-err', note.add ? W.notSaved(note.error) : note.error);
      p.setAttribute('role', 'alert');
      inner.append(p);
    }
    if (note && note.removed) {
      const p = el('p', 'fa-sx-said', W.clientRemoved(note.removed));
      p.setAttribute('role', 'status');
      inner.append(p);
    }
    if (v.clientsError) {
      const e = el('p', 'fa-sx-err', v.clientsError);
      e.setAttribute('role', 'alert');
      inner.append(e);
      return inner;
    }
    if (!v.clients) {
      inner.append(el('p', 'quiet', W.reading));
      return inner;
    }
    const list = Array.isArray(v.clients.clients) ? v.clients.clients.filter((c) => c && c.id) : [];
    if (asking && !list.some((c) => c.id === asking)) { asking = null; }
    inner.append(list.length ? clientList(list, busy, note, post) : el('p', 'quiet fa-sx-none', W.noClients));
    return inner;
  }

  /** Whether an account gets a server: its tool reads it by itself, or it is given to it. */
  const gets = (s, id) => (s.native || []).includes(id) || (s.allowed || []).includes(id);
  /** A folder's last name ("~/Projeler/kumbara": kumbara). */
  const base = (path) => String(path || '').replace(/[\\/]+$/, '').split(/[\\/]/).pop() || String(path || '');
  /** A command line as its words (quotes keep spaces in one): the command, then its args. */
  const words = (line) => [...String(line || '').matchAll(/"([^"]*)"|'([^']*)'|(\S+)/g)].map((m) => m[1] ?? m[2] ?? m[3]);

  /** A server's account chips: each account that gets it is pressed; one whose tool reads it by
   * itself (v2's native) stays pressed and is not a choice. A chip sends the accounts that get it
   * then (`serversSet {key, accounts}`); all of them: back to the source's own
   * (`sourceAccounts: true`, v2's `accounts: null`). */
  function serverChips(s, accounts, busy, post) {
    const box = el('div', 'fa-sx-chips');
    box.setAttribute('role', 'group');
    box.setAttribute('aria-label', W.whoGets);
    const native = s.native || [];
    for (const a of accounts) {
      const nat = native.includes(a.id);
      const on = gets(s, a.id);
      const c = el('button', `fa-sx-chip${on ? ' on' : ''}${nat ? ' nat' : ''}`, a.label || a.id);
      c.type = 'button';
      c.dataset.k = `chip:${s.key}:${a.id}`;
      c.setAttribute('aria-pressed', on ? 'true' : 'false');
      if (nat) {
        c.setAttribute('aria-disabled', 'true');
        c.append(el('span', 'fa-sx-sr', `, ${W.readsItself}`));
      } else {
        c.disabled = !!busy;
        c.addEventListener('click', () => {
          const now = new Set(accounts.filter((x) => (s.allowed || []).includes(x.id)).map((x) => x.id));
          if (now.has(a.id)) { now.delete(a.id); } else { now.add(a.id); }
          const all = accounts.every((x) => now.has(x.id) || native.includes(x.id));
          post(all ? { op: 'serversSet', key: s.key, sourceAccounts: true } : { op: 'serversSet', key: s.key, accounts: accounts.map((x) => x.id).filter((id) => now.has(id)) });
        });
      }
      box.append(c);
    }
    return box;
  }

  /** "Kaldır" asked on the app's own card (FaustianStates.confirm: an alert dialog, focus on
   * "Vazgeç", Escape says no); yes sends `serversRemove {key}`, no puts the keyboard back. */
  async function askRemove(s, post) {
    const S = window.FaustianStates;
    if (!S) { return; }
    const ok = await S.confirm({ title: W.removeTitle(s.name), text: W.removeText, yes: { text: W.remove, danger: true }, no: W.cancel });
    if (ok) {
      refocus = 'srv-add';
      post({ op: 'serversRemove', key: s.key });
      return;
    }
    const back = document.querySelector(`.fa-sx [data-k="${CSS.escape(`srv-remove:${s.key}`)}"]`);
    if (back) { back.focus(); }
  }

  /** An opened server: its file, where it is given, the names of its variables or headers (never
   * a value), which accounts get it, "Klasörde göster" (`serversShow {key}`: the file selected in
   * the file manager, never opened) and, for one added here, "Kaldır". */
  function serverDetail(s, id, accounts, busy, post) {
    const det = el('div', 'fa-sx-sdet');
    det.id = id;
    const kv = el('div', 'fa-sx-kv');
    const pair = (k, v, mono) => kv.append(el('span', null, k), el('span', mono ? 'mono' : null, v));
    if (s.file) { pair(W.file, s.file, true); }
    pair(W.where, s.scope ? W.inProject(base(s.scope)) : W.everywhere);
    if (Array.isArray(s.envKeys) && s.envKeys.length) { pair(W.envNames, s.envKeys.join(', '), true); }
    if (Array.isArray(s.headerKeys) && s.headerKeys.length) { pair(W.headerNames, s.headerKeys.join(', '), true); }
    det.append(kv);
    if (accounts.length) {
      const who = el('div', 'fa-sx-who');
      who.append(el('span', 'nm', W.whoGets), serverChips(s, accounts, busy, post));
      const nat = accounts.filter((a) => (s.native || []).includes(a.id)).map((a) => a.label || a.id);
      if (nat.length) { who.append(el('span', 'hl', W.nativeNote(nat.join(', ')))); }
      det.append(who);
    }
    const acts = el('div', 'fa-sx-sacts');
    if (s.file) {
      const show = el('button', 'btn sm', null);
      show.type = 'button';
      show.dataset.k = `srv-show:${s.key}`;
      show.append(icon('folder', 13), el('span', null, W.showInFolder));
      show.addEventListener('click', () => post({ op: 'serversShow', key: s.key }));
      acts.append(show);
    }
    if (s.source === 'faustian') {
      const rm = el('button', 'btn sm danger', null);
      rm.type = 'button';
      rm.dataset.k = `srv-remove:${s.key}`;
      rm.setAttribute('aria-haspopup', 'dialog');
      rm.setAttribute('aria-label', `${W.remove}: ${s.name}`);
      rm.disabled = !!busy;
      rm.append(icon('trash', 13), el('span', null, W.remove));
      rm.addEventListener('click', () => askRemove(s, post));
      acts.append(rm);
    }
    if (acts.childElementCount) { det.append(acts); }
    return det;
  }

  /** A server's row: on or off (the dot), its name and how it is reached, where it is from and
   * which accounts get it, its target (what looks like a key in it is ••••); clicked, it opens.
   * Which chats get it (98k3ly): "Kapalı" (`serversSet {key, enabled: false}`), "Tüm sohbetler"
   * or "Yalnız izin verdiklerim" (`{key, enabled: true, onlyChats}`: only the chats it is given
   * to in their own MCP panel), with a note that the v2 window does not know the last one. */
  function serverRow(s, n, accounts, busy, post) {
    const li = el('li', `fa-sx-srv${s.enabled ? '' : ' off'}`);
    li.dataset.server = s.key;
    const open = opened === s.key;
    const id = `fa-sx-sd-${n}`;
    const dot = el('span', `fa-sx-dot${s.enabled ? ' on' : ''}`);
    dot.setAttribute('aria-hidden', 'true');
    const b = el('button', 'fa-sx-sopen');
    b.type = 'button';
    b.dataset.k = `srv-open:${s.key}`;
    b.setAttribute('aria-expanded', open ? 'true' : 'false');
    if (open) { b.setAttribute('aria-controls', id); }
    const l1 = el('span', 'l1');
    l1.append(el('span', 'nm ell', s.name), el('span', 'fa-sx-tag', s.type === 'stdio' ? W.kindCommand : W.kindAddress));
    const count = accounts.filter((a) => gets(s, a.id)).length;
    const who = !s.enabled ? W.serverOff : (!accounts.length || count === accounts.length) ? W.allAccounts : W.someAccounts(count, accounts.length);
    const meta = el('span', 'hl', `${W.sources[s.source] || s.source} · ${who}${s.enabled && s.onlyChats ? `, ${W.onlyMeta}` : ''}`);
    if (s.missing) { meta.append(' · ', el('span', 'fa-sx-miss', W.missing)); }
    b.append(l1, meta);
    if (s.target) { b.append(el('span', 'fa-sx-tgt ell', s.target)); }
    b.addEventListener('click', () => { opened = open ? null : s.key; FS.redraw(); });
    const mode = !s.enabled ? 'off' : s.onlyChats ? 'only' : 'all';
    const seg = el('div', 'fa-sx-mode');
    seg.setAttribute('role', 'radiogroup');
    seg.setAttribute('aria-label', W.modesOf(s.name));
    const pick = (m) => post(m === 'off' ? { op: 'serversSet', key: s.key, enabled: false } : { op: 'serversSet', key: s.key, enabled: true, onlyChats: m === 'only' });
    W.modes.forEach(([m, word], i) => {
      const o = el('button', null, word);
      o.type = 'button';
      o.setAttribute('role', 'radio');
      o.setAttribute('aria-checked', m === mode ? 'true' : 'false');
      o.tabIndex = m === mode ? 0 : -1;
      o.dataset.k = `srv-mode:${s.key}:${m}`;
      o.disabled = !!busy;
      o.addEventListener('click', () => { if (m !== mode) { pick(m); } });
      // Arrows go to the next choice and pick it, as a radio group does.
      o.addEventListener('keydown', (e) => {
        const step = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
        if (!step) { return; }
        e.preventDefault();
        const to = seg.children[(i + step + W.modes.length) % W.modes.length];
        to.focus();
        to.click();
      });
      seg.append(o);
    });
    const row = el('div', 'fa-sx-srow');
    row.append(dot, b, seg);
    li.append(row);
    if (mode === 'only') {
      const note = el('p', 'fa-sx-snote');
      note.append(icon('alert', 12), el('span', null, W.onlyNote));
      li.append(note);
    }
    if (open) { li.append(serverDetail(s, id, accounts, busy, post)); }
    return li;
  }

  /** "Sunucu ekle": a name, a command or an address, its variables or headers (each a name and
   * a value in a password field), where it is given. "Kaydet" sends it (`serversAdd {server}`)
   * and drops the values at once, from the fields and from what the page keeps: they are never
   * shown again. Escape or "Vazgeç" closes it. */
  function serverForm(busy, folders, post) {
    const d = sdraft || (sdraft = blank());
    const going = !!(busy && busy.add);
    const form = el('form', 'fa-sx-form fa-sx-sform');
    form.setAttribute('aria-label', W.serverAdd);
    form.autocomplete = 'off';
    const field = (label, input, help) => {
      const f = el('div', 'fa-sx-field');
      const l = el('label', 'nm', label);
      l.htmlFor = input.id;
      f.append(l, input);
      if (help) { f.append(el('span', 'hl', help)); }
      return f;
    };
    const text = (id, k, value, mono, set) => {
      const i = el('input', mono ? 'mono' : null);
      i.type = 'text';
      i.id = id;
      i.dataset.k = k;
      i.value = value;
      i.disabled = going;
      i.spellcheck = false;
      i.autocomplete = 'off';
      i.addEventListener('input', () => set(i.value));
      return i;
    };
    const name = text('fa-sx-srv-name', 'srv-name', d.name, true, (v) => { d.name = v; });
    name.maxLength = 200;
    const how = el('div', 'fa-sx-field');
    const howLabel = el('span', 'nm', W.reachedBy);
    howLabel.id = 'fa-sx-srv-how';
    const seg = el('div', 'fa-sx-seg');
    seg.setAttribute('role', 'group');
    seg.setAttribute('aria-labelledby', howLabel.id);
    for (const [type, word] of [['stdio', W.kindCommand], ['http', W.kindAddress]]) {
      const b = el('button', d.type === type ? 'on' : null, word);
      b.type = 'button';
      b.dataset.k = `srv-type:${type}`;
      b.setAttribute('aria-pressed', d.type === type ? 'true' : 'false');
      b.disabled = going;
      b.addEventListener('click', () => { if (d.type !== type) { d.type = type; FS.redraw(); } });
      seg.append(b);
    }
    how.append(howLabel, seg);
    const two = el('div', 'fa-sx-two');
    two.append(field(W.name, name, W.nameHelp), how);
    const stdio = d.type === 'stdio';
    const target = stdio
      ? field(W.command, text('fa-sx-srv-command', 'srv-command', d.command, true, (v) => { d.command = v; }))
      : field(W.address, text('fa-sx-srv-url', 'srv-url', d.url, true, (v) => { d.url = v; }));
    const pairs = el('div', 'fa-sx-field');
    pairs.setAttribute('role', 'group');
    pairs.setAttribute('aria-label', stdio ? W.envNames : W.headerNames);
    pairs.append(el('span', 'nm', stdio ? W.envNames : W.headerNames));
    d.pairs.forEach((p, i) => {
      const line = el('div', 'fa-sx-pair2');
      const k = text(`fa-sx-srv-pn-${i}`, `srv-pair-name:${i}`, p.name, true, (v) => { p.name = v; });
      k.setAttribute('aria-label', W.pairName);
      const v = el('input', 'mono');
      v.type = 'password';
      v.id = `fa-sx-srv-pv-${i}`;
      v.dataset.k = `srv-pair-value:${i}`;
      v.autocomplete = 'off';
      v.value = p.value;
      v.disabled = going;
      v.setAttribute('aria-label', W.pairValue(p.name.trim()));
      v.addEventListener('input', () => { p.value = v.value; });
      k.addEventListener('change', () => v.setAttribute('aria-label', W.pairValue(p.name.trim())));
      const x = el('button', 'btn sm ghost fa-sx-x');
      x.type = 'button';
      x.dataset.k = `srv-pair-drop:${i}`;
      x.setAttribute('aria-label', W.pairDrop(p.name.trim()));
      x.disabled = going;
      x.append(icon('x', 13));
      x.addEventListener('click', () => { d.pairs.splice(i, 1); FS.redraw(); });
      line.append(k, v, x);
      pairs.append(line);
    });
    const more = el('button', 'btn sm ghost fa-sx-more');
    more.type = 'button';
    more.dataset.k = 'srv-pair-add';
    more.disabled = going;
    more.append(icon('plus', 13), el('span', null, stdio ? W.envAdd : W.headerAdd));
    more.addEventListener('click', () => { d.pairs.push({ name: '', value: '' }); FS.redraw(); });
    pairs.append(more, el('span', 'hl', W.valuesHelp));
    const where = el('select');
    where.id = 'fa-sx-srv-where';
    where.dataset.k = 'srv-where';
    where.disabled = going;
    for (const [value, word] of [['', W.everywhere], ...folders.map((f) => [f, W.inProject(base(f))])]) {
      const o = el('option', null, word);
      o.value = value;
      o.selected = d.scope === value;
      where.append(o);
    }
    where.addEventListener('change', () => { d.scope = where.value; });
    const acts = el('div', 'fa-sx-acts');
    const no = el('button', 'btn sm', W.cancel);
    no.type = 'button';
    no.dataset.k = 'srv-cancel';
    no.disabled = going;
    no.addEventListener('click', () => { addingServer = false; sdraft = null; FS.redraw(); });
    const go = el('button', 'btn sm fa-sx-go', going ? W.saving : W.save);
    go.type = 'submit';
    go.dataset.k = 'srv-save';
    go.disabled = going;
    acts.append(no, go);
    form.append(two, target, pairs, field(W.where, where), acts);
    form.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !going) { e.preventDefault(); e.stopPropagation(); addingServer = false; sdraft = null; FS.redraw(); }
      if (e.key === 'Enter' && (e.metaKey || e.ctrlKey) && !e.isComposing) { e.preventDefault(); form.requestSubmit(); }
    });
    form.addEventListener('submit', (e) => {
      e.preventDefault();
      if (going) { return; }
      const listed = d.pairs.filter((p) => p.name.trim()).map((p) => ({ name: p.name.trim(), value: p.value }));
      const server = { name: d.name.trim(), type: d.type };
      if (stdio) {
        const [command, ...args] = words(d.command);
        Object.assign(server, { command: command || '', args, env: listed });
      } else {
        Object.assign(server, { url: d.url.trim(), headers: listed });
      }
      if (d.scope) { server.scope = d.scope; }
      // The values go now: what the page keeps and the fields have.
      for (const p of d.pairs) { p.value = ''; }
      for (const i of form.querySelectorAll('input[type="password"]')) { i.value = ''; }
      saving = server.name;
      post({ op: 'serversAdd', server });
    });
    setTimeout(() => { if (addingServer && !name.disabled && name.isConnected && !form.contains(document.activeElement)) { name.focus(); } }, 0);
    return form;
  }

  /** "MCP sunucuları" (98k3ly; v2's MCP panel): the servers given to the agents, everywhere
   * first and then by project, each a row that opens; "Sunucu ekle"; what the last change said.
   * A key's value is never in it: the hub gives names and masked targets only. */
  function serversSection(v, post) {
    const inner = el('div', 'fa-sx-in fa-sx-mcp fa-sx-servers');
    const busy = v.serversBusy || null;
    const note = v.serversNote || null;
    const accounts = Array.isArray(v.serverAccounts) ? v.serverAccounts.filter((a) => a && a.id) : [];
    const folders = Array.isArray(v.serverFolders) ? v.serverFolders.filter((f) => typeof f === 'string' && f) : [];
    // Saved: the form closes. Refused: it stays, its values gone.
    if (saving && !(busy && busy.add)) {
      if (note && note.added === saving) { addingServer = false; sdraft = null; }
      saving = null;
    }
    const head = el('div', 'fa-sx-h');
    head.append(el('h2', null, W.servers), el('span', 'hl grow', W.serversHelp));
    if (!addingServer) {
      const add = el('button', 'btn sm fa-sx-go', null);
      add.type = 'button';
      add.dataset.k = 'srv-add';
      add.disabled = !!busy;
      add.append(icon('plus', 13), el('span', null, W.serverAdd));
      add.addEventListener('click', () => { addingServer = true; sdraft = blank(); FS.redraw(); });
      head.append(add);
    }
    inner.append(head);
    if (addingServer) { inner.append(serverForm(busy, folders, post)); }
    if (note && note.error) {
      const p = el('p', 'fa-sx-err', W.notSaved(note.error));
      p.setAttribute('role', 'alert');
      inner.append(p);
    }
    if (note && (note.added || note.removed)) {
      const p = el('p', 'fa-sx-said', note.added ? W.serverAdded(note.added) : W.serverRemoved(note.removed));
      p.setAttribute('role', 'status');
      inner.append(p);
    }
    if (v.serversError) {
      const e = el('p', 'fa-sx-err', v.serversError);
      e.setAttribute('role', 'alert');
      inner.append(e);
    } else if (!v.servers) {
      inner.append(el('p', 'quiet', W.reading));
    } else {
      const list = Array.isArray(v.servers.servers) ? v.servers.servers.filter((s) => s && s.key) : [];
      if (opened && !list.some((s) => s.key === opened)) { opened = null; }
      if (!list.length) { inner.append(el('p', 'quiet fa-sx-none', W.noServers)); }
      const groups = new Map([['', []]]);
      for (const s of list) {
        const g = s.scope || '';
        if (!groups.has(g)) { groups.set(g, []); }
        groups.get(g).push(s);
      }
      let n = 0;
      for (const [scope, of] of groups) {
        if (!of.length) { continue; }
        const name = scope ? W.inProject(base(scope)) : W.everywhere;
        const ul = el('ul', 'fa-sx-list fa-sx-srvs');
        ul.setAttribute('aria-label', name);
        for (const s of of) { ul.append(serverRow(s, n++, accounts, busy, post)); }
        inner.append(el('h3', 'fa-sx-grp', name), ul);
      }
    }
    inner.append(el('p', 'hl fa-sx-never', W.serversNever));
    if (refocus) {
      const to = refocus;
      setTimeout(() => {
        const b = inner.isConnected && inner.querySelector(`[data-k="${CSS.escape(to)}"]`);
        if (b && !b.disabled) { refocus = null; b.focus(); }
      }, 0);
    }
    return inner;
  }

  /** Görünüm: "Yazı boyutu", design/'s slider from 12 to 18 px with its ticks and the size now
   *  ("13 px · varsayılan 13"); the size goes to the pane when the slider is let go (each step
   *  while dragging only says it), one change at a time; a refused change said under it. */
  function appearanceSection(v, post) {
    const inner = el('div', 'fa-sx-in');
    const head = el('div', 'fa-sx-h');
    head.append(el('h2', null, W.appearance));
    inner.append(head);
    const set = el('div', 'fa-sx-set fa-sx-font');
    set.setAttribute('role', 'group');
    set.setAttribute('aria-label', W.fontSize);
    set.append(el('span', 'nm', W.fontSize), el('span', 'hl', W.fontSizeHelp));
    const busy = v.busy && Number.isInteger(v.busy.fontSize) ? v.busy.fontSize : null;
    const had = Number.isInteger(v.fontSize) ? v.fontSize : null;
    if (had === null && busy === null) {
      set.append(el('p', 'quiet', W.reading));
      inner.append(set);
      return inner;
    }
    const px = busy !== null ? busy : had;
    const row = el('div', 'fa-sx-row');
    const range = el('div', 'fa-sx-range');
    const input = el('input');
    input.type = 'range';
    input.min = '12';
    input.max = '18';
    input.step = '1';
    // The hub keeps 9 to 32 (the CLI may set any of them): the knob rests at the nearest end,
    // the size beside it is the one kept.
    input.value = String(Math.min(18, Math.max(12, px)));
    input.dataset.k = 'fontSize';
    input.setAttribute('aria-label', W.fontSize);
    input.setAttribute('aria-valuetext', `${px} px`);
    input.disabled = !!v.busy;
    const ticks = el('div', 'fa-sx-ticks');
    ticks.setAttribute('aria-hidden', 'true');
    for (let n = 12; n <= 18; n += 1) { ticks.append(el('span', null, String(n))); }
    range.append(input, ticks);
    const now = el('span', 'fa-sx-now', W.fontSizeNow(px));
    // The track is filled up to the knob (design/'s slider).
    const fill = () => input.style.setProperty('--fill', `${((Number(input.value) - 12) / 6) * 100}%`);
    fill();
    input.addEventListener('input', () => {
      fill();
      now.textContent = W.fontSizeNow(input.value);
      input.setAttribute('aria-valuetext', `${input.value} px`);
    });
    input.addEventListener('change', () => {
      const to = Number(input.value);
      if (Number.isInteger(to) && to !== px) { sent = 'fontSize'; post({ op: 'fontSizeSet', px: to }); }
    });
    row.append(range, now);
    set.append(row);
    if (v.note && v.note.fontSize) {
      const p = el('p', 'fa-sx-err', W.notSaved(v.note.error));
      p.setAttribute('role', 'alert');
      set.append(p);
    }
    inner.append(set);
    return inner;
  }

  /** The settings: the nav with its sections, then the one shown. */
  function screen(view, post) {
    const v = view || {};
    const reach = v.reach && typeof v.reach === 'object' ? v.reach : null;
    const had = document.activeElement && document.activeElement.closest && document.activeElement.closest('.fa-sx') ? document.activeElement.dataset.k : null;
    const root = el('section', 'panel fa-sx');
    const bar = el('div', 'fa-sx-bar');
    bar.append(el('h1', null, W.title));
    const body = el('div', 'fa-sx-body');
    const nav = el('nav', 'fa-sx-nav');
    nav.setAttribute('aria-label', W.sections);
    let here = null;
    for (const [id, ic, name] of [['appearance', 'sliders', W.appearance], ['agents', 'spark', W.agents], ['servers', 'tool', W.servers], ['mcp', 'plug', W.mcp]]) {
      const b = el('button', 'fa-sx-sect');
      b.type = 'button';
      b.dataset.k = `section:${id}`;
      if (id === section) { b.setAttribute('aria-current', 'page'); here = b; }
      b.append(icon(ic, 14), el('span', null, name));
      b.addEventListener('click', () => { if (section !== id) { section = id; asking = null; FS.redraw(); } });
      nav.append(b);
    }
    const main = el('section', 'fa-sx-main');
    main.setAttribute('aria-label', W.content);
    if (section === 'mcp' || section === 'appearance' || section === 'servers') {
      main.append(section === 'mcp' ? clientsSection(v, post) : section === 'servers' ? serversSection(v, post) : appearanceSection(v, post));
      body.append(nav, main);
      root.append(bar, body);
      if (had) { setTimeout(() => { const back = root.querySelector(`[data-k="${CSS.escape(had)}"]`); const to = back && !back.disabled ? back : here; if (root.isConnected && to) { to.focus(); } }, 0); }
      return root;
    }
    const inner = el('div', 'fa-sx-in');
    const head = el('div', 'fa-sx-h');
    head.append(el('h2', null, W.agents));
    const set = el('div', 'fa-sx-set fa-sx-reach');
    set.setAttribute('role', 'group');
    set.setAttribute('aria-label', W.reach);
    set.append(el('span', 'nm', W.reach), el('span', 'hl', W.reachHelp));
    if (v.error) {
      const e = el('p', 'fa-sx-err', v.error);
      e.setAttribute('role', 'alert');
      set.append(e);
    } else if (!reach) {
      set.append(el('p', 'quiet', W.reading));
    }
    set.append(choices(reach, v.busy, post));
    // design/'s order: the default model per account first, then whom agents may reach; what the
    // last change said goes under the setting it was made in.
    const accounts = Array.isArray(v.accounts) ? v.accounts : [];
    const note = said(v.note, accounts);
    const ofModels = !!(v.note && v.note.model);
    inner.append(head);
    if (accounts.length) {
      const m = models(accounts, v.busy, post);
      if (note && ofModels) { m.append(note); }
      inner.append(m);
    }
    inner.append(set);
    if (reach) {
      inner.append(
        pairs(reach, v.busy, post),
        toggle(reach, v.busy, post, { key: 'mayStart', op: 'reachMayStart', name: W.mayStart, help: W.mayStartHelp, cls: 'fa-sx-start', fallback: true }),
        toggle(reach, v.busy, post, { key: 'mayCreateProjects', op: 'reachMayCreate', name: W.mayCreate, help: W.mayCreateHelp, cls: 'fa-sx-create', fallback: false }),
      );
    }
    // "Projeler": "Biten maddenin sohbeti kapansın" (the limit registry's
    // projects.closeFinishedChats, read on its own: shown when the reach setting is not), what a
    // refused change of it said under it.
    const closing = el('div', 'fa-sx-projects');
    closing.append(el('h3', null, W.projects));
    if (v.closeError) {
      const e = el('p', 'fa-sx-err', v.closeError);
      e.setAttribute('role', 'alert');
      closing.append(e);
    } else if (typeof v.closeFinished !== 'boolean') {
      closing.append(el('p', 'quiet', W.reading));
    } else {
      closing.append(toggle({ closeFinishedChats: v.closeFinished }, v.busy, post, { key: 'closeFinishedChats', op: 'closeFinishedSet', name: W.closeFinished, help: W.closeFinishedHelp, cls: 'fa-sx-close', fallback: true }));
    }
    const ofClosing = !!(v.note && v.note.closeFinished);
    if (note && ofClosing) {
      const p = el('p', 'fa-sx-err', W.notSaved(v.note.error));
      p.setAttribute('role', 'alert');
      closing.append(p);
    }
    inner.append(closing);
    if (note && !ofModels && !ofClosing) { inner.append(note); }
    main.append(inner);
    body.append(nav, main);
    root.append(bar, body);
    // A redraw keeps the keyboard where it was (the choice, a pair's "Kaldır"), else on the
    // section; the pair it removed is gone, so the section then.
    if (had) {
      setTimeout(() => {
        const back = root.querySelector(`[data-k="${CSS.escape(had)}"]`);
        const to = [back, root.querySelector('input[name="fa-sx-reach"]:checked'), here].find((x) => x && !x.disabled);
        if (root.isConnected && to) { to.focus(); }
      }, 0);
    }
    return root;
  }

  /** What the page draws from besides the pane's view: it is drawn again when this changes. */
  // The servers' state without what is typed (never a value): the form redraws itself.
  function key() { return JSON.stringify([sent, tr, section, adding, asking, opened, addingServer, sdraft && sdraft.type, sdraft && sdraft.pairs.length]); }

  window.FaustianSettings = { screen, key };
})();
