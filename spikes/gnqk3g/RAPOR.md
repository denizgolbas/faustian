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
- Bayraklar: `--screenshot out.png` (ilk kareden sonra `Window::render_to_image` ile ekran dışı çizip PNG yazar ve çıkar), `--hidden` (pencere gösterilmez, odak almaz; macOS'ta `run`'dan önce `with_windowing(WindowingRequest::Headless)`, yani uygulama `ActivationPolicy::Accessory` ile açılır, bkz. Bulgular 2; `--exit-after-ms` verilmezse 30 sn sonra kendisi çıkar), `--exit-after-ms N`.
- Her olay stdout'a tek satır JSON: `window_open`, `first_frame`, `screenshot` (ms, yöntem, boyut).
- `screenshot` özelliği `gpui/test-support`'u açar; `render_to_image` yalnız onunla var. Bu yüzden varsayılan kapalı (`default = []`); CI `--features screenshot` ile açar, yayın derlemesi açmaz.
- `runtime-shaders` özelliği: Metal Toolchain yoksa macOS gölgelendiricileri açılışta derler.
- `s1-hello` iş akışı, matris: `macos-15`, `macos-15-intel`, `windows-2025`, `windows-11-arm`, `ubuntu-24.04`, `ubuntu-24.04-arm`. Her işte clippy `-D warnings`, test, release derleme, açılış + ekran görüntüsü; macOS'ta ayrıca gizli kip denetimi (`ci/hidden-macos.sh`). İkili, görüntü ve JSON günlüğü artifact olarak yüklenir.
- `crates` iş akışı: `crates/` altındaki her crate (kök workspace ve kendi `[workspace]`'i olan `faustian-item-run` gibi tek başına crate'ler) için macOS, Windows ve Linux'ta clippy `-D warnings` ve test; Linux'ta fmt ve cargo-deny (lisans izin listesi `spikes/s4/deny.toml` ile aynı: GPL/AGPL/LGPL reddedilir).
- Araç zinciri kökte `rust-toolchain.toml` ile 1.100.1'e sabit (spikes/s4 ile aynı); üçüncü taraf action'lar commit SHA'sına sabit; push tetikleyicisi yalnız `main`.
- `crates/faustian-item-run` kök workspace'e alınmadı (`exclude`): `hub/item-run/differ.js` örneğini crate'in kendi `target/` klasöründen çalıştırıyor.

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
- Ekran görüntüleri `spikes/gnqk3g/goruntuler/` altında ve CI artifact'larında; Linux görüntüsü 1280×800 Xvfb ekranının tamamı (pencere ortada); macOS ve Windows'ta 640×400, yalnız macOS arm64 640×401 (koşucularda ölçek 1). Yerelde Retina'da 1280×800.

### Koşudan koşuya oynama

Tablodaki sayılar tek ölçüm. Aynı kod beş CI koşusunda (ilk açılış, ms; `—` = iş iptal edildi):

| Hedef | 51593626444 | 51598241631 | 51599018931 | 51614307990 | 51615335329 | en düşük–en yüksek |
|---|---|---|---|---|---|---|
| aarch64-apple-darwin | 553 | 531 | 563 | 648 | 1186 | 531–1186 (×2,2) |
| x86_64-apple-darwin | 3261 | 2373 | 4599 | — | 1712 | 1712–4599 (×2,7) |
| x86_64-pc-windows-msvc | 164 | 93 | 152 | 126 | 136 | 93–164 (×1,8) |
| aarch64-pc-windows-msvc | 95 | 81 | 83 | 268 | 170 | 81–268 (×3,3) |
| x86_64-unknown-linux-gnu | 1325 | 569 | 3484 | 5401 | 543 | 543–5401 (×10) |
| aarch64-unknown-linux-gnu | 3089 | 3059 | 3448 | 2925 | 3981 | 2925–3981 (×1,4) |

- Barındırılan koşucularda ilk açılış süresi koşudan koşuya **2 kat ve daha fazla** oynuyor. Linux x64 ilk koşuda 1325 ms, düzeltme koşusunda 569 ms (≈ ×2,3), sonraki koşularda 3484 ve 5401 ms. Bu sayılar yalnız "açılıyor mu" sorusunu yanıtlar; bütçe ölçümü değildir. Açılış bütçesi S12'de referans makinelerde ölçülmeli.
- İlk açılışın büyük kısmı soğuk başlangıç. Aynı macOS x64 koşucusunda ikinci (gizli) açılışta ilk kare 356 ms; ilkinde 1712 ms.
- Gizli kip denetimi (51615335329): macOS arm64 ve x64'te LaunchServices türü yalnız `UIElement` (2'şer örnek), hiç `Foreground` yok. Görüntü geldi. `--exit-after-ms` olmadan süreç 32,8 ve 33,0 sn'de kendiliğinden çıktı (30 sn zamanlayıcı + açılış). Süreç ~150 ms yaşadığı için örnek sayısı az; bu bir kanıt değil, bir örneklem. Asıl güvence, politikanın uygulama açılmadan önce kurulması. Yerelde (bu Mac, çok yüklü) aynı denetim geçti: 1280×800 görüntü geldi, süreç 35 sn'de çıktı. Ama `lsappinfo` süreci hiç listelemedi.

## Bulgular

1. **Linux'ta `render_to_image` yok.** gpui 0.3.0'da yalnız Metal (macOS) ve D3D11 (Windows) arka uçları uyguluyor; `gpui_renderer_wgpu` uygulamıyor, çağrı "render_to_image not implemented for this platform" döndürüyor. CI'da görüntü Xvfb kökünden `xwd` ile alınıyor ve boş olmadığı (benzersiz renk sayısı > 8) denetleniyor. Sonuç: plan/03'ün "PR kapısı çizilen karenin metin anlık görüntüsü, piksel karşılaştırması yalnız geceleri" yaklaşımı Linux'ta piksel için OS yakalamasına muhtaç; ya wgpu'ya `render_to_image` ekleyen küçük bir GPUI yaması (plan/00 soru 22: küçük düzeltmeler gönder) ya da Linux'ta yalnız Xvfb yakalaması. Bu UI-S1.10 (sürücü) ve test maddelerinin kararı.
2. **macOS'ta pencere göstermeden görüntü alınabiliyor.** `show: false, focus: false` ile `render_to_image` tam kareyi veriyor; pencere ekrana hiç gelmiyor. İlk sürüm Accessory politikasını `run` geri çağrısının içinde kuruyordu; GPUI `did_finish_launching`'de önce kayıtlı Regular politikayı uyguladığı için uygulama kısa bir an Dock'a kaydolabiliyordu (incelemede bulundu). Düzeltme: `--hidden` verilince macOS'ta `Application::with_windowing(WindowingRequest::Headless)` `run`'dan önce çağrılıyor; politika uygulama açılmadan Accessory oluyor. Linux'ta bu çağrı "görüntü sunucusu yok" demek olduğu için yalnız macOS'ta. CI (`ci/hidden-macos.sh`) koşarken LaunchServices'in süreç için bildirdiği türü ~20 ms'de bir örnekliyor ve "Foreground" (Dock uygulaması) görürse kırmızı oluyor; ayrıca `--exit-after-ms` olmadan gizli sürecin 30 sn'de kendiliğinden çıktığını denetliyor. Masa başı makinede GUI testleri için doğru yol bu (sahibin "öne gelmesin" kuralı).
3. **Metal Toolchain.** Xcode 26 ile `metal` derleyicisi ayrı bileşen. Bu Mac'te yok (`xcodebuild -downloadComponent MetalToolchain` gerekir; sisteme dokunmamak için yerelde `runtime-shaders` kullanıldı). CI koşucularında var, gölgelendiriciler önceden derlendi. Yayın hattı (S8) bu bileşeni kurmalı ya da denetlemeli.
4. **Windows arm64 ve Linux arm64 barındırılan koşucuları bu özel depoda çalıştı**, ücretsiz kotadan. Ayrı bir ARM makinesi gerekmedi.
5. **Windows'ta ayrı GPU'su olmayan koşucuda D3D11 çalıştı**, ilk kare ~100–160 ms. Hangi adaptörün seçildiği (büyük olasılıkla Microsoft Basic Render Driver) günlüğe yazılmadı.
6. Lisans: GPL Zed crate'i yok. Bu artık elle değil CI'da denetleniyor: kökteki `deny.toml` ile `cargo deny check licenses bans sources advisories` bütün bağımlılık ağacında (tüm hedefler, tüm özellikler) geçiyor.

## Sonraki maddeler için

- esk68f (macOS ada), 4q2zwf (Windows ada), a155pd (Linux ada), zna5th (ekran okuyucu): kök workspace'e `crates/<ad>` ekleyip `gpui.workspace = true`, `gpui_platform.workspace = true` kullanın. 0.3.0'da `examples/native_view.rs` ve `native_view_appkit_field.rs` (yerel görünüm gömme) ile `examples/a11y.rs` (AccessKit) var; ada ve S2 için başlangıç noktası olabilir.
- Görüntü için `crates/s1-hello/ci/smoke.sh` deseni yeniden kullanılabilir.

## Kalan

- Linux Wayland oturumunda açılış denenmedi (CI yalnız Xvfb/X11). Wayland ve XWayland a155pd'nin kapsamında.
- Wayland ya da Linux GPU'lu makinede gerçek donanım ölçümü yok; R-mac / R-win referans makinelerinde ölçüm S12'nin işi.
- İkili boyutu ve strip/LTO ayarları denenmedi.
