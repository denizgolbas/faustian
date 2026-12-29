# ED-S4-13: GPUI girişte çizebiliyor mu, ve tuş → sunum: rapor (j42x8a)

Kaynak: plan/04-editor-core-deep.md §5.1 ve ED-S4-13. Kabul ölçütü: "Written answer: can GPUI present from the input handler on each OS, and if not, how big is the patch? Key→present p50/p95 at 120 Hz and 60 Hz, using OS timestamps from the S12 harness".

Okunan kod: crates.io'daki GPUI 0.3.0 crate'leri (`gpui`, `gpui_platform_macos`, `gpui_platform_apple`, `gpui_platform_windows`, `gpui_renderer_d3d11`, `gpui_platform_linux`, `gpui_renderer_wgpu`). Hepsi Apache-2.0. Kod yalnız okundu ve kendi sözlerimle anlatıldı; bu depoya hiçbir satırı alınmadı. Satır numaraları o sürümün dosyalarına göre.

## Kısa yanıt

| işletim sistemi | girişte çizim bugün | tuş neyi bekliyor | gereken yama |
|---|---|---|---|
| **macOS 14+** | **Var.** Tuş işleyicisi kareyi aynı çağrı içinde çizip sunuyor. | Yalnız aynı yenileme içindeki ikinci tuş, bir sonraki `CADisplayLink` tick'ini bekliyor. | **Yok.** |
| macOS 13 ve öncesi | Yok. | `CVDisplayLink` tick'i. | ~30–50 satır. Ürün macOS 14+ hedefliyorsa gerekmez. |
| **Windows** | **Yok.** | Vsync iş parçacığı: `DwmFlush` → `RedrawWindow` → `WM_PAINT`. | **~60–100 satır.** |
| **Linux X11** | **Yok.** | vblank'e bağlı olmayan bir zamanlayıcı (ekranın yenileme aralığında). | **~40–80 satır.** |
| Linux Wayland | Neredeyse var: boşta, girişten hemen sonraki olay döngüsü turunda çiziyor. | Yalnız bir önceki karenin `wl_surface.frame` cevabı beklenirken. | Gerek yok; erken çizim bileşiğin (compositor) hızını bozar. |

Ölçüm: macOS, GitHub'ın Intel koşucusu, işletim sistemi zaman damgalarıyla, **30 Hz**'de. Ayrıntı aşağıda, "Ölçüm" bölümünde.
- tek tuş → sunuldu: p50 **33,8** / p95 **37,5** ms;
- aynı yenilemedeki ikinci tuş → sunuldu: p50 **68,6** / p95 **77,3** ms (bir yenileme fazladan).
- 120 Hz: **ölçülemedi, ekran yok.** 60 Hz: **ölçülemedi, ekran yok.**
- arm64: **sunum zamanı ölçülemedi (paravirt Metal).**

## Bütün işletim sistemlerinde ortak yol (`gpui`)

- Platform bir girişi `on_input` geri çağrısıyla veriyor (`window.rs:2582`). GPUI onu `Window::dispatch_event` ile bir App güncellemesinin içinde işliyor (`window.rs:6605`).
- Görünüm `cx.notify()` derse pencere kirli işaretleniyor (`app.rs:3444` → `WindowInvalidator::invalidate_view`, `window.rs:177`). İlk değişiklikte platformun "kare uyandırıcısı" (`frame_waker`) çağrılıyor (`window.rs:196`).
- Güncellemenin sonunda `flush_effects`, kirli her pencere için `platform_window.schedule_frame()` çağırıyor (`app.rs:2455–2459`).
- **Çizim ve sunum yalnız platformun `on_request_frame` geri çağrısının içinde oluyor** (`window.rs:2192–2433`): önce `window.draw(cx)`, hemen ardından `window.present()` (`window.rs:2372`, `:2374`); `present()` platform penceresinin `draw(scene)`'ini çağırıyor ve GPU'ya sunum orada gidiyor (`window.rs:4393`).
- O geri çağrının içinde `FramePacer` kareyi erteleyebiliyor (`window.rs:2288`), ama yalnız bir alt aralık konmuşsa: pencere etkin değilken, düşük güç kipinde ya da ısıl kısmada.
- **Yani GPUI'nin çekirdeğinde "girişte çiz" diye bir şey yok.** Bir tuşun erken kare alıp almadığı tamamen platformun, istek-kare geri çağrısını girişin yolundan mı yoksa `schedule_frame` ve kare uyandırıcısından sonra bir tick'te mi çağırdığına bağlı.

## macOS (`gpui_platform_macos`, `gpui_platform_apple`)

- **Tuş girişi:** `keyDown:` → `handle_key_down` (`window.rs:2907`), `performKeyEquivalent:` → `handle_key_equivalent` (`:2891`). İkisi de `handle_key_event`'e gidiyor (`:2980`). IME dizgisi uygulanıyorsa tuş önce `inputContext`'e gidiyor ve `insertText:` (`:3882`) aynı `keyDown` içinde çalışabiliyor.
- **Tick:** macOS 14 ve sonrasında görünüm başına bir `CADisplayLink` (`window.rs:1148–1170`, sürüm denetimi `is_macos_version_at_least(14)`); geri çağrısı `display_link_frame` (`:3761`). Daha eski sürümlerde `CVDisplayLink` (`display_link.rs`).
- **Girişte çizim zaten var:** `handle_key_down`, `handle_key_event`'ten hemen sonra `draw_after_input`'u çağırıyor (`window.rs:2909`). Tuş işlendiyse `handle_key_equivalent` de çağırıyor (`:2902`). `draw_after_input` (`:3786`) istek-kare geri çağrısını **tuş işleyicisinin içinde, eşzamanlı** çalıştırıyor: kare çiziliyor ve `MetalRenderer::draw` ile sunuluyor (`metal_renderer.rs:461`).
- **Koşulları** (`display_link.rs:164–197`, `:250–266`):
  - Kaynak `CADisplayLink` olmalı: `CVDisplayLink` kaynağında hemen dönüyor (`window.rs:3790`).
  - GPUI bu tick'te bir kare istemiş olmalı (`has_pending_wake`).
  - `can_draw_early`: bağlantı etkin, yani pencere görünür ve izinli, **ve son tick'ten beri sunum yapılmamış.** `did_present()` her sunumda işaretleniyor (`window.rs:2253`), tick başında siliniyor.
  - Sonuç: **yenileme başına en çok bir erken sunum.** Aynı yenileme içindeki ikinci tuş bir sonraki tick'i bekliyor. `keyUp:` ve fare erken çizmiyor.
- **Sunum kipi:**
  - `CAMetalLayer`, `maximumDrawableCount = 3` (`metal_renderer.rs:199`).
  - `displaySyncEnabled` hiç değiştirilmiyor, yani vsync açık. `nextDrawable()` (`:478`) üç drawable da kullanımdaysa bekleyebiliyor.
  - Normal yol `presentDrawable` + `commit` (`:506–507`). `presentsWithTransaction` yalnız `displayLayer:` ve pencere etkinleşmesinde kullanılıyor (`:501–504`).
  - Katman, saydamlık ve yerel görünüm yoksa opak; sistem doğrudan ekrana sunabilir (`:198`, `:473–476`).
  - Girişin hemen ardından yapılan sunum bir sonraki yenilemede görünebilir. Koşucuda ölçülen: sunum çağrısından yaklaşık bir yenileme aralığı sonra ("Ölçüm").
- **Yama:** macOS 14+ için gerek yok. macOS 13 ve öncesi için erken çizim `CVDisplayLink` yoluna, "son `step`'ten beri sunuldu" bayrağıyla taşınabilir: `window.rs` ve `display_link.rs`'te ~30–50 satır. Risk: bayrak yanlışsa bir yenilemede iki sunum. `CVDisplayLink` başka bir iş parçacığında çalıştığı için bunu yanlış yapmak daha kolay.

## Windows (`gpui_platform_windows`, `gpui_renderer_d3d11`)

- **Tuş girişi:**
  - `WM_KEYDOWN` ve `WM_SYSKEYDOWN` mesaj döngüsünde, pencere yordamından önce yakalanıyor: `translate_accelerator` (`platform.rs:614–620`, `:1211`) → `handle_keydown_msg` (`events.rs:430`).
  - İşlenmezse `TranslateMessage` bir `WM_CHAR` gönderiyor → `handle_char_msg` (`events.rs:474`).
  - IME: `WM_IME_COMPOSITION` → `handle_ime_composition` (`events.rs:728`).
- **Kare istenmiyor:** Windows penceresi `schedule_frame`'i ve `frame_waker`'ı geçersiz kılmıyor; `gpui`'deki boş varsayılanlar kullanılıyor (`gpui/src/platform.rs:1355`, `:1418`). Giriş yolunda kare isteyen hiçbir şey yok.
- **Tick:** bir "VSyncProvider" iş parçacığı (`platform.rs:466–515`) `DwmFlush()` ile bekliyor (`vsync.rs:36–58`; olmazsa bir aralık uyuyor). Her bekleyişten sonra bütün pencerelere `RedrawWindow(RDW_INVALIDATE)` diyor (`platform.rs:511`). Bu `WM_PAINT` → `handle_paint_msg` → `draw_window` (`events.rs:1374`) → istek-kare geri çağrısı (`:1413`).
- **Sunum kipi:**
  - `Present(0, 0)` (`directx_renderer.rs:318`).
  - `DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL`, 3 arabellek (`:1768`).
  - Varsayılan olarak DirectComposition (`CreateSwapChainForComposition`, `:1413`).
  - DWM altında eşzaman aralığı 0 olan bir flip sunumu bir sonraki bileşimde görünüyor. Tearing bayrağı yok, yani yırtılma yok.
  - Bugün çizim ancak `DwmFlush` döndükten, yani bir bileşimden hemen sonra başlıyor. Okuduğum koda göre (ölçmedim), bir tuş girişte çizilseydi göreceği bileşimden genellikle bir sonrakinde ekrana çıkıyor.
- **Yama, ~60–100 satır** (`platform.rs` mesaj döngüsü ve vsync iş parçacığı, `events.rs`, `window.rs`):
  - Bir tuş, `WM_CHAR` ya da IME sonucu işlendikten sonra, kuyrukta o pencere için bekleyen bir `WM_CHAR`/`WM_DEADCHAR` var mı diye `PM_NOREMOVE` ile bakılır. Yoksa `draw_window`, pencere yordamının içinden değil, döngüden çağrılır.
  - Pencere başına atomik bir "bu vsync'te sunuldu" bayrağı konur. Vsync iş parçacığı onu tick'te siler, `WindowsWindow::draw` işaretler; yenileme başına en çok bir erken sunum olur.
- **Riskler:**
  - **Çift çizim:** `WM_KEYDOWN`'dan sonra ama onun `WM_CHAR`'ından önce çizilirse eski bir kare gösterilip yeniden çizilir. Bu yüzden çizim `handle_keydown_msg`'in içine konamaz.
  - **IME:** IME penceresinin konumu yeni kareyi izlemeli; `draw_window` `update_ime_enabled`'ı çağırıyor.
  - **Bekleme:** kuyrukta 3 kare varsa `Present` bekleyebilir.
  - **Yeniden girme:** COM ve IME çağrıları çizim sırasında mesaj pompalıyor; `DrawCoordinator` (`events.rs:40–80`) ve `draw_in_progress` bunu zaten kapatıyor.
  - **Güç:** yalnız girişte ve vsync başına en çok bir fazla sunum.

## Linux X11 (`gpui_platform_linux`, `gpui_renderer_wgpu`)

- **Tuş girişi:** calloop'un fd kaynağı (`x11/client.rs:583–598`) → `process_x11_events` (`:658`; XIM süzgeci `:752–800`) → `KeyPress` dalı (`:1153`) → `window.handle_input` (`:1211`).
- **Kare istenmiyor:** X11'de de `schedule_frame` ve `frame_waker` geçersiz kılınmıyor.
- **Tick:** pencere başına bir calloop zamanlayıcısı, xrandr'ın bildirdiği yenileme aralığında; varsayılan 60 Hz (`x11/client.rs:2059–2097`). Her tick'te `window.refresh(...)` → istek-kare geri çağrısı. Zamanlayıcı vblank'e bağlı değil; X Present eklentisi kullanılmıyor.
- **Sunum kipi:** `preferred_present_mode: None` (`x11/window.rs:781`), yani FIFO; `desired_maximum_frame_latency: 2`. Arka uçlar Vulkan ve GL.
- **Yama, ~40–80 satır** (`x11/client.rs`, `x11/window.rs`). İki yoldan biri:
  1. Her `process_x11_events` grubunun sonunda, o grupta tuş ya da IME girişi almış pencereler için `refresh(...)` çağırmak. O noktada XIM geri çağrıları da uygulanmış oluyor.
  2. `schedule_frame`'i, Wayland'deki gibi bir calloop `Ping` ile yazmak.

  İkisinde de zamanlayıcının sildiği bir "son tick'ten beri sunuldu" bekçisi gerek.
- **Riskler:**
  - **Bekleme:** FIFO ve gecikme 2 ile bekçisiz fazla bir sunum, ana iş parçacığını bir yenileme kadar bekletebilir.
  - **IME:** XIM sonuçları sonraki bir grupta geliyor.
  - **Bileşik:** X11 altındaki bir bileşiğin (picom, KWin, Mutter) erken sunumu bir sonraki vblank'te gösterip göstermediğini doğrulamadım.

## Linux Wayland (`gpui_platform_linux`)

- **Tuş girişi:** `wl_keyboard::Event::Key` (`wayland/client.rs:2144`) → `handle_input` (`:2263`). Metin girişi `zwp_text_input_v3` `CommitString` ile geliyor (`:2305`).
- **Kare isteği var:** Wayland penceresi `schedule_frame`'i yazıyor (`wayland/window.rs:1061`, `:2116`).
  - Kare döngüsü boşta (`Parked`) ise bir `Ping` atılıyor ve çizim ile sunum, tuş işleyicisi döndükten hemen sonraki calloop turunda yapılıyor. Bu, işleyicinin içinde değil ama bir tick de beklenmiyor.
  - Bir önceki sunum `wl_surface.frame` cevabını bekliyorsa (`AwaitingCallback`), tuş o `done`'u bekliyor (`wayland/client.rs:1724`).
- **Sunum kipi:** `Mailbox`, yoksa FIFO (`wayland/window.rs:596`).
- **Yama:** gerek yok. `frame()`'i doğrudan `handle_input`'tan çağırmak yalnız bir döngü turu (mikrosaniyeler) kazandırır ve istemci ödünçteyken yeniden girme riski getirir. Beklenen bir frame cevabı varken erken çizmek bileşiğin hızına aykırı: Mailbox'ta hiç gösterilmemiş bir arabelleği değiştirir, FIFO'da bekler.

## Ölçüm

**120 Hz: ölçülemedi, ekran yok. 60 Hz: ölçülemedi, ekran yok. arm64: sunum zamanı ölçülemedi (paravirt Metal).** Bütün sunum sayıları Intel koşucusunun 30 Hz'lik sanal ekranında.

Düzenek: `faustian --bench type-present` (S12 düzeneği). Sahne başka bir süreçte, `fa-type-probe`'da açılıyor. Elle başlatılan `.github/workflows/type-present.yml` ile koşuldu ve yalnız GitHub'ın koşucusunda pencere açıyor. Sonda GPUI 0.3.0 ile 480×240'lık bir pencere açıyor; görünüm her tuşta bir sayacı artırıp `cx.notify()` diyor. Her koşuda iki desen var:
- 200 tek tuş, aralarında 30–50 ms;
- 100 kez art arda iki tuş ("patlama"), patlamalar arasında 30–50 ms.

Zamanlar işletim sisteminin saatinden:
- tuş: `NSEvent`'in zaman damgası (`CACurrentMediaTime`);
- sunum çağrısı: GPUI'nin `presentDrawable:` çağrısı;
- sunuldu: Metal'in `presentedTime`'ı.

Hepsi aynı ana bilgisayar saatinde. Bir tuş, onu gösteren ilk kareyle eşleniyor (görünümün çizdiği sayaç ≥ tuşun sırası).

### Intel koşucusu, 30 Hz (52504544167, 5 koşu, #1185'in dalı 880dbb6e)

Koşucu: `Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz, 4 cpus, 14 GB, macOS 15.8.3, x86_64`, "Apple Paravirtualized Graphics Device", 1920×1080, `maximumFramesPerSecond` 30–31. Görülen hız (her karede yeniden çizerken sunulan kareler arası, ortanca): **33,6 ms (29,8 Hz)**. Aşağıdaki her sayı bu hızda.

| tuş | tuş → sunuldu, p50 / p95 (ms, 30 Hz) | tuş → sunum çağrısı, p50 / p95 (ms, 30 Hz) | örnek |
|---|---|---|---|
| tek tuş | **33,8 / 37,5** | 0,6 / 0,9 | 5 × 200 |
| patlamanın 1. tuşu | 34,9 / 70,8 | 0,8 / 32,8 | 5 × 100 |
| **patlamanın 2. tuşu** (aynı yenilemede) | **68,6 / 77,3** | **32,7 / 39,9** | 5 × 100 |

- Sayılar 5 koşunun p50'lerinin ve p95'lerinin ortancası. Koşu başına sayılar `plan/p0/ed-s4-13/intel-52504544167/`'de: `python3 -I plan/p0/ed-s4-13/ozet.py plan/p0/ed-s4-13/intel-52504544167`.
- 5 koşunun hepsinde 400 tuşun 400'ü görünümde sayıldı ve her tuşun karesi sunuldu (`keys_not_presented` 0). 2201 sunum işleyicisinin hiçbiri `presentedTime` 0 vermedi.
- Pencere görünür, anahtar pencere ve örtülmemişti (`occlusionState` 0x2002); uygulama etkindi.
- Koşu başında yük 8,22, 6,27, 6,88, 5,06, 3,39 (4 çekirdek). 2. ve 3. koşunun tek tuş p95'i (47,2 ve 48,6) ötekilerden yüksek.

Okuma:
- **Erken çizim koşucuda çalışıyor.** Tek tuşta sunum çağrısı tuştan 0,6 ms sonra: kare tuş işleyicisinin içinde çiziliyor (`draw_after_input`, yukarıda).
- **Sunum, çağrıdan yaklaşık bir yenileme aralığı sonra.** Tek tuşun sunulması 33,8 ms (p95 37,5), yani yaklaşık bir aralık (33,6 ms). Dağılım dar: tuşun yenileme içindeki yerine bağlı görünmüyor. Bu koşucuda sunum çağrısından ekrana sabit bir yol var gibi; nedeni (paravirt ekran, WindowServer) ölçülmedi.
- **Aynı yenilemedeki ikinci tuş bir yenileme daha bekliyor.** Patlamanın 2. tuşunda sunum çağrısı 32,7 ms sonra geliyor: erken çizim hakkı ilk tuşta kullanıldı, ikinci tuş `CADisplayLink`'in bir sonraki tick'ine kalıyor. Sunulması 68,6 ms, tek tuşun yaklaşık iki katı: **bir yenileme aralığı fazladan**.
- Patlamanın 1. tuşu çoğunlukla tek tuş gibi (p50 34,9). p95'i 70,8: bazen bir önceki tuş aynı yenilemede erken çizim hakkını kullanmış oluyor (tuşlar 30–50 ms arayla, yenileme 33,6 ms).

### arm64 koşucusu: yalnız sunum çağrısı (52477085805, 5 koşu)

Koşucu: `Apple M1 (Virtual), 3 cpus, 7 GB, macOS 15.8.3`, `AppleParavirtCommandBuffer`, `maximumFramesPerSecond` 60. **Sunum zamanı ölçülemedi:** Metal her karenin `presentedTime`'ını 0 verdi (5 koşuda 2493 işleyicinin 2493'ü). Görülen hız da bu yüzden okunamadı; ekranın bildirdiği en yüksek hız 60 Hz.

| tuş | tuş → sunuldu | tuş → sunum çağrısı, p50 / p95 (ms; ekran 60 fps diyor) |
|---|---|---|
| tek tuş | ölçülemedi | 0,7 / 1,4 |
| patlamanın 1. tuşu | ölçülemedi | 0,8 / 1,4 |
| **patlamanın 2. tuşu** | ölçülemedi | **10,2 / 17,9** |

- Burada da tek tuş tuş işleyicisinin içinde çiziliyor (0,7 ms). Patlamanın 2. tuşu bir sonraki tick'i bekliyor; bu bekleme 60 fps'lik bir aralığın (16,7 ms) içinde kalıyor.
- 400 tuşun 400'ü her koşuda sayıldı. Koşu başında yük 68,33'ten 15,65'e iniyordu (3 çekirdek); koşucu işi aldıktan hemen sonraydı.
- Intel'le aynı tabloya konmadı: farklı makine, farklı hız, ve burada sunum yok.

### İlk Intel denemesi (52477089658, kısa: 40 tek, 20 patlama)

Aynı yoldan; tek tuş → sunuldu 31,1 / 37,0 ms, patlamanın 2. tuşu 67,3 / 116,7 ms (30 Hz). Ana set değil; yalnız düzeneğin çalıştığını gösteriyor.

## Sınırlar

- **Koşucu, 120 ya da 60 Hz'lik bir ekran değil.** 120 Hz: ölçülemedi, ekran yok. 60 Hz: ölçülemedi, ekran yok. Intel koşucusunun sanal ekranı 30 Hz (`maximumFramesPerSecond` 31, sunulan kare aralığı 33,4 ms); bütün sunum sayıları bu hızda. Aynı yol 120 Hz'de yenileme aralığını 8,3 ms'ye indirir, ama koşucudaki sayılar 120 Hz'e ölçeklenerek okunmamalı.
- **arm64: sunum zamanı ölçülemedi (paravirt Metal).** macOS 15 arm64 koşucusunda (Apple M1 sanal, `AppleParavirtCommandBuffer`) Metal her karenin `presentedTime`'ını 0 veriyor: 5 koşuda çalışan 2493 sunum işleyicisinin 2493'ü de "hiç gösterilmedi" dedi. Pencere görünür, anahtar pencere ve örtülmemişti (`occlusionState` 0x2002). Bu koşucudan yalnız tuş → sunum çağrısı alınabildi; aşağıda ayrı satırda.
- **Tuş süreç içinden geliyor.** `NSEvent` bu süreçte yapılıp uygulamanın kuyruğuna konuyor; zaman damgası o anın `CACurrentMediaTime`'ı. Klavyenin, HID sürücüsünün ve WindowServer'ın payı sayıda yok. Gerçek bir tuşta bu pay sayıya eklenir.
- **Sondanın görünümü küçük.** Bir sayaç ve bir metin; IME, metin giriş işleyicisi, editörün düzeni ya da sözdizimi yok. Sayı GPUI'nin yolunun tabanı; ürünün editörü bunun üstüne kendi işini ekler.
- **Koşucu sanal ve yüklü.** Yük ortalaması koşuların başında `load.txt`'de.
- **Windows ve Linux ölçülmedi.** Windows'ta sunum zamanı için DXGI'ye bir kanca gerekirdi; bu PR'da denenmedi. Bir sonraki adım: kancasız bir sunum zamanı için takas zincirinin `IDXGISwapChain::GetFrameStatistics`'i (ya da `IDXGIOutput::GetFrameStatistics`), `Present` sayacıyla eşlenerek. Linux koşucusunda ekran Xvfb; vblank yok, sunum zamanı anlamsız.
- **Swizzle yalnız sonda ikilisinde.** `presentDrawable:` yalnız `fa-type-probe` sürecinde sarılıyor; ürünün koduna ve GPUI'ye girmiyor. Sonda CI dışında pencere açmayı reddediyor (çıkış 4; `crates/s4-type-probe/tests/guard.rs`).
