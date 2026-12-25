# S1 raporu, köprü parçası: köprü v0 (wqeph2; UI-S1.6)

S1 raporunun bütünü d264ax'in (UI-S1.11). Bu dosya yalnız köprü v0'ın payı: işletim sistemi başına ölçülen sayılar ve sorun listesi. Ayrıntı ve yöntem: [`spikes/wqeph2/RAPOR.md`](../../spikes/wqeph2/RAPOR.md). PR: #157.

## Sonuç

Üç barındırıcı (macOS WKWebView, Windows WebView2, Linux WebKitGTK) tek zarf (`{v,t,id?,re?,ok?,err?,b?}`, `v = 1`) ve tek ileti takımıyla (`sys.hello` → `sys.init`, `sys.ready`, `sys.ping` / `sys.pong`) konuşuyor; ortak kod `crates/s1-bridge`. Aynı 18 denetimlik köprü testi üç işletim sisteminde geçiyor; dört dışarı gezinme denemesi (`location`, `window.open`, `<a>`, barındırıcının `load_url`'i) üçünde de iptal ediliyor.

- Linux ve Windows: CI'da, x64 ve arm64.
- **macOS: one local hidden run, no CI, no regression guard.** Yalnız bu Mac'te yerel gizli koşu (Apple M5, macOS 26.5.1, RULES.md UPDATE 2 yöntemi); macOS CI ücretsiz kuyrukta koşucu almıyor, birleştirmeden sonra macOS'ta bir bozulmayı hiçbir şey fark etmez.
- 18 denetimin bir barındırıcı bozulunca gerçekten kırmızıya döndüğü CI'da Linux'ta dört kasıtlı hatayla gösterildi (dışarı gezinmeye izin, köken denetimi kapalı, CSP başlığı yok, yanlış `re`'li `sys.init`). Yabancı kökenden ileti üç motorda da gerçek bir sayfayla denendi ve reddedildi.

**CSP kararı (plan/03 §4.5 "S1 checks which"):** üç motor da özel şemadaki yanıt başlığını uyguluyor. CSP başlıkta kalır; `<meta>` gerekmez. Meta biçimi de üçünde uygulanıyor ama `frame-ancestors`'ı yok sayıyor (CSP3).

## Sayılar

Kaynak: Linux ve Windows CI koşuları 51717582036 ve 51717581964 (commit 15c8a4b, ikisi de bitti ve yeşil); macOS bu Mac'te yerel gizli koşu, aynı kod (CI değil).

| İşletim sistemi, oturum | Mimari, yer | Denetim | hello (ms) | ilk boyama (ms) | ping en az / ortanca / p95 / en çok (ms) | meta hello (ms) |
|---|---|---|---|---|---|---|
| macOS 26.5.1 (WKWebView) | arm64 (Apple M5), **yerel gizli koşu, CI değil** | 18/18 | 1947 | 73 | 0,1 / 0,122 / 0,178 / 0,317 | 257,8 |
| Windows (WebView2, Edge 158) | x64, CI windows-2025 | 18/18 | 7606 | 104 | 0,221 / 0,275 / 0,354 / 0,54 | 21,0 |
| Windows (WebView2, Edge 159) | arm64, CI windows-11-arm | 18/18 | 1095 | 678 | 0,146 / 0,173 / 0,233 / 0,381 | 13,6 |
| Linux X11, pencere yöneticisi yok (`x11-bare`) | x64, CI ubuntu-24.04 | 18/18 | 346 | 37 | 0,172 / 0,206 / 0,361 / 0,478 | 5,0 |
| Linux X11, pencere yöneticisi yok (`x11-bare`) | arm64, CI ubuntu-24.04-arm | 18/18 | 312 | 25 | 0,364 / 0,455 / 0,722 / 0,774 | 4,9 |
| Linux GNOME X11 (mutter) (`x11-mutter`) | x64, CI ubuntu-24.04 | 18/18 | 436 | 38 | 0,187 / 0,317 / 1,934 / 4,217 | 4,6 |
| Linux GNOME X11 (mutter) (`x11-mutter`) | arm64, CI ubuntu-24.04-arm | 18/18 | 393 | 42 | 0,396 / 0,769 / 3,782 / 5,117 | 4,8 |
| Linux KDE X11 (kwin) (`x11-kwin`) | x64, CI ubuntu-24.04 | 18/18 | 360 | 28 | 0,168 / 0,399 / 2,123 / 2,754 | 4,7 |
| Linux KDE X11 (kwin) (`x11-kwin`) | arm64, CI ubuntu-24.04-arm | 18/18 | 323 | 29 | 0,344 / 0,461 / 0,523 / 0,934 | 5,1 |
| Linux GNOME Wayland, XWayland (mutter) (`wayland-mutter`) | x64, CI ubuntu-24.04 | 18/18 | 407 | 34 | 0,14 / 0,223 / 0,909 / 2,369 | 5,8 |
| Linux GNOME Wayland, XWayland (mutter) (`wayland-mutter`) | arm64, CI ubuntu-24.04-arm | 18/18 | 351 | 35 | 0,302 / 0,388 / 3,663 / 4,419 | 4,9 |
| Linux KDE Wayland, XWayland (kwin) (`wayland-kwin`) | x64, CI ubuntu-24.04 | 18/18 | 380 | 34 | 0,131 / 0,173 / 0,442 / 0,513 | 4,7 |
| Linux KDE Wayland, XWayland (kwin) (`wayland-kwin`) | arm64, CI ubuntu-24.04-arm | 18/18 | 365 | 28 | 0,274 / 0,374 / 0,743 / 0,831 | 4,8 |

- hello: uygulama başından (pencere ve ada oluşturma dahil) sayfanın `sys.hello`'su barındırıcıya ulaşana kadar; soğuk açılış. Windows x64'teki 7,6 s WebView2 ortamının ilk kurulumu; aynı motorda ikinci sayfa 14–21 ms'de hello yolluyor (sorun 9). macOS'ta bu koşuda hello 1,9 s; önceki kodla alınan koşuda 168 ms idi; iki tek koşu, fark ölçülmedi.
- ilk boyama: sayfanın kendi saatiyle gezinme başından ilk kareye.
- ping: barındırıcıdan `sys.ping`, sayfadan `sys.pong`; aynı süreç, aynı saat; 20 örnek.
- meta hello: barındırıcı aynı kökendeki meta-CSP sayfasını açtığı andan o sayfanın hello'suna kadar (ılık motor).
- Her değer tek koşudan; barındırılan koşucularda koşudan koşuya 2 kat ve fazla oynama beklenir (gnqk3g). Bunlar bütçe ölçümü değil.

## Sorunlar (köprü)

1. **WebView2'de köken iki türlü yazılıyor**: wry özel şemayı `https://faustian-island.<tür>/` olarak sunuyor, yalnız başlangıç adresini çeviriyor. Köken kuralı işletim sistemine göre yazım seçiyor; ileti biçimi aynı. Sonraki işler `load_url`'e Windows'ta https biçimini vermeli (`s1_bridge::origin::url`).
2. **`window.open` gezinme değil**: üç motorda da ayrı yeni pencere işleyicisi gerekiyor. v0 reddediyor; plan'daki `link.open`'a çeviri yapılmadı.
3. **Meta CSP `frame-ancestors`'ı yok sayıyor**: adalar en üst belge olduğu için etkisiz; başlık zaten uygulanıyor.
4. **macOS gizli pencere `requestAnimationFrame` almayabiliyor**: test sayfası 250 ms ile sınırlıyor. Görünen pencerede etkisiz; gizli kipte kare sayan ölçümler yanıltıcı olur.
5. **macOS'ta ileti kutusu zamanlayıcısı gecikme ekleyebiliyor**: 8 ms'lik zamanlayıcıyla boşaltılan iletiler ping'i 8 ms gösterdi (düzeltildi; ortanca 0,064 ms). Sonraki işler zaman damgasını varış anında almalı.
6. **GPUI macOS'ta çıkış kodu hep 0** (`NSApplication terminate:`): test ikilileri `std::process::exit` ile çıkmalı.
7. **Hız sınırı JSON ayrıştırmadan önce** (saniyede 500; 15c8a4b'de düzeltildi, önceki kod her iletiyi ayrıştırıyordu): sınırı aşan ileti ayrıştırılmadan, yanıtsız düşüyor; aynı anda 10.000 bozuk iletinin yalnız 500'ü ayrıştırıcıya ulaşıyor.
8. **macOS CI yok**: ücretsiz macOS koşucusu gelmediği sürece macOS kanıtı yerel gizli koşudur (`crates/s1-island/ci/bridge-macos.sh`, RULES.md UPDATE 2).
9. **WebView2 soğuk açılışı uzun**: Windows x64'te ilk hello 7,6 s, arm64'te 1,1 s; köprü değil motor açılışı. Ilık açılış ve ortamı önceden kurmak ölçülmedi; ilk ada bütçesi için ayrıca bakılmalı.
10. **CI betiği: kwin_x11 30 s sınırına dayanıyordu**: oturum veri yolunda `DISPLAY` yoktu, `kglobalaccel` her seferinde çöküp yeniden isteniyordu. `matrix.sh` artık `DISPLAY`'i veri yoluna veriyor; x11-kwin oturumu 40 s üstünden 5 s'ye indi. Ada ya da köprü kaynaklı değil.

## Kaldırılan farklar (özet)

Windows `island://localhost` kökeni, `'unsafe-inline'` CSP'si ve kendi `{t:"ready"|"size"|"pong"}` iletileri; Linux'un `chat` türü, gevşek gezinme kuralı ve `__fromHost` iletileri; macOS'un kendi zarf kopyası, `sys.ping` istek/yanıtı ve hello'ya ayrı `sys.init` olayı. Hepsi kaldırıldı; tam liste raporda.

## İnceleme sonrası (15c8a4b)

- CSP başlığının kendi zorunlu denetimi var; meta yalnız bilgi.
- "Yabancı kökenden ileti reddediliyor" denetimi gerçek bir yabancı köken sayfasıyla (`faustian-island://stranger/`); üç motorda da 3/3 reddedildi.
- 1. denetim sayfanın aldığı `sys.init` gövdesine bakıyor; rapor her zaman 18 denetimi listeliyor.
- Hiçbir barındırıcıda "yalnız ana çerçeve" kuralı yok; WebKitGTK'da ileti web görünümünün adresine bağlanıyor, gönderen çerçeveye değil. Alt çerçeveleri yalnız CSP tutuyor.
- Hangi çıkış yolunu barındırıcının, hangisini yalnız CSP'nin durdurduğu yalnız Linux'ta ölçüldü (incelemede); WebView2 ve WKWebView'da ölçülmedi.
