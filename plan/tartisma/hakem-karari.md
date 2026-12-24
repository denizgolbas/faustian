# Hakem kararı: Ekip A (rahatlık) ve Ekip B (güvenlik)

*24 Aralık 2026. Okunanlar: `../12-kararlar-sorular-tr.md`, `../13-sahip-kararlari.md` (ilk hali), `A-rahatlik.md`, `A-cevap.md`, `B-guvenlik.md`, `B-cevap.md`.*
*Sahibin ölçütü: "benim rahatımı ve güvenliğimi düşün." Son karar listesi: `../13-sahip-kararlari.md`.*

## İlke

1. **Sahibe hiçbir şey sormayan önlem her zaman kazanır.** Süreç ağacı, imza, kapsam, yalnız yerel kayıt ve denetim günlüğü sahibi yormaz. Bunlar tartışmasız eklenir.
2. **Soru yalnız nadir ve gerçekten tehlikeli işlerde sorulur.** Soru bir kez sorulur, yanıt hatırlanır.
3. **Bildirim yalnız sahibin bir şey yapması gerektiğinde gelir.** Gerisi listede küçük bir işaret ya da tek bir toplu bildirimdir.
4. **Kalıcı izin olabilir, ama üç sınırı hiçbir izin aşamaz:** ajan sahip kılığına giremez; hassas dosyalar her zaman bekler; ekran görüntüsü yalnız Faustian penceresinden alınır.

Bu ilke yüzünden A'nın kendi önerdiği bir soruyu da kaldırdım. Otomatik kabulü açarken ya da bir sohbeti "yönetici" yaparken biyometri veya parola **sorulmaz**. Bu ayarlara yalnız sahip ulaşabiliyor. Ajan süreç ağacı yüzünden terminal kılığına giremez. Ayar dosyası hassas dosya olduğu için ajanın oraya yazdığı değişiklik bekler. Ayar telefondan açılırsa masaüstüne bildirim gider ve denetim günlüğüne yazılır. Yani soru hiçbir şeyi korumuyordu.

## Soru soru karar

"Kazanan": fikri sonuca giren ekip. "ortak": iki ekip baştan aynı yerdeydi ya da sonuç iki önerinin birleşimi.

| No | Son karar | Kazanan | Neden (tek satır) |
|---|---|---|---|
| 1 | İnceleme defteri hub'da. | ortak | İnceleme telefondan ve CLI'den, pencere açmadan yapılır. |
| 2 | Tarball ve konteyner P2'de, apt P3'te. Homebrew ve winget 3.0'dan sonra. | A | Daha az kanal: daha hızlı teslim, daha az imza yüzeyi. |
| 3 | "Hiç sorma" kalır. Hub ajanı ortam değişkeniyle değil **süreç ağacıyla** tanır (Linux cgroup, Windows Job nesnesi, macOS ata zinciri). P1'de, varsayılan açık. | B | Ajan jetonu silip kendi kartını onaylayamaz; sahip hiç soru görmez. |
| 4 | CI'da "hepsine izin ver" yok, `reject` güvenli varsayılan. | ortak | Yalnız CI'yı etkiler, sahibin gündelik işine dokunmaz. |
| 5 | Uzak bağlantı yalnız SSH ve eşleşmiş bilgisayarlar. | ortak | Açılmayan kapıyı korumak gerekmez. |
| 6 | İsim–fiil düzeni; v2 komutları kalıcı takma ad. | ortak | Alışkanlık bozulmaz. |
| 15 | Ajan kendi kararını veremez. Sohbet başına verilen yetki yalnız o sohbetin değişikliklerini kapsar, sohbet kapanınca düşer. Proje başına **"otomatik kabul"** düğmesi var: hassas dosyalar yine bekler, üst çubukta "otomatik kabul açık" işareti durur, her şey defterde kalır ve tek tıkla geri alınır. Açarken soru yok. | ortak | Sahip tek tek kabul etmez, ajan yine sahibin yerine geçemez. |
| 16 | Ajan çalışmıyorken biçimlendirici, git ve diğer araçlar sessizce kabul edilir. Ajanın süreç ağacından gelen yazmalar ajanın değişikliğidir, normal incelemeye girer. Tur sırasında yazarı bilinmeyen değişiklikler (`.gitignore` ve bilinen araçlar hariç) kabul edilmiş ama işaretli olarak tek satırda toplanır: "ajan çalışırken N dış değişiklik", tek tıkla geri alınır. Hassas dosyalar her zaman bekler. "Turdan sonra 60 sn" kuralı yok. | ortak | Alt süreç açığı kapanır, liste yüzlerce satırla dolmaz. |
| 17 | Kararı verilmiş kümeler 14 gün, defter en çok 1 GB. Bekleyenler hiç kendiliğinden silinmez. | ortak | "İşim nereye gitti?" sorusu çıkmaz. |
| 18 | Ret ajana kendiliğinden bildirilir; kapatma ayarı var. | ortak | Sahip ayrıca açıklama yazmaz. |
| 20 | `faustian changes record` M1'den P3'e kayar. | A | Sahip M1'de buna ihtiyaç duymaz; 4 gün kazanılır. |
| 21 | Tur bitince güncelleme sessizce kurulur, üst çubukta küçük bir rozet. Yalnız ana sürüm geçişi (2→3) sorulur. | A | Güvenlik imzalı akıştan gelir, sahibin tıklamasından değil. |
| 22 | Varsayılan kapalı; ilk telefon eşlenince bir kez sorulur. | ortak | Tek soru, sonra hiç. |
| 25 | Hesap değişince yalnız devir. | ortak | Dosya kopyası bozulur ve jetonları karıştırır. |
| 26 | Telefonda terminal yalnız okunur. 3.0'dan sonra yazma gelirse cihaz başına yetki ve biyometriyle açılır. | ortak | Cepte uzak kabuk nadir ve tehlikeli; soru burada yerinde. |
| 27 | Limit sıfırlanınca kendiliğinden yeniden deneme. Başarılıysa bildirim yok, listede işaret. Başarısızlar için tek toplu bildirim. | A | "20 bildirim" şikâyetinin ta kendisi. |
| 28 | Kopyalar `~/.faustian` altında, yalnız sahibe açık, kapalılar 30 gün. Sohbet silinince gövde önbelleği ve kararı verilmiş defter içerikleri de silinir. Bekleyen varsa silme penceresinde tek satır uyarı çıkar. `faustian doctor` disk şifrelemesi kapalıysa tek satır uyarır. | ortak | Sırlar diskte kalmaz, bekleyen iş kaybolmaz (17 ile çelişmez). |
| 29 | Her görünen sohbet kendi web görünümünde (en çok 6). Sıkı CSP, Markdown temizliği. Köprü yalnız o sohbetle sınırlı bir jetonla konuşur. Uzak görseller yer tutucu olarak gelir, tek tıkla açılır; "bu alan adına hep izin ver" yok. | ortak | Görselle veri sızması ve XSS'in tam yetkiye ulaşması kapanır. |
| 30 | Wayland'de 3.0 için XWayland. WPE denemesi 3.0'dan sonraya. | A | Kesilebilir bir iş; zaman kazandırır. |
| 33 | Varsayılan kapalı. İzin "bu projede hatırla" ile kalıcı olabilir. Görüntü yalnız Faustian penceresinden alınır, diğer sohbet bölmeleri bulanıktır. | ortak | Kalıcı izin soru sormadan güvenli kalır. |
| 34 | Diğer bilgisayarlara `ui` yetkisi kapalı, eş başına açılır. | ortak | Riskli, sahibe yükü yok. |
| 35 | Yerel yazma kutusu 3.0'da yok (IME ve pano testleri geçerse). | ortak | Hız. |
| 36 | MPL izinli. `cargo-deny` lisansa ek olarak güvenlik uyarılarına ve kaynaklara bakar (yalnız crates.io ve sabit commit). npm'de betikler varsayılan kapalı; betik çalıştırabilecek paketler kilitli bir listede. Adaptör sürümleri sabit. Her sürüme kaynak kanıtı (attestation). | ortak | Hepsi CI'da, sahibe dokunmaz; yerel modüller yine derlenir. |
| 37 | Önce geçici bulut Mac ya da GitHub'ın arm64 makineleri. Mac mini yalnız P0 kuyruk ölçümü kötü çıkarsa alınır. O zaman: yalnız etiketli sürüm işleri, çataldan gelen PR asla, iş başına geçici çalıştırıcı, FileVault açık. | A | Ölçmeden donanım yok; geçici makine açık depoda daha güvenli. |
| 38 | Delta GA'dan sonra. P1'de ilerleme çubuğu ve kaldığı yerden devam. Delta gelince oluşan tam dosyanın hash'i imzalı akışa göre denetlenir. | A | Asıl sıkıntı belirsiz bekleyişti, o çözüldü; güncelleyicide daha az kod. |
| 39 | Dosyalar GitHub'da, ayna için yer hazır. Akışta artan sıra numarası ve 30 günlük geçerlilik; CI akışı kendiliğinden yeniden imzalar. Eski akış reddedilir. Süresi geçmiş akış yalnız "güncelleme yok" demektir, açılışı engellemez. | ortak | Açığı olan eski sürüm yeniden sunulamaz; çevrimdışı kalmak bir şeyi bozmaz. |
| 40 | Kök anahtar donanım anahtarında, kâğıt yedek, ayrı bir yerde ikinci donanım anahtarı. | B | Çekmecede duran bir nesne; anahtar kaybı bütün kullanıcıları vurur. |
| 41 | Varsayılan kapalı, **Preview ve nightly dahil**. İlk çökmede tek soru: "her zaman / bu sefer / asla"; yanıt hatırlanır. Bellek dökümü asla kendiliğinden gitmez. Sağlık sayaçları kapalı. "Sorun bildir" zip'i aynı temizlemeden geçer, eklenmeden önce içeriği gösterilir. | B | Sahip yıllarca Preview kullanacak; açık depoda log herkese açıktır. |
| 43 | `install.sh` imzayı denetler. `--insecure-skip-verify` kalkar. Betik tek bir `main` işlevinde, en sonda çağrılır. Sürüm numaralı sabit adres var. Belgelerde "indir, `minisign` ile doğrula, çalıştır" yolu yazar. | B | Yarım inen betik bir şey çalıştırmaz; güvenin sınırı dürüstçe yazılır. |
| 44 | P1'den 4. mühendis; B19 ve B27 G2'de kesin kapı. Preview yalnız sahibin imzalı git etiketiyle başlar (zaten kullanılan SSH anahtarıyla, bir kez kurulur). Etiket koruma açık. Preview ve Stable anahtarları ayrı. | ortak | Daha hızlı teslim; ele geçirilen bir CI sahibe imzalı güncelleme gönderemez. |

Sayım: A 7, B 4, ortak 19. Tabloda olmayan sorular tartışılmadı; önerilen yanıtları geçerli (8 ve 31'de B güvenlik farkı görmedi).

## B'nin getirdiği yeni tehditler

| Tehdit | Karar | Soru? |
|---|---|---|
| **Ajanlar arası yetki yükseltme** | Ajanın başlattığı ya da mesaj attığı sohbet, gönderenin yetkisini aşamaz; o tur düşük yetkiyle çalışır. Yetkisi yetmeyen işlemler tek tek kart açmaz, tur sonunda **tek toplu kart** gelir (A). Sahip bir sohbeti "yönetici" işaretleyebilir; işaret yalnız sahibin kendi arayüzünden konur ve denetim günlüğüne yazılır. Otomatik kabul de bu kurala uyar. | Hayır |
| **Kayıp telefon** | Yeni cihaz eşlenince masaüstüne ve diğer cihazlara bildirim. 90 gün bağlanmayan eşleşme sessizce düşer (B 30 demişti, ikisi 90'da buluştu). Yeniden eşleme eşli başka bir cihazdan da yapılabilir. İptal edilen telefona bir sonraki bağlantıda önbelleği silmesi söylenir. Telefondan otomatik kabul ya da otomatik kip açılırsa masaüstüne bildirim gider, günlüğe yazılır. | Hayır (biyometri yalnız 26'daki terminale yazmada) |
| **Ajanın kalıcı iz bırakması** | Hassas dosyalar: `~/.zshrc`, `~/.bashrc`, `~/.ssh/`, `~/Library/LaunchAgents`, systemd `--user`, `.git/hooks`, `.github/workflows`, `~/.faustian/settings`. Bunlara her değişiklik bekleyen listeye düşer, denetim günlüğüne işaretli yazılır. Otomatik kabul ve kalıcı izinler bunu aşamaz. | Hayır (yalnız listede durur) |
| **Ajan tarayıcısı** | Ajanın Chromium'u ayrı ve geçici bir profil kullanır; sahibin Chrome profiline ve çerezlerine asla dokunmaz. | Hayır |
| **Loglar** | Hub logu çökme raporu gibi temizlenir. Denetim günlüğü yalnız yerelde. Panoda "son 24 saatte telefondan ve uzaktan yapılanlar" listesi. TTY'si olmayan terminal çağrıları süreç adıyla günlüğe yazılır. | Hayır |
| **Ortak Wi-Fi** | Yerel ağ kapısı yalnız telefon erişimi açıkken dinler. Eşleme isteği yalnız 5 dakikalık eşleme penceresinde kabul edilir, deneme sayısı sınırlı. | Hayır |
| **Ortam değişkenindeki sohbet jetonları** | Süreç ağacı denetimiyle (P1) jeton tek başına kimlik sayılmaz, açık kapanır. P1'e kadar risk düşük kabul edildi. | Hayır |
| **Yerel soket (UID denetimi)** | Node hub'da UID denetimi P1'e yetişmezse tek kullanıcılı Mac'te dosya izni ve çerez yeterli. | Hayır |

Sorular içinde çözülen diğer tehditler: görselle veri sızdırma ve XSS (29), açık depoda kendi makinende çalıştırıcı (37), eski akışla geri sürme saldırısı (39), onaycısız Preview imzası (44), tedarik zinciri (36), yarım inen kurulum betiği (43).

## Sahibe sorulan soruların tamamı

1. İlk telefon eşlenince: "Uygulama kapalıyken de bildirim gelsin mi?" (22, bir kez).
2. İlk çökmede: "her zaman / bu sefer / asla" (41, bir kez).
3. Ana sürüm geçişinde (2→3) güncelleme onayı (21, yılda en çok bir kez).
4. 3.0'dan sonra, telefondan terminale yazarken biyometri (26).

Bunun dışında yeni bir soru, onay penceresi ya da tek tek bildirim yok.
