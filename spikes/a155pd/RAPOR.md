# UI-S1.4 raporu: Linux ada barındırıcısı (X11 çocuk + XWayland kipi)

Madde: a155pd (üst: 63sd4d, Deneme S1). Kod: `crates/s1-island-linux`. CI: `.github/workflows/s1-island-linux.yml`. PR: denizgolbas/faustian #124.

## Soru

Bir GPUI penceresinde, yerel üst çubuğun altında bir WebKitGTK adası X11 çocuk penceresi olarak çalışıyor mu? GNOME ve KDE'de, X11 oturumunda ve Wayland oturumunda (XWayland üstünden)?

## Kısa yanıt

**Kısmen kanıtlandı; kabul ölçütü henüz karşılanmadı.**

- Pencere yöneticisi olmayan X11'de (Xvfb) ada tam çalışıyor: x64 ve arm64'te çizim, tık, yazı, boyut takibi, köprü ve temiz kapanış geçti.
- GNOME'un pencere yöneticisiyle (mutter 46), X11'de ve XWayland'de ada açılıyor, doğru yere oturuyor ve çiziliyor. Tık, yazı, boyut ve kapanış denetimleri **geçersiz**: sürücü betiği yanlış pencereyi hedefledi (Bulgular 3).
- KDE'nin pencere yöneticisiyle (kwin 5.27) X11'de ada açılıyor ve boyutu izliyor. İlk tıklar ulaşmadı; nedeni bilinmiyor (Bulgular 4).
- KDE Wayland ölçülemedi: `kwin_wayland --virtual` altında Xwayland çöktü (Bulgular 5).
- Gerçek bir masaüstü oturumunda (ekran kartı, GNOME Shell ya da Plasma) hiçbir şey denenmedi.

Tek bir CI koşusu var (51622723994). v3 duraklatıldığı için düzeltmeler koşulmadı; aşağıdaki "Açık noktalar" bu yüzden uzun.

## Ne yapıldı

- **Ada barındırıcısı** (`src/host.rs`): wry 0.58.2 `build_as_child` ile GPUI penceresinin X kimliği altında bir çocuk pencere ve içinde WebKitGTK. GPUI'nin Linux arka ucunda GTK döngüsü yok; ada kendi iş parçacığında `gtk::main()` ve kendi X bağlantısıyla çalışıyor. Çağrılar (`set_bounds`, `set_visible`, `post`, `close`) o iş parçacığına kuyruklanıyor.
- **XWayland kipi** (`src/backend.rs`, `src/app.rs`): `--backend auto|x11|wayland`. `auto`, X sunucusu varsa X11 seçer; Wayland oturumunda bu XWayland demektir. GPUI'ye yalnız seçilen arka uç verilir (`gpui_platform::linux(WindowingModes::X11)`), ortam değişkeniyle oynanmaz. GTK tarafında `gdk::set_allowed_backends("x11")`. Zorlanan değer karşılanamazsa hata verir, sessizce başka şeye geçmez. X sunucusu hiç yoksa uygulama Wayland'de açılır, ada kapalıdır ve üst çubuk "XWayland gerekli" der.
- **Sayfa** (`assets/`): `faustian-island://chat/` kökeninde, ikilinin içinden sunulur; yanıt başlığında CSP. Gördüğü her şeyi (boyut, tık, yazı, odak, saniyedeki kare) köprüden JSON olarak yollar.
- **Sürücü** (`ci/matrix.sh`): beş ekransız oturumda uygulamayı X araçlarıyla (xdotool, xwd, xwininfo) sürer: `x11-bare`, `x11-mutter`, `x11-kwin`, `wayland-mutter`, `wayland-kwin`. Oturum başına 24 denetim.
- **Birim testleri**: 17 test (arka uç seçimi, geometri, argümanlar, sayfa dosyaları); her işletim sisteminde koşar.
- `deny.toml`: `target-lexicon` için tek crate'lik lisans istisnası (`Apache-2.0 WITH LLVM-exception`; yalnız derleme zamanı, gtk-rs `-sys` crate'lerinin bağımlılığı). **Gözden geçirenin kararı gerekir.**
- `crates.yml`: Linux paketlerine `libgtk-3-dev libwebkit2gtk-4.1-dev` eklendi; workspace derlemesi artık bunları istiyor.

## Ölçümler

Koşu 51622723994, `ubuntu-24.04` (x64) ve `ubuntu-24.04-arm`. Paketler: mutter 46.2, kwin 5.27.11, xwayland 23.2.6, Mesa 25.2.8 (llvmpipe, ekran kartı yok). Derleme, clippy `-D warnings` ve testler iki hedefte geçti; kırmızı olan adım yalnız oturum matrisi.

### Oturum başına sonuç (geçen / 24)

| Oturum | x64 | arm64 | Yorum |
|---|---|---|---|
| x11-bare | 23 | 23 | Kalan 1 denetim betik hatası (Bulgular 2); elle doğrulandı, ada doğru boyutta |
| x11-mutter | 12 | 12 | Betik çerçeve penceresini hedefledi; 12 kırmızının hiçbiri adayı ölçmüyor |
| x11-kwin | 14 | 13 | İlk görüntü ve ilk tıklar başarısız; boyut takibi ve son görüntü doğru |
| wayland-mutter | 12 | 12 | x11-mutter ile aynı betik hatası |
| wayland-kwin | 0 | 0 | Xwayland çöktü, uygulama hiç başlamadı |

### Hangi oturumda ne kanıtlandı

| | x11-bare | x11-mutter | x11-kwin | wayland-mutter | wayland-kwin |
|---|---|---|---|---|---|
| Sayfa hazır, kendi kökeninde en üst belge | evet | evet | evet | evet | ölçülmedi |
| Arka uç seçimi doğru | X11 | X11 | X11 | XWayland | ölçülmedi |
| Ada, pencerenin çocuğu, 900×560 +0+40 | evet | evet | evet | evet | ölçülmedi |
| Ada çiziliyor (görüntüde yeşil) | evet | evet | evet (son görüntü) | evet | ölçülmedi |
| Sayfa kareleri akıyor (~60/sn) | evet | evet | evet | evet | ölçülmedi |
| Köprü gidiş-dönüş (ping) | evet | evet | evet | evet | ölçülmedi |
| CSP satır içi betiği engelledi | evet | evet | evet | evet | ölçülmedi |
| Yerel düğmeye tık | evet | geçersiz | **hayır** | geçersiz | ölçülmedi |
| Adadaki düğmeye tık, alana yazı | evet | geçersiz | **hayır** | geçersiz | ölçülmedi |
| Ada boyutu izliyor (10 adım) | 10/10 | geçersiz | x64 8/10, arm64 10/10 | geçersiz | ölçülmedi |
| Temiz kapanış | evet | geçersiz | x64 evet, arm64 hayır | geçersiz | ölçülmedi |

"Geçersiz": denetim koştu ama yanlış pencereye; ada hakkında bir şey söylemiyor.

### Sayılar

Boyut gecikmesi: GPUI yeni sınırları gönderdiği andan, sayfanın o boyutu `resize` ile bildirdiği ana kadar (aynı süreç, aynı saat). Xvfb'de dikey eşitleme yok, yani bu kare sayısı değil, süre.

| | x64 | arm64 |
|---|---|---|
| Ada oluşturma (`IslandHost::spawn`), x11-bare | 411 ms | 365 ms |
| Süreç başından sayfa "hazır"a, x11-bare | 1173 ms | 1754 ms |
| Ping gidiş-dönüş, x11-bare | 0,71 ms | 0,66 ms |
| Boyut gecikmesi, x11-bare, 10 adım | 1,3–6,3 ms (ortanca 3,7) | 1,5–8,3 ms (ortanca 2,7) |
| Boyut gecikmesi, x11-kwin | 2,8–25,8 ms (8 örnek) | 2,6–13,3 ms (10 örnek) |
| Sayfa kare hızı (oturduktan sonra) | 59–67 /sn | 59–69 /sn |
| `devicePixelRatio` | 1 | 1 |

- Ada oluşturma mutter ve kwin oturumlarında 83–440 ms arasında oynadı. Tek koşu; gnqk3g raporu barındırılan koşucularda 2 kat ve fazla oynama gösterdi.
- Linux için sayısal gecikme ölçütü yok (macOS ≤ 1 kare, Windows ≤ 2 kare). 60 Hz'de bir kare 16,7 ms; x11-bare örneklerinin hepsi bunun altında, x11-kwin'de x64'te bir örnek (25,8 ms) üstünde. Yazılım çizimi olan bir koşucuda bu bir bütçe ölçümü değildir.

Görüntüler: `spikes/a155pd/goruntuler/` (x64). `x64-x11-bare-son.png`: boyut adımlarından sonra 1000×640 pencere, "merhaba" yazılı alan, sağ altta kırmızı köşe. `x64-x11-mutter-ilk.png` ve `x64-xwayland-mutter-ilk.png`: mutter çerçevesiyle pencere, ada yerinde. `x64-x11-kwin-son.png`.

## Bulgular

1. **Yöntem çalışıyor: ayrı GTK iş parçacığı + ikinci X bağlantısı.** GPUI'nin X penceresine dokunmadan, yalnız pencere kimliğiyle çocuk oluşturuldu. GPUI'nin `NativeView`'ı Linux'ta yok (esk68f bulgusu), bu yol ona gerek bırakmıyor. wry yalnız Xlib tanıtıcısı kabul ediyor, GPUI XCB veriyor; ikisi aynı pencere kimliğini taşıdığı için küçük bir sarmalayıcı yetti.
2. **Betik hatası: anahtar sırası.** "Son ada boyutu 1000×600" denetimi JSON anahtarlarının alfabetik sırada olduğunu varsaydı; günlükte `{"w":1000,"h":600,"dpr":1,"t":"resize"}`. Günlük ve son görüntü boyutun doğru olduğunu gösteriyor. x11-bare'deki tek kırmızı bu.
3. **Betik hatası: mutter'da yanlış pencere.** mutter 46 çerçeveyi ayrı bir istemciyle çiziyor ve çerçeve penceresi aynı başlığı taşıyor. `xdotool search --name … | head -1` çerçeveyi (0x600004) buldu; uygulama penceresi onun içinde +14+49'da. Bu yüzden tıklar kaydı, `windowsize` çerçeveyi boyutlandırdı, "Kapat" tıkı ıskaladı. Görüntüdeki gri piksel (223,220,217) çerçevenin başlık çubuğu. X11 ve XWayland'de aynı. Düzeltme: betik pencereyi başlıktan değil, uygulamanın `island_create` satırındaki `xid`'den almalı.
4. **kwin X11: ilk tıklar ulaşmadı, nedeni bilinmiyor.** İlk görüntü alınamadı (`xwd` başarısız), yerel düğmeye ve adaya ilk tıklar ulaşmadı. Sonra boyut adımları çalıştı, son görüntü doğru, x64'te "Kapat" tıkı çalıştı (arm64'te çalışmadı). Tahmin (ölçülmedi): betik başladığında kwin pencereyi henüz yönetmiyordu; ağaç dökümünde pencere hâlâ kökün doğrudan çocuğu. kwin günlüğünde süsleme eklentisi (`org.kde.breeze`) bulunamadı. Ada kaynaklı olup olmadığı tek koşudan ayırt edilemiyor.
5. **kwin Wayland: Xwayland çöktü.** `kwin_wayland --virtual --xwayland` altında Xwayland 23.2.6 iki mimaride de bölütleme hatasıyla düştü; uygulama hiç başlamadı. Bu, adanın değil ortamın sonucu. Ekransız kwin ile ölçmek için başka bir yol gerekli (iç içe oturum, farklı kwin sürümü ya da gerçek oturum).
6. **CSP başlığı özel şemada uygulanıyor.** `script-src 'self'` ile satır içi betik çalışmadı, `island.js` çalıştı; yani WebKitGTK özel şema yanıtındaki CSP başlığını uyguluyor ve `'self'` bu kökenle eşleşiyor. plan/03 bunu "doğrulanmadı" diye işaretlemişti. Asıl köprü ve gezinme engeli testi wqeph2'nin işi.
7. **Odak.** x11-bare'de adadaki alana tıklayınca alan odak aldı ve yazı ulaştı; ardından yerel düğme yine çalıştı. Pencere yöneticisi altında odak devri kanıtlanmadı. Klavyeyle geçiş (Tab, F6) h5mf9j'nin işi.
8. **Kapanış sırası.** Ada önce, pencere sonra kapatılıyor; x11-bare'de çıkış kodu 0, X ya da GTK hatası yok. Pencere yöneticisi pencereyi kendisi kapatırsa ne olduğu denenmedi (GTK, altından kaybolan pencere için X hatasında süreci durdurabilir).
9. **Lisans.** wry'nin Linux bağımlılıkları (gtk-rs 0.19, webkit2gtk 3.1, soup3) MIT. `cargo deny` güvenlik uyarısı vermedi. Tek engel `target-lexicon` lisansıydı (yukarıda). WebKitGTK ve GTK sistem kitaplıkları LGPL ve dinamik bağlanıyor; kopyalanan GPL kodu yok.

## Açık noktalar

Koşulmadan bekleyen işler (v3 duraklatıldı; hiçbiri yeni CI koşusu olmadan kapanmaz):

1. `ci/matrix.sh` düzeltmeleri: pencereyi `island_create` satırındaki `xid` ile bul; "son boyut" denetimini anahtar sırasından bağımsız yap; kwin'de pencere yönetilene kadar bekle. Sonra matrisi yeniden koş. mutter X11 ve XWayland için kanıt büyük olasılıkla bununla gelir, ama ölçülmedi.
2. kwin X11'de ilk tıkların neden ulaşmadığını bul (Bulgular 4).
3. KDE Wayland'i ölçmenin bir yolunu bul (Bulgular 5).
4. Gerçek oturumda elle koşu: GNOME ve KDE, X11 ve Wayland. Plan bunu "elle Wayland koşusu" diye istiyor; yerel Linux makinesi yok.
5. Ölçek: yalnız ölçek 1 denendi. GPUI ölçeği `Xft.dpi`'den, GTK `GDK_SCALE` / XSettings'ten okur; ikisi ayrışırsa ada içeriği yanlış ölçekte çizilir. Kesirli ölçekte XWayland bulanıklığı da ölçülmedi.
6. Birden çok ada (bölme başına bir ada), `set_visible`, ada üstünde yerel açılır pencere (8vqsp0), anlık görüntü, çökme kurtarması denenmedi.
7. Ubuntu 24.04 dışı dağıtım ve sürüm (Plasma 6, daha yeni GNOME) denenmedi.
8. `crates` ve `s1-hello` iş akışlarının macOS işleri bu koşuda iptal edildi; Linux ve Windows işleri geçti.

## Kabul

- [ ] UI-S1.4: GNOME ve KDE'de X11 ve Wayland (XWayland) oturumlarında ada çalışıyor

İşaretlenmedi. Kanıt yalnız pencere yöneticisiz X11 için tam. GNOME için kısmi (açılış, yerleşim, çizim, köprü), KDE X11 için kısmi ve bir açıklanmamış hata var, KDE Wayland için hiç yok.

## Yeniden koşmak için

```
cargo build --locked --release -p s1-island-linux
crates/s1-island-linux/ci/matrix.sh target/release/faustian-island-linux out            # beş oturum
crates/s1-island-linux/ci/matrix.sh target/release/faustian-island-linux out2 x11-bare  # tek oturum
```

CI: `gh workflow run s1-island-linux -R denizgolbas/faustian --ref item/a155pd`. Yerelde: `docker build -t faustian-s1-island-linux crates/s1-island-linux/ci` (imaj bu çalışmada bitmeden durduruldu, denenmedi).
