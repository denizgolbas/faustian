"use strict";
// The shell page in English. v2's shell (its copy in assets/v2: shell.js, areas/ajanlar.js)
// writes its words in Turkish in its code, with no table to look them up in; this script puts
// the English in their place as they are drawn, when the page's language is English
// (`<html lang>`, given before this runs: focus.rs `shell_start_js`). It changes what is shown
// only: text, and the title, placeholder and aria-label attributes. A text is changed when it is
// one of `WORDS` as a whole (spaces around it kept), or fits one of `SHAPES` (words with
// numbers, names or times in them). Anything else is left as v2 wrote it.
//
// It is the first script of the page to watch it, so the app's other scripts (a11y.js names
// things by their text) read the English. The app's own scripts on this page have their own
// words in both languages and need none of this.
(() => {
  const english = () => (document.documentElement.lang || "tr").toLowerCase().startsWith("en");

  // v2's words, as a whole text, and their English.
  const WORDS = new Map([
    // The list's column.
    ["+ Yeni ajan", "+ New agent"],
    ["Yeni ajan", "New agent"],
    ["Açık sohbet yok.", "No open chats."],
    ["Açık sohbet yok", "No open chats"],
    ["Bir ajan başlat; sohbeti burada açılır.", "Start an agent; its chat opens here."],
    ["Henüz ajan yok", "No agents yet"],
    ["Önde açık bir sohbet yok", "No chat is open in front"],
    ["Bir işi anlat; Faustian uygun hesabı, modeli ve çalışma yerini seçer. Seçtiklerini burada görür, istersen değiştirirsin.",
      "Describe a task; Faustian picks a suitable account, model and workspace. You see what it picked here and can change it."],
    ["Ajana iş ver", "Give an agent a task"],
    ["Henüz sohbet yok. ⌘N ile ilk ajanı başlat.", "No chats yet. Start your first agent with ⌘N."],
    ["Henüz sohbet yok. Ctrl+N ile ilk ajanı başlat.", "No chats yet. Start your first agent with Ctrl+N."],
    ["Sohbetlerde ara", "Search chats"],
    ["Geçmiş ve istatistik", "History and statistics"],
    // The rail: its places (design/shell.js's English), its foot (each account's use, the hub).
    ["Bekleyenler", "Waiting on you"],
    ["Ajanlar", "Agents"],
    ["İnceleme", "Review"],
    ["Projeler", "Projects"],
    ["Geçmiş", "History"],
    ["Hesapların kullanımı", "The accounts' use"],
    ["5 saatlik pencere", "5-hour window"],
    ["Bu hafta", "This week"],
    ["Kullanımı henüz söylenmedi", "Its use is not said yet"],
    ["hub hazır", "hub ready"],
    ["hub bağlanıyor…", "hub connecting…"],
    ["hub bağlantısı koptu", "hub connection lost"],
    ["Aramaya uyan sohbet yok.", "No chat fits the search."],
    ["Uyan sohbet yok.", "No chat fits."],
    ["Bugün", "Today"],
    ["Dün", "Yesterday"],
    ["Daha önce", "Earlier"],
    ["Diğer", "Other"],
    ["Ajanların açtığı sohbetler", "Chats agents opened"],
    ["Henüz mesaj yok", "No message yet"],
    ["şimdi", "now"],
    ["✓ Bitti", "✓ Done"],
    ["Bitti", "Done"],
    ["Başlıyor", "Starting"],
    ["Başlıyor…", "Starting…"],
    ["Çalışıyor", "Running"],
    ["Düşünüyor", "Thinking"],
    ["Yarım kaldı", "Interrupted"],
    ["Devam et", "Continue"],
    ["Mesajını bekliyor", "Waiting for your message"],
    // The chat's head (its badge and its stop button, #669).
    ["İzin istiyor", "Asks for permission"],
    ["Soru soruyor", "Asks a question"],
    ["Alt işler yürütülüyor", "Helpers at work"],
    ["Durdur", "Stop"],
    ["Hata ile bitti", "Ended with an error"],
    ["Durduruldu", "Stopped"],
    ["Boşta", "Idle"],
    ["Başlamadı", "Not started"],
    ["Adsız sohbet", "Untitled chat"],
    // A row's menu.
    ["Takip et", "Follow"],
    ["Takibi bırak", "Unfollow"],
    ["Önemli olarak işaretle", "Mark Important"],
    ["Önemli işaretini kaldır", "Not Important"],
    ["Sohbeti kapat", "Close Chat"],
    ["Önemli", "Important"],
    // The chat's header and its column.
    ["Devret", "Hand over"],
    ["Sohbet açılıyor…", "Opening the chat…"],
    ["Başka hesapla", "With another account"],
    ["Başka hesapla devam et ▾", "Go on with another account ▾"],
    ["Durdur ve kapat", "Stop and close"],
    // The context panel.
    ["Değişiklikler", "Changes"],
    ["Alt ajanlar", "Subagents"],
    ["Değişen dosyalar", "Changed files"],
    ["Bu sohbette değişen dosya yok.", "No file changed in this chat."],
    ["Henüz değişen dosya yok.", "No file changed yet."],
    ["Bu sohbette alt ajan çalışmadı.", "No subagent ran in this chat."],
    ["Alt ajan", "Subagent"],
    ["Kodda aç", "Open in code"],
    ["Dosya artık yok.", "The file is not there any more."],
    // The new agent dialog.
    ["Kapat", "Close"],
    ["Kapat (Esc)", "Close (Esc)"],
    ["Proje", "Project"],
    ["Görev", "Task"],
    ["⌘↵ başlatır.", "⌘↵ starts."],
    ["Ctrl+↵ başlatır.", "Ctrl+↵ starts."],
    ["Araç", "Tool"],
    ["Hesap", "Account"],
    ["Efor", "Effort"],
    ["Kip", "Mode"],
    ["Çalıştığı yer", "Runs"],
    ["Bu bilgisayarda", "On this computer"],
    ["otomatik", "auto"],
    ["Otomatik: seçilen hesabın aracı", "Automatic: the picked account's tool"],
    ["seçilen hesabın aracı", "the picked account's tool"],
    ["en uygun hesap", "the best-suited account"],
    ["Otomatik: en çok boş limiti olan", "Automatic: the most limit left"],
    ["Otomatik: oturumu açık ilk hesap", "Automatic: the first signed-in account"],
    ["Hesap yok", "No account"],
    ["Henüz hesap yok — ekle.", "No account yet — add one."],
    ["Hesaplar’ı aç", "Open Accounts"],
    ["hesabın varsayılanı", "account default"],
    ["ücretsiz", "free"],
    ["Varsayılan", "Default"],
    ["Efor, bu araçla bir ajan açılınca burada seçilebilir.", "The effort can be picked here once an agent of this tool has run."],
    ["Worktree", "Worktree"],
    ["varsayılan", "default"],
    ["Aynı klasör", "Same folder"],
    ["Var olan worktree", "Existing worktree"],
    ["→ aynı klasör (bu klasörde açık sohbet yok)", "→ same folder (no open chat in this folder)"],
    ["kaydedilmemiş iş var", "uncommitted work"],
    ["kaydedilmemiş iş yok", "no uncommitted work"],
    ["Kullanılacak:", "Will use:"],
    ["bu bilgisayar", "this computer"],
    ["yeni worktree", "new worktree"],
    ["ev klasörü", "home folder"],
    ["İptal", "Cancel"],
    ["+ Dosya ya da görsel ekle", "+ Add a file or an image"],
    ["Şuradan devam:", "Go on from:"],
    ["Yeni sohbet", "New chat"],
    ["EN BOŞ", "MOST FREE"],
    ["varsayılan model", "default model"],
    ["Varsayılan model", "Default model"],
    ["Modeller, bu araçla bir ajan açılınca burada seçilebilir.", "The models can be picked here once an agent of this tool has run."],
    ["Klasör seç…", "Choose a folder…"],
    ["Ev klasörü", "Home folder"],
    ["proje dışı", "outside a project"],
    ["Bilgisayar", "Computer"],
    ["Diğer bilgisayarda hesap ve klasör orada sorulur.", "On another computer, the account and the folder are asked there."],
    ["Yeni worktree", "New worktree"],
    ["Her şeyi sor", "Ask every time"],
    ["Düzenlemeleri onayla", "Approve edits"],
    ["Önce plan", "Plan first"],
    ["Otomatik", "Automatic"],
    ["Ekip", "Team"],
    ["Açıkken bu ajan ekipteki bütün ajanlarla sormadan, aynı işteymiş gibi konuşur. Kapalıyken yalnız aynı klasördeki ajanlarla, kendi başlattıklarıyla ve onu başlatanla konuşur; ötekiler için Ayarlar'daki seçim geçer.", "When on, this agent talks with every agent on the team without asking, as if on the same work. When off, it talks only with the agents in its folder, the ones it started and the one that started it; for the others, the choice in Settings applies."],
    ["· ajanlar arası araç ayarlarda kapalı", "· the tool between agents is off in the settings"],
    ["Ajana ne yapacağını yaz…", "Write what the agent should do…"],
    ["Vazgeç", "Cancel"],
    ["Başlat", "Start"],
    ["Giriş yap", "Sign in"],
    ["Oturum kapalı", "Signed out"],
    ["Oturum kapalı · süresi doldu", "Signed out · expired"],
    ["Limit doldu", "Limit reached"],
    ["Okunuyor…", "Reading…"],
    ["Bu hesabın oturumu kapalı.", "This account is signed out."],
    ["Bu hesapta oturum görünmüyor; anahtarı varsa ajan yine başlar.", "No sign-in shows for this account; with a key it starts anyway."],
    ["Bu hesabın oturumu kapalı: önce giriş yap.", "This account is signed out: sign in first."],
    ["İş olarak kaydet", "Save as a job"],
    ["Bakiye 0 · ücretsiz modeller kullanılabilir", "Balance 0 · free models can be used"],
    ["Komutu kopyala", "Copy the command"],
    ["Kopyala", "Copy"],
    ["Kopyalandı", "Copied"],
    ["Yeniden denetle", "Check again"],
    // The accounts view (accounts.js): its cards, "Hesap ekle", "Kaldır".
    ["Hesaplar", "Accounts"],
    ["Giriş yapılmış", "Signed in"],
    ["Okunmadı", "Not read"],
    ["Giriş bilinmiyor", "Sign-in unknown"],
    ["Hesap eklendi.", "Account added."],
    ["\"Giriş yap\" altta bir terminal açar ve giriş komutunu orada çalıştırır; Claude giriş ekranını açar.",
      "\"Sign in\" opens a terminal below and runs the sign-in command there; Claude opens its sign-in screen."],
    ["Ya da kendi terminalinde şunu çalıştır, girişi tamamlayınca buraya dön:",
      "Or run this in a terminal of your own and come back here once signed in:"],
    ["Oturumu kapalı; giriş komutu alınamadı.", "Signed out; the sign-in command could not be had."],
    ["5 saatlik", "5-hour"],
    ["Haftalık", "Weekly"],
    ["bilinmiyor", "unknown"],
    ["Kullanımı henüz söylenmedi: bu hesapla bir tur bitince görünür.",
      "Its use is not said yet: it shows once a turn with this account is over."],
    ["Hesap ekle", "Add an account"],
    ["Hesabın adı", "The account's name"],
    ["Örneğin İş", "For example Work"],
    ["Kendi klasörüyle yeni bir Claude hesabı açılır; girişi bir terminalde yaparsın.",
      "A new Claude account with a folder of its own is made; you sign in in a terminal."],
    ["Ekle", "Add"],
    ["Ekleniyor…", "Adding…"],
    ["Kaldır", "Remove"],
    ["Kaldırılıyor…", "Removing…"],
    // The history view.
    ["Kaldığı yerden devam et", "Go on where it left off"],
    ["Sohbete git", "Go to the chat"],
    ["Sohbetlere dön", "Back to the chats"],
    ["Henüz eski sohbet yok.", "No earlier chat yet."],
    ["Eski sohbetlerde ara", "Search earlier chats"],
    ["Eski sohbetlerde ara…", "Search earlier chats…"],
    ["Bir sohbet seç.", "Pick a chat."],
    ["Bir sohbet seç", "Pick a chat"],
    ["Soldaki listeden bir sohbet seçince ilk mesajı, hesabı ve klasörü burada görünür; oradan kaldığı yerden devam edersin.",
      "Pick a chat in the list on the left to see its first message, account and folder here; from there you go on where it left off."],
    ["Bu bilgisayar", "This computer"],
    ["Bugün kayıtlı tur yok", "No turn logged today"],
    ["Bir ajan turunu bitirince harcadığı token burada günlere ve hesaplara göre görünür; dönem, soldaki listeyi de süzer.",
      "Once an agent finishes a turn, the tokens it spent show here by day and account; the period filters the list on the left too."],
    ["harcama", "spent"],
    ["token", "tokens"],
    ["biten tur", "turns finished"],
    ["Günlük token, hesaba göre", "Tokens per day, by account"],
    ["Günlük harcama, hesaba göre", "Spending per day, by account"],
    ["Bugünkü token, hesaba göre", "Today's tokens, by account"],
    ["Bugünkü harcama, hesaba göre", "Today's spending, by account"],
    ["Bu dönemde kayıtlı tur yok.", "No turn logged in this period."],
    ["Bu dönemde sohbet yok.", "No chats in this period."],
    ["Turlar token bildirmedi.", "The turns said no tokens."],
    ["Turlar harcama bildirmedi.", "The turns said no spending."],
    ["Henüz eski sohbet yok", "No earlier chat yet"],
    ["Kapattığın sohbetler burada kalır; birini seçip kaldığı yerden devam edersin.",
      "The chats you close stay here; pick one to go on where it left off."],
  ]);

  // Words with something in them that changes, and their English.
  const DAYS = { Pzt: "Mon", Sal: "Tue", Çar: "Wed", Per: "Thu", Cum: "Fri", Cmt: "Sat", Paz: "Sun" };
  const WHAT = { "Claude Code": "Claude Code", "Node.js": "Node.js", bağdaştırıcı: "adapter" };
  const SHAPES = [
    [/^Çalışıyor · (\d+)$/, (m) => `Running · ${m[1]}`],
    [/^Seni bekliyor · (\d+)$/, (m) => `Waiting for you · ${m[1]}`],
    [/^(\d+) dk$/, (m) => `${m[1]} min`],
    [/^(\d+) sa$/, (m) => `${m[1]} h`],
    [/^(\d+) (dk|sa) önce$/, (m) => `${m[1]} ${m[2] === "dk" ? "min" : "h"} ago`],
    [/^(\d+) alt ajan$/, (m) => `${m[1]} subagent${m[1] === "1" ? "" : "s"}`],
    [/^(\d+) araç$/, (m) => `${m[1]} tool${m[1] === "1" ? "" : "s"}`],
    [/^(\d+) çalışıyor$/, (m) => `${m[1]} working`],
    [/^(\d+) seni bekliyor$/, (m) => `${m[1]} waiting for you`],
    [/^(\d+) ajan çalışıyor$/, (m) => `${m[1]} agent${m[1] === "1" ? "" : "s"} working`],
    [/^Boşta · son okuma (\d\d:\d\d)$/, (m) => `Idle · last read ${m[1]}`],
    [/^(\d+) ajan çalışıyor · son okuma (\d\d:\d\d)$/, (m) => `${m[1]} agent${m[1] === "1" ? "" : "s"} working · last read ${m[2]}`],
    [/^son okuma (\d\d:\d\d)$/, (m) => `last read ${m[1]}`],
    [/^Kurulum gerekli · (.+)$/, (m) => `Setup needed · ${WHAT[m[1]] || m[1]}`],
    [/^↳ (.+) başlattı$/, (m) => `↳ started by ${m[1]}`],
    [/^Alt işler yürütülüyor · (\d+)$/, (m) => `Helpers at work · ${m[1]}`],
    [/^ve (\d+) dosya daha$/, (m) => `and ${m[1]} more file${m[1] === "1" ? "" : "s"}`],
    [/^(.+) · ücretsiz$/, (m) => `${m[1]} · free`],
    [/^(Pzt|Sal|Çar|Per|Cum|Cmt|Paz) (\d\d:\d\d)$/, (m) => `${DAYS[m[1]]} ${m[2]}`],
    // The history's figures: its empty state, the tiles' lines, the chart's days.
    [/^Son (\d+) günde kayıtlı tur yok$/, (m) => `No turn logged in the last ${m[1]} days`],
    // The history search's quote of where a chat was found: the owner's words or the agent's.
    [/^Sen: ([\s\S]+)$/, (m) => `You: ${m[1]}`],
    [/^Ajan: ([\s\S]+)$/, (m) => `Agent: ${m[1]}`],
    [/^(\d+) sohbette$/, (m) => `in ${m[1]} chat${m[1] === "1" ? "" : "s"}`],
    [/^(\d+) turda$/, (m) => `in ${m[1]} turn${m[1] === "1" ? "" : "s"}`],
    [/^· (\$|token) · bugün (\d\d:\d\d)'e kadar$/, (m) => `· ${m[1] === "$" ? "$" : "tokens"} · today until ${m[2]}`],
    [/^(Pzt|Sal|Çar|Per|Cum|Cmt|Paz)$/, (m) => DAYS[m[1]]],
    // The new agent dialog.
    [/^şu an → (.+)$/, (m) => `now → ${m[1]}`],
    [/^(.+) için varsayılan$/, (m) => `default for ${m[1]}`],
    [/^Limit doldu · (Pzt|Sal|Çar|Per|Cum|Cmt|Paz) (\d\d:\d\d)'de açılır$/, (m) => `Limit reached · opens ${DAYS[m[1]]} ${m[2]}`],
    [/^→ yeni worktree \(bu klasörde (\d+) açık sohbet var\)$/, (m) => `→ new worktree (${m[1]} open chat${m[1] === "1" ? "" : "s"} in this folder)`],
    [/^(.+)'den yeni dal; adını Faustian verir$/, (m) => `a new branch from ${m[1]}; Faustian names it`],
    [/^(\d+) worktree var$/, (m) => `${m[1]} worktree${m[1] === "1" ? "" : "s"}`],
    [/^(\d+) commit yalnız bu dalda$/, (m) => `${m[1]} commit${m[1] === "1" ? "" : "s"} only on this branch`],
    [/^(\d+) sohbet$/, (m) => `${m[1]} chat${m[1] === "1" ? "" : "s"}`],
    // The accounts view: its head, a card's tool, sign-in and use, and "Kaldır".
    [/^(\d+) hesap$/, (m) => `${m[1]} account${m[1] === "1" ? "" : "s"}`],
    [/^(\d+) hesap · (\d+) oturumu kapalı$/, (m) => `${m[1]} account${m[1] === "1" ? "" : "s"} · ${m[2]} signed out`],
    [/^%(\d+)$/, (m) => `${m[1]}%`],
    [/^(.+) · (5 saatlik|haftalık)$/, (m) => `${m[1]} · ${m[2] === "haftalık" ? "weekly" : "5-hour"}`],
    [/^"Giriş yap" altta bir terminal açar ve giriş komutunu orada çalıştırır; Claude açılınca (.+) yaz\.$/,
      (m) => `"Sign in" opens a terminal below and runs the sign-in command there; once Claude opens, type ${m[1]}.`],
    [/^"Giriş yap" altta bir terminal açar ve (.+) giriş komutunu orada çalıştırır\.$/,
      (m) => `"Sign in" opens a terminal below and runs the ${m[1]} sign-in command there.`],
    [/^Girişi (.+) kendi tutar; Faustian göremez\. Giriş yapmadıysan:$/,
      (m) => `${m[1]} keeps its sign-in itself; Faustian cannot see it. If you have not signed in:`],
    [/^(.+) hesaplarının kullanımı henüz okunmuyor\.$/, (m) => `The use of ${m[1]} accounts is not read yet.`],
    [/^(.+) hesabını kaldır$/, (m) => `Remove the account ${m[1]}`],
    [/^(.+) kaldırılsın mı\? Klasörü \(girişi ve bu hesabın sohbet dökümleri\) Faustian'ın veri klasöründeki çöp kutusuna taşınır; oradan geri alınabilir\.$/,
      (m) => `Remove ${m[1]}? Its folder (its sign-in and this account's chat transcripts) goes to the trash in Faustian's data folder; it can be put back from there.`],
    [/^(.+) kaldırıldı\. Klasörü Faustian'ın veri klasöründe (.+) altında; oradan geri alabilirsin\.$/,
      (m) => `${m[1]} was removed. Its folder is under ${m[2]} in Faustian's data folder; you can put it back from there.`],
    [/^(.+) kaldırıldı\.$/, (m) => `${m[1]} was removed.`],
  ];

  const english_of = (text) => {
    const key = text.trim();
    if (!key) return null;
    let to = WORDS.get(key);
    if (to === undefined) {
      for (const [shape, make] of SHAPES) {
        const m = shape.exec(key);
        if (m) {
          to = make(m);
          break;
        }
      }
    }
    return to === undefined ? null : text.replace(key, to);
  };

  const ATTRS = ["title", "placeholder", "aria-label"];
  function attrs(el) {
    for (const name of ATTRS) {
      const v = el.getAttribute(name);
      if (v === null) continue;
      const to = english_of(v);
      if (to !== null && to !== v) el.setAttribute(name, to);
    }
  }
  function text(node) {
    const to = english_of(node.nodeValue);
    if (to !== null && to !== node.nodeValue) node.nodeValue = to;
  }
  // Everything in `node`: its texts, its elements' attributes.
  function under(node) {
    if (node.nodeType === Node.TEXT_NODE) return text(node);
    if (node.nodeType !== Node.ELEMENT_NODE) return;
    if (node.closest("script, style")) return;
    attrs(node);
    const walk = document.createTreeWalker(node, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      if (n.nodeType === Node.TEXT_NODE) text(n);
      else attrs(n);
    }
  }

  new MutationObserver((records) => {
    if (!english()) return;
    for (const r of records) {
      if (r.type === "characterData") text(r.target);
      else if (r.type === "attributes") attrs(r.target);
      else for (const n of r.addedNodes) under(n);
    }
  }).observe(document.documentElement, {
    subtree: true,
    childList: true,
    characterData: true,
    attributes: true,
    attributeFilter: ATTRS,
  });
  const all = () => {
    if (english() && document.body) under(document.body);
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", all, { once: true });
  else all();
})();
