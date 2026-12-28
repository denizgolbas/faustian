// The settings (design/app/screens/ayarlar.js) beside the rail, opened with the window's ⌘, and
// its "Ayarlar…" (the page's `route: "settings"`). The nav has three sections. "Görünüm"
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
// `chats`. "MCP istemcileri" (HUB-31; v2's "Faustian: Connect An MCP Client" and "MCP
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
        mcp: 'MCP istemcileri',
        mcpHelp: "Faustian'ın dışındaki MCP istemcileri (Claude Desktop, terminaldeki Claude Code, Codex, Cursor) buradan bağlanır; her biri yalnız ona verdiklerini yapar.",
        connect: 'İstemci bağla', connecting: 'Bağlanıyor…', go: 'Bağla', cancel: 'Vazgeç',
        clientName: 'İstemcinin adı', clientNameHelp: 'Mesajları bu adla etiketlenir.', clientNameHint: 'Örneğin Claude Desktop',
        mayDo: 'Neler yapabilsin', noClients: 'Henüz bağlı bir MCP istemcisi yok.',
        grants: {
          read: ['Okuma', 'sohbetleri listele ve oku, hesapları ve projeleri listele'],
          message: ['Mesaj', 'mesaj gönder, cevap bekle, bir turu durdur'],
          autoChats: ['Otomatik sohbetlere mesaj', 'izin sormadan çalışan sohbetlere mesaj gönder'],
          start: ['Ajan başlatma', 'hesaplarından biriyle bir ajan başlat'],
          permissions: ['İzinleri yanıtlama', 'bir sohbetin izin sorusuna bir kez izin ver ya da reddet'],
          jobs: ['Görevler', 'görevleri ve çalışmalarını listele, görev çalıştır, çalışma iptal et'],
          jobsAdmin: ['Görevleri değiştir', 'görev oluştur, değiştir, duraklat ve sil (kapalı başlarlar)'],
        },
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
        mcp: 'MCP clients',
        mcpHelp: 'MCP clients outside Faustian (Claude Desktop, Claude Code in a terminal, Codex, Cursor) connect here; each does only what you give it.',
        connect: 'Connect a client', connecting: 'Connecting…', go: 'Connect', cancel: 'Cancel',
        clientName: "The client's name", clientNameHelp: 'Its messages are labelled with it.', clientNameHint: 'For example Claude Desktop',
        mayDo: 'What it may do', noClients: 'No MCP client is connected yet.',
        grants: {
          read: ['Read', 'list chats and read them, list accounts and projects'],
          message: ['Message', 'send messages, wait for replies, stop a turn'],
          autoChats: ['Message automatic chats', 'message chats that run without permission questions'],
          start: ['Start agents', 'start an agent with one of your accounts'],
          permissions: ['Answer permissions', "allow once or reject a chat's permission question"],
          jobs: ['Jobs', 'list jobs and their runs, run jobs, cancel runs'],
          jobsAdmin: ['Change jobs', 'create, change, pause and delete jobs (they start turned off)'],
        },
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
  let adding = false;
  let draft = '';
  let ticked = null;
  let asking = null;
  const GRANTS = ['read', 'message', 'autoChats', 'start', 'permissions', 'jobs', 'jobsAdmin'];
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
      const row = el('label', 'fa-sx-grant');
      const box = el('input');
      box.type = 'checkbox';
      box.checked = !!now[g];
      box.disabled = disabled;
      box.dataset.k = `${key}:${g}`;
      box.dataset.grant = g;
      box.addEventListener('change', () => change(g, box.checked));
      const txt = el('span', 'fa-sx-optt');
      txt.append(el('span', 'nm', name), el('span', 'hl', LATER.has(g) ? `${hint}. ${W.notYet}` : hint));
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
    for (const [id, ic, name] of [['appearance', 'sliders', W.appearance], ['agents', 'spark', W.agents], ['mcp', 'plug', W.mcp]]) {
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
    if (section === 'mcp' || section === 'appearance') {
      main.append(section === 'mcp' ? clientsSection(v, post) : appearanceSection(v, post));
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
  function key() { return JSON.stringify([sent, tr, section, adding, asking]); }

  window.FaustianSettings = { screen, key };
})();
