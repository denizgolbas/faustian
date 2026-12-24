# T-0.2 raporu: GPUI başsız (headless) çizim, barındırılan koşucularda

Madde: 615h7m (üst: 37fmyg). Kod: `crates/t02-headless`, CI: `.github/workflows/t02-headless.yml`. Depo taşındı: PR denizgolbas/faustian#117 (taban `v3`). GPUI `=0.3.0` (#3).

## Soru

GPUI görünüm testleri ve resme çizim, GitHub'ın barındırdığı makinelerde (Linux ve Windows'ta GPU yok) üç işletim sisteminde çalışıyor mu? Çalışmıyorsa hangi yedek yol seçilir? (plan/10-testing.md §2.3 ve §8)

## Kısa yanıt

- **Katman 1 (görünüm mantığı) ve katman 2 (çizilen karenin metin dökümü): evet, her yerde.** GPUI'nin test platformunda koşuyor. GPU, pencere sunucusu ve gerçek yazı tipi gerekmiyor (`NoopTextSystem`). Çıktı işletim sisteminden bağımsız, bu yüzden üç işletim sistemi aynı anlık görüntü dosyasıyla karşılaştırılıyor. **Ölçüldü:** Linux ve Windows'ta CI'da (aynı anlık görüntüyle geçti), macOS'ta yerelde.
- **Katman 3 (gerçek piksel, pencere açmadan):**
  - **macOS: evet (yerel, CI değil).** `HeadlessAppContext` ve Metal başsız çizici ile çalışıyor; pencere, Dock simgesi ya da odak değişimi yok. CI'daki macOS işleri kuyrukta iptal oldu.
  - **Linux: evet (CI, ubuntu-24.04).** `WgpuHeadlessRenderer`, X sunucusu ve `DISPLAY` olmadan llvmpipe (Mesa, CPU Vulkan) ile çiziyor. Resim alma p50'si 1× için 1,3 ms, 2× için 2,1 ms.
  - **Windows: gpui 0.3.0 ile hayır (CI, windows-2025).** `current_headless_renderer()` `None` döndürüyor. gpui'nin wgpu başsız çizicisi çıplak koşucuda bağdaştırıcı bulamıyor; koşucuda yalnız DX12 "Microsoft Basic Render Driver" var ve gpui DX12'yi açmıyor. Hiç gösterilmeyen pencere ise ilk kare geri çağrısını hiç almıyor. D3D11 başsız çizici GPUI'ye 0.3.0'dan sonra girdi (zed-industries/gpui #282, 159584137; `v0.3.0` etiketinde değil). GPUI'nin kendi CI'ı bunu her gün windows-2022 üzerinde başarıyla koşuyor.
- **Seçilen yol:** aşağıda "Karar".

## CI durumu

- Önce özel depoda (denizgolbas/faustian-v3) Actions faturası yüzünden hiç iş başlamadı (24 Aralık 15:45'ten sonra). Ücretli bir şey açılmadı.
- Sahip v3'ü herkese açık `denizgolbas/faustian` deposunun `v3` dalına taşıdı. Bu maddenin PR'ı orada #117. Ölçümler oradaki koşulardan alındı:
  - **51622098234** (1738bb3): Linux ✓, Windows ✓; macOS kuyrukta iptal oldu.
  - **51625969570** (022c9d7): Windows'ta yeni gizli pencere denemesi paniğe düştü (aşağıda Bulgular 9); macOS kuyrukta iptal oldu.
  - **51627721232**: Windows ve macOS iptal oldu.
- Sahibin kararıyla v3, beta.22 çıkana kadar duruyor. Yeni koşu yapılmadı. **Bekleyenler:** Windows'ta Mesa adımı (ilk koşuda DLL yolu hatası yüzünden test hiç çalışmadı, düzeltildi), düzeltilmiş gizli pencere denemesi ve CI'da macOS. Yeniden koşmak tek adım:

```
gh workflow run t02-headless.yml -R denizgolbas/faustian --ref item/615h7m
gh run download <run-id> -R denizgolbas/faustian -D /tmp/t02    # out/*.txt, *.jsonl, *.png
```

İş akışının adımları (her OS'ta): fmt; clippy `-D warnings`; test ikililerinin derlenmesi; katman 1–2 (`--lib --test view_logic`); katman 3 (`--test render_image`, `T02_RENDERER=platform`). `DISPLAY` ve `WAYLAND_DISPLAY` boş; Linux'ta Xvfb yok. macOS ve Linux'ta resim zorunlu. Yalnız Windows'ta üç ek adım var:
- `T02_RENDERER=wgpu`, çıplak koşucu;
- `T02_RENDERER=wgpu`, Mesa 26.3.2 (pal1000/mesa-dist-win, MIT) llvmpipe/lavapipe ile;
- `examples/hidden_window`: hiç gösterilmeyen gerçek pencere; kare beklemeden elle `draw`, sonra D3D11 `render_to_image`.

## Ne yapıldı

`crates/t02-headless`:
- `Counter`: tuş bağları (`up`/`down`/`escape`), eylemler ve tıklanabilir bir düğme.
- `Probe`: başlık, üç satırlık liste (biri seçili, Türkçe harfler), sabit konumda üç renk karesi. Her öğe `debug_selector` taşıyor.
- `tests/view_logic.rs`, `#[gpui::test]` ile:
  - Katman 1: `simulate_keystrokes`, `dispatch_action`; `simulate_click`, düğmenin çizilen sınırlarına ve dışına.
  - Katman 2: her etiketli öğenin sınırları (mantıksal piksel) ve gösterdiği metin `tests/snapshots/*.txt` ile karşılaştırılıyor; durum değişip pencere yeniden boyutlanınca da. `T02_BLESS=1` dosyayı yeniler.
- `tests/render_image.rs` (`harness = false`, ana iş parçacığında), katman 3:
  - `HeadlessAppContext::with_platform(gerçek metin sistemi, (), başsız çizici)`, 480×300 mantıksal piksel;
  - 1× ve 2× ölçekte resim alıp denetliyor: boyut, arka plan, renk karelerinin merkez pikselleri, başlık satırında glif olduğu (renk sayısı > 8);
  - aynı sahneyi 20 kez daha çiziyor: tekrarda bayt bayt aynı mı, süre p50/max;
  - Linux/Windows'ta wgpu'nun gördüğü bağdaştırıcıları (ad, arka uç, tür) yazıyor.
- `examples/hidden_window.rs`: Windows yedek yolu için. Gerçek platformda gösterilmeyen ve odak almayan bir pencere açıyor (macOS'ta Accessory, `run`'dan önce). Kare beklemeden `draw` yapıp `render_to_image` ile okuyor ve aynı piksel denetimini uyguluyor.

Kodda GPUI dışı bağımlılık yalnız `image` ve `anyhow`. Windows'ta ayrıca `gpui_renderer_wgpu` ve `wgpu`, Linux'ta `wgpu` var; bunlar zaten bağımlılık ağacında.

## Ölçümler

### macOS arm64 (yerel, CI değil; bu Mac; yük ortalaması ~200, `nice -n 19 -j 2`, `runtime-shaders`; iki koşu: 1. stable, 2. sabitlenen 1.100.1)

| Ölçüm | Değer |
|---|---|
| Katman 1–2: 5 test (`view_logic`) + 2 birim test | geçti; test süresi 0,03–0,19 sn (cargo test "finished in") |
| Katman 3: başsız çizici (Metal) açılışı | 2001 / 556 ms |
| Katman 3: bağlam + pencere (gerçek metin sistemi) | 1398 / 1016 ms |
| 1× (480×300): ilk resim / p50 / max | 203 / 358 / 992 ms; 31 / 271 / 766 ms |
| 2× (960×600): ilk resim / p50 / max | 1203 / 1721 / 3534 ms; 292 / 723 / 1248 ms |
| Tekrar çizimde bayt bayt aynı | evet (1× ve 2×, iki koşuda) |
| Katman 3 testinin toplamı | 55,4 / 23,7 sn |
| Başlık satırındaki farklı renk sayısı | 215 (1×), 251 (2×) |
| Pencere / Dock / odak | yok; ekrana hiçbir şey gelmedi |

Süreler bu makinenin aşırı yükünü ve gölgelendiricilerin açılışta derlenmesini (`runtime-shaders`) içeriyor. **Bütçe için kullanılmamalı.** Hızın ölçüsü için Linux'un CI sayılarına bakın. Yerelde kanıtlanan şey işlevsellik: pencere açmadan doğru pikseller çıkıyor ve tekrar çizim aynı sonucu veriyor.

Görüntüler: `spikes/615h7m/goruntuler/macos-aarch64-1x.png`, `macos-aarch64-2x.png`.

### Linux x64 (CI, ubuntu-24.04, koşu 51622098234)

Ortam: `DISPLAY` ve `WAYLAND_DISPLAY` boş, Xvfb yok. Paketler: `mesa-vulkan-drivers`, `libegl-mesa0`, `fonts-dejavu-core`.

| Ölçüm | Değer |
|---|---|
| Katman 1–2: 5 + 2 test | geçti; 0,01 sn; macOS'la **aynı** anlık görüntü dosyası |
| wgpu'nun gördüğü bağdaştırıcı | `llvmpipe (LLVM 20.1.2, 256 bits)`, Vulkan, tür Cpu |
| Başsız çizici açılışı | 1039 ms |
| Bağlam + pencere (CosmicText) | 796 ms |
| 1× (480×300): ilk / p50 / max | 378 / 1,3 / 1,7 ms |
| 2× (960×600): ilk / p50 / max | 8,3 / 2,1 / 3,4 ms |
| Tekrar çizimde bayt bayt aynı | evet (1× ve 2×) |
| Başlık satırındaki renk sayısı | 174 (1×), 197 (2×) |
| Katman 3 testinin toplamı | 4,5 sn |
| Test ikililerinin derlemesi / clippy | 110 / 65 sn (rust-cache ile) |
| İşin tamamı | ~4 dk |

Görüntüler: `spikes/615h7m/goruntuler/linux-x86_64-1x.png`, `linux-x86_64-2x.png` (DejaVu yazı tipiyle; Türkçe harfler doğru).

### Windows x64 (CI, windows-2025, koşu 51622098234; gizli pencere 51625969570)

| Ölçüm | Değer |
|---|---|
| Katman 1–2: 5 + 2 test | geçti; 0,02 sn; aynı anlık görüntü dosyası |
| wgpu'nun gördüğü bağdaştırıcılar (bütün arka uçlar) | yalnız `Microsoft Basic Render Driver`, **Dx12**, tür Cpu (WARP) |
| `current_headless_renderer()` | `None` ("no headless renderer for this platform") |
| gpui wgpu başsız çizici, çıplak koşucu | hata: "No usable headless GPU adapter found". `vulkan-1.dll` yükleyicisi var ama Vulkan sürücüsü (ICD) yok; gpui yalnız Vulkan ve GL arka uçlarını açıyor |
| gpui wgpu + Mesa 26.3.2 | **bekliyor**: ilk koşuda DLL'ler yanlış klasöre kopyalandı, test çalışmadı; düzeltildi, yeniden koşulmadı |
| s1-hello `--hidden --screenshot` | pencere 104 ms'de açıldı, **ilk kare hiç gelmedi**, 30 sn sonra zaman aşımıyla çıktı |
| `examples/hidden_window` (kare beklemeden elle çizim) | ilk sürüm paniğe düştü (Bulgular 9); düzeltilmiş sürüm **bekliyor** |
| Test ikililerinin derlemesi / clippy | 165 / 119 sn |

### Dış kanıt: GPUI'nin kendi günlük "Visual" iş akışı

zed-industries/gpui, `.github/workflows/visual.yml`, koşu 51523756238 (24 Aralık 2026, 06:08 UTC):

| İş | "Run the visual tests" | "Render the scenes" |
|---|---|---|
| Render (ubuntu-22.04) | success | success |
| Render (macos-15) | success | success |
| Render (windows-2022) | success | success |

Aynı koşuda yalnız "Compare with the baseline" düştü (piksel farkı); çizimin kendisi üç barındırılan koşucuda da çalışıyor. Bu iş akışı `gpui_platform::current_headless_renderer` ve `current_text_system` kullanıyor, Linux'ta `mesa-vulkan-drivers` kuruyor, yazı tiplerini depoyla birlikte getiriyor. Üst kaynak (upstream) kendi notunda platformların metni farklı yumuşattığını yazıyor; bu yüzden işletim sistemleri birbiriyle değil, her biri kendi taban çizgisiyle karşılaştırılıyor. Windows yolu (`gpui_platform_windows/headless-renderer`) GPUI'nin ana dalında, 0.3.0'da değil.

## Bulgular

1. **gpui 0.3.0'da başsız test için hazır parçalar var:** `HeadlessAppContext` (test platformu, gerçek metin sistemi, takılabilir başsız çizici), `gpui_platform::current_headless_renderer()` ve `VisualTestAppContext`. gnqk3g'nin "Linux'ta `render_to_image` yok" bulgusu yalnız **pencereli** wgpu çizicisi için doğru. `WgpuHeadlessRenderer` ekran dışında çiziyor ve X sunucusu istemiyor.
2. **Windows 0.3.0'da başsız değil.** `current_headless_renderer()` Windows'ta `None`. 0.3.0'daki D3D11 çizicinin kurucusu HWND istiyor ve crate dışına kapalı. gpui'nin wgpu başsız çizicisi Windows'ta yalnız Vulkan ve GL arka uçlarını açıyor (DX12/WARP değil). Ölçüldü: çıplak windows-2025'te bu iki arka uç için bağdaştırıcı yok; wgpu'nun gördüğü tek bağdaştırıcı DX12 WARP. Yani gpui'nin wgpu örneğine DX12'yi de açan küçük bir yama, Windows'ta yükseltme beklemeden bir başsız yol verebilir. Bu bir üst kaynak düzeltmesi adayı (plan/00 soru 22) ve denenmedi.
3. **Katman 2 OS'tan bağımsız** çünkü test platformunun metin sistemi `NoopTextSystem`: sabit ölçüler, gerçek yazı tipi yok. Üç OS için tek anlık görüntü dosyası yetiyor. Bedeli şu: metin genişliği gerçek değil. Kırpılma ya da taşma gibi metin ölçüsüne bağlı hataları ancak katman 3 yakalar.
4. **Katman 2 dökümündeki metin görünümün durumundan geliyor**, çizilen sahneden değil. 0.3.0'da sahnedeki metni okuyan herkese açık bir API yok (`rendered_frame.scene` crate içine kapalı). Sınırlar ise gerçekten çizilen kareden (`debug_bounds`). `debug_selector` yalnız `debug_assertions` açıkken kaydediliyor, yani testler debug profilinde koşmalı.
5. **macOS'ta başsız Metal yolu pencere açmıyor.** Sahibin "test uygulaması öne gelmesin" kuralına en uygun yol bu; s1-hello'daki `--hidden` (Accessory) gerçek pencereye bile gerek yok.
6. **Başsız çizim, aynı makinede aynı sahne için bayt bayt aynı sonuç verdi.** Linux'ta CI'da da aynı. Bu yüzden aynı OS için tam eşleşme ya da çok küçük bir tolerans yeterli görünüyor.
7. **Çalışma dizini:** `cargo test` crate klasöründe koşuyor; göreli çıktı yolları oraya düşüyor. CI'da `T02_OUT` mutlak ve yerel (Windows'ta `pwd -W`) veriliyor. Ayrıca cargo 1.100 test ikililerini `target/debug/deps` yerine `target/debug/build/<crate>/<hash>/out/` altına koyuyor. İkilinin yanına DLL koymak gibi işler yolu `--message-format=json` ile sormalı.
8. **Windows'ta gösterilmeyen pencere kare geri çağrısı almıyor.** `show: false` ile açılan pencere `on_next_frame`'i hiç çağırmadı. Windows'ta görüntü almak için kareyi beklemek değil, elle `window.draw(cx)` sonra `render_to_image()` gerekiyor. macOS'ta aynı kip kare alıyor (gnqk3g).
9. **`WindowHandle::update` içinde `window.draw` paniğe düşüyor** ("cannot update Probe while it is already being updated"). `update` kök görünümü ödünç alıyor, `draw` ise aynı görünümü yeniden çiziyor. Doğrusu `cx.update_window(handle.into(), |_, window, cx| …)`. Düzeltildi, Windows'ta yeniden koşulmadı.

## Karar (seçilen yol ve yedekler)

1. **PR kapısı, üç OS'ta: katman 1 ve 2.** Görünüm mantığı testleri ve sınır + metin dökümü `insta`/dosya anlık görüntüsüyle. GPU ya da pencere gerektirmiyor, OS'tan bağımsız. Burada yedek yola gerek yok.
2. **Piksel resimleri (katman 3), OS'a göre:**
   - **macOS:** başsız Metal (`HeadlessAppContext` + `current_headless_renderer`). Yerelde doğrulandı, üst kaynak macos-15'te günlük koşuyor. 10 resimlik alt küme PR kapısına girebilir; ilk CI koşusunda doğrulanmalı.
   - **Linux:** başsız wgpu + Mesa llvmpipe (Vulkan), X sunucusu yok. **CI'da doğrulandı**; resim başına ~2 ms. 10 resimlik alt küme PR kapısına girer. Xvfb + `xwd` gerekmez.
   - **Windows:** 0.3.0'da başsız yol yok. **Seçilen yedek:** GPUI'yi D3D11 başsız çiziciyi içeren ilk sürüme yükseltmek (üst kaynakta #282; sürüm sabitleme kuralı gereği ayrı bir PR, plan/00 R2). O zamana kadar Windows pikselleri yalnız gece koşar. Yol: hiç gösterilmeyen gerçek pencere, elle `draw`, sonra D3D11 `render_to_image` (`examples/hidden_window`). Kareyi beklemek Windows'ta işe yaramıyor (Bulgular 8). gnqk3g, `render_to_image`'ın görünür pencereyle koşucuda çalıştığını gösterdi; gizli pencerede elle çizim **henüz koşulmadı**. Diğer adaylar: wgpu + Mesa (bekliyor) ve gpui'nin wgpu örneğinde DX12/WARP'ı açan küçük bir yama (Bulgular 2).
3. **Taban çizgisi her OS için ayrı.** Yazı tipleri depoyla gelir (üst kaynak gibi), ölçekler 1× ve 2× sabit. OS'lar birbiriyle piksel piksel karşılaştırılmaz.

## Kalan

- **Bekliyor (v3 beta.22'ye kadar duruyor, yeniden koşu yapılmadı):** Windows'ta wgpu + Mesa adımı ve düzeltilmiş `examples/hidden_window`; CI'da macOS işi (üç koşuda da kuyrukta iptal oldu). Komut yukarıda, "CI durumu" bölümünde.
- ARM koşucuları (windows-11-arm, ubuntu-24.04-arm) bu matriste yok; gnqk3g'de pencereli yol çalışmıştı.
- GPUI sürüm yükseltmesi (Windows başsız çizici) ve gpui wgpu'da DX12'yi açan yama bu maddenin kapsamı dışında. S1 sürüm maddesine not.
- Katman 2'yi bütün görünümler için genel bir öğe ağacı dökümüne çevirmek (test kimliği, rol, renk belirteci) T-1.x işi. Bu spike yalnız `debug_selector` ile bunun mümkün olduğunu gösteriyor.
