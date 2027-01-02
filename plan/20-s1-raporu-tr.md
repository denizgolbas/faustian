# S1 raporu: web adaları ve işletim sistemi başına karar

Madde: d264ax (UI-S1.11), Deneme S1-b (p62aa8). Bekleyen kapı: G0 (pekyk9).

Bu dosya S1'in alt denemelerini (UI-S1.2 ile UI-S1.10 arası) özetliyor. Her denemenin ayrıntısı kendi raporunda; burada yalnız ne ölçüldüğü, sonuç ve kanıt var. Hiçbir deneme yeniden koşulmadı. Sayılar raporlardan ve birleşmiş PR'lardan alındı.

## Soru

GPUI penceresinin içine, derinlik 0'da bir web görünümü koyabilir miyiz: her bölmenin kendi web görünümü olsun, belgesi görünümün ana çerçevesi olsun? Sonra bu ada:
- yerine oturuyor mu,
- köprüyle konuşuyor mu,
- odağı devrediyor mu,
- gerçek klavye, IME ve panoyu yerel bir denetim gibi alıyor mu,
- üstüne yerel bir açılır pencere çıkınca titremeden donuyor mu,
- bir test sürücüsüyle sürülebiliyor mu?

Bunların hepsi macOS, Windows ve Linux'ta sınandı.

## Alt denemeler

| Deneme | Madde | Ne ölçüldü | Sonuç | Kanıt | Rapor |
|---|---|---|---|---|---|
| UI-S1.2 | esk68f | macOS ada barındırıcısı: GPUI `NativeView` içinde WKWebView, özel şema, köprü v0, canlı boyutlandırmada gecikme | Ada üst çubuğun altında yerinde. Yerel çerçeve 0 kare geride. Sayfa içeriği yüklü makinede yaklaşık 1 ölçülen kare geride (release p50 21–23 ms). Ekranda görülen gecikme ölçülmedi, çünkü pencere öne getirilemiyordu. | PR #126, sahibin Mac'inde gizli koşu | `spikes/esk68f/RAPOR.md` |
| UI-S1.3 | 4q2zwf | Windows ada barındırıcısı (WebView2): ölçek ve boyutlandırma gecikmesi | Ölçek %100, %150 ve %200'de piksel piksel doğru; x64 ve arm64 aynı. Gecikme medyanı 0,4–0,7 kare, p95 1,4–1,7 kare. En yüksek değer 8 koşunun 6'sında 2 karenin altında (ikisinde 2,1 ve 5,7). %175'te sayfa 2 piksel uzun. | 51638635165, PR #127 | `spikes/4q2zwf/RAPOR.md` |
| UI-S1.4 | a155pd | Linux ada barındırıcısı: X11 çocuk pencere ve XWayland kipi | Beş ekransız oturumun beşi (X11, mutter, kwin; Wayland'de XWayland ile), x64 ve arm64'te 27 denetimin 27'si. | 51679804770, PR #124 | `spikes/a155pd/RAPOR.md` |
| UI-S1.5 | wsy7bt | WPE WebKit sayfası Wayland'de GPUI dokusu olarak | Dur değil, ama yalnız SHM yedek yolu gösterildi. Pencere, kareler, tık ve yazı çalışıyor. dmabuf ve sıfır kopya gösterilmedi: GPUI 0.3.0'ın dış doku API'si yok. Sahip kararı 30 geçerli: 3.0'da XWayland, WPE 3.0'dan sonra. | 51701819064, PR #160 | `spikes/wsy7bt/RAPOR.md` |
| UI-S1.6 | wqeph2 | Köprü v0: zarf, hello/init/ready/ping, CSP, gezinme engeli | Üç işletim sisteminde 18 denetimin 18'i. CSP başlığı üç motorda da uygulanıyor. Dışarı gezinmenin dört yolu da iptal ediliyor. Yabancı kökenden gelen ileti reddediliyor. macOS yalnız yerel koşuda. | Linux 51717582036, Windows 51717581964, PR #157 | `spikes/wqeph2/RAPOR.md` |
| UI-S1.7 | h5mf9j | Odak devri: Tab ile yerel ve ada arası, ayrılmış kısayollar (⌘K), F6 | Linux'ta 40/40, Windows'ta 32/32, gerçek tuşlarla. macOS'ta yerel gizli koşuda 32/32, iki sınırla: "klavye bende" bildirimi denetlenemedi ve ⌘K'yi GPUI'nin kancası alıyor. Sekiz kasıtlı hatanın hepsi yakalandı. | 51823965550, PR #171 | `spikes/h5mf9j/RAPOR.md` |
| UI-S1.8 | y78ybh | Gerçek IME (Türkçe Q/F, Japonca, Pinyin, Korece) ve pano, iki adada ve GPUI alanında | Linux'ta IME 98 hücrenin 96'sı yeşil, 2'si platform; pano 59/59. Windows'ta IME 101 hücrenin 97'si yeşil, 4'ü platform; pano 59/59. Beklenmeyen kırmızı yok. İç içe çerçeve hiçbir hücreyi değiştirmedi. | Linux 53133630261, Windows 52993432323, PR #1288 | `spikes/y78ybh/RAPOR.md` |
| UI-S1.9 | 8vqsp0 | Dondurma: adanın altında anlık görüntü, üstünde yerel açılır pencere | Linux (beş oturum), Windows, macOS arm64 ve Intel'de bütün işler yeşil: boşluk, boş sayfa ya da yırtık kare yok; donmuş görüntü canlıyla aynı; ada sonra yeniden canlı. macOS'ta 20 denetimin 20'si. Kart sınırı limit kaydından okunuyor (ui.popupCards, varsayılan 24). | v3'te 52989398572 (4030be2a), PR #172, #1188, #1190 | Ayrı rapor yok; PR #172 ve #1190'un açıklamaları |
| UI-S1.10 | yf99c9 | Test sürücüsü: query, click, type, wait_for, island.eval | Linux ve Windows'ta (x64, arm64) senaryo 3 turda 22/22, ret denetimleri 5/5, öz sınama 16/16. macOS'ta yerel gizli koşuda aynı. | 51816771947, PR #166 | `spikes/yf99c9/RAPOR.md` |

Not: S1.2, S1.6, S1.7 ve S1.10'un macOS satırları o günün durumu: yerel gizli koşu, CI yok. Bugün uygulamanın kendisi (`faustian-app`) macOS'ta CI'da koşuyor ve dondurma testi macOS'ta CI'da yeşil. Bu denemeler macOS CI'da yeniden koşulmadı.

## İşletim sistemi başına karar

- **Linux (X11):** derinlik 0 tutar. Ada yerinde, köprü, odak, dondurma ve sürücü beş oturumda yeşil. IME ve pano iki adada tam yeşil. Tek kırmızılar GPUI alanının Japonca ve Çince iptali; bunun nedeni IBus'un XIM sunucusu (platform, 8ibi5f). Koşul: Wayland, 3.0'da XWayland ile gidiyor; tam Wayland ve WPE P2'de ve 3.0'dan sonra.
- **Windows:** derinlik 0 tutar. Ölçek doğru, gecikme p95'te 2 karenin altında. Köprü, odak, dondurma ve sürücü yeşil. IME ve panoda kırmızılar yalnız WebView2'nin iki platform sınırı:
  - Pinyin'de bir anda gelen tuşlar düşüyor. İnsan bu hızda yazmaz.
  - Japonca okumada Esc iptal etmiyor.

  Koşul: Japonca Esc için uygulama tarafındaki azaltma (jncu5t).
- **macOS:** açık. Ada, köprü, odak ve sürücü yerel gizli koşuda geçti; dondurma CI'da geçti. İki şey ölçülemedi, çünkü ajan pencereyi öne getiremiyor ve gerçek IME'yi kullanamıyor:
  - ekranda görülen boyutlandırma gecikmesi;
  - gerçek IME ve pano.

  Bunlar sahibin insan oturumunda ölçülecek.

UI-S1.8 matrisi derinlik 0'ı tek başına kanıtlamıyor: iç içe çerçeve IME ve panoyu değiştirmedi. Derinlik 0'ın gerekçesi plan/03-ui-stack-deep'teki öteki nedenler: bölme başına web görünümü, odak ve bütçe. Bu mimari S1.2–S1.7 ve S1.9'da üç işletim sisteminde çalışır hâlde gösterildi.

## Öneri: devam

Yapıma geçilmesini öneriyorum, derinlik 0 ada mimarisiyle. Gerekçe:
- Linux ve Windows'ta her alt deneme CI'da geçti.
- Kalan kırmızıların hepsi platformun: IBus'un XIM iptali, WebView2'nin Pinyin ve Japonca Esc davranışı. Hiçbiri mimariden değil; hiçbiri iç içe çerçeveyle düzelmiyor.
- GPUI'nin kendi metin alanı aynı tuşlarda tuş düşürmüyor. Bu, yerel tarafın da sağlam olduğunu gösteriyor.
- WPE gerekmiyor; 3.0 XWayland ile gidiyor.

Açık kalanlar yapımı durduracak türden değil; yapımın ilk haftalarında kapanabilir:
- macOS insan oturumu: IME, pano ve ekranda görülen gecikme;
- jncu5t;
- Windows'ta en yüksek gecikmenin iki koşuda 2 kareyi aşması.

Karar sahibin.

## Sahibin yapacakları

1. **macOS insan oturumu (yaklaşık 15 dakika).** Tek sayfalık adım listesi: `spikes/y78ybh/SAHIP-OTURUMU.md`. Orada şunlar var:
   - Derleme ve açma komutları, kopyalanabilir. Uygulama geçici bir klasörle açılır; gerçek `~/.faustian`'a dokunulmaz.
   - Beş giriş kaynağıyla iletişim kutusu, yazma kutusu ve GPUI alanı.
   - Yazma kutusunda pano.
   - Pencereyi boyutlandırırken gözle bakılacak gecikme.

   Sonuçlar aynı dosyanın sonundaki tabloya evet / hayır ve bir cümleyle yazılır. Tam matris `spikes/y78ybh/RAPOR.md`'nin Kabul bölümünde. Ekranda görülen gecikmenin kareyle ölçümü `spikes/esk68f/RAPOR.md`'de.
2. **G0'da S1 için "evet" demek şu anlama gelir:**
   - Adalar derinlik 0'da ve bölme başına birer web görünümü olarak yapılır.
   - Linux 3.0'da X11 ve XWayland ile çıkar; WPE 3.0'dan sonraya kalır.
   - macOS'un insan oturumu ve jncu5t yapım sırasında kapanacak koşullardır.

## G0 kararı

- **Tarih:** 1 Ocak 2027.
- **Karar: devam.** Sahip kararı koordinatöre bıraktı. Madde pekyk9 (kapandı); gerekçe onun logunda.
- Açık dört kutu ve macOS insan oturumu **cfurxf** maddesine koşul olarak taşındı. Yapım onları beklemez; G1'den
  önce kapanırlar. Aşağıdaki kanıtlar cfurxf'in kutuları içindir.
- Kapı metni plan/00 §5'te. pekyk9'un dört kutusu açıktı. Her birinin kanıtı aşağıda. Kanıtı eksik olan parça
  "G0 sonrası koşul" olarak listede.
- S1'in Windows koşulu jncu5t kapandı (#1295). Yukarıdaki "Öneri" ve "Sahibin yapacakları" bölümleri onu hâlâ
  açık sayıyor; geçerli olan bu bölüm.

### 1. S1, S4, S5, S8 ve S12 bütün hedeflerde geçti

Kısmen. S1, S4 ve S12 geçti. S5 `--hub=node` Linux, Windows ve macOS arm64'te geçti; HUB-01 7 aracın 6'sında. S8 geçmedi.

| Deneme | Kanıt | Eksik |
|---|---|---|
| S1 | `spikes/y78ybh/RAPOR.md` ve bu dosya. Linux: koşu 53133630261 (9c946011). Windows: koşu 52993432323 (40b825a0). macOS alt denemeleri: "Alt denemeler" tablosu. | macOS insan oturumu (`spikes/y78ybh/SAHIP-OTURUMU.md`). Bu bir **yapım sırasındaki koşul**; G0'ı tutmuyor. Windows'ta en yüksek gecikme iki koşuda 2 kareyi aştı. |
| S4 | `plan/p0/s4-editor-cekirdegi.md` (#1239). Bütçe başına geç/geçme var. Linux ve Windows 5'er koşu. Bütün alt maddeler kabul (nyy0ch, mnn733, 8s4v35). | macOS arm64'te 5 değil 3 koşu (R-mac kuralı tutmadı). Pencere isteyen kısımlar (B4a/B5 uçtan uca, B12, B22, B23 "ekranda") P2'de ölçülecek: p82967, sfr5ta, a58qk6. |
| S5 | `spikes/nbhdjh/`. Kâhin koşusu 53170506747 (v3 3f851d64): `--hub=node` 29 dosyanın 29'u ubuntu-24.04'te ve windows-2025'te yeşil. macOS arm64 (macos-15): koşu 53197898272, 29/29 yeşil (cfurxf; v3 1543d2c0, yalnız iş akışı macos-15'e indirilmiş bir yoklama dalında). HUB-05 Rust hub'la karşılandı. HUB-01: `plan/05-hub01-mcp-yetenekleri-tr.md`, macOS arm64'te ölçüldü. | macOS x86_64 P0 dışı (koordinatör kararı 29 Aralık, koşu 52491532115: Node SEA macOS x64'te çalışmıyor). HUB-01 7 aracın 6'sında: Antigravity sahibin kuralıyla başlatılmıyor. |
| S8 | `spikes/y92dkr/RAPOR.md`. MSIX WACK geçti. Altı hedefin soğuk derleme süresi var (§3.6). | Altı yapıtın temiz makinede kurulum kanıtı depoda yok. REL-0.1 kısmen. REL-0.2 (gerçek imza ve noter) koşmadı: sırlar 19 Aralık'tan beri depoda, son s8 koşuları (51622142691, 51622143425) 24 Aralık'ta durduruldu. REL-0.7 kısmen. |
| S12 | `plan/p0/s12-v2-temel.md`, `spikes/7sveb0/`. Altı senaryo çalışıyor. B6, B8, B10, B16'nın v2 temeli: macos-15-intel koşu 52460798839, macos-15 arm64 koşu 52471138216. | Referans makine alınmadı (sahip kararı 24 Aralık). Sayılar GitHub koşucusunun, M5'in değil. |

### 2. S2 için yazılı yanıt var

Evet.

- Yanıt `spikes/zna5th/RAPOR.md`'de, "Sahip için bir sayfalık özet" bölümü. Öğe sayıları ve öneri orada.
- Ağaç üç sistemde betikle okundu. Koşu 51705242108: Windows UIA 14/14, Linux AT-SPI 14/14. macOS süreç içinde
  13/13, yerelde.
- Çıta kabul edildi (Q17; zna5th'in UI-S2.6 kutusu). Koordinatör kabul etti; sahip onaylarını 29 Aralık'ta ona
  devretmişti. Çıta şu: ilk sürümde yerel parçalarda temel düzey (odak ve metin), tam destek 3.0'dan sonra.
- Linux yoklaması CI'da yeşil: koşu 52471973225 (#1183).
- Gerçek ekran okuyucularla dinleme (UI-S2.1–S2.5) insan oturumunda yapılacak. Bu bir koşul.

### 3. Sürüm derleme süresi ölçüldü

Evet, iki Mac havuzunda. Üçüncü havuz yok.

- **Merhaba-dünya, altı hedef:** `spikes/y92dkr/RAPOR.md` §3.6. Örnek: darwin-arm64 soğuk 1 dk 25 sn,
  Intel havuzu ılık 6–7 dk.
- **GPUI + web görünümü (yeni çıkarım, koşu açılmadı):** s1-hello iş akışının "build release" adımı. Bu adım
  `cargo build --locked --release -p s1-hello`. v3-heavy'nin başlattığı 10 koşudan çıkarıldı:
  - koşular: 53135405903, 52956822789, 52931796337, 52801980620, 52774824081, 52698779952, 52576933720,
    52514489769, 52503039322, 52486421970 (29 Aralık – 1 Ocak);
  - 10 koşunun 60 işinin 60'ında "No cache found". Önbellek kaydedilmiyor (`save-if: false`), yani süreler
    soğuk;
  - Mac'te gölgelendiriciler önceden derleniyor (Metal Toolchain var).

| Hedef | Koşucu | En kısa | Ortanca | En uzun |
|---|---|---:|---:|---:|
| aarch64-apple-darwin | macos-15 (arm64 havuzu) | 3 dk 10 sn | 3 dk 28 sn | 4 dk 16 sn |
| x86_64-apple-darwin | macos-15-intel (Intel havuzu) | 6 dk 17 sn | 8 dk 05 sn | 9 dk 19 sn |
| x86_64-unknown-linux-gnu | ubuntu-24.04 | 4 dk 22 sn | 4 dk 37 sn | 6 dk 13 sn |
| aarch64-unknown-linux-gnu | ubuntu-24.04-arm | 2 dk 37 sn | 4 dk 09 sn | 4 dk 44 sn |
| x86_64-pc-windows-msvc | windows-2025 | 3 dk 13 sn | 4 dk 47 sn | 6 dk 42 sn |
| aarch64-pc-windows-msvc | windows-11-arm | 2 dk 20 sn | 3 dk 49 sn | 4 dk 15 sn |

**Ürünün kendisi (`faustian-app`), hata ayıklama derlemesi, macos-15 arm64:**

- Kaynak: faustian-app.yml'in macOS işi. v3-heavy'nin başlattığı koşular, 28 Aralık – 1 Ocak (v3 60eabf7f …
  3f851d64). Örnek koşular: 53172788210, 53138667713, 52774770160.
- Önbellek kaydedilmiyor (`save-if: false`); bakılan koşularda "No cache found". Yani ilk derleme soğuk.
- Bu iş yalnız macos-15'te koşuyor. Intel havuzunda ürün derlenmiyor.

| Adım | Ne derliyor | Koşu | En kısa | Ortanca | p90 | En uzun |
|---|---|---:|---:|---:|---:|---:|
| build the tests (soğuk) | `cargo test -p faustian-app --all-features --no-run` | 51 | 1 dk 13 sn | 3 dk 23 sn | 3 dk 53 sn | 5 dk 07 sn |
| build (as shipped) (sıcak) | `cargo build -p faustian-app`, test derlemesinin hemen ardından | 32 | 35 sn | 52 sn | 59 sn | 1 dk 19 sn |

- "Sıcak" süre, bağımlılıkların çoğu test derlemesinden hazırken geçen süre. Ayrı bir artımlı ölçüm değil.
- 51 ile 32 arasındaki fark: eski koşularda "as shipped" adımı yoktu.
- **Sürüm derlemesi neden yok:** sürüm hattı (gehhva) henüz kurulmadı. CI'daki uygulama işleri test ve imzalı hub
  denetimi için hata ayıklama derlemesi yapıyor. `--release` derlemesi yalnız deneme ikililerinde var (yukarıdaki
  s1-hello tablosu).

Sınırlar:

- s1-hello tablosu bir deneme ikilisi. Ürünün sürüm derleme süresi ilk etiket koşusunda ölçülecek.
- Kendi Mac havuzumuz (üçüncü havuz) yok.
- Kuyruk süreleri S8'deki 3 örnekte kaldı.

### 4. Plan, deneme sayılarıyla yeniden tahmin edildi

Evet, plan düzeyinde (cfurxf). Madde dosyalarındaki süreler değişmedi.

- Ölçüm `plan/p0/g0-ajan-sureleri.md`'de. plan/15 §11'in G0'da istediği ilk ayar bu: 27 P0 maddesinin gerçek
  süresi, maddenin tahminiyle yan yana.
- Başlangıçtan ilk teslime (PR) ortanca 2,0 saat. Tahminin ortancası 20 saat; oranın ortancası %6,5.
- Başlangıçtan kapanışa ortanca 97 saat, tahminin ortancada 2,2 katı. Bunun çoğu inceleme, CI ve kabul
  beklemesi.
- P0 takvimde 8 gün sürdü. plan/00 "3–3,5 ay" diyordu.
- Sonuç: yazma süresi tahmin edilenden çok kısa; takvimi bekleme belirliyor. plan/15'in "madde başına ek süre"
  varsayımı (olası 3 sa) bunu karşılamıyor.
- Yeniden tahmin aynı dosyanın "Yeniden tahmin (plan düzeyinde)" bölümünde. Ölçülen oran 188 açık maddenin 6.080
  ajan-saatine uygulandı; 9 paralel ajan. Kabul beklemesi ayrı bir kalem.
- Olası durum: 1.131 ajan-saati; **G1 ~26 gün, G4 ~94 gün** (1 Ocak'tan). plan/15 §12'nin olası sayısı 58 ve
  153 gündü.
- Olası G4'ün 11 günü yazma, 11 günü kabul beklemesi, 72 günü kapı beklemesi.
- Madde dosyalarındaki "ajan ~X saat" satırları değişmedi; oran bütün plana uygulanıyor.

### G0 sonrası koşullar

Hiçbiri yapımı durdurmuyor. Her biri G1'den önce kapanır; hepsi cfurxf'in kutularına bağlı.

1. **macOS insan oturumu (S1):** `spikes/y78ybh/SAHIP-OTURUMU.md`. Sonuçlar `spikes/y78ybh/RAPOR.md`'ye ve bu
   dosyaya işlenir.
2. **Windows'ta en yüksek gecikme (S1):** iki koşuda 2 kareyi aştı; yeniden ölçülür.
3. **S2 dinleme:** UI-S2.1–S2.5 gerçek ekran okuyucularla, insan oturumunda. UI-S2.4 odak devrine (h5mf9j)
   bağlı.
4. **S4:** macos-15 arm64'te 5 koşu. Pencere isteyen bütçeler P2 maddelerinde: p82967, sfr5ta, a58qk6.
5. **S5:**
   - HUB-01'in yedinci aracı (Antigravity): ajanlar başlatamaz. Sahip kendi makinesinde
     `spikes/nbhdjh/probe/hub01-probe.js`'te `skip`'i kaldırıp bir kez koşabilir;
   - Intel Mac'te hub gerekirse yol SEA değil (paketli node + hub.js).
6. **S8 (gehhva, üretim sürüm hattı):**
   - REL-0.2: gerçek sırlarla, elle başlatılan bir koşuda imza, noter ve `spctl`;
   - altı yapıtın temiz makinede kurulum kanıtı depoya;
   - REL-0.1'in eksikleri;
   - REL-0.7: ılık süreler ve kuyruk örnekleri.
7. **Derleme süresi (gehhva):**
   - `faustian-app`'in sürüm derleme süresi her Mac havuzunda ölçülür; ilk etiket koşusu yeter;
   - kendi Mac havuzumuz kurulursa orada da ölçülür.
8. **Yeniden tahmin:** plan düzeyinde yapıldı (`plan/p0/g0-ajan-sureleri.md`). Oran, yapımın ilk haftalarında
   P1 maddelerinin gerçek süreleriyle yeniden ölçülmeli. Kanıtı deneme maddeleri; üretim kodu daha uzun sürebilir.
