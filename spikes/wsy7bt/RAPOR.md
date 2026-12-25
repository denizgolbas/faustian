# wsy7bt: UI-S1.5, WPE WebKit sayfası Wayland'de GPUI dokusu olarak

## Soru

plan/03 §5.4, UI-S1.5: WPE WebKit'in çizdiği sayfa, Wayland'de GPUI penceresinin içine doku olarak konabilir mi; tık ve yazı sayfaya ulaşır mı? Yazılı devam/dur kararı. Bu bir yoklama: soruyu yanıtlayan en küçük kod.

## Kısa yanıt

**Devam (koşullu).** Yazılım çizimiyle uçtan uca çalışıyor. GPUI yalnız Wayland arka ucuyla açıldı, X sunucusu yok. Sayfa WPE'den SHM karesi olarak geliyor, GPUI'ye `RenderImage` olarak kopyalanıp çiziliyor. Pencere kipi (compositor) ekranında sayfanın renkleri yerinde. Tık doğru koordinatta sayfaya ulaşıyor, yazı alana düşüyor. Bunlar x64 ve arm64'te, headless mutter ve kwin oturumlarında görüldü (koşu 51691287025).

Koşullar ve açık kalanlar:

- **Sıfır kopya (dmabuf) gösterilmedi.** Koşucularda GPU yok. WPE kareleri SHM olarak verdi, başka dışa aktarma yolu hiç gelmedi (`exports_other: 0`). Ayrıca GPUI 0.3.0'ın Linux'ta dışarıdan doku alan herkese açık bir API'si yok. Dmabuf yolu için GPUI'ye ekleme gerekir.
- **IME ve erişilebilirlik bu maddede yok.** Yalnız düz tuşlar (keysym) iletildi.
- **Ubuntu'da WPE paketi yok** (aşağıda ayrı başlık). Ölçülen her şey Debian trixie kullanıcı alanı ile Ubuntu koşucusunun çekirdeğinde koştu. Ubuntu'da çalıştığı iddia edilmiyor.

## Ubuntu 24.04 ve 26.04 depolarında WPE WebKit yok

Ubuntu 24.04 ve 26.04 arşivlerinde (main, universe, restricted, multiverse) `libwpe`, `wpebackend`, `wpewebkit` adlı hiçbir paket yok. Debian trixie'de üçü de var. Ham sorgu çıktısı: `logs/apt-wpe-query.txt`. Bu çıktı yerelde, Docker imajlarında alındı (2026-12-25, arm64); CI değil.

| dağıtım | `apt-cache search --names-only "libwpe\|wpebackend\|wpewebkit"` |
|---|---|
| Ubuntu 24.04.5 LTS | boş |
| Ubuntu 26.04.1 LTS | boş |
| Debian 13 trixie | libwpe-1.0 1.16.2, libwpebackend-fdo-1.0 1.16.0, libwpewebkit-2.0 2.48.3 |

Bu yüzden iş, koordinatör onayıyla aynı ücretsiz Ubuntu koşucularında `debian:trixie@sha256:db311a28…` kabının içinde koştu. Debian paketinde WPEPlatform (`wpe-platform-2.0`) derlenmemiş. Yol eski API: libwpe + WPEBackend-fdo, "exportable" görünüm arka ucu.

**Açık soru (bu maddede çözülmedi):** Ubuntu'da dağıtım ne gerektirir? Seçenekler: kendi WPE derlememiz, uygulamayla birlikte vermek, Flatpak ya da başka bir yol.

## Oturum başına durum (koşu 51691287025, c1ca0ed)

| oturum | x64 | arm64 | ne denetlendi |
|---|---|---|---|
| wayland-mutter (mutter 48.7 `--headless --no-x11`) | 22/22 | 22/22 | kareler, GPUI çizimi, ekran görüntüsü pikselleri, tık, odak, yazı, temiz çıkış |
| wayland-kwin (kwin 6.3.6 `--virtual`) | 10/10 | 10/10 | kareler, GPUI çizimi, temiz çıkış (girdi ve ekran görüntüsü yok, aşağıda) |

Denetimlerin tam listesi ve çıktısı: `logs/run-51691287025/<hedef>/run/<oturum>/checks.txt`. Kısaca:

- Uygulama `DISPLAY` boşken başladı ve GPUI yalnız Wayland arka ucuna izinliydi.
- WPE görünümü kuruldu, sayfa "ready" dedi, SHM karesi geldi, GPUI en az 10 kare çizdi.
- Son kare pencere boyunda: tam ekran sonrası 1280x800.
- mutter'da, ScreenCast (PipeWire) ile alınan ekran görüntüsünde üç piksel tam beklenen renkte: (640,50) kırmızı 229 72 77, (640,150) yeşil 48 164 108, (640,500) mavi 62 99 221.
- mutter'da, RemoteDesktop ile (640,500)'e tık:
  - GPUI tıkı (640,500)'de gördü, sayfa da (640,500)'de gördü.
  - Hedef giriş alanıydı ve odak alana geçti.
- mutter'da 7 tuş basıldı: GPUI 7 `key_down` gördü, sayfadaki alanın değeri "merhaba" oldu. Yazının ekrana çizildiği `shot-after.png`'de görülüyor.
- Çıkış kodu 0. Web süreci çökmedi, panik yok.

## CI koşuları (yalnız bitmiş koşular)

| koşu | commit | sonuç |
|---|---|---|
| [51691287025](https://github.com/denizgolbas/faustian/actions/runs/51691287025) | c1ca0ed | iki iş de başarılı |

Ham çıktılar commit'lendi, `logs/run-51691287025/` altında:

- `job-logs.txt`: iki işin tam günlüğü. Kurulan paket sürümleri ve `dpkg-query -W` çıktısı da burada.
- `<hedef>/packages.txt`: çekirdek ve kurulu paketlerin tam listesi.
- `<hedef>/run/<oturum>/`: `run.jsonl` (uygulamanın her olayı), `checks.txt`, `numbers.txt`, compositor günlükleri, mutter'ın `shot.png` ve `shot-after.png` dosyaları.

Bu koşuda kullanılan sürümler:

- WebKit 2.48.3, libwpe 1.16.2, WPEBackend-fdo 1.16.0
- mutter 48.7, kwin 6.3.6, Mesa 25.0.7 (llvmpipe/lavapipe), PipeWire 1.4.2
- çekirdek 7.0.0-1020-azure
- GPUI 0.3.0, Rust 1.100.1

## Yerel koşular (CI değil)

Docker'da (arm64, aynı trixie imajı, `ci/Dockerfile`) yalnız geliştirme için koşuldu. Buradan sayı alınmadı. Yerelde görülüp düzeltilenler:

- **İlk tuş kayboluyor.** mutter'ın sanal klavyesinden gelen ilk tuş istemciye ulaşmadı; büyük olasılıkla klavye haritası onunla gönderiliyor. Çözüm: yazmadan önce bir Shift basışı (hiçbir şey yazmaz).
- **Mutlak imleç hareketi işe yaramadı.** Akış üzerinden mutlak hareket imleci yerinden oynatmadı. Bunun yerine önce sol üste itip sonra göreli hareket kullanıldı.
- **kwin açılmadı.** `kwin_wayland` dosyası `cap_sys_nice` taşıyor; kapta `--cap-add SYS_NICE` olmadan çalıştırılamıyor.
- **kwin'den ekran görüntüsü alınamıyor.** ScreenShot2 OpenGL birleştirme istiyor; DRM aygıtı yokken kwin QPainter'a düşüyor ve bu D-Bus nesnesi hiç yok.
- **Weston denendi, bırakıldı.** Headless ve VNC arka uçlarında istemci bağlanmadan `wl_seat` yok. GPUI 0.3.0 `wl_seat` olmadan açılırken paniğe düşüyor ("Wayland compositor does not provide wl_seat").

## Ne yapıldı

- `crates/s1-wpe-probe/shim/wpe_shim.c` bizim küçük C katmanımız (MIT). WPE'ye kod kopyalanmadı, yalnız başlıklarına karşı derleniyor ve dinamik bağlanıyor.
  - `wpe_fdo_initialize_shm()` + `wpe_view_backend_exportable_fdo_create()` kullanılıyor. Her kare `export_shm_buffer` ile geliyor; baytlar eşzamanlı olarak Rust'a veriliyor, sonra tampon bırakılıp `frame_complete` gönderiliyor.
  - Diğer iki dışa aktarma yolu (EGLImage için `wl_buffer`, dmabuf) yalnız sayılıyor.
  - WPE kendi iş parçacığında, GLib varsayılan döngüsünde koşuyor. GPUI'den gelen olaylar oraya bir idle kaynağıyla aktarılıyor.
- `src/app.rs`:
  - Tam ekran tek bir GPUI penceresi açılıyor; içeriği yalnız sayfa.
  - Her yeni kare satır satır sıkı BGRA'ya kopyalanıp (`copy_frame`) `RenderImage` yapılıyor ve `img()` ile 1:1 çiziliyor. Eski görüntü `drop_image` ile atlastan düşürülüyor.
  - Fare (bas, bırak, hareket) ve tuşlar (keysym) libwpe olayı olarak WPE'ye gidiyor. Pencere boyu değişince `dispatch_set_size` çağrılıyor.
- `src/lib.rs`: keysym eşlemesi ve kare kopyası, her platformda test ediliyor.
- `build.rs`:
  - Shim yalnız pkg-config `wpe-webkit-2.0`'ı bulursa derleniyor. Başka yerde ikili, bunu söyleyip 3 ile çıkan bir kütük (stub). Böylece `crates` iş akışı macOS, Windows ve Ubuntu'da etkilenmiyor.
  - `FAUSTIAN_REQUIRE_WPE=1` verilirse WPE'nin yokluğu derleme hatası oluyor; probenin CI'ı kütüğü sessizce derleyemez.
- `ci/run.sh` ve `ci/drive.py`: oturumları başlatıp denetimleri koşan sürücü. mutter için RemoteDesktop ve ScreenCast D-Bus API'leri kullanılıyor; PipeWire + WirePlumber + `gst-launch` ile tek kare alınıyor.
- `.github/workflows/s1-wpe-probe.yml`:
  - ubuntu-24.04 ve ubuntu-24.04-arm üzerinde, digest ile sabitlenmiş Debian trixie kabında koşuyor.
  - Eylemler SHA ile sabitli, `contents: read`, `paths:` süzgeci var.
  - pull_request için cancel-in-progress'li concurrency var. macOS işi yok.

## Ölçümler (koşu 51691287025, c1ca0ed)

Her oturum yaklaşık 30 s koştu. Sayfa her animasyon karesinde bir sayaç yeniliyor; bu da sürekli kare üretiyor. Tüm değerler yazılım çizimiyle, GPU'suz.

| | x64 mutter | x64 kwin | arm64 mutter | arm64 kwin |
|---|---|---|---|---|
| WPE'nin verdiği kare/s | 62.0 | 62.2 | 60.9 | 61.5 |
| sayfanın rAF/s (çoğunlukla) | 63 | 63 | 61–62 | 62 |
| GPUI'nin yeni kare aldığı çizim/s | 22.7 | 59.8 | 26.6 | 52.5 |
| gösterilen / gelen kare | 0.36 | 0.96 | 0.43 | 0.85 |
| kare kopyası 1280x800, µs (medyan / p95 / en çok) | 155 / 210 / 2715 | 144 / 265 / 4084 | 182 / 221 / 3150 | 161 / 216 / 2384 |
| dışa aktarımdan GPUI `render`'a, µs (medyan / p95) | 2492 / 6207 | 7412 / 15361 | 7132 / 13982 | 3623 / 15832 |
| `RenderImage` sarma, µs (medyan) | 3 | 5 | 3 | 3 |
| başlangıçtan ilk GPUI çizimine, ms | 526 | 255 | 570 | 310 |
| tıktan sayfanın yanıtına, µs | 953 | – | 9522 | – |
| tuştan sayfanın `input` olayına, µs (medyan / en çok, n=7) | 963 / 16656 | – | 1563 / 23856 | – |

Okurken:

- **Atlasa yükleme süresi bu tabloda yok.** "Kare kopyası" yalnız SHM'den Rust belleğine kopyadır. "Sarma" yalnız `RenderImage` yapımıdır. Asıl doku yüklemesi GPUI'nin çizimi içinde ve dışarıdan ölçülmedi.
- **GPUI, mutter'da karelerin yalnız üçte birini gösterdi.** WPE saniyede ~60 kare verirken GPUI mutter altında saniyede 23–27 yeni kare aldı; kwin'de 52–60. Kalan kareler "son kare kazanır" ile atlandı. Nedeni incelenmedi. Aday nedenler: mutter'ın headless sanal monitörünün kare geri çağrısı hızı, yazılım çizimi, aynı oturumdaki ScreenCast. Gerçek bir masaüstünde ölçülmeden yorum yapılmamalı.
- **Girdi sayıları tek koşuluk.** Tık için birer örnek, tuş için yedişer örnek var. Kabaca "milisaniyeler" demekten öteye taşımaz.

## Yazılım çizimi gerçek bir GPU hakkında neyi söyleyemez

- **Dmabuf veya EGLImage yolu.** GPU'lu bir makinede WPE kareleri büyük olasılıkla dmabuf olarak verir (`export_dmabuf_resource`), SHM olarak değil. Bu kod o yolu yalnız sayıyor, çizmiyor. Burada hiç tetiklenmedi.
- **Sıfır kopya içe aktarma.** GPUI 0.3.0'da Linux için herkese açık dış doku API'si yok: `ImageSource` yalnız CPU görüntüsü alıyor, `surface()` öğesi yalnız macOS `CVPixelBuffer` kabul ediyor. Dmabuf'u wgpu/Vulkan dokusu olarak içe almak GPUI'de değişiklik ister. Ne kadar iş olduğu bu maddede bakılmadı.
- **Gerçek kopya ve yükleme maliyeti.** CPU kopyası (1280x800 için ~150–180 µs medyan) ve atlas yüklemesi, GPU'lu bir sistemde başka dağılır. Yüksek DPI ve büyük pencerelerde kopya kare başına doğrusal büyür; bu ölçülmedi.
- **Kare hızı ve gecikme.** llvmpipe/lavapipe ile ölçülen kare/s ve gecikmeler GPU sürücüsüyle karşılaştırılamaz.
- **Sürücüye özgü sorunlar.** NVIDIA, açık kaynak sürücüler, eşzamanlama (explicit sync) gibi konulara hiç değinilmedi.

## Bulgular

1. Yazılım çizimiyle WPE → SHM → GPUI `RenderImage` yolu iki mimaride ve iki compositor'da kararlı çalıştı. Bir web süreci çökmesi ya da panik görülmedi.
2. Koordinat eşlemesi 1:1 doğru: GPUI'nin gördüğü tık noktası sayfanın `clientX/Y`'si ile aynı. Ölçek 1.0; HiDPI denenmedi.
3. Girdi iletimi basit. libwpe'nin pointer ve keyboard olayları yeterli; Türkçe harfler için keysym kuralı (`0x0100_0000 | kod noktası`) testli ama CI'da yalnız ASCII yazıldı.
4. GPUI 0.3.0 `wl_seat`'i olmayan compositor'da açılmıyor (Weston headless). Gerçek oturumlarda seat hep olur; yalnız test altyapısını etkiler.
5. Ubuntu'da WPE paketi olmaması, bu yolun dağıtım maliyetini artırıyor. Açık soru olarak kalıyor.

## Lisans

- **Yeni crate yok.** `cc` (MIT/Apache-2.0), `pkg-config` (MIT/Apache-2.0) ve `image` (MIT/Apache-2.0) zaten `Cargo.lock`'taydı. `cargo deny check licenses bans sources` geçiyor (yerelde). `deny.toml` değişmedi.
- **Sistem kütüphaneleri.** Hepsi Debian paketlerinden geliyor ve yalnız dinamik bağlanıyor. Depoya bu kütüphanelerden kod kopyalanmadı. Ham döküm: `logs/wpe-licences.txt`.
  - WPE WebKit: copyright dosyasında ağırlıkla LGPL-2/2.1+ ve BSD.
  - libwpe: BSD-2-clause, LGPL-2+.
  - WPEBackend-fdo: BSD-2-clause, Expat, NTP.
- **WebKit copyright dosyasındaki GPL kayıtları.** Kaynak paketteki şu dosyalara ait:
  - çift lisanslı (GPL-2+ veya LGPL-2.1+ veya MPL-1.1) tarih ve GIF dosyaları;
  - Bison istisnalı GPL üretilmiş ayrıştırıcılar;
  - ANGLE'ın GPL-3+ Bison iskeletleri (derleme aracı).

  Bunların hiçbiri bizim depoya girmiyor.

## Denenmeyenler

- Dmabuf ve EGLImage dışa aktarımı (`wpe_fdo_initialize_for_egl_display`) ve GPUI'ye sıfır kopya içe aktarma.
- WPEPlatform (WPE 2.0 platform API'si): Debian paketinde kapalı.
- IME (önizleme metni, aday penceresi), erişilebilirlik (AT-SPI), pano, sürükle-bırak, imleç biçimi, kaydırma (axis olayları).
- HiDPI ve ölçek değişimi, pencere yeniden boyutlandırma sırasında kare uyumu.
- kwin'de girdi (fake_input veya EIS yolu) ve kwin'de ekran görüntüsü (OpenGL birleştirme gerekiyor).
- Ubuntu'da herhangi bir koşu.

## Kabul

- [x] UI-S1.5: sayfa doku olarak çiziliyor, tık ve yazı ulaşıyor; yazılı devam/dur kararı.

  Sınırı: Debian trixie kullanıcı alanı, Ubuntu koşucusu çekirdeği, yazılım çizimi, GPU yok. Tık ve yazı yalnız mutter'da sınandı. Ekrandaki piksel kanıtı yalnız mutter'da var.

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
