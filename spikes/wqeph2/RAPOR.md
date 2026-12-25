# UI-S1.6 raporu: köprü v0 (zarf, sys.hello/init/ready/ping, CSP başlık ve meta, gezinme engeli)

Madde: wqeph2 (üst: 63sd4d, Deneme S1). Kod: `crates/s1-bridge` (ortak), barındırıcılar `crates/s1-island` (macOS), `crates/s1-island-win` (Windows), `crates/s1-island-linux` (Linux). CI: `.github/workflows/s1-bridge.yml`, `s1-island-win.yml`, `s1-island-linux.yml`. PR: denizgolbas/faustian #157.

## Soru

Üç barındırıcı tek bir zarf ve tek bir ileti takımıyla konuşabiliyor mu? `sys.hello` → `sys.init`, `sys.ready`, `sys.ping` → `sys.pong` gidiş-dönüşü üç işletim sisteminde geçiyor mu? CSP yanıt başlığıyla mı, `<meta>` ile mi uygulanıyor (plan/03 §4.5: "S1 checks which")? Adanın kendi kökeni dışına her gezinme iptal ediliyor mu?

## Kısa yanıt

**Evet, üç işletim sisteminde.** (İnceleme düzeltmelerinden sonra, 15c8a4b.)

- **Linux**: CI'da, beş ekransız oturumun (X11 çıplak, mutter X11, kwin X11, mutter Wayland/XWayland, kwin Wayland/XWayland) beşi de x64 ve arm64'te 18 köprü denetiminin 18'ini geçiyor. Koşu 51717582036, commit 15c8a4b.
- **Windows**: CI'da, `windows-2025` x64 ve `windows-11-arm` arm64'te 18/18. Koşu 51717581964, commit 15c8a4b.
- **macOS**: **yalnız yerel, gizli koşu; CI yok, gerileme koruması yok.** macOS CI'ı ücretsiz kuyrukta hiç koşucu almıyor, bu yüzden macOS kanıtı bu Mac'te (Apple M5, macOS 26.5.1) RULES.md UPDATE 2 yöntemiyle alınmış koşular: 15c8a4b'nin koduyla 18/18. Uygulama hiç öne gelmedi (aşağıda "Yerel koşular"). Birleştirmeden sonra macOS'ta bir bozulmayı hiçbir şey fark etmez.
- **Denetimlerin kendisi sınandı**: CI'da Linux'ta dört kasıtlı hata (dışarı gezinmeye izin, köken denetimi kapalı, CSP başlığı yok, yanlış `re` ile `sys.init`) ayrı ayrı koşuldu; her biri kendi denetimini kırmızıya çevirdi, 18 denetimin hepsi raporda kaldı (aşağıda "Denetimlerin öz sınaması").

CSP: **üç motor da yanıt başlığını uyguluyor** (WKWebView, WebView2, WebKitGTK; özel şemada). `<meta>` biçimi de üçünde uygulanıyor. Başlık asıl yol olarak kalıyor ve kendi zorunlu denetimi var; `<meta>` gerekmez, test sayfasında yalnız bilgi olarak raporlanıyor. `<meta>`'da `frame-ancestors` geçersiz (CSP3), bu yüzden meta biçiminden çıkarıldı.

Gezinme: dört dışarı gezinme denemesi (`location`, `window.open`, `<a>` tıklaması, barındırıcının kendi `load_url`'i) üç işletim sisteminde de iptal edildi; sayfa yaşıyor ve yeniden yüklenmedi. Aynı kökene gezinme (meta sayfası) izinli ve çalışıyor.

Yabancı köken: test, son adımda başka bir türün kökenindeki bir sayfayı (`faustian-island://stranger/`) açıyor; sayfa kendini köprü türü diye tanıtıp üç ileti yolluyor. Üç motorda da üçü kökenden reddedildi, hiçbiri yanıtlanmadı.

## Tek sözleşme

Üç barındırıcı da `s1-bridge`'i kullanıyor; işletim sistemine özgü ileti biçimi yok.

- **Zarf**: `{v, t, id?, re?, ok?, err?, b?}`, `v = 1`. `t` en çok 48 karakter, `alan.ad` biçiminde. İleti en çok 1 MiB. İstek `id` taşır, yanıt `re` taşır.
- **`sys.hello`** (sayfadan istek, `{kind, proto, page, caps}`) → **`sys.init`** (yanıt, `re` ile; `{proto, kind, platform, test, …}`).
- **`sys.ready`** (olay, `{paintedMs}`).
- **`sys.ping` / `sys.pong`** (olay, `{n}`). Gidiş-dönüş süresini barındırıcı ölçer.
- **Oturum denetimleri** (`Session::receive`), bu sırayla: yabancı köken, boyut, saniyede 500 ileti sınırı (bu üçü JSON ayrıştırmadan önce), bozuk JSON, yanlış sürüm, yanlış tür biçimi, yanlış zarf şekli, izin listesi dışı alan (`denied`), bilinmeyen tür (`unknown_type`), bozuk gövde (`bad_body`), sahipsiz yanıt. Her ret sayılır; ayrıştırılmış bir istekse hata yanıtı döner. Sınırı aşan ileti ayrıştırılmadan düşer, yanıtı olmaz (`id`'si okunmadı).
- **`from`**: motorun iletiyle verdiği adres. WKWebView'da gönderen çerçevenin istek adresi, WebView2'de gönderen belgenin `Source`'u, wry'nin WebKitGTK'sında web görünümünün o anki adresi (`webview.uri()`), hangi çerçeve göndermiş olursa olsun. Alt çerçeveleri CSP (`frame-src 'none'`) dışarıda tutuyor; "yalnız ana çerçeve" kuralı uygulanmadı.
- **Köken**: `faustian-island://<tür>/`. WebView2'de wry'nin özel şema yolu yüzünden aynı köken `https://faustian-island.<tür>/` diye yazılıyor; tek kural (`origin::navigation_allowed`) iki yazımı da biliyor.
- **CSP**: plan §4.5'teki dize, yanıt başlığında. `csp_meta()` meta biçimini verir (`frame-ancestors` yok).
- **Gezinme**: yalnız aynı köken. `window.open` reddedilir (yeni pencere isteği olarak), indirmeler reddedilir.
- **Sayfa tarafı**: tek `bridge.js` (`window.faustianBridge`: `hello`, `ready`, `request`, `send`, `on`). Ham ileti yollayan `postRaw` genel nesnede yok; yalnız `sys.init` `test: true` derse `window.__faustianTest` olarak çıkıyor.
- **Sunucu yanıtı**: üç barındırıcının şema işleyicisi aynı işlevi çağırıyor (`s1_bridge::assets::response`): içerik türü, CSP başlığı (yalnız meta test sayfasında yok), `no-store`, ya da 404. Barındırıcılar başlık yazmıyor.
- **Test**: `--bridge-test` ile her barındırıcı aynı test sayfalarını (`faustian-island://bridge/`, ve son adım için `faustian-island://stranger/`) ve aynı test sürücüsünü (`s1_bridge::test_run::BridgeTest`) koşar; sonuç aynı biçimde bir rapor (`report.json` / `bridge.json`). Rapor her zaman 18 denetimin hepsini listeler; hiç varılmayan bir adımın denetimleri kırmızıdır.

## İşletim sistemi başına durum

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

- **hello**: uygulama başından (pencere ve ada oluşturma dahil) sayfanın `sys.hello`'su barındırıcıya ulaşana kadar; tek koşu, soğuk açılış.
- **ilk boyama**: sayfanın kendi saatiyle, gezinme başından ilk kareye (`sys.ready {paintedMs}`).
- **ping**: barındırıcı `sys.ping` yollar, sayfa `sys.pong` döner; aynı süreç, aynı saat; 20 örnek.
- **meta hello**: barındırıcı aynı kökendeki meta-CSP sayfasını açtığı andan o sayfanın `sys.hello`'suna kadar (ılık motor).
- Linux: Xvfb ve ekransız bileşikleştiriciler, Mesa llvmpipe, WebKitGTK 2.52.6. Her değer tek koşudan; barındırılan koşucularda koşudan koşuya 2 kat ve fazla oynama beklenir (gnqk3g). Bütçe ölçümü değil.
- macOS sayıları CI'dan değil; aynı makinede başka iş yükü varken alındı. 15c8a4b koşusunda hello 1947 ms, meta hello 258 ms; be9da86'nın koşusunda 168 ve 4,8 ms idi. İkisi de tek koşu; aradaki fark yeni derlenmiş ikilinin ilk açılışı olabilir, ölçülmedi.

18 denetim (üçünde aynı): `sys.hello` → `sys.init` (sayfa aldığı `sys.init` gövdesini raporluyor; `platform` bu işletim sistemi ve `test` doğru olmalı); sayfa kendi kökeninde en üst belge; `sys.ready`; `sys.ping` → `sys.pong`; barındırıcının bilinmeyen türde isteği → `unknown_type`; sayfa isteği gidiş-dönüşü (`probe.echo`, ASCII dışı karakter ve U+2028 ile); sayfanın bilinmeyen türde isteği → `unknown_type`; izin listesi dışı istek → `denied`; bilinmeyen `sys` türü → `unknown_type`; bozuk `sys.hello` gövdesi → `bad_body`; bozuk iletiler düşürüldü ve sayıldı (1 MiB üstü, bozuk JSON ×2, yanlış sürüm); **CSP başlığı uygulanıyor** (meta sayfası yalnız bilgi olarak raporlanır); dışarı gezinme iptal: `location`, `open`, `anchor`, `host`; aynı köken gezinmesi izinli (meta sayfası yüklenip yanıt veriyor); **yabancı kökenden ileti reddediliyor** (stranger sayfasının üç iletisi kökenden reddedildi, hiçbiri yanıtlanmadı).

Sayaçlar üç işletim sisteminde aynı: alınan 45, yabancı köken 3, 1 MiB üstü 1, bozuk JSON 2, yanlış sürüm 1, `denied` 1, `unknown_type` 1, `bad_body` 1, hız sınırı 0.

### Denetimlerin öz sınaması (CI, Linux, x11-bare)

İnceleme, dört denetimin bozulmuş bir barındırıcıda da yeşil kalabildiğini gösterdi (CSP başlığı yokken "CSP header or meta", köken denetimi yokken "yabancı kökenden ileti yok", yanlış `re`'li `sys.init`'te 1. denetim). Bunlar düzeltildi ve dört kasıtlı hata CI'a kondu. Hatalar `s1_bridge::mutate`'te, yalnız `test-hooks` cargo özelliğiyle derleniyor (özelliksiz derlemede `on()` sabit `false`, `set()` yok); `--mutate <ad>` yalnız o derlemede var. `crates/s1-island-linux/ci/mutations.sh` her hatayla köprü testini bir kez koşuyor; o hatayı koruyan denetim kırmızı değilse ya da raporda 18 denetim yoksa adım düşüyor.

| Kasıtlı hata | Kırmızı olan denetimler (x64 ve arm64, koşu 51717582036) |
|---|---|
| `allow-outside`: gezinme kuralı `https://example.com/`'a izin veriyor | dört "outside navigation cancelled" denetimi |
| `no-origin-check`: oturum kökene bakmıyor | "message from a foreign origin refused" |
| `no-csp-header`: yanıtlar CSP başlığı olmadan gidiyor | "CSP header enforced" |
| `wrong-init`: `sys.init` yanlış `re` ile gidiyor, sayfanın hello'su çözülmüyor | 18'i de (sayfa hiç hazır olmuyor; 1. denetim dahil) |

Her durumda süreç 1 ile çıktı, 18 denetim listelendi. Birim testleri aynı şeyi sahte bir motorla da gösteriyor: CSP başlığını yok sayan motor yalnız "CSP header enforced"te, göndereni yanlış bildiren barındırıcı yalnız yabancı köken denetiminde düşüyor; hiç sayfa gelmezse 18 denetimin 18'i kırmızı.

### CSP: başlık ve meta

| | macOS (WKWebView) | Windows (WebView2) | Linux (WebKitGTK 2.52.6) |
|---|---|---|---|
| Başlık uygulanıyor | evet | evet | evet |
| Meta uygulanıyor | evet | evet | evet |
| Satır içi betik, `eval`, `Function`, satır içi stil | engellendi | engellendi | engellendi |
| `fetch` | engellendi | engellendi | engellendi |
| Bildirilen ihlaller | `connect-src`, `script-src`, `script-src-elem` | `connect-src`, `script-src` | `connect-src`, `script-src`; x11-bare dışında `script-src-elem` de |
| Güvenli bağlam (`isSecureContext`) | evet | evet | evet |

Başlık sayfası ve meta sayfası aynı denemeleri yapıyor; meta sayfası başlıksız sunuluyor. Denetim yalnız başlık sayfasına bakıyor, çünkü adaların kullandığı yol başlık; meta satırı bilgi.

Bu tablo yalnız sayfanın kendi denemelerini gösteriyor (satır içi betik ve stil, `eval`, `Function`, `fetch`). İnceleme, Linux'ta 17 ek çıkış yolu denedi; hangisini barındırıcının, hangisini yalnız CSP'nin durdurduğu orada ölçüldü (`location.replace`, `target=_blank`, meta yenileme, `data:`/`blob:` üst düzey gezinme, form, `javascript:` adresi, WebSocket, Worker ve benzerleri; hiçbiri çıkamadı). Aynı ayrım WebView2 ve WKWebView'da ölçülmedi.

## CI koşuları (yalnız bitmiş koşular)

| Koşu | İş akışı | Commit | Sonuç | Ne gösterdi |
|---|---|---|---|---|
| 51686605961 | s1-island-linux | be9da86 | kırmızı | Köprü adımında x11-kwin iki mimaride "window manager did not start"; öteki dört oturum iki mimaride 18/18, normal adım 5 × 27/27 (Sorunlar 9) |
| 51686605981 | s1-island-win | be9da86 | yeşil | x64 ve arm64 18/18; Windows barındırıcısının ilk derlenişi |
| 51686605975 | s1-bridge | be9da86 | yeşil | fmt, clippy, 25 Rust testi, `node --test` 7/7 |
| 51702669539 | s1-island-linux | 7b4b25e | kırmızı | Yine x11-kwin: x64'te normal adımda, arm64'te köprü adımında. XDG tahmini yanlıştı (Sorunlar 9) |
| 51702669409 | s1-island-win | 7b4b25e | yeşil | x64 ve arm64 18/18 |
| 51702669462 | s1-bridge | 7b4b25e | yeşil | |
| 51709545342 | s1-island-linux | 90e3169 | yeşil | İki mimaride: normal adım 5 × 27/27, köprü adımı 5 × 21/21 (18 köprü denetimi + rapor yazıldı + çıkış 0 + stderr temiz), "quit race" (`test-hooks` derlemesi, `--close-stall-ms 10`) x11-bare ve wayland-kwin 27/27. x11-kwin oturumu 5 s'de bitiyor (önce 40 s üstü) |
| 51709545319 | s1-island-win | 90e3169 | yeşil | x64 ve arm64 18/18 (eski denetim takımı; inceleme dört denetimin bozuk barındırıcıda da yeşil kaldığını gösterdi) |
| 51709545325 | s1-bridge | 90e3169 | yeşil | fmt, clippy, Rust testleri, `node --test` |
| **51717582036** | **s1-island-linux** | **15c8a4b** | **yeşil** | İnceleme düzeltmeleri. İki mimaride: normal adım 5 × 27/27, köprü adımı 5 × 21/21 (yabancı köken: 3/3 reddedildi), "quit race" 2 × 27/27, öz sınama: dört kasıtlı hatanın dördü de yakalandı |
| **51717581964** | **s1-island-win** | **15c8a4b** | **yeşil** | x64 ve arm64 18/18; yabancı köken 3/3 reddedildi; normal ölçüm adımı |
| **51717581994** | **s1-bridge** | **15c8a4b** | **yeşil** | fmt, clippy ve Rust testleri (`test-hooks` ile ve onsuz), `node --test` |

e7723b8'in koşularını, yerine be9da86 geldiği için iptal ettim; 7b4b25e ve 90e3169'un bekleyen öteki koşularını (`crates`, `oracle`, `s1-hello`, `t02-headless`) da aynı nedenle iptal ettim. Üç iş akışında artık `concurrency:` grubu var; aynı PR'a yeni itme eskisini kendisi iptal ediyor.

`crates` iş akışı (`--workspace --all-features`, üç işletim sistemi) 15c8a4b için kuyrukta; macOS işi ücretsiz kuyrukta beklemeye devam ediyor, beklenmedi. **Hiçbir bitmiş CI işi macOS barındırıcısını derlemedi**; yalnız bu Mac'te derlendi (`clippy -D warnings`, 9 birim testi). be9da86'da `oracle` iş akışının `macos-15` işi `phone-jobs.test.js`'te 1 testle kırmızıydı; bu iş hub koduna dokunmuyor, ilgisiz.

## Yerel koşular (CI değil)

**macOS, bu Mac, gizli: CI yok, gerileme koruması yok.** Apple M5, macOS 26.5.1. `crates/s1-island/ci/bridge-macos.sh` RULES.md UPDATE 2'yi uyguluyor: ikiliyi geçici bir `.app` içine sarar, `Info.plist`'e `LSUIElement = true` koyar, `codesign --force --deep -s -` ile imzalar, yalnız `open -g -j -n -a <app> --args --hidden --bridge-test …` ile başlatır, iş bitince kapatır ve siler. Koşu boyunca LaunchServices'e uygulamanın türünü (`lsappinfo info -only ApplicationType`) ve öndeki uygulamayı (`lsappinfo front`) sorar, ASN ile karşılaştırır; her örnek `ls-samples.txt`'e bir satır. Uygulama bir kez `Foreground` olursa, öne gelirse, 20'den az örnek alınırsa ya da bir örnekte tür yoksa betik düşer. Ekran görüntüsü alınmadı; denetimler sayfanın kendi raporundan.

15c8a4b'nin koduyla (`spikes/wqeph2/macos-yerel/15c8a4b/`):
- Köprü testi (`--bridge-test`): 18/18, yabancı köken 3/3 reddedildi. LaunchServices: 9,68 s'de 941 örnek (ortalama 10,3 ms'de bir), hepsi `UIElement`, uygulama hiç öne gelmedi. Sayılar yukarıdaki tabloda.
- Normal ada (yeniden boyutlama taraması ile, `MODE=probe`): sayfa hazır 298,9 ms (ilk boyama 13 ms); 1 dışarı gezinme reddedildi; köprü ping'i 50 örnek: ortanca 0,311, p95 0,777, en çok 2,344 ms; bozuk ileti 0. LaunchServices: 4,18 s'de 459 örnek, hepsi `UIElement`.

be9da86'nın koduyla (eski denetim takımı, `spikes/wqeph2/macos-yerel/be9da86/`): köprü testi 18/18, hello 168 ms, ping ortancası 0,064 ms. O sürümün öne gelme denetimi daha zayıftı (`lsappinfo list` ile pid araması; örnek dosyaları kaydedilmedi, eşleşme yoksa da geçiyordu); "hiç öne gelmedi" o koşu için yalnız betiğin çıktısı.

**Linux, Docker içinde, ekransız** (aarch64 kapsayıcı, `crates/s1-island-linux/ci/Dockerfile`, `test-hooks` derlemesi). 15c8a4b'nin koduyla: beş oturum köprü kipinde 5 × 21/21, `mutations.sh` dört hatanın dördünü yakaladı, normal kipte x11-bare, x11-kwin ve wayland-kwin 3 × 27/27. 90e3169'un betiğiyle de CI'daki sırayla: normal 5 × 27/27, köprü 5 × 21/21, `--close-stall-ms 10` ile 3 × 27/27. Ayrıca kwin_x11'in açılışı (Sorunlar 9): D-Bus düzeltmesi olmadan 1,13 s ve 157 `kglobalaccel` başlatma denemesi, düzeltmeyle 0,11 s ve 1 deneme.

## Kaldırılan farklar

Üç barındırıcı birbirinden habersiz yazılmıştı; köprü v0 bunları tek biçimde topluyor.

| | Önce | Şimdi |
|---|---|---|
| **Windows** köken | `island://localhost` (`https://island.localhost`) | `faustian-island://probe/` (WebView2 yazımı `https://faustian-island.probe/`) |
| **Windows** iletiler | `{t:"ready"}`, `{t:"size"}`, `{t:"pong"}`, `{t:"ping",seq}`; sayfaya `window.__island.recv` | zarf v1, `sys.*`, `probe.resize`, `probe.state`; sayfaya `faustianBridge` |
| **Windows** CSP | `'unsafe-inline'`, satır içi betik ve stil, tek HTML dosyası | plan CSP'si başlıkta; `index.html` + `island.css` + `island.js` ayrı dosyalar |
| **Windows** yeni pencere ve indirme | işleyici yoktu | ikisi de reddediliyor |
| **Linux** iletiler | `{t:"ready"}`, `{t:"resize"}`; sayfaya `window.__fromHost` | zarf v1, `sys.*`, `probe.*`; `faustianBridge` |
| **Linux** tür ve gezinme | tür `chat`; her `faustian-island://` adresine izin | tür `probe`; yalnız adanın kendi kökeni |
| **Linux** CSP | kısa bir dize | plan CSP'si |
| **macOS** zarf | kendi kopyası (`src/bridge.rs`) | `s1-bridge` |
| **macOS** hello | `reply_ok` + ayrı bir `sys.init` olayı | `sys.init`, hello'nun yanıtı (`re` ile) |
| **macOS** ping | `sys.ping` istek / yanıt | `sys.ping` / `sys.pong` olay (üçünde aynı) |
| **macOS** `sys.ready` | CSP raporunu taşıyordu | `{paintedMs}`; CSP durumu `probe.state`'te |
| **macOS** boyut iletisi | `probe.size` | `probe.resize` |
| **macOS** köken denetimi | IPC işleyicisinde ayrı | `Session::receive` içinde, üçünde aynı |

## Sorunlar

1. **WebView2 kökeni iki türlü yazılıyor.** wry özel şemayı WebView2'de `https://faustian-island.<tür>/` olarak sunuyor ve yalnız başlangıç adresini çeviriyor. `load_url`, gezinme işleyicisi ve IPC'nin `request.uri()`'si https biçimini görüyor; şema işleyicisi ise geri çevrilmiş `faustian-island://` adresini alıyor. Köken kuralı (`origin.rs`) bu yüzden işletim sistemine göre yazım seçiyor; ileti biçimi değişmiyor. Windows'ta `load_url`'e `faustian-island://` verilirse sayfa açılmaz.
2. **Meta CSP `frame-ancestors`'ı yok sayıyor** (CSP3 §6.2). Meta biçimi bu yönergeyi içermiyor; adalar en üst belge olduğu için etkisi yok. Başlık zaten üç motorda uygulanıyor.
3. **`window.open` gezinme değil, yeni pencere isteği.** Üç motorda da gezinme işleyicisine düşmüyor; ayrı bir yeni pencere işleyicisi gerekiyor. Windows barındırıcısında hiç yoktu. Plan `window.open`'u `link.open`'a çevirmeyi istiyor; v0 yalnız reddediyor (aşağıda "Denenmeyenler").
4. **macOS gizli pencerede `requestAnimationFrame` gelmeyebilir.** Gösterilmeyen pencere (gizli kip) hiç kare almayabiliyor; test sayfası bir sonraki kareyi en çok 250 ms bekliyor. Görünen pencerede etkisi yok.
5. **macOS'ta ilk ping ölçümü 8 ms çıktı; köprü değil barındırıcı kaynaklıydı (düzeltildi).** Test kipinde gelen iletiler 8 ms'lik zamanlayıcıyla boşaltılıyordu ve ping zaman damgası eski varış anını alıyordu (ortanca 8,37 ms). Test girdisi artık motorun geri çağrısında işleniyor; ortanca 0,064 ms. Normal kipte iletiler varış anıyla damgalanıyor.
6. **GPUI macOS'ta `NSApplication terminate:` her zaman 0 ile çıkıyor.** Köprü testi sonucu çıkış koduna yansısın diye macOS barındırıcısı raporu yazıp `stdout`'u boşalttıktan sonra `std::process::exit` çağırıyor.
7. **`serde_json` anahtarları sıralıyor.** Altın dosya testleri (`testdata/golden.json`) metni değil değeri karşılaştırıyor; JS testi (`node --test`) aynı dosyayı kullanıyor.
8. **Hız sınırı JSON ayrıştırmadan önce uygulanıyor (15c8a4b'de düzeltildi).** Önceki sürüm sınırı saymasına rağmen her iletiyi ayrıştırıyordu; bu raporun önceki hâli bunun tersini söylüyordu (inceleme: aynı anda 10.000 × `{` → `rate_limited` 0). Şimdi kökenden ve boyuttan sonra sınır geliyor; sınırı aşan ileti ayrıştırılmadan düşüyor ve yanıt almıyor (okunmuş bir `id`'si yok). Test: aynı anda 10.000 × `{` → `bad_json` 500, `rate_limited` 9.500; sınırı aşan ~1 MiB'lık geçerli ileti ayrıştırılmıyor; yabancı kökenden gelenler adanın sınırını tüketmiyor.
9. **CI'da kwin_x11 30 s içinde açılmadı (betik ortamı, 90e3169'de düzeltildi).** be9da86'da (koşu 51686605961) köprü adımında, 7b4b25e'de (koşu 51702669539) x64'te normal adımda ve arm64'te köprü adımında x11-kwin "window manager did not start" ile düştü. Neden: `matrix.sh` oturum veri yolunu `DISPLAY` yokken başlatıyor; kwin_x11'in istediği `kglobalaccel` veri yolu tarafından ekransız başlatılıp Qt eklentisi bulamadan çöküyor, kwin de onu yeniden istiyor. Yerel kapsayıcıda bir kwin açılışında 157 başlatma denemesi sayıldı ve kwin 1,13 s'de açıldı; CI koşucusunda aynı döngü kwin'in açılışını yaklaşık 25–35 s'ye çıkarıyordu (geçen koşularda sayfa 26–33 s'de hazırdı), yani 30 s sınırının hemen yanına. `start_xvfb` artık `dbus-update-activation-environment DISPLAY` çağırıyor: yerelde 1 deneme, `kglobalaccel5` çalışıyor, kwin 0,11 s'de açılıyor. Ada ya da köprü kaynaklı değil. 15c8a4b'den beri `DISPLAY` veri yoluna verilemezse oturum hemen düşüyor (önce yalnız yazıyordu). Arada denenen "oturum başına boş XDG dizinleri" (7b4b25e) yanlış tahmindi, geri alındı.
10. **Eski `crates/s1-island/ci/hidden-macos.sh` ikiliyi doğrudan başlatıyor**, UPDATE 2 yöntemiyle değil. esk68f'den kalma; bu iş onu değiştirmedi, kullanmadı. Yeni `bridge-macos.sh` UPDATE 2 yöntemini uyguluyor; eskisinin kaldırılması ya da düzeltilmesi ayrı bir karar.
11. **Windows'ta ilk hello yavaş (x64).** x64'te hello 7606 ms (90e3169'da 6199, be9da86'da 5833 ms), arm64'te 1095 ms (1225, 1393 ms). Süre uygulama başından ölçülüyor ve WebView2 ortamının ilk kez kurulmasını (tarayıcı süreçleri, kullanıcı veri klasörü) içeriyor; aynı motorda ikinci sayfa (meta sayfası) 14–21 ms'de hello yolluyor. Maliyet köprüde değil, motorun soğuk açılışında. Ilık açılış ve WebView2 ortamını önceden kurmak bu işte ölçülmedi; ilk ada açılışı bütçesi için ayrıca bakılmalı.

12. **Bir ileti sayfadaki gönderene değil, motorun verdiği adrese bağlanıyor.** WebKitGTK'da bu web görünümünün adresi; inceleme, sayfanın kendi yarattığı boş bir `<iframe>`'den gelen iletinin ana sayfanınki diye kabul edildiğini gösterdi. Bugün yükselme yok (aynı kökende, sayfa betiğinin yarattığı çocuk; gerçek çerçeveleri CSP engelliyor), ama plandaki "yalnız ana çerçeve" kuralı hiçbir barındırıcıda yok. Sonraki barındırıcı işine not.
13. **v0'da belge başına durum yok.** Oturum `sys.hello`'dan önce gelen `probe.*` iletilerini de geçiriyor; ikinci bir hello'da bekleyen ping ve istek kimlikleri sıfırlanmıyor, süreleri de dolmuyor. "3 s'de pong yoksa yanıt vermiyor" kuralı yalnız test sürücüsünde. h5mf9j ve 8vqsp0 için not.

## `--close-stall-ms` artık normal derlemede yok

#124 incelemesinden: yalnız test için olan `--close-stall-ms` bayrağı `s1-island-linux`'ta `test-hooks` cargo özelliğinin arkasında (`#[cfg(feature = "test-hooks")]`). Normal derlemede argüman ayrıştırıcısı bu bayrağı tanımıyor ("unknown argument"), kod da derlenmiyor. CI'daki "quit race" adımı ikiliyi `--features test-hooks` ile derleyip aynı denetimi koşuyor; clippy ve testler hem özelliksiz hem özellikli koşuyor. `crates.yml` `--all-features` ile derlediği için özellik orada da derleniyor (yalnız clippy ve test; hiçbir iş akışı ikili yayımlamıyor). Aynı özellik artık `s1-bridge/test-hooks`'u da açıyor; köprü testinin kasıtlı hataları (`--mutate`) da yalnız bu derlemede var.

## Denenmeyenler

1. **macOS CI**: ücretsiz kuyrukta koşucu yok; macOS yalnız yerel gizli koşuyla gösterildi. Görünen pencerede (öne gelen bir uygulamada) koşu yapılmadı, kural gereği.
2. `window.open` → `link.open` çevirisi ve izin işleyicileri (kamera, mikrofon, konum, bildirim, pano okuma): plan §4.5'te var, v0'ın kapsamı dışında. v0 `window.open`'u yalnız reddediyor.
3. `faustian-file:` belirteçleri, `require-trusted-types-for 'script'`, tür başına izin listesinin `chat.*`, `shell.*`, `viewer.*` kısımları: o türlerin sayfaları yok.
4. Uzun süreli yük: 500/sn sınırına yaklaşan sürekli akış, büyük (1 MiB'a yakın) iletilerin gecikmesi.
5. Linux'ta gerçek masaüstü oturumu, Wayland'de WPE (wsy7bt'nin işi), 1 dışında ölçek.
6. Windows'ta WebView2'nin sabit sürüm dağıtımı; koşucudaki Evergreen sürümü kullanıldı (x64'te Edge 158, arm64'te Edge 159).
7. Hangi çıkış yolunu barındırıcının, hangisini yalnız CSP'nin durdurduğu WebView2 ve WKWebView'da ölçülmedi (Linux'ta inceleme ölçtü). macOS'ta boş `<iframe>`'den ileti (wry'nin `frameInfo.request.URL` için `unwrap()`'ı) denenmedi.
8. Kasıtlı hata koşuları yalnız Linux'ta; Windows ve macOS barındırıcıları aynı ortak kodu (yanıt, köken kuralı, oturum) kullanıyor ama kendi bağlantıları bu yolla sınanmadı.

## Kabul

- [x] UI-S1.6: üç işletim sisteminde gidiş-dönüş testi geçiyor; dışarı gezinme iptal ediliyor
- [x] macOS, Windows ve Linux (X11 + Wayland) üzerinde çalışıyor
- [ ] S1 raporu plan/p0/ altında: bu işin parçası `plan/p0/s1-kopru-v0.md`. Kutunun tamamı d264ax'in; açık bırakıldı.

İlk iki kutu işaretli. **macOS: one local hidden run, no CI, no regression guard** (macOS: tek yerel gizli koşu, CI yok, gerileme koruması yok). Dayanak: Linux beş oturum ve Windows, x64 ve arm64'te CI'da 18/18 (koşular 51717582036 ve 51717581964, 15c8a4b); macOS yalnız yerel gizli koşuda 18/18 (15c8a4b'nin kodu). Ücretsiz macOS koşucusu hiç gelmiyor; birleştirmeden sonra macOS'ta bir bozulmayı hiçbir şey fark etmez. Sınırlar: Linux'ta "Wayland", Wayland oturumunda XWayland üstünden çalışan ada demek (ekransız mutter ve kwin), gerçek masaüstü değil; yerel WPE yolu wsy7bt'nin işi. Üçüncü kutu d264ax'in; bu işin payı `plan/p0/s1-kopru-v0.md`'de.

## Yeniden koşmak için

```
cargo test -p s1-bridge && cargo test -p s1-bridge --features test-hooks
node --test crates/s1-bridge/js/bridge.test.mjs

# Linux (ekransız; yerelde Docker kapsayıcısında, --cap-add SYS_RESOURCE ile)
cargo build --locked --release -p s1-island-linux
MATRIX_MODE=bridge crates/s1-island-linux/ci/matrix.sh target/release/faustian-island-linux out-bridge
# denetimlerin öz sınaması: test-hooks derlemesiyle dört kasıtlı hata
cargo build --locked --release -p s1-island-linux --features test-hooks
crates/s1-island-linux/ci/mutations.sh target/release/faustian-island-linux out-faults

# Windows
cargo build --locked --release -p s1-island-win
target/release/faustian-island-win.exe --bridge-test --exit-after-ms 120000 --out out-bridge/report.json

# macOS: yalnız bu betikle (UPDATE 2: LSUIElement kopyası, open -g -j). Metal Toolchain
# olmayan bir Mac'te runtime-shaders gerekir.
cargo build --locked --release -p s1-island --features runtime-shaders
crates/s1-island/ci/bridge-macos.sh target/release/faustian-island out-mac
MODE=probe crates/s1-island/ci/bridge-macos.sh target/release/faustian-island out-mac-probe
```

CI: `gh workflow run s1-island-linux -R denizgolbas/faustian --ref item/wqeph2` (aynısı `s1-island-win`, `s1-bridge` için).
