// The phone page: pairs with a computer by its QR code, connects over whichever address answers
// (Same Wi-Fi first, then a tunnel), and shows that computer's Faustian chats. Every message after
// the handshake is encrypted end to end (crypto.js). A chat opens in a frame running the editor's
// own chat screen (chat.js), whose messages this page carries.
(function () {
  'use strict';
  const C = window.FaustianCrypto;
  const $ = (sel) => document.querySelector(sel);
  const view = $('#view');
  const STORE = 'faustian-remote-v1';

  // ---- The phone's own words (the chat screen gets the computer's, asked for in this language) ----
  const tr = /^tr\b/i.test(navigator.language || '');
  // Upper-case headings follow the page's language: "LİMİTLER" in Turkish, not "LIMITLER".
  if (tr) { document.documentElement.lang = 'tr'; }
  const W = tr ? {
    pairTitle: 'Bilgisayarla eşleştir', pairHow: 'Bilgisayarda Faustian: Telefonu Eşleştir komutunu çalıştır ve QR kodunu telefonun kamerasıyla okut.',
    compare: 'Bilgisayarda aynı kodu gördüğünü kontrol et ve orada onayla.', pairing: 'Eşleştiriliyor…', connecting: 'Bağlanıyor…',
    offline: 'Bilgisayara ulaşılamıyor', offlineHow: 'Faustian açık mı, telefon erişimi açık mı? Evin dışındaysan bilgisayarda bir tünelin açık olması gerekir. Tünelin adresi değiştiyse QR kodunu yeniden okut.',
    retry: 'Yeniden dene', why: { timeout: 'cevap yok', error: 'bağlanamadı', silent: 'bağlandı, cevap vermedi' }, pageOk: 'adres açılıyor', pageBad: 'adres açılmıyor', noNet: 'telefon çevrimdışı', sec: (n) => `${n} sn`, tooBig: 'Dosya 20 MB\'tan büyük.', now: 'şimdi', min: (n) => `${n} dk`, hour: (n) => `${n} sa`, day: (n) => `${n} g`, rejected: 'Eşleştirme onaylanmadı.', badCode: 'Bu QR kodunun süresi dolmuş ya da kullanılmış. Bilgisayarda yeni bir kod aç.',
    unknown: 'Bu telefon artık bu bilgisayarda kayıtlı değil. Yeniden eşleştir.', wrongKey: 'Bu adres QR kodundaki bilgisayar değil. Bağlantı kurulmadı.',
    computers: 'Bilgisayarlar', online: 'bağlı', chats: 'Sohbetler', kids: '{0} alt ajan', agentsChats: 'Ajanların açtığı sohbetler', none: 'Açık sohbet yok.', newAgent: '+ Yeni ajan', pickAccount: 'Hangi hesap?', balanceZero: 'Bakiye {0} · ücretsiz modeller kullanılabilir', pickFolder: 'Hangi klasör?', here: 'Bu klasörde başlat',
    up: '‹ Üst klasör', projects: 'Projeler', states: { children: 'alt işler yürütülüyor', interrupted: 'yarım kaldı', limit: 'limit doldu', running: 'çalışıyor', permission: 'seni bekliyor', idle: 'hazır', starting: 'başlıyor', sleeping: 'uyuyor', error: 'hata', closed: 'kapandı' },
    autoAsk: 'Bu ajan artık sormadan dosya değiştirip komut çalıştıracak. Emin misin?', wifi: 'Wi-Fi', tunnel: 'Tünel', sent: 'Gönderildi',
    pairHowApp: 'Ana ekrandaki uygulama Safari\'den ayrı eşleşir. Bilgisayarda yeni bir QR kodu aç ve telefonun kamerasıyla okut; Safari\'de açılan sayfada "Bağlantıyı kopyala"ya dokun, sonra buraya dönüp yapıştır. (Kamerada, bağlantının yanındaki QR düğmesinden "Bağlantıyı Kopyala" da olur.)',
    pasteOr: 'ya da eşleştirme bağlantısını yapıştır', pasteHint: 'Eşleştirme bağlantısı', paste: 'Yapıştır', pasteBad: 'Bu bir eşleştirme bağlantısı değil.', pasteOpen: 'Eşleştirme bağlantısı yapıştır', cancel: 'Vazgeç', close: 'Kapat',
    homeTitle: 'Tam ekran aç', homeHow: 'Safari\'nin çubukları olmadan açmak için: Paylaş düğmesi, sonra "Ana Ekrana Ekle".', homeNote: 'Ana ekrandaki uygulama bilgisayarla ayrıca eşleşir; ilk açılışta nasıl yapılacağını söyler.',
    copyOffer: 'Ana ekrandaki uygulamayı eşleştirmek için bu bağlantıyı kopyala, uygulamayı aç ve yapıştır.', copyLink: 'Bağlantıyı kopyala', copied: 'Kopyalandı. Şimdi ana ekrandaki Faustian\'ı aç ve yapıştır.',
    chatTab: 'Sohbet', previewsTab: 'Önizlemeler', loading: 'Yükleniyor…', showDiff: 'Farkı Göster', toBottom: 'Sohbetin sonuna git', binary: 'Bu dosya metin değil; telefonda gösterilemez.', tooBig: 'Bu dosya telefon için çok büyük (en çok {0} MB).',
    limits: 'Limitler', resets: 'sıfırlanma {0}', today: 'bugün', tomorrow: 'yarın',
    win: { win5h: '5 saatlik pencere', winWeek: 'Haftalık', winWeekOpus: 'Haftalık (Opus)', winWeekSonnet: 'Haftalık (Sonnet)' }, winShort: { win5h: '5 saat', winWeek: 'haftalık' },
    notes: { signInMissing: 'Giriş yapılmamış.', signInExpired: 'Girişin süresi dolmuş; bilgisayarda yeniden giriş yap.', usageAsleep: 'Giriş anahtarı yenileniyor; gösterilen son okuma.', usageUnreadable: 'Kullanım okunamadı.', usageLimited: 'Kullanım servisi şu an istekleri sınırlıyor; gösterilen son okuma.', usageNone: 'Henüz kullanım kaydı yok.', usageNotAvailable: 'Bu araç kullanım yüzdesi bildirmiyor.', freeModelsOnly: 'Yalnızca ücretsiz modeller.', dsBalance: 'DeepSeek API bakiyesi; token başına ücretlendirilir.', dsBalanceEmpty: 'DeepSeek bakiyesi 0; ücretsiz modeller yine kullanılabilir.', dsKeyInvalid: 'DeepSeek API anahtarını kabul etmedi; bilgisayarda yeniden giriş yap.', ocKeyRejected: 'OpenCode Zen kayıtlı anahtarı kabul etmedi; bilgisayarda anahtarı kaldır ya da yeniden giriş yap.' },
    refused: { denied: 'Bu dosya telefonda hiç gösterilmez (anahtarlar, parolalar, .env, .git ve hesap klasörleri).', outside: 'Telefonda yalnızca bu sohbetin klasöründeki ya da ajanının gösterdiği dosyalar açılır.', missing: 'Dosya artık yerinde değil.', notFile: 'Bu bir dosya değil.', bad: 'Geçersiz yol.', other: 'Dosya açılamadı.' },
  } : {
    pairTitle: 'Pair with your computer', pairHow: 'On the computer, run Faustian: Pair A Phone and scan the QR code with this phone\'s camera.',
    compare: 'Check that the computer shows the same code, and approve it there.', pairing: 'Pairing…', connecting: 'Connecting…',
    offline: 'Cannot reach the computer', offlineHow: 'Is Faustian open, with phone access on? Away from home, the computer needs a tunnel. If the tunnel\'s address changed, scan the QR code again.',
    retry: 'Try again', why: { timeout: 'no answer', error: 'could not connect', silent: 'connected, then silent' }, pageOk: 'the address opens', pageBad: 'the address does not open', noNet: 'the phone is offline', sec: (n) => `${n} s`, tooBig: 'The file is larger than 20 MB.', now: 'now', min: (n) => `${n} min`, hour: (n) => `${n} h`, day: (n) => `${n} d`, rejected: 'The pairing was not approved.', badCode: 'This QR code has expired or was used. Open a new one on the computer.',
    unknown: 'This phone is no longer paired with this computer. Pair it again.', wrongKey: 'This address is not the computer in the QR code. Not connected.',
    computers: 'Computers', online: 'connected', chats: 'Chats', kids: '{0} started by its agent', agentsChats: 'Chats agents started', none: 'No open chats.', newAgent: '+ New agent', pickAccount: 'Which account?', balanceZero: 'Balance {0} · free models available', pickFolder: 'Which folder?', here: 'Start in this folder',
    up: '‹ Parent folder', projects: 'Projects', states: { children: 'sub-tasks running', interrupted: 'interrupted', limit: 'limit reached', running: 'working', permission: 'waiting for you', idle: 'ready', starting: 'starting', sleeping: 'sleeping', error: 'error', closed: 'closed' },
    autoAsk: 'This agent will change files and run commands without asking. Are you sure?', wifi: 'Wi-Fi', tunnel: 'Tunnel', sent: 'Sent',
    pairHowApp: 'The home-screen app pairs separately from Safari. Open a new QR code on the computer and scan it with the phone\'s camera; on the page that opens in Safari tap "Copy link", then come back here and paste it. (In the camera, the QR button beside the link also offers "Copy Link".)',
    pasteOr: 'or paste the pairing link', pasteHint: 'Pairing link', paste: 'Paste', pasteBad: 'This is not a pairing link.', pasteOpen: 'Paste a pairing link', cancel: 'Cancel', close: 'Close',
    homeTitle: 'Open full screen', homeHow: 'To open without Safari\'s bars: the Share button, then "Add to Home Screen".', homeNote: 'The home-screen app pairs with the computer on its own; it says how when first opened.',
    copyOffer: 'To pair the home-screen app, copy this link, open the app and paste it.', copyLink: 'Copy link', copied: 'Copied. Now open Faustian on the home screen and paste it.',
    chatTab: 'Chat', previewsTab: 'Previews', loading: 'Loading…', showDiff: 'Show Diff', toBottom: 'Go to the end of the chat', binary: 'This file is not text and cannot be shown on the phone.', tooBig: 'This file is too large for the phone ({0} MB at most).',
    limits: 'Limits', resets: 'resets {0}', today: 'today', tomorrow: 'tomorrow',
    win: { win5h: '5-hour window', winWeek: 'Weekly', winWeekOpus: 'Weekly (Opus)', winWeekSonnet: 'Weekly (Sonnet)' }, winShort: { win5h: '5 hours', winWeek: 'weekly' },
    notes: { signInMissing: 'Not signed in.', signInExpired: 'The sign-in has expired; sign in again on the computer.', usageAsleep: 'The sign-in key is being renewed; this is the last reading.', usageUnreadable: 'Usage could not be read.', usageLimited: 'The usage service is limiting requests; this is the last reading.', usageNone: 'No usage recorded yet.', usageNotAvailable: 'This tool does not report a usage percentage.', freeModelsOnly: 'Free models only.', dsBalance: 'DeepSeek API balance; billed per token.', dsBalanceEmpty: 'The DeepSeek balance is 0; free models still work.', dsKeyInvalid: 'DeepSeek did not accept the API key; sign in again on the computer.', ocKeyRejected: 'OpenCode Zen refused the saved key; remove it or sign in again on the computer.' },
    refused: { denied: 'This file is never shown on the phone (keys, passwords, .env, .git and account folders).', outside: 'The phone opens only files in this chat\'s folder, or ones its agent pointed at.', missing: 'The file is not there any more.', notFile: 'This is not a file.', bad: 'Not a valid path.', other: 'The file could not be opened.' },
  };
  /**
   * Opened from the home screen, without the browser's bars. On an iPhone such an app keeps its own
   * storage, apart from Safari's: a pairing made in Safari is not here, and a QR code scanned with
   * the camera opens Safari. So this app pairs by a pairing link that is pasted (see showPair).
   */
  const standalone = navigator.standalone === true || (window.matchMedia && window.matchMedia('(display-mode: standalone)').matches);
  /**
   * An iPhone's browser, where the page can be added to the home screen and is worth adding: only
   * the page on the web. The page a computer serves on Wi-Fi lives at that computer's address in the
   * house, so an app made of it would open to nothing anywhere else, or after the address changes.
   */
  const canInstall = navigator.standalone === false && location.protocol === 'https:';
  if (standalone) { document.documentElement.classList.add('standalone'); }
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (ch) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[ch]));
  /** A chat's state as shown: a sleeping chat (its agent stopped to free memory) says so. */
  // Once its turn is over, where its work stands (chatoutcome.js): its sub-tasks run, half way, the limit.
  const stateOf = (c) => (['children', 'interrupted', 'limit'].includes(c.outcome) && ['idle', 'failed'].includes(c.state) ? c.outcome : c.sleeping && c.state === 'idle' ? 'sleeping' : c.state);

  // ---- What the phone keeps: its key for each paired computer ----
  const load = () => { try { return JSON.parse(localStorage.getItem(STORE)) || { computers: {} }; } catch { return { computers: {} }; } };
  const save = (s) => localStorage.setItem(STORE, JSON.stringify(s));
  let store = load();

  // ---- Connection ----
  let sock = null, channel = null, computer = null, strings = null, chats = [], following = null, waiting = new Map(), nextId = 1;
  /** Parts of a large file the hub sends ahead of its reply, by request. */
  const chunks = new Map();
  /** What the computer said it can do (`features` in `ready`). */
  let features = [];
  /** The chats opened on this page, in memory (chatcache.js): opening one again shows it at once. */
  const cache = window.FaustianChatCache.create();
  /** A chat's key in the cache: the computer's too, as the same key may come from two computers. */
  const cacheKey = (key) => `${(computer && computer.fp) || ''}|${key}`;
  /** The Previews tab of the chat open (previews.js). */
  const previews = window.FaustianPhonePreviews({
    request: (m, timeout) => request(m, timeout),
    send: (m) => send(m),
    W,
    host: view,
    cwd: () => (chats.find((x) => following && x.key === following.key) || {}).cwd || '',
    show: () => showTab('previews'),
    toast: (text) => toast(text),
  });

  /** Addresses this page may open: an HTTPS page cannot reach plain HTTP ones. */
  const usable = (list) => list.filter((u) => location.protocol !== 'https:' || u.startsWith('https://'));
  const wsUrl = (u) => u.replace(/^http/, 'ws').replace(/\/$/, '') + '/ws';

  /**
   * What became of the last tries to reach a computer: shown under "cannot reach", and told to the
   * computer once it is reached again, where its log keeps them. Hosts and times only.
   */
  const TRAIL = 'faustian.trail';
  let trail = [];
  try { trail = JSON.parse(localStorage.getItem(TRAIL) || '[]'); } catch { trail = []; }
  if (!Array.isArray(trail)) { trail = []; }
  function note(url, how, ms) {
    let host = ''; try { host = new URL(url).host; } catch { /* as it is */ }
    trail.push({ at: Date.now(), host, how, ms: Math.round(ms), online: navigator.onLine !== false, seen: document.visibilityState === 'visible' });
    trail = trail.slice(-30);
    try { localStorage.setItem(TRAIL, JSON.stringify(trail)); } catch { /* no room */ }
  }
  /** Whether the address answers plain HTTPS: tells a computer that is away from a connection that will not open. */
  async function probe(url) {
    const started = Date.now();
    try {
      const r = await fetch(url.replace(/\/$/, '') + '/k', { cache: 'no-store', signal: AbortSignal.timeout(5000) });
      note(url, r.ok ? 'page-ok' : 'page-bad', Date.now() - started);
    } catch { note(url, 'page-bad', Date.now() - started); }
  }

  function open(url, timeout = 5000) {
    return new Promise((resolve) => {
      const started = Date.now();
      let s;
      try { s = new WebSocket(wsUrl(url)); } catch { note(url, 'error', 0); resolve(null); return; }
      const timer = setTimeout(() => { s.onerror = null; s.close(); note(url, 'timeout', Date.now() - started); resolve(null); }, timeout);
      s.onopen = () => { clearTimeout(timer); resolve(s); };
      s.onerror = () => { clearTimeout(timer); note(url, 'error', Date.now() - started); resolve(null); };
    });
  }

  /** The first address that answers, in order. */
  async function reach(list) {
    for (const url of usable(list)) {
      const s = await open(url);
      if (s) { return { s, url }; }
    }
    return null;
  }

  /** The next frame of a handshake. With a time limit, it gives up on a computer that stays silent. */
  function nextFrame(s, timeout = 0) {
    return new Promise((resolve) => {
      s.onmessage = (e) => { try { resolve(JSON.parse(e.data)); } catch { resolve(null); } };
      s.onclose = () => resolve(null);
      if (timeout) { setTimeout(() => resolve(null), timeout); }
    });
  }

  /** Which try to connect is the latest: an older one that is still under way gives up. */
  let attempt = 0, retry = null, pairing = false, trying = 0;
  /** One more try later, unless something connects first. */
  function again(fp, ms) { clearTimeout(retry); retry = setTimeout(() => { if (!sock && !pairing) { connect(fp); } }, ms); }

  /** The connection is given up: nothing more is heard from it, and whoever waited for an answer is told. */
  function drop() {
    const s = sock;
    sock = null; channel = null;
    if (s) { s.onclose = null; s.onmessage = null; try { s.close(); } catch { /* already closed */ } }
    const asked = [...waiting.values()];
    waiting.clear(); chunks.clear(); hideAsk();
    for (const done of asked) { done({ ok: false, error: W.offline }); }
  }

  /** Tries in a row that did not reach the computer. */
  let fails = 0;
  /**
   * A page that has been in the background for long can lose the ability to connect at all, while a
   * page loaded anew connects at once. So after three tries in a row, when the address itself still
   * answers, the page loads itself anew, once in three minutes; the open chat opens again (recall).
   */
  function freshPage() {
    const last = trail[trail.length - 1];
    if (fails < 3 || document.visibilityState !== 'visible' || !last || last.how !== 'page-ok') { return; }
    let before = 0; try { before = Number(sessionStorage.getItem('faustian.fresh')) || 0; } catch { return; }
    if (Date.now() - before < 3 * 60 * 1000) { return; }
    try { sessionStorage.setItem('faustian.fresh', String(Date.now())); } catch { return; }
    note(location.href, 'reload', 0);
    location.reload();
  }

  async function connect(fp) {
    const pc = store.computers[fp];
    if (!pc) { showPair(); return; }
    const turn = ++attempt;
    trying = Date.now();
    clearTimeout(retry);
    drop();
    status(W.connecting, 'wait');
    // A chat that is open stays on the screen while its connection comes back; anything else gives way to the wait.
    const chatOpen = () => !!(following && following.key && following.frame);
    // The list of chats stays too, dimmed, as it was last known.
    const kept = () => chatOpen() || (!following && chats.length > 0 && !!computer && computer.fp === fp);
    if (!chatOpen()) {
      if (chats.length && computer && computer.fp === fp) { showChats(); view.classList.add('stale'); }
      else { following = null; $('#back').hidden = true; screen(`<div class="center"><div class="spin"></div><p class="note">${esc(W.connecting)}</p></div>`); }
    }
    const failed = () => {
      trying = 0;
      fails++;
      if (kept()) { status(W.offline, ''); again(fp, 5000); } else { showOffline(fp); }
      const first = usable(pc.addresses || [])[0];
      try { whyHost = first ? new URL(first).host : ''; } catch { whyHost = ''; }
      if (first) { probe(first).then(() => { if (turn === attempt && !sock) { whyOffline(); freshPage(); } }); }
    };
    const got = await reach(pc.addresses || []);
    if (turn !== attempt) { if (got) { got.s.close(); } return; }
    if (!got) { failed(); return; }
    const n = C.random(16);
    got.s.send(JSON.stringify({ t: 'hello', v: 1, device: pc.device, n: C.b64(n) }));
    const hello = await nextFrame(got.s, 8000);
    if (turn !== attempt) { got.s.close(); return; }
    if (!hello || hello.t !== 'hello') {
      if (!hello) { note(got.url, 'silent', 8000); }
      got.s.onclose = null; got.s.close();
      if (hello && hello.e === 'unknown-device') { trying = 0; delete store.computers[fp]; save(store); following = null; $('#tabs').hidden = true; $('#back').hidden = true; previews.close();
        // Removed on the computer, and a QR code was just scanned: its code pairs this phone again.
        const redo = scanned && scanned.fp === fp && Date.now() < scanned.until ? scanned.params : null;
        scanned = null;
        if (redo) { pair(redo); } else { message(W.unknown); }
        return;
      }
      failed(); return;
    }
    start(got, fp, C.sessionKeys(C.x25519(C.unb64(pc.priv), C.unb64(pc.hubPub)), n, C.unb64(hello.n)));
  }

  /** From the handshake on, every frame is encrypted. */
  function start(got, fp, keys) {
    clearTimeout(retry);
    trying = 0;
    const s = got.s;
    sock = s;
    channel = C.channel(keys);
    computer = { fp, url: got.url };
    sock.onmessage = (e) => {
      let frame; try { frame = JSON.parse(e.data); } catch { return; }
      const m = channel.unwrap(frame);
      if (!m) { s.close(); return; }
      // In the order they came: a compressed message (a whole chat) is unpacked without the ones
      // after it overtaking it.
      inbox = inbox.then(async () => { if (sock === s) { onMessage(m.t === 'z' ? await unpack(m.d) : m); } }).catch(() => { if (sock === s) { s.close(); } });
    };
    s.onclose = () => { if (sock !== s) { return; } drop(); status(W.offline, ''); again(fp, 3000); };
    // The chat's strings come from the computer; saying the page's language gets them in it.
    // `page`: a chat comes as its end only, and its earlier items in pages as the chat is scrolled up to them.
    send({ t: 'auth', lang: tr ? 'tr' : 'en', z: CAN_UNPACK, tail: true, page: true });
  }

  /** The chat that was open is followed again on a new connection: the computer sends all of it, into the same frame. */
  async function followAgain() {
    const f = following;
    if (!f || !f.key || !f.frame) { return; }
    const r = await request({ t: 'follow', chat: f.key });
    if (following !== f) { return; }
    if (!r.ok) { if (sock) { leaveChat(); } return; }
    if (f.tab === 'previews') { previews.hideTab(); previews.showTab(); }
  }

  /**
   * The page is looked at again, or the network is back. A phone that was away often still holds a
   * connection that died without a word, so it is tried, and a new one is made when it does not answer.
   */
  function wake() {
    if (document.visibilityState !== 'visible' || pairing) { return; }
    const fp = (computer && computer.fp) || store.current;
    if (!fp || !store.computers[fp]) { return; }
    // A try that began before the phone went away was frozen with the page; a fresh one is left to finish.
    if (!sock) { if (!trying || Date.now() - trying > 6000) { connect(fp); } return; }
    const s = sock;
    request({ t: 'list' }, 4000).then((r) => { if (!r.ok && sock === s) { connect(fp); } });
  }
  document.addEventListener('visibilitychange', wake);
  window.addEventListener('pageshow', wake);
  window.addEventListener('online', wake);

  function send(m) { if (sock && channel) { sock.send(JSON.stringify(channel.wrap(m))); } }
  /** Whether this browser unpacks what the computer compresses (long messages come several times smaller). */
  const CAN_UNPACK = typeof DecompressionStream === 'function' && typeof Response === 'function';
  /** The messages being handled, one after another. */
  let inbox = Promise.resolve();
  /** A compressed message (`t: 'z'`): its base64 text unpacked and parsed. */
  async function unpack(d) {
    const bytes = Uint8Array.from(atob(d), (c) => c.charCodeAt(0));
    const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate'));
    return JSON.parse(await new Response(stream).text());
  }

  function request(m, timeout = 60000) {
    return new Promise((resolve) => { const id = nextId++; waiting.set(id, resolve); send({ ...m, id }); setTimeout(() => { chunks.delete(id); if (waiting.delete(id)) { resolve({ ok: false, error: 'timeout' }); } }, timeout); });
  }

  function onMessage(m) {
    switch (m.t) {
      case 'ready': {
        strings = m.strings || {};
        features = Array.isArray(m.features) ? m.features : [];
        fails = 0;
        if ((m.features || []).includes('trouble') && trail.some((t) => t.how !== 'page-ok')) { send({ t: 'trouble', log: trail }); }
        trail = []; try { localStorage.removeItem(TRAIL); } catch { /* nothing kept */ }
        const pc = store.computers[computer.fp];
        pc.name = m.computer; pc.addresses = mergeAddresses(m.addresses, pc.addresses); save(store);
        status(computer.url.startsWith('https://') ? W.tunnel : W.wifi, 'on');
        if (following && following.key && following.frame) { followAgain(); } else { $('#heading').textContent = m.computer || 'Faustian'; }
        readUsage();
        break;
      }
      case 'addresses': { const pc = store.computers[computer.fp]; pc.addresses = mergeAddresses(m.list, pc.addresses); save(store); break; }
      case 'chats': {
        chats = m.list || [];
        badge();
        const key = reopen; reopen = null;
        if (key && !following && chats.some((x) => x.key === key)) { openChat(key); break; }
        if (!following) { showChats(); } else { updateHeader(); }
        break;
      }
      case 'update': if (following && m.chat === following.key && following.frame) { following.frame.contentWindow.postMessage(m.msg, '*'); previews.update(m.msg || {}); cache.take(cacheKey(m.chat), m.msg); } break;
      case 'chunk': { if (!waiting.has(m.id)) { break; } const list = chunks.get(m.id) || []; list[m.n] = m.data; chunks.set(m.id, list); break; }
      case 'reply': {
        const done = waiting.get(m.id);
        // A file sent in chunks: its parts are put back together before the reply is given.
        if (m.data && m.data.chunks) { m.data.data = (chunks.get(m.id) || []).join(''); }
        chunks.delete(m.id);
        if (done) { waiting.delete(m.id); done(m); }
        break;
      }
      // An "Allow?" question of the computer (an agent past a usual amount, or reaching another chat).
      case 'ask': if (typeof m.id === 'string' && typeof m.text === 'string') { showAsk(m); } break;
      case 'askDone': hideAsk(m.id); break;
      case 'devFrame': previews.frame(m); break;
      case 'sims': previews.sims(m); break;
      default:
    }
  }

  /** How many chats wait for an answer: in the page's title, and on the icon of a page added to the home screen. */
  function badge() {
    const n = chats.filter((c) => c.state === 'permission').length;
    document.title = n ? `(${n}) Faustian` : 'Faustian';
    try { if (n && navigator.setAppBadge) { navigator.setAppBadge(n); } else if (navigator.clearAppBadge) { navigator.clearAppBadge(); } } catch { /* not on this browser */ }
  }

  /**
   * The chat that was open is opened again when the page starts once more within half an hour:
   * a phone often throws away a page left in the background and loads it anew.
   */
  let reopen = null;
  function remember(key) {
    if (key && computer) { store.open = { fp: computer.fp, key, at: Date.now() }; } else { delete store.open; }
    save(store);
  }
  function recall(fp) {
    const o = store.open;
    reopen = o && o.fp === fp && Date.now() - o.at < 30 * 60 * 1000 ? o.key : null;
  }

  /** How long ago, in a word. */
  function ago(at) {
    const s = Math.max(0, (Date.now() - (Number(at) || 0)) / 1000);
    if (!at || s < 60) { return at ? W.now : ''; }
    if (s < 3600) { return W.min(Math.floor(s / 60)); }
    if (s < 86400) { return W.hour(Math.floor(s / 3600)); }
    return W.day(Math.floor(s / 86400));
  }

  /** New addresses first; old ones stay as fallbacks, at most eight. */
  function mergeAddresses(fresh, old) {
    // A quick tunnel's address never comes back once the tunnel ended: when the computer names its
    // addresses, an old one of these that is not among them is gone for good.
    const gone = (u) => (fresh || []).length > 0 && /^https:\/\/[a-z0-9-]+\.trycloudflare\.com\/?$/i.test(u) && !fresh.includes(u);
    return [...new Set([...(fresh || []), ...(old || []).filter((u) => !gone(u))])].slice(0, 8);
  }

  // ---- Pairing ----
  /** The QR code last scanned for a computer this phone already knows, while its code is good. */
  let scanned = null;
  async function pair(params) {
    pairing = true;
    try { await pairWith(params); } finally { pairing = false; }
  }

  async function pairWith(params) {
    const list = (params.get('a') || '').split(',').filter(Boolean).map(decodeURIComponent);
    const code = params.get('c'), fp = params.get('h');
    history.replaceState(null, '', location.pathname); // the code is not left in the address bar
    if (!fp) { showPair(); return; }
    // Already paired with this computer: the QR code only brings new addresses.
    if (store.computers[fp]) {
      store.computers[fp].addresses = mergeAddresses(list, store.computers[fp].addresses);
      save(store);
      // Unless the computer no longer knows this phone: then the code is used after all (see connect).
      scanned = code ? { fp, params, until: Date.now() + 2 * 60 * 1000 } : null;
      connect(fp);
      return;
    }
    if (!code) { showPair(); return; }
    screen(`<div class="center"><div class="spin"></div><p class="note">${esc(W.pairing)}</p></div>`);
    status(W.pairing, 'wait');
    // The computer's key, checked against the fingerprint in the QR code.
    let hubPub = null, got = null;
    for (const url of usable(list)) {
      try {
        const r = await fetch(url.replace(/\/$/, '') + '/k', { cache: 'no-store' });
        const k = await r.json();
        const pub = C.unb64(k.pub);
        if (C.fingerprint(pub) !== fp) { message(W.wrongKey); return; }
        hubPub = pub;
        got = { s: await open(url), url };
        if (got.s) { break; }
      } catch { /* next address */ }
    }
    if (!hubPub || !got || !got.s) { showOffline(null); return; }
    const me = C.keyPair();
    const n = C.random(16);
    const shared = C.x25519(me.priv, hubPub);
    const box = C.seal(C.hkdf(shared, n, C.INFO_PAIR, 32), new Uint8Array(12), C.encode(JSON.stringify({ code, name: deviceName() })));
    got.s.send(JSON.stringify({ t: 'pair', v: 1, pub: C.b64(me.pub), n: C.b64(n), box: C.b64(box) }));
    let f = await nextFrame(got.s);
    if (f && f.t === 'pairWait') {
      screen(`<div class="center"><h2>${esc(W.pairTitle)}</h2><div class="code">${esc(C.compareCode(hubPub, me.pub))}</div><p class="note">${esc(W.compare)}</p></div>`);
      f = await nextFrame(got.s);
    }
    if (!f || f.t !== 'hello') { message(f && f.e === 'rejected' ? W.rejected : f && f.e === 'pairing-code' ? W.badCode : W.offline); return; }
    store.computers[fp] = { device: f.device, priv: C.b64(me.priv), pub: C.b64(me.pub), hubPub: C.b64(hubPub), addresses: list, name: '' };
    store.current = fp;
    save(store);
    start(got, fp, C.sessionKeys(shared, n, C.unb64(f.n)));
  }

  function deviceName() {
    const ua = navigator.userAgent;
    const kind = /iPhone/.test(ua) ? 'iPhone' : /iPad/.test(ua) ? 'iPad' : /Android/.test(ua) ? 'Android' : 'Browser';
    const browser = /CriOS|Chrome/.test(ua) ? 'Chrome' : /FxiOS|Firefox/.test(ua) ? 'Firefox' : /Safari/.test(ua) ? 'Safari' : '';
    return [kind, browser].filter(Boolean).join(' · ');
  }

  // ---- Screens ----
  function screen(html, frame) { view.className = frame ? 'frame' : ''; view.innerHTML = html; }
  /** How the connection is, as last said: beside an open chat only its dot fits, so the chat's header says the rest. */
  let linked = { text: '', kind: '' };
  function status(text, kind) {
    linked = { text: text || '', kind: kind || '' };
    const l = $('#link'); l.textContent = linked.text; l.className = `link ${linked.kind}`;
    updateHeader();
  }
  /** A screen that only says something. The home-screen app has no address bar and no reload, so there it also leads on to the pairing screen. */
  function message(text) {
    screen(`<div class="center"><p>${esc(text)}</p>${standalone ? `<button class="secondary" id="topair">${esc(W.pairTitle)}</button>` : ''}</div>`);
    status('', '');
    const b = $('#topair'); if (b) { b.onclick = () => showPair(); }
  }
  /** What a pairing link carries after its #: null when the text is not such a link. */
  function linkParams(text) {
    const s = String(text || '').trim();
    const at = s.indexOf('#');
    if (at < 0) { return null; }
    const p = new URLSearchParams(s.slice(at + 1));
    return p.get('h') && p.get('a') ? p : null;
  }
  /**
   * The pairing screen. A browser is paired by scanning the QR code, which opens this page with the
   * link. The home-screen app cannot be opened that way, so the link can be pasted too: into the
   * field, or with one touch where the phone lets a page read what was copied. `fp` is the computer
   * to go back to when this was opened over one that is paired already.
   */
  function showPair(fp) {
    status('', '');
    const canRead = !!(navigator.clipboard && navigator.clipboard.readText);
    screen(`<div class="center"><h2>${esc(W.pairTitle)}</h2><p class="note">${esc(standalone ? W.pairHowApp : W.pairHow)}</p>
      ${standalone ? '' : `<p class="note or">${esc(W.pasteOr)}</p>`}
      <div class="paste"><input id="plink" type="url" inputmode="url" autocapitalize="off" autocomplete="off" autocorrect="off" spellcheck="false" placeholder="${esc(W.pasteHint)}" aria-label="${esc(W.pasteHint)}">${canRead ? `<button class="secondary" id="ppaste">${esc(W.paste)}</button>` : ''}</div>
      <p class="warn" id="pbad"></p>${fp ? `<button class="secondary" id="pcancel">${esc(W.cancel)}</button>` : ''}</div>`);
    const input = $('#plink');
    const use = (text) => {
      const p = linkParams(text);
      if (p) { pair(p); } else { $('#pbad').textContent = String(text || '').trim() ? W.pasteBad : ''; }
    };
    // A link that is pasted is used at once; there is nothing to type here.
    input.oninput = () => use(input.value);
    if (canRead) {
      $('#ppaste').onclick = async () => {
        let text = '';
        try { text = await navigator.clipboard.readText(); } catch { input.focus(); return; }
        input.value = text;
        use(text);
      };
    }
    if (fp) { $('#pcancel').onclick = () => { pairing = false; connect(fp); }; }
  }
  /**
   * The pairing screen over a computer that is paired but not reached: the home-screen app's way to
   * take a new address (a tunnel's address changes), where a browser would scan the QR code again.
   * Tries to connect stop meanwhile, as they do during a pairing, so the screen is not taken away.
   */
  function repair(fp) {
    attempt++;
    clearTimeout(retry);
    pairing = true;
    following = null; previews.close();
    $('#tabs').hidden = true; $('#back').hidden = true; $('#sub').textContent = '';
    showPair(fp);
  }
  $('#link').onclick = () => { const fp = store.current; if (standalone && !sock && !pairing && fp && store.computers[fp]) { repair(fp); } };

  /**
   * In Safari, a QR code scanned for a computer this browser is paired with already: its code is
   * still unused, so the link can pair the home-screen app. It is offered for copying, for as long
   * as the code is good.
   */
  function offerLink(href) {
    const el = document.createElement('div');
    el.className = 'offer';
    el.innerHTML = `<p>${esc(W.copyOffer)}</p><button class="secondary" data-do="copy">${esc(W.copyLink)}</button><button class="x" data-do="close" aria-label="${esc(W.close)}">×</button>`;
    document.body.appendChild(el);
    const gone = setTimeout(() => el.remove(), 2 * 60 * 1000);
    el.querySelector('[data-do=close]').onclick = () => { clearTimeout(gone); el.remove(); };
    el.querySelector('[data-do=copy]').onclick = async () => {
      try { await navigator.clipboard.writeText(href); } catch { return; }
      el.querySelector('p').textContent = W.copied;
      el.querySelector('[data-do=copy]').remove();
    };
  }

  /** Said once, until it is closed: how to add the page to the home screen, where it opens without Safari's bars. */
  const HOME_HINT = 'faustian.home';
  function homeHint() {
    let closed = true; try { closed = !!localStorage.getItem(HOME_HINT); } catch { /* not said */ }
    if (!canInstall || closed) { return ''; }
    return `<div class="hint" id="home"><b>${esc(W.homeTitle)}</b><button class="x" id="homex" aria-label="${esc(W.close)}">×</button><p>${esc(W.homeHow)}</p><p>${esc(W.homeNote)}</p></div>`;
  }
  function showOffline(fp) {
    status(W.offline, '');
    screen(`<div class="center"><h2>${esc(W.offline)}</h2><p class="note">${esc(W.offlineHow)}</p>${fp ? `<button class="secondary" id="retry">${esc(W.retry)}</button>` : ''}${standalone ? `<button class="secondary" id="repair">${esc(W.pasteOpen)}</button>` : ''}<p class="why" id="why"></p></div>`);
    const b = $('#retry'); if (b) { b.onclick = () => connect(fp); }
    const paste = $('#repair'); if (paste) { paste.onclick = () => (fp ? repair(fp) : showPair()); }
    whyOffline();
    if (fp) { again(fp, 15000); }
  }
  /** Under "cannot reach": the last try, in a few words. */
  /** The host of the first address of the computer last tried: the one whyOffline names. */
  let whyHost = '';
  function whyOffline() {
    const box = $('#why');
    if (!box) { return; }
    const tries = trail.filter((t) => W.why[t.how]);
    // The newest address (the one a QR code just brought) is the one to name, not the last old one tried after it.
    const last = tries.filter((t) => t.host === whyHost && Date.now() - t.at <= 60000).pop() || tries[tries.length - 1];
    if (!last || Date.now() - last.at > 60000) { box.textContent = ''; return; }
    const page = trail[trail.length - 1];
    const parts = [last.host, `${W.why[last.how]} (${W.sec((last.ms / 1000).toFixed(1))})`];
    if (!last.online) { parts.push(W.noNet); } else if (page && page.at >= last.at && /^page-/.test(page.how)) { parts.push(page.how === 'page-ok' ? W.pageOk : W.pageBad); }
    box.textContent = parts.join(' · ');
  }

  const colorOf = (c) => c.color || { claude: '#d97757', codex: '#7ea7ff', gemini: '#4c8bf5', agy: '#a78bfa', grok: '#e5e5e5', opencode: '#4cc38a', deepseek: '#4d6bfe' }[c.tool] || '#888';
  // ---- More than one computer paired: which one each chat is on, and a switch between them ----

  const paired = () => Object.keys(store.computers);
  const nameOf = (fp) => (store.computers[fp] && store.computers[fp].name) || 'Faustian';
  /** The computer a chat is on, with the dot of this connection; only once another computer is paired. */
  const chipOf = () => (paired().length > 1 && computer ? `<span class="mchip"><i class="dot${sock ? ' on' : ''}"></i>${esc(nameOf(computer.fp))}</span>` : '');

  function switcher() {
    if (paired().length < 2) { return ''; }
    return `<div class="group">${esc(W.computers)}</div><div class="machines">${paired().map((fp) => `<button class="machine${computer && computer.fp === fp ? ' on' : ''}" data-fp="${esc(fp)}"><i class="dot${computer && computer.fp === fp && sock ? ' on' : ''}"></i>${esc(nameOf(fp))}</button>`).join('')}</div>`;
  }

  /** Leaves this computer and connects to another paired one. */
  function switchTo(fp) {
    if (computer && computer.fp === fp) { return; }
    attempt++;
    drop();
    chats = []; following = null; usage = null;
    store.current = fp; save(store);
    $('#heading').textContent = nameOf(fp);
    connect(fp);
  }

  // ---- The accounts' limits, under the chats: what the editor's accounts panel shows ----

  /** The last reading of the accounts and their limits on the computer connected; null before the first. */
  let usage = null;
  let usageAt = 0;
  async function readUsage() {
    const s = sock;
    if (!s) { return; }
    usageAt = Date.now();
    const r = await request({ t: 'accounts' }, 15000);
    if (sock !== s || !r.ok) { return; }
    usage = Array.isArray(r.data) ? r.data : [];
    const box = !following && $('#usage');
    if (box) { box.innerHTML = usageHtml(); }
  }
  // Read again each minute while the chats are on screen; the computer reads the services every few minutes.
  setInterval(() => { if (sock && !following && document.visibilityState === 'visible' && Date.now() - usageAt > 60000) { readUsage(); } }, 15000);

  const locale = tr ? 'tr-TR' : 'en-GB';
  /** "today 14:30", "tomorrow 09:00" or "Friday 09:00", as the accounts panel says it. */
  function resetText(ms) {
    const d = new Date(ms), now = new Date();
    const time = d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
    const days = Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()) - new Date(now.getFullYear(), now.getMonth(), now.getDate())) / 86400000);
    return `${days === 0 ? W.today : days === 1 ? W.tomorrow : d.toLocaleDateString(locale, { weekday: 'long' })} ${time}`;
  }
  const level = (p) => (p >= 80 ? 'var(--bad)' : p >= 60 ? 'var(--warn)' : 'var(--ok)');
  const windowName = (w) => (w.group ? `${w.group} · ${W.winShort[w.name] || W.win[w.name] || w.name}` : W.win[w.name] || w.name);
  /** The limits on one line, for the new-agent list: "5 hours 34% · weekly 12%". */
  const usageLine = (a) => (a.balanceEmpty ? balanceLine(a) : (a.usage || []).map((w) => `${w.group ? w.group + ' ' : ''}${W.winShort[w.name] || W.win[w.name] || w.name} ${Math.round(w.percent)}%`).join(' · '));
  /** A zero balance as information (balance.js line): "Bakiye 0,00 USD · ücretsiz modeller kullanılabilir". The account stays usable. */
  function balanceLine(a) {
    const parts = String(a.balance || a.plan || '').split('·').map((p) => p.trim()).filter((p) => /^-?\d+(?:\.\d+)?\s+[A-Z]{3}$/.test(p));
    const amount = (parts.length ? parts : ['0.00 USD']).map((p) => (tr ? p.replace('.', ',') : p)).join(' · ');
    return W.balanceZero.replace('{0}', amount);
  }

  function usageHtml() {
    // A computer whose Faustian is older sends the accounts without their limits.
    const list = (usage || []).filter((a) => Array.isArray(a.usage));
    if (!list.length) { return ''; }
    return `<div class="group">${esc(W.limits)}</div>${list.map((a) => `<div class="acct">
      <div class="ahead"><span class="dot" style="background:${esc(colorOf(a))}"></span><b>${esc(a.toolName)} · ${esc(a.label)}</b>${a.plan ? `<small>${esc(a.plan)}</small>` : ''}</div>
      ${a.usage.map((w) => `<div class="urow"><span>${esc(windowName(w))}</span><span>${Math.round(w.percent)}%${w.resetsAt ? ' · ' + esc(W.resets.replace('{0}', resetText(w.resetsAt))) : ''}</span></div><div class="bar"><i style="width:${Math.min(Math.max(w.percent, 0), 100)}%;background:${level(w.percent)}"></i></div>`).join('')}
      ${a.balanceEmpty ? `<small class="anote"><b>${esc(balanceLine(a))}</b></small>` : ''}
      ${a.note && W.notes[a.note] ? `<small class="anote">${esc(W.notes[a.note])}</small>` : ''}</div>`).join('')}`;
  }

  /** The owner's chats whose agents' chats are unfolded, and the agents' own group ('*'). */
  const unfolded = new Set();

  function showChats() {
    following = null;
    previews.close();
    $('#tabs').hidden = true;
    $('#back').hidden = true;
    $('#sub').textContent = '';
    const order = { permission: 0, running: 1, starting: 2 };
    const list = [...chats].sort((a, b) => (order[a.state] ?? 3) - (order[b.state] ?? 3) || (b.lastActivity || 0) - (a.lastActivity || 0));
    const row = (c, kid) => `<button class="chat ${esc(stateOf(c))}${kid ? ' kid' : ''}" data-key="${esc(c.key)}"><span class="dot" style="background:${esc(colorOf(c))}"></span><span class="name">${esc(c.nickname)}${c.autoApprove ? ' ⚡' : ''}</span><span class="state ${esc(stateOf(c))}">${esc(W.states[stateOf(c)] || stateOf(c))}</span><span class="when">${esc(ago(c.lastActivity))}</span><span class="what">${chipOf()}${esc([c.title, c.toolName && `${c.toolName} · ${c.accountLabel}`, c.project].filter(Boolean).join(' · '))}</span></button>`;
    // The owner's chats are the list; a chat an agent started folds under the chat its starts go back
    // to (a count, unfolded with a tap), or with the agents' chats whose starter is gone. One waiting
    // for the owner (a permission, an error) stays in the list. The user may want it flat (listFlat).
    const byKey = new Map(list.map((c) => [c.key, c]));
    const topOf = (c) => { const seen = new Set(); let at = c; while (at.startedByAgent && !seen.has(at.key)) { seen.add(at.key); const up = at.parentKey && byKey.get(at.parentKey); if (!up) { return null; } at = up; } return at; };
    const flat = list.some((c) => c.listFlat);
    const waits = (c) => c.state === 'permission' || c.state === 'error' || c.state === 'failed';
    const under = new Map();
    const lost = [];
    const tops = [];
    for (const c of list) {
      const top = flat || !c.startedByAgent ? c : topOf(c);
      if (top === c) { tops.push(c); continue; }
      if (waits(c)) { tops.push(c); }
      if (!top) { if (!waits(c)) { lost.push(c); } continue; }
      if (!under.has(top.key)) { under.set(top.key, []); }
      under.get(top.key).push(c);
    }
    const foldBtn = (id, label) => `<button class="kids${unfolded.has(id) ? ' open' : ''}" data-fold="${esc(id)}">${unfolded.has(id) ? '▾' : '▸'} ${esc(label)}</button>`;
    const rows = tops.map((c) => {
      const kids = under.get(c.key) || [];
      if (!kids.length || waits(c) && c.startedByAgent) { return row(c); }
      const rest = kids.filter((k) => !waits(k));
      return row(c) + foldBtn(c.key, W.kids.replace('{0}', kids.length)) + (unfolded.has(c.key) ? rest.map((k) => row(k, true)).join('') : '');
    }).join('') + (lost.length ? foldBtn('*', `${W.agentsChats} · ${lost.length}`) + (unfolded.has('*') ? lost.map((k) => row(k, true)).join('') : '') : '');
    screen(`<div class="pad">${homeHint()}${switcher()}<div class="group">${esc(W.chats)}</div>${rows || `<p class="note">${esc(W.none)}</p>`}<div style="height:12px"></div><button class="primary" id="new">${esc(W.newAgent)}</button><div id="usage">${usageHtml()}</div></div>`);
    view.querySelectorAll('.chat').forEach((b) => { b.onclick = () => openChat(b.dataset.key); });
    view.querySelectorAll('[data-fold]').forEach((b) => { b.onclick = () => { const id = b.dataset.fold; if (unfolded.has(id)) { unfolded.delete(id); } else { unfolded.add(id); } showChats(); }; });
    view.querySelectorAll('.machine').forEach((b) => { b.onclick = () => switchTo(b.dataset.fp); });
    $('#new').onclick = () => newAgent();
    const x = $('#homex');
    if (x) { x.onclick = () => { try { localStorage.setItem(HOME_HINT, '1'); } catch { /* said again next time */ } $('#home').remove(); }; }
  }

  /**
   * The header of the chat that is open: its name, and under it the state first, in its colour;
   * while the computer is not reached, that is said in its place. What follows (the computer when
   * there are several, the tool, the account, the project) is shown only as far as it fits whole:
   * a part that would be cut off is left out, the last one first.
   */
  function updateHeader() {
    if (!following || !following.key) { return; }
    const c = chats.find((x) => x.key === following.key);
    if (!c) { return; }
    $('#heading').textContent = c.nickname;
    const sub = $('#sub');
    const away = linked.kind !== 'on' && linked.text;
    const lead = away ? `<i class="st ${linked.kind === 'wait' ? 'wait' : 'off'}">${esc(linked.text)}</i>` : `<i class="st ${esc(stateOf(c))}">${esc(W.states[stateOf(c)] || stateOf(c))}</i>`;
    const rest = [paired().length > 1 && computer ? nameOf(computer.fp) : '', c.toolName, c.accountLabel, c.project].filter(Boolean);
    for (;;) {
      sub.innerHTML = lead + rest.map((p) => ` · ${esc(p)}`).join('');
      if (!rest.length || sub.scrollWidth <= sub.clientWidth) { break; }
      rest.pop();
    }
  }
  // Turned, or made wider: more of it may fit.
  window.addEventListener('resize', updateHeader);

  /** Chat or Previews, while a chat is open. The hidden one stays as it was, its place kept. */
  function showTab(which) {
    if (!following || !following.frame) { return; }
    $('#tabs').querySelectorAll('button').forEach((b) => { b.classList.toggle('on', b.dataset.tab === which); b.setAttribute('aria-pressed', String(b.dataset.tab === which)); });
    const before = following.tab;
    following.tab = which;
    if (which === 'previews' && before !== 'previews') { previews.showTab(); }
    if (which === 'chat' && before !== 'chat') { previews.hideTab(); }
    following.frame.hidden = which !== 'chat';
    view.querySelectorAll('iframe.previews').forEach((f) => { f.hidden = which !== 'previews'; });
    foot();
  }

  /**
   * The computer's "Allow?" questions, over whatever is on screen: the same question shows there,
   * and the first answer counts. It goes when it is answered anywhere or the computer gives up.
   */
  function showAsk(m) {
    hideAsk(m.id);
    const el = document.createElement('div');
    el.className = 'ask';
    el.dataset.ask = m.id;
    el.innerHTML = `<p>${esc(m.text)}</p><div><button data-say="no">${esc(m.deny || 'Deny')}</button><button class="pri" data-say="yes">${esc(m.allow || 'Allow')}</button></div>`;
    el.querySelectorAll('button').forEach((b) => { b.onclick = () => { send({ t: 'askAnswer', id: m.id, allow: b.dataset.say === 'yes' }); el.remove(); }; });
    document.body.appendChild(el);
  }
  function hideAsk(id) { document.querySelectorAll('.ask').forEach((el) => { if (id === undefined || el.dataset.ask === id) { el.remove(); } }); }

  function toast(text) {
    const el = document.createElement('div');
    el.className = 'toast';
    el.textContent = text;
    document.body.appendChild(el);
    setTimeout(() => el.remove(), 3500);
  }

  /** The two views of an open chat, as pictures: a speech bubble, and a page with a part of it marked. */
  const ICON = {
    chat: '<svg viewBox="0 0 20 20" width="19" height="19" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4.5 3.5h11a2 2 0 0 1 2 2v6.5a2 2 0 0 1-2 2H9.2l-3.9 3v-3h-.8a2 2 0 0 1-2-2V5.5a2 2 0 0 1 2-2z"/></svg>',
    previews: '<svg viewBox="0 0 20 20" width="19" height="19" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.8" y="3.5" width="14.4" height="13" rx="2"/><path d="M2.8 7.5h14.4M8 7.5v9"/></svg>',
  };
  function openChat(key) {
    if (following) { send({ t: 'unfollow', chat: following.key }); }
    previews.close();
    previews.open(key);
    following = { key, frame: null, meta: null, tab: 'chat' };
    remember(key);
    step();
    const tabs = $('#tabs');
    // The switch sits in the header, so it is two small pictures; their names are for a screen reader.
    tabs.innerHTML = `<button data-tab="chat" class="on" aria-pressed="true" aria-label="${esc(W.chatTab)}" title="${esc(W.chatTab)}">${ICON.chat}</button><button data-tab="previews" aria-pressed="false" aria-label="${esc(W.previewsTab)}" title="${esc(W.previewsTab)}">${ICON.previews}</button>`;
    tabs.hidden = false;
    tabs.querySelectorAll('button').forEach((b) => { b.onclick = () => showTab(b.dataset.tab); });
    $('#back').hidden = false;
    updateHeader();
    // The editor's chat screen, in a frame of this page (same origin, so the same strict rules apply).
    const frame = document.createElement('iframe');
    frame.srcdoc = `<!DOCTYPE html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><link rel="stylesheet" href="chat/steps.css"><link rel="stylesheet" href="chat/chat.css"><link rel="stylesheet" href="frame.css"></head><body><div id="log"></div><div id="dock"><div id="queue"></div><div id="composer"><textarea id="input" rows="1"></textarea><div id="bar"></div></div></div><div id="menu" hidden></div><script src="frame.js"></script><script src="chat/md.js"></script><script src="chat/steps.js"></script><script src="chat/chat.js"></script></body></html>`;
    screen('', true);
    view.appendChild(frame);
    following.frame = frame;
    frame.onload = () => {
      foot();
      // A chat opened before on this page is shown as it was at once; what the computer sends goes on top.
      const kept = cache.update(cacheKey(key));
      if (kept) { frame.contentWindow.postMessage(kept, '*'); previews.update(kept); }
      request({ t: 'follow', chat: key });
    };
  }

  /** A page of the open chat's earlier items, to the chat screen (chat.js); `ok: false` when it did not come. */
  async function loadEarlier(msg) {
    const f = following;
    if (!f || !f.key || !f.frame) { return; }
    const r = features.includes('earlier') ? await request({ t: 'earlier', chat: f.key, before: String(msg.before || ''), n: Number(msg.n) || 0 }) : { ok: false };
    if (following !== f || !f.frame) { return; }
    const items = r.ok && r.data && Array.isArray(r.data.items) ? r.data.items : [];
    if (items.length) { cache.take(cacheKey(f.key), { items }); previews.update({ items }); }
    f.frame.contentWindow.postMessage({ type: 'earlier', ok: !!r.ok, items, before: r.ok && r.data ? r.data.before : undefined }, '*');
  }

  /** What the chat screen asks for: some things are done here on the phone, the rest goes to the computer. */
  window.addEventListener('message', async (e) => {
    if (following && e.data && e.data.faustianPreview && previews.owns(e.source)) { previews.fromFrame(e.data.msg || {}); return; }
    if (!following || !following.frame || e.source !== following.frame.contentWindow || !e.data || !e.data.faustianChat) { return; }
    const msg = e.data.msg || {};
    const c = chats.find((x) => x.key === following.key) || {};
    // Files, diffs and subagents open in the Previews tab, read only.
    if (msg.type === 'openFile') { if (typeof msg.path === 'string' && msg.path) { previews.openFile(msg.path, msg.line); } return; }
    if (msg.type === 'openDiff') { previews.openDiff(msg.item, msg.index); return; }
    if (msg.type === 'showSubagent') { previews.showSub(msg.item); return; }
    // What only the editor's own tab keeps (where it was scrolled, its draft, how long drawing took) stays on the phone.
    if (msg.type === 'ready' || msg.type === 'view' || msg.type === 'rendered') { return; }
    // The chat was scrolled up to items it does not have yet: the next page of them, from the computer.
    if (msg.type === 'earlier') { loadEarlier(msg); return; }
    if (msg.type === 'copy') { try { await navigator.clipboard.writeText(String(msg.text || '')); } catch { /* not allowed here */ } return; }
    // Moving a chat to another account and dropping files are the computer's.
    if (msg.type === 'handover' || msg.type === 'dropFile' || msg.type === 'dropFailed') { return; }
    if (msg.type === 'attach') { $('#file').click(); return; }
    if (msg.type === 'openLink') { window.open(msg.url, '_blank', 'noopener'); return; }
    if (msg.type === 'autoApprove' && !c.autoApprove && !confirm(W.autoAsk)) { return; }
    if (msg.type === 'option' && isAutomatic(msg) && !confirm(W.autoAsk)) { return; }
    const r = await request({ t: 'post', chat: following.key, msg });
    if (!r.ok && r.error) { toast(r.error); }
  });

  /** A mode in which the agent acts without asking, by the names the tools give them. */
  function isAutomatic(msg) {
    const c = chats.find((x) => x.key === (following && following.key)) || {};
    const opt = (c.options || []).find((o) => o.id === msg.id);
    // `mode` as a word of the id (`mode`, `session_mode`), not inside `model`.
    if (!opt || !(opt.category === 'mode' || /(^|[^a-z])mode($|[^a-z])|approval|permission/i.test(opt.id))) { return false; }
    const choice = (opt.choices || []).find((x) => x.value === msg.value) || { value: msg.value, name: '' };
    return /bypass|yolo|full|auto|accept|dont.?ask|never|danger/i.test(`${choice.value} ${choice.name}`);
  }

  $('#file').onchange = async () => {
    const file = $('#file').files[0];
    $('#file').value = '';
    if (!file || !following) { return; }
    if (file.size > 20 * 1024 * 1024) { toast(W.tooBig); return; }
    const data = await new Promise((resolve) => { const r = new FileReader(); r.onload = () => resolve(String(r.result).replace(/^data:[^,]*,/, '')); r.readAsDataURL(file); });
    const r = await request({ t: 'upload', chat: following.key, name: file.name || 'photo.jpg', mime: file.type, data });
    if (r.ok && r.data && r.data.insert && following.frame) { following.frame.contentWindow.postMessage({ type: 'insert', text: r.data.insert }, '*'); }
    else if (r.error) { toast(r.error); }
  };

  async function newAgent() {
    const accounts = await request({ t: 'accounts' });
    if (!accounts.ok) { toast(accounts.error || W.offline); return; }
    $('#back').hidden = false;
    following = { key: null, frame: null };
    step();
    $('#heading').textContent = W.pickAccount;
    $('#sub').textContent = '';
    screen(`<div class="pad">${(accounts.data || []).map((a, i) => `<button class="row" data-i="${i}">${esc(a.toolName)} · ${esc(a.label)}<small>${esc(usageLine(a))}</small></button>`).join('')}</div>`);
    view.querySelectorAll('.row').forEach((b) => { b.onclick = () => pickFolder(accounts.data[Number(b.dataset.i)], null); });
  }

  async function pickFolder(account, at) {
    const r = await request({ t: 'folders', path: at });
    if (!r.ok) { toast(r.error || W.offline); return; }
    const d = r.data;
    $('#heading').textContent = W.pickFolder;
    $('#sub').textContent = d.display || d.path || '';
    const projects = !at && d.projects && d.projects.length ? `<div class="group">${esc(W.projects)}</div>${d.projects.map((p) => `<button class="row" data-go="${esc(p.path)}" data-start="1">${esc(p.name)}<small>${esc(p.display || p.path)}</small></button>`).join('')}<div class="group">${esc(d.display || d.path)}</div>` : '';
    screen(`<div class="pad">${projects}${d.parent ? `<button class="row" data-go="${esc(d.parent)}">${esc(W.up)}</button>` : ''}${(d.folders || []).map((f) => `<button class="row" data-go="${esc(f.path)}">📁 ${esc(f.name)}</button>`).join('')}<div style="height:12px"></div><button class="primary" id="here">${esc(W.here)}</button></div>`);
    view.querySelectorAll('[data-go]').forEach((b) => { b.onclick = () => (b.dataset.start ? startIn(account, b.dataset.go) : pickFolder(account, b.dataset.go)); });
    $('#here').onclick = () => startIn(account, d.path);
  }

  async function startIn(account, folder) {
    const r = await request({ t: 'start', account: account.id, folder });
    if (!r.ok) { toast(r.error || W.offline); return; }
    setTimeout(() => openChat(r.data.key), 300);
  }

  function leaveChat() { if (following && following.key) { send({ t: 'unfollow', chat: following.key }); } remember(null); $('#heading').textContent = (store.computers[computer && computer.fp] || {}).name || 'Faustian'; showChats(); }
  /** A screen past the list is a step in the browser's history: going back, by the phone's own button or swipe too, leads to the list. */
  function step() { if (!(history.state && history.state.inner)) { history.pushState({ inner: true }, ''); } }
  $('#back').onclick = () => { if (history.state && history.state.inner) { history.back(); } else { leaveChat(); } };
  window.addEventListener('popstate', () => { if (following) { leaveChat(); } });

  // The chat frame asks the page for the computer's strings before chat.js starts. A diff opens
  // on the phone, not in an editor, so its link says so; the button to the end of the chat is the
  // phone's own (frame.js), and so is its name.
  window.FaustianPhone = { strings: () => ({ ...(strings || {}), openDiff: (strings && strings.phoneShowDiff) || W.showDiff, phoneToBottom: W.toBottom }) };

  // ---- The keyboard ----
  // iOS does not make the page smaller for the keyboard: it slides the whole page up, the header out
  // of sight, and the box can end up behind the keys. So the page is given the height that is really
  // seen and kept at the top; and while the keyboard is up, the line under the chat's name and
  // the composer's chips are hidden (body.typing, and the same on the chat's frame), so more of the
  // chat stays in view. The switch between chat and previews costs no row, so it stays.
  /**
   * The bottom edge of a phone without a home button belongs to the bar that is swiped up. The
   * chat's frame leaves that room itself where the phone tells a frame how much it is; where it
   * does not, the page leaves it around the frame. Not while the keyboard is up: it covers that edge.
   */
  const edge = document.createElement('div');
  edge.style.cssText = 'position:fixed;left:0;bottom:0;width:0;height:env(safe-area-inset-bottom);visibility:hidden;pointer-events:none';
  document.body.appendChild(edge);
  function foot() {
    const shown = [...view.querySelectorAll('iframe')].find((f) => !f.hidden);
    let need = view.classList.contains('frame') && shown && !document.body.classList.contains('typing') ? edge.offsetHeight : 0;
    if (need) {
      try { need -= parseFloat(getComputedStyle(shown.contentDocument.body).paddingBottom) || 0; } catch { /* a frame not loaded yet */ }
    }
    view.style.paddingBottom = need > 0 ? `${need}px` : '';
  }
  const seen = window.visualViewport;
  if (seen) {
    let full = 0, wide = 0;
    const fit = () => {
      if (seen.width !== wide) { wide = seen.width; full = 0; } // turned: measure anew
      full = Math.max(full, seen.height);
      const typing = full - seen.height > 150;
      document.body.style.height = `${Math.round(seen.height)}px`;
      document.body.classList.toggle('typing', typing);
      const inner = following && following.frame && following.frame.contentDocument;
      if (inner && inner.documentElement) { inner.documentElement.classList.toggle('typing', typing); }
      foot();
      if (window.scrollY || seen.offsetTop) { window.scrollTo(0, 0); }
    };
    seen.addEventListener('resize', fit);
    seen.addEventListener('scroll', fit);
    fit();
  }

  // ---- Start ----
  const params = new URLSearchParams(location.hash.slice(1));
  if (params.get('h')) {
    // Kept before the pairing takes the code out of the address bar.
    const href = location.href;
    if (canInstall && params.get('c') && store.computers[params.get('h')] && navigator.clipboard && navigator.clipboard.writeText) { offerLink(href); }
    pair(params);
  }
  else if (store.current && store.computers[store.current]) { recall(store.current); connect(store.current); }
  else { const first = Object.keys(store.computers)[0]; if (first) { store.current = first; recall(first); connect(first); } else { showPair(); } }
})();
