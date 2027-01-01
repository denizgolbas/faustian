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
