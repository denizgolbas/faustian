# T-0.2 raporu: GPUI başsız (headless) çizim, barındırılan koşucularda

Madde: 615h7m (üst: 37fmyg). Kod: `crates/t02-headless`, CI: `.github/workflows/t02-headless.yml`. Dal gnqk3g'nin (PR #3, GPUI `=0.3.0`) üstünde.

## Soru

GPUI görünüm testleri ve resme çizim, GitHub'ın barındırdığı makinelerde (Linux ve Windows'ta GPU yok) üç işletim sisteminde çalışıyor mu? Çalışmıyorsa hangi yedek yol seçilir? (plan/10-testing.md §2.3 ve §8)

## Kısa yanıt

- **Katman 1 (görünüm mantığı) ve katman 2 (çizilen karenin metin dökümü): evet, her yerde.** GPUI'nin test platformunda koşuyor. GPU, pencere sunucusu ve gerçek yazı tipi gerekmiyor (`NoopTextSystem`). Çıktı işletim sisteminden bağımsız, bu yüzden üç işletim sistemi aynı anlık görüntü dosyasıyla karşılaştırılıyor. macOS'ta ölçüldü. Linux ve Windows CI koşusu aşağıdaki engel yüzünden bekliyor.
- **Katman 3 (gerçek piksel, pencere açmadan):**
  - **macOS: evet.** `HeadlessAppContext` ve Metal başsız çizici ile çalışıyor; pencere, Dock simgesi ya da odak değişimi yok. Yerelde ölçüldü.
  - **Linux: gpui 0.3.0'da yol var.** `WgpuHeadlessRenderer` X sunucusu olmadan çiziyor; GPU'suz koşucuda lavapipe/llvmpipe kullanılıyor. Bizim ölçümümüz CI engeli yüzünden bekliyor. GPUI'nin kendi CI'ı aynı yolu her gün ubuntu-22.04 üzerinde başarıyla koşuyor.
  - **Windows: gpui 0.3.0'da başsız çizici yok** (`current_headless_renderer()` `None` döndürüyor). D3D11 başsız çizici GPUI'ye 0.3.0'dan sonra girdi (zed-industries/gpui #282, 159584137; `v0.3.0` etiketinde değil). GPUI'nin kendi CI'ı bunu her gün windows-2022 üzerinde başarıyla koşuyor.
- **Seçilen yol:** aşağıda "Karar".

## Engel: CI koşmadı

Bu özel depoda GitHub Actions 24 Aralık 15:45'ten beri iş başlatmıyor: "The job was not started because recent account payments have failed or your spending limit needs to be increased." Aynı anda başka maddelerin koşuları da (ör. s9-msix, item/2n1p85) aynı hatayla düştü. Ücretli bir şey açılmadı. Public depoya taşımak da sahibin onayı olmadan yapılmadı. Karar koordinatörde ve sahipte.

Bu yüzden **Linux ve Windows ölçümleri bekliyor.** İş akışı dalda hazır. Engel kalkınca tek adım yetiyor:

```
gh workflow run t02-headless.yml --ref item/615h7m      # ya da dala bir push
gh run watch                                              # bitince:
gh run download <run-id> -D /tmp/t02                      # out/*.txt, *.jsonl, *.png
```

İş akışının adımları (her OS'ta): fmt; clippy `-D warnings`; test ikililerinin derleme süresi; katman 1–2 (`--lib --test view_logic`); katman 3 (`--test render_image`, `T02_RENDERER=platform`). Bu adımlarda `DISPLAY` ve `WAYLAND_DISPLAY` boş; Linux'ta Xvfb yok, macOS ve Linux'ta resim zorunlu. Yalnız Windows'ta üç ek adım var:
- `T02_RENDERER=wgpu`, çıplak koşucu;
- `T02_RENDERER=wgpu`, Mesa 26.3.2 (pal1000/mesa-dist-win, MIT) llvmpipe/lavapipe ile;
- s1-hello `--hidden --screenshot`: hiç gösterilmeyen gerçek pencere, D3D11 `render_to_image`.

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

Kodda GPUI dışı bağımlılık yalnız `image` ve `anyhow`. Windows'ta ayrıca `gpui_renderer_wgpu` ve `wgpu`, Linux'ta `wgpu` var; bunlar zaten bağımlılık ağacında.

## Ölçümler

### macOS arm64 (yerel, bu Mac; yük ortalaması ~200, `nice -n 19 -j 2`, `runtime-shaders`; iki koşu: 1. stable, 2. sabitlenen 1.100.1)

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

Süreler bu makinenin aşırı yükünü ve gölgelendiricilerin açılışta derlenmesini (`runtime-shaders`) içeriyor. **Bütçe için kullanılmamalı.** Hızın ölçüsü CI koşusu olacak. Yerelde kanıtlanan şey işlevsellik: pencere açmadan doğru pikseller çıkıyor ve tekrar çizim aynı sonucu veriyor.

Görüntüler: `spikes/615h7m/goruntuler/macos-aarch64-1x.png`, `macos-aarch64-2x.png`.

### Linux x64 ve Windows x64

**Bekliyor (CI engelli: özel depoda Actions faturası).** Tablo CI koşusundan sonra doldurulacak.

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
2. **Windows 0.3.0'da başsız değil.** `current_headless_renderer()` Windows'ta `None`. 0.3.0'daki D3D11 çizicinin kurucusu HWND istiyor ve crate dışına kapalı. gpui'nin wgpu başsız çizicisi Windows'ta yalnız Vulkan ve GL arka uçlarını açıyor (DX12/WARP değil). Çıplak koşucuda bunların sürücüsü büyük olasılıkla yok; CI adımı bunu ölçecek.
3. **Katman 2 OS'tan bağımsız** çünkü test platformunun metin sistemi `NoopTextSystem`: sabit ölçüler, gerçek yazı tipi yok. Üç OS için tek anlık görüntü dosyası yetiyor. Bedeli şu: metin genişliği gerçek değil. Kırpılma ya da taşma gibi metin ölçüsüne bağlı hataları ancak katman 3 yakalar.
4. **Katman 2 dökümündeki metin görünümün durumundan geliyor**, çizilen sahneden değil. 0.3.0'da sahnedeki metni okuyan herkese açık bir API yok (`rendered_frame.scene` crate içine kapalı). Sınırlar ise gerçekten çizilen kareden (`debug_bounds`). `debug_selector` yalnız `debug_assertions` açıkken kaydediliyor, yani testler debug profilinde koşmalı.
5. **macOS'ta başsız Metal yolu pencere açmıyor.** Sahibin "test uygulaması öne gelmesin" kuralına en uygun yol bu; s1-hello'daki `--hidden` (Accessory) gerçek pencereye bile gerek yok.
6. **Başsız çizim, aynı makinede aynı sahne için bayt bayt aynı sonuç verdi.** Bu yüzden aynı OS için tam eşleşme ya da çok küçük bir tolerans yeterli olabilir; CI sonucu doğrulayacak.
7. **Çalışma dizini:** `cargo test` crate klasöründe koşuyor; göreli çıktı yolları oraya düşüyor. CI'da `T02_OUT` mutlak ve yerel (Windows'ta `pwd -W`) veriliyor.

## Karar (seçilen yol ve yedekler)

1. **PR kapısı, üç OS'ta: katman 1 ve 2.** Görünüm mantığı testleri ve sınır + metin dökümü `insta`/dosya anlık görüntüsüyle. GPU ya da pencere gerektirmiyor, OS'tan bağımsız. Burada yedek yola gerek yok.
2. **Piksel resimleri (katman 3), OS'a göre:**
   - **macOS:** başsız Metal (`HeadlessAppContext` + `current_headless_renderer`). 10 resimlik alt küme PR kapısına girebilir.
   - **Linux:** başsız wgpu + Mesa lavapipe/llvmpipe, X sunucusu yok. Bizim CI ölçümümüz yeşil gelirse 10 resimlik alt küme PR kapısına girer. Gelmezse yedek gnqk3g'nin yolu: Xvfb + `xwd` (yalnız gece).
   - **Windows:** 0.3.0'da başsız yol yok. **Seçilen yedek:** GPUI'yi D3D11 başsız çiziciyi içeren ilk sürüme yükseltmek (üst kaynakta #282; sürüm sabitleme kuralı gereği ayrı bir PR, plan/00 R2). O zamana kadar Windows pikselleri yalnız gece koşar; yol, hiç gösterilmeyen gerçek pencere + D3D11 `render_to_image`. gnqk3g bu yolun görünür pencereyle koşucuda çalıştığını gösterdi; gizli pencere CI adımı hazır. wgpu + Mesa deneysel üçüncü seçenek.
3. **Taban çizgisi her OS için ayrı.** Yazı tipleri depoyla gelir (üst kaynak gibi), ölçekler 1× ve 2× sabit. OS'lar birbiriyle piksel piksel karşılaştırılmaz.

## Kalan

- Linux x64 ve Windows x64 CI ölçümü (Actions faturası çözülünce tek koşu). O koşu şunları da gösterecek: Windows'ta wgpu'nun çıplak koşucuda ve Mesa ile çalışıp çalışmadığı; gizli pencere D3D11 yolu; Linux'ta seçilen bağdaştırıcı; gerçek süreler.
- ARM koşucuları (windows-11-arm, ubuntu-24.04-arm) bu matrise eklenmedi; gnqk3g'de pencereli yol çalışmıştı.
- GPUI sürüm yükseltmesi (Windows başsız çizici) bu maddenin kapsamı dışında. Yeni sürüm çıkınca S1 sürüm maddesine not.
- Katman 2'yi bütün görünümler için genel bir öğe ağacı dökümüne çevirmek (test kimliği, rol, renk belirteci) T-1.x işi. Bu spike yalnız `debug_selector` ile bunun mümkün olduğunu gösteriyor.
