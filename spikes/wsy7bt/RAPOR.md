# wsy7bt: UI-S1.5, WPE WebKit sayfası Wayland'de GPUI dokusu olarak

## Soru

plan/03 §5.4, UI-S1.5: WPE WebKit'in çizdiği sayfa, Wayland'de GPUI penceresinin içine doku olarak konabilir mi; tık ve yazı sayfaya ulaşır mı? Maddenin başlığındaki yol dmabuf → GPUI dokusu. Yazılı devam/dur kararı. Bu bir yoklama: soruyu yanıtlayan en küçük kod.

## Kısa yanıt

**Dur değil. Gösterilen yalnız SHM yedek yolu. WPE, 3.0 sonrası için aday olarak kalıyor. Sahip kararı 30 değişmiyor** (`plan/13-sahip-kararlari.md:38`: "3.0'da XWayland. WPE denemesi 3.0'dan sonra."). Dokulu ada tasarımı için yapım kararı, iki şey bilinmeden verilmemeli: GPU'lu donanımda bir dmabuf denemesi ve GPUI'ye içe aktarma maliyeti.

Gösterilenler (koşu 51701819064, kod 2435a45, x64 ve arm64; headless mutter ve kwin):

- **Pencere ve kareler.** GPUI yalnız Wayland arka ucuyla açılıyor, X sunucusu yok. Sayfa WPE'den **SHM karesi** olarak geliyor, CPU'da kopyalanıp GPUI'nin görüntü atlasına `RenderImage` olarak konuyor ve çiziliyor.
- **Ekran (mutter).** Compositor'un ekranında sayfanın renkleri yerinde.
- **Girdi (mutter).** Tık doğru koordinatta sayfaya ulaşıyor, yazı alana düşüyor.

Gösterilmeyenler:

- **dmabuf.** Varsayılan kip bunu hiç istemiyor (aşağıda). `--export egl` ile yapılan tek denemede web süreci linux-dmabuf'u görüyor ama yazılım çiziminde kullanmıyor, wl_shm'e dönüyor. Bu koşucularda tek bir dmabuf bile oluşmadı.
- **Sıfır kopya.** GPUI 0.3.0'ın Linux'ta dış doku alan herkese açık bir API'si yok.
- **plan/03 §5.4'ün andığı WPEPlatform API'si.** Debian paketinde yok.
- **plan/03:718'in andığı asıl risk.** IME ve erişilebilirlik iletimi bu maddede yok.

## Ubuntu 24.04 ve 26.04 depolarında WPE WebKit yok

Ubuntu 24.04 ve 26.04 arşivlerinde (main, universe, restricted, multiverse) `libwpe`, `wpebackend`, `wpewebkit` adlı hiçbir paket yok. Debian trixie'de üçü de var. Ham sorgu çıktısı: `logs/apt-wpe-query.txt`. Yerelde, Docker imajlarında alındı (2026-12-25, arm64); CI değil. Gözden geçiren aynı sonucu amd64'te de buldu.

| dağıtım | `apt-cache search --names-only "libwpe\|wpebackend\|wpewebkit"` |
|---|---|
| Ubuntu 24.04.5 LTS | boş |
| Ubuntu 26.04.1 LTS | boş |
| Debian 13 trixie | libwpe-1.0 1.16.2, libwpebackend-fdo-1.0 1.16.0, libwpewebkit-2.0 2.48.3 |

Bu yüzden iş, koordinatör onayıyla aynı ücretsiz Ubuntu koşucularında `debian:trixie@sha256:db311a28…` kabının içinde koştu. Debian paketinde WPEPlatform (`wpe-platform-2.0`) derlenmemiş. Yol eski API: libwpe + WPEBackend-fdo, "exportable" görünüm arka ucu.

**Açık soru (bu maddede çözülmedi):** Ubuntu'da dağıtım ne gerektirir? Seçenekler: kendi WPE derlememiz, uygulamayla birlikte vermek (LGPL yükümlülükleri ve güvenlik güncellemeleriyle), Flatpak ya da başka bir yol.

## dmabuf: varsayılan kip istemiyor, tek deneme nerede duruyor

**Varsayılan (SHM) kip dmabuf hakkında hiçbir şey söylemez.** `shim/wpe_shim.c`, varsayılan olarak `wpe_fdo_initialize_shm()` çağırıyor. WPEBackend-fdo 1.16.0 bu kipte yalnız SHM uygulamasını kuruyor; web sürecine linux-dmabuf hiç sunulmuyor ve yalnız SHM tamponu dışa aktarılıyor. Bu, GPU'lu ya da GPU'suz her makinede böyle. İlk raporun "WPE kareleri SHM olarak verdi, başka dışa aktarma yolu gelmedi" cümlesi yanlış bir nedene dayanıyordu; düzeltildi.

**Tek deneme: `--export egl`, CI oturumu `egl-kwin`.** Bulunan bir sınırın yanlışlıkla aşılmaması için deneme `wpe_fdo_initialize_for_egl_display()` çağırıyor, Mesa'nın yüzeysiz (surfaceless) EGL ekranıyla. dmabuf'un geleceği kip bu. Gelen her şey raporlanıyor. Bir dmabuf gelirse boyutu, fourcc'si, modifier'ı ve düzlemleri yazılıyor ve tamponun elimizde olduğu not ediliyor. GPUI'ye içe aktarma yok. Sonuç, iki mimaride aynı (`logs/run-51701819064/<hedef>/run/egl-kwin/egl.txt` ve `wayland-debug.txt`):

1. **EGL ekranı.** Yüzeysiz ekran açıldı: EGL 1.5, Mesa.
   - Var: `EXT_image_dma_buf_import` ve `EXT_image_dma_buf_import_modifiers`.
   - Yok: `WL_bind_wayland_display`, `MESA_image_dma_buf_export`, `MESA_drm_image`.
2. **WPEBackend-fdo ekranı kabul etti** (`wpe_fdo_initialize_for_egl_display` true döndü).
3. **Web sürecine linux-dmabuf sunuldu.** İç içe ekran, web sürecine `zwp_linux_dmabuf_v1` (sürüm 3) sundu. SHM kipinde bu global yok; yerel karşılaştırmada görüldü.
4. **Web süreci dmabuf'u bıraktı.** Web sürecindeki Mesa EGL nesneye bağlandı ve 104 format/modifier satırı aldı. Sonra nesneyi yok etti (`zwp_linux_dmabuf_v1.destroy`), hiç `create_params` / `zwp_linux_buffer_params` göndermedi ve `wl_shm.create_pool` ile SHM havuzu açtı. Satırların kuyruk adı `mesa egl swrast display queue`, yani yazılım yolu. Önce donanım ekranını deneyip (aynı bağlan ve yok et) yazılıma düştüğü de görülüyor.
5. **Kareler yine SHM geldi.** x64'te 608, arm64'te 607 karenin hepsi `export_shm_buffer` ile geldi. `export_dmabuf_resource` ve `export_buffer_resource` hiç çağrılmadı.

**Nerede duruyor:** dmabuf, web sürecindeki Mesa istemcisinde duruyor. Koşucuda `/dev/dri` yok (render node yok), Mesa'nın yazılım sürücüsü dmabuf ayıramıyor ve wl_shm kullanıyor. Bir render node'lu (GPU'lu) makinede Mesa'nın aynı yerde dmabuf seçip seçmeyeceği burada gösterilemez. Gösterilen yalnız, WPEBackend-fdo'nun bu paketlerle EGL kipine geçebildiği ve linux-dmabuf'u sunduğu.

Not: aynı izde GPUI'nin kendi sunumu da (`mesa vk display queue`, lavapipe) wl_shm havuzlarıyla gidiyor. Yani bu koşucularda zincirin hiçbir halkasında GPU belleği yok.

## Oturum başına durum (koşu 51701819064, kod 2435a45)

| oturum | x64 | arm64 | ne denetlendi |
|---|---|---|---|
| wayland-mutter (mutter 48.7 `--headless --no-x11`) | 23/23 | 23/23 | kareler, GPUI çizimi, ekran görüntüsü pikselleri, `drive.py` hatasız, tık, odak, yazı, temiz çıkış |
| wayland-kwin (kwin 6.3.6 `--virtual`) | 10/10 | 10/10 | kareler, GPUI'nin çizim çağrıları, temiz çıkış (girdi ve ekran görüntüsü yok) |
| egl-kwin (aynı kwin, `--export egl`) | 4/4 | 4/4 | denemenin başlayıp sonucunu bildirmesi, temiz çıkış. dmabuf'un gelmesi denetim değil; sonuç yukarıda |

Denetimlerin tam listesi ve çıktısı: `logs/run-51701819064/<hedef>/run/<oturum>/checks.txt`. mutter için kısaca:

- Uygulama `DISPLAY` boşken başladı ve GPUI yalnız Wayland arka ucuna izinliydi.
- WPE görünümü kuruldu, sayfa "ready" dedi, SHM karesi geldi, GPUI en az 10 kare çizdi. Son kare pencere boyunda: 1280x800.
- ScreenCast (PipeWire) ile alınan ekran görüntüsünde üç piksel tam beklenen renkte: (640,50) kırmızı 229 72 77, (640,150) yeşil 48 164 108, (640,500) mavi 62 99 221.
- RemoteDesktop ile (640,500)'e tık:
  - GPUI tıkı (640,500)'de gördü, sayfa da (640,500)'de gördü.
  - Hedef giriş alanıydı ve odak alana geçti.
- 7 tuş basıldı: GPUI 7 `key_down` gördü, alanın değeri "merhaba" oldu. Yazı `shot-after.png`'de görülüyor.
- Çıkış kodu 0, web süreci çökmedi, panik yok.

GPUI'nin kullandığı bağdaştırıcı artık günlükte (`"event":"gpu"`): `llvmpipe (LLVM 19.1.7)`, `software: true`, Mesa 25.0.7. x64'te 256 bit, arm64'te 128 bit.

## CI koşuları (yalnız bitmiş koşular)

| koşu | commit | sonuç | bu raporda |
|---|---|---|---|
| [51691287025](https://github.com/denizgolbas/faustian/actions/runs/51691287025) | c1ca0ed | iki iş de başarılı | ilk sürüm; sayıları artık kullanılmıyor (GPUI'nin odaksız pencere sınırı açıktı) |
| [51701819064](https://github.com/denizgolbas/faustian/actions/runs/51701819064) | 2435a45 | iki iş de başarılı | bütün sayılar ve sonuçlar bundan |

İki koşunun ham çıktısı commit'lendi: `logs/run-51691287025/` ve `logs/run-51701819064/`. Her birinde şunlar var:

- `job-logs.txt`: iki işin tam günlüğü, kurulan paket sürümleri dahil.
- `<hedef>/packages.txt`: çekirdek ve `dpkg-query -W`.
- `<hedef>/run/<oturum>/`: `run.jsonl`, `checks.txt`, `numbers.txt`, compositor günlükleri, mutter'ın `shot.png` ve `shot-after.png` dosyaları. `egl-kwin` için ayrıca `egl.txt` ve `wayland-debug.txt`.

Sürümler:

- WebKit 2.48.3, libwpe 1.16.2, WPEBackend-fdo 1.16.0
- mutter 48.7, kwin 6.3.6, Mesa 25.0.7, PipeWire 1.4.2
- çekirdek 7.0.0-1020-azure
- GPUI 0.3.0, Rust 1.100.1

## Yerel koşular (CI değil)

Docker'da (arm64, aynı trixie imajı, `ci/Dockerfile`) yalnız geliştirme için koşuldu. Buradan sayı alınmadı. Yerelde görülüp düzeltilenler:

- **İlk tuş kayboluyor.** mutter'ın sanal klavyesinden gelen ilk tuş istemciye ulaşmadı. Çözüm: yazmadan önce bir Shift basışı.
- **Mutlak imleç hareketi işe yaramadı.** Akış üzerinden mutlak hareket imleci oynatmadı. Bunun yerine sol üste itip göreli hareket kullanıldı.
- **kwin açılmadı.** `kwin_wayland` dosyası `cap_sys_nice` taşıyor; kapta `--cap-add SYS_NICE` gerekiyor.
- **kwin'den ekran görüntüsü alınamıyor.** ScreenShot2 OpenGL birleştirme istiyor; DRM aygıtı yokken kwin QPainter'a düşüyor.
- **Weston denendi, bırakıldı.** Headless ve VNC arka uçlarında istemci bağlanmadan `wl_seat` yok. GPUI 0.3.0 `wl_seat` olmadan açılırken paniğe düşüyor.

## Ne yapıldı

- `crates/s1-wpe-probe/shim/wpe_shim.c` bizim küçük C katmanımız (MIT). WPE'ye kod kopyalanmadı, yalnız başlıklarına karşı derleniyor ve dinamik bağlanıyor.
  - **SHM kipi (varsayılan):** `wpe_fdo_initialize_shm()` + `wpe_view_backend_exportable_fdo_create()`. Her kare `export_shm_buffer` ile geliyor; baytlar eşzamanlı olarak Rust'a veriliyor, sonra tampon bırakılıp `frame_complete` gönderiliyor.
  - **EGL kipi (`--export egl`):** yukarıdaki deneme.
  - WPE kendi iş parçacığında, GLib varsayılan döngüsünde koşuyor. GPUI'den gelen olaylar oraya bir idle kaynağıyla aktarılıyor.
- `src/app.rs`:
  - Tam ekran tek bir GPUI penceresi açılıyor; içeriği yalnız sayfa.
  - Her yeni kare sıkı BGRA'ya kopyalanıp `RenderImage` yapılıyor ve `img()` ile 1:1 çiziliyor. Eski görüntü `drop_image` ile atlastan düşürülüyor.
  - Fare (bas, bırak, hareket; basılı düğme hareketle de gidiyor) ve tuşlar (keysym) libwpe olayı olarak WPE'ye gidiyor.
  - `inactive_frame_interval: None` (aşağıda).
- `build.rs`:
  - Shim yalnız pkg-config `wpe-webkit-2.0`'ı bulursa derleniyor. Başka yerde ikili, bunu söyleyip 3 ile çıkan bir kütük (stub).
  - `FAUSTIAN_REQUIRE_WPE=1` verilirse WPE'nin yokluğu derleme hatası oluyor.
- `ci/run.sh`, `ci/drive.py`: oturumları başlatıp denetimleri koşan sürücü.
- `.github/workflows/s1-wpe-probe.yml`:
  - Digest ile sabitlenmiş Debian trixie kabında, x64 ve arm64.
  - Eylemler SHA ile sabitli, `contents: read`, `paths:` süzgeci var.
  - Concurrency grubunu yalnız pull_request koşuları paylaşıyor (cancel-in-progress ile). v3'e her push kendi grubunda koşuyor.

## mutter'daki kare hızı farkı: GPUI'nin odaksız pencere sınırı

İlk koşuda mutter altında GPUI saniyede yalnız 23–27 yeni kare gösterdi; kwin'de 52–60. İlk raporda neden olarak sanal monitörün kare hızı, yazılım çizimi ve ScreenCast sayılmıştı. ScreenCast adayı yanlıştı, kaldırıldı.

**Neden:** GPUI 0.3.0, odaksız bir pencerenin kare aralığını varsayılan olarak yaklaşık 30 fps ile sınırlıyor (`gpui-0.3.0/src/platform.rs:3034`, `inactive_frame_interval: Some(33_333 µs)`). Wayland'de "etkin", klavye odağı demek. Headless mutter'da pencerenin odağı yalnız `drive.py`'nin RemoteDesktop oturumu (sanal klavyesiyle) varken oluyor.

**Düzeltme (2435a45):** pencerede `inactive_frame_interval: None` ayarlandı, `paint` olayı `active` bayrağını da yazıyor. Yeni koşuda mutter'da pencere çizimlerin çoğunda yine odaksız: x64'te 1681 çizimin 74'ünde, arm64'te 1022'nin 47'sinde etkin. Ama artık sınır yok:

- x64'te saniyede 57.6 çizim.
- arm64'te 34.5. Kalan fark, arm64 koşucusundaki yazılım birleştirmesi.

Dokulu bir ada da bu sınırı miras alır; seçenek değiştirilmezse odaksızken ~30 fps'e iner.

## Ölçümler (koşu 51701819064, kod 2435a45)

Her oturum yaklaşık 30 s koştu. Sayfa her animasyon karesinde bir sayaç yeniliyor; bu da sürekli kare üretiyor. Tüm değerler yazılım çizimiyle, GPU'suz. p95 her hücrede en yakın sıra yöntemiyle: n öğeli sıralı listede ⌈0.95·n⌉'inci öğe.

| | x64 mutter | x64 kwin | arm64 mutter | arm64 kwin |
|---|---|---|---|---|
| WPE'nin verdiği kare/s | 61.1 | 62.0 | 59.9 | 61.4 |
| sayfanın rAF/s (medyan) | 62 | 63 | 60 | 62 |
| GPUI'nin yeni kare aldığı çizim/s | 57.6 | 59.8 | 34.5 | 49.9 |
| gösterilen / gelen kare | 0.93 | 0.96 | 0.57 | 0.81 |
| pencere etkin olan çizimler | 74 / 1681 | 1781 / 1781 | 47 / 1022 | 1488 / 1488 |
| kare kopyası 1280x800, µs (medyan / p95 / en çok) | 318 / 365 / 3351 | 315 / 424 / 9347 | 162 / 227 / 3919 | 153 / 204 / 2177 |
| dışa aktarımdan GPUI `render`'a, µs (medyan / p95) | 3162 / 13327 | 5104 / 15481 | 5342 / 15758 | 5103 / 15943 |
| `RenderImage` sarma, µs (medyan) | 4 | 4 | 4 | 4 |
| başlangıçtan ilk GPUI çizimine, ms | 1010 | 362 | 605 | 315 |
| tıktan sayfanın yanıtına, µs (tek örnek) | 1291 | – | 23545 | – |
| tuştan sayfanın `input` olayına, µs (medyan / en çok, n=7) | 1998 / 16800 | – | 1950 / 23726 | – |

Okurken:

- **Atlasa yükleme süresi tabloda yok.** "Kare kopyası" yalnız SHM'den Rust belleğine kopyadır. "Sarma" yalnız `RenderImage` yapımıdır. Asıl doku yüklemesi GPUI'nin çizimi içinde ve ölçülmedi.
- **"Çizim" `render()` içinde sayılıyor, ekrana sunumda değil.** Ekrandaki piksel kanıtı yalnız mutter'ın ekran görüntüsü.
- **Kopya süresi koşucuya bağlı olabilir.** x64'teki kopya süresi ilk koşudakinin (155 µs medyan) yaklaşık iki katı. Bu koşunun x64 koşucusunda llvmpipe 256 bit. İlk koşu bağdaştırıcıyı günlüğe yazmıyordu, bu yüzden bir donanım farkı doğrulanamıyor. Buradan bir donanım iddiası çıkarılmamalı.
- **Girdi sayıları tek koşuluk.** Tık için birer örnek, tuş için yedişer örnek var. Kabaca "milisaniyeler" demekten öteye taşımaz.

## Yazılım çizimi gerçek bir GPU hakkında neyi söyleyemez

- **dmabuf.** Render node'lu bir makinede web sürecindeki Mesa'nın EGL kipinde dmabuf seçip seçmediği, hangi format ve modifier'la geldiği. Bu koşucularda zincir, web sürecindeki Mesa'da wl_shm'e dönüyor.
- **Sıfır kopya içe aktarma.** GPUI 0.3.0'da Linux için herkese açık dış doku API'si yok:
  - `ImageSource` yalnız CPU görüntüsü alıyor.
  - `surface()` ve `paint_surface` yalnız macOS/iOS'ta var.
  - wgpu çizicisi surface toplu işlerini yok sayıyor.

  Dmabuf'u wgpu/Vulkan dokusu olarak içe almak GPUI'de değişiklik ister. Ne kadar iş olduğuna bakılmadı.
- **Gerçek kopya ve yükleme maliyeti.** CPU kopyası ve atlas yüklemesi, GPU'lu bir sistemde başka dağılır. Kopya piksel sayısıyla doğrusal büyür; HiDPI ölçülmedi.
- **Kare hızı ve gecikme.** llvmpipe/lavapipe ile ölçülenler GPU sürücüsüyle karşılaştırılamaz.
- **Sürücüye özgü sorunlar.** NVIDIA, açık kaynak sürücüler, eşzamanlama (explicit sync) gibi konulara hiç değinilmedi.

## Bulgular

1. **SHM yedek yolu kararlı.** Yazılım çizimiyle WPE → SHM → CPU kopyası → GPUI `RenderImage` yolu iki mimaride ve iki compositor'da çalıştı. Web süreci çökmesi ya da panik görülmedi.
2. **EGL kipi bu paketlerle istenebiliyor.** WPEBackend-fdo 1.16.0 yüzeysiz Mesa ekranını kabul edip web sürecine linux-dmabuf sunuyor. Yazılım çiziminde web süreci bunu kullanmıyor.
3. **Koordinat eşlemesi 1:1 doğru** (ölçek 1.0; HiDPI denenmedi).
4. **GPUI'nin odaksız pencere sınırı.** GPUI, odaksız pencereyi varsayılan olarak ~30 fps ile sınırlıyor. Ada için `inactive_frame_interval` bilinçli seçilmeli.
5. **GPUI 0.3.0 `wl_seat`'i olmayan compositor'da açılmıyor** (Weston headless). Yalnız test altyapısını etkiler.
6. **Ubuntu'da WPE paketi yok.** Dağıtım maliyeti açık soru.

## d264ax (S1 raporu) için sınırlar

Koordinatör bunları d264ax maddesine taşıyacak:

1. **Gösterilen:** SHM kareleri, CPU kopyası, eski libwpe + WPEBackend-fdo API'si, yazılım çizimi, Debian trixie kullanıcı alanı.
   - dmabuf, varsayılan kipte istenmedi.
   - Tek EGL denemesinde dmabuf sunuldu ama yazılım çiziminde web süreci wl_shm'e döndü; hiç dmabuf oluşmadı.
   - GPUI 0.3.0'ın Linux'taki herkese açık API'siyle sıfır kopya içe aktarma mümkün değil.
2. **WPEPlatform.** plan/03 §5.4'ün andığı WPEPlatform API'si Debian paketinde yok ve denenmedi.
3. **Denenmeyenler.** IME, erişilebilirlik, kaydırma, pano, imleç biçimi, sürükleme, tuş değiştiricileri ve donanım tuş kodları (Ctrl+C sayfaya ulaşmaz), HiDPI (imleç mantıksal, görünüm fiziksel pikselde; ölçek ≠ 1'de tık kayar), yeniden boyutlandırma.
4. **Kanıt yalnız mutter'da.** Girdi ve ekrandaki pikseller yalnız mutter altında kanıtlı. kwin'de kareler ve GPUI'nin çizim çağrıları kanıtlı.
5. **Gerçek donanım için kare hızı ya da gecikme iddiası yok.** "GPUI mutter'da karelerin üçte birini gösteriyor" taşınmamalı. Taşınacak olan: GPUI odaksız pencereyi varsayılan olarak ~30 fps ile sınırlıyor; dokulu ada da seçenek değiştirilmezse bunu miras alır.
6. **Ölçülmeyen maliyetler.** Kare başına atlas yükleme maliyeti ölçülmedi. Kopya piksel sayısıyla büyür. Probe `frame_complete`'i sunumdan önce gönderiyor (geri basınç yok); bir ürün sunumdan sonra göndermeli.
7. **Ubuntu.** 24.04 ve 26.04'te WPE paketi yok. Dağıtmak, WPE WebKit'i LGPL yükümlülükleri ve güvenlik güncellemeleriyle birlikte vermek demek. Açık.
8. **Kum havuzu.** CI'da WebKit'in kum havuzu kapalıydı (`WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1`, `ci/run.sh`): kapta kök olarak bubblewrap ad alanları kurulamıyor. Bir ürün kum havuzunu açık tutar; kum havuzlu koşu denenmedi.
9. **Sahip kararı 30 duruyor:** 3.0'da XWayland, WPE 3.0'dan sonra.
10. **Gözden geçirenin denenmemiş fikri.** `gpui::Window` ham pencere tutamağı veriyor. WPE'nin dmabuf'larıyla beslenen bir `wl_subsurface`, GPUI'yi değiştirmeden sıfır kopya verebilir; ama bindirme (overlay) kuralı sürer.

## Lisans

- **Yeni crate yok.** `cc` (MIT/Apache-2.0), `pkg-config` (MIT/Apache-2.0) ve `image` (MIT/Apache-2.0) zaten `Cargo.lock`'taydı. `cargo deny check licenses bans sources` geçiyor. `deny.toml` değişmedi.
- **Sistem kütüphaneleri.** Hepsi Debian paketlerinden geliyor ve yalnız dinamik bağlanıyor; depoya kod kopyalanmadı. Ham döküm: `logs/wpe-licences.txt`.
  - WPE WebKit: ağırlıkla LGPL-2/2.1+ ve BSD.
  - libwpe: BSD-2-clause, LGPL-2+.
  - WPEBackend-fdo: BSD-2-clause, Expat, NTP.
  - EGL için libglvnd'nin `libEGL`'i, Mesa ile.
- **WebKit copyright dosyasındaki GPL kayıtları.** Kaynak paketteki şu dosyalara ait:
  - çift lisanslı (GPL-2+ veya LGPL-2.1+ veya MPL-1.1) dosyalar;
  - Bison istisnalı üretilmiş ayrıştırıcılar;
  - ANGLE'ın GPL-3+ Bison iskeletleri (derleme aracı).

  Hiçbiri depoya girmiyor.

## Denenmeyenler

- GPU'lu bir makinede EGL kipi ve GPUI'ye sıfır kopya içe aktarma.
- WPEPlatform (WPE 2.0 platform API'si): Debian paketinde kapalı.
- Yukarıdaki d264ax listesinin 3. maddesindeki girdi ve çizim konuları.
- kwin'de girdi (fake_input veya EIS) ve kwin'de ekran görüntüsü.
- Ubuntu'da herhangi bir koşu.

## Kabul

- [x] UI-S1.5: sayfa doku olarak çiziliyor, tık ve yazı ulaşıyor; yazılı devam/dur kararı.

  Sınırı:
  - **dmabuf gösterilmedi.** Kareler SHM artı CPU kopyası. EGL denemesinde web süreci wl_shm'e döndü.
  - **Sıfır kopya gösterilmedi.** GPUI 0.3.0'da Linux için herkese açık dış doku içe aktarma API'si yok.
  - **Ortam.** Debian trixie kullanıcı alanı, Ubuntu koşucusu çekirdeği, yazılım çizimi, GPU yok.
  - **Yalnız mutter.** Tık, yazı ve ekrandaki piksel kanıtı yalnız mutter'da.

## Yeniden koşmak için

CI: PR'da ya da `workflow_dispatch` ile `s1-wpe-probe` iş akışı.

Yerelde (Docker, headless; ekranda pencere açılmaz):

```sh
docker build -t faustian-s1-wpe-probe -f crates/s1-wpe-probe/ci/Dockerfile crates/s1-wpe-probe/ci
docker run --rm --cap-add SYS_RESOURCE --cap-add SYS_NICE -v "$PWD":/work \
  -e CARGO_TARGET_DIR=/tmp/target -e FAUSTIAN_REQUIRE_WPE=1 faustian-s1-wpe-probe bash -c \
  'cargo build --locked --release -p s1-wpe-probe &&
   crates/s1-wpe-probe/ci/run.sh /tmp/target/release/faustian-wpe-probe /tmp/out/run'
```

Yalnız EGL denemesi: `run.sh <ikili> <çıktı> egl-kwin`.
