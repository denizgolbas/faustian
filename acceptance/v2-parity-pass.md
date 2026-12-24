# v2 PASS adları, satır altında (T-0.9, 73tcpn)

Üretilen dosya; elle düzenlenmez. `cargo run --manifest-path crates/faustian-parity/Cargo.toml -- expand --write` yazar, CI eskimişse kırılır.

Kaynak: v2 `v2.0.0-beta.21` (`a4adc54a9a1ae545a510123b2fba38709423a03f`), `node test/run.js`, darwin-arm64. 74 test dosyası, 3461 PASS satırı, 3461 ayrı PASS adı, 291 toplu assert denetimi.

## Hiçbir satırın göstermediği v2 test dosyaları

Bu dosyaların PASS adları henüz bir satıra bağlı değil (T-2.1, jgysjx):

- `link-terminal` (35 ad)
- `platform` (36 ad)
- `remote-lines` (6 ad)
- `session-crash` (3 ad)
- `shell-fixes` (22 ad)
- `shell-isler` (111 ad)
- `shell-pair` (48 ad)
- `snap` (24 ad)

## Satırın gösterdiği ama bu v2 koşusunda olmayan testler

Çoğu v2'nin sonraki sürümünde ya da açık PR'larda (`v2_kaynak`); v2 P2'de dondurulunca betik yeniden koşulur.

- SOH-14: `handover-close`
- SOH-15: `chat-tree`
- SOH-16: `chat-outcome`
- HES-08: `opencode-signin`
- HES-09: `vendors`
- PRV-04: `devices-live` (canlı test; run.js koşmaz, gerçek simülatör ya da Docker ister)
- SES-01: `voice`
- SES-02: `voice`
- SES-03: `voice`
- SES-04: `voice`
- SES-05: `voice`
- SEC-15: `voice`
- SOH-23: `chat-tree`

## Satırlar

| Satır | Özellik | v2 test dosyaları (ayrı PASS adı) |
|---|---|---|
| SOH-01 | Her sekmede seçilen araç ve hesapla sohbet; araç başına bağdaştırıcı | [`session-exit`](#session-exit) (6), [`stub-agent`](#stub-agent) (7) |
| SOH-02 | İzin kartları: izin ver / reddet / hep izin ver; bilgisayar, telefon ve CLI'den cevap | [`phone-ask`](#phone-ask) (12), [`cli`](#cli) (97) |
| SOH-03 | Tur sürerken yazılan mesaj çalışan tura katılır; kuyruktaki mesaj ↑ ile hemen gider | — |
| SOH-04 | MCP araçlarını yenile düğmesi (/mcp reconnect), meşgulken kuyrukta bekler | — |
| SOH-05 | Dosya bırak / yapıştır; kopya .faustian/attachments altında, git yok sayar | — |
| SOH-06 | HEIC resim bırakılınca gerçek JPEG olur (macOS) | — |
| SOH-07 | Düz yazılmış adresler bağlantı olur; tıklayınca tarayıcı / önizleme / pano sorulur | — |
| SOH-08 | Kopyala düğmeleri, ⌘C/⌘X/⌘V/⌘A/⌘Z sohbet çerçevelerinde, seçim altında yeniden çizim yok | [`shell-clipboard`](#shell-clipboard) (28) |
| SOH-09 | Sıkıştırma (compaction) sohbette görünür | — |
| SOH-10 | Alt ajan kutuları: tam ad, etiketler, çalışan yeşil; alt ajan sohbetin model/kip listesini bozmaz | — |
| SOH-11 | Boştaki sohbet uyur, yarım saniyede uyanır (chats.sleepAfterMinutes) | [`sleep`](#sleep) (155) |
| SOH-12 | Gizli sekme bellek tutmaz; taslak, kaydırma, açık kutular geri gelir; taslak yeniden başlatmada korunur | — |
| SOH-13 | Sohbeti başka hesaba devret (özetle ya da transkriptle) | — |
| SOH-14 | Devirde eski sohbet kapanır | — |
| SOH-15 | Ajanların açtığı sohbetler başlatanın altında katlanır; chats.flatList düz listeyi geri getirir | — |
| SOH-16 | Dürüst durumlar: alt işler, yarım kaldı + Devam et, limit doldu + başka hesapla | — |
| SOH-17 | Uzun sohbet hızlı açılır (son önce, öncesi sayfalı, sıkıştırılmış) | [`remote-paging`](#remote-paging) (40) |
| SOH-18 | Sohbet seçenekleri: model, efor, kip, otomatik onay | [`cli`](#cli) (97) |
| SOH-19 | Araç adımları tek satır, ```console satırı yok; yeniden başlatmada boş sekme kalmaz; çalışan ajanı kapatırken onay | [`tool-output`](#tool-output) (12), [`ghost-tabs`](#ghost-tabs) (8), [`shell-leftovers`](#shell-leftovers) (51) |
| SOH-20 | Sohbet geçmişi paneli: gün, hesap rengi, ara, süz, Devam et, Klasörü göster | — |
| SOH-21 | Hızlı sohbet araması (⌘⌥J) | — |
| SOH-22 | Notlar görünümü: ara, düzenle, yenile | [`shell-notes`](#shell-notes) (39) |
| HES-01 | Hesap kartları: ekle / kaldır, kullanım yüzdesi, 5 saat / haftalık / model limitleri ve sıfırlanma | [`report-groups`](#report-groups) (9) |
| HES-02 | Kullanılmayan Claude hesabının anahtarı arka planda yenilenir (yarım saatte en çok bir) | — |
| HES-03 | Hesap grupları; ajan yalnız kendi grubunun hesabıyla ajan başlatır | [`report-groups`](#report-groups) (9), [`mcp-agents`](#mcp-agents) (81) |
| HES-04 | DeepSeek bakiyesi; sıfır bakiye engel değil, ücretsiz model kullanılır | [`zero-balance`](#zero-balance) (61), [`deepseek`](#deepseek) (34) |
| HES-05 | Hesap başına varsayılan model | — |
| HES-06 | Hesaba giriş: hesap başına tarayıcı profili, Claude e-posta önerisi, Codex cihaz kodu | — |
| HES-07 | MCP sunucu girişleri hesap başına; gerektiğinde sorulur; sayfanın açılacağı yer sorulur | — |
| HES-08 | Bağdaştırıcıları kur; OpenCode ücretsiz modeller; Zen anahtarı boş istekle denetlenir | — |
| HES-09 | Araç logoları; yönlendirici sohbetlerinde modelin sahibinin logosu; Hesaplar'da limit satırları tam genişlik | — |
| HES-10 | Kullanım raporu: hesap ve gün seç, PDF (grafikli) ve Excel; gruplara göre tablo | [`report-groups`](#report-groups) (9) |
| HES-11 | Token kullanımı görünümü (tokenUsage) ve kullanım veritabanı | — |
| HES-12 | Ajan adları: dil stilleri, mitoloji, özel liste; @Ad: ile hitap | — |
| HES-13 | start_agent / Link / CLI model, efor, kip alır; set_chat_option | — |
| HES-14 | Ajanlar sayfası, Pano kartları, zil (bekleyenler), alt ajan sayısı | [`shell-ajanlar`](#shell-ajanlar) (151), [`shell-panels`](#shell-panels) (174) |
| HES-15 | Çalışan ajan sayısı ve izin bekleyen sayısı durum çubuğunda; tıklayınca o sohbet | — |
| PRJ-01 | Proje ağacı; madde kendi worktree'sinde ajanla başlar; Kabul / Yeniden aç; ilerleme toplamı | [`workitems`](#workitems) (112), [`workitems-hub`](#workitems-hub) (28) |
| PRJ-02 | Plan, planı kabul / at, böl, alt ekle, taşı, bayrak, blockedBy, durum, id kopyala | [`workitems`](#workitems) (112), [`shell-projeler`](#shell-projeler) (95) |
| PRJ-03 | İnceleme kuyruğu, gözden geçirene sor, inceleme sayfası | [`shell-projeler`](#shell-projeler) (95) |
| PRJ-04 | Ajan proje oluşturur (create_project): klasör kuralları, bildirim Aç/Sil, agentsMayCreate | [`workitems-agents`](#workitems-agents) (34) |
| PRJ-05 | Ajan madde üstlenir (agentsMayClaim); ajan asla kabul etmez | [`workitems-agents`](#workitems-agents) (34) |
| PRJ-06 | Bitmiş maddenin sohbeti kendiliğinden kapanır; Sohbeti aç devam ettirir | [`workitems-close`](#workitems-close) (32) |
| PRJ-07 | Proje kaldırma | [`shell-leftovers`](#shell-leftovers) (51) |
| JOB-01 | İşler (jobs): hesap, klasör, istem, sınırlar; panel; çalıştır / duraklat / sil / düzenle | [`jobs`](#jobs) (106) |
| JOB-02 | Zamanlama (saat dilimi, yaz saati); uygulama kapalıyken launchd / systemd / Görev Zamanlayıcı; kaçırılan çalıştırma | [`jobs-schedule`](#jobs-schedule) (17) |
| JOB-03 | İzin listesi; dışı 'seni bekliyor' + bildirim; ajan iş oluşturamaz | [`jobs-hub`](#jobs-hub) (73) |
| JOB-04 | Sınırlar: süre, tur, token, maliyet, günlük; kalan kota ve yedek hesap; sessiz saatler | [`jobs`](#jobs) (106) |
| JOB-05 | Çalıştırma görünümü, geçmiş, iptal, devam; sohbeti iş olarak kaydet | [`jobs-runview`](#jobs-runview) (18) |
| JOB-06 | İşler telefondan izlenir ve cevaplanır | [`phone-jobs`](#phone-jobs) (23) |
| JOB-07 | Store güncellemesinde işler ve MCP sunucusu çalışmaya devam eder | [`msstore`](#msstore) (55) |
| HUB-01 | Arka plan hub'ı; güncellemeden sonra yeni sürüm hemen devralır | [`link-hub`](#link-hub) (41) |
| HUB-02 | Ajanlar MCP ile mesajlaşır, bekler, başlatır | [`mcp-agents`](#mcp-agents) (81) |
| HUB-03 | v2'nin 24 MCP aracı aynı ad ve şemayla (sohbet 8, iş 4, proje 2, hesap/bilgisayar 2, tarayıcı 8) | [`mcp-server`](#mcp-server) (42) |
| HUB-04 | Aynı iştekiler serbestçe ulaşır, öbür sorular gruplu gelir | [`mcp-same-work`](#mcp-same-work) (60) |
| HUB-05 | Olağan miktar aşılınca 'İzin verilsin mi?' (8 oto mesaj, saatte 30, 4 bekleyen, 3 başlatma, 50/200 madde) | [`mcp-agents`](#mcp-agents) (81), [`phone-ask`](#phone-ask) (12) |
| HUB-06 | Dış MCP istemcileri: faustian-mcp, istemci bağla, istemci listesi | [`mcp-server`](#mcp-server) (42) |
| HUB-07 | Her sohbetin MCP sunucusu ince boru; asılı hub'da 3 sn'de yerel cevap | — |
| HUB-08 | Link işlem tablosu ve şema | — |
| LNK-01 | İki bilgisayarı eşle (altı hane), machine accept / add | [`machines`](#machines) (29), [`machines-cli`](#machines-cli) (37) |
| LNK-02 | Bilgisayarlar kenar çubuğu ve sayfası; sağ tık: yetki, ad, sürekli kabul, orada başlat, bağlantıyla yeniden bağlan, eşlemeyi kaldır | [`machines-ui`](#machines-ui) (46), [`computers-tree`](#computers-tree) (42) |
| LNK-03 | Öbür bilgisayarın sohbetini aç, izle, yaz, izin cevapla; Başlat yetkisiyle ajan başlat; giden kutusu | [`machines-hub`](#machines-hub) (56) |
| LNK-04 | Güvenli varsayılanlar: yeni bağlantı başlatamaz, ajan ulaşamaz, hesaplar yalnız Başlat ile; uçtan uca şifre | [`machines-agents`](#machines-agents) (58), [`remote-crypto`](#remote-crypto) (0) |
| LNK-05 | Bilgisayar erişimi 12 saatte kapanır; 'Faustian çalışırken kabul et' | [`machines`](#machines) (29) |
| LNK-06 | Sohbetler bilgisayara göre gruplu ve süzülür; sohbette bilgisayar adı | [`computers-tree`](#computers-tree) (42) |
| LNK-07 | machines.* ayarları: denyFiles, privateNetworks, discovery, outboxHours, agentReach | [`machines`](#machines) (29) |
| LNK-08 | Kabuk eşleme ve Bilgisayarlar sayfası artıkları; kaldırılan telefon listeden hemen düşer | [`pair-leftovers`](#pair-leftovers) (75), [`remove-phone`](#remove-phone) (16) |
| CLI-01 | chats, follow, send, allow, start, stop, answer | [`cli`](#cli) (97) |
| CLI-02 | machines, --all-machines, --machine, Masa:Temel | [`machines-cli`](#machines-cli) (37) |
| CLI-03 | usage, items, devices, close, reveal | [`cli-audit`](#cli-audit) (92) |
| CLI-04 | job run, jobs, runs, run | [`cli`](#cli) (97) |
| CLI-05 | option show / set, auto-approve | [`cli`](#cli) (97) |
| CLI-06 | project list / new, item add / status | [`cli-audit`](#cli-audit) (92) |
| CLI-07 | device screenshot | [`cli-audit`](#cli-audit) (92) |
| CLI-08 | event.* akışı (madde, durum, izin, son) | [`cli`](#cli) (97) |
| CLI-09 | Komut kurulumu yönetici parolasız; Windows PATH; Store'da yerleşik | — |
| CLI-10 | start --model / --effort / --mode | — |
| CLI-11 | JSON çıktı ve çıkış kodları v2 ile aynı | — |
| TEL-01 | QR ile eşleme; yol seçimi (Aynı Wi-Fi, hızlı tünel, adlı tünel); kod tek yola | [`pair-method`](#pair-method) (8) |
| TEL-02 | Sohbet listesi, canlı izleme, izin, mesaj, ajan başlat, dosya / fark / resim / PDF | — |
| TEL-03 | Telefonda hesap limitleri | — |
| TEL-04 | 'İzin verilsin mi?' sorusu telefonda | [`phone-ask`](#phone-ask) (12) |
| TEL-05 | Sohbet telefonun dilinde | [`phone-language`](#phone-language) (15) |
| TEL-06 | Telefonda önizlemeler, projeler, işler, dosya açma | [`phone-previews`](#phone-previews) (60), [`phone-projects`](#phone-projects) (32), [`phone-jobs`](#phone-jobs) (23), [`phone-open`](#phone-open) (14) |
| TEL-07 | Yerel uygulama (tasarım B): Face ID, iş süreleri, çevrimdışı kuyruk, yüzde | — |
| TEL-08 | Live Activity, Dynamic Island, widget'lar, yerel bildirimler | — |
| TEL-09 | Kopmayan bağlantı: resume, paralel adres, kalıcı giden kutusu | — |
| TEL-10 | Telefon kaldırma, tek taramada yeniden eşleme, hayalet telefon yok | [`remove-phone`](#remove-phone) (16) |
| TEL-11 | Telefona öğe sürümü bildirilir (eski uygulama uyarısı) | — |
| TEL-12 | Telefon web sayfası ve ana ekran uygulaması (eski yol) | [`remote-flows`](#remote-flows) (10) |
| PRV-01 | Sohbetin yanında önizleme: dosya, fark, resim, PDF; devam eden sohbetin dosyaları; ajan önizlemeyi bilir | [`shell-preview`](#shell-preview) (43) |
| PRV-02 | HTML dosyası için Önizle / Kaynak | [`html-preview`](#html-preview) (16) |
| PRV-03 | Tarayıcı kartları; ajanlar sohbetin önizlemesinde sayfa açar, okur, kullanır | [`agent-browser`](#agent-browser) (74), [`preview-browser`](#preview-browser) (62) |
| PRV-04 | iOS / Android cihaz listesi; canlı ekran, dokunma (idb), Masaüstüne kaydet; yalnız seçilince | [`devices`](#devices) (82) |
| PRV-05 | Çalıştırma yapılandırmaları (Xcode, Expo, RN, Gradle): çalıştır / durdur / yeniden yükle / kayıt | [`devices-hub`](#devices-hub) (16) |
| PRV-06 | Cihaz bellek bütçesi, açık cihaz sınırı, boşta kapanma, FPS, Android SDK yolu, PATH ara katmanları | [`device-shims`](#device-shims) (61) |
| PRV-07 | Docker: compose, konteyner, log, inspect, silmeden önce onay, motor seç, temizlik, terminal | [`docker`](#docker) (112) |
| PRV-08 | RAM göstergesi ve Kaynaklar görünümü (ajan, konteyner, simülatör; uyuyan sohbetler) | — |
| KOD-01 | Metin editörü (VS Code'un yerine kendi editör) | — |
| KOD-02 | Ajan değişiklik işaretleri: hesap rengi, ad, dosya rozeti, bir saatte solma | — |
| KOD-03 | Kod alanında Sor / Düzelt / Test yaz / Açıkla | [`shell-kod`](#shell-kod) (57) |
| KOD-04 | Kod başlığı, dal görünümü, dosya geçmişi, Gezginde göster, süzgeç | [`shell-kod`](#shell-kod) (57), [`shell-reveals`](#shell-reveals) (23) |
| KOD-05 | Kod'da Docker ve simülatör kartları; çizili alanın altındaki görünüm / terminal Kod'da açılır | [`shell-kod`](#shell-kod) (57) |
| KOD-06 | Fark görünümü ve hepsini incele | — |
| KOD-07 | Dosya ağacı, dosya bulucu, proje araması | — |
| KOD-08 | Terminal | — |
| KOD-09 | Dil sunucusu özellikleri (tanı, hover, tanıma git, yeniden adlandır) | — |
| KOD-10 | VS Code ayar ve kısayollarını içe aktar | — |
| KOD-11 | Kod alanında üçüncü taraf VS Code eklentileri (dil paketleri, temalar, linter'lar); v3.0'da eklenti sistemi yok, yerine yerleşik dil desteği ve ayar / tuş / tema içe aktarma | — |
| KOD-12 | Not defterleri (.ipynb): v2'de Kod alanında VS Code'dan bedava açılıyordu | — |
| KOD-13 | Hata ayıklayıcı (debug): v2'de Kod alanında VS Code'dan bedava geliyordu | — |
| GNC-01 | Yeni sürüm bildirimi; kanal (beta / kararlı); 6 saatte bir denetim; elle denetim | [`update-download`](#update-download) (83) |
| GNC-02 | macOS'ta Kur ve Yeniden Başlat (aynı geliştirici imzası denetlenir) | [`mac-update`](#mac-update) (17) |
| GNC-03 | Akışlı, sürdürülebilir indirme ve ilerleme | [`update-download`](#update-download) (83) |
| GNC-04 | macOS imzalı ve noterli; Intel ve arm64 paketleri | — |
| GNC-05 | Windows kurulumu (yönetici gerekmez, PATH) ve zip | — |
| GNC-06 | Microsoft Store paketi (x64, arm64) | [`msstore`](#msstore) (55) |
| GNC-07 | Linux arşivi ve install.sh | — |
| GNC-08 | Yeniden yükle düğmesi; çalışan ajanları adlarıyla sorar | — |
| GNC-09 | Site, mağaza ve README metinleri; gizlilik sayfası | — |
| GNC-10 | Yedekle / geri yükle | — |
| GNC-11 | Ayarlar, sohbetler, hesaplar güncellemede korunur | — |
| SES-01 | Bitti ve izin sorusunu sesle söyler (Yelda, kısa kalıplar) | — |
| SES-02 | Cihazda konuşma tanıma, 8 sn cevap penceresi, bas-konuş komutu | — |
| SES-03 | evet / hayır / sonra / tekrar, anlamadım; belirsizde işlem yok | — |
| SES-04 | Yalnız izin listesindeki onaylar sesle; gizli / yol süzgeci | — |
| SES-05 | Kuyruk, sonra / müsaitim; mikrofon izni yoksa bir kez söyler | — |
| SES-06 | faustian-listen yardımcısı iki mimaride derlenir, imzayla kimliği korunur | — |
| BAG-01 | Aynı Wi-Fi (LAN, .local); Windows'un ayırdığı portları atlar | [`lan-port`](#lan-port) (9) |
| BAG-02 | Hızlı tünel: adres yayımlanınca QR; 2 dk'da vazgeç; Cloudflare reddinde bekle | [`tunnel-publish`](#tunnel-publish) (24) |
| BAG-03 | Ölü tüneli 2 dk içinde fark edip yeniden başlatır; hub kapanınca tünel kapanır | [`tunnel-watch`](#tunnel-watch) (9) |
| BAG-04 | Adlı tünel (token, host adı); telefon erişimi süresi, süre bitince ne olacağı, uyanık tut | — |
| BAG-05 | 'Bilgisayara ulaşılamıyor' nedenini söyler; sayfa kendini yeniler | — |
| BAG-06 | Meşgul bilgisayarda eşleme el sıkışması kaybolmaz | [`machines`](#machines) (29) |
| AYR-01 | Ayarlar paneli | [`shell-panels-audit`](#shell-panels-audit) (26) |
| AYR-02 | v2'nin 54 faustian.* ayarı karşılığıyla okunur | — |
| AYR-03 | v2'nin 124 komutu v3'te karşılığıyla (komut çubuğunda) | — |
| AYR-04 | Kısayollar: ⌘J / ⌘⇧J yeni sohbet, ⌘⌥J arama, ⌘K ve ⌘⇧P komut çubuğu | — |
| AYR-05 | Türkçe / İngilizce arayüz | [`shell`](#shell) (110) |
| AYR-06 | Faustian Dark tema, logo, boş editörde filigran | [`shell-theme`](#shell-theme) (24) |
| AYR-07 | Hoş geldin sayfası ve 'Ajanlarını kur' rehberi; güvenilmeyen klasörde çalışır | [`shell-welcome`](#shell-welcome) (37) |
| AYR-08 | Hiç telemetri yok; çökme raporu yalnız onayla | — |
| AYR-09 | Pencere: yerel menüler, başlık çubuğu, proje başına bir pencere, çoklu pencere, pencere durumunun geri gelmesi | — |
| ERS-01 | Ekran okuyucu ağacı (v2'de VS Code'dan bedava geliyordu) | — |
| ERS-02 | Klavyeyle her yere ulaşma ve odak devri | — |
| ERS-03 | Yüksek karşıtlık teması ve yazı boyutu büyütme; telefonda VoiceOver etiketleri | — |
| SEC-01 | Eşleme yolu seçimi: Aynı Wi-Fi / hızlı tünel / adlı tünel / herhangi biri; kod yalnız seçilen yola | [`pair-method`](#pair-method) (8) |
| SEC-02 | Telefon erişim yöntemleri ayarı (remote.methods) ve süre seçimi | — |
| SEC-03 | Sohbet başına araç ve hesap seçimi (yeni ajan seçicisi; hesap limitleri satırda) | [`shell-ajanlar`](#shell-ajanlar) (151) |
| SEC-04 | Sohbet başına model, efor, kip, otomatik onay; değişince sonraki tur yeni değerle | [`cli`](#cli) (97) |
| SEC-05 | start_agent / Link / CLI ile model, efor, kip; set_chat_option | — |
| SEC-06 | Hesap başına varsayılan model | — |
| SEC-07 | Hesap grubu seçimi (Grup bağlantısı) | [`report-groups`](#report-groups) (9) |
| SEC-08 | Güncelleme kanalı (updateChannel: kararlı / beta) ve denetimi kapatma | [`update-download`](#update-download) (83) |
| SEC-09 | Bağlantı nerede açılsın: tarayıcı / önizleme / pano | — |
| SEC-10 | Ajan tarayıcısı açık / kapalı (browser.agents); sayfa önizlemede mi tarayıcıda mı | [`agent-browser`](#agent-browser) (74) |
| SEC-11 | MCP giriş sayfası nerede açılsın: hesabın penceresi / olağan tarayıcı / hiçbiri | — |
| SEC-12 | Docker motoru seçimi | [`docker`](#docker) (112) |
| SEC-13 | Ajan adı stili seçimi | — |
| SEC-14 | Otomatik önizleme açık / kapalı (autoPreview) | [`shell-preview`](#shell-preview) (43) |
| SEC-15 | Ses modu: Türkçe ses ve cevap; izin listesi; ses aç / kapa | — |
| LIM-01 | Ajan 'olağan miktarları' sabit engel değil, aşılınca 'İzin verilsin mi?' (8 oto mesaj, saatte 30, 4 bekleyen, 3 başlatma) | [`mcp-agents`](#mcp-agents) (81) |
| LIM-02 | Boştaki sohbetin uyuma süresi (chats.sleepAfterMinutes; 0 = kapalı) | [`sleep`](#sleep) (155) |
| LIM-03 | Cihaz sınırları: bellek bütçesi, açık cihaz sayısı, boşta kapanma, FPS (devices.*) | [`devices`](#devices) (82) |
| LIM-04 | Telefon erişimi süresi ve süre bitince (remote.expiryHours, whenExpired) | — |
| LIM-05 | Bilgisayar erişimi süresi ve giden kutusu saklama (machines.expiryHours, outboxHours) | [`machines`](#machines) (29) |
| LIM-06 | İş sınırları: aynı anda, hesap başına, süre, günlük token, günlük maliyet, en az kalan kota, sessiz saatler, transkript saklama günü (jobs.*) | [`jobs`](#jobs) (106) |
| LIM-07 | Proje bağlamı karakter sınırı (projects.contextChars) ve madde sınırları (çağrı başına 50, sohbet başına 200) | [`workitems-agents`](#workitems-agents) (34) |
| LIM-08 | Ajanlar ajan başlatabilir mi; aynı işte serbest ulaşma (mcp.agentsMayStart, mcp.sameWorkFree) | [`mcp-same-work`](#mcp-same-work) (60) |
| LIM-09 | CLI'de gözetimsiz otomatik onay (cli.unattendedAutoApprove) | [`cli`](#cli) (97) |
| LIM-10 | Güncelleme denetimi açık / kapalı ve kanal (checkForUpdates, updateChannel) | [`update-download`](#update-download) (83) |
| DGW-01 | Docker işlemleri üç katmanlı: okuma / işletme / yıkıcı; yıkıcı işlem her zaman onay ister | [`docker`](#docker) (112) |
| DGW-02 | Konteynerde terminal ve terminalin açılacağı yer (docker.terminalLocation) | [`docker`](#docker) (112) |
| DGW-03 | Docker eklentilerini kur (VS Code Docker eklentisi) | — |
| DGW-04 | Log ve incelemede sırlar gizlenir | [`docker`](#docker) (112) |
| DGW-05 | Docker bölümü açık / kapalı (docker.enabled) | — |
| DGW-06 | Proje maddesi kendi worktree'sinde ve dalında başlar (dal adı maddeden) | [`workitems`](#workitems) (112) |
| DGW-07 | Maddenin değişen dosyaları, commit'leri ve dala göre farkı (inceleme sayfası) | [`workitems`](#workitems) (112), [`shell-projeler`](#shell-projeler) (95) |
| DGW-08 | Kabulde commit; ajan commit'inde ortak yazar satırı | [`workitems`](#workitems) (112) |
| DGW-09 | Maddenin worktree'sini aç (projects.openWorktree) | — |
| DGW-10 | Kod 'Bu dalda': ana dala göre ajan başına değişen dosyalar | [`shell-kod`](#shell-kod) (57) |
| DGW-11 | Dosya geçmişi ve git farkını açma (viewHistory, viewDiff) | [`shell-kod`](#shell-kod) (57) |
| DGW-12 | Hoş geldin sayfasında klasörün git durumu | [`shell-welcome`](#shell-welcome) (37) |
| SOH-23 | Sohbeti takibe al (yıldız): takip edilenler sol listenin en üstünde 'Takipte' grubunda | — |
| SOH-24 | Önemli bayrağı: önemli sohbetler listede önce sıralanır | — |
| SOH-25 | Yıldız ve Önemli telefonla eşitlenir | — |
| SOH-26 | Link işlemleri, list_chats alanları (starred, important) ve MCP set_chat_flag | [`link-hub`](#link-hub) (41), [`mcp-server`](#mcp-server) (42) |

## v2 test dosyaları ve PASS adları

### agent-browser

Satırlar: PRV-03, SEC-10. PASS satırı: 74.

- ...after which the agent can no longer read or use the page
- ...and calling one anyway is refused before any window is asked
- ...and its bytes only there, not in the text
- ...and its list says so
- ...and its title kept with the card
- ...and nothing else
- ...made in the chat's agent session, for that address only
- ...never the user's browser session
- ...nor see it in its list
- ...nor the other way round
- ...unless newPage
- a card's show may name its agent session (to make the page again in it), other messages not
- a chat's agent session has a plain name, one for each chat
- a click goes by its ref (as the editor's own tools do) or its selector
- a full preview is said, with what to do
- a page is an agent's only when the editor says it owns it
- a page that did not open leaves no card behind
- a page the user took back is made with no audience
- a step needs its session and an id
- a stopped card is not used again for the agent
- an agent inside Faustian sees the browser tools
- an agent opens http and https, localhost included
- an agent's card and its stop are kept across restarts
- an agent's card is never the user's card for the same address
- an agent's open and go take an http(s) address only
- an agent's page: owned by the agent, in the chat's own agent session, seen by that agent only
- an agent's step reaches the page from the extension only, never from a frame shown in it
- an outside client never sees the browser tools, whatever its grants
- another chat's agent cannot reach this agent's page
- arguments the table does not know are refused
- click: a selector, a button, single or double
- click: by ref, in the agent's session, with the outline after
- close: the agent closes its own page and card
- each needs the browser grant, and only while the user lets agents use the browser
- every one is about the agent's own page by its id
- in English it says "Agent is using this"
- in Turkish the mark says "Ajan kullanıyor"
- list: only the agent's own cards
- navigate back
- navigate to anything but http(s) is refused before the browser is asked
- navigate: an address, back, forward, reload
- open_browser_page reaches the agent's own chat in its window
- open_browser_page says the user's sign-ins are never there, and only http(s)
- open: a new agent card in the agent's own chat, shown, with the page's outline
- opening the address again uses the agent's card still in its control, never the stopped one
- read: the outline by default, or the text
- read: the text, or the outline
- screenshot_page comes back as an image for the agent
- screenshot: a JPEG for the agent
- shot: the visible part or the whole page
- stopping a card twice, or the user's card, does nothing
- the agent's steps go through the editor's Playwright service, by the agent's session
- the agent's words in en
- the agent's words in tr
- the browser tools are in the ops table, with VS Code's names for its own agent browser tools
- the card shows the agent's mark and a Stop button
- the chat a card is in is found by its id
- the other steps take no address
- the same address again uses the same card
- the setting faustian.browser.agents: on by default, described in English and Turkish
- the table's argument check still applies (a page id too long)
- the user stops an agent's card once
- the user stops the agent's control
- the user's own card is never the agent's, even in its own chat
- the user's Stop takes the agent out of the page's audience in the editor
- the user's terminal has no browser of an agent
- type: into the element, then Enter
- type: text or a key, never both
- typing: text with submit, or a key; an element when given
- unknown steps and unknown fields are refused
- what is wrong with a call is said before anything is done
- with faustian.browser.agents off, an agent is not shown the browser tools
- with faustian.browser.agents off, every call is refused and nothing is asked of the browser
- without the editor's browser the agent is told why

### cli-audit

Satırlar: CLI-03, CLI-06, CLI-07. PASS satırı: 92.

- --help lists every command
- --help lists every exit code
- --version --json
- …and anything else left as it is
- …and from the user's terminal it gets as far as the computer (exit 4: none named so)
- …as JSON: no-chat
- …with its names filled in
- <command> --help --json: that command only
- <command> --help is the same help
- a closed chat leaves the list
- a command given words it does not take: exit 2
- a command missing its arguments: exit 2, not 3, with its usage
- a Turkish window message in English
- a window answering in Turkish: the message in English, exit 4
- accounts: group, signed in, plan and usage limits
- allow Can --json matches the schema (answer)
- an unknown command: exit 2, as JSON with the exit code in it
- auto-approve Can --json matches the schema (auto-approve)
- cli/faustian --version runs the CLI
- cli/faustian -m desktop status runs the CLI
- cli/faustian dispatches every command, and nothing else
- cli/faustian sends -m and --machine to the CLI
- close from an agent's chat: refused (exit 5), the chat stays
- close of a chat that is gone: exit 4, no-chat
- close: chat.close, and how to continue it
- close: the window closes the chat and gives its session id
- command words in any case, as Windows routes them
- completion bash offers the new commands and their chats
- completion fish offers the new commands and their chats
- completion zsh offers the new commands and their chats
- device boot --json
- device open-url
- device screenshot -o FILE copies the picture there
- devices --booted --platform --json: the filters reach the hub
- devices: name, platform, runtime, state, id
- every option of every command is described
- faustian machine grants from an agent's chat: refused (exit 5)
- faustian.cmd dispatches every command, -m and --machine
- faustian.cmd says so when neither the app nor node is there
- help --json gives the exit codes
- help --json matches the schema, one entry per command
- help <command>: usage, what it does, its options and the common ones, for every command
- help of a command that does not exist: exit 2
- help of a command with subcommands lists them
- item accept --json
- item add - reads a JSON list on standard input (--json, drafts)
- item add - with an item without a title: exit 2
- item add: the words are the title, with parent, criteria and size
- item reopen --comment
- item show --json matches the schema
- item show of no such item: exit 4, no-item
- item show: title, status, description, criteria, children
- item start --account: the account by tool/label, the chat it opened
- items --status running --json: only the running item and its ancestors
- items <project> by its title, any case
- items outside any project with several: exit 2, naming them
- items with no such project: exit 4
- items: the tree of the current folder's project, indented with numbers and statuses
- mode Can --json matches the schema (option.set)
- mode Can --json matches the schema (option.show)
- project list --json matches the schema
- project list: title, id, items, progress, folder
- project new --json: folder, title and goal
- reveal --json: chat.reveal on the chat, matching the schema
- reveal from an agent's chat: refused (exit 5)
- reveal: through the hub to the window, which brings the tab forward
- send Can --json matches the schema (send)
- start --account --json matches the schema (start)
- stop Can --json matches the schema (stop)
- the Store launcher: -m, --machine and --machine= go to the CLI
- the terminal makes 60 calls at once without "too many requests"
- the window logged who closed it
- usage --account with no such account: exit 4
- usage --days 30 --account --json: one account, matching the schema
- usage from an agent's chat (a read): allowed
- usage: limits from the window, spending from the hub's token log
- usage: limits with when they reset, and spending per account with a total
- wrong usage before connecting: decide x --card c (exit 2)
- wrong usage before connecting: device boot (exit 2)
- wrong usage before connecting: device boot iPhone --output x.jpg (exit 2)
- wrong usage before connecting: device open-url iPhone (exit 2)
- wrong usage before connecting: devices --platform windows (exit 2)
- wrong usage before connecting: item (exit 2)
- wrong usage before connecting: item add (exit 2)
- wrong usage before connecting: item reopen 1 (exit 2)
- wrong usage before connecting: item show (exit 2)
- wrong usage before connecting: items a --project b (exit 2)
- wrong usage before connecting: project bogus (exit 2)
- wrong usage before connecting: project new (exit 2)
- wrong usage before connecting: show x --last abc (exit 2)
- wrong usage before connecting: show x -x (exit 2)
- wrong usage before connecting: usage --days 3 (exit 2)

### cli

Satırlar: SOH-02, SOH-18, CLI-01, CLI-04, CLI-05, CLI-08, SEC-04, LIM-09. PASS satırı: 97.

- --help lists every command
- --version prints a version
- …and --json says ambiguous
- a chat.update event carries the changed items as chat.read gives them
- a hub with no window counts as not running
- a mode the chat does not have: exit 4
- a stale socket file counts as not running
- a wrong option: exit 2
- accounts
- accounts --json matches the schema
- allow --always picks allow always
- allow and reject pick the card's options
- allow answers the open card with allow once
- allow with no open card: exit 4
- allow: from the terminal, to the window as the user
- an automatic mode without --yes: exit 5
- auto-approve on --yes goes to the window, which asks (confirmed: yes)
- auto-approve on without a terminal or --yes: exit 5
- auto-approve: from the terminal, to the window as the user
- chat.follow (a read operation) for a local client
- chats --folder
- chats --json matches the schema
- chats --tool codex
- chats --waiting
- chats --window Two
- chats: a table of every window's chats
- completion bash
- completion fish
- completion lists chat nicknames
- completion zsh
- decide with a card and an option
- FAUSTIAN_CHAT: allow is refused (exit 5)
- FAUSTIAN_CHAT: auto-approve is refused, as JSON
- FAUSTIAN_CHAT: reading still works
- follow --json: one object per line, each matching the schema
- follow --json: states, and the end when idle
- follow --json: the page first, then the changes in order
- follow ends when the chat closes
- follow ends when the chat's window closes
- follow: a full round prints nothing twice
- follow: a tool call and its change of status
- follow: streamed text once, whole
- following asks the window for updates
- mode: from the terminal, to the window as the user
- mode: the choices, the current one marked
- no such chat: exit 4
- not running: --json error document
- not running: accounts exits 3 with the message
- not running: allow exits 3 with the message
- not running: chats exits 3 with the message
- not running: follow exits 3 with the message
- not running: permissions exits 3 with the message
- not running: projects exits 3 with the message
- not running: send exits 3 with the message
- not running: show exits 3 with the message
- not running: start exits 3 with the message
- not running: status --json
- not running: status says so, exit 3, launches nothing
- not running: stop exits 3 with the message
- one follower left: the window keeps sending
- permissions --json matches the schema
- permissions: the open card with its options
- projects
- projects --json matches the schema
- reject picks reject
- reject: from the terminal, to the window as the user
- send - reads standard input
- send --attach adds @path; --queue is passed on
- send --wait --json: a permission event, exit 6
- send --wait --json: sent, items, states, end with the reply
- send --wait --timeout: exit 124
- send --wait prints only the reply on standard output
- send --wait: a card opens, exit 6 with the card
- send: from the terminal, to the window as the user
- send: the words after the chat are the message
- show --json --last 2 matches the schema
- show by a unique start of the key
- show by key
- show with no chat: wrong usage, exit 2
- show: messages, tool calls, an edit as +/-, the answer
- start --account claude/work --folder --prompt --wait
- start --folder takes a project's name
- start --json gives the new chat's key
- start with an unknown folder: exit 4
- start without --account: exit 2
- start without --folder uses the current folder
- start: an account label two accounts share is ambiguous
- start: from the terminal, to the window as the user
- start: the account and the folder reach the window
- status --json matches the schema
- status: windows, chats, phone access
- stop
- stop: from the terminal, to the window as the user
- the faustian script dispatches every CLI command
- the last follower gone: the window stops
- the window stops sending once nobody follows
- two chats named alike: exit 4 naming both
- **FAIL** --launch starts Faustian, waits for a window, and goes on {"code":3,"out":"","err":"Starting Faustian…\nfaustian chats: Faustian did not start in time.\n"}
- **FAIL** chats answers quickly (1930 ms, process start included)

### computers-tree

Satırlar: LNK-02, LNK-06. PASS satırı: 42.

- ...a green circle, opened, with its own id
- ...also with nothing said at all
- ...each phone: online, or when last seen; its menu removes it
- ...holding the tree view, with a welcome
- ...its last problem is in the tooltip
- ...its menu turns access off
- ...its menus: online, Start There (this computer may start agents there), Keep Accepting (one of mine)
- ...its tooltip says on which computer
- ...its tooltip says what each may do, and its version
- ...no Start There while offline, nor Keep Accepting for one that is not mine
- ...or, when access is off, says so and its menu turns it on
- a chat opens; a phone is removed; the empty line and the groups have no menu
- a chat waiting for you: needs you, with a bell; no project, no empty part
- a click opens the remote chat tab with its key; the row knows its computer
- a computer never seen and never allowed anything: not seen yet, Nothing there; kept accepting
- a computer with no chat: one line, "No chats", with no menu of its own
- a kept one: Stop Keeping It Accepted instead
- a phone but no computer: this computer, a line that none is linked (Let Another Computer In), the phones
- a titled running chat: the state, the name with tool and account, the project
- an idle chat wears no state
- an offline computer: offline since when, grey, what it may do there; running only when known
- an offline one that is not mine: no start, no keep, but Reconnect
- an online computer I may start on: start there, what it may do, rename, keep accepting, reconnect link, unpair
- an online computer: online, the level this computer has there, how many run
- every %word% of package.json is in English and Turkish
- every command in these menus is declared
- in Turkish: this computer, the levels, running and the empty line
- inline: access on the row of this computer, Start There and What It May Do Here on a computer, Remove on a phone
- its chats, in its order, titled as the Chats panel titles them
- its own activity bar container, right after Projects, with its icon
- no phone paired: no Phones group
- nothing linked and no phone: no rows, so the welcome shows
- Start An Agent There is not offered on a computer that is offline
- the icon: 24 by 24, drawn in currentColor
- the order: this computer, the computers as the hub lists them, then the phones
- the phones: one group, with how many
- the row actions are not offered in the command palette, where no row is picked
- the sidebar's words are in both tables
- the title buttons: Let Another Computer In, Add A Computer, Open The Computers Page, Refresh
- the welcome has its two buttons, in both languages
- this computer: its name, and Computer Access on until when
- this computer: turn access off, or on

### deepseek

Satırlar: HES-04. PASS satırı: 34.

- a chat starts OpenCode
- a forced refresh asks again
- a key: signed in, the balance as the plan
- a new key is asked about at once
- a refused key asks for a new sign-in
- a server error: the same
- a used-up balance says so
- an answer with no balances: the API named, nothing made up
- an OpenCode card gets no DeepSeek setting
- and nothing else is narrowed: only the starting model is set
- DeepSeek chats do not sleep, like OpenCode's
- DeepSeek is a tool, named DeepSeek
- every new string is in English and Turkish
- every tool has its logo, DeepSeek too
- in ACP mode
- it is not a single-sign-in tool nor one that works without a sign-in
- it runs on OpenCode
- its sign-in is OpenCode's, straight to DeepSeek
- no answer: still usable, the balance unread
- no key: not signed in
- no usage window and no identity are made up
- other tools keep the plain message
- read again within a minute: the last reading, not asked again
- starting on a DeepSeek model
- the balance is asked of DeepSeek with the key
- the chat knows its name and colour
- the editor gives it a colour
- the key is not part of the status
- the message names OpenCode (English)
- the message names OpenCode (Turkish)
- the phone gives it a colour and its notes
- the side panel knows DeepSeek
- two currencies are both shown
- with the card's own data folder

### device-shims

Satırlar: PRV-06. PASS satırı: 61.

- … and it is shown once it runs, for the chat that asked
- … and shown for the chat once it boots
- … and the hub is asked to show that device, for the chat
- a command without a device after one with it, in the same chat: that device
- a device still booting: the wish waits
- a running device named by the command is shown at once, for its chat
- a terminal's command: no chat, for the focused window
- an agent's PATH starts with the shims
- another chat asking for it gets it too
- emulator -list-avds: passed on unchanged
- emulator @AVD (Expo): started with -no-window
- emulator already headless: unchanged
- emulator: -no-window after -qemu is qemu's, not the emulator's
- emulator: an ANDROID_HOME without an emulator falls back to the one found
- Faustian's own runs: headless, and no second card (quiet)
- install gives the folder for the PATH
- Linux: the emulator only
- macOS: open, osascript, xcrun and emulator
- no device named (open -a Simulator): the one booted last
- no SDK any more: the emulator shim is removed
- no SDK: no emulator shim
- off: an agent's PATH is the usual one
- off: no folder for new sessions' PATH
- off: open -a Simulator opens Simulator
- off: osascript asks for real
- off: the emulator opens its window as before
- on again
- open -a <path>/Simulator.app: swallowed
- open -a Safari: passed on
- open -a Simulator (Expo): swallowed
- open -b com.apple.iphonesimulator: swallowed, no device named
- open <Xcode>/Simulator.app (React Native): swallowed
- open of anything else: passed on unchanged (spaces kept)
- osascript: anything else is passed on with every argument
- osascript: bringing a process that is not an emulator to the front is passed on
- osascript: Expo's "is Simulator running?" is answered yes
- osascript: quitting Simulator is passed on
- osascript: Simulator activate is swallowed and shown instead
- PATH: the shims come first, once
- paths with quotes are quoted for sh
- surface.js reads its arguments
- the same device for the same chat is not shown twice in a row
- the shims are executable
- watch: a chat's emulator window is hidden and shown in that chat's preview
- watch: a new Simulator.app after the user's quit is hidden again
- watch: a window just hidden is not looked at again at every tick (osascript is not free)
- watch: after "Bring Simulator To Front" Simulator.app is shown and left alone
- watch: an emulator Faustian did not start is left alone
- watch: an emulator is surfaced once, not at every look
- watch: an emulator's AVD and chat from its arguments and environment
- watch: around a boot it is looked at again at once
- watch: not on Linux (no window to hide there)
- watch: off does nothing
- watch: one Android Studio started is not
- watch: one started from a Faustian terminal is Faustian's too
- watch: Simulator.app and the emulators with a window are found; headless ones are not
- watch: Simulator.app is hidden (never quit)
- Windows: none
- xcrun simctl boot that fails: its exit code, nothing shown
- xcrun simctl boot: booted for real, then shown
- xcrun: everything else passed on, nothing shown

### devices-hub

Satırlar: PRV-05. PASS satırı: 16.

- a window lists devices through the hub
- an agent without the devices grant is refused
- an agent's command may ask to see a device (it waits for it to run)
- device operations in Link's table
- erase and delete are marked destructive and always confirmed
- errors come back as errors
- nothing is marked as booted by Faustian in a new home
- run configurations through the hub
- runs and Metro servers listed
- runtimes and device types
- simulators listed with id, runtime and state
- the hub says it has the device service
- the hub says when its code was written, for a newer build to replace it
- the user's terminal has the devices grant
- the window is told to show it beside the agent's own chat
- unknown device operations are refused

### devices

Satırlar: PRV-04, LIM-03. PASS satırı: 82.

- a broken runs.json reads as none
- a failing step fails the run with its reason
- a name two devices share is an error naming both
- an unknown device is an error
- bare React Native: iOS workspace and Android
- boot over the budget fails with the running devices
- budget: a boot that fits
- budget: a quarter of the memory by default
- budget: at the most devices
- budget: never under critical memory pressure
- budget: over the budget
- build errors: file, line, column and message
- build errors: repeated ones once
- build errors: warnings are not errors
- build errors: without a column, without a file, and Kotlin's
- closing the hub on a hand-over does not shut devices down
- create: made from a device type and runtime, marked as Faustian's
- delete of Faustian's own device does not ask
- devices: a runtime that is not installed is named from its id
- devices: every device listed
- devices: runtime and device type names
- devices: state in Faustian's words
- erase from a Link caller asks the user
- erase from a window without its confirmation is refused
- erase refused when the user says no; nothing erased or shut down
- erase when the user says yes
- Expo run: expo run:ios on the device and Metro's port, without its own bundler
- Expo run: Metro on 8081, or the next free port
- Expo run: Metro, a native build, then the development client opened
- Expo run: the app is pointed at Metro through its scheme
- Expo with a development build, iOS and Android
- Expo without a development client runs in Expo Go
- Expo's ios/ folder is not an Xcode app of its own
- frames: a viewer that acknowledges gets many
- frames: a viewer that does not gets one, never a backlog
- frames: an acknowledgement brings the newest at once
- frames: equal frames are not sent again
- frames: the source stops after its last viewer leaves
- Gradle with an application module and its id
- idle: 0 minutes means never
- idle: a notice says what was shut down
- idle: Faustian's idle device is shut down
- idle: only devices Faustian booted, idle long enough, unused
- idle: the user's booted device is left alone
- launch output gives the process id
- log lines from ndjson
- logs: filtered, with their source and a mark for the next call
- memory: a simulator and everything below its launchd_sim
- memory: each simulator on its own
- memory: emulators by AVD name
- Metro ports are kept per folder
- Metro stops a while after the last run of its folder
- MJPEG: a frame that grows without end is dropped
- MJPEG: a partial frame waits for its end
- MJPEG: frames cut at their markers
- native code changed: built again
- node_modules and Pods are skipped
- privacy reset is not offered to Link callers
- reload goes through Metro
- resolve by name and runtime
- resolve by UDID
- runs.json: saving a name again replaces it
- runs.json: version, name, no absolute folder
- runtime names from ids
- runtimes: name, platform and device types
- saved configurations come first, with their folder
- screenshot: a file and the picture
- second run, same fingerprint: no native build
- second run: quick (under 5 seconds)
- second run: the old run of the same configuration was replaced
- second run: the same Metro
- service: boot answers with the device's state
- service: Faustian remembers what it booted
- service: the list, with Faustian's marks
- service: windows are told the list
- stop: the app is terminated
- the log stream's header is not a line
- tools: found on the given path
- two worktrees: two derived data folders
- two worktrees: two Metro servers on two ports
- Xcode: a workspace hides its own project
- Xcode: one configuration per shared scheme

### docker

Satırlar: PRV-07, SEC-12, DGW-01, DGW-02, DGW-04. PASS satırı: 112.

- a folder's project shows before it runs
- agents: each chat's whole tree, the biggest program named
- api version: lower of server and tested, refused below 1.41
- app root found from the extension host
- choose: setting, then saved, then current running, then first running
- compose command: down with volumes
- compose command: project, files, rebuild waits
- compose config: environment, build args, secret labels and secret contents hidden
- compose files: name: in the file (normalized), override added, docker/ with .env name
- containers without a project apart
- context folder is the sha256 of its name
- contexts found; current one first
- counts and worst health
- cpu: from two samples, times the cpus
- cpu: no previous sample gives nothing
- demux: frames split across chunks and several in one
- describe: colima by its path
- describe: Docker Desktop
- describe: OrbStack
- describe: Podman by its component
- destroy with the user's yes runs
- destroy without a confirmation, or with a no, removes nothing
- DOCKER_CONTEXT from the login shell picks the context
- DOCKER_HOST comes first and is the current one
- docker: the VM's size on the Mac, containers inside it per project
- editor: its processes, without the agents' trees
- engine env: a socket without a context
- engine list holds no certificates or connections
- fake engine found from DOCKER_HOST and named
- footprints: parsed with their units, headers skipped
- groups add up to the used memory with the rest
- groups sorted by memory
- inspect: every environment value hidden, names kept
- inspect: secret-looking label values hidden, others kept
- inspect: the hidden count
- inspect: the original is untouched
- kind from a socket path
- known sockets: OrbStack and a colima profile
- label
- lines: partial lines, CRLF, a character split across chunks
- Link inspect: names of variables, never values
- Link logs: lines with secret values masked
- Link logs: stderr only
- Link restart without the docker grant is refused
- Link: read rows need read, operate rows the docker grant, no destroy rows
- Link: the rows are in link/ops.js and check their arguments
- Linux: PSI levels
- Linux: used = total - available; swap; PSI pressure
- log masking: secret-looking values only
- logs followed: stdout and stderr lines, in batches
- logs: a new line arrives in the next batch
- logs: a second viewer shares the stream and gets the buffer
- macOS: pressure levels
- macOS: used = app + wired + compressed, as Activity Monitor
- memory: a stopped container has none
- memory: cgroup v1 subtracts total_inactive_file
- memory: cgroup v2 subtracts inactive_file
- memory: older engines subtract cache
- multiplexed by content type
- no command lines kept
- no content type: TTY means raw
- no polling: only the one container is read again, never the whole list
- no stats requests while nothing is shown
- normalize: exit code; a stopped container has no health
- normalize: health from the status text, ports once for IPv4 and IPv6
- one socket listed once (a link to it is the same)
- parseHost
- project logs merged by time
- projects of open folders first
- prune is refused to an agent without even asking
- ps parsed, names with spaces kept
- query string: objects become JSON
- raw stream by content type
- resolve: a service in the caller's own project
- resolve: a unique id prefix of three or more
- resolve: an ambiguous id prefix is an error naming both
- resolve: container name and id prefix
- resolve: nothing found
- resolve: project/service
- resolve: two projects with the service is an error naming both
- ring: keeps the last N lines
- ring: kept within its byte size
- ring: lines after a position
- sampler: back to slow when the view goes
- sampler: its own cost is counted
- sampler: slow while nothing looks, fast while a view is in sight
- search: a line among 5,000, quickly
- search: text ignores case, /regex/ works
- simulator: its launchd_sim tree
- ssh and tls contexts parsed
- start hints
- stats once shown: memory without cache, CPU from two samples
- stats stop when nothing is shown again
- stop through the tier rules; the event shows it exited within a second
- subtree
- summary: what it says, and no environment
- swap parsed
- system: false: no socket outside the home, the home's still
- the event stream dropping is noticed
- the view's list is there within 300 ms
- tier: an agent operates in its own project, asks elsewhere
- tier: automatic approval does not answer destroy
- tier: destroy always asks a person, whoever calls
- tier: operate over Link needs the docker grant
- tier: prune is for people only, destroy never from the phone
- tier: read is for everyone
- tier: unknown callers get nothing
- timestamps: a line without one is kept whole
- timestamps: split and padded so they sort as text
- vm_stat parsed
- Windows: the Docker Desktop and Podman named pipes are known
- worktrees: same repository, each with its worktree

### ghost-tabs

Satırlar: SOH-19. PASS satırı: 8.

- ...and two keep both
- a filled tab behind is left, by its place and title
- a filled tab counts in its own group only
- a tab that is not a chat is never one
- nothing to look at gives nothing
- of two tabs with one title, one filled chat keeps one
- the chat tabs behind the one in front are shells
- the tab in front is left, also before Faustian has filled it

### html-preview

Satırlar: PRV-02. PASS satırı: 16.

- a dot file is not given
- a file that does not exist gets no address
- a file that is not a page gets no address
- a folder itself gives nothing (no listing)
- a link that leads out of the folder is not followed
- a name with spaces and letters outside ASCII works
- a page written again gets a new address, so it is loaded again
- a wrong word gives nothing
- nothing above the folder is given
- nothing is written: POST and PUT are refused
- only .html and .htm are pages
- stopped: the address no longer answers
- the address is on this computer only, behind a random word
- the files beside it load with their types
- the page is given as HTML, not kept
- the same folder keeps its word

### jobs-hub

Satırlar: JOB-03. PASS satırı: 73.

- ...on the free model its tool offers
- "run again on a free model" from the window: the free model, not the job's paid one, and it works
- "run with another account" from the window: that account, this once
- a failed run notifies the window
- a job an outside client creates starts disabled
- a launched run ends done, with the reply, the tokens and the account
- a model the agent does not offer fails the run, never replaced
- a paused job is skipped
- a provider's balance error fails the run with a balance reason, not a bare error
- a run is skipped with reason quota when the reading is above the limit
- a run that never ends fails at its timeout
- a second run of one account waits
- a skipped run exits with 7
- a third concurrent run waits
- a viewer tab gets the run whole, then its changes
- a window's readings replace the old ones
- a zero balance does not skip the run: it starts on that account
- an agent cannot change a job
- an agent cannot pause a job
- an agent in a job's run cannot run jobs
- an agent lists jobs
- an agent may list jobs, and may not run them while agentsMayRun is off
- an agent's call to create a job is refused
- an allowed command passes without a card; one with shell operators and a denied one do not
- an answer from a chat screen (the phone's path) is taken
- an outside client can never set automatic approval
- an outside client without the jobs grant cannot list jobs
- an unknown job exits with 4
- an unlisted command makes the run "needs you"
- automatic approval not confirmed in the editor: skipped
- changing its folder needs a new confirmation
- confirmed: it runs and its cards are allowed once
- faustian job run … --wait --json runs it with no window focused
- faustian jobs --json lists the jobs
- faustian runs <job> --json lists its runs
- from Link a run cannot be changed: no free model is forced there
- input from an agent reaches the prompt as quoted data
- its agent process is gone after the kill wait
- jobs.create makes the job file
- jobs.create refuses a job with an unknown account
- jobs.delete removes the file, the history stays
- jobs.history has the run, newest first
- jobs.list lists it
- mode and model are set before the prompt (by value or name)
- no real system command ran: only the stand-in, and no keep-awake
- overlap skip: a second run of a running job is skipped
- run_job is refused while agentsMayRun is off
- runs of one account never overlapped
- runs.cancel cancels a running run
- runsPerDay: a run past the day's limit is skipped
- the agent got the job's note and the faustian MCP server, in the job's folder
- the agent was asked to cancel first
- the agent's MCP tools: list_jobs, job_history, get_run; no run_job, create_job or update_job
- the agent's OUTCOME: failed line fails the run with its reason
- the answered card let it go on; the unanswered one was rejected after askMinutes
- the hub counts the active and waiting runs
- the hub ends once nothing is connected and no run is active
- the hub log has runs, outcomes and decisions, never the prompt or the reply
- the hub offers the jobs feature to windows
- the record keeps the trigger, the account, the turns and a transcript
- the record lists every decision and who made it
- the record says who answered: the chat screen, then the timeout
- the run is a chat every client sees, waiting for permission
- the terminal has the jobs and jobsAdmin grants
- the token log has the turn with its job and run
- the viewer is told when the run's chat is gone
- the waiting runs start when slots free, and all end done
- the window is told it needs you
- the window is told why, with the job to run again
- with a fallback account it runs with that one, and says so
- with a fallback that has credit, the zero-balance account ranks below it; the record says why
- with agentsMayRun on, an agent runs a job; its input is wrapped as data
- with the window reloaded mid-run, the run goes on and ends done
- **FAIL** the reloaded window follows it again (whole first, with the earlier text)

### jobs-runview

Satırlar: JOB-05. PASS satırı: 18.

- a balance failure is said in words, the provider reason kept
- a decision in words
- a gone account shows nothing rather than its id
- a lost runner is Faustian's words
- a skipped page says why in Turkish
- a stop names who stopped it
- an unknown skip reason is still Turkish
- English has the same words
- no empty "› " heading for a prompt with no label
- no transcript says so
- skip notices pass the reason through skipReason
- skip reasons in Turkish
- the account by its label, not its id
- the agent's text is escaped
- the page runs no scripts
- the transcript is a page, not an Untitled document
- the trigger is words, not "launch"
- turns and tokens in Turkish

### jobs-schedule

Satırlar: JOB-02. PASS satırı: 17.

- a hub answers after the ticks
- a later tick starts a hub again
- its record says it was late and why
- macOS: the launchd agent is written and bootstrapped
- missed: skip writes a skipped line, reason missed, and runs nothing
- no scheduled job left: the alarm is removed
- nothing outside the scratch home was asked of the system (every command went to the stand-in)
- nothing ran for a time still ahead, or for a launched job
- only one hub took the socket
- the hub exits again when idle
- the hub with no window exits when idle
- the jobs the alarm counts: the scheduled ones only
- the missed occurrence ran once, late, by the schedule
- the occurrence is saved in the state, so it is not run again
- the same occurrence does not run twice
- the stable script the alarm starts is there
- two ticks at once both end well

### jobs

Satırlar: JOB-01, JOB-04, LIM-06. PASS satırı: 106.

- alarm: a job not for when Faustian is closed, or paused, needs no alarm
- alarm: a weekday job gives five calendar entries
- alarm: another time zone falls back too
- alarm: day of month and weekday both give entries
- alarm: every five minutes needs only twelve entries (any hour)
- alarm: in a scratch home, no real system command runs even without the stand-in
- alarm: Linux status says when lingering is off
- alarm: Linux: removed
- alarm: Linux: units written, timer enabled
- alarm: macOS status: on
- alarm: macOS status: turned off in Login Items
- alarm: macOS: removed when no job needs it
- alarm: macOS: written and loaded
- alarm: more than 48 entries falls back to every five minutes
- alarm: no WakeSystem is written
- alarm: plutil -lint passes on the five-minute plist
- alarm: plutil -lint passes on the plist
- alarm: systemd timer has the calendars, Persistent and the service
- alarm: the plist runs the stable script at load and at the times
- alarm: the script is owner-only and runnable
- alarm: the script runs the build's Node and logs when the app is gone
- alarm: the task falls back to every five minutes
- alarm: the task runs only while logged on, starts when available, no administrator
- alarm: the task XML is balanced
- alarm: the wake hint is a command to copy, never run
- alarm: the Windows script and its hidden launcher
- alarm: unchanged jobs change nothing
- alarm: Windows status
- alarm: Windows: the task is created from its XML, by the user
- alarm: Windows: the task is deleted
- alarm: Windows: the XML is UTF-16 with a byte order mark
- cron: @daily and @hourly
- cron: 31st only in months that have it
- cron: 7 is Sunday
- cron: a backwards range refused
- cron: a doubled time runs once, the first time (Berlin)
- cron: a skipped time runs at the first minute after the jump (Berlin)
- cron: a value out of range refused
- cron: an unknown time zone refused
- cron: at in the past never runs
- cron: at runs once
- cron: day of month or day of week, when both are given
- cron: described in short Turkish words for Pano
- cron: described in words
- cron: Feb 29 found years ahead
- cron: four fields refused
- cron: Istanbul 09:00 is 06:00 UTC
- cron: lists and month names
- cron: New York fall back: the doubled 01:00 runs once
- cron: New York spring forward: the skipped hour runs once, at 03:00
- cron: next five weekdays at 09:00 (Istanbul, no daylight saving)
- cron: presets
- cron: steps, ranges and names
- policy: .. out of the folder is not inside
- policy: "git log *" takes "git log" alone
- policy: a job that runs commands writes
- policy: a link out of the folder is not inside
- policy: a relative path is inside
- policy: a summary says the kind and the command, no content
- policy: an allowed command passes
- policy: an edit naming no path is not inside
- policy: an MCP tool by server and tool
- policy: an unlisted command is unlisted
- policy: Codex's command list
- policy: deny wins over allow
- policy: edit inside the folder
- policy: edit outside the folder is not
- policy: execute-raw matches the whole text
- policy: fetch by host
- policy: read and search
- policy: read:inside limits reads
- policy: shell operators never match an execute rule
- policy: think is not allowed unless listed
- scheduler: a clock set back does not repeat occurrences
- scheduler: a job made just before its time runs even if first seen after it
- scheduler: a job seen for the first time starts counting, nothing caught up
- scheduler: a late timer runs on time when within the minute
- scheduler: a paused job does not run, and its time passes
- scheduler: after a sleep gap, missed once: one late run
- scheduler: after a sleep gap, missed skip: nothing runs, one skipped entry
- scheduler: an old job seen for the first time catches nothing up
- scheduler: due on time
- scheduler: more than missedWithinHours late is skipped even with once
- scheduler: resuming does not catch up what passed while paused
- scheduler: the next five runs
- scheduler: the same occurrence never twice (a second tick in the same minute)
- schema: a bad cron is reported
- schema: a good job passes
- schema: a missing account is reported
- schema: a missing folder is reported
- schema: an id must be a slug
- schema: an unknown account is reported
- schema: an unknown field is reported
- schema: later phases are refused by name
- schema: prompt or promptFile, one of them
- schema: wrong types and ranges
- store: changing the folder needs a new confirmation
- store: defaults filled in
- store: job files are owner-only
- store: jobs listed, with the broken ones and their problems
- store: old transcripts are removed, records kept
- store: records found by run id, history read past a half line
- store: run ids sort by time
- store: slugs
- store: state and settings are not jobs
- store: the timeout is capped by the setting
- **FAIL** cron: fast enough for a check every minute 4677 ms

### lan-port

Satırlar: BAG-01. PASS satırı: 9.

- ...and it does not go on trying on its own
- ...and no address of the taken port was ever given as ready
- ...every address it gives has that port
- ...where the page answers
- ...with no error left over
- every port taken: failed, naming the ports
- Same Wi-Fi is up on the next port
- stopping says off
- the log says the port moved

### link-hub

Satırlar: HUB-01, SOH-26. PASS satırı: 41.

- a chat summary has key, nickname, state
- a client cannot register chats
- a client cannot turn on phone access
- a closed window's chats are gone
- a nickname's last word finds the chat
- a word two chats share is an error naming both
- accounts through a window
- accounts with no window refused
- an agent reads Docker with the read grant only
- an unknown chat is an error
- arguments are checked against the table
- chat.read by key, the page before
- chat.read by nickname: last page
- chats filtered by state
- chats of both windows listed
- docker prune is not a Link operation
- docker reads go to a window with the grants
- docker restart needs the docker grant
- every operation in the table has a grant and a description
- hub socket is up
- phone access off: its port closes
- phone access on: its port listens
- projects through a window
- settings alone leave phone access off
- the hub ends once nothing is connected
- the hub has every feature a window needs
- the hub still runs
- the log records clients and phone access
- the socket stays up after phone access is off
- the terminal has the items, projects, devices and docker grants
- the user's terminal may restart a container (the window decides)
- transcript: paging
- transcript: sender kept, long text cut with a note
- transcript: the open permission card is given
- transcript: tools give paths, no diffs, a few output lines
- unknown arguments are refused
- unknown operations are refused
- whoami: a local client without a token or a chat is the user's terminal
- windows are told it is off
- windows are told it is on
- windows are told the hub protocol

### link-terminal

Satırlar: —. PASS satırı: 35.

- --queue waits for the turn to end instead
- ...Allow in the window sets it
- ...and it sets the hop counter back, as the user writing does
- ...and one given anyway is dropped, not used
- ...as the user's own message, with no sender label
- ...the first message is the user's, and the chat says it was started from the terminal
- ...which still lists chats
- a faustian-mcp connection without a token is not the user's terminal
- a mode that asks first needs no confirmation
- a token Faustian no longer knows: refused, not the user
- allow --always from the terminal (only the user may)
- an automatic mode with --yes: the window asks, and no answer changes nothing
- auto-approve off
- auto-approve on --yes, allowed in the window
- chat.option and chat.autoApprove are no MCP tools
- FAUSTIAN_CHAT of a closed chat: reading only
- FAUSTIAN_CHAT: a message goes as the agent's, labelled and counted
- FAUSTIAN_CHAT: allow is refused (exit 5)
- FAUSTIAN_CHAT: auto-approve is refused, on its own chat too
- FAUSTIAN_CHAT: its own chat cannot be messaged
- FAUSTIAN_CHAT: options are refused
- FAUSTIAN_CHAT: starting follows the agent's rules (own folder or a project)
- faustian.cli.unattendedAutoApprove skips the window's question
- never a chat token
- never the message text
- reject from the terminal
- send --wait prints the reply (reply.wait)
- send from the terminal goes to an idle chat
- start --continue opens the earlier chat
- start from the terminal: any folder, with a first message
- stop from the terminal
- the chat's token in the environment marks it as that chat as well
- the hub logs the terminal's actions
- the terminal's arguments are not MCP tool arguments
- to a busy chat the message joins the running turn

### mac-update

Satırlar: GNC-02. PASS satırı: 17.

- a download that fails its check is refused
- a name with a quote in it is handled
- a release without a Mac build has none
- an unsigned Faustian is not updated this way
- and nothing is left beside the app
- and stays as it was
- no app folder, no update
- nothing is left beside it
- once it has quit, the new app is in place
- the app folder is found from the app root
- the file for this Mac is chosen
- the new app is in place
- the new app waits beside the old one
- the script ends well
- while Faustian runs, nothing is replaced
- with the new app gone, the old one stays
- without permission to replace the app it says so

### machines-agents

Satırlar: LNK-04. PASS satırı: 58.

- ...after each window asked its user
- ...and a chat says it stopped after 8
- ...and A still gets B's answer
- ...and of the same group: started
- ...its turns are counted with the laptop's name (the token log's by)
- ...nor from the desktop toward the laptop
- ...while the user's own messages still go (the level is Start)
- ...with a notice of who started it, from where, and with which account
- ...with the laptop's name in the desktop window's log
- .env is refused
- "allow always" from another computer is refused by the target's window
- "allow once" from the laptop's tab answers the card on the desktop
- ~/.ssh/id_ed25519 is refused even when the chat named it
- a file outside the chat's folder is refused
- a file over 2 MB is refused
- a message sent twice with the same id is delivered once
- a message to an offline computer waits in the outbox
- a new link lets no agent across, on either side
- a permission answer typed then is refused: the desktop is offline
- a remote chat's tab gets its snapshot through the window part
- A waiting for B while B, in that turn, asks A with wait is refused at once
- a waiting message can be withdrawn
- accounts of the desktop: label, tool, usage left; never a folder
- agents read other computers' chats, not their files (no file tool)
- an account of another group on the other computer: refused
- an account the desktop does not have is refused
- an agent asks an agent on the other computer and gets the answer in the same call
- an agent cannot answer a card on the other computer
- an agent cannot turn on automatic approval there
- an agent may start agents there only in a known project
- an agent started by another computer's agent starts none
- an agent starts on the desktop with its account in its project, and the first reply comes back
- an outbox message older than outboxHours is dropped, with a notice
- back again: each waiting message is delivered once
- file.list lists the chat's folder without secrets
- file.read by an agent is refused
- file.read gives a text file of the chat's folder
- list_chats gives the other computer's chats, with the computer and canMessage
- list_machines
- New Agent on the desktop with "Report back here": the reply comes to the laptop's chat
- no log on either side has an account's folder, a key, .env content or a message
- once allowed, not asked again
- started without waiting, the reply comes to the starting chat with the computer in its label
- the desktop asked its user first (reach "ask")
- the desktop is offline for the laptop
- the desktop logs each file read with its path and size
- the hop counter crossed with the message
- the label names the sender's computer
- the outbox is listed for the tab
- the windows hold the list of computers
- turned on for this link on the desktop, apart from the level
- two agents on two computers stop: one counter for both
- two computers paired through the real windows
- typing in the tab while away is kept; stopping is refused
- while off, the desktop refuses an agent's message, saying where to turn it on, and asks nobody
- while off, the desktop refuses an agent's start too, with the same reason
- with Steer, the other computer gives no accounts and no usage
- writing to either chat lets them go on

### machines-cli

Satırlar: LNK-01, CLI-02. PASS satırı: 37.

- -m Desktop chats: the desktop's only
- ...--agents off turns them off again
- ...--agents takes on or off: exit 2
- ...and as a table
- ...and is delivered once when the desktop is back
- ...and its hub stays up with no window, while it accepts computers
- ...and the laptop may no longer send: exit 5
- ...as a table with a COMPUTER column
- ...back to steer, as text
- ...its agents are off by default, and the text says so
- ...not to a name with ":"
- ...the laptop adds it, both compare the code, and the terminal says it is paired
- a nickname only the desktop has reaches it
- an unknown computer: exit 4
- chats --all-machines: this computer's and the desktop's, with the computer
- faustian machines lists both, online, with what this computer may do there
- faustian send desktop:Temel "…" --wait prints the reply
- FAUSTIAN_MACHINE=desktop does the same
- machine accept in a script without --yes refuses: exit 5, nothing paired
- machine accept starts the hub on a computer without one and prints a pairing link
- machine access off
- machine access on --hours 1
- machine add on the laptop and machine accept on the desktop pair them
- machine grants Laptop --agents on turns its agents on, the level kept
- machine grants Laptop --see sets it, on the desktop
- machine rename
- machine revoke in a script needs --yes: exit 5
- machine revoke unpairs on both sides
- plain chats stays this computer's
- sending to an offline computer: exit 8, saying --queue would keep it
- show with --machine reads the desktop's chat
- start --machine Desktop without the start grant is refused: exit 5
- the build server shows in the laptop's list of computers (the sidebar's), online
- the desktop's window was not asked: its terminal was
- the hubs' logs carry no message text
- two levels at once: exit 2
- with --queue it goes to the outbox

### machines-hub

Satırlar: LNK-03. PASS satırı: 56.

- a card answered from the laptop: as allow once or reject only, with its name
- a link to nowhere fails
- a message from the laptop's tab reaches the desktop's window with the laptop's name
- a nickname only the other computer has finds its chat
- a pairing link used once is refused
- a pairing was under way
- a reconnect link brings the computer back without a new approval
- a recorded session replayed later is refused
- a refused pairing leaves no link
- a window follows a remote chat
- access is on
- after expiry the desktop accepts no computer
- after revoke the computer is unknown
- after the time no new computer is taken: the pairing is closed
- an expired pairing link is refused
- automatic approval is not sent from another computer
- both confirm: paired
- chat.read by the full key
- chat.read with a computer prefix
- chat.send from the laptop's terminal is the user's own message there
- chats.list for every computer has a computer for each
- chats.list with machine
- every round arrives once, in order
- grants cannot be changed over the link
- it gets a full snapshot first
- Link followers get chat.update events with the computer in the key
- machines.json is owner-only and holds no private key
- machines.list
- paired again
- paired for the kept-access check
- pairing needs the caller's yes too
- pairing needs the target's yes
- revoked on the desktop: the laptop drops the link within a second
- revoked on the laptop: the desktop drops it within a second
- signing in is not sent from another computer
- the caller asked too, with the same code
- the desktop gives the laptop Steer by default; the laptop gives the desktop nothing
- the desktop's log names the laptop, the operation and the chat; never the text
- the expiry is logged
- the expiry with whenExpired pairing is logged as kept
- the laptop is told the desktop removed the link
- the laptop learns its grants changed
- the laptop sees the desktop's chats under it
- the laptop's log names what it sent where
- the link is a computer of mine
- the link is on both sides, online
- the paired computer stays connected
- the pairing link can be made again after expiry (it turns access back on)
- the pairing link has the hub's fingerprint and a one-time code
- the recorder saw the laptop dial through it
- the target asked with the compare code
- the wire carries ciphertext only: no nickname, no message
- turned off by hand, the kept computer goes too
- with See only, chat.send is refused by the desktop
- with See only, reading still works
- with See only, the tab's message is refused too

### machines-ui

Satırlar: LNK-02. PASS satırı: 46.

- ...and a name the hub refuses is said in the user's words
- ...and is delivered when the desktop is back
- ...and the sidebar is empty again, so its welcome shows
- ...and the sidebar, redrawn when the hub said so, under the desktop: the Chats panel's row
- ...and What It May Do Here was offered with its four levels, and its agents switch (off)
- ...its row: a green circle, open, and the menus of an online computer it may not start agents on
- ...the accounts say whose usage it is, with what is left, and no folder of theirs
- ...the agent starts on the desktop and opens here in a tab
- ...this computer says whether Computer Access is on
- .env is refused, with a warning
- a card answered then is refused: Desktop is offline
- a chat with no title of its own: the name as the title, said once
- a click on the chat in the sidebar opens its tab
- a file of the chat opens read-only from the desktop
- a message from the tab reaches the desktop, and the reply streams into the tab
- a message typed then waits in the outbox, and the user is told
- a titled chat: the title, then the name, tool and account; waiting for you is a warning badge
- Add A Computer with the pasted link pairs them; both were asked with the six digits
- an edit's diff opens from what the tab has, both sides read-only
- an idle chat wears no badge, an unknown state none either
- Computers (the Chats panel's monitor icon, the status bar item) brings the sidebar forward
- every state badge has its words in English and Turkish
- in the app, the version is the app's (product.json), as faustian --version says
- it opens in a tab titled with the computer
- its row says the name once: the title, then the tool and account, and the project
- Let Another Computer In copies a pairing link
- New Agent asks where, then which of the desktop's accounts and folders
- no secret crossed into the laptop's window
- offline: the chip turns grey and the banner says since when
- opening it again brings the same tab forward
- outside the app, the version is the extension's
- Rename from the sidebar
- Rename says a bad name while it is typed (":", eight hex digits, empty)
- Start Agents, in known projects, saved
- the Chats panel gets this computer and the desktop, and was redrawn
- the Chats panel shows the desktop's chat under it
- the Computers page lists the desktop: online, what each may do
- the Computers page shows the version the other computer runs: the app's
- the laptop's sidebar now offers Start An Agent There on the desktop, and says what it may do there
- the sidebar: this computer first, then the desktop, online, with no chat there yet
- the tab gets the chat with the computer's chip, and nothing to hand over to or link here
- this computer's tabs get the chip with its name
- Turn Off Computer Access on the desktop: the laptop's sidebar shows it offline, grey, since when, with Reconnect
- Unpair from the Computers page unpairs both
- with no other computer: no chip on the tabs, no computers in the Chats panel
- with See only the laptop's tab is read-only, and says so

### machines

Satırlar: LNK-01, LNK-05, LNK-07, BAG-06, LIM-05. PASS satırı: 29.

- grants: a new link is Steer on my computer and gives nothing the other way
- grants: a new link lets no agent across, mine or another's; nothing lets none
- grants: accounts for starting agents
- grants: agents is turned on by itself, and kept when the level changes
- grants: an operation not in the table is never allowed, even with start
- grants: clean keeps known fields only, and never auto (set in the editor, phase 4)
- grants: clean keeps the current level for an unknown one
- grants: every operation at every level (none, see, steer, start) as the plan's table says
- grants: none allows nothing
- grants: the accounts and their usage need start, not see or steer
- Link: no management operation takes `machine`, which would send it to that computer
- Link: pairing and managing computers is the terminal's (control), never an agent's, never an MCP tool
- mdns: a dns-sd browse line
- mdns: a dns-sd resolve line
- mdns: an avahi line
- mdns: another computer's key gives another name
- mdns: avahi lines of other services or names are skipped
- mdns: it changes every day
- mdns: the name is 16 hex digits
- mdns: the name is not the key's fingerprint, nor in it
- mdns: the same key and day give the same name (base64 or bytes)
- routing: post, upload and folders go only through the window's requests, reply.wait stays here
- ws client: a fragmented message is put back together
- ws client: a long message (64-bit length) arrives whole
- ws client: a server that does not switch protocols is refused
- ws client: an address that is not http(s) or ws(s) is refused
- ws client: the server reads a masked text message
- ws client: the server's unmasked answers are read
- ws server: an unmasked frame from a client closes the connection

### mcp-agents

Satırlar: HES-03, HUB-02, HUB-05, LIM-01. PASS satırı: 81.

- ...and a chat says it stopped after 8
- ...and A still gets B's answer
- ...and Allow lets it
- ...and is refused when it calls it anyway
- ...and list_chats says so
- ...and nobody is asked: it is the user's rule, not an amount
- ...and the question is still open
- ...and the question is then taken off the phones
- ...and the two are linked both ways
- ...asked again at the next 8, and refused without an answer
- ...asked in the window, by name and count
- ...nor one in an automatic mode
- ...the first message labelled
- ...with a notice of who started it and with which account
- ...with the question and the reply
- "allow always" is never offered to a client
- a call on its way when its client is removed: "not connected"
- a chat closed while a message waits: the caller is told
- a client cannot message a chat in automatic approval without autoChats
- a client with the permissions grant allows once
- a client's message is labelled with the name given in Faustian
- a group's name is compared without case or outer spaces
- a message a chat could not take after all (a failed wake): the caller is told why, not left waiting
- a reply not ready in time: pending with a messageId
- a reply stays for a later wait_reply
- a reply waited for is not sent to the sender's chat as well
- a stopped turn still answers the waiting message
- accounts with no group are a group of their own
- agents of different groups still message each other
- Allow from a phone lets the agent go on with nobody at the computer
- Allow in the same window links them
- Allow lets a fifth go
- Allow lets it go on, and the count starts again
- Allow lets it through
- Allow starts the fourth
- an account of another group: the start is refused, naming both groups and what it may use
- an account of its ownGroup group starts
- an agent cannot message its own chat
- an agent reaching an unlinked chat asks in that chat's window
- an agent started by an agent asks the user before it starts one; no answer refuses
- an outside client without the permissions grant is not offered answer_permission
- another chat cannot wait for someone else's message
- at a fourth start the user is asked; no answer refuses
- B asking A with wait while A waits for B is refused at once
- Deny refuses the call
- faustian.mcp.agentsMayStart off
- in a known project
- list_accounts says each account's group
- list_chats says whom an agent may message
- no message text in any log
- no token in any log
- not anywhere on disk
- once allowed, it is not asked again
- past 4 messages waiting for a reply the user is asked; no answer refuses
- reach "linked": refused without asking
- removing a client cuts it off within a second
- send_message with wait returns the reply in the same call
- start_agent needs the start grant
- start_agent opens a chat in the caller's folder and returns its first reply
- stop ends the turn and gives the state after it
- the chat says why
- the client list shows it online, without the token or its hash
- the client reads the open question
- the counter is shared: 3 more messages after 5 relays, then the user is asked; no answer refuses
- the hop counter goes with the message
- the hub log records clients connecting and refusals
- the hub refuses permission.answer sent by hand with a chat token
- the label in the other window
- the message shows in the target with the sender label
- the question goes to the hub for the phones, with the buttons' words
- the same across two windows
- the test's agent runs on the Work account
- the window log records calls
- two agents messaging each other stop
- wait_reply brings the reply
- with autoChats it may
- with no groups set, any account starts, as before
- without wait, the reply arrives in the sender's chat, labelled
- without wait: accepted at once
- writing to one lets them go on
- writing to the chat lets it go on

### mcp-same-work

Satırlar: HUB-04, LIM-08. PASS satırı: 60.

- ...Allow does not link them
- ...also for another chat of the same work, with no second note and no question
- ...Always allow frees that pair from the caps
- ...and a refusal is asked again at the next call, as before
- ...and Always allow keeps that folder
- ...and lets the pair go on without asking again
- ...and so does a fourth start in its own folder
- ...and so does the note's button
- ...and the chat says why
- ...and the chat says why, once
- ...and the hop counter asks, as before
- ...and the hop counter is left for agents of other work
- ...and the pair is the same work from then on
- ...and the two are not linked behind the user's back
- ...message without a question
- ...offering "Let it go on" (Devam etsin)
- ...offering Always allow
- ...read without a question
- ...reading it asks, with Allow and Deny only
- ...so starts there are not asked again
- ...whose button lets the work start agents again
- ...with Always allow among its buttons
- ...with one note for the group, not one per start
- ...with one note for the user, not one per message
- 12 agents busy in the folder tree: a start into it is held
- 30 starts into one work from two of its chats go
- a Deny (or no answer) is kept: the next call is refused without a new question
- a fourth start in another folder is asked once
- a start in another folder (a known project) is still asked, once
- a work-item project
- account groups still hold for agents on the same work
- after the user writes to the chat it is asked again; Allow lets it
- Always allow on reaching a chat links the two
- an agent started by an agent starts one in its folder without the question
- chats bound to items of the same project: the same work
- four calls at once to a chat of another folder: one question
- list_chats: a chat in a folder inside one's own may be messaged, marked as the same work
- list_chats: another folder is still "ask"
- no cap: past the hop counter, the hourly cap and 4 waiting, every message goes without a question
- past it the messages are held
- past the hop counter with another folder: one question for three messages
- read_chat of an unlinked chat in the same folder: no question
- send_message with wait: the reply, no question
- setting off: a chat in the same folder is "ask" again
- setting off: the hub is told
- sibling folders are not
- start_agent in its own folder past 3 starts: no question
- starts in its own folder are held past the guard too, with one note
- stop: no question
- the 200th message in an hour still goes
- the first agent and the one its child started elsewhere: the same work through the chain
- the guard is much higher than the old caps
- the home folder and the root do not hold everything under them
- the next start into that work is held, from any of its chats
- the same folder, or one inside the other, is the same work
- the setting is on by default and goes to the hub
- the target's window decides: its setting off, an agent of a window with it on is asked about
- wait_reply: no question
- when they finish, starts go again
- writing to the chat lets it go on

### mcp-server

Satırlar: HUB-03, HUB-06, SOH-26. PASS satırı: 42.

- ...and never offers answer_permission
- ~/.faustian/bin/faustian-mcp runs this Node with the server, owner-only
- a broken line is a parse error
- a client is added and its token given once
- a client with the default grants sees read and message tools
- a closed chat's token is refused
- a grant turned on shows its tools
- a tool of a grant that is off is refused when called anyway
- an agent calling answer_permission anyway is refused
- an agent is shown its tools without the hub
- an agent sees its tools and the browser's, never answer_permission
- an older version is spoken when asked
- an outside client never sees create_project, whatever its grants
- an unknown method is an error
- an unknown token is shown the default tools
- an unknown token: not connected
- an unknown tool is an error
- an unknown version gets the newest
- and the same as text for clients that read text only
- arguments out of range are refused with the reason
- create_project requires folder and title, and says where an agent may create one
- initialize answers without the hub
- list_accounts: an account not read yet has no limits
- list_accounts: an account's plan and limits, a model's own limit kept apart
- list_accounts: never the email, the sign-in or a folder
- list_chats gives structured content with you and canMessage
- no outputSchema for a version before structured results
- no structuredContent before 2025-06-18
- no token in the hub log
- no token in the window log
- no token on any server's error output
- no token: every tool says to connect the client
- ping
- send_message requires chat and text, limits timeoutSeconds
- the hub keeps only a hash of the token, owner-only
- the stable command starts the server
- the tool names match the ops table
- tools have input and output schemas from the ops table
- with a chat token and a client token, the server acts as the chat
- with agentsMayCreate on, an agent also sees create_project
- with Faustian closed, every tool answers "Faustian is not running"
- with it off, not

### msstore

Satırlar: JOB-07, GNC-06. PASS satırı: 55.

- __jobs-tick runs jobs/tick.js, without loading the CLI
- __mcp-server runs the MCP server
- --version and the help words run the CLI
- "" is refused
- "0.0.0-alpha.0" is refused
- "2.0.0-beta.0" is refused
- "2.0.0-beta.300" is refused
- "2.0.0-beta" is refused
- "2.0.0-ci.5" is refused
- "2.0.65" is refused
- "x" is refused
- 10.3.64 → 10.3.64999.0
- 2.0.0 → 2.0.999.0
- 2.0.0-alpha.1 → 2.0.1.0
- 2.0.0-beta.4 → 2.0.304.0
- 2.0.0-rc.2 → 2.0.602.0
- 2.0.1-beta.1 → 2.0.1301.0
- 2.1.0 → 2.1.999.0
- a CLI command in other case runs the CLI (as faustian.cmd)
- a CLI command runs the CLI
- a folder named like a command opens with .\ in front
- a path opens the editor
- a product.json without the flag: not the Store build
- an entry name is exact
- editor flags open the editor
- every word faustian.cmd sends to the CLI, launch.js does too
- faustianStore: microsoft: the Store build
- macOS and Linux are untouched by the flag
- msix.ps1 drops the marked parts with the same pattern
- no arguments opens the editor
- no comment holds "--" (not allowed in XML)
- no product.json: not the Store build
- open is the CLI's
- plan B: no exclusions and no unvirtualizedResources, runFullTrust stays
- plan B: still balanced Properties and Capabilities
- the alarm script uses CRLF
- the alias is the per-user WindowsApps one, expanded when the file runs
- the alias is tried first, with the entry and the arguments
- the entries exist
- the excluded folders are exactly the reviewed ones
- the excluded registry keys are exactly HKCU\Environment
- the exclusions need unvirtualizedResources, and runFullTrust stays
- the justification names every excluded folder and key
- the package needs Windows 11 (22000), where the exclusions are honoured
- the package version grows in semver order
- the real command list is read when needed
- the Store build: a fallback that cannot run is logged, and the alarm still ends quietly
- the Store build: the alarm goes through the alias
- the Store build: this build is the fallback, and a missing app is logged
- the virtualization namespace is declared and ignorable
- the zip and setup builds: the alarm runs the build by its path
- this checkout is not the Store build
- v2.0.0-beta.4 → 2.0.304.0
- virtualization is not turned off altogether (no desktop6 switches)
- without the alias: this build directly, as Node

### pair-leftovers

Satırlar: LNK-08. PASS satırı: 75.

- ...a computer not accepting now, too
- ...a reconnect that did not get through says so
- ...an unknown one in Turkish, the hub's words kept for the tooltip
- ...an unknown one is a Turkish line, the hub's words in errorRaw
- ...an unknown problem is not shown in English either
- ...and a new code is asked for, for the way chosen
- ...and its answer goes back with that id
- ...and shown on the page
- ...and so does its footer
- ...and the page shows them, auto off
- ...clicking one asks to change that way
- ...Cloudflare not publishing the address, with the pairing dialog's words
- ...nor given to the page
- ...so the dialog is back at its QR code
- ...the hostname field saves what is typed
- ...the hub's words only in the tooltip of the one without Turkish words
- ...the named tunnel needing a hostname and a token
- ...the used code is not shown again
- ...Token gir asks the extension, with no field for the token on the page
- ...with Otomatik, Aynı Wi-Fi, Hızlı tünel and Adlı tünel as checkboxes
- "already paired" is said in Turkish
- "does not accept computers now" is said in Turkish
- 0 hours stays 0 for the footer (not 12)
- a hostname that is not one is refused in Turkish, the setting stays
- a named tunnel without hostname and token says what it needs
- a real end time is kept
- a real end time is still a clock time
- a taken port is said in Turkish
- a used, expired or wrong link says what to do
- a way that failed says why in Turkish: the port taken
- access turned off with 0 hours says it stays open with no end
- an empty hostname clears it
- an expiresAt of 0 while on is no end time too
- an unknown refusal gets a Turkish line, with the hub's words for the tooltip
- an unknown way writes nothing
- Bağlantı yolları is on this computer's view
- Cloudflare not publishing the address is said in Turkish
- cloudflared missing is said in Turkish
- computer access with no end time has no end time for the page
- computer access with no end time has none either
- computer access with no end time is "süresiz", not an empty time
- every new word is there in Turkish
- every refusal of the pairing and add flow is said in Turkish
- Faustian's own Turkish words stay as they are
- hostnameOf: names with dots only
- in English: words too, not the socket's
- Link ile ekle: a used link is said in Turkish, not in the hub's English
- no answer was sent for the question the hub ended
- Otomatik off writes out the ways auto used
- Otomatik on writes "auto" alone
- phone access with no end time (8.64e15) has no end time for the page
- phone access with no end time has none either
- the Bilgisayar tab's link refused is said in Turkish
- the dialog is given the question's id with the phone's question
- the dialog says phone access is open with no end ("Süresiz açık")
- the end of a phone's question leaves a computer's digits
- the end of another question leaves them
- the hostname is kept without scheme and path
- the hub ending it reaches the dialog with the same id
- the hub ending this question takes the digits off the dialog
- the last way cannot be turned off: it says why, and the setting stays
- the named tunnel's hostname is empty at first
- the page is not given the hub's English for known reasons
- the page lists why each way is down, in Turkish
- the page says computer access is open with no end
- the page shows the Turkish line, with the hub's words only in its tooltip
- the phone's six digits are shown
- the refusals of the pairing flow were found in peers.js
- the sidebar says "bağlantı koptu", not "socket hang up"
- the token is never written to the settings
- Token gir asks for the token in the editor's secret box
- turning off Same Wi-Fi leaves the others
- turning on the named tunnel while auto writes the ways auto used, plus it
- with no setting, the ways are "auto": Same Wi-Fi on, the named tunnel off
- with phone access off there are no reasons to list

### pair-method

Satırlar: TEL-01, SEC-01. PASS satırı: 8.

- ...and opens the computer's own page, not the web page
- a code for a way that is not up carries no address
- a code for any way carries the addresses that are up, and says no way was chosen
- a code for Same Wi-Fi carries its addresses and names the way
- a way the hub does not know counts as any way
- each code is new
- Same Wi-Fi is up
- the log says which way a code was for

### phone-ask

Satırlar: SOH-02, HUB-05, TEL-04. PASS satırı: 12.

- ...and no other window
- a closed window's questions are not shown again
- a phone that connects later is shown the open questions
- a question that is over is taken off the phone
- Allow on the phone reaches the window that asked
- an answer to a question nobody asked goes nowhere
- an answer to a question that is over goes nowhere
- anything but true is Deny
- the hub gives a pairing link
- the hub logs who answered, not the question
- the hub says it knows `ask`
- the phone is shown the question

### phone-jobs

Satırlar: JOB-06, TEL-06. PASS satırı: 23.

- ...and resumes it
- ...with nothing but sums and names
- ...with the last run
- history: a cost in another currency adds tokens, not dollars
- history: a turn older than the span is left out
- history: an unknown span is seven days
- history: no log is an empty history
- history: nothing but sums and names leaves the log
- history: seven days, today last
- history: today's turns summed per account
- the hub logs the phone's job actions
- the hub says it knows jobs and history
- the job is still there, unchanged
- the phone cannot create a job
- the phone cannot delete a job
- the phone cannot update a job
- the phone lists the jobs
- the phone pauses a job
- the phone reads a job: its prompt and next runs
- the phone reads the run's record, which names the phone
- the phone reads the spending of seven days
- the phone runs a job now, without waiting for it
- the run ends and shows in the job's history

### phone-language

Satırlar: TEL-05. PASS satırı: 15.

- a language Faustian does not have gets English
- a language with a region is taken by its first part
- a name that is no language gets English
- a phone that says no language (an older page, the app) gets the computer's strings
- a window without any strings: none, and the phone still gets `ready`
- a window without the tables: the computer's strings, as before
- each table says its language
- English computer, English phone: English strings
- English computer, Turkish phone: Turkish strings
- the hub gives a pairing link
- the hub says it knows `lang`
- the tables are whole: every English key is in the Turkish one
- the tables differ where the chat reads them
- Turkish computer, a phone that says no language: Turkish strings, as before
- Turkish computer, English phone: English strings

### phone-open

Satırlar: TEL-06. PASS satırı: 14.

- ...and nothing of the chat itself
- ...several times smaller
- `z` must be true, not anything said
- a phone that says nothing gets the whole chat in one plain message
- a phone that takes the end first gets two messages
- a phone that unpacks gets it compressed, and it reads the same
- a short chat comes whole, in one plain message
- every update says the version of its item kinds
- first the chat's last 60 items, as a whole chat
- the end first works without compression too
- the first message is a small part of the whole
- the hub gives a pairing link
- the hub logs each opening: items, bytes, how long the window took
- then the 240 before them, as a round of changes that says how many go above

### phone-previews

Satırlar: TEL-06. PASS satırı: 60.

- check: ../ out of the folder is refused
- check: .env in the chat's folder is denied
- check: .git internals are denied
- check: a file in the chat's folder
- check: a file outside the folder is refused
- check: a file the agent pointed at, outside the folder
- check: a folder is not a file
- check: a link inside the folder to a file outside is refused
- check: a link with an innocent name to a secret is denied
- check: a linked folder inside leading out is refused
- check: a missing file
- check: a NUL in the path is refused
- check: a relative path is refused
- check: a secret the agent pointed at stays denied
- check: in the free area (home folder) only pointed-at files
- check: pointed at through a link, by its real path
- check: through the linked project folder
- denylist ignores case: a secret folder
- denylist ignores case: an account folder
- denylist ignores case: Faustian's own folder
- denylist: .aws/config denied
- denylist: .claude/.credentials.json denied
- denylist: .faustian/remote/key.json denied
- denylist: .ssh/config denied
- denylist: .ssh/id_ed25519 denied
- denylist: an account folder given by the window
- denylist: elsewhere/id_rsa denied
- denylist: elsewhere/report.pdf allowed
- denylist: Library/Keychains/login.keychain-db denied
- denylist: Projects/shop/.env denied
- denylist: Projects/shop/.env.local denied
- denylist: Projects/shop/.git denied
- denylist: Projects/shop/.git/config denied
- denylist: Projects/shop/.gitignore allowed
- denylist: Projects/shop/certs/server.key denied
- denylist: Projects/shop/certs/server.pem denied
- denylist: Projects/shop/environment.ts allowed
- denylist: Projects/shop/id_rsa.pub denied
- denylist: Projects/shop/src/app.js allowed
- file: .env refused as denied
- file: a file named in a reply, outside the folder
- file: a tool's location outside the folder
- file: an unknown chat
- file: an unmentioned file outside refused
- file: an unmentioned file outside the folder
- file: relative to the chat's folder
- file: the real path is given for the hub to check again
- list: no web addresses and no denied files
- list: recent images of the chat's folder
- list: text cards carry their first lines
- list: the chat's own files first
- read: a CSV as a table
- read: an image comes as base64 with its type
- read: an image over the limit is not read
- read: binary is not sent as text
- read: HTML as html text
- read: long text is cut, with a note
- roots: a linked folder counts by its real path
- roots: the home folder itself is not a root
- roots: the root folder is not a root

### phone-projects

Satırlar: TEL-06. PASS satırı: 32.

- ...and a plan's versions
- ...and changed nothing
- ...and never the answer's words
- ...and one item with its log
- ...and one project
- ...as the phone
- ...in its own worktree, not a folder the phone named
- ...with items
- a mode that is not one is refused
- an item with no branch has no diff, and says why
- Birlikte: no child waits for a sibling; other waits stay
- item.delete is refused from a phone
- item.edit is refused from a phone
- items.create is refused from a phone
- nope is refused from a phone
- plan.saveVersion is refused from a phone
- project.create is refused from a phone
- project.delete is refused from a phone
- reading is not held to the limit of actions
- reopening needs a comment
- Sırayla: each child waits for the one before it
- starting needs an account
- the hub logs the phone's actions, not its reads
- the hub says it knows projects
- the phone accepts a plan
- the phone accepts an item
- the phone answers an item's question
- the phone is told the project changed, by its id only
- the phone reads an item's diff as numbered lines
- the phone reads the projects, whole
- the phone starts an item; its chat opens in the window
- the window makes a project

### platform

Satırlar: —. PASS satırı: 36.

- ~ and ~/x and ~\x expand
- a client talks to it
- a folder is inside itself
- a pipe is told from a file
- ACP: lines ending in CRLF are read (Windows agents)
- an npm shim is read: its script, as JavaScript
- base names with either slash
- cmd quoting: a plain word
- cmd quoting: spaces, & and quotes are escaped
- cmd quoting: trailing backslashes are doubled before the closing quote
- killTree ends the process
- macOS and Linux: the socket file in the data folder
- macOS/Linux search path: PATH split at :
- macOS/Linux: `tool` is the executable itself
- macOS/Linux: a script gets its arguments exactly
- macOS/Linux: PATH joined with :
- macOS/Linux: the folder is 0700
- once closed, it is not seen as up (a pipe leaves nothing behind)
- PATH read whatever the case of its name
- POSIX paths: case matters
- program extensions on Windows: .exe and .cmd before .ps1; none elsewhere
- spawnSpec changes nothing off Windows
- the home folder shows as ~
- the socket (named pipe on Windows) is seen as up
- the socket file is owner-only
- the tree is running
- Windows paths: a sibling with the same start is not inside
- Windows paths: another drive is not inside
- Windows paths: case and slashes do not matter
- Windows paths: inside, across slash styles
- Windows search path: no folder twice, whatever its case
- Windows search path: npm, Claude's installer, WinGet and PATH (split at ;)
- Windows: `tool` is found as tool.cmd, never the bare shell script
- Windows: another home is another pipe
- Windows: the hub is a named pipe with the user and a hash of the home
- Windows: the same home in another case is the same pipe

### preview-browser

Satırlar: PRV-03. PASS satırı: 62.

- a card closes
- a card that is not a web address is kept blank
- a card's key is web:<id>, and back
- a chat has at most 8 cards: the next one is refused, none is dropped
- a chat reopened after a restart (a new tab, the same session) finds its cards
- a chat starts with no cards
- a chat with no session keeps its cards for this run only
- a favicon that is no picture is left out
- a full address stays as it is
- a host gets https
- a large screenshot is encoded whole
- a message with other keys is refused
- a new card's id fits the frame's pattern
- a page with no single </head> stops the build
- a page with no title is named by its host
- a popup keeps the id the editor gave it
- a report with an address of another kind keeps the old one
- a screenshot is named by the page and the time, as one word
- a screenshot name has no path in it
- a screenshot's bytes become base64, from the editor's buffer too
- a single word that is no host is searched
- a too long address is refused
- an address already shown uses that card
- an address with spaces in front and behind is trimmed
- an area larger than the webview is cut to it: the page never covers the editor
- an area outside the webview is not shown
- an id of another shape is not taken
- an id of another shape is refused
- an unchanged report changes nothing
- an unknown engine falls back to Google
- an unknown operation is refused
- another chat has its own cards
- cards are added with an address or blank
- every browser word is in English and Turkish
- files and other cards are not browser keys
- go needs an address
- hello, show, steering and closing are accepted
- kept cards with a bad id or address are not trusted
- localhost and this computer get http, with port and path
- no error is an empty one
- no memento: cards still work
- nothing typed is nothing
- only http(s) and about:blank are opened
- other kinds of address are refused
- overlaps: a menu over the area hides the page, one beside it does not
- running it again changes nothing
- show needs a sane rectangle; others take none
- the area is moved by where the webview is
- the build runs the step after the top bar's
- the cards are kept by the chat's agent session, without blank ones
- the cards of at most 40 chats are kept, the newest
- the local network gets http
- the page draws with the preview's own colours
- the page gets the script line once
- the page talks only to the workbench page, by its origin
- the service is put on its global with the zoom function and the Playwright service's id
- the state is plain values
- what a page reports is kept: its address and title
- without one zoom function it stops the build
- without the Playwright service it stops the build
- without the service it stops the build
- words are searched for, with the editor's engine

### remote-crypto

Satırlar: LNK-04. PASS satırı: 0.

Bu dosya ad basmıyor; assert ile 291 denetim geçti.


### remote-flows

Satırlar: TEL-12. PASS satırı: 10.

- ...and no one is told it paired
- ...and the question on the caller's screen is closed
- a phone that left is not kept, even when the user says yes late
- an approved phone is kept
- computer access ends when its time is over
- phone access ends when its time is over
- phone access is on, Same Wi-Fi up
- the phone waits for the user
- the target saying no ends the pairing at once
- the windows are told the question is over when the phone leaves

### remote-lines

Satırlar: —. PASS satırı: 6.

- ...in well under two seconds
- lines: a 9 MB answer in 8 KB chunks is read in well under a second
- lines: a character cut between two chunks stays whole
- lines: more than the limit without a line's end is refused
- lines: whole lines, and a line cut between chunks put together
- websocket: a 9 MB frame from a client is read whole

### remote-paging

Satırlar: SOH-17. PASS satırı: 40.

- ...a chat's end that comes again keeps the earlier items it had
- ...a page comes quickly
- ...a paged opening says how much it sent of how much
- ...a small part of the whole chat
- ...a whole chat replaces it
- ...after a small part of the bytes an older page waits for
- ...an unknown chat gives nothing
- ...and a single item longer than that still comes
- ...and holds only a chat's last items
- ...and nothing of the chat itself
- ...and only the chats opened last are kept
- ...and pages of it, the same as from a newer window
- ...and the compressed chat arrives whole
- ...as a reply, not pushed as updates
- ...its last 80 items, the whole order, and how many are left out
- ...pages and rounds of changes go on top of it
- ...pages are logged too
- ...the first item comes within a second
- ...the hub asked for `tail`, then the whole chat
- ...the window was asked for the end only, never for the whole chat
- ...together with the end they are the whole chat, in order, each item once
- ...with its last 80 items, the whole order and how many it leaves out
- a page before an item the chat no longer has: an error, no items
- a page: the 100 items just before the one given, oldest first
- a paging phone gets one message: the chat's end
- a phone that says nothing gets the whole chat in one plain message
- an item the chat no longer has gives no page
- an older page still gets the whole chat: its end, then the rest
- an older window: the phone still gets the chat's end only
- cache: a chat's end is kept as it came
- long items: a part stops at about half a megabyte
- nothing more comes until the phone asks
- pages are reading: forty quick ones are not refused as too many requests
- pages of 100 lead back to the chat's start
- the count asked is kept between 1 and 200
- the first page ends at the chat's start
- the hub gives a pairing link
- the hub logs each opening: how long the window took, the bytes, and how long until the first item went
- the hub says it serves pages of earlier items
- the window answers a chat's end in well under 200 ms
- **FAIL** ...and its window answered in under 200 ms {"device":"j-LnEVGYAclx","items":2000,"sent":80,"bytes":158393,"first":158393,"firstMs":418,"packed":true,"paged":true,"windowMs":327}
- **FAIL** compressing a whole chat does not hold up the hub 1220 answers, longest wait 976 ms of 14448

### remove-phone

Satırlar: LNK-08, TEL-10. PASS satırı: 16.

- ...and so is the next one
- ...and the page was drawn again at once
- ...the hub removed it and it stays gone
- ...the sidebar has no phone row left
- a question asked as an earlier one's time runs out is answered
- a removed phone cannot be removed again (it is not on the page)
- it does not come back with a reading from before the removal
- right after confirming, the phone has left the page
- the hub lists the paired phones
- the hub removed it
- the open page was drawn again when the list changed elsewhere
- the page lists both phones
- the sidebar lists the phone left
- the sidebar's Remove: the phone leaves the list at once
- the user was asked before the phone was removed
- the window knows both phones

### report-groups

Satırlar: HES-01, HES-03, HES-10, SEC-07. PASS satırı: 9.

- ...and their cost
- a group adds its accounts up, a name written another way included
- the accounts in no group are counted apart
- the groups add up to the whole
- the page has a table by group
- the turns were read
- the workbook is made with the groups in it
- two rows: the group, then the accounts in none
- with no account in a group, nothing is said of groups

### session-crash

Satırlar: —. PASS satırı: 3.

- and says so
- the agent dying mid-turn leaves the chat failed, with its id kept
- the chat opens

### session-exit

Satırlar: SOH-01. PASS satırı: 6.

- a subagent that ran when the process died is not left running
- a turn cut short by the process exiting leaves the chat failed
- its subagent runs
- the raw English error of the dead connection is not shown as well
- the stub chat opens idle
- the turn runs

### shell-ajanlar

Satırlar: HES-14, SEC-03. PASS satırı: 151.

- … 30 days
- … and is not active while Pano is shown
- … and is the chat Ajanlar shows when opened
- … and its agent's name and tool mark
- … and the log says it was stopped
- … and the MCP server is not given to it, while a chat with its team gets it
- … the clipboard's part last (shell/chat-clip.js)
- … the page is told to ask, with the agent's name
- … with that chat in front, active
- "Durdur ve kapat" closes it (closing stops the agent)
- "Giriş yap" in the dialog runs the account's sign-in, for a known account only
- ⌘J, ⌘K and ⌘⌥J pressed in a chat reach the shell
- a bad branch name: refused
- a chat brought back at start keeps the window on Pano
- a chat opened afterwards shows Ajanlar in the shell
- a chat tab coming to the front is Ajanlar
- a chat waiting on a permission mid-turn is asked about too
- a checkout on a branch: its name
- a closed chat leaves the lists: they are drawn after the extension forgot it
- a comment box's Esc closes the box only
- a decision is accept or reopen only, with the comment written
- a detached head: empty
- a diff too long to work out is null
- a file the chat never touched is not shown
- a folder not offered becomes the home folder
- a held chat's frame comes with the chat page's css and scripts
- a kind from the object prototype is dropped
- a message the chat sends is passed
- a name not offered is replaced
- a new file of three lines is +3 −0 (its last line end is no line)
- a sign-in that finishes updates an open dialog's cards
- a signed-in account starts
- a signed-out account: refused, no chat made
- a subagent running: a live dot and how many run
- a text over its limit is dropped
- a valid message reaches its chat; others are dropped
- a worktree in a folder with no git: refused
- a worktree: the branch its gitdir names
- Ajanlar: under 1120 px the right column goes under the chat
- Ajanlar: under 900 px one column
- an account not read yet is not refused for it
- an account with an unknown tool is offered by its own name
- an idle chat closes without asking
- an unknown computer: refused
- an unknown kind is dropped
- an unknown route is ignored
- another computer asks there: not refused here
- before: Pano
- cards: a model of another family is passed over for the next one said
- cards: no model of its own: the tool's default
- cards: no model said and no default: none, not made up
- cards: one account free of three: no "EN BOŞ", nothing to pick from
- cards: the account's group, trimmed
- cards: the levels and the level now
- cards: the model choices seen are the tool's own only
- cards: usage as the Accounts panel reads it
- changes: newest first, lines counted
- closing a chat lets it go and the page drops its frame
- diff: an edit no longer in the file has no line
- diff: an edit's first line in the file now
- Enter on a button of the chat is the button's, not "allow once"
- Esc leaves the review and the history, not from a box being written in
- Esc with a chat menu open closes the menu, never rejects the question
- every subagent finished: no dot, the pill says so
- fields of the wrong type are dropped
- files not picked in the dialog are not attached
- header: no faustian server: no count, not zero
- header: the agents it may message, those asked first marked, those it may not left out
- history opens
- history periods are 1, 7 and 30 days only
- history: an unknown tool still has a name
- history: seven daily bars, the last holding today's spend, the others zero
- history: the chats, newest first, with their account
- history: the chosen chat with its first message on one line
- history: the most agents at work at once
- history: the period's spend in money when the turns have a cost
- history: the top account and its share
- it offers the accounts and the place with no git
- Markdown is shown as HTML made by the chat's renderer
- model: a tool of any model takes any name, no name is none
- model: Antigravity runs Gemini, Claude and GPT, not Grok
- model: GPT is not Claude's, Opus is
- model: Sonnet is not Codex's, GPT is
- no .git: null
- no account: refused
- no frame for a chat the shell does not hold
- no subagents: no pill
- none when only one could be picked
- not an object is dropped
- once it is closed, no more
- one line changed is +1 −1
- only stop: true counts as the user's "Durdur ve kapat"
- open at a line: a file of this chat opens in Kod at that line
- open at a line: a file the chat did not touch is not opened; a bad undo goes nowhere
- opening a file of the chat shows it in Kod
- opening a file the chat did not touch is refused
- page: a signed-out card says "Oturum kapalı"
- page: with it picked the start button is "Giriş yap" and ⌘⏎ starts nothing
- picking a chat in the list shows it
- resuming a chat not in that folder is refused
- review only for a held chat
- review queue: the chat with changes
- review: the diff has the file's line numbers
- review: the test commands
- review: totals
- save as job from the dialog: its task, account and folder go to the job
- save as job from the history: the past chat's account, folder and first message
- save as job sends the dialog's task, account and folder
- save as job with nothing: the job is made from nothing, as from the Jobs view
- save as job: a folder the dialog did not offer is not passed
- save as job: the home folder picked in the dialog is the home folder
- skin: a chat message or unknown kind is no skin message
- skin: undo and open at a line are passed
- skin: wrong fields are dropped
- start: a model or level not offered on the card is not set, and the team stays on
- start: the model and level picked are set by the agent's own choices
- start: with the team off the agent gets no faustian server
- the account whose fullest window is lowest, of those signed in, not full, read
- the bound item's criteria are on the review page
- the chat frame is sandboxed without same origin
- the chat opens through openPanel
- the chat shown next is the one left
- the chat skin never sets innerHTML and takes skin orders only from the shell page
- the composer draws the pill from it
- the dialog opens in the shell
- the diff keeps the order: same, removed, added, same, and no empty last line
- the inbox does not call a chat of an earlier day today's
- the inbox X goes through closeChat, never straight to close
- the jobs command takes only a draft of strings
- the mode is set through the agent's own option
- the page asks again when the extension says the chat is at work
- the page never sets innerHTML
- the page's copy puts text on the clipboard, nothing else
- the pill is found in the chat page
- the place offered is used and remembered, the offered name kept, auto mode approves
- the preview opens on the newest document, not on code
- the shell draws Ajanlar once registered
- the state carries the chats held and the one shown
- the terminal lists the commands run
- undo: a file this chat wrote new is left alone
- undo: an unknown change is refused
- undo: confirmed, the old text is back
- undo: not confirmed, the file stays
- undo: the file no longer holds the edit: refused
- usage read with no dialog open: nothing sent
- usage read with the dialog open: the cards are sent again
- what the chat says goes to its frame through the shell page
- windows of other tools count too
- with the shell open, Ajanlar takes the chats
- with the shell's tab hidden no chat is visible
- X on a running chat does not close it

### shell-clipboard

Satırlar: SOH-08. PASS satırı: 28.

- … and a paste, with its text and its files (a picture pasted)
- … only when the shell's page asks
- … so does a cut
- … what is not a file is not taken for one: the text goes in
- a frame that is not served gets nothing
- a right click asks the page for the editor's menu, at the click
- a right click in a chat opens the editor's menu over it, where it was in the page
- a selection started on some text is not taken for select all
- a served frame's copied text goes to the clipboard; another frame's does not
- Ajanlar serves its chat frames and the review's document frames
- copy in the chat's text: the selection goes to the editor's clipboard (the `copy` message)
- copy in the message box: its selected text
- cut in the message box: copied, and gone from the box, which hears of it
- Kod's pages load it too (the dock's chat)
- nothing selected: nothing copied (the clipboard keeps what it had)
- paste of a picture: the box gets it as a paste of a file, which chat.js keeps
- paste with the focus out of the box changes nothing
- paste: the text goes in where the cursor is, once
- select all (it starts on the page's body) selects in the chat, not the page
- select all in the message box: its whole text
- select all out of the box selects the chat's text
- the classic chat tab does not get the frame's part (the editor does its clipboard there)
- the dock serves its chat frames
- the focus in a chat frame: the copy goes to that frame, and nothing of the page is copied
- the focus in the page itself: its copy is the editor's own, untouched
- the review's document frame runs only the page's own script (its nonce)
- the shell page loads the relay after its own script
- with the browser's editing commands the frame does not write the text a second time

### shell-fixes

Satırlar: —. PASS satırı: 22.

- a chat that is not failed, or never got an id, is not
- a failed chat with an id is resumed
- a free account cannot be waited for
- a full account takes a task for when it opens
- a known computer is tried again
- a queued task can be cancelled
- an expired account's chats go to a free account of its group, each of them
- an unknown account is refused
- an unknown one is not
- an unknown op does nothing
- another group's free account starts it once the user confirms
- it waits for the last of its full windows
- its timer is set a minute after it opens
- never to a full account
- never to another group's account
- not with an account of the same group
- not without the user
- nothing is handed over when the user says no
- nothing is queued when no task is typed
- open: the task starts in the folder it was queued for and leaves the queue
- or continued with another account
- still full: it waits for the next opening

### shell-isler

Satırlar: —. PASS satırı: 111.

- "allow always" is never sent for a job
- "Faustian kapalıyken" only when the job does not run then
- "git log / status", "gh pr list / view"
- "hafta içi her sabah 9'da"
- "Hep izin ver" adds the rule to the job's own allow list, keeping the others
- "Hep izin ver" for another run is dropped
- "Hep izin ver" needs a rule the extension made
- "Hep izin ver" takes the job and rule from the extension, not the page, and answers once
- a bad schedule does not throw
- a broken job has no row
- a change of the jobs reads them again
- a command: its first words
- a daily job is next on every day left
- a failed run says why in Turkish, the reason kept for "ayrıntı"
- a file in the job's folder: inside it only; outside: no rule
- a hub that does not answer is said, not thrown
- a job id that is not an id is dropped
- a job later today shows its time and how long until
- a job that is gone falls back to the first
- a job that may do everything asks about nothing listed
- a job that refuses the rest asks about nothing
- a job this week shows its day
- a job waiting for you says so
- a job with nothing this week (launched, paused) has no row, as drawn
- a launched job has a run button
- a mark of a run can open it
- a one-word command only as it is
- a paused job is shown paused
- a paused job shows nothing to come
- a run after waking says when
- a run missed while asleep is skipped, "uykuda"
- a run opens in Kod, where its tab is
- a run opens only when known
- a spare account names both
- a token limit the job sets is shown, cents too
- a web page: its host
- an answer for another run is dropped
- an answer goes to the run's chat with the question's item
- an answer to the shown question goes with its item
- an ok run has no "ayrıntı"
- an ok run shows the first line of its reply
- an unknown job is dropped
- an unknown kind, no rule
- an unknown op is dropped
- an unknown reason: a plain line, the reason under "ayrıntı"
- another job can be chosen
- before the hub answers the page is told it is loading
- Bu hafta: in the order they run
- Bugün: the job waiting for you first, then what runs today
- chips: schedule, account and model, folder, runs
- choosing a job reads it and shows it
- denied kinds are not "asked"
- dropped messages do nothing
- each run as drawn: waits, ok, ok, spare account, after waking, error
- elle and paused and broken jobs last
- ended runs' records are read once and kept
- every day, some days, every hours
- fallbacks: the account, then the spare
- İşler is registered with the shell
- it asks about writing files and the commands its runs asked for, not the allowed ones
- its question is answered once: allow once or reject, never always
- limit and quota
- limits from the job as drawn: no token row when the job sets none, whole dollars
- mode and effort not offered
- model not offered
- no colour is written by hand in İşler
- no jobs: no groups, no job, no rows
- no rule for commands with operators or wildcards
- no schedule is "Elle"
- not an object is dropped
- not signed in
- numbers: when, length, tokens, cost
- only the known fields are passed on
- process exited
- reading and the web are asked about when not allowed
- rights: allowed, never, the rest asks
- rules in plain words, commands as written
- run, pause and new go to the jobs commands
- runs and what is still to come: ok, ok, waits for you, next, next
- runs counted and the share without problems
- select, run, pause, resume, edit take a known job
- Sil deletes the job through the jobs command (which asks first); Durdur cancels the run
- some days
- the agent's own words are kept, not read as a login
- the card offers "Hep izin ver"; "Sorar" has the command a run asked a person about
- the card says what it wants to do and offers "Hep izin ver"
- the chip reads the branch it is given
- the chosen job keeps its row even when empty
- the chosen job lists "Sorar" from its rules, its card and its runs
- the chosen row shows the times of its runs
- the first job is chosen when none is
- the folder chip: main is "ana dal", jobs have no worktree
- the job's own limits
- the note says the truth about closed runs and agents
- the page has Sil for the job and Durdur for a run going on
- the page never writes HTML
- the page posts only through FaustianShell.post
- the rest of the runner's reasons
- the Turkish ending follows the number
- the waiting run has a live "Sohbeti aç" and says it stopped
- the waiting run's question is read from its transcript
- the week runs Monday to Sunday, today marked
- then answers the card once, never the agent's "always"
- then the jobs, the week and the chosen job are there
- timeout
- twice a day
- weekdays at nine: "Hafta içi 09:00", İstanbul
- when: words, next three, missed, machine
- with no command asked yet, "başka komutlar"
- without a narrow rule there is no "Hep izin ver"
- without the alarm the note says jobs do not run while closed

### shell-kod

Satırlar: KOD-03, KOD-04, KOD-05, DGW-10, DGW-11. PASS satırı: 57.

- "+" starts a new agent
- "Yeni ajanla" starts a new agent with the same account in the same folder
- a chat started in Kod stays beside the code, in the dock
- a chat started outside Kod is not taken by the dock
- a chat's frame is Ajanlar's, with the dock's look laid last
- a cut label is still readable on hover
- a file opens on click and says who changed it
- a file two agents changed lists both, the last first
- a file written from nothing is new
- a file's folder is its parent
- a second box replaces the first
- a selection offers "ask the agent" about its lines
- a subagent opens in Ajanlar
- all files: from the disk, folders first, .git hidden
- an ask names what to do, the file and lines, the lines, and what was written
- an unknown action asks nothing
- each chat with its agent's colour, tool and task
- every new name has its Turkish and English words
- every view of Kod's needs the shell on
- files no agent changed are counted apart
- head buttons do not wrap; the long one gives way with …
- in Kod the debug console, output and ports tabs make way (their shortcuts stay)
- initials are Turkish capitals
- Kod shows its files, the agent dock and the panel, and gives the editor the focus back
- Kod takes over the area switch and the chats' messages
- Kod, Fark and Geçmiş only in Kod with the shell on
- Kod's containers: files on the left, the agent on the right, Docker and the simulators below
- lines added and removed of an edit
- no folder open: nothing
- no selection: no "ask the agent"
- nothing reaches the dock before its page is ready
- numstat: counts, a binary file counts nothing, a rename is its new name
- outside Kod the dock shows nothing in front
- picking a chat shows it, and both chats hear that their place changed
- Test yaz goes to the agent in front, with the file, lines and code
- the agent keeps its colour
- the agents' tree: their folders and files only
- the ask box's actions, in order: Sor, Düzelt, Test yaz, Açıkla, Yeni ajanla
- the box closes once sent
- the box opens under the lines, named for them and the agent in front
- the chat's messages go to its chat; unknown kinds and chats are dropped
- the dock lists the chats and shows the newest
- the dock may not send others, or the right kinds with wrong fields
- the dock may send its own kinds
- the dock shows the chat in front while Kod is shown
- the dock's page has the shell's CSP: scripts by nonce only, nothing remote
- the files open on the agents' changes
- the files the agents changed in the folder, by path; a file outside it is left out
- the head names the project and counts the agents' files
- the head sends a filter of the two only
- the switch shows all files, and is remembered for the folder
- the tree nests the folders
- the tree puts folders before files
- the Turkish words are the drawing's
- this branch per agent: each file to the agent that changed it last
- what the chat's page gets reaches the dock too
- with nothing written it asks what the button says; a single line; fences longer than the code's

### shell-leftovers

Satırlar: SOH-19, PRJ-07. PASS satırı: 51.

- … in both languages
- … it is not listed any more
- … its runtime file says it is hidden
- … listed again, and no longer hidden
- … no file is deleted: the project, its items and their logs stay
- … nor does a hub started again
- … the windows and phones are told it is gone
- … with an item
- … with its items
- a click outside answers null
- a personal project taken off the list keeps its files
- a phone may do it, at the manage level, with only the project
- a phone still cannot delete a project's files
- a project is made in the folder
- a project made in the same folder brings the old one back, never written over
- a second question answers the first with null; one is shown
- a window that has the folder open does not bring it back
- a zero balance with free models: no alarm, free models said
- accounts with room: "Kullanılabilir hesaplar" and how full each is
- accounts, none signed in: says so, with the way to Hesaplar
- all at their limit: nothing here (their own state says it)
- an account whose usage is not read gets no made-up %0
- an account with credit comes first, the zero balance after
- an agent cannot bring it back by making a project there
- an agent may not take a project off the list
- Escape answers null, before the shell's own Escape sees it
- it is shown over the page, with both answers
- no account: "Henüz hesap yok — ekle", with a button to Hesaplar
- no Link client reaches project.forget or project.delete
- no shell page calls window.confirm, alert or prompt (a webview answers them without showing)
- Notlar: another file opens, and Geri al runs, after the page asked about unsaved edits
- Pano names this computer as the user did (faustian.machines.name), not by its host name only
- Pano: a queued job is taken off the queue after the page asked
- Pano's Hesaplar column: "Henüz hesap yok — ekle" opens Hesaplar
- Pano's tile offers Hesaplar when there is no account or none signed in
- the balance line from the extension is used when it has one (fix/zero-balance)
- the box starts unticked
- the confusing words are gone
- the dangerous answer looks so
- the extension tells Pano of a zero balance with balance.js, and its words
- the hub answers project.forget from a window
- the new agent dialog with no account has the way to Hesaplar
- the safe answer has the focus (Enter does not stop an agent)
- the states have confirm
- the user takes it off the list
- the window removes with project.forget, and project.delete only with the files
- the window says when a new project brought back the old one
- Vazgeç answers null and the question goes
- with the files: the project's files are deleted, the code in the folder stays
- yes with the box left: checked false
- yes with the box ticked: checked true

### shell-notes

Satırlar: SOH-22. PASS satırı: 39.

- "Diskteki sürümü aç" drops the notice
- "Yine de kaydet" writes it, and the notice goes
- a file changed on disk since the page read it is not overwritten
- a known id is saved
- a memory note carries its type
- a new file shows once the list is a few seconds old
- a new skill is made in the project, named as the user typed it, and opened
- a path or unknown id from the page is ignored
- a text that is not a string is not saved
- agents of the project: an old session is behind, Codex reads it through AGENTS.md, others are not listed
- an agent opens its chat
- an edit of another chat is not undone
- an edit whose text is gone cannot be undone
- an undone edit is no longer offered, nor its lines named
- an unknown kind makes nothing
- an unknown scope is ignored
- and the page names it by home, not only by the scope's project
- and undoing it changes nothing
- another file opens by its id
- changes redraw the page
- CLAUDE.md: Claude reads it, Codex through AGENTS.md, Gemini not
- Claude's memory of the project, from the account's own folder, index first
- general: the project button keeps its name, so the way back is open
- general: the user's own instruction files, no project memory
- Geri al puts the old text back and keeps what came after
- instructions: the project's CLAUDE.md and AGENTS.md, then a sub-folder's
- it costs about a token every four characters, and AGENTS.md comes with it
- node_modules is not searched
- skills by their name, commands with a slash
- the first file is open
- the imports are named
- the last change an open agent made is shown
- the line the agent added is named at its end
- the page shows the refused save with both ways out
- the preview shows a note's front matter as fields, not paragraphs
- the refused save is said on the page, not dropped silently
- the strip says what the user had said and that it can be undone
- Tut closes the strip
- undo names the open file only

### shell-pair

Satırlar: —. PASS satırı: 48.

- ...and says why, in Turkish
- ...and shows a code while a way is up
- ...and the way stays picked, for when it comes back
- ...the reason is shown instead of a QR code
- ...with its state and why
- a new dialog starts with every way
- a picked way that went down stays shown as picked
- a ready way can be chosen
- a status change redraws the dialog
- a status with the same ways up asks nothing
- a way going down asks again for the same way
- a way installing with no error says what it waits for
- a way that is not ready cannot be picked
- a way that is not ready is shown but cannot be clicked
- a way that is off says so
- after the dialog closed, a new code is for every way again
- an error without Turkish words is said in Turkish, with the hub's words kept for the tooltip
- an unknown way cannot be picked
- clicking a ready way asks for it
- clicking Hepsi asks for every way
- clicking the way already picked asks nothing
- Cloudflare refusing new tunnels is said in Turkish
- Hepsi can always be picked
- Hepsi is shown picked at first
- Hepsi sends pairStart with no way
- its code is shown
- Kopyala copies the code of the way picked
- Kopyala does not copy a code that leads nowhere
- no way is chosen at first (Hepsi)
- opening the phone tab asks for a code for every way
- picking a way sends pairStart with it
- picking Aynı Wi-Fi asks for a code for it
- picking Hızlı tünel asks for a code for it
- renewals keep the way chosen
- the client has pairWith
- the code for the way picked is shown, and the way stays picked
- the dialog is given the code with the way it is for
- the old code is not shown while the new one comes
- the page lists Hepsi and every way as buttons
- the page never gets the link itself
- the picked way going down hides the QR code
- the picked way is shown pressed, Hepsi not
- the quick tunnel waiting for Cloudflare is not ready, and says why in Turkish
- the quick tunnel, up now, can be picked
- the window joined the stand-in hub
- with a way up, the code for every way is shown
- with no way up, Hepsi shows no QR code but the reason
- Yenile asks again for the way picked

### shell-panels-audit

Satırlar: AYR-01. PASS satırı: 26.

- ⌘K: a command that asks in its own box runs where the window is
- ⌘K: a project row opens Projeler at that project
- ⌘K: Bilgisayarlar is a command there
- ⌘K: Bilgisayarlar opens the shell’s own Bilgisayarlar, not a hidden view
- ⌘K: Docker runs its own command (the shell takes its view to Kod, see shell-reveals.test.js)
- ⌘K: every listed place is a real command
- ⌘K: İnceleme Sırası opens Projeler
- Ayarlar: and asks quietly, so the answer is not also a toast in the bell
- Ayarlar: another toggle does not reload the window
- Ayarlar: Şimdi bak shows its answer under the version
- Ayarlar: the new window is a toggle there
- Ayarlar: the page draws the answer and the classic-window toggle
- Ayarlar: turned off, it is kept and the window opens again as the classic one
- bell: a question row opens Projeler at the item that asks
- bell: a review row opens Projeler at that item
- bell: the phone switch says nothing is sent to the phone yet
- Hesaplar: adding, signing in and renaming each draw the list again when done
- Hesaplar: every card has Adını değiştir and Kaldır
- Hesaplar: Kaldır removes that account (the editor confirms), an unknown one is left
- Hesaplar: the extension hands the panel its remove
- Hesaplar: the list is drawn again once it is removed
- Hesaplar: they ask the extension for that account
- updates: the command takes { quiet } and returns what it found
- usage: Antigravity’s answer is read
- usage: what a failing tool wrote is still read (Grok signed out)
- usage: while the tool answers, the extension host goes on (no execFileSync)

### shell-panels

Satırlar: HES-14. PASS satırı: 174.

- ⌘K again closes it
- ⌘K opens the palette
- 0 hours stays 0 for the computers part (not 12)
- a badge is clamped
- a button in the bell answers the call with its item
- a button runs its action
- a cell of the table is kept
- a company domain is İş, a mail service Kişisel, no e-mail no proposal
- a computer row carries its path
- a drawn control is written, nothing else
- a fast week fills before it resets
- a full account cannot be given a task
- a full account is in the bell
- a full account offers the next account of its group
- a full or signed-out account is skipped
- a group count is the rows found
- a group holds its accounts whatever their case
- a group lists the models its accounts used, not "Default"
- a group with no turns has no models
- a kind turned off for the desktop leaves the bell
- a modal question is never moved
- a part opens its panel
- a permission waiting is in the bell
- a phone link is shown
- a project quieted for an hour hides its rows and says so
- a QR code is square rows of 0 and 1
- a question left open is answered no when the dialog closes
- a ref that was not offered opens nothing
- a ref works once
- a registered panel’s files are loaded
- a search that is not text is dropped
- a select takes only its options
- a sentence drops the short words and keeps stems
- a shortcut with no command has no key
- a single short word is kept
- a slow week ends where it gets to
- a Tailscale address
- a task goes to a new agent in the folder in front
- a timeout is "yanıt vermedi"
- a toast is read on one line and cut
- a toggle takes only true or false
- a tunnel
- a Turkish word is folded
- a word start counts more
- a work item’s question waits in the bell
- access can be kept on until turned off
- an account goes only to a group in use (as written there) or to none
- an account is named "<tool> · <label>"
- an account not signed in cannot be given a task
- an account with no group is loose
- an argument is cut
- an editor toast offers the notification centre and Kod
- an open agent is found by its chat title
- an order that is not the group’s accounts is refused
- an unknown error is not shown in English
- an unknown level is refused
- an unknown menu or rule changes nothing
- an unknown panel is not opened
- an unknown setting is refused
- an unknown text stays as written
- an unknown tool does not break the rows
- and going on by itself when it opens
- closing stops listening
- English asked for stays English
- every account is listed
- every panel has its page code and style
- finished turns of a chat are one row with their count
- Geri al shows them again
- half a week at half use ends near full
- hello carries no panel
- Hesaplar: a model and unread usage have " · " between them
- Hesaplar: a plan, its models and unread usage, each once separated
- Hesaplar: read windows show their percentages, no "—"
- Hesaplar: signed out, the plan then the sign-in hint
- Hesaplar: unread usage alone has no separator in front
- Hesaplar: unread usage shows "—" where the percentage goes
- in a drawn area a message goes to the bell
- in a drawn area an own message is no toast
- in an area the editor shows, or without the shell, it stays a toast
- in Kod an own message is a toast
- in Kod it stays a toast
- ISO times become numbers
- Kapat answers the call with nothing, as a closed toast
- known errors are said in Turkish
- Kod’a geç switches to Kod and takes the notice off
- Kopyala copies the whole link in the extension
- machinesui reads the hours with ?? (0 kept)
- muted, the badge is 0
- no colour is written by hand in the panels
- no e-mail goes to the page
- no match is 0
- no page code builds HTML from text
- no setting is 12 hours
- no weekly window, no line
- nothing to tell
- only errors hides the rest
- only known actions on known computers run
- only known panels are registered
- only once
- only the options the agent offers are buttons
- opened at a section, the page is told so
- opening another panel closes the first
- picking an area closes the panel
- read, the badge is 0
- refreshed while open
- six digits are taken from the compare text
- sürdür hands the waiting chat over to that account
- the account is remembered for the folder
- the answer goes to the hub
- the badge counts what the bell lists
- the badge counts what waits
- the bell keeps the newest thirty
- the bell lists the own message with its buttons and Kapat
- the channel is Kararlı or Beta
- the chat id stays in the extension
- the choice keeps only known accounts and values
- the columns are the account groups, written as first written
- the commands come from package.json, without the bar itself
- the computer tab shows this computer’s link as a QR code
- the dialog listens for the other side
- the extension checks the toast again
- the frame drops a long, empty or unknown toast
- the frame drops a toast with more keys
- the frame drops an unknown panel
- the frame knows the panels the parts open
- the frame passes on a toast as plain text with a level
- the frame script is in the repo
- the frame takes a known panel
- the frame takes the bell count 0..999
- the grants keep "ask" for phones and the important-work question
- the group rules start with the switch on and no order
- the kept order decides the next
- the language is set before the notice is shown
- the link box shows a short readable code
- the link is shown without the part after #
- the moved-cards notice has its Turkish text
- the next never leaves the group
- the notification table is drawn from the kept one
- the open panel gets its messages, a closed one none
- the order of a group is kept by its key
- the order shows in the data
- the page closes the panel (Escape)
- the page gets refs, not ids
- the page loads no panel file when none is registered
- the page never gets the secret
- the page’s toast reaches the handler
- the parts map to panels
- the phone switch sets permissions and errors together
- the phone switch starts as the table has it
- the phone tab listens to the hub
- the phones are listed
- the provider is told it opened
- the reason says counts, never an address or a domain
- the root warning reaches the bell in Turkish
- the row then says it will go on
- the same editor toast is listed once, as a problem when it is an error
- the same link gives the same code, another link another
- the same network
- the same part again closes it
- the search answers with its seq
- the shortcuts are named in sentence case
- the six digits are shown with who asks
- the switch is kept
- the table refuses what it does not know
- the version is Faustian’s own
- the window’s messages are wrapped
- Turkish asked for without a language pack is Turkish
- unmuted, the badge counts again
- unwrapped, the window’s own functions are back
- what ends with the time has two values
- when the account opens, the waiting chat is told to go on
- with no channel chosen the build’s channel shows
- with the switch off nothing is offered
- without an order the next is the next one listed in the group

### shell-preview

Satırlar: PRV-01, SEC-14. PASS satırı: 43.

- …checked again a few times a second, and when the shell moves its box
- + Tarayıcı makes a browser card for the chat shown
- a browser card's page is cut to what the card shows and hidden when anything of the page covers it
- a chat closing tells the preview
- a chat with nothing to show still gets the preview in the column (its + Tarayıcı), and no tab is made
- a device picked to watch stays picked
- a file opened from the column opens in Kod
- a large picture: no card picture, but shown in full
- a light theme keeps its own highlight colours
- a light theme's body rule is the box inside that body
- a message that is not an object with a type is dropped
- a PDF only in full; other files and missing ones get nothing
- a picture comes as data
- a selector goes inside the box; the page itself (html, body, :root) is the box
- a selector that only starts like body is not taken for it
- Ajanlar loads only the extension's own scripts for it, with the page's nonce
- an agent's step is taken only from the extension (its own origin, not a frame)
- another chat closed: the preview keeps the chat it shows
- every rule of the preview's styles (steps, preview, browser cards) is under .ajanlar.a-pvbox
- in sight in Ajanlar's chat page
- its animations are renamed (they are global names) and used by their new names
- its answer comes back from there
- its chat closed: no chat and none of its files, sent to the page at once
- its colour goes on its own box, never the shell page's root
- its page's ready comes through Ajanlar; the state goes back the same way
- its strip and bar are looked up in its own box
- MEDIA covers every script, the module and pdf.js, and nothing above media/
- out of sight in another area, and PreviewPanel is told
- out of sight on the history page
- PreviewPanel asks for a card's picture as a card's
- previewview.js mounts in a box the shell gives it, and on its own in its tab
- reveal brings the column's Önizleme forward, not a tab
- still no tab
- the box follows the Önizleme slot and is hidden out of it
- the editor's browser cuts a page to its webview too
- the page loaded again: the preview is mounted again
- the shell closed: the column's preview is gone, PreviewPanel lets go of it
- the shell page is told to mount it: scoped styles, the scripts in order, the module, words, pdf.js
- the shell page takes the extension's messages only from its own origin
- the shell page's resource root is the extension's media folder, where the preview's code is (a root must be a folder)
- the step is handed to the shell page's preview
- with no chat the page says so, not "Bu sohbet henüz dosya üretmedi"
- without the shell the preview is a tab of its own again

### shell-projeler

Satırlar: PRJ-02, PRJ-03, DGW-07. PASS satırı: 95.

- act: an answer carries its text
- act: every known act reaches workitems.act
- acts: the whitelist has the right column buttons
- breakDown waits for the planner to start (so the quiet lasts through the account picker)
- chats: the last steps for the board's bars
- choices: a question with its options; a line with one option is not a question
- choices: the block is hidden from the text and comes as choices
- copy: only text goes to the clipboard
- crit: a tick flips that criterion only; a wrong index is dropped
- data: a chat says its model and account
- data: an unknown tool does not break the accounts
- data: the chats are keyed by session
- data: the first project is selected, its root as the node
- data: usage is zipped onto the accounts
- decide: the waiting card of the item's chat is answered, unknown kinds dropped
- diff: a new file and a rename are told apart
- diff: counts and new-side line numbers
- diff: long files are cut with a count of the rest
- diff: three files are read
- draft tree: drafts nested with their criteria
- group: only a known account opens the picker
- inceleme: a done item is in the queue and picked
- inceleme: no branch yet is said plainly
- inceleme: the item log is read for its claims and review
- inceleme: with nothing to review there is no review and an empty queue
- inceleme: Yeniden aç carries the comments; a non-text comment is not passed
- item: a broken item keeps its error and empty lists
- item: a chat closed when its work was finished says so (Sohbeti aç)
- item: a PR that is not a web address is dropped
- item: an unknown status reads as todo
- item: chats keep their role
- item: the title is cut to 200
- kadro: each account comes with its group, as Hesaplar keeps it
- kadro: the handover and the assignments
- left nav: only children with children count as sub-projects
- legend: the goal of an empty project is not counted as an item
- mergeUp: the draft goes into the one above, then is deleted
- messages: agent chunks are joined
- messages: an unknown view is not taken
- messages: bad ids, unknown ops and unknown acts are dropped
- messages: the items block is hidden and marked
- mode par: sibling waits are taken off, others kept
- mode seq: each child waits for the one before, outside waits kept
- move in Sırayla: the waits follow the new order
- move: up goes before the sibling above, down after the one below
- numstat: lines added and removed; binary files count nothing
- openChat: only known roles; newProject goes to the work items
- openPr: only https addresses are opened
- other acts (Başlat) are not made quiet
- pano: the log comes back in words the page knows
- pano: with nothing picked, the log of the first running item is asked for
- parent tag: a child in review shows İNCELEMEDE, not PLANLANDI
- parent tag: a child with an agent shows AJANDA
- parent tag: all accepted shows BİTTİ, nothing started PLANLANDI
- parent tag: the detail column uses it for a parent
- plan diff: added criteria, the item put above marked as moved, a change, a new item and a removed one
- plan diff: nothing to compare with, no marks
- planla: + Öğe ekle adds a draft; elsewhere (or with a wrong flag) a plain item
- planla: an answer to the planner is kept by its message, not by its place in the sliding list
- planla: its add row asks for a draft
- planla: its own "Planlayıcı başlat" too
- planla: the planner starts quietly, the window stays in Projeler
- project: config words come through
- project: every item is sent
- refusal: an unknown one keeps its text after a Turkish word
- refusal: known ones are worded
- refusal: no English error is shown as it is any more
- register: the area is registered as projeler
- remove page: the question names the project, keeps the box unticked by default and says the code stays
- remove page: Vazgeç sends nothing
- remove page: yes sends files as the box was
- remove: … and says the code in the folder stays
- remove: a refusal is said in Turkish
- remove: an unknown project or a bad id is dropped
- remove: anything but files: true keeps the files (off the list only)
- remove: both project lists have the button
- remove: files: true (the ticked box) deletes the item files too
- remove: the area is drawn again without the project
- remove: the user is told the files stay and how to bring it back
- review: "Yeniden açılırsa" only while it can still be reopened
- review: a decided item says what happened, not "Kabul edilince…"
- review: its path leads back to the view it was opened from, and it shows the views
- review: no "İnceleyen ajan başlat" once the item is not waiting for review
- startMany: unknown items are dropped, unknown accounts left for the picker
- tell: Testleri çalıştır sends the fixed words to the item's own agent; unknown asks are dropped
- timer: Ağaç (no git reads) is not
- timer: no panel, no redraw
- timer: nor Pano while another area is shown
- timer: the review shown is redrawn on a timer
- topic: an item chat is named by its item
- topic: and stays so after the user writes in it
- topic: other chats go by the first message typed, as before
- ui: the selection moves and the shell redraws
- unblock: the one wait is taken off
- views: the eight views are known

### shell-reveals

Satırlar: KOD-04. PASS satırı: 23.

- …and only then is the view shown
- …once
- ⌘K has no list of commands to run in Kod any more
- a terminal is still made as asked
- a view’s focus run on Pano: the window goes to Kod
- a view’s focus, a view container, the panel and the terminal count as shown parts
- closing parts, the editor’s own focus and plain commands do not
- going back to a drawn area stays there (closing parts is not showing them)
- going to Kod runs its own parts once, without a second trip
- in Kod a view is shown where the window is
- in Kod it shows at once, with what it was asked
- its show() on Pano: the window goes to Kod, then the terminal shows
- making a terminal does not move the window
- the log says why the window moved
- the shell starts on Pano, a drawn area
- the sign-in terminals are shown plainly; the shell takes them to Kod
- the terminal asked for on ajanlar: the window goes to Kod first
- the terminal asked for on isler: the window goes to Kod first
- the terminal asked for on projeler: the window goes to Kod first
- when the extension stops, executeCommand and createTerminal are the editor’s own again
- while the shell is switching, a view it shows itself does not send it to Kod
- without createTerminal the shell still opens, and says it does not watch
- without the shell’s tab nothing is covered and nothing moves

### shell-theme

Satırlar: AYR-06. PASS satırı: 24.

- .ember and .tag.ember text use --ember-ink
- buttons keep the ember fill with dark text on it
- comment is drawn in synComment
- constant.numeric is drawn in synNumber
- editor.foreground reads on editor.background (17.1:1)
- entity.name.function is drawn in synFunction
- every colour is a hex colour
- Faustian Dark is still contributed and still the default
- foreground reads on menu.background (17.1:1)
- in the dark theme ember ink is ember itself
- it sets the same editor colours as the dark theme
- keyword is drawn in synKeyword
- line numbers use the light line-number colour
- no white see-through overlays left over from the dark theme
- package.json contributes Faustian Light as a light theme
- semantic colours cover the same kinds
- sideBar.foreground reads on sideBar.background (10.5:1)
- statusBar.foreground reads on statusBar.background (6.3:1)
- string is drawn in synString
- text in ember uses the darker ember ink
- the grounds are Faustian's light grounds
- the theme says it is light
- the token rules cover the same scopes as the dark theme
- titleBar.activeForeground reads on titleBar.activeBackground (10.2:1)

### shell-welcome

Satırlar: AYR-07, DGW-12. PASS satırı: 37.

- a drag moves an account to a group shown, nothing else
- a new group is named in the editor
- a path never comes from the page, and pairing only on true
- an import adds only what Faustian lacks, and never the look
- an unknown account or an empty task starts nothing; an unknown folder is the home folder
- Antigravity: installed, not signed in, a button to sign in
- Claude: two accounts, both signed in
- Codex: one account and its plan
- Devam puts the accounts in their groups
- folders are offered by id, newest repositories
- Gemini: not installed, a button to get it
- git repositories under ~/Projects, two levels down, not plain folders nor inside a repository
- Grok, neither installed nor known, is left out
- İçe al: the shortcuts Faustian lacks are added once
- İçe al: VS Code's settings Faustian lacks are added, Faustian's own stay
- İş and Kişisel are proposed from the domains; a group in use stays
- İş comes first, then Kişisel
- it stops at its time limit and says the count is at least that
- no PR job unless the switch is on
- not in the home folder
- not seen at first
- nothing is imported when the user says no
- nothing is written before Devam
- once started, the first start is done and the page goes
- sign in only a known account; get only a known tool
- skipping also counts as seen
- steps are 1 to 3
- Tailscale and the other Faustian it sees
- the folder by its id, and the phone pairing asked for
- the old files are kept beside as .yedek, and the row says it is done
- the projects found
- the reason gives counts only
- the switch is the one of Hesaplar
- the switch makes a job of the jobs system: weekdays 09:00, in the folder, with the account, read only
- VS Code: its shortcuts and settings (not its look) and extensions, with İçe al
- VS Code's files are read with their comments, trailing commas and slashes in strings
- with one group nothing is written

### shell

Satırlar: AYR-05. PASS satırı: 110.

- --ember-ink is there, #c8461c in light (README open item 9)
- ⌘K: an account whose usage cannot be read shows "—", not %0
- a badge out of range is dropped
- a chat tab coming to the front is Ajanlar
- a chat tab opened afterwards moves the area as before
- a colour that is not #rrggbb is dropped
- a drawn area shows the shell, not the old view
- a file tab bringing Kod shows its parts too
- a file tab coming to the front is Kod
- a hello is valid only bare
- a percentage out of range or not a number is dropped
- a registered area is drawn
- a ring may carry its 5-hour and weekly percentages
- a ring says both windows' percentages
- a ring whose usage cannot be read says so, with "—"
- a ring with one window read says that one
- a signed-out ring says it, not %0
- a state as the shell sends it is valid
- a state's action reaches the fixes, nothing else does
- a window as narrow as a phone (430 px, 13-durumlar) folds the tabs into one button
- afterwards the shell is in front again and the area is still Pano
- Ajanlar opens the Chats view
- Ajanlar's page puts its root class on its pages, its chat frames' box, the preview's box and the new agent dialog
- an answer reaches its work item, trimmed
- an area hears the area change and the page load
- an area is registered once
- an older state without the windows keeps its one percentage
- an unknown area is dropped
- an unknown key is dropped
- an unknown tool is dropped
- at start the shell opens on Pano
- Ayarlar: the settings scroll in the window and show it
- before: Pano is shown
- but 800 px keeps the tabs
- each token falls back to its dark default
- every contributed shell colour has a light value
- every Kod rule needs the shell on and Kod shown, so the editor without the shell is as before
- every rule of an area's CSS starts with the area's root class (.isler, …)
- Faustian Dark writes code in the drawings' syntax colours
- Faustian's logo and tabs come after the menu button
- first start: a column scrolls when its content is taller
- first start: one column under 1100 px goes back to the page scrolling
- first start: only the lists give up height, their boxes keep theirs
- first start: the columns take what is left, with no fixed minimum
- first start: the page is the window's height, not at least it
- fitBar: from 900 px on the command bar clears the menu button, the tabs and the right part
- fitBar: with the menu button the command bar moves right by half of it
- Hesaplar: the account list takes what is left and scrolls
- Hesaplar: the middle column keeps to it
- Hesaplar: the page is the window's height
- Hesaplar: the right column scrolls
- Hesaplar: the scroll shows (a bar that stays, the bottom fades instead of a cut card)
- in Kod the shell does not come to the front
- İşler opens the Jobs view
- İşler's page puts its root class on what it draws
- Kod and Pano cannot be registered
- Kod cannot be drawn by the page
- Kod changes no size, margin or clip of the editor's parts
- Kod has its own rules in the frame
- Kod shows its own parts instead of the explorer
- macOS, 1200 px: the command bar keeps its text (three quarters of the space between)
- macOS, 1600 px as drawn: the command bar is 560 px and everything shows
- macOS: from 900 px on the command bar clears both sides
- macOS: the bar gives up more the narrower the window
- macOS: the command bar is in the middle of the space between the two parts
- macOS: with its text the command bar is never under 240 px
- messages for an area not registered are dropped
- more than eight accounts are dropped
- new agent: each account bar has its percentage, "—" when not read
- no colour is written by hand in the shell or the frame
- Pano closes the side bar and panel and shows the shell
- Pano draws its empty places with the shared states
- Pano grid columns can shrink below their content
- Pano: "Telefona da gönderildi" has the phones it reads (the summary says whether a phone is on)
- Pano: "Tümü →" of the next jobs goes to İşler
- Pano: a click on an agent's card opens its chat (not on its buttons)
- Pano: an account whose usage cannot be read says so
- Pano: each Hesaplar bar has its percentage, "—" when not read
- Pano: one column of agents under 900 px
- Pano: the right column goes under the rest under 1120 px
- Pano: two columns of agents under 1360 px
- postArea reaches only a registered area's page code
- Projeler opens the Projects container
- Projeler's page puts its root class on both its pages
- rings shown: all, all, two, one, one
- step 1: the shell draws Pano only
- the bar gets each ring's windows
- the check finds loose rules (the known exceptions have some)
- the hold is keyed on html.faustian-frame-on (there before the editor first lays out)
- the menu bar is held to one button, so the editor folds its menus
- the menu bar is never hidden with the shell (its menus would be out of reach)
- the new window is on by default
- the page can open the command bar (for keys pressed in a chat's frame)
- the page is told which areas it draws
- the page loads the area file only when it exists
- the page's area messages reach the provider
- the percentages are in tabular numerals, right-aligned
- the shared states load before the shell page, which uses them
- the state carries the area data
- the states never build markup from text
- the title bar is laid out at 1 px less, then at the real width
- the window's innerWidth is given back as it was
- tokens.css maps every token to a colour Faustian contributes
- while they come back the area stays Pano
- Windows and Linux: from 900 px on the command bar clears both sides
- Windows and Linux: the bar gives up more the narrower the window
- Windows and Linux: the command bar is in the middle of the space between the two parts
- Windows and Linux: with its text the command bar is never under 240 px
- with the setting off no shell opens
- without an innerWidth to hold, one plain resize

### sleep

Satırlar: SOH-11, LIM-02. PASS satırı: 155.

- ...and an agent waiting on it keeps it awake (wait_reply)
- ...with the state as it is now and the page's view
- (before its own turn, nothing keeps it awake)
- #1 ...and a margin after it
- #1 ...until it is deleted by its id
- #1 a /loop through a cron counts the same (its CronCreate), in a subagent too
- #1 a cron job keeps the chat awake for good
- #1 a delay out of range is taken as the agent clamps it (at most an hour)
- #1 a failed ScheduleWakeup schedules nothing
- #1 a job whose id came only as text is matched in that text
- #1 a one-off job is pending until it fired
- #1 a persistent watch until it is stopped (TaskStop)
- #1 a real chat with a wakeup set for 20 minutes is not put to sleep after 15
- #1 a scheduled wakeup keeps the chat awake until it is due
- #1 a turn the agent started on its own (no prompt of ours) makes the chat busy, though its state stays idle
- #1 a turn the agent started on its own counts as busy while its updates come, and a while after
- #1 a wakeup with no known time stays pending until the agent began a turn on its own after it
- #1 a watch (Monitor) keeps the chat awake until its timeout
- #1 once the wakeup is long past, the chat may sleep
- #1 ScheduleWakeup stop ends the pending wakeups
- #1 the session keeps what a ScheduleWakeup asked for
- #1 the Sleeper keeps a chat with a pending wakeup awake, and says why
- #1 the time the agent gave (scheduledFor) wins over the delay asked
- #1 with no id known at all, a delete ends one job, never two
- #2 ...in words: "<program> started by MCP playwright"
- #2 `npm run dev && python server.py` (in a shell) is not `uv run server.py`
- #2 a background `python manage.py runserver` next to the `python -m server` server keeps the chat awake
- #2 a browser a Playwright server opened keeps the chat awake, said as started by it
- #2 a dev server an MCP server started (Desktop Commander start_process) keeps the chat awake
- #2 a server is its whole command line: one argument more or less is not it
- #2 a server with no arguments is not any command that holds its name
- #2 a shell is never a server, even one configured as the server
- #2 a Windows command line with quotes and backslashes
- #2 bunx's server is known from the folder named after its package
- #2 Claude's own servers: the account's and this folder's, approved .mcp.json ones; not those switched off, of other folders, or remote
- #2 npx's steps (npm exec, the shell it uses, then the program) are the server
- #2 python manage.py runserver is not the server `python -m server`
- #2 the given server alone: no stranger
- #3 (the second chat sleeps)
- #3 a delayed end never takes what the process started since (one process, no tree)
- #3 a later process with the same id and program is not it
- #3 a process whose start time is unknown is never taken for the same
- #3 a reused id (a later process, same program) is not ended
- #3 the agent left behind is ended (same id, program and start time)
- #3 the same process: same id, program and start time
- #4 ...and a sender waiting for a reply gets an error, not silence
- #4 ...and it takes messages again
- #4 ...and the chat says so, with nothing left queued
- #4 a failed chat offers "Start again"
- #4 a failed wake hands the user's message back to the composer
- #4 send() to a failed chat refuses and hands the text back, never drops it
- #4 Start again continues the same chat
- #4 the agent started for the wake is stopped
- #5 ...a draft emptied is removed, and nothing changed writes nothing
- #5 a kept draft goes into an empty box, never over what is typed
- #5 messages that could not be sent go before what is typed
- #5 on shutdown the drafts are written at once, other chats untouched
- #6 ...and its agent is not left running
- #6 ...the message that woke it is not sent to a closed chat
- #6 a chat closed while it wakes stays closed (not "failed"), with no wake notice
- #6 a closed chat cannot be started again
- a chat sleeps only when its agent said it can continue a chat (resume or load)
- a chat used a minute ago stays awake
- a chat without an id yet, or of a tool that does not sleep, cannot sleep
- a full update replaces the kept chat; items no longer there are forgotten
- a hidden tab's chat catches up: every item as it is now, in order
- a message to a sleeping chat waits while it wakes ("waking…")
- a missing root is reported as not found
- a newer child is still found
- a page with no view yet gets the chat without one
- a page's view is kept as given (draft, scroll, anchor, opened boxes)
- a process older than its parent (a reused Windows id) is not the agent's
- a refused resume falls back to loading the chat, shown once
- a relayed message wakes the chat and its reply goes back to the sender
- a second sleep() does nothing
- a server with no arguments is known by its program
- a tool that does not sleep says so
- a tree of the adapter, the agent and its MCP servers (and what they started) holds no stranger
- a very long draft is cut, not dropped
- a view with nonsense in it is cleaned
- an agent with session/load only wakes through it
- an agent without resume or load cannot sleep
- an idle chat with nothing going on has no reason to stay awake
- an npx server is known by its package, whatever npm calls the process
- changing a setting of a sleeping chat wakes it and sets it
- Claude Code sleeps; Codex, Gemini, OpenCode, Grok and Antigravity do not
- every turn is counted once (token log and usage)
- F1 ...and it answers again
- F1 ...so Start again shows
- F1 a message to it is handed back at once, not sent to the dead connection
- F1 a request on an exited connection fails at once
- F1 an agent that dies mid-turn leaves the chat failed, not idle
- F1 Start again brings it back
- F2 a labelled message (a relayed reply) keeps its text, with its label, as an unsent item
- F2 a labelled message restored with the chat keeps its text too
- F3 on macOS and Linux a child that looks older (a clock turned back) still keeps the chat awake
- F3 on Windows it is a reused id and left out
- F3 the rule follows the platform by default
- F4a a Monitor with persistent in its input keeps the chat awake for good
- F4b a wakeup that waited 30 minutes for permission counts from when it was done
- F4b the session notes when a scheduler call was done
- F5 start times 1.5 s apart (procps lstart) are the same process; 2.5 s apart are not
- F6 ...or CLAUDE_CONFIG_DIR, as the agent gets it or as Faustian has it
- F6 an account with its own folder: its .claude.json
- F6 the default account: ~/.claude.json
- F7 a message from a phone or another computer is not put in the desktop composer, but kept in the chat
- F7 the desktop's own message still goes back to its composer
- faustian-mcp (the editor's Node, a path with spaces) is known by its program and script
- it wakes with the agent's own resume, for the same chat id
- items taken out of the transcript are dropped from the kept chat
- its agent process ends
- its playback is not added to the transcript again
- nothing of the chat is played back twice
- other programs are not taken for a server
- real processes: a stand-in agent with a background child is not put to sleep
- real processes: a stand-in agent with only its MCP server sleeps
- real processes: its agent process and its MCP server are ended
- real processes: the child it started is still running
- rule: a background process keeps it awake, with its name
- rule: a background process under the agent (a dev server) is found, by name
- rule: a chat where nothing was said yet has nothing to resume
- rule: a check that fails keeps the chat awake
- rule: a compaction running
- rule: a permission card waiting
- rule: a shell the agent left running (and what runs in it) is found
- rule: a sign-in card or anything else waiting for the user
- rule: a subagent still running, or a tool call inside one
- rule: a tool call pending or in progress
- rule: an agent process not found keeps the chat awake
- rule: an agent waits for its reply (wait_reply)
- rule: an unknown MCP-looking child is a stranger too (when in doubt, stay awake)
- rule: bound to a work item that is running
- rule: CPU in use over the last minute keeps it awake (backstop)
- rule: followed live by a phone, another computer or a remote tab
- rule: not idle (running, permission, starting)
- rule: queued messages
- rule: running a job
- send_message to a sleeping chat is taken, not refused
- send_message wakes the chat and its reply goes back through the hub
- sleep() puts an idle chat to sleep
- sleepAfterMinutes 0 turns sleeping off
- the chat is awake and idle again
- the first check only opens the CPU window
- the folder is the same
- the message is delivered once it is awake
- the model is set before the sleep
- the model it had is set again on the woken agent
- the relayed message keeps its label
- the stand-in agent starts and offers resume
- the Windows list gives pid, parent, memory, CPU seconds, program and start time
- the woken chat is not asleep for the rules
- two messages during one wake: one resume, both delivered in order
- what the adapter left behind (the agent, its MCP server) is ended, never the adapter twice
- Windows console hosts under the agent or a server are part of them, not background work
- with every rule met, the chat sleeps

### snap

Satırlar: —. PASS satırı: 24.

- a CLI command runs the CLI as Node
- a launch command of the user wins
- a missing path is unchanged
- a path inside goes through current
- a path outside is unchanged
- in the snap the CLI starts the editor through the launcher
- in the snap the editor gets --no-sandbox
- no SNAP: not a snap
- no SNAP: paths unchanged
- outside a snap: no --no-sandbox
- outside a snap: no launch command
- restoreEnv: a saved value comes back
- restoreEnv: a snap path with nothing saved is removed
- restoreEnv: a value saved as empty is removed
- restoreEnv: nothing changes outside a snap
- restoreEnv: only the snap parts of a list go
- restoreEnv: other variables are not touched
- restoreEnv: the user's own values stay
- SNAP holding this file: a snap
- SNAP of another snap: not a snap
- SNAP that does not exist: no --no-sandbox
- SNAP that does not exist: not a snap
- the editor never runs as Node
- the URL handler opens the editor with --no-sandbox

### stub-agent

Satırlar: SOH-01. PASS satırı: 7.

- a message no scenario matches does nothing scripted
- a message with a scenario plays it: the longest match wins
- a script in the message still works
- an unreadable file is no scenario, not a crash
- another message, another scenario
- the list form, read again at each prompt
- the message's own lines come first

### tool-output

Satırlar: SOH-19. PASS satırı: 12.

- a console fence is taken off
- a fence around only a part is left alone
- a fence that never closes is left alone
- a fence without a language too
- a line of text that starts like a fence does not open one
- a longer fence keeps the fence lines inside it
- a shorter closing fence does not close
- a step keeps its output without the fence
- a tilde fence too
- an empty fenced output is empty
- plain output is left alone
- several blocks are each unwrapped, then joined

### tunnel-publish

Satırlar: BAG-02. PASS satırı: 24.

- ...after a short pause, not at once and not the refusal's long one
- ...and the address is not given out yet
- ...not before the wait was long enough to say so
- a name that could not be asked about: unknown
- a name that gets an address: yes
- a name that never gets one: no
- a new tunnel is started
- a refusal is told to the panel in its own words
- a refusal waits longer than an unpublished address: the slow pause (500 ms)
- a slow name: said once that it is waited for, then yes
- a tunnel that ended meanwhile: nothing
- and left running
- and logged
- and the wait grew: twice the slow pause (1000 ms) before that try
- its address was never given out
- nothing starts after stop
- once Cloudflare allows it, the tunnel is given out
- once it resolves it is given out, from the same tunnel
- refused again
- the one that resolves is given out
- the panel is told why
- the tunnel whose name never resolves is ended
- then it is tried again
- while the name is late the panel says it is waited for

### tunnel-watch

Satırlar: BAG-03. PASS satırı: 9.

- a connected tunnel is left running
- a short loss does not end it
- a tunnel without connections is ended
- and started again
- no answer from the metrics server does not end it
- nothing starts after stop
- ready again after the restart
- the last state is off
- the tunnel becomes ready

### update-download

Satırlar: GNC-01, GNC-03, SEC-08, LIM-10. PASS satırı: 83.

- a 416 Content-Range gives the total
- a broken Content-Range is none
- a cancel stops it as cancelled
- a checksum file that cannot be read stops the update
- a Content-Range is read
- a download longer than the stall limit ends well (no total limit)
- a drop says it goes on
- a failing server is given up after the tries
- a failure is said and shown
- a failure stays a while, to try again
- a file of another size than the release says is refused
- a file that does not match the checksum is refused and removed
- a missing file is not tried again
- a second click shows the progress
- a second click starts no second download
- a stop is not a failure
- a whole .part needs no request
- a whole, checked file is not downloaded again
- after a drop the file is whole
- after a stall the file is whole
- after a while the offer may be taken anew
- asked again after a quit that was called off: it quits again
- Ayarlar shows the download with its figures
- cancelled from the notification
- each try was said
- else GitHub's digest of the asset
- elsewhere the editor's notifications show it
- fast links in MB/s
- fetchAsset downloads and checks the release file
- fetchAsset refuses a file the .sha256 does not match
- in a drawn area the shell shows the progress, not the editor
- in English too
- it waited for the stall, not longer
- it went on, it did not start over
- long times in hours
- no range support: it started over once
- no range support: the file is still whole
- no speed before a second or so
- none given: none checked
- nothing is left half way
- nothing lately: no speed
- nothing running: no row
- one request for the file in all
- progress came many times along the way
- progress comes no more often than asked
- progress gives a speed and a time left
- progress grows and ends at the whole
- progress knows the total
- stopped from the shell
- the .sha256 file beside the asset is read
- the address redirected to the CDN was followed
- the bell counts it
- the bell has one row for the download
- the bell opens Ayarlar at Güncelleme
- the bell's Durdur stops the download
- the checksum was checked
- the download link is the file, not its .sha256
- the download shows in the status bar
- the drop was said, with the wait
- the line as the user reads it
- the Mac updater takes the zip, not its .sha256
- the next download goes on from it
- the next install goes on with a range
- the notification can be cancelled
- the notification says the figures
- the notification's bar adds up to the whole
- the part downloaded is kept
- the phases in order
- the progress text is not a bell notice of its own
- the range was kept through the redirect
- the retry went on with a range
- the second request asks for the rest
- the share done
- the shell can stop it
- the shell sees the download
- the speed is the bytes of the last seconds
- the stall was given up and said
- the status bar item is the offer again
- the stop is said, with how to go on
- the Windows updater takes the zip, not its .sha256
- then it installs and quits
- what came is kept
- what other releases left is cleared

### workitems-agents

Satırlar: PRJ-04, PRJ-05, LIM-07. PASS satırı: 34.

- ...and it leaves the Projects sidebar
- ...and stays gone
- ...and the user is not told of their own project
- a folder above its own is refused
- a folder inside its own, personal when the agent asks
- a folder open in Faustian (list_projects) is allowed
- a folder outside its own and not open in Faustian is refused, with the reason
- a folder that does not exist is refused; the agent cannot make folders
- a fourth project in a day is created like the others
- a link inside its folder that leads outside is refused
- a personal one is deleted from ~/.faustian/projects
- a window cannot delete a project as an agent
- an agent cannot delete a project (no such Link operation)
- an agent creates a project in its own folder
- an agent still cannot edit items as the user does
- an outside client calling it anyway is refused
- an outside client is never offered create_project
- another agent creates one too, and it records who made it
- in the repository by default, not personal
- one project per folder
- project.json records the agent too
- the agent still never accepts, not even in its own project
- the folder itself stays
- the goal is the root item, made by the agent
- the home folder is refused
- the notice reads "<Agent> created the project <title> in <folder>."
- the project's log says which agent and chat made it
- the terminal still creates a project anywhere, as the user
- the user is told: which agent, which project, where
- the window deletes an agent's project: its files go
- the window is sent the project at once (the Projects sidebar)
- with the setting off, create_project is not offered
- with the setting off, creating is refused
- with the setting on, an agent is offered create_project

### workitems-close

Satırlar: PRJ-06. PASS satırı: 32.

- ...and its chat stays open
- ...and its log says so
- a chat mid-turn, with an open permission card, is not closed
- a chat not started for an item stays open, even when it says ITEM: done
- a chat that asks the user something stays open
- a chat the user wrote to stays open: it is theirs again
- a follow-up in the reopened chat does not close it (the item did not finish again)
- a moment later the chat closes by itself
- a project for the scene
- done again: to review, and the chat closes again
- done while the user's message waits
- done with a question for the user
- its agent says it is done: the item goes to review
- its items
- its tab is gone from the window and its agent stopped
- once the permission is answered and the turn ends, it closes
- only a window marks a chat closed, never an agent
- only the chats of finished items were closed
- Open Chat is a command of the Projects view
- Open Chat resumes the same conversation with the agent
- sent back by the review, the comment reaches the open chat
- the agent asks permission mid-turn
- the chat is still open right after its last words
- the item is set done while the turn still runs
- the item no longer shows the chat closed
- the item records that its chat was closed
- the item's chat is bound and runs
- the Projects view shows the chat closed and offers Open Chat
- the reopened chat waits for the user
- the transcript stays: the agent's chat id is kept on the item
- the work items part shares the window's hub connection
- with the setting off, the item still finishes

### workitems-hub

Satırlar: PRJ-01. PASS satırı: 28.

- ...and Allow creates them
- 51 items in one call: the chat's window is asked, and Deny refuses
- a change in one window reaches the other within a second
- a chat waiting for permission makes its item need you
- a hand edit reaches the windows
- a stale title edit is refused with the current item
- a window creates a project through the hub
- as the agent: accepting is refused
- as the agent: done on its own item, found from its chat
- commit from a window: only the project files
- hub socket is up
- item.start makes the worktree and gives the context
- Link: an agent cannot flag an item that is not its own
- Link: an agent does not start items through Link
- Link: an agent flags its own item
- Link: an agent has the items grant, not projects
- Link: an agent never accepts
- Link: argument types are checked (lists)
- Link: changing needs the items grant
- Link: item.get by outline number
- Link: project.list
- Link: project.overview gives numbers, statuses and progress
- Link: the terminal acts as the user
- Link: user operations need the projects grant
- progress arrives with the tree: 3/5
- the hub still ends once nothing is connected
- the other window is sent the new project
- the window binds the chat to the item

### workitems

Satırlar: PRJ-01, PRJ-02, DGW-06, DGW-07, DGW-08. PASS satırı: 112.

- agent: ...and Allow creates them all
- agent: ...the user is asked, and no refuses
- agent: cannot create items outside its own subtree
- agent: creates children of its own item
- agent: done goes to review (review: always), with its summary as the result
- agent: done needs a summary
- agent: its own criteria are only proposed
- agent: may never accept its own item, and the refusal is logged
- agent: more than 50 items in one call is refused with nobody to ask
- agent: past 200 items in a chat the user is asked, and Allow starts the count again
- commit: Faustian made no commit on its own
- commit: nothing to commit is not an error
- commit: only the project's files, with a message
- commit: the message names status changes
- context: ancestors and results are cut from the middle
- context: kept under 12,000 characters
- context: the item, numbered criteria, branch and the protocol always fit
- continue: the last worker chat in its worktree
- dependencies: a cycle is refused
- dependencies: blocked until accepted
- dependencies: cycles found
- dependencies: depsNeed done counts done
- faustian-items: items, descriptions, criteria, after, children
- faustian-items: malformed lines are left out with a notice
- faustian-items: no block is null
- front matter: body sections round trip
- front matter: every awkward title survives a round trip
- front matter: list items with commas and brackets survive
- front matter: refuses a key twice
- front matter: refuses a missing block
- front matter: refuses an unclosed block
- front matter: refuses an unclosed list
- front matter: refuses anchors
- front matter: refuses block lists
- front matter: refuses multi-line strings
- front matter: refuses nested maps
- front matter: refuses unclosed quotes
- front matter: round trip of strange titles, lists, numbers, booleans
- front matter: single quotes, comments and plain numbers read
- git: branch names fold Turkish letters
- git: files changed and commits on the item's branch
- ITEM: findings and verdicts; malformed ones are problems
- ITEM: lines in the middle of a reply are not read
- ITEM: lines read at the end
- items: a nested batch of 15 with outline numbers
- items: after: by title in the batch is a dependency
- items: the log records changes
- move: never under itself
- move: reorder before a sibling
- move: under another parent
- names: an item by a unique title prefix
- names: an item by outline number
- needs you: a bound chat waiting for permission shows on the item and bubbles up
- needs you: a question asked by the agent
- order keys: 400 inserts at random places stay strictly ordered
- order keys: inserting between the same two again and again
- order keys: no room between hand-written keys is reported
- order keys: spread keys are ordered and leave room
- outline numbers from the order
- permission table: 69 caller and action pairs
- permission table: agents create projects only with agentsMayCreate
- permission table: agentsMayClaim lets an agent claim
- permission table: an agent can never accept, whatever the setting
- personal: files in ~/.faustian/projects/<id>, nothing in the folder
- personal: nothing to commit
- plan: accepting turns drafts into todo
- plan: discarding removes the drafts and their files
- plan: the start says the account, so a window can open the chat (CLI, Link)
- planner: a faustian-items block becomes drafts under the item it plans
- planner: cannot create outside the item it plans
- planner: changes drafts only
- planner: drafts are not counted in progress
- progress: API shows 3/5
- progress: green once the last child is accepted, and windows are told
- progress: not green before the last child is accepted
- project: one project per folder
- project: project.json, the goal item and .gitattributes in the repository
- project: runtime.json per computer, owner-only
- protocol: a size line gives the item its size
- registry: both projects are found again from their runtime files
- reload: a second service reads the same tree from the files
- review: a reviewer the user let accept does accept
- review: reopen goes to the worker's chat, labelled Review → its nickname
- review: the reviewer starts in the item's worktree with its criteria and the claims
- review: without may-accept the verdict is a recommendation
- revisions: rev rises at every write; a stale edit is refused with the current item
- roll-up: "3/5" for three accepted of five
- roll-up: a parent whose children are all accepted (one dropped) is complete
- roll-up: a parent with work of its own must itself be accepted
- roll-up: drafts are left out
- roll-up: needs-you and to-review bubble up
- roll-up: the bar counts leaves by state
- roll-up: the goal is not complete while a child is not
- roll-up: the goal turns complete once the last child is accepted
- size: S, M or L is kept; anything else is no size
- size: the user can set it
- start: a blocked item cannot be started
- start: a child branches from its parent's branch
- start: a parent gets its own branch from the base branch
- start: an existing worktree and branch are reused
- start: git status in the home folder shows only .faustian/project/
- start: the context has the item, its criteria and the protocol
- start: the worktrees folder is ignored
- versions: a draft the same as the last is not kept twice
- versions: kept beside the runtime, not in the project folder
- versions: only the user keeps them
- versions: the last can be forgotten, and they are read back
- watcher: a broken file is never overwritten
- watcher: a broken file shows as an error
- watcher: a deleted file leaves the tree
- watcher: a hand edit appears without a reload
- watcher: an operation applies to what is on disk now

### zero-balance

Satırlar: HES-04. PASS satırı: 61.

- ...and nothing when there is credit
- ...and says so in the user's words
- ...and sends the message again, which now works
- ...and to the zero-balance one when it is the only one left
- ...on OpenCode Zen's free model
- "Ücretsiz modelle devam et" switches to the free model
- a card answered once is not answered again
- a credit error of a tool without free models: a card that offers only another account
- a full account's work goes to one with credit before the zero-balance one
- a new DeepSeek chat with a zero balance opens, not refused
- a phone may press them
- a provider's balance and credit errors are seen as such
- a run that failed for balance says so, not "kullanım sınırı"
- a tool with no free model still opens with a zero balance, and says paid models may fail
- a tool without free models gets only the amount
- a transcript reads the card as text
- a usage limit is still a usage limit
- a usage limit stays a plain error, not a balance card
- a used-up balance is seen by its flag and by DeepSeek's note
- a used-up DeepSeek balance: signed in, usable, flagged with its amount
- accounts with credit first, the zero-balance one kept after them
- an account with credit has no balance line
- an agent that quits for want of balance: the card too, offering another account (no model change on a dead agent)
- credit: no zero-balance flag
- every balance at zero counts too, even when DeepSeek says available
- every new string is in English and Turkish
- handing the chat over closes the card
- list_accounts says it in words and calls the account usable
- no line when there is credit
- no raw "Hata:" notice is shown instead
- none when the agent offers no free model
- OpenCode Zen's free models are seen as free
- paid models are not
- Pano's account line keeps it, after the others, with its balance instead of a percentage
- projects: picked after accounts with credit, never "dolu", its balance shown
- start_agent never refuses for it, and says the agent starts on a free model
- the accounts panel says the balance where usage would be
- the accounts panel: signed in, not full, its balance said in Turkish
- the buttons say what the user asked for
- the card says it in Turkish and offers the free model
- the chat is told (projects and jobs hear of it this way)
- the chat screen draws the card with both buttons
- the chat stays usable
- the classic accounts panel too
- the DeepSeek note no longer calls the account used up
- the editor acts on both
- the English line
- the free model an agent offers, with the option to set it
- the free one in use is kept
- the new agent dialog: the card stays usable and says its balance; it starts on the free model
- the phone and other computers get the flag and the amount, still signed in
- the phone's account list says the balance, in both languages
- the provider's balance error becomes a balance card
- the provider's own words are kept under it
- the shell lets them through, checked
- the summary Pano and projects read carries the balance
- the Turkish line, as the user asked for it
- the turn works on the free model
- two currencies are both said
- usage limits and other errors are not
- with credit the chat stays on its own model

