# esk68f — UI-S1.2: macOS ada barındırıcısı (WKWebView, özel şema, köprü v0)

Durum: **incelemeye hazır, kabul kutusu açık.** Kod çalışıyor, ölçüm alındı. Kabul ölçütünün
asıl kısmı, ekranda görülen canlı boyutlandırma gecikmesi, "pencere öne çıkmaz" kuralı altında
**ölçülemez**. Nasıl ölçüleceğine dair öneri aşağıda, "Ekranda görülen gecikme nasıl ölçülür"
bölümünde.

## Ne yapıldı

`crates/s1-island` (ikili: `faustian-island`):

- **Ada = GPUI `NativeView` + wry WKWebView.**
  - GPUI 0.3.0'da yerleşik bir `gpui::NativeView` var. Bir `NSView`'ı GPUI içeriğinin altında
    gösteriyor; çerçeveyi, gizlemeyi, sırayı ve ilk yanıtlayıcıyı (focus) kendisi yönetiyor.
  - Bu yalnız macOS'ta var: `NativeView::new` başka platformlarda hata veriyor. Windows ve
    Linux maddeleri (4q2zwf, a155pd) bu yüzden çocuk pencereyi kendileri yerleştiriyor; ikisine
    de haber verildi.
  - WKWebView'ı wry `=0.58.2` kuruyor (özel şema, IPC, gezinme temsilcisi). wry görünümü GPUI'nin
    NSView'ına ekliyor; biz çıkarıp `NativeView::new`'a veriyoruz.
- **Öne çıkma tuzağı.** wry, varsayılan `visible=true, focused=true` ile kurulan web görünümünde
  `NSApplication::activate` çağırıyor; bu, uygulamayı öne getirir. Ada her zaman
  `with_focused(false)` ile kuruluyor. Klavye odağını sonradan GPUI'nin FocusHandle'ı veriyor.
- **Özel şema.**
  - `faustian-island://probe/` adresinden gömülü sayfa sunuluyor (`scheme.rs`).
  - Plan/03-deep §4.5'teki CSP, yalnız yanıt başlığında gidiyor; sayfada meta yok.
  - Bilinmeyen yol, başka tür, sorgu ya da `..` içeren istek 404 alıyor.
- **Gezinme engeli.** Yalnız kendi kökenine izin var. Yeni pencere ve indirme reddediliyor.
  Başka kökenden gelen IPC mesajı düşürülüyor.
- **Köprü v0** (`bridge.rs`): zarf `{v,t,id?,re?,ok?,err?,b?}`.
  - Kontroller: 1 MiB sınırı, `t` deseni, bilinmeyen alan reddi.
  - Akış: `sys.hello` → yanıt + `sys.init` → `sys.ready`; `sys.ping` gidiş-dönüşü.
  - Bilinmeyen istek `unknown_type` yanıtı alıyor.
  - Host → sayfa yönü şimdilik `evaluate_script`; argüman JSON olarak gidiyor, koda ek
    yapılmıyor. `callAsyncJavaScript`'e geçiş UI-S1.6 (wqeph2) işi.
- **Gizli kip ve kare pompası.**
  - S1.1'in gizli kipi kullanılıyor: `WindowingRequest::Headless`, pencere hiç gösterilmiyor,
    varsayılan çıkış süresi 30 sn.
  - Gizli pencere display-link karesi almıyor (ilk denemede 8 sn'de 2 render). Bu yüzden
    sürücü, AppKit'in canlı boyutlandırmada yaptığını elle yapıyor:
    1. `setContentSize:` eşzamanlı çağrılıyor (GPUI'nin `setFrameSize:` geri çağrısı çalışır).
    2. Katmana `setNeedsDisplay` + `displayIfNeeded` gönderiliyor. Bu, GPUI'nin `displayLayer:`
       karesini (`presentsWithTransaction`) hemen çalıştırıyor.
- **Ölçüm** (`lag.rs`, saf ve testli). Her karede iki değer:
  - **yerel gecikme:** WKWebView çerçevesinin, GPUI sahnesindeki ada boyutuna kaç kare sonra
    eşit olduğu;
  - **sayfa gecikmesi:** sayfanın `resize` olayında bildirdiği `innerWidth×innerHeight` değerinin
    host'a varış süresi. Ölçüm, o boyutu ilk çizen kareden başlıyor ve IPC dahil.
- `ci/hidden-macos.sh`: LaunchServices ~20 ms'de bir örnekleniyor. Süreç bir kez bile
  "Foreground" (Dock) uygulaması ya da öndeki uygulama olursa betik başarısız oluyor.

## Ölçüm (sahibin Mac'i, gizli kip, debug derleme, makine çok yüklü, `nice -n 19`)

Ham çıktı: `spikes/esk68f/hidden-run.jsonl`. 120 adımlık süpürme, pompa aralığı 8 ms.

| Ölçü | Sonuç |
|---|---|
| Uygulama türü / öne çıkma | yalnız `UIElement`; hiç Foreground değil, hiç öndeki uygulama değil |
| Ada yeri (pencere koordinatı, sol üst) | `[0, 40, 648, 426]`: 40 px'lik yerel üst çubuğun hemen altında, kalan alanın tamamı |
| CSP başlığı (özel şema, WKWebView) | **uygulanıyor**: satır içi betik çalışmadı (`inline_script_ran: false`) |
| Dışarı gezinme | `https://example.com/` denemesi iptal edildi (`navigations_denied: 1`) |
| Köprü ping (host→sayfa→host), n=30 | p50 **3,3 ms**, p95 13,0 ms, max 15,5 ms |
| Yerel gecikme (WKWebView çerçevesi ↔ GPUI sahnesi), n=47 | p50 / p95 / max **0 kare**, kaçırılan 0 |
| Sayfa `resize` gecikmesi, n=38 | p50 **32,9 ms**, p95 53,5 ms, max 93,4 ms |
| Ölçülen kare aralığı | 33,6 ms (8 ms istendi; yük + debug derleme yetiştiremedi) |
| Sayfanın hiç görmediği boyut | 64 karenin 5'i (birleşen resize olayları) |
| Sayfa `requestAnimationFrame` raporu | **yok**: gizli sayfada (`visibilityState: hidden`) rAF durmuş |

Yorum:
- **Yerel çerçeve 0 kare geride.** GPUI, `NativeView`'ın çerçevesini sahneyi çizdiği karede
  uyguluyor (`apply_layout`, `draw` içinde). `displayLayer:` yolunda bu aynı CATransaction'a düşüyor.
- **Sayfa içeriği yaklaşık 1 ölçülen kare geride** (p50 32,9 ms, ölçülen kare 33,6 ms). Gerçek
  60 Hz'de (16,7 ms) bu ~2 kare, 120 Hz'de ~4 kare eder. Ancak rakam yüklü makinede, debug
  derlemede ve gizli sayfada alındı. Ayrıca IPC ve host'un ana döngü beklemesini de içeriyor.
- **Ekranda görülen gecikme ölçülmedi.** Bu, WebKit'in yeni boyuttaki katmanını ekrana koyduğu
  an. Pencere gösterilmeden ölçülemez. GPUI'nin kendi notu, `NativeView` taşınırken "bir iki kare"
  açıklık kalabileceğini söylüyor; bunu `set_background` ile ada rengine boyuyoruz.

### Release derleme (`nice` yok, yük ortalaması ~49, yani makine hâlâ sakin değil)

Ham çıktı: `hidden-run-release-16.jsonl`, `hidden-run-release-8.jsonl`. 120 adım.

| Ölçü | 16 ms istendi | 8 ms istendi |
|---|---|---|
| Ölçülen kare aralığı | 36,7 ms | 33,3 ms |
| Yerel gecikme | 0 kare (n=61) | 0 kare (n=38) |
| Sayfa `resize`, p50 / p95 / max | 20,9 / 58,2 / 83,5 ms (n=52) | 23,4 / 30,6 / 56,9 ms (n=35) |
| Köprü ping, p50 / p95 | 3,0 / 16,8 ms | 1,8 / 8,6 ms |
| Öne çıkma | hiç | hiç |

Yorum:
- Yük altında pompa istenen hızı tutturamıyor (~34–37 ms/kare). Bu yüzden 16 ve 8 ms
  koşuları aslında aynı hızda geçti.
- Sayfa gecikmesinin p50 değeri **1 ölçülen karenin altında**.
- 60 Hz karşılığı ~1,3 kare (16,7 ms'ye göre), 120 Hz karşılığı ~2,5–3 kare.
- Debug koşusuna göre iyileşme, sayfa içeriğinin yaklaşık bir sonraki ekran karesinde yeni
  boyuta geçtiğini gösteriyor. Kesin sonuç için sakin makine ya da CI gerekiyor (aşağıdaki öneri).

## Kabul ölçütü

- [ ] UI-S1.2: yerel üst çubuğun altında ada; R-mac'te canlı boyutlandırmada gecikme ≤ 1 kare
  - "üst çubuğun altında ada": **sayısal olarak gösterildi** (çerçeve y=40, üst çubuk 40 px).
    Görüntü yok, çünkü gizli kipte GPUI'nin `render_to_image` çıktısı yerel görünümü içermez.
  - "gecikme ≤ 1 kare":
    - yerel çerçeve için **geçti** (0 kare);
    - sayfa içeriği için yüklü, debug, gizli koşulda ~1 ölçülen kare, ama 60/120 Hz'de değil;
    - ekranda görülen gecikme **ölçülmedi**.
  - R-mac artık yok (sahip kararı). Ölçüm, sahibin Mac'inde makine sakinken yapılmalı.

Kutu işaretlenmedi.

## Açık noktalar

1. **Sakin makinede yeniden ölçmek.** Release koşuları yapıldı (yukarıda), ama yük ortalaması
   ~49 iken. Pompa 8/16 ms'yi tutturamadı.
2. **Ekranda görülen gecikme.** Bu kuralla ölçülemez; öneri aşağıda.
3. **Gizli sayfada rAF durmuş.** Sayfa tarafı "çizildi" anı ancak görünür pencerede alınabilir.
4. **Ekran görüntüsü.** GPUI karesi + `WKWebView takeSnapshot` birleşimi yazılmadı.
5. **Köprü.** `callAsyncJavaScript` + argüman, ana çerçeve denetimi (wry'nin IPC'si
   `isMainFrame`'e bakmıyor; CSP `frame-src 'none'` şimdilik bunu kapatıyor) ve tam şema
   UI-S1.6'da (wqeph2).
6. **CI.** `crates.yml` bu crate'i üç işletim sisteminde derleyip test ediyor. macOS dışında ikili
   yalnız `unsupported` yazıyor. Sonuçlar PR #126'da.
7. **Yerelde Metal Toolchain yok.** Testler `--features runtime-shaders` ile koşuldu.
   CI `--all-features` kullanıyor.

## Ekranda görülen gecikme nasıl ölçülür

Neden şimdi ölçülemiyor:
- Ölçülecek şey, WebKit'in yeni boyuttaki katmanının ekrana GPUI karesiyle aynı anda konup
  konmadığı. Bu yalnız pencere bileşiklendiğinde (compositor) olur.
- Gizli pencere bileşiklenmez. Sayfa `visibilityState: hidden` görür, rAF durur.
- Sahibin Mac'inde görünür pencere açmak kurala aykırı. Kural yalnız öne gelmeyi değil,
  sahibin önüne çıkmayı da yasaklıyor.

Öneri, sırayla:

1. **CI'da, GitHub'ın macOS koşucusunda görünür pencere (önerilen).**
   - Koşucunun kendi grafik oturumu var ve sahibin ekranı değil, kural orada geçerli değil.
   - Yeni bir `--visible-capture` kipi:
     - pencereyi gösterir;
     - sürücü canlı boyutlandırmayı aynı kare pompasıyla yapar;
     - ScreenCaptureKit ile **yalnız bu pencere** kaydedilir
       (`SCContentFilter(desktopIndependentWindow:)`, kare başına zaman damgası).
   - Her kayıt karesinde iki kenar bulunur: GPUI'nin çizdiği ada zemini (`#f4efe6`) ve sayfanın
     4 px'lik kırmızı (`#c8553d`) çerçevesi. İkisi arasındaki fark, ekrandaki gecikmeyi kare
     cinsinden verir.
   - Risk: koşucuda ekran kaydı izni (TCC) verilmemiş olabilir. Bu da ilk denemede görülür.
   - Koşucu sanal ekranlı ve yüklü olduğundan rakam "üst sınır" sayılır.
2. **Yedek: sahibin bilerek başlattığı kısa koşu.**
   - Sahip, uygun bir anda kendisi `faustian-island --visible-capture` komutunu çalıştırır
     (~5 sn, kendiliğinden kapanır).
   - Kayıt yine yalnız bu pencereden alınır. R-mac yerine sahip kararındaki "sahibin Mac'inde
     tek koşu" ilkesine uyar.
   - Ajan bunu kendiliğinden başlatmaz.
3. **Denenebilir ama güvenilmez: arkada duran pencere.**
   - Pencere, etkinleştirmeden en arkaya konur (`orderBack:`, LSUIElement) ve ScreenCaptureKit
     örtülü pencereyi de kaydeder.
   - Ancak örtülen pencerede WebKit görünürlüğü "gizli" sayar ve çizimi kısabilir. Ölçüm
     gerçek durumu yansıtmayabilir.

Bu, ayrı bir madde olarak açılmalı (S1 raporu d264ax'e bağlı). Bu madde kapsamında
yazılmadı.

## Yerelde koşulanlar

- `cargo fmt --all --check`: geçti.
- `cargo clippy -p s1-island --all-targets --features runtime-shaders -- -D warnings`: geçti.
- `cargo test -p s1-island --features runtime-shaders`: 16/16 geçti.
- `crates/s1-island/ci/hidden-macos.sh target/debug/faustian-island <out> --steps 120 --pings 30 --period-ms 8`:
  geçti (hiç öne çıkmadı).
