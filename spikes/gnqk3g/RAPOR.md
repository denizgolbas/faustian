# UI-S1.1 raporu: GPUI sürümü sabitlendi, 6 hedefte merhaba penceresi

Madde: gnqk3g (üst: 63sd4d, Deneme S1). Kod: `crates/s1-hello`, CI: `.github/workflows/s1-hello.yml`.

## Soru

Sabitlenmiş bir GPUI sürümüyle en küçük uygulama altı yayın hedefinde (macOS arm64/x64, Windows x64/arm64, Linux x64/arm64) derlenip pencere açıyor ve ekran görüntüsü veriyor mu?

## Kısa yanıt

**Evet, altı hedefin altısında.** Ölçümler aşağıda. Linux'ta görüntü GPUI'den değil X sunucusundan alınıyor (aşağıda "Bulgular 1").

## Sabitlenen sürüm

- `gpui = "=0.3.0"` ve `gpui_platform = "=0.3.0"` (crates.io, Apache-2.0). Kök `Cargo.toml` içinde `[workspace.dependencies]`; bütün S1 alt işleri (esk68f, 4q2zwf, a155pd, zna5th) bunu `gpui.workspace = true` ile alır.
- `Cargo.lock` depoda; CI `--locked` ile derler, yani geçişli bağımlılıklar da sabit.
- Depo artık `zed-industries/gpui` (Zed'in ana deposundan ayrılmış). 0.3.0'da platform arka uçları ayrı crate'ler: `gpui_platform_macos`, `gpui_platform_windows` (+ `gpui_renderer_d3d11`), `gpui_platform_linux` (+ `gpui_renderer_wgpu`). Uygulama bunları `gpui_platform::application()` ile seçer.
- Varsayılan özelliklerden `windows-manifest` kapalı değil, `gpui_platform` Windows'ta kendisi açıyor. `font-kit`, `wayland`, `x11` açık.
- Sürüm yükseltme kuralı: iki satır birlikte değişir, bu iş akışı yeniden koşar.

## Ne yapıldı

- `faustian-hello`: 640×400 pencere, "Merhaba, Faustian v3", GPUI sürümü ve hedef adı, üç renkli kare.
- Bayraklar: `--screenshot out.png` (ilk kareden sonra `Window::render_to_image` ile ekran dışı çizip PNG yazar ve çıkar), `--hidden` (pencere gösterilmez, odak almaz, `ActivationPolicy::Accessory`: Dock simgesi ve menü çubuğu yok), `--exit-after-ms N`.
- Her olay stdout'a tek satır JSON: `window_open`, `first_frame`, `screenshot` (ms, yöntem, boyut).
- `screenshot` özelliği `gpui/test-support`'u açar; `render_to_image` yalnız onunla var. Yayın ikilisinde bu özellik kapatılmalı (`--no-default-features`).
- `runtime-shaders` özelliği: Metal Toolchain yoksa macOS gölgelendiricileri açılışta derler.
- CI matrisi: `macos-15`, `macos-15-intel`, `windows-2025`, `windows-11-arm`, `ubuntu-24.04`, `ubuntu-24.04-arm`. Her işte fmt, clippy `-D warnings`, test, release derleme, açılış + ekran görüntüsü; ikili, görüntü ve JSON günlüğü artifact olarak yüklenir.

## Ölçümler

CI koşusu 51593626444 (ilk commit, soğuk önbellek). Linux açılış sayıları düzeltme koşusu 51598241631'den; ilk koşuda Linux'ta pencere açıldı ama görüntü boş geldi (Bulgular 1). Süreler GitHub barındırılan koşucularda, ilk açılış, release derleme.

| Hedef | Koşucu | Pencere açıldı | İlk kare | Görüntü yöntemi | Görüntü süresi | İkili (release, strip yok) | Release derleme (soğuk) |
|---|---|---|---|---|---|---|---|
| aarch64-apple-darwin | macos-15 | 538 ms | 553 ms | render_to_image (Metal) | 102 ms | 12,8 MB | 72 sn |
| x86_64-apple-darwin | macos-15-intel | 3150 ms | 3261 ms | render_to_image (Metal) | 460 ms | 13,1 MB | 645 sn |
| x86_64-pc-windows-msvc | windows-2025 | 114 ms | 164 ms | render_to_image (D3D11) | 25 ms | 13,4 MB | 555 sn |
| aarch64-pc-windows-msvc | windows-11-arm | 86 ms | 95 ms | render_to_image (D3D11) | 18 ms | 11,7 MB | 502 sn |
| x86_64-unknown-linux-gnu | ubuntu-24.04 + Xvfb | 565 ms | 569 ms | xwd (X kökü) | — | 41,6 MB | 739 sn |
| aarch64-unknown-linux-gnu | ubuntu-24.04-arm + Xvfb | 3054 ms | 3059 ms | xwd (X kökü) | — | 39,5 MB | 466 sn |

Yerel (bu Mac, Apple Silicon, `--hidden`, release, `runtime-shaders`), 5 açılış: ilk kare 797 / 402 / 383 / 489 / 393 ms (ilki soğuk). Yerel release derleme 6 dk 13 sn, ikili 12,7 MB.

Notlar:
- macOS arm64'te derleme süresi kısa çünkü önbellek ilk adımda (clippy) ısınmıştı; diğerlerinde de clippy önce koştu, yani "soğuk" sayılar clippy'nin bıraktığı kısmi önbellekle.
- macOS x64 koşucusu belirgin yavaş (açılış ~3 sn); bu bir Intel sanal makinesi, kullanıcı makinesi değil.
- Linux ikilisi ~3 kat büyük: wgpu + naga + Vulkan/GL yolu, X11 + Wayland ikisi birden, debug bilgisi strip edilmedi. Boyut bütçesi S8/S12'nin işi.
- Ekran görüntüleri `spikes/gnqk3g/goruntuler/` altında ve CI artifact'larında; Linux görüntüsü 1280×800 Xvfb ekranının tamamı (pencere ortada); macOS ve Windows'ta 640×400 (koşucularda ölçek 1). Yerelde Retina'da 1280×800.

## Bulgular

1. **Linux'ta `render_to_image` yok.** gpui 0.3.0'da yalnız Metal (macOS) ve D3D11 (Windows) arka uçları uyguluyor; `gpui_renderer_wgpu` uygulamıyor, çağrı "render_to_image not implemented for this platform" döndürüyor. CI'da görüntü Xvfb kökünden `xwd` ile alınıyor ve boş olmadığı (benzersiz renk sayısı > 8) denetleniyor. Sonuç: plan/03'ün "PR kapısı çizilen karenin metin anlık görüntüsü, piksel karşılaştırması yalnız geceleri" yaklaşımı Linux'ta piksel için OS yakalamasına muhtaç; ya wgpu'ya `render_to_image` ekleyen küçük bir GPUI yaması (plan/00 soru 22: küçük düzeltmeler gönder) ya da Linux'ta yalnız Xvfb yakalaması. Bu UI-S1.10 (sürücü) ve test maddelerinin kararı.
2. **macOS'ta pencere göstermeden görüntü alınabiliyor.** `show: false, focus: false` ve `ActivationPolicy::Accessory` ile `render_to_image` tam kareyi veriyor; pencere ekrana hiç gelmiyor, Dock'ta simge yok. Masa başı makinede GUI testleri için doğru yol bu (sahibin "öne gelmesin" kuralı).
3. **Metal Toolchain.** Xcode 26 ile `metal` derleyicisi ayrı bileşen. Bu Mac'te yok (`xcodebuild -downloadComponent MetalToolchain` gerekir; sisteme dokunmamak için yerelde `runtime-shaders` kullanıldı). CI koşucularında var, gölgelendiriciler önceden derlendi. Yayın hattı (S8) bu bileşeni kurmalı ya da denetlemeli.
4. **Windows arm64 ve Linux arm64 barındırılan koşucuları bu özel depoda çalıştı**, ücretsiz kotadan. Ayrı bir ARM makinesi gerekmedi.
5. **Windows'ta ayrı GPU'su olmayan koşucuda D3D11 çalıştı**, ilk kare ~100–160 ms. Hangi adaptörün seçildiği (büyük olasılıkla Microsoft Basic Render Driver) günlüğe yazılmadı.
6. Lisans: yalnız GPUI ve Apache/MIT bağımlılıkları; GPL Zed crate'i yok.

## Sonraki maddeler için

- esk68f (macOS ada), 4q2zwf (Windows ada), a155pd (Linux ada), zna5th (ekran okuyucu): kök workspace'e `crates/<ad>` ekleyip `gpui.workspace = true`, `gpui_platform.workspace = true` kullanın. 0.3.0'da `examples/native_view.rs` ve `native_view_appkit_field.rs` (yerel görünüm gömme) ile `examples/a11y.rs` (AccessKit) var; ada ve S2 için başlangıç noktası olabilir.
- Görüntü için `crates/s1-hello/ci/smoke.sh` deseni yeniden kullanılabilir.

## Kalan

- Linux Wayland oturumunda açılış denenmedi (CI yalnız Xvfb/X11). Wayland ve XWayland a155pd'nin kapsamında.
- Wayland ya da Linux GPU'lu makinede gerçek donanım ölçümü yok; R-mac / R-win referans makinelerinde ölçüm S12'nin işi.
- İkili boyutu ve strip/LTO ayarları denenmedi.
