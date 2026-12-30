# Sahibin kararları (24 Aralık 2026, tartışmadan sonra son hali)

Sahip, 45 sorunun hepsini koordinatöre bıraktı. Ölçüt: **sahibin rahatı ve güvenliği.**
Sorular: `12-kararlar-sorular-tr.md`. Tartışma ve hakem kararı: `tartisma/hakem-karari.md`.
Aşağıda yazmayan her soruda **önerilen yanıt kabul edildi.**

**Temel kural:** Sahibe hiçbir şey sormayan önlem her zaman kazanır. Soru yalnız nadir ve tehlikeli işlerde, bir kez sorulur.

## Tartışmadan sonra değişenler

- **3:** Hub ajanı ortam değişkeniyle değil süreç ağacıyla tanır. P1'de, varsayılan açık. Ajan "terminal" kılığına giremez.
- **15:** Proje başına "otomatik kabul" düğmesi eklendi. Hassas dosyalar yine bekler. Açarken soru yok.
- **16:** Ajan turu sürerken yazarı bilinmeyen değişiklikler tek bir işaretli satırda toplanır; hassas dosyalar her zaman bekler.
- **20:** `changes record` M1'den P3'e.
- **21:** Güncelleme tur bitince sessizce kurulur; yalnız rozet. Ana sürüm geçişi yine sorulur.
- **27:** Başarılı yeniden deneme bildirim göndermez; başarısızlar tek toplu bildirim.
- **29, 33:** Web görünümüne sıkı güvenlik; ekran görüntüsü izni projede hatırlanabilir ama yalnız Faustian penceresinden, diğer sohbetler bulanık.
- **37:** Mac mini hemen alınmaz. Önce geçici bulut Mac.
- **38:** Delta güncelleme GA'dan sonraya.
- **41:** "Varsayılan kapalı" kuralı Preview ve nightly için de geçerli.
- **2, 30, 44:** Homebrew, winget ve WPE denemesi 3.0'dan sonraya. Preview yalnız sahibin imzalı etiketiyle çıkar.
- **Yeni:** ajanlar arası yetki yükseltme kuralı, hassas dosya listesi, kayıp telefon önlemleri, ayrı tarayıcı profili, temiz loglar.

## Önerilenden farklı verilen kararlar

| No | Konu | Karar |
|---|---|---|
| 2 | Pencere olmadan çalışan sürüm | Tarball ve konteyner P2'de, apt P3'te. Homebrew ve winget 3.0'dan sonra. |
| 3 | Terminal komutları için ek onay | Varsayılan **"hiç sorma"**. Ajan süreç ağacından tanınır (Linux cgroup, Windows Job nesnesi, macOS ata zinciri); ajan komutları her zaman ajan kurallarına uyar. |
| 15 | Ajanlar inceleme kararı veremez | Aynen kalır. Sohbet başına yetki yalnız o sohbetin değişikliklerini kapsar ve sohbet kapanınca düşer. Proje başına **otomatik kabul**: hassas dosyalar bekler, üst çubukta "otomatik kabul açık" işareti, her şey defterde kalır ve geri alınır. Ayarı yalnız sahip değiştirir. |
| 16 | Dış değişiklikler | Ajan çalışmıyorken sessizce kabul. Ajanın süreç ağacından gelen yazmalar normal incelemeye girer. Tur sırasındaki bilinmeyen değişiklikler (`.gitignore` ve bilinen araçlar hariç) kabul edilmiş ama işaretli olarak tek satırda: "ajan çalışırken N dış değişiklik". |
| 20 | `faustian changes record` | **P3'te.** |
| 21 | Tur sürerken güncelleme | Tur bitince **sessizce** kurulur, üst çubukta rozet. Yalnız ana sürüm geçişi (2→3) sorulur. |
| 22 | `faustiand` açılışta başlasın mı | Varsayılan kapalı, **ilk telefon eşlenince bir kez sorulur.** |
| 27 | Hesap limiti sonrası yeniden deneme | Kendiliğinden. Başarılıysa bildirim yok, listede işaret. Başarısızlar için tek toplu bildirim. |
| 28 | Diskteki sohbet kopyaları | Yalnız sahibe açık, 30 gün. Sohbet silinince gövde önbelleği ve kararı verilmiş defter içerikleri de silinir; bekleyen varsa silme penceresinde tek satır uyarı. `faustian doctor` disk şifrelemesi kapalıysa uyarır. |
| 29 | Her sohbete ayrı web görünümü | Evet. Sıkı CSP, Markdown temizliği, köprü yalnız o sohbetin jetonuyla. Uzak görseller yer tutucu, tek tıkla açılır; alan adına kalıcı izin yok. |
| 30 | Wayland | 3.0'da XWayland. WPE denemesi 3.0'dan sonra. |
| 33 | Ajanlara ekran görüntüsü | Varsayılan kapalı. İzin "bu projede hatırla" ile kalıcı olabilir. Görüntü yalnız Faustian penceresinden, diğer sohbet bölmeleri bulanık. |
| 36 | MPL ve tedarik zinciri | MPL izinli. `cargo-deny` güvenlik uyarılarına ve kaynaklara da bakar. npm betikleri varsayılan kapalı, izinli paketler kilitli listede. Her sürüme kaynak kanıtı. |
| 37 | Sürüm derleme makinesi | Önce **geçici bulut Mac** ya da GitHub arm64. Mac mini yalnız P0 ölçümü kötüyse; o zaman çataldan PR asla, yalnız etiketli işler, geçici çalıştırıcı, FileVault. |
| 38 | Delta güncellemeler | **GA'dan sonra.** P1'de ilerleme ve kaldığı yerden devam. Delta gelince tam dosyanın hash'i denetlenir. |
| 39 | Güncelleme dosyaları | GitHub'da. Akışta sıra numarası ve 30 günlük geçerlilik, CI yeniden imzalar. Süresi geçen akış yalnız "güncelleme yok" demektir. |
| 40 | Kök anahtar | Donanım anahtarı, kâğıt yedek ve ayrı yerde **ikinci donanım anahtarı**. |
| 41 | Çökme raporları (Sentry) | **Varsayılan kapalı, Preview ve nightly dahil.** İlk çökmede tek soru: "her zaman / bu sefer / asla", yanıt hatırlanır. Bellek dökümü asla kendiliğinden gitmez. Sağlık sayaçları kapalı. "Sorun bildir" zip'i temizlenir ve önce gösterilir. |
| 43 | `install.sh` | İmza denetimi. Atlama bayrağı yok. Betik `main` işlevi içinde. Sürüm numaralı adres ve "indir, doğrula, çalıştır" yolu. |
| 44 | Takvim ve ekip | P1'den 4. mühendis; B19 ve B27 G2'de kesin kapı. Preview yalnız sahibin imzalı git etiketiyle (SSH anahtarı, bir kez kurulur); Preview ve Stable anahtarları ayrı. |
| 45 | v2 güncelleyicisine ilerleme ve sürdürme (V2G-5) | **Yapıldı** (v2 PR #97, beta.21). |

## Yeni sessiz önlemler (soruların dışında)

- **Yetki yükseltme yok:** Ajanın başlattığı ya da mesaj attığı sohbet, gönderenin yetkisini aşamaz. Yetmeyen işlemler tur sonunda tek toplu kart. Sahip bir sohbeti "yönetici" yapabilir.
- **Hassas dosyalar her zaman bekler:** `~/.zshrc`, `~/.bashrc`, `~/.ssh/`, `~/Library/LaunchAgents`, systemd `--user`, `.git/hooks`, `.github/workflows`, `~/.faustian/settings`. Denetim günlüğüne işaretli yazılır.
- **Kayıp telefon:** yeni cihaz eşlenince bildirim; 90 gün bağlanmayan eşleşme düşer; iptalde önbellek silinir; telefondan otomatik kabul açılırsa masaüstüne bildirim.
- **Ajan tarayıcısı** ayrı ve geçici profil kullanır, sahibin Chrome'una dokunmaz.
- **Loglar:** hub logu temizlenir, denetim günlüğü yalnız yerelde, panoda "son 24 saatte uzaktan yapılanlar" listesi.
- **Yerel ağ kapısı** yalnız telefon erişimi açıkken dinler; eşleme 5 dakikalık pencerede, deneme sayısı sınırlı.

## Sahibe sorulan soruların tamamı

1. İlk telefon eşlenince bildirim sorusu (22), bir kez.
2. İlk çökmede rapor sorusu (41), bir kez.
3. Ana sürüm geçişinde güncelleme onayı (21).
4. 3.0'dan sonra telefondan terminale yazarken biyometri (26).

## Önerilen yanıtla kabul edilenler, güvenlik açısından altı çizilenler

- 4: CI'da "hepsine izin ver" seçeneği yok.
- 5: başka bilgisayara yeni ağ kapısı yok, yalnız SSH ve eşleşmiş bilgisayarlar.
- 17: bekleyen değişiklikler hiç kendiliğinden silinmez.
- 25: hesap değişince yalnız devir.
- 26: telefonda terminal yalnız okunur.
- 34: diğer bilgisayarlara arayüz erişimi varsayılan kapalı.

## Para ve kişi gerektiren kararlar (v3 başlarken uygulanır)

- 37: önce geçici bulut Mac (iş başına ödeme). Mac mini yalnız P0 ölçümü gerektirirse alınır.
- 44: P1'den itibaren 4. mühendis (CLI + hub istemcisi).

Bu ikisi plana yazıldı; kiralama ve işe alma v3 başlatılınca yapılır, şimdi bir şey harcanmaz.

## Ek karar: kopmayan bağlantı (24 Aralık 2026)

Sahip, konum değişse de bağlantının kopmamasını istedi. Bu yüzden 23 (05-S3) değişti:
- **Şifreli röle v2 betalarına alınır** (3.0'ı beklemez). Röle yalnız şifreli çerçeve görür, hub dışarı bağlanır, yeni açık kapı yok.
- Önce altyapı gerektirmeyen "kopma görünmesin" paketi (ağ değişimini dinleme, adres yarışı, oturum sürdürme `seq/ack`, diskte giden kutusu) v2'ye gelir.
- Röle için Cloudflare hesabı/dağıtımı sahibin hesabıyla yapılacağından, kurulum adımı sahibe bir kez sorulur.
- v3 hedefi: iroh tabanlı `faustian-net` (ayrıntı: `arastirma-baglanti/01-kopmayan-baglanti.md`).

## Ek karar: yalnız ücretsiz yöntemler (24 Aralık 2026)

Sahip, sesli mod ve bağlantı için yalnız tamamen ücretsiz yöntemler istedi. Ücretli servis ya da ücretli plan gerektiren hiçbir şey seçilmez. Ayrıntı: `14-sesli-mod-ve-baglanti-tr.md`.
- **Ses (STT):** yalnız cihazda. Apple dikte (`DictationTranscriber` / `SFSpeechRecognizer` tr-TR), ücretsiz modellerle whisper.cpp / faster-whisper, sabit cevap kümesi için Vosk.
- **Ses (TTS):** yalnız sistem sesleri: macOS'ta Yelda, Windows ve Android'in yerleşik Türkçe sesleri. Piper tr_TR ve XTTS dağıtılmaz, çünkü lisansları ticari kullanıma kapalı.
- **Kullanılmayanlar:** Soniox, Deepgram, Azure, ElevenLabs, OpenAI ve Gemini gerçek zamanlı API'leri. Bunlar belgelerde yalnız "kullanılmıyor" diye geçer.
- **Bağlantı:** LAN, n0'ın ücretsiz açık iroh röleleri, Cloudflare ücretsiz katmanı (Workers Free, `workers.dev`). Ücretli iroh planı ya da ücretli VPS rölesi yok. Ücretsiz kota dolunca röle o gün durur, LAN ve iroh ile devam edilir (14 §5).
- Araştırmadaki "ayda 5–19 $" ve "üretim röleleri" önerileri bu kararla düştü.
- Bu karar ses ve bağlantı içindir. Yukarıdaki para kararları (37 bulut Mac, 44 4. mühendis) olduğu gibi durur; sahip aksini söylerse yeniden bakılır.

## Ek karar: Cloudflare tüneli yedek olarak kalır (24 Aralık 2026)

Sahip, v2'deki Cloudflare tünelinin (hızlı tünel ve adlı tünel) v3'te de kalmasını onayladı. Telefon önce aynı Wi-Fi ve iroh ile bağlanır; ikisi de olmazsa Cloudflare tüneline düşer. Ücretsiz katman, yeni açık kapı yok. `acceptance/v2-parity.yaml` içindeki tünel satırları "korunur" olarak kalır.

**Cloudflare'i önceden hazırlama (24 Aralık 2026).** v2'de hızlı tünel eşleme anında açılıyor ve Cloudflare adresi DNS'e geç yayınladığı için 20 sn ile 2 dk arası bekleniyordu (v2 `extension/remote/methods/cloudflare.js` `whenResolvable`). v3'te yedek tünel isteğe bağlı olarak uygulama açılırken arka planda açılır; adres yayınlanınca saklanır. Yedeğe düşüldüğünde adres zaten çalışır. Ayar "Cloudflare yedeğini önceden hazırla": Kapalı / Yalnız telefon eşliyken / Her zaman (varsayılan: Yalnız telefon eşliyken). Bu ayar bir seçicidir (aşağıdaki ilke ve tablo). Ayarlar sayfasından, telefonun ayarlarından, `faustian phone prewarm <off|paired|always>` komutuyla ve MCP ile değiştirilir. Tünel ölünce yenisi arka planda açılır. Cloudflare 429 ile reddederse kullanıcıya söylenir. Adlı tünelde bu bekleme zaten yok.

## İlke: her otomatik seçimin elle seçeneği var (24 Aralık 2026)

Sahip: "bu seçme ve diğer tool işlerine önem ver." Bu bir ürün ilkesidir.

- **Elle seçenek.** Faustian'ın kendiliğinden yaptığı her seçimin görünür bir elle seçeneği vardır.
- **Kullanılan değer görünür.** Şu an kullanılan değer her zaman ekranda yazar.
- **Sessiz düşüş yok.** Zorlanan bir seçim başarısız olursa Faustian sessizce başka bir şeye geçmez. Nedenini söyler ve "Otomatik'e dön" önerir.
- **Birinci sınıf özellik.** Seçiciler sonradan eklenen ayrıntı değildir. Her birinin ölçütü ve testi vardır, ilgili her yüzeyde: UI, CLI, MCP ve telefon.

Kapsanan seçiciler:

| Seçici | Nerede | Madde |
|---|---|---|
| Bağlantı yolu: Otomatik (aynı Wi-Fi → iroh → Cloudflare), Yalnız aynı Wi-Fi, iroh, Cloudflare hızlı tünel, Cloudflare adlı tünel | Telefon ve bağlı bilgisayar başına. Masaüstü, telefon ayarları, `faustian phone route <id> <route>`. Rozet: "Wi-Fi", "iroh doğrudan", "iroh röle", "Cloudflare" | k1szsc, 53q4cd |
| Cloudflare yedeğini önceden hazırla: Kapalı, Yalnız telefon eşliyken, Her zaman | Bilgisayar başına. Ayarlar sayfası, telefon ayarları, `faustian phone prewarm`, MCP. Rozet: "Cloudflare hazır" / "hazırlanıyor" | k1szsc |
| Araç, hesap, model, efor, kip | Sohbet ve iş maddesi başına; start_agent ve CLI dahil | 0tp3s2, 79sv81, tyoqxi, 7yk7kf, dvvkc0 |
| Varsayılan model | Hesap başına | tyoqxi |
| Ses: STT motoru (Apple / whisper.cpp / Vosk) ve TTS sesi | Masaüstü, CLI ve telefon | ftzhrg, mxwbn9 |
| Ajan tarayıcısı ya da önizleme | — | n7aczp |
| Güncelleme kanalı | — | 6z0rqg, xgnyww |
| Bildirim kanalları | — | ftzhrg, c61vse |
| Düzen: adlı düzen / proje varsayılanı / hazır şablon (Izgara, Yığın, Odak) | Pencere ve proje başına; tek tuş, `faustian ui layout`, MCP | ccnvz3, dg59ey |
| Ray konumu: sol / sağ / gizli; alt çekmecenin yeri | Pencere başına; Ayarlar, `faustian ui`, MCP | ccnvz3 |
| Yoğunluk (sıkı / rahat), yazı boyutu, tema (tek token dosyası) | Kullanıcı başına; Ayarlar, CLI, MCP | m2d5mg |
| Yüzey türü: web adası / GPUI | Panel türü başına; geliştirici seçeneği, düzenleri bozmaz | ccnvz3 |
| Ajanın çalıştığı yer: Bu bilgisayarda / Konteynerde (yalıtılmış) | Sohbet başına; yeni ajan penceresi, `faustian start --in`, start_agent, telefon | 6mzdqh |
| Docker motoru: Docker Desktop, OrbStack, Colima, Podman, uzak (Bilgisayarlar altındaki sunucu) | Bilgisayar başına; Ayarlar, `faustian docker engine`, MCP, telefon | e6tthf |
| Worktree başlangıçta: Otomatik (varsayılan; gerekirse kendisi açar) / Aynı klasör / Yeni worktree (yeni dal) / Var olan worktree | Sohbet başına; yeni ajan penceresi, `faustian start --worktree`, start_agent, telefon | tn8v3t |
| Worktree sohbet kapanınca ya da devredilince: Sor / Tut / Temizle (varsayılan Sor) | Proje ve sohbet başına; Ayarlar, CLI, MCP, telefon | frab1w |

Cloudflare tüneli kalır (yukarıdaki ek karar). Bütün seçicilerin listesi ve yüzeyleri `selectors.yaml` tablo testiyle denetlenir (0tp3s2).

## İlke: her limit her yerden ayarlanır (24 Aralık 2026)

Sahip: "Her limit kullanıcı tarafından her yerde ayarlanabilir ve MCP'den Faustian'a yapması da söylenebilir."

- **Tek kayıt.** Bütün limitler faustiand'daki tek bir kayıtta durur. Tam tablo plan/18'dedir.
- **Her yerden ayarlanır.** Ayarlar, `faustian limit get/set/reset/history`, telefon ve MCP `get_limits` / `set_limit` aynı kayda yazar.
- **Görünür ve korumalı.** Şu anki değer ve varsayılan her yerde görünür. Aralık dışı değer, aralık söylenerek reddedilir.
- **Ajan kendine fazlasını veremez.**
  - MCP'den sıkılaştırma ve nötr değişiklik hemen uygulanır.
  - Sahibi koruyan bir limitin gevşetilmesi için sahibin kartta onayı gerekir. Kartın yerine "sahip bu sohbette tam olarak bunu yazdı" denetimi de geçer (plan/18 §4).
  - Güvenlik limitlerinde (eşleme, süre dolması, otomatik onay, dosya erişimi, çökme raporu gönderimi) her zaman kart gerekir.
- **Geri alınabilir.** Her değişiklik limit geçmişine yazılır ve geri alınabilir.
- **Madde:** `0zx3k0`.

## G0 kararı: başla (24 Aralık 2026)

Sahip, v3'ün bugün, Faustian v2 beta.22 yayınlandıktan hemen sonra başlamasına karar verdi. P0 maddeleri o anda taslaktan çıkarılıp ajanlara verilir (plan/15'teki atamalarla). Takvim, ilk günün ölçülen ajan hızıyla yeniden hesaplanır.

## Karar: Faustian editörsüz, yalnız CLI ile tam çalışır (24 Aralık 2026)

Sahip: "cliye çok önem ver, faustian tek başına editörsüz cli üstünden de çalışabilsin aynı özelliklerle."

- **Editörsüz kurulum.** Pencere paketi olmadan yalnız `faustian` + `faustiand` kurulabilir: macOS, Linux (sunucu dahil) ve Windows.
- **Aynı özellikler.** Editörde yapılan her şey CLI'den de yapılır. Bunlara şunlar dahil:
  - ajan başlatma, model/effort/mod seçimi, sohbet okuma/yazma/izleme, onaylar
  - hesaplar ve limitler, projeler/işler, Pano
  - telefon eşleme (terminalde QR), bağlantı yolu ve Cloudflare ön hazırlığı
  - bilgisayarlar, işler/zamanlayıcı, notlar, ses modu (yerel STT/TTS), güncelleme
- **Etkileşimli kip.** `faustian` tek başına çalıştırılınca bir terminal arayüzü (TUI) açılır: sol listede ana sohbetler (alt ajanlar altında), sohbet görünümü, onay kartları ve dürüst durumlar.
- **Görsel istisnalar.** Önizleme gibi görsel özellikler CLI'de dosya/yol çıktısı ya da `faustian ui <panel>` ile tarayıcıda açılarak karşılanır. İstisnaların listesi yazılıdır, sessiz eksik yoktur.
- **Kapı.** G4 eşitlik kapısı (`acceptance/v2-parity.yaml`) her satır için bir "CLI" sütunu taşır. Editörsüz uçtan uca hat (yalnız `faustiand` + `faustian`, pencere yok) her PR'da üç işletim sisteminde koşar.
- **Sunucuya yalnız CLI kurmak yeter.** Sahip: "bir servere faustian cli kurmam yeterli olabilsin." Ekranı olmayan bir Linux sunucusunda tam Faustian şunlarla kurulur:
  - **Kurulum.** Tek komutla kurulur: `curl … | sh` ya da paket (deb/rpm/brew). Alfada "tek komut, iki dosya" gelir: statik Rust `faustian` ve imzası denetlenen tek dosya `faustiand` (Node SEA); adaptörler (`faustian tools install`) aynı Node'u paylaşır; Alpine musl derlemesi CI'da. Rust hub'a geçişten sonra hub da statik Rust olur ve kurulum tek ikiliye iner (bkz. 'Karar: hub dili').
  - **Servis.** `faustian service install` komutu `faustiand`'ı sistem servisi yapar (systemd/launchd/Windows hizmeti). Servis yeniden başlatmada açılır, kendini günceller ve günlüğü `faustian logs` ile okunur.
  - **Ajan CLI hesapları.** Ajan CLI'larının hesapları ekransız eklenir: cihaz kodu ya da bağlantı ile giriş (`faustian account add <araç>`). Gerekirse ajan CLI'larını da kurar: `faustian tools install`.
  - **Telefon.** Terminalde QR gösterilerek doğrudan sunucuya eşlenir.
  - **Bağlantı.** Bağlantı yolu seçicisi (iroh / Cloudflare / LAN) sunucuda da aynıdır, açık port gerekmez.
  - **Masaüstü.** Masaüstü editör ya da başka bir CLI, sunucuyu "Bilgisayarlar" altında bağlar ve oradaki sohbetleri yerel gibi kullanır.
  - **Test.** Kabul testi temiz bir Linux sunucusunda (Docker, ekransız) koşar: kurulum → servis → hesap → ajan sohbeti → telefon eşleme → masaüstünden bağlanma. Bu hat her PR'da çalışır.

## Karar: Docker, Git ve worktree yönetimi birinci sınıf (24 Aralık 2026)

Sahip: "v3'te docker yönetimine de önem ver", "ve git", "worktree ayrıca". Üçü de ayrı bir akış olarak, seçici ilkesi ve CLI kararıyla birlikte (editör, CLI, MCP, telefon; editörsüz sunucuda da) yapılır. v2'deki her şey (PRV-07, SEC-12, KOD-05 ve git/worktree satırları) korunur; aşağıdakiler onun üstüne gelir.

**Docker**
- Konteyner, imaj, volume, ağ: listele, başlat/durdur/yeniden başlat, sil (onaylı), incele, canlı log ve istatistik, olay akışı, temizlik.
- Compose: proje ve servis başına up/down/restart/build/pull, servis sağlığı, portlar ve ortam değişkenleri (sırlar gizli).
- Motor seçici: Docker Desktop, OrbStack, Colima, Podman, uzak Docker (Bilgisayarlar altındaki bir sunucu). Kullanılan motor görünür.
- Konteyner içinde terminal ve dosya gezme; ajanın konteyner içinde çalışması bir seçici: "Bu bilgisayarda" / "Konteynerde (yalıtılmış)". Dev container (`devcontainer.json`) desteği.
- Ajan araçları (MCP): okuma serbest; silme, durdurma, imaj itme gibi yıkıcı işler onay ister (onay kuralı hub'da).
- CLI: `faustian docker …` her işlem için, JSON çıktılı.

**Git**
- Durum, fark, satır/hunk seçerek stage, commit, amend, branch, checkout, merge, rebase, cherry-pick, stash, tag, log ve grafik, blame, dosya geçmişi.
- Çakışma çözme ekranı (üç yönlü) ve ajana "bu çakışmayı çöz" deme.
- Sohbet başına değişiklik özeti: ajanın bu turda neyi değiştirdiği, dosya dosya kabul/geri al.
- PR: aç, durumunu ve CI kontrollerini gör, yorumları oku, birleştir (`gh` üzerinden; GitHub dışı uzaklar için düz git).
- Push, force push, branch silme ve geçmişi yeniden yazma her zaman onay ister; ajan bunları sorarak yapar.
- Ajan commit'lerinde ortak yazar satırı ve hangi sohbetin yaptığı.
- CLI ve MCP: `faustian git …` ve ajan araçları.

**Worktree**
- Ajan başlatırken seçici: "Aynı klasör" / "Yeni worktree (yeni branch)" / "Var olan worktree". `start_agent`, `faustian start --worktree`, telefon ve yeni ajan penceresi aynı seçeneği taşır.
- Worktree listesi: hangi sohbet hangi worktree'de, branch, kirli mi, ana dalın kaç commit gerisinde/önünde.
- Tek tuşla: ana dala birleştir, PR aç, sil. Silmeden önce kaydedilmemiş iş ve itilmemiş commit uyarısı.
- Sohbet kapanınca ya da devredilince worktree ne olacak: Sor / Tut / Temizle (seçici, varsayılan Sor).
- Worktree başına port ve önizleme ayrımı; aynı projede paralel ajanlar birbirinin sunucusunu ezmez.
- Sol listede ve Pano'da sohbetin worktree/branch rozeti.
- CLI ve MCP: `faustian worktree list/new/merge/pr/rm`.
- **Docker eklentisi yerine yerleşik (24 Aralık 2026).** Sahip: "yerleşik olsun." v2'nin "Docker eklentilerini kur" komutu v3'te yok. VS Code Docker eklentisinin işlevleri yerleşik Docker sayfasında (by65mt) ve `faustian docker` komutunda. Eşitlik satırı DGW-03.
- **Worktree kendiliğinden açılır (24 Aralık 2026).** Sahip: "worktree yeni olacaksa yeni worktree açsın", "seçecek worktree yoksa bizi uğraştırma açtırmak için." Başlangıç seçicisine dördüncü ve varsayılan seçenek eklenir: **Otomatik**.
  - Klasörde başka çalışan ajan yoksa ve iş ayrı dal istemiyorsa aynı klasörde çalışır.
  - Başka bir ajan aynı klasördeyse ya da iş ayrı dal istiyorsa (proje maddesi, PR işi), Faustian yeni worktree'yi ve yeni dalı soru sormadan kendisi açar. Açtığı yeri sohbette ve rozette söyler.
  - Seçilecek uygun bir worktree yoksa kullanıcıya "worktree aç" diye iş düşmez. Bu durumda Faustian onu kendisi açar.
  - Elle seçim (Aynı klasör / Yeni / Var olan) her zaman durur. Zorlanan seçim başarısız olursa sessizce başka bir şeye geçilmez (seçici ilkesi).

## Karar: hub dili (24 Aralık 2026)

Sahip, hakem kararını (`plan/tartisma/hub-hakem-karari.md`) onayladı: **"tamamdır en iyisini seç".** Sahibin ölçütü: "v3de tam anlamıyla herşeyi çalışır bir alfa sürüm bekliyorum."

1. **Alfa:** `faustiand` = Node SEA, yani kanıtlanmış Node hub. HUB-14 oturumları JS'ten JS'e taşır.
2. **İlk günden Rust.** Şunlar baştan Rust yazılır:
   - `faustian` CLI, `faustian-mcp`, `faustian-term`;
   - `faustian-net` (iroh, alt süreç);
   - `faustian-proto` ve `faustian-link`;
   - şema üretimi (JS + Rust);
   - kâhin düzeneği;
   - Rust hub iskeleti (`hub-*` crate'leri).

   Rust hub, editör gözden geçireninden pay almaz.
3. **Kâhin testleri:**
   - v2'nin hub'a soketten bağlanan bütün kara kutu testleri değiştirilmeden `--hub=node|rust` ile koşar.
   - Kalan ~30 birim test Rust testine ya da altın dosyaya çevrilir (kripto: `remote-vectors.json`).
   - Ekransız uçtan uca hat ve `v2-parity.yaml`'ın CLI sütunu da kâhinin parçasıdır.
4. **Geçiş kriteri.** Hepsi birden tutmalı:
   - kâhin %100 yeşil, üç işletim sisteminde ve ekransız Linux'ta;
   - iletim tablosu boş;
   - H-B5 ve bellek bütçeleri tutuyor;
   - Rust hub, sahibin günlük kullanımında en az 3 ardışık Preview sürümü boyunca gölgede ve sıfır gerilemeyle çalıştı.

   O zamana kadar Rust hub yalnız CI'da ve bayrakla açılır. Kriter alfadan önce tutarsa alfa Rust ile çıkar.
5. **Boru devri (D7)** Rust hub ile gelir. Alfada v2 ile eşit kalır: ajan güncellemede yeniden başlar ve devam eder.

- **Karışık hub yok.** Alfa ve sonraki sürümler hiçbir zaman karışık (Rust + Node çocuk) ya da boğma düzenli hub ile çıkmaz. Geçiş tek seferdir.
- **Ekransız kurulum.** Geçişe kadar "tek komut, iki dosya"dır.
- **Maddeler:**
  - kâhin düzeneği: `w0mzyq` (P0, G0'ı bekletir);
  - Rust hub iskeleti ve paralel port: `2mwct1` (P1, kritik yol dışı);
  - gölge çalışma: `hx3jx4`;
  - hub geçiş kapısı: `prjv9c` (Kapı H);
  - geçişin yayını ve Node hub'ın kaldırılması: `638v8a` (eski 'modül modül' maddesi yeniden tanımlandı).

## Karar: esnek arayüz (24 Aralık 2026)

Sahip, arayüzü bugünkü planda fazla katı buldu: "en çok 6 bölme", yalnız Izgara/Yığın/Odak ve sabit boyutlar kalkıyor. Bu kararın teknik ayrıntısı plan/03'ün Türkçe ve İngilizce derin dosyalarında, "Sahip kararı: esnek arayüz" bölümünde.

- **Serbest yerleştirme.**
  - Her panel sürüklenip her yere bırakılır: sohbet, editör, terminal, önizleme, Docker, Git ve diğerleri.
  - Yatay ve dikey bölme ile sekme grupları vardır.
  - Panel yeni pencereye ya da ikinci monitöre koparılır.
  - Ray solda, sağda ya da gizli olabilir. Alt çekmece taşınabilir.
  - Izgara, Yığın ve Odak hazır şablon olarak kalır.
  - Madde: `ccnvz3`.
- **Sabit 6 bölme sınırı yok.**
  - Bölme sayısı kullanıcının ayarladığı bir limittir: `ui.maxPanes` (plan/18).
  - Görünmeyen sohbetler uyur, bu yüzden bellek yine sınırlıdır. Canlı ada sayısı `ui.liveIslands` ile ayrıca sınırlıdır.
- **Kayıtlı düzenler.** Adlı düzenler, proje başına varsayılan düzen ve tek tuşla geçiş. Madde: `dg59ey`.
- **Düzen betiklenebilir.**
  - CLI: `faustian ui layout save/load/list/apply`.
  - MCP araçları: `list_layouts`, `apply_layout`, `save_layout`. Ajan arayüzü yeniden düzenleyebilir.
  - Sahibin düzenini silmek ya da üstüne yazmak kart ister.
- **Özelleştirme.**
  - Her kısayol yeniden eşlenir.
  - Yoğunluk sıkı ya da rahat olabilir; yazı boyutu ayarlanır.
  - Kullanıcı temaları tek token dosyasından yüklenir.
  - Madde: `m2d5mg`.
- **Yüzey seçimi değiştirilebilir.**
  - Düzen, panelin kimliğini ve türünü saklar; çizim yolunu saklamaz.
  - Bir yüzey ileride web adasından GPUI'ye (ya da tersine) geçse de kayıtlı düzenler bozulmaz.
- **Seçiciler.** Yukarıdaki seçici tablosuna ve `0tp3s2`'ye eklendi.

**Takip (yıldız) ve Önemli bayrağı.** v2 beta.22 bunları ekliyor:
- takip edilen sohbetler sol listenin en üstünde "Takipte" grubunda durur;
- Önemli bayrağı taşıyan sohbetler önce sıralanır;
- yıldız ve bayrak telefonla eşitlenir;
- Link işlemleri, `list_chats` alanları ve MCP `set_chat_flag` gelir;
- CLI: `faustian chat star|unstar|flag|unflag`.

v3'te karşılıkları:
- eşitlik satırları SOH-23…26;
- ölçütler: `kji5r2` (sol liste), `j2czny` (TUI), `8638q4` (telefon), `g19yb1` (MCP), `r88avc` (CLI).


**Referans makine alınmayacak; ölçüm küçük tutulacak (sahip kararı, 2026-12-24).** Sahip, ölçüm için donanım alınmasını ve gece koşan referans makine düzeneğini reddetti. Buna göre:
- R-mac, R-win ve R-linux alınmıyor; ayrı sürüm Mac mini'si de alınmıyor (soru 37 ve 47'nin cevabı artık "hayır").
- Ölçümler sahibin bu Mac'inde, makine sakinken elle koşulur. Windows ve Linux için yalnız ücretsiz CI kullanılır, o da varsa.
- "Üç referans makinede 7 gece üst üste" koşulu G2 kapısından kalkar. Bütçeler hedef olarak kalır; kapı, sahibin makinesindeki tek koşudur.
- Hiçbir ajan sahibe donanım ya da ücretli hizmet alımı önermez.

## Karar: CDLA-Permissive-2.0, yalnız kök sertifika paketleri için (24 Aralık 2026)

Sahip, v3 kararlarını koordinatöre bıraktı ("her şeye iznin var, benden neden izin bekliyorsun"). Bu yetkiyle koordinatör kararı:

- `webpki-roots` ve `webpki-root-certs` paketlerinin lisansı CDLA-Permissive-2.0'dır (Mozilla kök sertifika verisi; serbest veri lisansı, copyleft değil). Bu lisansa **yalnız bu iki paket için** izin verilir.
- Genel lisans kuralı değişmez: GPL/AGPL yok; başka her yeni lisans ayrıca karara bağlanır.
- Kaynak: q2xhk8 incelemesi (PR #130). Üretim `faustian-net` (BAG-22) aynı istisnayı taşır.

## Karar: v2 koruma sürümü (xbk5ff) için üç nokta (24 Aralık 2026)

Koordinatör kararı, sahibin devrettiği yetkiyle. Bağımsız inceleme (PR #135, #136) sürüyor; inceleme aksini gösterirse bu kararlar yeniden açılır.

1. **`owner.json` tek başına yeter.** v2, `owner.json` `faustian3` diyorsa `faustiand.lock` tutulu olsun olmasın çekilir; okunamayan `owner.json` da çekilme sayılır. Plandaki "kilit tutuluyorsa" koşulu kalkar. Gerekçe: şüphede v2 hiçbir şey yapmaz. Şart: kullanıcı v2'ye geri dönebilmelidir; geri dönüş yolu incelemede ayrıca doğrulanır.
2. **Dışa aktarma bir listedir.** Hub anahtarı, eşleşmiş telefonlar (`remote/*`), ajan oturumları (`accounts/`), önbellekler ve işlerin `runs/` klasörleri dışarıda kalır. Şart: `export.json` dışarıda bırakılanları adıyla sayar; sessiz eksik olmaz.
3. **Plan tablosunda olmayan üç v2 ayarı** (`faustian.voice.enabled`, `chats.closeHandedOver`, `chats.flatList`) v3'e aynı anlamla taşınır. Dayanak: "her v2 özelliği hâlâ çalışıyor" ilkesi.

4. **Yayın kuralı (PR #135 incelemesinden).** Koruma sürümünden eski v2 kurulumlarında hiçbir koruma yoktur. Bu yüzden hiçbir 3.x sürümü, koruma sürümü yaygınlaşana kadar v2'nin okuduğu sürüm listesine konmaz; v3 ön sürümleri ayrı bir akıştan (Preview) dağıtılır. "Yaygınlaştı" eşiği ve nasıl ölçüleceği ilk açık v3 derlemesinden önce yayın maddesinde yazılı olmalıdır (inceleme önerisi: kurulumların %80'i).

## Karar: NCSA lisansı, yalnız fuzz çalışma alanlarındaki `libfuzzer-sys` için (24 Aralık 2026)

Koordinatör kararı, sahibin devrettiği yetkiyle (koordinatör: Çakır Sefer). Kaynak: c82jnn incelemesi (PR #145).

- `libfuzzer-sys` paketinin lisansı `(MIT OR Apache-2.0) AND NCSA`'dır. NCSA (University of Illinois/NCSA Open Source License) serbest bir lisanstır, copyleft değildir; LLVM'in libFuzzer kodundan gelir.
- Bu lisansa **yalnız `libfuzzer-sys` için ve yalnız fuzz çalışma alanlarında** izin verilir. Fuzz hedefleri test aracıdır; ürünle birlikte dağıtılmaz, bu yüzden ürünün NOTICE dosyasına girmez.
- Şart: her fuzz çalışma alanı kendi `deny.toml` dosyasını taşır (S4 listesi + yalnız `libfuzzer-sys` için NCSA istisnası) ve CI'da `cargo deny check` bu çalışma alanında da koşar. Lisans denetiminin dışında kalan çalışma alanı olmaz.
- Genel lisans kuralı değişmez: GPL/AGPL yok; başka her yeni lisans ayrıca karara bağlanır.

## Karar: seçmeli geri almada iki anlam seçimi (mnn733, 24 Aralık 2026)

Koordinatör kararı, sahibin devrettiği yetkiyle (koordinatör: Çakır Sefer). Kaynak: PR #146 ve bağımsız incelemesi. Bunlar deneme (S4-b) için geçerlidir; üretim maddesi (`egez71`) başlarken yeniden bakılır.

1. **`KeepLater`: tamamı yeniden yazılmış düzenleme geri alınmaz.** Sonraki ajan, geri alınmak istenen düzenlemenin metninin tamamını yeniden yazmışsa o düzenleme hiç geri alınmaz ve `UndoReport::kept` ile bildirilir. Metnin bir kısmı hâlâ görünüyorsa geri alınır. Plandaki "yalnız hâlâ görünen kısımları reddeder" cümlesiyle uyumludur.
   - Bilinen sınır: kısmi yeniden yazımda A'nın sildiği metnin tamamı geri gelir; özgün satır sonraki ajanın satırının yanında yeniden belirir. Kullanıcıya inceleme arayüzünde gösterilmelidir.
2. **"İçine eklenmiş" bağımlılığı metnin şimdiki yerine göre sayılır.** Kullanıcının bir hunk'ın içine yazdığı metnin içine yazan ajan da o hunk'ın bağımlısı sayılır. Bu, planın sözünden geniştir.
   - `Refuse` (varsayılan) kipinde etkisi yalnız fazladan bir sorudur.
   - `Cascade` kipinde etkisi: A reddedilince, yalnız kullanıcının metninin içine yazmış olan C ajanının düzenlemesi de geri alınabilir. Bu yüzden `Cascade` hiçbir yerde varsayılan olmaz ve geri alınanlar her zaman `UndoReport::cascaded` ile kullanıcıya bildirilir.
3. **Modellenmeyen:** plandaki "başka bir ajan ya da hâlâ Bekleyen başka bir değişiklik kümesi" ayrımı `kod_text`'te yok; kullanıcı olmayan her yazar engeller. Hunk durumuna göre süzmek inceleme katmanının (`mx7ft0`) işidir.

## Karar: sıra bağları gerçek bağımlılık değil; jb9f44 ve zna5th hemen başlar (25 Aralık 2026)

Koordinatör kararı, sahibin verdiği yetkiyle (koordinatör: Düdüklü Vahit). Sahibin sorusu üzerine madde dosyalarındaki `blockedBy` alanları plan tablolarındaki "bağlı" sütunuyla karşılaştırıldı.

- Bölme sırasında (plan/15 Tur 3) "sıralı" işlere, sırada önce gelen kabın bütün alt işleri engel olarak yazılmış. Bunların bir kısmı gerçek bağımlılık değil.
- **jb9f44 (ED-S4-11, ölçüm takımı):** planda yalnız ED-S4-06 ve ED-S4-08'e bağlı; ikisi de `v3`'te. S1 (web adası) maddelerine bağı kaldırıldı.
- **zna5th (S2, ekran okuyucu):** yalnız UI-S2.4 odak devrine (UI-S1.7) bağlı; öteki alt işler yalnız UI-S1.1'e bağlı. UI-S2.4 açık kalacak şekilde başlatıldı.
- **Gerçek bağımlılıklar değişmedi:** wqeph2 (köprü, üç barındırıcıya bağlı), ondan sonra h5mf9j, 8vqsp0, psd1cs, yf99c9, y78ybh; j42x8a (ED-S4-13, S1'e bağlı) ve z68jk3 (ED-S4-01…13'e bağlı).

## Karar: denemelere bağlı olmayan işler G0'ı beklemeden başlar (25 Aralık 2026)

Sahibin talimatı (koordinatör sohbeti, 25 Aralık): "diğer kısımlarda da bağımsız şeyler var mı bak, boş kaldıkça bas." Uygulama kuralı (koordinatör: Düdüklü Vahit):

- Bir P1 maddesi G0 kapısından önce ancak şu üç koşulla başlar: (1) `blockedBy` listesindeki her madde bitmiş, (2) arayüz yığını (S1–S3) ve editör çekirdeği (S4) denemelerinin henüz verilmemiş kararına dayanmıyor, (3) hesaplarda boş kapasite var. P0 işleri her zaman önce gelir.
- İlk başlatılan: **s0dggk** (`faustian-proto` crate'i; hub/CLI tarafı, engeli vs799w kabul edildi).
- Aynı gün başlatılanlar: **vymb19** (faustiand yaşam döngüsü) ve, sahip D işini sorunca, **k4asqg** (Tasarım: bütün ana ekran ve durumlar; madde 'bağımsız' türünde). Kapı D-G (yz9pm4) yine sahibin onayını bekler.
- Sıradaki adaylar: vmsjzd (s0dggk bitince; aynı crate), kzejng, 0mf43w (k4asqg ilk ekranları verince). GPUI penceresi, web adası ve editör görünümü isteyen P1/P2 işleri G0'ı bekler.

## Karar: `Apache-2.0 WITH LLVM-exception` yalnız `target-lexicon` için (25 Aralık 2026)

Koordinatör kararı, sahibin verdiği yetkiyle (koordinatör: Düdüklü Vahit). Kaynak: PR #124 (a155pd, Linux ada barındırıcısı).

- `target-lexicon` paketinin lisansı `Apache-2.0 WITH LLVM-exception`. LLVM istisnası Apache-2.0'a yalnız izin ekler, yükümlülük eklemez; copyleft değildir.
- Paket yalnız derleme betiklerinde kullanılıyor (gtk-rs `-sys` → system-deps → cfg-expr → target-lexicon), hiçbir ikiliye bağlanmıyor. Bu tanım bağımsız incelemede doğrulanacak; doğru çıkmazsa karar yeniden ele alınır.
- İzin `deny.toml`'da yalnız bu paket için istisna olarak durur; genel izin listesine girmez.

## Karar: ajan sayısı sınırı kalktı; dört bağımsız P1 işi daha başladı (25 Aralık 2026)

Sahibin talimatı (koordinatör sohbeti, 25 Aralık): "Sınırsızsın." Koordinatör (Düdüklü Vahit) bunu "aynı anda çalışan ajan sayısında sınır yok" diye uyguluyor; önceki üç koşul (engeller bitmiş, verilmemiş deneme kararına dayanmıyor, hesapta yer var) aynen geçerli.

- **kzejng** (inceleme defteri v1 ve `changes.*` işlemleri; engeli mnn733 birleşti).
- **c1ef6v** (Rust çalışma alanı, lisans kuralları, performans CI). T2 yalnız GitHub'ın koşucularında çalışır; referans makine yok ve alınmayacak.
- **rmt1nm** (Test T-1.1 + T-1.2: CI şeritleri ve test kuralları).
- **6z0rqg** (güncelleyici: imzalı akış, kanallar, sürdürülebilir indirme). Yalnız test anahtarlarıyla; gerçek kök/sürüm anahtarı üretilmez, anahtar töreni sahibindir, sürüm ya da etiket çıkarılmaz. Maddedeki hesap (Altay Gmail) sınırda olduğu için Altay EA Claude'da çalışıyor.
- Başlatılmayanlar: sonraki aşamaların engelsiz görünen maddeleri (ör. qkzqje, nhnx10, e0dch9, T-2.x testleri); bunların gerçek ön koşulları henüz ortada yok.

## Karar: `0BSD` lisansı izinli; gece işleri v3 varsayılan dal olana kadar elle tetiklenir (25 Aralık 2026)

Koordinatör kararı, sahibin verdiği yetkiyle (koordinatör: Düdüklü Vahit). Kaynak: c1ef6v (PR #156).

- `0BSD` hiçbir yükümlülük getirmez (atıf şartı bile yok); copyleft değildir. Genel izin listesine girer. Şu an `interprocess` üzerinden gelen `doctest-file` ve `recvmsg` paketlerinde görülüyor (`spikes/cdm56e`).
- GitHub `schedule` yalnız varsayılan dalda (`main`, v2) çalışır; `main`'e dokunulmaz. Bu yüzden T2 gibi gece işleri v3'te `workflow_dispatch` ile elle tetiklenir. "Her gece çalışıyor" kutuları v3 varsayılan dal olana kadar açık kalır.

## Karar: Windows boru adının özeti (25 Aralık 2026)

Koordinatör kararı, sahibin verdiği yetkiyle (koordinatör: Düdüklü Vahit). Kaynak: PR #155 (vymb19) ile PR #164 (vmsjzd) boru adını farklı türetiyordu; plan/05 §2.2 yalnız v2'nin `platform.js:23-29` kuralına atıf yapıyor.

- Veri kökü değiştirilmemişse (varsayılan) ad, v2'nin `hubSocket()` kuralıyla bayt bayt aynıdır (özet ev klasöründen); böylece v2 istemcileri hub'ı bulmaya devam eder. Bunu v2'nin kendi çıktısıyla karşılaştıran bir test gösterir.
- Veri kökü `FAUSTIAN_HOME` ile değiştirilmişse özet veri kökünden alınır; aynı kullanıcının iki ayrı veri kökü (testler, CI) Windows'ta çakışmaz.
- Kuralın tek sahibi `faustian_link::discover`'dır; hub tarafı (`faustian-hub-life`) aynı işlevi kullanır, kendi kopyasını tutmaz. Preview ayrımı `-preview` ekiyle sürer.

## Karar: inceleme defteri v1 biçim seçimleri (25 Aralık 2026)

Koordinatör kararı, sahibin verdiği yetkiyle (koordinatör: Düdüklü Vahit). Kaynak: kzejng (PR #159), yazarın raporundaki dört yorum ve bağımsız incelemenin önerileri (Uşak 81, Opus 5.5).

- **Enum'lar:** `kind`, `state`, `mode`, `diffAlgo` kapalıdır; yeni değer `v` 2 ister. Yalnız gösterim için kullanılan enum'lar (`source`, `eol`, `by.kind`, `verb`, `reason`, `attribution`) açıktır; bilinmeyen değer "other" olarak okunur, defter hasarlı sayılmaz. Böylece her yeni gösterim değeri biçim sürümünü zorlamaz.
- **Yollar:** defterde `\` içeren yol reddedilmez (Unix'te geçerli bir dosya adı karakteridir). Ret yalnız Windows'ta yol çözülürken yapılır (`:` ve aygıt adları gibi).
- **`edit` yetkisi** ajanlarda varsayılandır. Şart: hizmet, ajanın proje argümanını kendi projesiyle sınırlar ve hassas dosya listesini uygular. `changesDecide` ajanlarda varsayılan değildir.
- **`editor.apply` aralıkları** şimdilik UTF-8 bayt ofsetidir (geçici). MCP aracı çıkmadan önce ajanlar için metne çapalı biçim (`oldText`/`newText`) eklenir.
- **`attribution`:** alan yoksa "bilinmiyor" demektir. Okuyucu `"unknown"` değerini yok sayılmış gibi okur, yazıcı bu değeri yazmayı reddeder.

## Karar: tasarım kapısı D-G geçti (25 Aralık 2026)

Sahibin kararı. Sahip tasarım klasörünü açtırdı ve sohbette şunu yazdı: "tamam onayladım tasarımı da yap artık". Kapı maddesi: yz9pm4.

Sahip ayrı bir seçim bildirmedi; onay, önüne konan önerilerle birlikte alınmış sayıldı (bu okuma koordinatöründür: Düdüklü Vahit). Sahip sonradan birini değiştirirse o satır değişir, tasarım turu yeniden açılmaz:

- **Pano:** A (bekleyen iş en üstte).
- **Koyu yüzey:** nötr. Sıcak koyu belirteç setinde kalır, varsayılan değildir.
- **Klavye:** `design/KLAVYE.md` "Plandan ayrılanlar" bölümündeki 19 satır çizildiği gibi geçerlidir; plan/03 ile çeliştiği yerde `design/KLAVYE.md` esastır. Tuş tablosu veri olarak tutulur (h5mf9j), tek satırı değiştirmek kod değişikliği istemez.
- **Adlar:** `design/DEVIR.md` bölüm 5'teki 13 sınır adı, üç ayar anahtarı ve CLI komut adları çizildiği gibi kullanılır.
- **Etkileşim:** tasarım sistemiyle gelen genel hover ve basılı kuralları (0mf43w) onayın içindedir.

Onaydan sonra tasarım değişikliği yine sahibin onayıyla olur. Sahipten inceleme notu gelmedi; `design/notes.md` açılmadı (açık madde 0).

## Karar: arayüz yapımı D-G onayıyla başladı; adaya bağlı olmayan kısım G0'ı beklemez (25 Aralık 2026)

Koordinatör kararı, sahibin verdiği yetkiyle (koordinatör: Düdüklü Vahit). Sahip D-G onayında "tasarımı da yap artık" dedi.

- **cbs19b** (beta için ekran görüntüleri) başladı; yalnız D-G'ye bağlıydı.
- **v57vpn** (fa-ui crate'i, lint, belirteç hattı, i18n) başladı. Maddenin 3d71k6'ya (ada yöneticisi) bağı yalnız UI-1.3'ün "adalara canlı tema geçişi" yarısı içindir; o yarı 3d71k6 birleşene kadar açık kalır, madde o zamana dek `done` olabilir, `accepted` olamaz.
- **Risk, bilerek alındı:** G0 denemeleri (S3, sürücü, dondurma, odak) sürüyor. G0 arayüz yığınını değiştirirse v57vpn'in yerel (GPUI) kısmı yeniden yazılır. Belirteç hattı, lint kuralı ve metin tabloları yığından bağımsızdır.
- 3d71k6'ya bağlı diğer arayüz maddeleri (ydm9g7, 9k7wqw, 6ywhky, gymy0f, 00fyzh, 3n1by1) sıralarını bekler.

## Karar: güncelleyicide anahtar iptali sonrası kurallar (25 Aralık 2026)

Koordinatör kararı, sahibin verdiği yetkiyle (koordinatör: Düdüklü Vahit). Kaynak: 6z0rqg (PR #158), bağımsız incelemenin ikinci turu (Uşak 90, Fable 5.2), bulgu B6 ve B7. Sahibin 39, 40 ve 44 numaralı kararlarını tamamlar, değiştirmez.

- **Sıra numarası tabanı anahtara bağlıdır.** İstemci, kanalın `seq` tabanını onu koyan imza anahtarının kimliğiyle saklar. Kök imzalı yeni anahtar listesinde o anahtar kanal için artık geçerli değilse (iptal, çıkarılmış ya da `notAfter` geçmiş) taban sıfırlanır; geçerli bir anahtarla doğrulanan ilk besleme yeni tabanı koyar. Böylece çalınmış bir anahtarın en büyük `seq` ile yayımladığı tek besleme kanalı kilitleyemez; kaçırılmış bir yıllık anahtar yenilemesi tek yeni listeyle toparlanır.
- **Sürüm tabanı hiç sıfırlanmaz.** Kurulu sürümün altına dönmeme, `minFrom` ve kötü sürüm listesi anahtar değişse de geçerlidir.
- **Anahtar listesinin de ömrü vardır.** `keys.json` kök imzalı `generated` ve `expires` taşır; aradaki süre en çok 400 gündür (yıllık yenileme artı pay). Süresi geçmiş liste reddedilir. Sonuç: kök anahtarla yılda en az bir imza gerekir; bu, törenin yıllık tekrarıdır ve sahibin işidir.
- **İstemcide gömülü en küçük liste seri numarası vardır.** Yayın hattı her sürümde bu sabiti koyar; daha eski bir anahtar listesi, durum dosyası olmayan yeni kurulumda da reddedilir.
- **Açık iş:** `keys.json`'ı donanım anahtarıyla imzalama yolu (PKCS#11) törenden önce yazılmalıdır; ayrı madde olarak açılacak, REL-1.4 ona bağlı kalır.

## Karar: ada kaynak adresi `.localhost` altına taşınır (25 Aralık 2026)

Koordinatör kararı, sahibin verdiği yetkiyle (koordinatör: Düdüklü Vahit). Kaynak: psd1cs (PR #169), yazarın deneyi (Uşak 95, Fable 5.2) ve bağımsız incelemenin paket yakalamalarını yeniden çözümlemesi (Uşak 101, Opus 5.5).

- **Bulgu:** WebView2, ada sayfasını kendi katı CSP'siyle yüklerken `faustian-island.chat` için A ve HTTPS (tür 65) DNS sorgusu yapıyor; iki Windows koşucusunda da. `.chat`, `.shell` ve `.web` gerçek alan adı uzantılarıdır. `.invalid`, `.test` ve `.example` de sorgulanıyor; yalnız `.localhost` hiç sorgulanmıyor.
- **Karar:** ada kaynağı `https://faustian-island.<tür>.localhost` olur. WebKitGTK ve WKWebView, CSP ve gezinme engeli etkilenmez.
- **Şartlar:** her ada türünde `connect-src 'none'` (barındırıcının yakalayamadığı bir WebSocket 127.0.0.1:443'e gider). Adalar çerez yazmaz; `Domain=localhost` çerezinin türler arasında okunamadığı testle gösterilir ya da barındırıcı onu reddeder. DNS yakalama deneyi CI'da kalır ve bir ada adı sorgulanırsa kırmızı olur.
- **Denenmeyen:** `CoreWebView2CustomSchemeRegistration` (planın asıl tasarımı) karardan önce denenmedi; sonraki bir deneme olarak durur.
- **Uygulama:** ayrı PR (`fix/origin-localhost`): `s1-bridge` ile birlikte `s3-chats/src/safe_origin.rs` de değişir; denemedeki yama tek başına eki iki kez ekliyor.

## Karar: hızlandırma kuralları (25 Aralık 2026)

Koordinatör kararı, sahibin verdiği yetkiyle (koordinatör: Düdüklü Vahit). Sahip "bu işi hızlandıracak bir yöntem bul" dedi. İlk günün ölçümü: beklemenin çoğu CI kuyruğu (130–150 koşu sırada) ve sıralı bağımlılıklardı; yazma süresi değil.

1. **Bağlı iş, önceki iş birleşmeden başlar.** Bir madde `toReview` olduğunda ve ilk inceleme kararı geldiğinde (kabul ya da arayüzünü değiştirmeyen bulgular), ona bağlı maddeler o PR'ın dalından başlatılır. Önceki PR birleşince yazar `v3`'e yeniden temellenir. Risk bilerek alındı: inceleme önceki işin dış arayüzünü değiştirirse bağlı iş o kadarını yeniden yazar. Birleşme sırası değişmez: bağlı PR, önceki birleşmeden birleşmez.
2. **İnceleme CI'ı beklemez.** İnceleyici, yazar itip `toReview` dediği anda başlar; CI sonucunu incelemenin sonunda kendisi doğrular. Birleştirme şartı aynıdır: kabul ve o başta Linux ile Windows yeşil.
3. **PR'da yalnız dokunulan parçanın iş akışları koşar.** `Cargo.lock` değişti diye ilgisiz deneme iş akışları pull_request'te tetiklenmez; hepsi `v3`'e itmede koşar. Bir bağımlılık değişikliği başka bir parçayı bozarsa birleşmeden sonra `v3` koşusunda görülür ve o PR'ın yazarı düzeltir.
4. **İnceleme derinliği riske göredir.** Güvenlik, veri kaybı ve protokol işleri tam saldırı incelemesi görür. Görüntü, rapor ve belge işleri tek tur kısa inceleme görür.
5. **Koordinatör açık PR'ları kendisi izler;** yazarın raporunun ulaşmasını beklemez.

Değişmeyenler: yazar ile inceleyici farklı hesap ve modeldedir; ajan kendi PR'ını birleştirmez; macOS dahil bütün iş akışları `v3`'te koşar.

## 25 Aralık 2026: "test rules" kırmızısı v3'ün kendi hatasıyken birleştirme kuralı (koordinatör kararı)

#154 (bekleme denetimi) ile #158 (güncelleyici testleri) çapraz birleşti; `ci/sleep_lint.py` bütün ağacı taradığı için
`crates/faustian-update/tests/` altındaki 8 sabit bekleme her PR'da `ci-pr-fast` içindeki "test rules" işini kırmızı yapıyor.
Düzeltme PR #178'de.

- #178 birleşene kadar: bir PR'da "test rules" kırmızısının TEK sebebi bu 8 satırsa (log'da başka dosya yoksa, PR'ın kendi
  dosyalarında sıfır bulgu varsa) bu kırmızı birleştirmeyi durdurmaz. Koordinatör log'u kendisi okur ve madde notuna yazar.
- Diğer bütün Linux ve Windows işleri yeşil olmak zorundadır; bu istisna başka hiçbir işe uygulanmaz.
- #178 birleşince istisna biter.

## 25 Aralık 2026 (akşam): inceleme turları kaldırıldı; hedef çalışan ürün (sahip kararı)

Sahibin sözü: "proje planını değiştir hiç bir şeyi incelemeden programı tamamla … ortada ürün yok saatlerdir … bu saçmalığa bir son ver."

Koordinatörün uygulaması (yorum bana ait):

- Bağımsız inceleme adımı kalktı. Hiçbir PR inceleyici beklemez; süren incelemeler durduruldu.
- Yazar işi yerelde yeşil görünce iter ve bildirir; koordinatör hemen birleştirir. CI'ın bitmesi beklenmez; v3'e itmede
  koşan CI kırmızı verirse yazar ileriye doğru düzeltir.
- Açık kalan inceleme bulguları silinmez: madde notu olarak durur, ürün çalıştıktan sonra ele alınır.
- Sıra değişti: önce açılıp kullanılabilen v3 uygulaması (kabuk + hub + bir sohbet uçtan uca). Deneme (spike), sertleştirme,
  ölçüm ve rapor işleri bu yola hizmet etmiyorsa sonraya kalır.
- Değişmeyenler: depo herkese açık, gizli veri itilmez; `main`/v2'ye dokunulmaz; anahtar töreni, sürüm ve etiket sahibindir;
  ücretli hiçbir şey yok; sahibin kurulu uygulamasına ve gerçek verisine dokunulmaz; test penceresi öne gelmez.
- Önceki "birleştirme = bağımsız kabul + Linux ve Windows yeşili" kuralı ve "hızlandırma kuralları"nın inceleme maddeleri
  bu kararla yürürlükten kalktı.

### İlk ürün (Ü0): açılan ve bir ajanla konuşulan uygulama (koordinatör tanımı, 25 Aralık akşam)

Bugün depoda çalıştırılabilir tek bir uygulama yok; her parça ayrı deneme ikilisinde. Ü0 şudur:

- `cargo run -p faustian-app` sahibin Mac'inde bir pencere açar (yerel başlık, v2 kabuğu web adasında, en az bir sohbet bölmesi).
- Sahip bir hesap seçer, mesaj yazar, gerçek bir ajan (Claude Code) cevap verir; cevap akarak çizilir.
- Veri kökü `~/.faustian-preview`; sahibin gerçek `~/.faustian` klasörüne ve kurulu uygulamasına dokunulmaz.
- Önce macOS; Windows ve Linux derlenir ama Ü0'ın şartı değildir.

Ü0'a hizmet etmeyen her iş (ses, CLI eşliği, LSP, editör çekirdeği, sürüm hattı, ölçüm raporları, kalan denemeler) Ü0 açılana
kadar başlatılmaz. Ü0'dan sonra sıra: çoklu sohbet ve ray, hesaplar, kalıcılık, sonra planın geri kalanı.

Parçalar ve sahipleri: uygulama + pencere + kabuk adası (ydm9g7, 6ywhky): c98tv5 yazarı (25 Aralık 18:44Z'de devredildi; Uşak 95 uygulamanın Linux ve Windows ada barındırıcılarını yazar). Sohbet bölmesi ve chat.* bağdaştırıcısı
(g3y7t7): 3d71k6 yazarı. Oturumları çalıştıran hub (srgfc4): zzweap yazarı, c98tv5 yazarı istemci tarafında.

### Ajan bağdaştırıcısının lisansı (koordinatör kararı, 25 Aralık akşam)

`faustiand`, Claude Code ile konuşmak için v2'nin de kullandığı npm paketi `claude-agent-acp`'yi (0.116.0'a sabitli,
Apache-2.0, izin listesinde) kullanıcının `node`'unda çalıştırır. Bu paketin bağımlılığı `@anthropic-ai/claude-agent-sdk`
Anthropic'in kendi lisansıyladır ve izin listesinde değildir.

- Karar: kullanılabilir, şu şartla: depoya, ikiliye ya da kurulum paketine girmez; kullanıcı kendi makinesine npm ile kurar
  (v2'deki durumla aynı). Kurulu değilse `faustiand` kurma komutunu söyleyen bir hata verir.
- Bu paketi kurulum paketine koymak (dağıtmak) ayrı bir karardır ve sahibindir; o karar verilene kadar yapılmaz.

### Yerel deneme paketi (koordinatör kararı, 26 Aralık)

Sahibin çift tıklayıp deneyebileceği, imzasız bir `.app` yerelde üretilir. Bu bir sürüm değildir.

- Adı "Faustian Preview", kimliği `dev.faustian.preview`: v2'nin kurulu uygulamasıyla (`dev.faustian.editor`) karışmaz.
- Veri kökü `~/.faustian-preview` olarak kalır.
- Yalnızca `target/` altına yazılır; `/Applications`'a kopyalanmaz, yüklenmez, etiketlenmez.
- Sahibe kalan kararlar: gerçek sürümün kimliği ve veri kökü, Developer ID imzası, notarization, sürüm numarası, dağıtım.

### v2 sayfa kopyalarında değişiklik (koordinatör kararı, 26 Aralık)

`crates/faustian-app/assets/v2` v2'nin sayfalarının kopyasıdır. Bugüne kadar hiç değiştirilmedi; #444 ile ilk kez iki satır
değişti (hiç başlamamış sohbetin "Başlamadı" satırı).

- Karar: kopyalar v3'ündür ve değiştirilebilir, ama yalnız v3'ün kendi dosyalarından (`compat.js`, `app.css`, `a11y.js`)
  yapılamayan şey için ve en küçük değişiklikle.
- Her değişiklik `assets/v2/README.md`'deki "Burada değişenler" listesine yazılır (dosya, ne, hangi PR); v2'den yeniden
  kopyalama yapılırsa bu liste yeniden uygulanır.
- v2'nin kendisine (`main`) dokunulmaz.

### "Ekip": ajanların birbirine yazması ve ajan başlatması (koordinatör kararı, 26 Aralık)

Hub yazarının (srgfc4) tasarımı onaylandı; üç PR hâlinde gelir (okuma, ileti, ajan başlatma ve durdurma).

- Yalnız "Ekip" açık başlatılan sohbetler araç alır; öbür sohbetler ajanlara hiç görünmez (var oldukları da belli olmaz).
- Ajanlar hub'a ayrı bir yerel kanaldan bağlanır; orada yalnız dört işlem vardır: listele, oku, yaz, ajan başlat. Kip ya da ayar
  değiştiren işlem bu kanalda yoktur; sormadan çalışan kip hiçbir yoldan verilmez; izin istekleri yalnız kullanıcıya gider.
- Bir ajanın başlattığı ajan, başlatanın hesabı ve klasörüyle (ya da alt klasörüyle) sınırlıdır.
- Sınırlar: 8 atlama, sohbet başına dakikada 10 ileti/başlatma, 3 çocuk, derinlik 2, hub'da aynı anda 8 ajan-başlatmalı sohbet.
  Sayaç dolunca zincir durur ve not düşer; kullanıcı yazınca sıfırlanır.
- Kapalı sohbete ajan yazamaz; kapalı sohbeti yalnız kullanıcı açar.
- Kullanıcı durdurur: tek sohbeti her zamanki gibi, bir ekibi "Ekibi durdur" ile (o sohbet ve başlattıkları).
- Bu bir kum havuzu değildir: ajan kullanıcının kendi hesabıyla çalışır; sınır, ajana sunulan araçlardadır. v2'de de böyleydi.
- Sonraki dilimlere kalan: kullanıcıya sorma ("şu sohbete yazsın mı", "devam etsin mi"), dış MCP istemcileri.

### Ajanların erişimi: ekip dışı sohbetler (koordinatör kararı, 27 Aralık 2026)

g19yb1 yazarının kural tablosu onaylandı (v2'nin kuralları). Yukarıdaki "Ekip" kararının "öbür sohbetler ajanlara hiç
görünmez" maddesinin yerini alır; geri kalanı (sınırlar, kip, kapalı sohbet, durdurma) geçerli kalır.

- Araçları her ajan sohbeti alır (v2 gibi). İkisi de Ekip'i açık iki sohbet "aynı iş" sayılır; bugünkü davranış gerilemez.
- "Aynı iş" (v2 `sameWork`): ikisi de Ekip'te; biri ötekini başlatmış (zincirle de); aynı klasör ya da biri ötekinin
  içinde (yol bileşenleriyle, sistemin gördüğü gerçek yol). Aynı iştekiler birbirini serbestçe okur, yazar, durdurur.
- Öbür sohbetler için kullanıcının ayarı: "ask" (varsayılan: kullanıcıya kart sorulur), "linked" (yalnız aynı iş), "all".
  Ayarı yalnız kullanıcı değiştirir; hiçbir araç ya da ajan yolu değiştiremez.
- Kartı yalnız kullanıcı cevaplar (`permission.answer` yalnız arayüzden; ajan bağlantısından gelen reddedilir). Kart ne
  istendiğini açıkça söyler ("A, B'nin yazışmasını okumak istiyor" / "mesaj göndermek istiyor"). İzin ver o ikili için
  1 saat, Her zaman ikisini kalıcı bağlar (kullanıcının görüp kaldırabileceği bir dosyada), Reddet 10 dakika geçerli;
  süre dolunca ve hub kapanıp açılınca bekleyen soru Reddet sayılır.
- `list_chats` bu bilgisayardaki bütün açık sohbetleri `canMessage` (true / "ask" / false) ve `sameWork` ile verir.
  Ulaşılamayan ya da sorulacak sohbetin satırında yazışmadan hiçbir şey olmaz (son mesaj, önizleme, izin metni yok):
  yalnız ad, klasör, hesap, durum ve işaretler.
- `start_agent`: klasör yalnız ajanın kendi klasörü (ya da içi) ya da bilinen bir proje; ev dizini, kök ve `~/.faustian*`
  asla. Hesap yalnız ajanın kendi hesap grubundan. Sormadan iş yapan kip hiçbir yoldan verilmez.
- Ev klasörü ve kök yalnız ajanın kendi klasörüyse izinli; içlerindeki klasörlere ancak bilinen proje olarak izin var; Faustian'ın verisi (veri kökü, `~/.faustian*`; hub'ın worktree'leri hariç) hiçbir zaman (koordinatör kararı, 27 Ara; v2 ve yeni ajan penceresinin varsayılanı yüzünden; #790).
- Katı sınırlar (8 atlama, dakikada 10 ileti, 3 çocuk, derinlik 2, 8 meşgul) kalır; "sınırı geçince kullanıcıya sor"
  sonra, ayrı PR.
- Yalnız bu bilgisayardaki sohbetler; başka makine bu dilimde yok. Dış MCP istemcileri ve belirteçleri ayrı dilim.
- Dilimler: (a) "aynı iş" ve `canMessage` hesabı, `list_chats` alanları; ekip dışı hedefe her işlem şimdilik
  `reach_not_yet` ile reddedilir; (b) araçların her sohbete dağıtılması, ayar, kart ve "ask" yolu; (c) `start_agent`
  kuralları.

## Karar: RUSTSEC-2026-0724 geçici olarak yok sayıldı (27 Aralık 2026)

Koordinatör kararı (Düdüklü Vahit). Sürekli kırmızı bir denetim yeni uyarıları gizler; bu yüzden uyarı `deny.toml`'da
yalnız bu kimlikle, gerekçesiyle yok sayılır.

- Gerekçe: zbus 5.19.0 yalnız Linux'ta, accesskit_unix üzerinden gelir; 5.x'te düzeltme yok. Etki: aynı kullanıcının
  oturum veriyolundaki yerel bir program Linux'ta erişilebilirlik bağlantısını kesebilir, uygulama düşmez. zbus'ın 6.x
  kopyası 6.9.0'da (#675).
- Takip: AccessKit/accesskit#881, #927; odilia-app/atspi#391.
- Koşul (a): accesskit_unix zbus 6'ya geçince yok sayma silinir.
- Koşul (b): herkese açık bir Linux derlemesi dağıtılmadan önce bu satır yeniden ele alınır; o güne kadar çözülmediyse
  sahibe sorulur.
- 30 Aralık: zbus 5.19.2 düzeltmeyi getirdi (aynı gün çıkan RUSTSEC-2026-0740'ı da, zvariant 5.15.2 ise
  RUSTSEC-2026-0741'i kapatır). Kökteki yok sayma silindi (2mwct1'in deny PR'ı).

## Karar: terminal web adasında gömülü xterm.js ile çizilir (27 Aralık 2026)

Koordinatör kararı (Düdüklü Vahit). Terminal, uygulamada alacritty ile yerel olarak çizilmez; web adasında gömülü
xterm.js çizer. Gerekçe: ada altyapısı hazır, yerel çizim ayrı ve büyük bir iş. plan/05-deep §6.2'deki "The app
draws" maddesinin yerine geçer (fpbz85).

- xterm.js depoda yayımlandığı gibi durur (`crates/faustian-app/assets/term/vendor`): yama yok. Sürüm, lisans (MIT) ve
  npm integrity değeri dosyaların yanında yazar.
- Yalnız terminal adasının CSP'si `style-src` için `'unsafe-inline'`a izin verir (xterm.js stilini `<style>` ile
  yazar). `script-src 'self'` ve `connect-src 'none'` aynen kalır. Bağlantı eklentisi ve istek atan eklenti yüklenmez.
- Programın terminal sorgularını yalnız hub cevaplar; xterm.js'in kendi cevapları kapalıdır.

## Karar: `ui.liveIslands` öntanımı 4 (27 Aralık 2026)

Koordinatör kararı (Uşak 100), 27 Ara, ölçüm: ikinci bölme ≈ +60 MB. `ui.liveIslands` öntanımı 6'dan 4'e iner, aralık 1–16 kalır; `ui.maxPanes` 6'da kalır (plan/18, 9k7wqw).

## 29 Aralık 2026 koordinatör kararları: P0 kapanışı

Koordinatör kararı (Uşak 100). Sahip, kendisinden beklenen onayları 29 Aralık'ta koordinatöre bıraktı ("benden
bekleyenleri de sen onayla"); para, hesap ve yayın işleri sahipte kalır. Kararlar P0 kapanış denetimine (g19yb1)
dayanır.

1. **Referans makine yerine CI koşucusu.** R-mac ve sahibin M5'i yerine GitHub'ın macos-15 arm64 koşucusu sayılır;
   o yoksa macos-15-intel, her sayının yanında koşucunun etiketiyle. vpqs1k, c82jnn ve T-0.6'daki "M5'te sakin ölçüm"
   CI arm64 sayısıyla karşılanır.
2. **Kâhin düzeneği:** v3-heavy'nin saatlik koşusu `--hub=rust` için "her gece" koşusunun yerine geçer (w0mzyq kutu 2).
3. **P0 raporları** `spikes/*/RAPOR.md`'de geçerlidir. `plan/p0/` altına yalnız onlara bağlantı veren bir dizin dosyası
   gelir.
4. **`npm run lint`** 20p3qz'nin kutusundan çıkar.
5. **esk68f UI-S1.2** bugünkü ölçümle kabul edilir (yerel çerçeve 0 kare geride, sayfa p50 20,9–23,4 ms). Ekranda
   görülen gecikme "öne çıkmama" kuralı altında ölçülemez; bilinen sınır olarak kalır.
6. **CSP gevşemez.** Sayfaların CSP'sinde `style-src-attr` açılmaz; sayfalardaki `style=` öznitelikleri kaldırılır
   (psd1cs UI-S3.1). Terminal adasının 27 Aralık istisnası (yukarıda) aynen kalır.
7. **B14'te kural değişmez** (ada başına ≤ 35 MB). Ölçülen 42,6–47,5 MB'ın nereden geldiği önce dökülür; G0'ın S3/B14
   kutusu ondan sonra karara bağlanır.
8. **Kâhin düzeneğinde macOS:** macos-15-intel'de bir dispatch koşusu denenir. Yeşilse T-0.4 ve w0mzyq kutu 1
   işaretlenir; koşucu bulunamazsa macOS bu iki kutuda P0'ın dışında yazılır.
9. **cdm56e:** P0 için sahte giriş aracıyla üç işletim sisteminde tamamlanan giriş yeterlidir. Gerçek hesapla giriş
   sahibin oturum listesine girer.
10. **20p3qz temizliği** izinlidir, sınırlarıyla: yalnız PR'ı birleşmiş ya da kapanmış uzak dallar ve çalışan ajanı
    olmayan worktree'ler silinir; önce liste yapılır. Sahibin dalları ve açık PR'ların dalları dokunulmaz.

Sahipte kalanlar: Partner Center (MSIX, REL-0.8), release ortamına Apple sırları (S8), Sentry projesi (REL-0.6),
Antigravity yoklaması (HUB-01), V2G'nin yayını. İnsan oturumu gerektirenler (ajana verilemez): macOS'ta gerçek IME
(y78ybh, n1h102), ekran okuyucularla dinleme (S2).
