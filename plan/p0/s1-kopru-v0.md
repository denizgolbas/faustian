# S1 raporu, köprü parçası: köprü v0 (wqeph2; UI-S1.6)

S1 raporunun bütünü d264ax'in (UI-S1.11). Bu dosya yalnız köprü v0'ın payı: işletim sistemi başına ölçülen sayılar ve sorun listesi. Ayrıntı ve yöntem: [`spikes/wqeph2/RAPOR.md`](../../spikes/wqeph2/RAPOR.md). PR: #157.

## Sonuç

Üç barındırıcı (macOS WKWebView, Windows WebView2, Linux WebKitGTK) tek zarf (`{v,t,id?,re?,ok?,err?,b?}`, `v = 1`) ve tek ileti takımıyla (`sys.hello` → `sys.init`, `sys.ready`, `sys.ping` / `sys.pong`) konuşuyor; ortak kod `crates/s1-bridge`. Aynı 18 denetimlik köprü testi üç işletim sisteminde geçiyor; dört dışarı gezinme denemesi (`location`, `window.open`, `<a>`, barındırıcının `load_url`'i) üçünde de iptal ediliyor.

- Linux ve Windows: CI'da, x64 ve arm64.
- **macOS: yalnız yerel gizli koşu** (Apple M5, macOS 26.5.1, RULES.md UPDATE 2 yöntemi). macOS CI ücretsiz kuyrukta koşucu almıyor.

**CSP kararı (plan/03 §4.5 "S1 checks which"):** üç motor da özel şemadaki yanıt başlığını uyguluyor. CSP başlıkta kalır; `<meta>` gerekmez. Meta biçimi de üçünde uygulanıyor ama `frame-ancestors`'ı yok sayıyor (CSP3).

## Sayılar

Kaynak: Linux ve Windows CI koşuları 51709545342 ve 51709545319 (commit 90e3169, ikisi de bitti ve yeşil); macOS bu Mac'te yerel gizli koşu (CI değil).

| İşletim sistemi, oturum | Mimari, yer | Denetim | hello (ms) | ilk boyama (ms) | ping en az / ortanca / p95 / en çok (ms) | meta hello (ms) |
|---|---|---|---|---|---|---|
| macOS 26.5.1 (WKWebView) | arm64 (Apple M5), **yerel gizli koşu** | 18/18 | 168 | 4 | 0,049 / 0,064 / 0,125 / 0,231 | 4,8 |
| Windows (WebView2, Edge 158) | x64, CI windows-2025 | 18/18 | 6199 | 100 | 0,162 / 0,199 / 0,265 / 0,552 | 18,4 |
| Windows (WebView2, Edge 158) | arm64, CI windows-11-arm | 18/18 | 1225 | 835 | 0,271 / 0,337 / 0,391 / 0,574 | 20,7 |
| Linux X11, pencere yöneticisi yok (`x11-bare`) | x64, CI ubuntu-24.04 | 18/18 | 345 | 46 | 0,199 / 0,225 / 0,26 / 0,387 | 3,8 |
| Linux X11, pencere yöneticisi yok (`x11-bare`) | arm64, CI ubuntu-24.04-arm | 18/18 | 340 | 32 | 0,432 / 0,491 / 0,636 / 1,61 | 5,0 |
| Linux GNOME X11 (mutter) (`x11-mutter`) | x64, CI ubuntu-24.04 | 18/18 | 375 | 50 | 0,205 / 0,312 / 0,399 / 0,4 | 3,9 |
| Linux GNOME X11 (mutter) (`x11-mutter`) | arm64, CI ubuntu-24.04-arm | 18/18 | 402 | 58 | 0,355 / 0,52 / 0,667 / 0,793 | 5,0 |
| Linux KDE X11 (kwin) (`x11-kwin`) | x64, CI ubuntu-24.04 | 18/18 | 358 | 46 | 0,184 / 0,214 / 0,439 / 1,072 | 3,7 |
| Linux KDE X11 (kwin) (`x11-kwin`) | arm64, CI ubuntu-24.04-arm | 18/18 | 349 | 38 | 0,362 / 0,544 / 1,664 / 2,408 | 6,7 |
| Linux GNOME Wayland, XWayland (mutter) (`wayland-mutter`) | x64, CI ubuntu-24.04 | 18/18 | 392 | 46 | 0,184 / 0,213 / 0,269 / 0,471 | 3,9 |
| Linux GNOME Wayland, XWayland (mutter) (`wayland-mutter`) | arm64, CI ubuntu-24.04-arm | 18/18 | 449 | 50 | 0,291 / 0,42 / 0,959 / 1,27 | 5,0 |
| Linux KDE Wayland, XWayland (kwin) (`wayland-kwin`) | x64, CI ubuntu-24.04 | 18/18 | 346 | 44 | 0,217 / 0,266 / 1,599 / 1,648 | 4,9 |
| Linux KDE Wayland, XWayland (kwin) (`wayland-kwin`) | arm64, CI ubuntu-24.04-arm | 18/18 | 359 | 25 | 0,325 / 0,509 / 1,433 / 2,144 | 6,8 |

- hello: uygulama başından (pencere ve ada oluşturma dahil) sayfanın `sys.hello`'su barındırıcıya ulaşana kadar; soğuk açılış. Windows x64'teki 6,2 s WebView2 ortamının ilk kurulumu; aynı motorda ikinci sayfa 18–21 ms'de hello yolluyor (sorun 9).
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
7. **Hız sınırı ayrıştırmadan önce sayılıyor** (saniyede 500): bozuk ileti seli de sınırlanıyor.
8. **macOS CI yok**: ücretsiz macOS koşucusu gelmediği sürece macOS kanıtı yerel gizli koşudur (`crates/s1-island/ci/bridge-macos.sh`, RULES.md UPDATE 2).
9. **WebView2 soğuk açılışı uzun**: Windows x64'te ilk hello 6,2 s, arm64'te 1,2 s; köprü değil motor açılışı. Ilık açılış ve ortamı önceden kurmak ölçülmedi; ilk ada bütçesi için ayrıca bakılmalı.
10. **CI betiği: kwin_x11 30 s sınırına dayanıyordu**: oturum veri yolunda `DISPLAY` yoktu, `kglobalaccel` her seferinde çöküp yeniden isteniyordu. `matrix.sh` artık `DISPLAY`'i veri yoluna veriyor; x11-kwin oturumu 40 s üstünden 5 s'ye indi. Ada ya da köprü kaynaklı değil.

## Kaldırılan farklar (özet)

Windows `island://localhost` kökeni, `'unsafe-inline'` CSP'si ve kendi `{t:"ready"|"size"|"pong"}` iletileri; Linux'un `chat` türü, gevşek gezinme kuralı ve `__fromHost` iletileri; macOS'un kendi zarf kopyası, `sys.ping` istek/yanıtı ve hello'ya ayrı `sys.init` olayı. Hepsi kaldırıldı; tam liste raporda.
