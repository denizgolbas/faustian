# UI-S1.4 raporu: Linux ada barındırıcısı (X11 çocuk + XWayland kipi)

Madde: a155pd (üst: 63sd4d, Deneme S1). Kod: `crates/s1-island-linux`. CI: `.github/workflows/s1-island-linux.yml`. PR: denizgolbas/faustian #124.

## Soru

Bir GPUI penceresinde, yerel üst çubuğun altında bir WebKitGTK adası X11 çocuk penceresi olarak çalışıyor mu? GNOME ve KDE'de, X11 oturumunda ve Wayland oturumunda (XWayland üstünden)?

## Kısa yanıt

**Evet, ekransız CI oturumlarında: beş oturumun beşi de x64 ve arm64'te 27 denetimin 27'sini geçiyor.** Kanıt: CI koşusu 51679804770, commit 92ef4b2 (tamamlandı, iki iş de yeşil).

"GNOME" ve "KDE" burada şu demek: GNOME'un pencere yöneticisi ve bileşikleştiricisi **mutter 46.2**, KDE'ninki **kwin 5.27.11**; ikisi de ekransız (`mutter --headless`, `kwin_wayland --virtual`, X11'de Xvfb üstünde). GNOME Shell ya da Plasma masaüstü, gerçek ekran kartı, gerçek oturum yok. Çizim Mesa llvmpipe ile yazılımda.

Denenmeyenler: gerçek bir masaüstü oturumunda elle koşu, 1 dışında ölçek, Ubuntu 24.04 dışı dağıtım (Plasma 6, yeni GNOME). Ayrıntı: "Denenmeyenler".

## Oturum başına durum (koşu 51679804770, 92ef4b2)

| Oturum | Ne | x64 | arm64 | Çalışan | Çalışmayan / bilinen sınır |
|---|---|---|---|---|---|
| x11-bare | Xvfb, pencere yöneticisi yok | 27/27 | 27/27 | Hepsi | Masaüstü sayılmaz; yalnız taban çizgisi |
| x11-mutter | GNOME, X11 oturumu | 27/27 | 27/27 | Hepsi | Ekransız mutter; GNOME Shell yok |
| wayland-mutter | GNOME, Wayland oturumu (XWayland kipi) | 27/27 | 27/27 | Hepsi; arka uç XWayland olarak seçildi | Ekransız mutter; GNOME Shell yok |
| x11-kwin | KDE, X11 oturumu | 27/27 | 27/27 | Hepsi | Ekransız kwin; süsleme eklentisi (Breeze) ve kglobalaccel yüklenemedi (aşağıda) |
| wayland-kwin | KDE, Wayland oturumu (XWayland kipi) | 27/27 | 27/27 | Hepsi; arka uç XWayland olarak seçildi | Xwayland yalnız `XWAYLAND_NO_GLAMOR=1` ile açılıyor (Bulgular 5) |

Ek denetim, aynı koşuda: "quit race" adımı, ada iş parçacığı kapanışı onayladıktan sonra 10 ms bekletilirken x11-bare ve wayland-kwin'i yeniden koşar. İki mimaride ikisi de 27/27 (Bulgular 3).

Her oturumdaki 27 denetim: sayfa hazır; doğru arka uç (X11 ya da XWayland); sayfa kendi kökeninde en üst belge; CSP satır içi betiği engelledi; köprü ping'i; uygulama X pencere kimliğini yazdı; pencere görünür; pencere yöneticisi pencereyi yönetiyor; ada 900×560, +0+40'ta çocuk pencere; ilk görüntüde üst çubuk mavi, ada yeşil, ada köşesi kırmızı; yerel düğmeye tık; adadaki düğmeye tık; ada alanı odak alıyor; yazı ada alanına ulaşıyor; ada odağından sonra yerel düğme yine çalışıyor; ada her boyut adımını izledi (10 adım); son ada boyutu 1000×600; son görüntüde üç renk yine doğru; sayfa kareleri akıyor; temiz kapanış (çıkış 0); kapanış olayı yazıldı; ada iş parçacığı süresinde kapandı; stderr'de X ya da GTK hatası yok.

## CI koşuları (yalnız bitmiş koşular)

| Koşu | Commit | x64 | arm64 | Ne gösterdi |
|---|---|---|---|---|
| 51622723994 | af8af1a (yeniden temellemeden önceki ilk sürüm) | kırmızı | kırmızı | x11-bare 23/24; mutter oturumlarında betik çerçeve penceresini hedefledi; kwin X11'de ilk tıklar ulaşmadı; kwin Wayland'de Xwayland çöktü. Hepsi betik ya da ortam kaynaklı çıktı (Bulgular 4–6) |
| 51637599739 | 5c1abb0 (yeniden temellemeden önce) | kırmızı | kırmızı | x11-kwin 20/27 (x64) ve 26/27 (arm64): pencere yöneticisi hazır olmadan başlandı. arm64'te wayland-mutter ve wayland-kwin 24/27: kapanış asılı kaldı (Bulgular 2) |
| 51651183628 | 080bad4 | yeşil, 5 × 27/27 | kırmızı | arm64'te yalnız wayland-kwin 25/27: kapanışta `BadWindow`, çıkış 1 (Bulgular 3) |
| **51679804770** | **92ef4b2** | **yeşil, 5 × 27/27** | **yeşil, 5 × 27/27** | Son durum; "quit race" adımı iki mimaride 2 × 27/27 |

51627928727 (def33a0) ve 51631492605 (505e1aa) v3 duraklatıldığı için bilerek iptal edildi; sonuçları yok.

Aynı commit'te (92ef4b2) `crates` iş akışı, koşu 51679804800: `fmt + cargo-deny`, `clippy + test ubuntu-24.04` ve `clippy + test windows-2025` yeşil; `macos-15` GitHub'ın ücretsiz kuyruğunda bekliyor, beklenmedi.

## Yerel koşular (CI değil)

Bu Mac'te Docker içinde, ekransız, aarch64 Linux kapsayıcısında (`crates/s1-island-linux/ci/Dockerfile`, Ubuntu 24.04, CI ile aynı paket listesi). Mac ekranında hiçbir pencere açılmadı. Sayılar yalnız destek içindir; kabul CI'a dayanır.

- Önceki ajan, 080bad4'ün kodu ile: beş oturum 27/27; ardından wayland-mutter ve wayland-kwin 40'ar kez, 80 koşunun hepsi 27/27. Kapanış asılması düzeltmesinden önce 38 koşuda 1 asılma görülmüştü.
- 92ef4b2'nin kodu ile: beş oturum 27/27; ardından 20 tur × (x11-kwin, wayland-mutter, wayland-kwin, ve 10 ms bekletmeli x11-bare ile wayland-kwin) = 100 oturum koşusu, hepsi 27/27.
- Kapanış yarışının yeniden üretimi (Bulgular 3): ada iş parçacığı onaydan sonra 2, 10 ve 30 ms bekletilince düzeltmesiz kod her seferinde düştü (x11-bare, `BadWindow`, istek kodu 10, çıkış 1); 60 ve 120 ms'de düşmedi (süreç GTK tamponu boşalmadan bitiyor). Düzeltmeli kod 2, 10 ve 30 ms'de x11-bare ve x11-mutter'da 27/27. Son kodda yalnız eşitleme satırı çıkarılınca 10 ms bekletmeyle x11-bare ve wayland-kwin yine düştü; wayland-kwin'deki hata CI'dakiyle aynı seri numarasını taşıyordu (909).

## Ne yapıldı

- **Ada barındırıcısı** (`src/host.rs`): wry 0.58.2 `build_as_child` ile GPUI penceresinin X kimliği altında bir çocuk pencere ve içinde WebKitGTK (Ubuntu 24.04'te 2.52.6). GPUI'nin Linux arka ucunda GTK döngüsü yok; ada kendi iş parçacığında `gtk::main()` ve kendi X bağlantısıyla çalışıyor. Çağrılar (`set_bounds`, `set_visible`, `post`, `close`) o iş parçacığına kuyruklanıyor.
- **Kapanış**: `close` web görünümünü yok eder, X bağlantısını eşitler (sunucu istekleri işleyene kadar bekler), sonra onaylar; en çok 2 s bekler. GTK iş parçacığı hiç bitirilmez (Bulgular 2 ve 3).
- **XWayland kipi** (`src/backend.rs`, `src/app.rs`): `--backend auto|x11|wayland`. `auto`, X sunucusu varsa X11 seçer; Wayland oturumunda bu XWayland demektir. GPUI'ye yalnız seçilen arka uç verilir (`gpui_platform::linux(WindowingModes::X11)`), ortam değişkeniyle oynanmaz. GTK tarafında `gdk::set_allowed_backends("x11")`. Zorlanan değer karşılanamazsa hata verir, sessizce başka şeye geçmez. X sunucusu hiç yoksa uygulama Wayland'de açılır, ada kapalıdır ve üst çubuk "XWayland gerekli" der.
- **Sayfa** (`assets/`): `faustian-island://chat/` kökeninde, ikilinin içinden sunulur; yanıt başlığında CSP. Gördüğü her şeyi (boyut, tık, yazı, odak, saniyedeki kare) köprüden JSON olarak yollar.
- **Sürücü** (`ci/matrix.sh`): beş ekransız oturumda uygulamayı X araçlarıyla (xdotool, xwd, xwininfo) sürer, oturum başına 27 denetim. Pencereyi uygulamanın yazdığı `xid` ile bulur, pencere yöneticisinin `_NET_SUPPORTING_WM_CHECK`'i koymasını bekler, `ISLAND_ARGS` ile uygulamaya ek argüman geçirir.
- **Yalnız test için** `--close-stall-ms N`: ada iş parçacığı kapanışı onayladıktan sonra N ms bekler. CI'daki "quit race" adımı bunu kullanır.
- **Birim testleri**: 17 test (arka uç seçimi, geometri, argümanlar, sayfa dosyaları); her işletim sisteminde koşar.
- `crates.yml`: Linux paketlerine `libgtk-3-dev libwebkit2gtk-4.1-dev` eklendi; workspace derlemesi artık bunları istiyor.
- `deny.toml`: tek crate'lik lisans istisnası, aşağıda "Gözden geçirenin kararı".

## Ölçümler (koşu 51679804770, 92ef4b2)

`ubuntu-24.04` (x64) ve `ubuntu-24.04-arm`. Paketler: mutter 46.2, kwin 5.27.11, xwayland 23.2.6, WebKitGTK 2.52.6, Mesa llvmpipe (ekran kartı yok). Her değer tek koşudan; gnqk3g raporu barındırılan koşucularda 2 kat ve fazla oynama gösterdi.

Boyut gecikmesi: GPUI yeni sınırları gönderdiği andan, sayfanın o boyutu `resize` ile bildirdiği ana kadar (aynı süreç, aynı saat). İlk sınır (ada oluşurken, sayfa yüklenmeden) dışarıda; kalan 10 adım. Xvfb ve ekransız bileşikleştiricilerde dikey eşitleme yok, yani bu süre, kare sayısı değil.

| Oturum | Ada oluşturma | Sayfa hazır (süreç başından) | Ping | Boyut gecikmesi, 10 adım: en az–en çok (ortanca) |
|---|---|---|---|---|
| x11-bare x64 | 262 ms | 2769 ms | 0,54 ms | 1,6–2,6 ms (2,3) |
| x11-bare arm64 | 180 ms | 729 ms | 0,92 ms | 1,7–5,2 ms (2,9) |
| x11-mutter x64 | 71 ms | 298 ms | 1,0 ms | 0,7–5,5 ms (2,0) |
| x11-mutter arm64 | 90 ms | 357 ms | 8,7 ms | 1,2–4,9 ms (2,2) |
| x11-kwin x64 | 182 ms | 825 ms | 13,6 ms | 3,2–9,2 ms (5,0) |
| x11-kwin arm64 | 148 ms | 805 ms | 15,4 ms | 3,1–23,3 ms (7,0) |
| wayland-mutter x64 | 136 ms | 881 ms | 0,49 ms | 2,9–15,3 ms (6,7) |
| wayland-mutter arm64 | 236 ms | 893 ms | 49,1 ms | 2,8–15,6 ms (9,4) |
| wayland-kwin x64 | 148 ms | 936 ms | 27,1 ms | 3,2–21,9 ms (7,0) |
| wayland-kwin arm64 | 159 ms | 844 ms | 13,4 ms | 3,5–21,8 ms (9,6) |

- Her oturumun ilk koşusu x11-bare; "sayfa hazır" süresi x64'te soğuk önbellek yüzünden uzun (2769 ms).
- Ping tek örnek; mutter ve kwin altında 0,5–49 ms arasında oynadı. Bir bütçe ölçümü değil.
- Linux için sayısal gecikme ölçütü yok (macOS ≤ 1 kare, Windows ≤ 2 kare). 60 Hz'de bir kare 16,7 ms. Pencere yöneticisiz, mutter X11, mutter Wayland ve kwin X11 (x64) oturumlarında her örnek bunun altında; kwin X11 (arm64, en çok 23,3 ms) ve kwin Wayland'de (iki mimaride, en çok 21,9 ms) kimi örnekler üstünde. Yazılım çizimi olan, paylaşılan bir koşucuda bu bir bütçe ölçümü değildir.
- Sayfa kare hızı oturduktan sonra 51–71 /sn. `devicePixelRatio` her yerde 1.

Görüntüler: `spikes/a155pd/goruntuler/x64-<oturum>-son.png`, bu koşudan (x64), boyut adımlarından sonra 1000×640 pencere: mavi üst çubuk ("Yerel tık: 2"), yeşil ada, "merhaba" yazılı alan, "Ada tık: 1", sağ altta kırmızı köşe.

## Bulgular

1. **Yöntem çalışıyor: ayrı GTK iş parçacığı + ikinci X bağlantısı.** GPUI'nin X penceresine dokunmadan, yalnız pencere kimliğiyle çocuk oluşturuldu. GPUI'nin `NativeView`'ı Linux'ta yok (esk68f bulgusu), bu yol ona gerek bırakmıyor. wry yalnız Xlib tanıtıcısı kabul ediyor, GPUI XCB veriyor; ikisi aynı pencere kimliğini taşıdığı için küçük bir sarmalayıcı yetti.
2. **Kapanış asılması (önceki ajan, 080bad4'te düzeltildi).** Ada iş parçacığı biterken WebKitGTK'nin iş parçacığı çıkış temizliği (`WTF::RunLoop::threadWillExit`) kimi zaman hiç bitmedi; UI iş parçacığı `join()`'de asılı kaldı. Koşu 51637599739'da arm64'te iki Wayland oturumunda görüldü, yerelde 38 koşuda 1 kez gdb ile yakalandı. Düzeltme: GTK iş parçacığı hiç bitirilmez, `close` yalnız web görünümünü yok eder ve en çok 2 s bekler.
3. **Kapanış yarışı: `BadWindow` ile çıkış 1 (92ef4b2'de düzeltildi).** Koşu 51651183628'de arm64 wayland-kwin'de: `BadWindow`, istek kodu 10 (`UnmapWindow`), GDK'nin X hata işleyicisi süreci `_exit(1)` ile bitirdi. Neden: web görünümünü yok etmek, ada bağlantısının çıkış tamponuna yalnız istekleri (gizle, yok et) koyar. `close` onaylayınca UI iş parçacığı GPUI penceresini kapatıyordu; bu, ada iş parçacığının döngüsü tamponu göndermeden sunucuya ulaşırsa adanın pencereleri ebeveynle birlikte zaten silinmiş oluyordu. Önceki sürümde (2. maddeden önce) iş parçacığı bittiği için tampon hiç gönderilmiyordu; iş parçacığını yaşatmak yarışı açığa çıkardı. Ubuntu'nun GTK 3.24.41 kaynağında `gdk_window_x11_withdraw` içindeki `XWithdrawWindow` hata tuzağı olmadan çağrılıyor; GDK pencerenin silindiğini ancak `DestroyNotify` olayını okuyunca öğreniyor. Düzeltme: `close`, onaylamadan önce GDK ekranını eşitliyor (`gdk::Display::sync`, yani `XSync`). Kanıt: "Yerel koşular" bölümündeki yeniden üretim ve denetim koşuları, CI'da da "quit race" adımı.
4. **Betik: mutter'da yanlış pencere (düzeltildi).** mutter 46 çerçeveyi ayrı bir istemciyle çiziyor, çerçeve aynı başlığı taşıyor; `xdotool search --name` çerçeveyi buluyordu. Betik artık uygulamanın `island_create` satırındaki `xid`'yi kullanıyor. "Son boyut" denetimi de JSON anahtar sırasından bağımsız yapıldı.
5. **kwin Wayland: ekransızda Xwayland çöküyordu (aşıldı, yalnız test ortamı).** `kwin_wayland --virtual` altında DRM aygıtı yok; Xwayland 23.2.6 glamor ile bölütleme hatasıyla düşüyordu. `XWAYLAND_NO_GLAMOR=1` ile açılıyor. Gerçek bir KDE oturumunda DRM aygıtı var ve glamor açık olur; bu yol denenmedi.
6. **kwin X11: ilk tıklar ulaşmıyordu (düzeltildi, betik kaynaklı).** Betik, kwin pencereyi yönetmeye başlamadan sürüyordu; pencere sonradan çerçeveye alınınca ilk tıklar kayboluyordu. Betik artık pencere yöneticisinin `_NET_SUPPORTING_WM_CHECK`'i koymasını ve pencereyi çerçeveye almasını bekliyor. Ada kaynaklı bir sorun görülmedi.
7. **kwin ortam uyarıları.** Ekransız kwin X11'de süsleme eklentisi (`org.kde.breeze`) bulunamadı, `kglobalaccel` ekrana bağlanamayıp düştü; kwin Wayland'de Aurorae teması eksik Plasma QML modülü yüzünden yüklenemedi. Denetimleri etkilemedi; gerçek Plasma oturumunda bunlar yüklü olur.
8. **CSP başlığı özel şemada uygulanıyor.** `script-src 'self'` ile satır içi betik çalışmadı, `island.js` çalıştı; yani WebKitGTK özel şema yanıtındaki CSP başlığını uyguluyor. Asıl köprü ve gezinme engeli testi wqeph2'nin işi.
9. **Odak.** Beş oturumda da adadaki alana tıklayınca alan odak aldı ve yazı ulaştı; ardından yerel düğme yine çalıştı. Klavyeyle geçiş (Tab, F6) h5mf9j'nin işi.
10. **Lisans.** wry'nin Linux bağımlılıkları (gtk-rs 0.19, webkit2gtk 3.1, soup3) MIT. `cargo deny` güvenlik uyarısı vermedi. WebKitGTK ve GTK sistem kitaplıkları LGPL ve dinamik bağlanıyor; kopyalanan GPL kodu yok.

## Gözden geçirenin kararı: `deny.toml` lisans istisnası

- Crate: **`target-lexicon` 0.13.5**, lisansı **`Apache-2.0 WITH LLVM-exception`**. Bu ifade workspace'in izin listesinde yok.
- Nereden geliyor: `system-deps` → `cfg-expr` → `target-lexicon`; `system-deps` gtk-rs `-sys` crate'lerinin (soup3-sys, webkit2gtk-sys ve diğerleri) **derleme bağımlılığı**. Yani yalnız `build.rs` içinde çalışır, hiçbir ikiliye bağlanmaz. wry Linux'ta bunları zorunlu çekiyor.
- Eklenen istisna yalnız bu crate için: `[[licenses.exceptions]] crate = "target-lexicon"`, `allow = ["Apache-2.0 WITH LLVM-exception"]`. LLVM istisnası Apache-2.0'a yalnız izin ekler, kısıt eklemez.
- Seçenekler: (a) bu tek crate'lik istisnayı kabul et; (b) `Apache-2.0 WITH LLVM-exception`'ı genel izin listesine ekle; (c) reddet, bu durumda wry ile Linux adası derlenemez.

## Denenmeyenler

1. **Gerçek masaüstü oturumu**: GNOME Shell ya da Plasma, gerçek ekran kartı, elle koşu yok. Plan bunu "elle Wayland koşusu" diye istiyor; yerel Linux makinesi yok.
2. **Ölçek**: yalnız ölçek 1. GPUI ölçeği `Xft.dpi`'den, GTK `GDK_SCALE` / XSettings'ten okur; ikisi ayrışırsa ada içeriği yanlış ölçekte çizilir. Kesirli ölçekte XWayland bulanıklığı da ölçülmedi.
3. **Glamor açık Xwayland altında kwin Wayland** (gerçek KDE Wayland oturumundaki hâl), Bulgular 5.
4. Birden çok ada (bölme başına bir ada), çalışırken `set_visible`, ada üstünde yerel açılır pencere (8vqsp0), anlık görüntü, çökme kurtarması.
5. Pencere yöneticisi pencereyi kendisi kapatırsa (başlık çubuğundaki kapat düğmesi) ne olduğu.
6. Ubuntu 24.04 dışı dağıtım ve sürüm (Plasma 6, daha yeni GNOME, daha yeni Xwayland).

## Kabul

- [x] UI-S1.4: GNOME ve KDE'de X11 ve Wayland (XWayland) oturumlarında ada çalışıyor

İşaretlendi, koordinatörün ölçütüyle: dört GNOME/KDE oturumu (x11-mutter, wayland-mutter, x11-kwin, wayland-kwin) CI'da iki mimaride 27/27 geçiyor (koşu 51679804770, 92ef4b2). Sınır: bunlar ekransız mutter ve kwin; gerçek GNOME Shell ya da Plasma oturumunda, gerçek ekran kartıyla ve 1 dışı ölçekte denenmedi.

## Yeniden koşmak için

```
cargo build --locked --release -p s1-island-linux
crates/s1-island-linux/ci/matrix.sh target/release/faustian-island-linux out            # beş oturum
crates/s1-island-linux/ci/matrix.sh target/release/faustian-island-linux out2 x11-bare  # tek oturum
ISLAND_ARGS="--close-stall-ms 10" crates/s1-island-linux/ci/matrix.sh target/release/faustian-island-linux out3 x11-bare wayland-kwin
```

CI: `gh workflow run s1-island-linux -R denizgolbas/faustian --ref item/a155pd`. Yerelde, ekransız kapsayıcıda: `docker build -t faustian-s1-island-linux crates/s1-island-linux/ci`, sonra depo kökü `/work`'e bağlı olarak derleyip `matrix.sh`'yi kapsayıcıda koşun. `kwin_wayland` dosya yetkisi taşıdığı için kapsayıcıya `--cap-add SYS_RESOURCE` gerekir; yoksa wayland-kwin "session never finished" ile düşer.
