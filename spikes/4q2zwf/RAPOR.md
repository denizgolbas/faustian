# UI-S1.3 raporu: Windows ada barındırıcısı (WebView2)

Madde: 4q2zwf (üst: 63sd4d, Deneme S1). Kod: `crates/s1-island-win`, CI: `.github/workflows/s1-island-win.yml`.

## Soru

Sabitlenmiş GPUI (0.3.0) penceresinde, yerel üst çubuğun altında bir WebView2 adası %100/%150/%200 ölçekte doğru yere oturuyor mu ve canlı boyut değiştirmede pencerenin en çok 2 kare gerisinde mi kalıyor?

## Kısa yanıt

**Henüz ölçülmedi.** Kod ve ölçüm düzeneği yazıldı, ama Windows'ta bir kez bile çalıştırılmadı:

- Yerelde Windows makinesi yok.
- İş yazılırken Actions kapalıydı (eski özel depo, faturalama). v3 sonradan `denizgolbas/faustian` deposunun `v3` dalına taşındı; orada Actions ücretsiz koşuyor. Bu PR'ın `s1-island-win` koşusu ilk gerçek Windows denemesi olacak. Sonuçları bu rapora **işlenmedi**: v3, sahip kararıyla beta.22 çıkana kadar durduruldu ve iş burada bırakıldı.

Yani kabul ölçütünün iki yarısı da (ölçekler ve gecikme) **bekliyor**. Aşağıdaki "Bekleyen ölçümler" bölümü tam komutları ve CI çıktısında nereye bakılacağını verir.

Doğrulananlar yalnız şunlar:

| Denetim | Nerede | Sonuç |
|---|---|---|
| Birim testleri (geometri, gecikme defteri, mesajlar, bayraklar) | bu Mac | 20 test geçti |
| `cargo clippy -p s1-island-win --all-targets -- -D warnings`, hedef `x86_64-pc-windows-msvc` ve `aarch64-pc-windows-msvc` (Windows kodunun tür denetimi) | bu Mac, çapraz | ikisi de temiz |
| Aynı clippy, macOS (yerel) ve `x86_64-unknown-linux-gnu` hedefi | bu Mac | temiz |
| `cargo fmt --all --check` | bu Mac | temiz |
| `cargo deny --locked check licenses bans sources advisories` | bu Mac | dördü de geçti |
| Ada sayfası başsız Chrome'da, `--force-device-scale-factor` 1 / 1,5 / 2 | bu Mac | `ready`, `size`, `pong` geliyor; boyut tam aygıt pikseli (963 CSS px → 963 / 1445 / 1926) |

Çapraz clippy Windows kodunun tür denetiminden geçtiğini gösterir; bağlandığını ya da çalıştığını göstermez. Chrome denemesi yalnız sayfanın betiğini sınar; WebView2'yi, çocuk pencereyi ve GPUI'yi sınamaz.

Çapraz clippy için not: GPUI'nin derleme betiği Windows hedefinde bildirimi gömmek için `llvm-rc` arar ve bu Mac'te yok. Yalnız bu denetim için `PATH`'e boş çıktı dosyası üreten bir vekil `llvm-rc` kondu ve `CC_<hedef>=clang` verildi. clippy bağlama yapmadığı için sonuç etkilenmez; bu vekil depoda yok ve gerçek derlemede kullanılamaz.

## Ne yapıldı

`faustian-island-win`: 640×400 GPUI penceresi, üstte 40 px yerel çubuk, altında adanın yuvası. Yuvaya bir WebView2 çocuk penceresi oturur.

- **Barındırıcı** (`src/host.rs`): plan/03 §4.2'nin dediği gibi **wry 0.58.2** üstünde.
  - `build_as_child` ile GPUI penceresinin HWND'sine çocuk pencere.
  - InPrivate profil (`with_incognito`), kullanıcı veri klasörü geçici dizinde.
  - Oluşturulurken klavye odağını almaz (`with_focused(false)`).
  - Sayfa `island://localhost/index.html` adresinden, bellekten sunulur; CSP başlığı var; ada kökeni dışına gezinme iptal edilir ve sayılır.
  - Sayfa → uygulama: `window.ipc.postMessage`. Uygulama → sayfa: `evaluate_script` ile `window.__island.recv(...)`.
- **GPUI tarafı** (`src/app.rs`): yuva bir `canvas` öğesi. Her çizilen karede yuvanın dikdörtgenini alır, aygıt pikseline çevirir ve **yalnız değiştiyse** `set_bounds` çağırır (kare başına en çok bir çağrı).
- **Saf mantık** (`src/lib.rs`): her işletim sisteminde derlenir ve test edilir. Windows dışında ikili yalnız "Windows'ta çalışır" deyip 2 ile çıkar; böylece `crates` iş akışı üç sistemde de geçer.
- **Koşu** gözetimsizdir: pencere odak almaz (`--focus` verilmedikçe), her koşuda çıkış sayacı kuruludur (varsayılan 60 sn).

Koşunun adımları, her biri stdout'a tek satır JSON yazar:

1. `host_created`: ada oluşturma süresi.
2. `ready`: sayfa hazır; adres, güvenli bağlam mı, WebView2 sürümü.
3. `scale`: ölçek denetimi (aşağıda).
4. `ping`: 20 kez uygulama → sayfa → uygulama gidiş-dönüş süresi.
5. `holding`: dışarıdan ekran görüntüsü alınsın diye bekleme (`--hold-ms`).
6. `resize`: canlı boyut değiştirme ve gecikme (aşağıda).
7. `summary`: hepsi bir arada, `ok` ve `problems`. Çıkış kodu: 0 geçti, 1 bir denetim kaldı, 3 zaman aşımı.

## Ölçüm yöntemi

### Ölçek denetimi

Canlı pencereden dört şey okunur ve karşılaştırılır:

- GPUI'nin ölçek katsayısı, `--expect-scale` ile verilen değere eşit mi (CI ölçeği gerçekten değiştirebildi mi).
- Sayfanın `devicePixelRatio` değeri GPUI'nin ölçeğine eşit mi.
- Çocuk pencerenin Windows'tan okunan dikdörtgeni, istenen dikdörtgenle aynı mı (piksel piksel).
- Sayfanın bildirdiği görüş alanı (aygıt pikseli, `devicePixelContentBoxSize`) istenen boyuta eşit mi.

Mantıksal → aygıt pikseli çevirisinde boyut değil **kenarlar** yuvarlanır. Böylece %125 ve %150'de üst çubukla ada arasında 1 piksellik boşluk ya da bindirme olmaz (test: `touching_rects_still_touch_at_fractional_scales`).

### Gecikme

- Sürücü, pencereyi kare başına bir adım büyütüp küçültür: 240 adım, adım 12×8 mantıksal px, üçgen dalga 640×400 ↔ 1000×640.
- Uygulama her `set_bounds` çağrısını, o boyutu çizen GPUI karesinin numarasıyla kaydeder.
- Sayfa her yerleşimden sonra görüş alanını bildirir (`ResizeObserver`; bu geri çağrı zaten o boyutu çizecek karenin içinde çalışır).
- Gecikme = bildirim geldiğinde çizilmiş GPUI kare sayısı − isteğin kare numarası. p50, p95, en yüksek; ayrıca ms olarak.
- Motor ara boyutları atlarsa (birleştirirse) atlananlar sayılır, zamanlanmaz.
- Kapı: en yüksek gecikme ≤ 2 kare, en az bir örnek var, son boyut ulaştı.

**Bu ölçümün sınırı:** sayı, sayfanın yeni boyutu *yerleştirdiği* anı ölçer, ekrana *çıktığı* anı değil. WebView2'nin GPU sürecindeki birleştirme ve sunum gecikmesi içinde değildir; buna karşılık mesajın geri dönüş süresi içindedir (`ping` adımı bunun büyüklüğünü verir). Gerçek görsel gecikme için ekranı yüksek hızda kaydetmek gerekir; bu deneme onu yapmıyor. Çocuk pencerenin *çerçevesi* ise hiç geride kalmaz: `SetWindowPos` eşzamanlıdır, geride kalabilen yalnız içeriktir.

## Bekleyen ölçümler

Hiçbiri bu rapora işlenmedi. `s1-island-win` iş akışı hepsini kendisi yapar (`windows-2025` x64 ve `windows-11-arm`): PR'da ve `v3`'e itişte koşar. Sonuçlar koşunun özet sayfasında ve `s1-island-win-<hedef>` artifact'ında (`out/`). Elle tetikleme, iş akışı `v3`'e girdikten sonra: `gh workflow run s1-island-win.yml -R denizgolbas/faustian --ref v3`.

Bir Windows 11 makinesinde elle (PowerShell 7, depo kökünde):

```powershell
cargo clippy --locked -p s1-island-win --all-targets -- -D warnings
cargo test --locked -p s1-island-win
cargo build --locked --release -p s1-island-win

# Üç ölçeğin hepsi: ölçeği ayarlar, uygulamayı koşar, JSON ve ekran görüntüsü toplar.
crates\s1-island-win\ci\measure.ps1 -Exe target\release\faustian-island-win.exe -Out out

# Tek ölçek, elle (ölçek: Ayarlar > Sistem > Ekran > Ölçek, ya da set-scale.ps1):
crates\s1-island-win\ci\set-scale.ps1 -Percent 150
target\release\faustian-island-win.exe --expect-scale 1.5 --out out\summary-150.json
crates\s1-island-win\ci\set-scale.ps1 -Percent 0      # önerilen ölçeğe dön
```

| # | Ölçüm | Nereden okunur | Geçme koşulu | Durum |
|---|---|---|---|---|
| 1 | Windows'ta derleme, clippy, test (x64 ve arm64) | iş akışının ilk üç adımı | hatasız | bekliyor |
| 2 | Ada açılıyor, sayfa `ready` gönderiyor | `out/scale-100/run.jsonl`, `ready` satırı | `secure: true`, adres `https://island.localhost/…` | bekliyor |
| 3 | %100 ölçek | `out/scale-100/summary.json` → `scale`, `problems` | `problems` boş | bekliyor |
| 4 | %150 ölçek | `out/scale-150/summary.json` | `problems` boş | bekliyor |
| 5 | %200 ölçek | `out/scale-200/summary.json` | `problems` boş | bekliyor |
| 6 | Gecikme, her ölçekte | `summary.json` → `resize.lag` (`frames_p50/p95/max`, `ms_*`, `coalesced`) | `frames_max ≤ 2`, `never_acked = 0` | bekliyor |
| 7 | Mesaj gidiş-dönüşü | `summary.json` → `ping` | yalnız sayı (kapısı yok) | bekliyor |
| 8 | Ada oluşturma ve hazır olma süresi | `create_ms`, `ready_ms_since_start` | yalnız sayı | bekliyor |
| 9 | Göz denetimi: ada çubuğun altında, keskin | `out/scale-*/screen.png` | 1 piksellik dama deseni bulanık değil | bekliyor |

Koşucuda bir ölçek ayarlanamazsa `out/result.json` içinde `missing` altında görünür ve iş akışı uyarı basar; o ölçek **ölçülmemiş** sayılır, geçmiş sayılmaz.

Referans makine (R-win) alınmayacağı için (plan/13, 2026-12-24) "R-win'de" sayısı yerine ücretsiz CI koşucusunun sayısı gelecek. Koşucu bir sanal makinedir, ekran kartı yazılımsal olabilir; S1.1'de aynı koşucularda koşudan koşuya ×1,8–×3,3 oynama görüldü. Gecikme sayısı tek koşudan okunmamalı.

## Bulgular (kaynak okumasından; çalıştırılarak doğrulanmadı)

1. **GPUI'nin çizimi çocuk pencerenin altında kalır.** `gpui_renderer_d3d11` DirectComposition hedefini `CreateTargetForHwnd(hwnd, false)` ile kurar; `false`, görsel ağacın çocuk pencerelerin *arkasında* olduğu demek. Yani WebView2 çocuk penceresi ek iş olmadan GPUI'nin üstünde görünür. Tersi de doğru: GPUI adanın üstüne bir şey çizemez. Adanın üstüne açılan yerel pencere için "dondurma" (S1.9, 8vqsp0) Windows'ta bu yüzden gerekli.
2. **Ada, GPUI durumu ödünç alınmışken oluşturulamaz.** wry ortamı ve denetleyiciyi beklerken mesaj döngüsünü kendisi döndürür (`webview2_com::wait_with_pump`). O sırada GPUI'nin pencere yordamı ve ön plan görevleri yeniden girer; `AsyncApp::update` ise `borrow_mut` kullanır ve çift ödünçte panikler. Çözüm: ada bir ön plan görevinde, iki `update` çağrısının *arasında* oluşturulur (HWND önce alınır). `window.update(...)` içinde oluşturmak bu yüzden yanlıştır. Kalıcı `fa-islands` için kural bu.
3. **wry'nin özel şeması plandaki şey değil.** Plan `CoreWebView2CustomSchemeRegistration` diyor. wry Windows'ta özel şemayı `https://<şema>.localhost/` adresine çevirir ve `WebResourceRequested` süzgeciyle sunar. Sayfa güvenli bağlamda açılır, ama köken `island://` değil `https://island.localhost` olur. Köprü v0 (wqeph2) şunu seçmeli: bunu kabul etmek, ya da `with_environment` ile kendi ortamını verip şemayı kendisi kaydetmek.
4. **Uygulama → sayfa yolu `PostWebMessageAsJson` değil.** wry onu sarmaz; bu deneme `evaluate_script` kullanıyor (dize kurarak). Plandaki yol için `WebViewExtWindows::webview()` ile `ICoreWebView2`'ye inmek gerekir (wqeph2).
5. **wry `os-webview` özelliği Windows'ta gereksiz.** Yalnız Linux GTK/WebKit yığınını ve `webview_version()` işlevini getirir; o yığınla birlikte lisans izin listesinde olmayan `target-lexicon` (Apache-2.0 WITH LLVM-exception) gelir ve `cargo deny` kalır. Bu crate wry'yi özelliksiz alıyor; WebView2 sürümü sayfanın kullanıcı aracısından okunuyor. Linux ada işi (a155pd) wry'yi `os-webview` ile alırsa aynı lisans sorusuna çarpar.
6. **DPI:** GPUI'nin Windows bildirimi PerMonitorV2; `window.scale_factor()` monitörün DPI'sinden gelir. wry'nin `set_bounds`'u fiziksel piksel verilirse kendi çevirisini yapmaz; bu deneme hep fiziksel verir.
7. **`Window::resize` Windows'ta eşzamansız** (ön plan görevine atılmış `SetWindowPos`), bu yüzden `render` içinden çağırmak güvenli; sürücü buna dayanıyor.

## Bilinen açıklar

- **Hiçbir şey Windows'ta çalıştırılmadı.** İlk CI koşusunda hata çıkması beklenir (kırmızı bir ilk koşu şaşırtıcı olmaz); özellikle:
  - `ci/set-scale.ps1`: `SPI_SETLOGICALDPIOVERRIDE` belgelenmemiş bir çağrı. Betik adım sayısına güvenmez, her denemeden sonra gerçek DPI'yi okur; yine de koşucuda hiç çalışmayabilir.
  - Koşucunun ekranı küçükse Windows %200'ü sunmaz. `measure.ps1` önce çözünürlüğü yükseltmeyi dener (`Set-DisplayResolution`; `windows-11-arm`'da bu komut olmayabilir).
  - Pencere görünür ama odaksız açılıyor; WebView2 odaksız pencerede `ResizeObserver`'ı kısarsa gecikme sayıları şişer. O durumda `--focus` ile yeniden ölçmek gerekir.
- Karışık DPI (pencereyi farklı ölçekli iki monitör arasında taşımak) ölçülmüyor: CI'da tek ekran var. Kod ölçek değişince dikdörtgeni yeniden hesaplar, ama bu denenmedi.
- CSP `'unsafe-inline'` içeriyor (sayfa tek dosya). Sıkı CSP, köprü zarfı ve `hello/init/ready` S1.6'nın işi (wqeph2).
- Odak devri, ayrılmış kısayollar (`AcceleratorKeyPressed`), IME, pano, dondurma, anlık görüntü, çökme olayı ve bellek düzeyi bu maddede yok: S1.7–S1.9 ve S3.
- `Cargo.lock`: bu dal 47 paket ekliyor (wry, webview2-com ve bağımlılıkları). macOS ada işi (esk68f, PR #126) de wry ekliyor; ikisi birleşirken `Cargo.lock` çakışır, `cargo metadata` ile yeniden üretilmeli.
- Geçici kullanıcı veri klasörü (`%TEMP%\faustian-s1-island-win-<pid>`) çıkışta silinmeye çalışılır; tarayıcı süreçleri dosyaları tutuyorsa kalır.

## Kabul ölçütü

- [ ] UI-S1.3: %100/%150/%200 DPI'da çalışır; R-win'de gecikme ≤ 2 kare. **Ölçülmedi** (yukarıdaki tablo, satır 3–6).
