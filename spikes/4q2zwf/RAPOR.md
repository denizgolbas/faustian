# UI-S1.3 raporu: Windows ada barındırıcısı (WebView2)

Madde: 4q2zwf (üst: 63sd4d, Deneme S1). Kod: `crates/s1-island-win`, CI: `.github/workflows/s1-island-win.yml`.

## Soru

Sabitlenmiş GPUI (0.3.0) penceresinde, yerel üst çubuğun altında bir WebView2 adası %100/%150/%200 ölçekte doğru yere oturuyor mu ve canlı boyut değiştirmede pencerenin en çok 2 kare gerisinde mi kalıyor?

## Kısa yanıt

- **Ölçek: evet.** %100, %150 ve %200'de ada yuvasına piksel piksel oturuyor; x64 ve arm64'te aynı.
- **Gecikme: p95'te evet, tekil en yüksek değerde her zaman değil.** Medyan 0,4–0,7 kare, p95 1,4–1,7 kare. En yüksek değer sekiz koşunun altısında 2 karenin altında; ikisinde üstünde (2,1 ve 5,7 kare).
- **Yan bulgu: %175'te sayfa 2 piksel uzun.** Çocuk pencere doğru yerde, ama WebView2 görüş alanını 1 CSS pikseli fazla veriyor (aşağıda "Bulgular 1").

Sayılar GitHub'ın ücretsiz Windows koşucularından, tek koşudan. Koşucu bir sanal makine; referans makine (R-win) alınmadığı için (plan/13, 2026-12-24) "R-win'de" sayısı yok. Ölçülen şey sayfanın yeni boyutu *yerleştirdiği* an; ekrana çıktığı an değil (aşağıda "Ölçüm yöntemi").

Kabul kutusunu işaretlemedim: "≤ 2 kare"nin p95 mi en yüksek değer mi olduğu ölçütte yazmıyor ve sayı bir sanal makineden. Karar gözden geçirenin.

## Ne yapıldı

`faustian-island-win`: 640×400 GPUI penceresi, üstte 40 px yerel çubuk, altında adanın yuvası. Yuvaya bir WebView2 çocuk penceresi oturur.

- **Barındırıcı** (`src/host.rs`): plan/03 §4.2'nin dediği gibi **wry 0.58.2** üstünde.
  - `build_as_child` ile GPUI penceresinin HWND'sine çocuk pencere.
  - InPrivate profil (`with_incognito`), kullanıcı veri klasörü geçici dizinde.
  - Oluşturulurken klavye odağını almaz (`with_focused(false)`).
  - Sayfa `island://localhost/index.html` adresinden, bellekten sunulur; CSP başlığı var; ada kökeni dışına gezinme iptal edilir ve sayılır.
  - Sayfa → uygulama: `window.ipc.postMessage`. Uygulama → sayfa: `evaluate_script` ile `window.__island.recv(...)`.
- **GPUI tarafı** (`src/app.rs`): yuva bir `canvas` öğesi. Her çizimde yuvanın dikdörtgenini alır, aygıt pikseline çevirir ve **yalnız değiştiyse** `set_bounds` çağırır.
- **Saf mantık** (`src/lib.rs`): her işletim sisteminde derlenir ve test edilir (21 test). Windows dışında ikili yalnız "Windows'ta çalışır" deyip 2 ile çıkar; böylece `crates` iş akışı üç sistemde de geçer.
- **Koşu** gözetimsizdir: pencere odak almaz (`--focus` verilmedikçe), her koşuda çıkış sayacı kuruludur (varsayılan 60 sn).
- **CI** (`ci/measure.ps1`, `ci/set-scale.ps1`): koşucunun ekranını en yüksek kipine alır (1024×768 → 1600×1200), ölçeği sırayla %100/%150/%175/%200 yapar, her birinde uygulamayı koşar, JSON ve ekran görüntüsü toplar.

Koşunun adımları, her biri stdout'a tek satır JSON yazar: `host_created`, `ready`, `scale`, `ping`, `holding` (ekran görüntüsü için bekleme), `resize`, `summary`. Çıkış kodu: 0 geçti, 1 bir denetim kaldı, 3 zaman aşımı.

## Ölçüm yöntemi

### Ölçek denetimi

Canlı pencereden okunur ve karşılaştırılır:

- GPUI'nin ölçek katsayısı, `--expect-scale` ile verilene eşit mi (CI ölçeği gerçekten değiştirdi mi).
- Sayfanın `devicePixelRatio` değeri GPUI'nin ölçeğine eşit mi.
- Çocuk pencerenin Windows'tan okunan dikdörtgeni, istenen dikdörtgenle aynı mı (piksel piksel).
- Sayfanın bildirdiği görüş alanı (aygıt pikseli, `devicePixelContentBoxSize`) istenen boyuta eşit mi.

Mantıksal → aygıt pikseli çevirisinde boyut değil **kenarlar** yuvarlanır; böylece kesirli ölçeklerde üst çubukla ada arasında boşluk ya da bindirme olmaz.

### Gecikme

- Sürücü pencereyi **ekran karesi başına bir adım** büyütüp küçültür: 240 adım, adım 4×4 mantıksal px, üçgen dalga 640×400 ↔ 760×520. En büyük pencere %200'de de 1600×1200 ekrana sığar.
- Uygulama her `set_bounds` çağrısının zamanını kaydeder. Sayfa her yerleşimden sonra görüş alanını bildirir (`ResizeObserver`).
- Gecikme = bildirimin geldiği an − isteğin anı. Kare cinsinden: bu süre ÷ ekranın yenileme süresi (Windows'un bildirdiği, burada 15,625 ms = 64 Hz).
- Motor ara boyutları atlarsa atlananlar sayılır, zamanlanmaz.
- Kapı: p95 ≤ 2 kare, en az bir örnek var, son boyut ulaştı. plan/09 bütçeleri p95 ile verdiği için p95 seçildi; en yüksek değer de raporlanır (`gate_max`).
- CI'da gecikme kapısı işi düşürmez, uyarı basar: paylaşılan bir sanal makinede zamanlama oynar. Yanlış ölçek ya da çalışmayan ada işi düşürür. `--strict-lag` kapıyı çıkış koduna bağlar.

**Neden GPUI çizimleri kare sayılmıyor:** ilk koşuda öyle saymıştım. Koşucuda GPUI saniyede ~357 kez çizdi (ekran 64 Hz), sürücü de her çizimde adım attı; "5–7 kare" çıktı, oysa süre 18–25 ms'ydi. Çizim sayısı artık yalnız bilgi olarak duruyor (`draws_*`).

**Bu ölçümün sınırı:** sayı, sayfanın yeni boyutu *yerleştirdiği* anı ölçer, ekrana *çıktığı* anı değil. WebView2'nin GPU sürecindeki birleştirme ve sunum gecikmesi içinde değildir; buna karşılık mesajın geri dönüş süresi içindedir (aşağıdaki "ping" sütunu: 1 ms'nin altında). Gerçek görsel gecikme için ekranı yüksek hızda kaydetmek gerekir; bu deneme onu yapmıyor. Çocuk pencerenin *çerçevesi* geride kalmaz: `SetWindowPos` eşzamanlıdır.

## Ölçümler

CI koşusu 51638635165 (commit `7565f60`), release derleme, WebView2 158, ekran 1600×1200, kare 15,625 ms. Her satır tek koşu, 240 örnek. Ham JSON: `spikes/4q2zwf/sonuclar/`. Ekran görüntüleri: `spikes/4q2zwf/goruntuler/`.

### x86_64-pc-windows-msvc (windows-2025)

| Ölçek | İstenen dikdörtgen (aygıt px) | Çocuk pencere | Sayfa görüş alanı | Ölçek denetimi | Gecikme p50 / p95 / en yüksek (kare) | Aynısı (ms) | Ping p50 / p95 (ms) |
|---|---|---|---|---|---|---|---|
| %100 | 0, 40, 640×360 | aynı | 640×360 | geçti | 0,65 / 1,62 / **5,74** | 10,1 / 25,3 / 89,7 | 0,38 / 0,78 |
| %150 | 0, 60, 960×540 | aynı | 960×540 | geçti | 0,65 / 1,68 / 1,96 | 10,2 / 26,2 / 30,6 | 0,36 / 0,69 |
| %175 | 0, 70, 1120×630 | aynı | 1120×**632** | **kaldı** | 0,73 / 1,50 / **2,14** | 11,5 / 23,5 / 33,5 | 0,46 / 2,00 |
| %200 | 0, 80, 1280×720 | aynı | 1280×720 | geçti | 0,70 / 1,56 / 1,79 | 11,0 / 24,3 / 27,9 | 0,51 / 1,05 |

### aarch64-pc-windows-msvc (windows-11-arm)

| Ölçek | İstenen dikdörtgen (aygıt px) | Çocuk pencere | Sayfa görüş alanı | Ölçek denetimi | Gecikme p50 / p95 / en yüksek (kare) | Aynısı (ms) | Ping p50 / p95 (ms) |
|---|---|---|---|---|---|---|---|
| %100 | 0, 40, 640×360 | aynı | 640×360 | geçti | 0,67 / 1,64 / 1,75 | 10,5 / 25,6 / 27,3 | 0,63 / 0,81 |
| %150 | 0, 60, 960×540 | aynı | 960×540 | geçti | 0,64 / 1,64 / 1,68 | 10,1 / 25,6 / 26,2 | 0,67 / 0,82 |
| %175 | 0, 70, 1120×630 | aynı | 1120×**632** | **kaldı** | 0,56 / 1,61 / 1,90 | 8,8 / 25,2 / 29,7 | 0,66 / 0,80 |
| %200 | 0, 80, 1280×720 | aynı | 1280×720 | geçti | 0,41 / 1,44 / 1,79 | 6,4 / 22,5 / 28,0 | 0,67 / 1,92 |

Okuma:

- Kapı (p95 ≤ 2 kare) sekiz koşunun sekizinde geçti. Sıkı okuma (en yüksek ≤ 2 kare) altısında geçti; x64 %100'de tek bir örnek 89,7 ms sürdü (240 örnekte bir), x64 %175'te en yüksek 33,5 ms.
- p95 her koşuda 22–26 ms. Bu, 1,5 kareye yakın sabit bir tavan gibi duruyor; nedenini ayırmadım (WebView2'nin kendi kare saati olabilir).
- Hiçbir koşuda atlanan boyut yok denecek kadar az (bir koşuda 1), hiçbirinde ulaşmayan boyut yok.

### Açılış

| | x64 | arm64 |
|---|---|---|
| Ada oluşturma, makinedeki ilk WebView2 açılışı | 9834 ms | 906 ms |
| Ada oluşturma, sonraki açılışlar | 337–936 ms | 376–807 ms |
| Oluşturmadan sayfanın `ready` demesine | 44–179 ms | 63–453 ms |

x64'te ilk açılış ~10 sn sürdü (ikinci CI koşusunda 9,4 sn, ilkinde 5,9 sn): WebView2 çalışma zamanının makinedeki ilk başlatılışı. Sonraki açılışlar 1 sn'nin altında. Bu S3'ün ve açılış bütçesinin konusu; burada yalnız not.

### Önceki koşular

- **51627110194** (ilk koşu): ada ilk denemede çalıştı. %100 ve %150 (x64) geçti. Ekran x64'te 1920×1080 kaldı (%200 yok), arm64'te 1024×768 (yalnız %100). Gecikme "kare" sayısı yanlıştı (yukarıda).
- **51633898908**: dört ölçek iki koşucuda koştu. %175 ve %200'de pencere 1600×1200 ekrana sığmadı, boyut değiştirmenin bir kısmı kırpıldı; o iki ölçeğin gecikme sayıları geçersiz. Dalga bunun üzerine küçültüldü.

### Yerelde (bu Mac) doğrulananlar

| Denetim | Sonuç |
|---|---|
| Birim testleri | 21 test geçti |
| `cargo clippy --all-targets -D warnings`, hedef `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`, macOS, `x86_64-unknown-linux-gnu` | temiz |
| `cargo fmt --all --check` | temiz |
| `cargo deny --locked check licenses bans sources advisories` | dördü de geçti |
| Ada sayfası başsız Chrome'da, ölçek 1 / 1,5 / 2 | mesajlar geliyor, boyut tam aygıt pikseli |

Çapraz clippy için not: GPUI'nin derleme betiği Windows hedefinde `llvm-rc` arar ve bu Mac'te yok. Yalnız o denetim için `PATH`'e boş çıktı üreten bir vekil kondu; depoda yok, gerçek derlemede kullanılamaz. Asıl derleme ve clippy CI'da Windows'ta koşuyor.

## Yeniden koşmak

CI: `s1-island-win` iş akışı PR'da ve `v3`'e itişte koşar. Elle: `gh workflow run s1-island-win.yml -R denizgolbas/faustian --ref v3`.

Bir Windows 11 makinesinde (PowerShell 7, depo kökünde):

```powershell
cargo build --locked --release -p s1-island-win

# Hepsi: ekran kipini ve ölçeği ayarlar, uygulamayı koşar, JSON ve ekran görüntüsü toplar.
crates\s1-island-win\ci\measure.ps1 -Exe target\release\faustian-island-win.exe -Out out

# Tek ölçek, elle:
crates\s1-island-win\ci\set-scale.ps1 -Percent 150
target\release\faustian-island-win.exe --expect-scale 1.5 --strict-lag --out out\summary-150.json
crates\s1-island-win\ci\set-scale.ps1 -Percent 0      # önerilen ölçeğe dön
```

`measure.ps1` ekran çözünürlüğünü değiştirir ve geri almaz; kendi masaüstünde koşan biri bunu bilmeli.

## Bulgular

1. **%175'te sayfa görüş alanı 1 CSS pikseli fazla (ölçüldü, iki mimaride).** Çocuk pencere 1120×630 aygıt pikseli, yani 640×360 CSS pikseli olmalı. Sayfa `innerHeight` = 361 görüyor ve 632 aygıt pikseli çiziyor; alttaki 2 piksel kırpılır. Genişlik doğru. %150'de olmuyor. Nedenini bulmadım: çocuk pencerenin dikdörtgeni doğru, yani fark WebView2'nin içinde. %125 ve %225 ölçülmedi. Kalıcı barındırıcıda alt kenara yapışan öğeler (yazma kutusu) için önemli; S1 raporu (d264ax) ve S3 buna bakmalı.
2. **GPUI'nin çizimi çocuk pencerenin altında kalır (kaynaktan okundu, ekran görüntüsüyle uyumlu).** `gpui_renderer_d3d11` DirectComposition hedefini `CreateTargetForHwnd(hwnd, false)` ile kurar; çocuk pencere ek iş olmadan GPUI'nin üstünde görünür. Tersi de doğru: GPUI adanın üstüne çizemez. Dondurma (S1.9, 8vqsp0) Windows'ta bu yüzden gerekli.
3. **Ada, GPUI durumu ödünç alınmışken oluşturulmamalı (kaynaktan okundu).** wry, WebView2'yi beklerken mesaj döngüsünü kendisi döndürür (`wait_with_pump`). O sırada GPUI yeniden girer; `AsyncApp::update` `borrow_mut` kullanır ve çift ödünçte panikler. Bu deneme adayı bir ön plan görevinde, iki `update` çağrısının arasında oluşturuyor ve CI'da 19 açılışta panik görülmedi. `window.update(...)` içinde oluşturmayı denemedim.
4. **wry'nin özel şeması plandaki şey değil (ölçüldü).** Plan `CoreWebView2CustomSchemeRegistration` diyor. Sayfanın adresi `https://island.localhost/index.html` çıktı, güvenli bağlam. Köprü v0 (wqeph2) şunu seçmeli: bunu kabul etmek, ya da `with_environment` ile kendi ortamını verip şemayı kendisi kaydetmek.
5. **Uygulama → sayfa yolu `PostWebMessageAsJson` değil.** wry onu sarmaz; bu deneme `evaluate_script` kullanıyor. Gidiş-dönüş yine de medyan 0,4–0,7 ms. Plandaki yol için `WebViewExtWindows::webview()` ile `ICoreWebView2`'ye inmek gerekir (wqeph2).
6. **wry `os-webview` özelliği Windows'ta gereksiz.** Linux GTK yığınını ve onunla lisans izin listesinde olmayan `target-lexicon`'u (Apache-2.0 WITH LLVM-exception) getirir; `cargo deny` kalır. Bu crate wry'yi özelliksiz alıyor.
7. **Odaksız pencerede ada çalışıyor.** Pencere `focus: false` ile açıldı; sayfa yüklendi, boyut bildirimleri kısılmadı.
8. **CI'da ölçek değiştirmek mümkün.** `SPI_SETLOGICALDPIOVERRIDE` iki koşucuda da oturum kapatmadan çalıştı. Windows yalnız çözünürlüğe sığan ölçekleri sunuyor: 768 satırda %125, 1080'de %175, 1200'de %200. Koşucular 1024×768 açılıyor; en yüksek kipleri 1600×1200.

## Bilinen açıklar

- Sayılar tek koşu, paylaşılan sanal makine. S1.1'de aynı koşucularda koşudan koşuya ×1,8–×3,3 oynama görüldü; x64 %100'deki 89,7 ms'lik tek örnek büyük olasılıkla bu türden, ama doğrulamadım.
- Görsel gecikme (ekrana çıkış anı) ölçülmedi.
- Karışık DPI (pencereyi farklı ölçekli iki monitör arasında taşımak) ölçülmedi: CI'da tek ekran var.
- CSP `'unsafe-inline'` içeriyor (sayfa tek dosya). Sıkı CSP, köprü zarfı ve `hello/init/ready` S1.6'nın işi (wqeph2).
- Odak devri, ayrılmış kısayollar, IME, pano, dondurma, anlık görüntü, çökme olayı ve bellek düzeyi bu maddede yok: S1.7–S1.9 ve S3.
- Geçici kullanıcı veri klasörü (`%TEMP%\faustian-s1-island-win-<pid>`) çıkışta silinmeye çalışılır; tarayıcı süreçleri dosyaları tutuyorsa kalır.

## Kabul ölçütü

- [ ] UI-S1.3: %100/%150/%200 DPI'da çalışır; R-win'de gecikme ≤ 2 kare.
  - Ölçek yarısı karşılandı (iki mimari, üç ölçek, piksel piksel).
  - Gecikme yarısı p95'te karşılandı (1,4–1,7 kare); en yüksek değerde sekiz koşunun ikisinde aşıldı. R-win yok, sayı CI sanal makinesinden.
  - Bu yüzden kutu işaretsiz bırakıldı.
