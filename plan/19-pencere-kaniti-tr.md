# 19 · Pencere kanıtı: hub'ı başlatan uygulama kanıtlı penceredir

Koordinatör kararı (29 Aralık 2026). Bunu kuran madde `0zx3k0`'ın "sahip yazdı" kutusundan önce gelen "ui rolünün kanıtı" işidir.

**Sorun.** Bağlantının rolü (`ui`, `cli`, `client`, …) hello'da bağlananın kendi beyanıdır. `remote/local.cookie` dosyasını aynı kullanıcının her programı okuyabilir. Bu yüzden kabuğu olan bir ajan da kendini `ui` ya da `cli` diye tanıtabilir. Yalnız sahibin yapabileceği işler (limit gevşetmek, onay kartı cevaplamak, bir hesaba giriş başlatmak (`chat.signin`), "sahip yazdı") rolün beyanına bağlı kalamaz. Bu işler yalnız **kanıtlı pencereye** açılır. `cli` hiçbir zaman sahip sayılmaz.

**v2'nin hub'ı (rfmv8x).** CLI, faustiand'a `cli` rolüyle, v2'nin hub'ına `client` rolüyle bağlanır. Nedeni: v2'nin hub'ı `client` dışındaki her rolü pencere sayar; o bağlantıyı pencere olarak sayar, ona yayın yapar, kapanınca pencere olarak düşürür. Rol bağlanmadan önce seçilir (`ctx::local_role`): veri kökündeki `hub.json`'un süreci yaşıyorsa ve `socket`'i bağlanılan adresse hub faustiand'dır. Yoksa, ya da önceki bir faustiand'dan kalmışsa (süreci ölü ya da adresi başka), hub v2'nindir, çünkü v2 `hub.json` yazmaz. `--socket` ya da `-H` ile verilen adreste rol `cli` kalır.

## 1. El sıkışma (ilk PR)

- **Anahtar K:** Uygulama 32 rastgele bayt üretir (`AppHub::opts_for`, `UiKey`).
  - K'yı başlattığı hub'a `--ui-key-stdin` argümanıyla, stdin borusundan tek satır olarak verir (Unix ve Windows).
  - K hiçbir dosyaya, log'a, komut satırına ya da ortama yazılmaz. İki taraf da onu yalnız bellekte tutar.
  - `--ui-key-stdin` verilmiş bir hub stdin'den bir anahtar okuyamazsa başlamaz (çıkış 2).
  - Hub K'yı okuduktan sonra stdin'ini boş aygıta (`/dev/null`, Windows'ta `NUL`) çevirir ve boruyu kapatır. Başlattığı terminal ve ajanlar o boruyu miras alamaz.
- **Kanıt:** Uygulamanın `auth` mesajı, cookie'nin MAC'inin yanında `ui` alanını da taşır: `ui = hex(HMAC-SHA256(K, "faustian-ui\0" ‖ nonce ‖ client.name))`.
  - Nonce her welcome'da yenidir, yani bir kanıt başka bir bağlantıda tekrar kullanılamaz.
  - Baştaki önek, cookie MAC'i ile anahtar MAC'ini birbirinden ayırır.
- **Tek kanıtlı pencere:** Kanıtlı bir bağlantı açıkken gelen ikinci doğru kanıt da içeri alınır, ama kanıtsız `ui` olarak alınır. Eskisinin yerini almaz.
  - Yer, kanıtlı bağlantı okumayı bıraktığı anda boşalır. Yazıcısının son 2 saniyesini beklemez.
- **Kanıtsız ui:** Kanıt yoksa ya da yanlışsa bağlantı eskisi gibi içeri alınır, yalnız kanıtlı sayılmaz. Yanlış cookie ise eskisi gibi kapatılır.
- **Görünen:** `hub.metrics` her bağlantı için `provenUi` alanını yazar; hub kodunda karşılığı `Conn::proven_ui()`.
- **Bu PR'da işler henüz kanıta bağlı değil.** Bağlama bir sonraki PR'dadır.

## 2. Hub ayaktayken açılan uygulama

Bu bölüm üç PR'a bölündü:
- **2a, hub tarafı (bu PR):**
  - Her bağlantının karşı süreç pid'i sistemden alınır (`Conn::peer_pid`): macOS'ta `LOCAL_PEEREPID`, Linux'ta `SO_PEERCRED`, Windows'ta `GetNamedPipeClientProcessId`.
  - `Verifier` trait'i, sahtesi `verify::Fixed` ve K verme yolu.
  - Yeni K aynı bağlantıdan `ui.key` olayıyla gider. faustian-link onu alır ve anahtarının bütün kopyaları yeni K olur.
  - Kapalı kalır: sistem bağlantının sürecini söyleyemezse (`peer_pid` yok), doğrulayıcı herkesi geçirse bile K verilmez. Doğrulayıcı yoksa (`FAUSTIAN_TEST_OPS`), reddederse ya da K gönderilemezse de verilmez.
  - Gerçek doğrulayıcı `verify::Real` bu PR'da hep "doğrulanamadı" der, hub da hep imzasız sayılır. Böylece K verme yolu hiç açılmaz, boru yolu bugünkü gibi çalışır.
  - Testlerde gerçek hub'da sahte doğrulayıcıyı yalnız `test-verifier` cargo özelliği açar (`FAUSTIAN_TEST_GENUINE`). Dağıtılan derlemede bu özellik yoktur.
- **2b:** gerçek doğrulayıcılar, üç PR'da. Hub uygulamanın kendi dosyasıdır (`faustian-app --hubd`), bu yüzden doğrulayıcı koda hiçbir kimlik gömmez: karşı süreci hub'ın kendi kurulumu ya da imzasıyla karşılaştırır.
  - **2b-1, Linux (#1173):**
    - `verify::Real` Linux'ta aşağıdaki dört koşulu sorar (`verify::linux`). Kendi dosyası ve üst klasörlerini root'tan başkası yazamayan hub "imzalı" sayılır.
    - `/proc/<pid>/environ` boş okunursa (süreç başlarken) doğrulama da başarısız olur.
    - Uygulamanın `hub_ready` olayı `provenUi`'yi söyler.
    - CI'da iki adım var (`faustian-app.yml`):
      - Gönderilen özelliklerle derlenen uygulamanın hub'ı, `FAUSTIAN_TEST_GENUINE` verilse de K vermez. `test-verifier` yanlışlıkla açılırsa adım kırmızı olur.
      - Linux'ta yalnız root'un yazabildiği yere kurulan hub, boruyla gelen K'yı yalnız kendisini başlatan uygulamadan alır. `LD_PRELOAD`'lı bir uygulamadan ya da başka bir programdan almaz.
  - **2b-2, Windows (#1177):**
    - `verify::Real` Windows'ta Authenticode'u sorar (`verify::authenticode`). Dosyasının geçerli bir Authenticode imzası olan hub "imzalı" sayılır (`WinVerifyTrust`; iptal denetimi yok, çevrimdışı çalışır).
    - Karşı süreç bir kez açılan tutamaktan okunur. Gerçek sayılması için şunlar gerekir: hub'la aynı dosyayı çalıştırması (aynı birim ve dosya numarası), dosyanın imzasının geçerli ve aynı sertifikayla atılmış olması, denetim bitince sürecin hâlâ çalışması.
    - CI'da kullanılmaz sertifikalar koşu içinde üretilir (`New-SelfSignedCertificate`, özel anahtar dışa aktarılamaz). Yalnız açık kısımları o koşu için güvenilir sayılır; koşu sonunda `if: always()` adımında silinirler.
      - `faustian-hub-wire.yml` (`authenticode`): A ile imzalı dosyanın süreci gerçektir. B ile imzalı, imzasız, başka dosya ya da bitmiş süreç gerçek sayılmaz.
      - `faustian-app.yml` (Windows): kullanılmaz sertifikayla imzalanan uygulamanın hub'ı, boruyla gelen K'yı yalnız kendisini başlatan uygulamadan alır.
  - **2b-3, macOS (bu PR):**
    - `verify::Real` macOS'ta kod imzasını sorar (`verify::codesign`). Kodu ad hoc olmayan bir imzayla imzalı hub "imzalı" sayılır.
    - Bağlanan süreç audit token'ıyla bulunur (`LOCAL_PEERTOKEN`, `Conn::peer`). Token o süreci tek başına adlandırır; pid'i başka bir sürece geçse de. Token yoksa (hub'ın üst süreci için) pid kullanılır.
    - Gerçek sayılması için şunlar gerekir: kodu geçerli ve hub'ın kendi designated requirement'ını sağlıyor, hardened runtime ile çalışıyor, Team ID'si hub'ınkiyle aynı (ya da hub'da olduğu gibi yok).
    - CI'da kullanılmaz kimlikler koşu içinde üretilir ve yalnız o koşunun anahtar zincirine girer. Anahtar kabuğun belleğinden borularla openssl'e gider; zincire aktarılan p12 parolayla şifrelidir ve hemen silinir. Zincir, anahtar klasörü ve arama listesi `if: always()` adımında temizlenir. Login zincirine ve güven ayarlarına dokunulmaz.
      - `faustian-hub-wire.yml` (`codesign`, Apple silicon ve Intel): A ile hardened runtime'la imzalı süreç pid'iyle ve token'ıyla gerçektir. B ile imzalı, hardened runtime'sız, ad hoc, imzasız süreç, başka sürecin token'ı ve bitmiş sürecin token'ı gerçek sayılmaz.
      - `faustian-app.yml` (macOS): kullanılmaz kimlikle imzalanan uygulamanın hub'ı, boruyla gelen K'yı yalnız kendisini başlatan uygulamadan alır.
- **2c, kanıtsız pencerenin bandı (bu PR):**
  - Hub'ın kanıtlı saymadığı pencere bunu üst çubuğun altındaki bir bantta söyler: "Hub'ı bu pencere başlatmadı." Bantta "Ajanları durdurup hub'ı yeniden başlat" düğmesi vardır ve klavye halkasında bir duraktır (`focus::RESTART`).
  - Düğme önce sorar ve çalışan ajan sayısını söyler ("1 ajan çalışıyor."). Seçenekler "Durdur ve yeniden başlat" ve "Vazgeç"tir; Escape "Vazgeç" demektir.
  - "Durdur ve yeniden başlat" yalnız durdurur: pencerenin kendi bağlantısından `ifIdle` olmadan `hub.stop` gider (`ToHub::Restart`). Başka hiçbir işlem sorulmaz. Bağlantı açık kalır ve hub'ı yeniden başlatır (`keep_hub`); yeni hub K'yı yine boruyla alır.
  - Bağlantı geri gelince pencere kanıtlı olup olmadığını yeniden sorar. `hub_back` olayı `provenUi`'yi söyler; kanıtlıysa bant kalkar.
  - Kanıtsız pencerenin başka işleri 3b, 3c ve 3d'de kapanır (§3). 3b bu sürücü testine kanıtsız pencerenin izin vermesinin reddini ekledi.

K'yı yalnız hub'ı başlatan uygulama bilir. Hub kapanmadan uygulama yeniden açılırsa yeni pencerenin K'sı olmaz. Kilitlenmemek için:

- **Doğrulayıcı:** Kanıtlı ui bağlı değilken hub, doğru kanıtı olmayan bir ui bağlantısının sürecini doğrulayıcıya sorar. Süreç gerçek uygulamaysa ona yeni bir K verir. Kanıtlı bir pencere açıkken ikinci ui'ye K verilmez. Rolü ui olmayan bir bağlantıya hiç K verilmez. Doğrulayıcı bir trait'tir; testler sahtesiyle hem geçme hem reddetme yolunu sınar.
  - macOS: Team ID ve hardened runtime.
  - Windows: görüntü yolu ve Authenticode.
  - Linux: aşağıdaki koşullar.
- **Yer boşalınca (ehv13x):** Kanıtlı yer bir seferde tek penceredir. Eski kanıtlı bağlantı okumayı bırakmadan gelen pencere, gerçek uygulama olsa da kanıtsız girer. Örnek: yeni uygulamayı eskisi çıkmadan açan bir yeniden başlatma. Eskisi gidince:
  - Yer boşaldığı an hub olay yoluna `ui.free {}` koyar (`Handler::seat_freed`). Yalnız pencereler (rol ui, kanıtlı ya da değil) duyar.
  - Kanıtsız pencere bir kez yeniden bağlanır (`Link::redial`). Her `ui.free` için tek deneme; aynı olay ikinci kez gelirse yeniden bağlanılmaz.
  - Yeniden bağlanma sürerken pencere "hub koptu" ya da "başlatmadı" demez, çekmece "açılıyor…" der. Geri gelince kanıtlıysa bant kalkar ve çekmece terminal açar. Kanıtsızsa normal kanıtsız duruma döner.
  - **Olayı duymak yere oturmak demek değildir.** Yeniden bağlanan pencere yine yalnız doğru kanıtıyla ya da doğrulayıcıyla oturur, yer hâlâ boşsa. Bekleyen birden çok pencere varsa ilk gelen oturur. Ajanın ağacından ui olarak bağlanan bir süreç de olayı duyar ve yeniden bağlanır, ama kanıtsız kalır (`the_proven_place_freed_a_waiting_window_is_seated_and_an_agents_is_not`).
- **Linux'ta imza yok.** Doğrulama şu dört koşulun hepsini ister:
  - `/proc/<pid>/exe` kurulu paketin yolunu gösterir;
  - o yolu ve üst klasörlerini root'tan başkası yazamaz;
  - `TracerPid` 0'dır;
  - ortamda `LD_PRELOAD` ve `LD_LIBRARY_PATH` yoktur.

  Kurulum kullanıcının klasöründeyse (`~/.local`, AppImage) doğrulama hep başarısız olur. O zaman kanıt yalnız stdin borusuyla gelir.
- **İmzasız derlemeler** (geliştirme, CI) için doğrulama hep başarısızdır. Kanıtı yalnız stdin borusu verir.
- **Kart iki seçenek sunar:**
  - "hub boşken yeniden başlat";
  - "Ajanları durdurup hub'ı yeniden başlat". Bu seçenek onay ister ve kanıtsız pencereden de basılabilir. Yalnız durdurur, yetki genişletmez. Basılınca hub yeniden başlar ve K yine boruyla gelir.

  Bir ajan kartta bekliyorsa hub hiç boşa düşmez, ama ikinci seçenek kilidi yine açar.
- **Otomasyon kipi:** `--automation` ve sürücü yalnız `automation` cargo özelliğiyle derlenir. Dağıtılan derlemede bu özellik yoktur, `--automation` reddedilir.
  - Bunu faustian-app iş akışındaki `window-smoke.sh` gösterir: `no-driver` adımı, çıkış 3.
  - Otomasyon kipindeki bir uygulama doğrulama yoluyla K almaz. `FAUSTIAN_TEST_OPS=1` ile açılmış bir hub da doğrulama yoluyla K vermez.
  - **Gevşetme (30 Aralık 2026, 3d):** Tek istisna, faustiand'ın yalnız testte açılan `test-verifier` özelliğidir. Uygulamanın `automation` özelliği onu açar. Böyle derlenmiş bir hub `FAUSTIAN_TEST_GENUINE=hub-exe` ile hub'ın kendi çalıştırılabilir dosyasını çalıştıran her süreci uygulama sayar (`verify::SameExe`). Hub kapanmadan yeniden açılan test penceresi K'yı böylece doğrulama yoluyla, `ui.key` olayıyla alır.
    - Gerekçe: 3d ile terminaller kanıtlı pencereye bağlandı. İmzalı kurulumda yeniden açılan uygulama K'yı gerçek doğrulayıcıdan alır ve açık terminallerini görür. Test derlemesi imzasızdır; bu gevşetme olmadan o yolu (terminalin pencereden uzun yaşaması, yeniden açılan çekmecenin aynı terminali göstermesi) hiçbir test sınayamaz.
    - Sınır: Dağıtılan derlemede bu kod yoktur (cfg). `a_shipped_hub_gives_no_key_whatever_faustian_test_genuine_says` bunu CI'da gösterir: sürüm derlemesinde hub K vermez ve ikilide `FAUSTIAN_TEST_GENUINE` metni geçmez.
- **Hub'ı öldürüp yenisini başlatmak:** Aynı kullanıcı hub'ı öldürüp kendi K'sıyla yeni bir hub başlatabilir. Bu hub'ı ilk bulan sahte ui kanıtlı olur. 2a bunu da ekler: imzalı bir hub, borudan gelen K'yı yalnız doğrulanmış bir üst süreçten alır (`verify::piped_key`, `verify::parent_pid`). 2b'nin bir testi daha olur: imzalı hub ve gerçek doğrulayıcıyla, uygulamanın kendi başlattığı hub'da boru yolu çalışmaya devam eder. Böyle başlatılmış bir hub'da kanıtlı pencere yoktur; gerçek uygulama bağlanınca K'yı doğrulama yoluyla alır.
- **Hub'ı başlatan başkası:** Uygulama, bağlandığı hub'ı kendisinin başlatmadığını fark eder (2c). Bunu Türkçe söyler ve "Ajanları durdurup hub'ı yeniden başlat" seçeneğini sunar.

## 3. Sahip işleri yalnız kanıtlı pencerede

Kapı tektir (`proven_window` in `hub.rs`): bağlantı `ui` rolünde ve kanıtlı değilse iş `REFUSED` ile, `proven_window_only` koduyla (`args {op}`) reddedilir. Metin hub'ın dilindedir: "Bunu yalnız hub'ı başlatan Faustian penceresi yapabilir. Faustian penceresinden onaylayın." Sohbet bölmesi bu reddi mesaj kutusunun yanında söyler, yazılanı silmez; kart sormaya devam eder.

- **3b (#1201):**
  - `permission.answer`: izin veren her cevap (`allow…`). Düz bir izin sorusunun reddi kapıdan geçmez: ajana bir şey yaptırmaz, `faustiand ask` de kendiliğinden reddeder. Ekip kartları (daha fazla madde, limit, erişim) her cevapta kapıdan geçer, çünkü erişimin "asla"sı kalıcı bir ayardır.
  - `item.answer`, `chat.autoApprove`, `chat.setOption`'ın otomatik onay seçeneği, `chat.signin`.
  - Eski kodlar (`signin_ui_only`, `reach_answer_ui_only`, `limit_answer_ui_only`, `more_items_answer_ui_only`, `auto_approve_ui_only`) `proven_window_only` oldu. `cli` ve kanıtsız ui artık izin veremez, `item.answer` cevaplayamaz; `faustiand ask --allow` reddedilir (çıkış 1).
  - Dış MCP istemcilerinin `team.permission` yolu değişmedi: o yol kendi belirteci ve izniyle çalışır.
- **3c (#1204):**
  - `reach.set`, `reach.unlink`, `mcpClients.list/add/update/remove`, `accounts.signIn`, `project.commit`. `cli` de reddedilir.
  - Sonra (g19yb1, CLI-1.13): `mcpClients.list` salt okuma olduğu için `cli` rolüne kartsız açıldı: kullanıcının terminali (süreci kullanıcının ya da `agents.treeCheck` kapalı). Cevapta yalnız gizli olmayan alanlar var: kimlik, ad, yetkiler, oluşturulma, son kullanım, açık bağlantı sayısı. Jeton, jetonun özeti ya da jetondan türeyen hiçbir şey yok; hub jetonu zaten tutmaz, özeti de vermez. Nedeni: listeyi görmek hiçbir şeyi değiştirmez ve kimseye erişim vermez. `add`, `update` ve `remove` erişim verir ya da alır; bu yüzden kanıtlı pencerede ya da terminalin açtığı sahip kartında kalır (aşağıda "Sahip kartı"). Ajanın süreci listeyi de alamaz (`proven_window_only`).
  - `limits.set`, `limits.reset` ve `limits.undo`, koruyucu (K) ya da güvenlik (G) satırını gevşettiğinde; örneğin `agents.nestedStart`'ı "no"dan "ask"e almak, `cli.unattendedAutoApprove`'u açmak. Nötr bir satır ve daha sıkı bir değer, işi yapabilen herkese hemen açık kalır. Terminalden gelen gevşetme için sahibe sorulacak kart sonraki PR'dır; o gelene kadar terminal reddedilir.
  - Eski kodlar (`reach_ui_only`, `mcp_clients_ui_only`, `project_commit_ui_only`, `accounts.signIn`'in kodsuz reddi) `proven_window_only` oldu. Ajanın `project_commit_user_only` reddi değişmedi.
- **Madde kararları (vcr45a):**
  - `item.accept`, `item.reopen`, `item.drop` ve durumu `accepted`, `reopened` ya da `dropped` yapan `item.setStatus` sahibin kararıdır. `cli`, kanıtsız ui, dış istemci ve MCP bağlantısı `proven_window_only` alır.
  - Karar olmayan durumlar (`done`, `toReview`, `running`, `todo`) terminale açık kalır. Ajanın kendi yolları (ekip araçları, `ITEM:` satırları) kendi kurallarıyla çalışır.
  - CLI yolu z0a793'te: o29j8t gelince terminalden gelen karar kanıtlı pencerede onay kartıyla yapılır. O gelene kadar terminal reddedilir.
- **3d (bu PR):**
  - `term.*` (açma, liste, izleme, yazma, boyut, kapatma, yeniden çalıştırma, ad) ve `editor.claim/release`. `term.*` kendi `ui` denetimini de korur. `editor.*` hub'da henüz yok; kapı iş gelmeden önce durur.
  - Tarama testi (`tests/proven_window.rs`): hub'ın iş tablosunda (`faustian_proto::OPS`) izni `ui` olan her iş kendiliğinden alınır. `cli`'den ve kanıtsız bir ui'dan çağrıldığında `proven_window_only` ile reddedilir; kanıtlı pencere aynı çağrıda bu reddi almaz, test boşa geçemez. Tabloya kapısız eklenen bir `ui` işi bu testte adıyla düşer. İzni `projects`/`items` olan madde kararları (vcr45a) taramaya kendiliğinden girmez; test onları ayrıca sayar.
  - Hub'ı başlatan pencere dışındaki bir ui artık terminal listesini almaz; terminal olayları (`term.list` sekme adlarıyla) da yalnız kanıtlı pencereye gider (`events.rs`).
  - Kanıtsız pencerenin çekmecesi nedeni ve yolu söyler: "Bu pencere hub'ı başlatmadı; terminaller yalnız onu başlatan pencerede. Banttan yeniden başlatabilirsin."
- **Ajanın süreç ağacı kapısı (o29j8t):**
  - Hub kendi soketindeki her bağlantının kimin süreci olduğuna bakar (`agents.treeCheck`, G satırı, varsayılan açık). Ajanın ağacındaki ya da kimin olduğu belirlenemeyen bağlantı (`origin: unknown`) yalnız okur: tablonun ajana açık okuma işlemleri (`grant: read`). Rol fark etmez: çerezi okuyup `ui` olarak bağlanan ajan da aynı kuralı alır.
  - Ajanın başka her işi kendi ekip araçlarıyla (team soketi) yapılır, kuralları orada uygulanır. Bu sokette ret `agent_tree {op, chat}` ya da `origin_unknown {op}` kodlarıyla gelir. Metinlerde neden ve yol yazar.
  - Ajanın ağacından gelen `project.create`, ajanın `create_project` aracıyla aynı yoldan geçer (`mayCreateProjects`, klasör kuralları; ev klasörü `project_create_home`, Faustian'ın verisi `project_create_data`). Kullanıcının terminali projeyi her yerde kullanıcı olarak yapar (`createdBy: user`; v2 workitems-agents).
  - Kanıtlı pencere, süreci ne derse desin kullanıcınındır: kanıtı ağaçtan güçlüdür.
  - Kanıtlı pencerenin işleri (`ui` işlemleri, madde kararları, `reach.set`, `mcpClients.*`, `accounts.signIn`, `project.commit`, `chat.autoApprove` …) ajanın sürecine de kendi reddini verir (`proven_window_only`); iki ret karışmaz.
  - Kapı yeni bir yasak koymaz. Ajanın burada yapamadığı her işlem ya team soketinde de reddedilir, ya da ajan onu kendi yolundan yapar: ekip aracı ya da `ITEM:` satırları. Tabloda ajana açık olup ikisi de olmayanları hub henüz hiçbir soketten cevaplamaz (`tree.rs` ve `agent_tree.rs` tablo testleri, tablonun her satırı için).
  - Ajan hub'ı durduramaz: `hub.stop` tabloda yok, ajanın sürecine reddedilir.
  - Bağlantının kendi işlemleri (`whoami`, `hub.status`, `hub.metrics`, olay ve sohbet abonelikleri) tabloda okuma işlemidir, ajanın sürecine de açıktır. hello, auth ve ping işlem değil, protokolün kendisidir; kapıya girmez.
  - `agents.treeCheck`'i kapatmak gevşetmedir, yalnız kanıtlı pencere yapar. Kapalıyken davranış kontrolden önceki gibidir: yalnız bağlantının rolü belirler, terminal proje yapamaz (`project_create_ui_only`). `hub.metrics`'te `treeCheck`, `whoami`'de `checked` yazar.
  - Kapı zincir yolunda da (`tree: chain`, `treeReason` dolu ya da macOS) zincirin cevabıyla çalışır.

### Sahip kartı (98k3ly)

Yalnız sahibin izin verdiği bir işi kanıtlı pencere dışından isteyen, işi hemen yaptıramaz; sahibe kanıtlı pencerede bir kart açılır (`hub/owner.rs`). Kart hub düzeyindedir, bir sohbete bağlı değildir. Bugün MCP sunucularının ve dış MCP istemcilerinin değişiklikleri kullanır; §3c'deki terminalden gevşetme ve z0a793'teki CLI'dan madde kararları da aynı kartı kullanacak.

- **Kartlı işler:** `mcpServers.add`, `mcpServers.edit`, `mcpServers.set`, `mcpServers.remove`, `chat.mcpSet`. İzinleri `mcpServers`'tır (ajanlara hiç verilmez). Kanıtlı pencere bunları eskisi gibi hemen yapar.
- **Dış MCP istemcileri (g19yb1):** `mcpClients.add`, `mcpClients.update`, `mcpClients.remove` da kartlıdır; izinleri `ui` kalır, dış istemci bunları hiç isteyemez, yalnız kullanıcının terminali kart açar. Kart adı ve yetkileri yazar (`update`'te sonraki yetkiler, `remove`'da kimlik ve ad); jeton yazmaz. Jeton onaydan sonra üretilir ve yalnız isteyen bağlantının cevabında bir kez gider: hub.log'a, start.err'e, olay yayınına yazılmaz. Ret ya da süre dolunca hiçbir şey yazılmaz; ret `refused` olduğundan CLI'da çıkış kodu 5'tir. Kart "terminal" der: ajanın terminali buraya hiç gelmez (`agent_tree`, kart açılmaz), bu yüzden karttaki terminal her zaman kullanıcının kendi sürecidir.
- **Kim kart açar:**
  - Kullanıcının terminali: hub soketinde `cli` rolü, süreci kullanıcının ve `agents.treeCheck` açık.
  - `mcpServers` izni olan dış MCP istemcisi. İzin varsayılan kapalıdır. Açmak `mcpClients.update` ile olur, o da yalnız kanıtlı pencerenin işidir. İzinli istemci yine kart alır.
- **Kim açamaz:**
  - Ajanın süreci ya da süreci belirlenemeyen bağlantı: `agent_tree` / `origin_unknown`, kart açılmaz. Ajan sahibe kart yağdırıp onay koparamaz. Bu işlemler kartlı olduğundan ajanın sürecine artık `proven_window_only` değil, ajan reddi gider.
  - Kanıtsız pencere ve `agents.treeCheck` kapalıyken CLI: `proven_window_only`. Kontrol kapalıyken CLI'ın ajanın olup olmadığı bilinmez, bu yüzden kart da açılmaz.
- **Kartta yazanlar:** kim istedi (`by: {kind: terminal}` ya da `{kind: client, name}`), işlem ve ne yapacağı (`what`): anahtarlar, adlar ve anahtar gibi görünen yeri gizlenmiş hedef. Değer hiçbir zaman yazmaz. Kart yalnız kanıtlı pencereye gider (`owner.card` olayı, `owner.cards`).
- **Cevap:** kartı yalnız kanıtlı pencere cevaplar (`owner.answer`). CLI, kanıtsız pencere ve dış istemci `proven_window_only` alır.
  - Kart açıldıktan sonraki ilk 1 saniyede gelen onay sayılmaz (`owner_card_not_armed`), kart açık kalır. `owner.card` kartın onaylanabilir olduğunu `armed` ile söyler; pencere düğmeyi o zaman açar. Başka bir şeye gelen tıklama kartı onaylamaz.
  - Onaylanırsa iş istendiği gibi, o anki değerlerle yeniden denetlenip yapılır; isteyen cevabını alır.
  - Ret `owner_card_rejected`. 2 dakika cevapsızlık `owner_card_expired`. Kanıtlı pencere açık değilse kart açılmaz, açıkken pencere giderse kart biter: `owner_card_no_window`. İsteyen terminal bağlantısını kapatırsa kart da gider.
  - Pencere, terminali giden kartı "İsteyen gitti" diye gösterir (`state: gone`). Bir dış istemcinin gittiğini hub bilemez: istemcinin çağrıları takım işlemleridir ve bağlantısının bittiğini söyleyen bir işaret gelmez. Giden bir istemcinin kartı bu yüzden süresi dolana kadar normal görünür. İş, istemcinin çağrısı cevabını beklerken yapılır; o çağrı artık beklenmiyorsa onay bir şey değiştirmez.
- **Tek kart:** her isteyenin (kullanıcının terminali bir isteyendir, her dış istemci ayrı bir isteyendir) aynı anda tek açık kartı olur. İkinci istek `owner_card_pending` alır.
- **Düzenleme:** `mcpServers.edit` yalnız Faustian'da eklenmiş sunucuyu yerinde değiştirir. Verilen ayarlanır, verilmeyen kalır. Adı verilmeyen env ve header değeri eskisi olarak kalır (değerler hiç geri okunamaz). `unsetEnv` ve `unsetHeaders` adıyla siler.
- **Okuma:** `mcpServers.list` ve `chat.mcp` dış istemciye `read` izniyle açıktır (`list_mcp_servers`, `list_chat_mcp_servers`). Ajana açık değildir. Satırlarda değer yoktur.
- **CLI sözcükleri** (`faustian mcp list/add/edit/remove/enable/disable`, `faustian chat mcp`) CLI çekirdeğiyle (egt6g1) gelir. Bugünkü testler `cli` rolündeki bağlantıyla koşar.
- **Testler:**
  - `hub::owner` birim testleri: erken onay, 1 saniyede kurulma, tek kart, 2 dakika, pencerenin gitmesi; saat durdurularak.
  - `mcp_servers.rs`: terminalin kartı, yalnız pencerenin cevabı, düzenleme ve pencerenin gitmesi.
  - `mcp_clients.rs`: dış istemci izinle ve kartla değiştirir, okumada değer yok.
  - `agent_tree.rs`: ajanın süreci `agent_tree` alır ve kart açılmaz; kontrol kapalıyken CLI `proven_window_only` alır.

## 4. Bilinen sınırlar (şimdilik çözülmüyor)

- **Reddi kapı denetlemez:** Kanıtsız bir istemci bekleyen izin sorularını reddedebilir. Bu bir izin vermez, ama ajanın işini durdurabilir. Bilerek seçildi (3b): ret ajana bir şey yaptırmaz ve `faustiand ask` de kendiliğinden reddeder.
- **Girdi enjeksiyonu:** Ajan pencereye sahte tık ve tuş gönderebilir: Windows'ta `SendInput`, Linux X11'de XTest ile. Kanıtlı pencerenin kartı böyle cevaplanabilir. macOS'ta bunun için Erişilebilirlik izni gerekir. Bu açık bugünkü kartta da vardır.
- **Windows'ta DLL enjeksiyonu:** Aynı kullanıcı imzalı uygulamaya kod sokup K'yı bellekten okuyabilir. Linux'ta aynı kullanıcı `ptrace` ile belleği okuyabilir, eğer `ptrace_scope` buna izin veriyorsa.
- **Linux'ta denetim o anın fotoğrafı:** `TracerPid` ve environ denetimi yalnız denetim anını gösterir. `kernel.yama.ptrace_scope` 0 iken aynı kullanıcı denetimden sonra sürece `ptrace` ile bağlanabilir; bunu engelleyen bir şey yok.
- **Başkasının yazabildiği klasöre kurulum:** Başkasının yazabildiği bir klasöre kurulmuş Faustian (örneğin GitHub koşucusundaki gibi 777 olan `/opt`) imzasız sayılır. Pencere kanıtı o zaman yalnız boru yoluyla çalışır. Bu kapalı kalma bilerek seçildi.
- **Windows'ta iptal listesi yok:** Authenticode denetimi iptal listesine bakmaz (çevrimdışı çalışır). İptal edilmiş bir sertifikayla imzalanmış dosya da imzalı sayılır.
- **Yeniden başlatmada yarış:** "Ajanları durdurup hub'ı yeniden başlat" hub'ı durdurduktan sonra hub'ı ilk başlatan kazanır. Hub'a bağlı başka bir istemci de hub'ını tutuyorsa (`keep_hub`, örneğin açık ikinci bir Faustian penceresi), yeni hub'ı o kendi K'sıyla başlatabilir. Bu pencere o zaman yine kanıtsız kalır ve bant yeniden görünür. Kanıtı ele geçiren yeni bir yol açılmaz: K yine yalnız hub'ı başlatan programda kalır.
- **Yeniden açılan pencere ve terminaller (3d):** İmzasız ya da doğrulanamayan kurulumda yeniden açılan pencere açık terminallerini göremez; yol bant (yeniden başlatma terminalleri de kapatır).
- **İkinci pencerede sekmeler (3d):** Uygulamanın bütün pencereleri tek hub bağlantısını paylaşır; onlarda sekme listesi eskisi gibi güncellenir. Ayrı bir süreçte açılmış kanıtsız pencere ise terminal listesini de, terminal olaylarını (sekme adları) da almaz. Çekmecesinde sekme yoktur, nedeni ve bant yolu yazar.
- **Diske doğrudan yazmak:** Aynı kullanıcı ayar dosyalarını (limitler, onaylar) diskte doğrudan değiştirebilir. Bu koruma, ajanın hub'ın işlemleri yoluyla yapabildiklerine karşıdır. Diske yazmayı ajanın kendi izin sistemi ya da ayrı kullanıcı maddesi kapatır.
- **Ajanın kendi oturum dosyası:** Bir MCP sunucusunun giriş sayfası adresi (`state` ve PKCE değeriyle) Faustian'da yalnız hub'ın belleğinde durur. Ama ajan aracının kendi transkripti, örneğin Claude Code'un oturum dosyası, Faustian'ın değildir; adres orada kalabilir.
- **Ajanın süreç ağacı, Linux (o29j8t):** Hub her bağlantının sürecine bakıp onun kullanıcının mı, bir ajanın mı olduğunu söyler (`hub.metrics`: `origin`, `agentOf`). Bunun iki bilinen sınırı var:
  - **cgroup yolu (`tree: cgroup`):** Hub'ın cgroup'u ve altındaki `agent-<n>` grupları kullanıcıya devredilmiştir. Bu yüzden ajan bilerek kendi pid'ini kardeş bir grubun `cgroup.procs` dosyasına (örneğin hub'ın `hub` yaprağına) yazarak oradan çıkabilir. Dışarıdaki bir başlatıcıdan süreç istemek de (`systemd-run --user`, zaten açık bir tmux sunucusu) onu ajanın grubu dışında doğurur. "Diske doğrudan yazmak" ile aynı sınıftadır: hub'ın işlemleri yoluyla değil, ajanın kendi yetkisiyle yapılır.
  - **Zincir yolu (`tree: chain`, cgroup alınamadığında; neden `treeReason`'da):** Süreç atası üzerinden ajana bağlanır. Atası bitip init'e kalan süreç, ajanın süreç grubunda ya da hub'ın oturumunda kaldığı sürece yine ajanındır. Hem kendi oturumunu açıp (`setsid`) hem de atasından ayrılan süreç kullanıcı görünür.
- **Ajanın süreç ağacı, Windows (o29j8t):** Her ajan kendi Job nesnesinde başlar: askıda yaratılır, Job'a konur, sonra çalışır. Job ayrılmaya izin vermez (`CREATE_BREAKAWAY_FROM_JOB` reddedilir). Konsoldan ayrılan (`DETACHED_PROCESS`) ya da atası biten süreç Job'da kalır. Hub kendisi bir Job içindeyse (konsol, CI) ajanların Job'ları onun altında iç içe durur; dış Job ayrılmaya izin verse de ajanınki vermez. Ajan yalnız kendi üç boru ucunu miras alır (`PROC_THREAD_ATTRIBUTE_HANDLE_LIST`); hub'ın başka handle'ı ona geçmez. Bilinen sınırlar:
  - **Job yolu (`tree: job`):** Süreci ajanın ağacının dışında yaratan bir aracı (Görev Zamanlayıcı, WMI `Win32_Process.Create`, COM ile açık bir Explorer) Job'a girmeyen bir süreç doğurur. Linux'taki `systemd-run --user` ile aynı sınıftadır.
  - **Zincir yolu (`tree: chain`, Job kurulamadığında `job`, sistem ajanı Job'a koymadığında `nested`):** Windows'un tuttuğu ata üzerinden. Süreç grubu ve oturum yok: atası biten süreç kullanıcı görünür. Pid'i yeniden kullanılmış bir "ata" (çocuktan sonra başlamış) ata sayılmaz.
- **Ajanın süreç ağacı, macOS (o29j8t):** macOS'ta bir kullanıcı programının kalıcı olarak konabileceği bir süreç kabı yok; yol zincirdir (`tree: chain`, `treeReason` boş). Süreç, atası üzerinden hub'a kadar yürünür (`proc_pidinfo`, oturum `getsid` ile). Ajan pid'i ve başlangıç zamanıyla tanınır, yeniden kullanılmış bir pid o ajan sayılmaz. Doğrudan çocuk, kendi oturumunu açan ama atası duran süreç ve atası bitip launchd'ye kalan ama ajanın süreç grubunda ya da hub'ın oturumunda duran süreç ajanındır. Bilinen sınırlar:
  - **setsid ve ebeveynini bırakma:** Hem kendi oturumunu açıp (`setsid`) hem de atası biten süreç launchd'nin altında hiçbir ize sahip olmaz: kullanıcı görünür. `agent_tree` testi bunu açıkça gösterir (`tree-setsid`).
  - **Dış aracı:** Süreci ajanın ağacının dışında doğuran bir aracı (`launchctl`/launchd işi, `open` ile açılan bir uygulama, zaten açık bir tmux sunucusu) kullanıcı görünen bir süreç doğurur. Linux ve Windows'taki aracılarla aynı sınıftadır.
- **Ajanın süreç ağacı kapısını aşan yollar (o29j8t):** Yukarıdaki sınırların her biri kapıyı da aşar. Ağaçtan çıkan süreç kullanıcı görünür ve kullanıcının terminalinin kuralını alır. Kanıtlı pencerenin işlerini alamaz: izin vermek, madde kararları, gevşetmek ve `agents.treeCheck`'i kapatmak yine kapalıdır.
  - **macOS:** `setsid` ile kendi oturumunu açıp atasından ayrılan süreç (örneğin `setsid sh -c 'faustian …' &` ve çıkış). Yol hep zincir olduğu için bu macOS'ta her zaman açıktır. Daha güçlü yol, macOS'un "sorumlu süreç" bilgisidir (`responsibility_get_pid_responsible_for_pid`). Özel bir API olduğu için kullanılmadı.
  - **Linux:** Zincir yolunda aynı `setsid` + ayrılma. cgroup yolunda kardeş bir cgroup'un `cgroup.procs`'una yazma.
  - **Windows:** Zincir yolunda atası biten süreç.
  - **Hepsinde:** Ağacın dışında süreç doğuran aracılar (`systemd-run --user`, `launchctl`/launchd işi, `open`, Görev Zamanlayıcı, WMI, açık bir tmux sunucusu).
- Bunlar da ayrı bir maddeye girer: AppContainer ya da ayrı kullanıcı.
