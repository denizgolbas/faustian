# S3 raporu, ek: macOS (WKWebView) barındırıcısı ve ölçümü (psd1cs, ikinci adım)

Ana rapor: [`RAPOR.md`](RAPOR.md) (PR #169; Linux ve Windows). Bu ek, orada "ölçülmedi" denen macOS içindir. Kod: `crates/s3-chats/src/host_mac.rs`, `mem.rs`'in macOS kısmı, `ci/run-mac.sh`, `ci/hidden-macos.sh`; iş akışında `macos` işi. Taslak PR: #173 (dal `item/psd1cs-mac`, #169'un üstünde).

Bütün kapı sayıları tek bir CI koşusundan: `s3-chats` koşusu 51808118251 (elle başlatıldı, `workflow_dispatch`), commit 36525dc. macOS işi iki koşucu türünde tanımlı. **`macos-15-intel` (x86_64) koştu ve yeşil.** `macos-15` (arm64, Apple silikonu) koşucusu, koşu başlatıldıktan bir saat sonra hâlâ gelmemişti; yani **Apple silikonlu bir koşucudan sayı yok**. İlk başlatma (koşu 51801754744, commit aac44f6) aynı Intel koşucu türünde 8 senaryodan 7'sini geçti; düşen denetim barındırıcının gönderme hızıydı (§4, akış). O hız makineye bağlı bir sonuç olduğu için artık denetim değil, raporlanan sayı; ikinci koşu bu değişiklikle.

**Bu sayılar bir GitHub koşucusundan, gerçek bir Mac'ten değil.** Sahibin kuralı referans makine almamak; "R-mac'te ada başına ≤ 35 MB" sorusu burada bir CI koşucusunun sayısıyla yanıtlanıyor. Ne dediği ve ne demediği §6'da.

## Kısa yanıt

1. **macOS barındırıcısı çalışıyor**: aynı 8 senaryo koşusu WKWebView'da yeşil, kasıtlı hataların altısı da yakalandı. v2 sayfaları değişmeden çiziliyor; planın CSP'si burada da yalnız stil özniteliklerini durduruyor.
2. **G0 kuralı (ada başına ≤ 35 MB) bu koşucuda tutmuyor.** Her sohbet adası kendi web içerik sürecinde (6/6). 300 öğelik sohbetle süreç başına **42,6–47,5 MB** (yaratıldıktan 3 s sonra), bir tur akıttıktan sonra **47,1–51,4 MB**. Neredeyse boş sohbetle 16,0–20,8 MB, bir tur sonra 24,9–27,1 MB.
3. **`chats-5`: uygulama 58,6 MB + WebKit 271,7 MB = 330,3 MB.** Ada bütçesi 195 MB; hub (70) ve `faustian-mcp` (25) paylarıyla 425 MB, B14'ün 400 MB'ının üstünde.
4. **Donuktan canlıya ortanca 0,71 s, en çok 1,06 s** (5 tur): B2 (≤ 500 ms) bu koşucuda tutmuyor. Sonradan Apple silikonlu `macos-15` koşucusunda (sanal M1) beş koşunun ortancası 555 ms; orada da tutmuyor (§4, UI-S3.4).
5. **Altı akış**: sayfalar kendilerine geleni 0,2 s içinde uyguluyor, ama barındırıcının ana iş parçacığı bu koşucuda v2'nin hızında yollayamıyor (planlanan 2.294 güncellemenin 471'i; geç kalan adımlar birleşiyor). "Yetişti" 0/6.
6. Koşucu zayıf bir Intel sanal makinesi (4 çekirdek, sanallaştırılmış grafik, 30 kare/sn): **bellek sayıları gerçek bir Mac için anlamlı bir alt sınır, süre ve kare sayıları değil** (§6).

## 1. Barındırıcı

- Bölme başına bir WKWebView. S1'in macOS barındırıcısı (esk68f, `s1-island/src/mac.rs`) gibi kuruluyor: web görünümünü, `faustian-island://` şema işleyicisini, sayfa → barındırıcı iletisini ve gezinme kuralını wry veriyor; görünüm GPUI'nin kendi NSView'undan çıkarılıp GPUI'ye `NativeView` olarak veriliyor. Fark sayıda: pencerenin kök görünümü bölmeleri ada kimliğiyle tutuyor ve her `NativeView`'u kendi dikdörtgeninde çiziyor.
- Öbür iki barındırıcıyla aynı arayüz (`create`, `set_visible`, `post`, `destroy`); senaryolar ve denetimler aynı kod. Köken `faustian-island://<tür>` (ana makine adı yok; ana rapordaki Windows sorunu burada yok).
- macOS'ta süreç paylaşımı için ayar yok (plan/03 §4.2): her WKWebView kendi web içerik sürecini alıyor. `--sharing` burada bir şey değiştirmiyor; tek kip koşuldu.
- WKWebView'da ılık durum için bellek düzeyi yok; "ılık" adımı yalnız gizlemek.

## 2. Bellek nasıl ölçüldü, ne sayıldı

- Sayı: süreç başına `phys_footprint` (`proc_pid_rusage`), Etkinlik Monitörü'nün "Bellek" sütunu; plan/03 §4.8'deki ilk ölçümün kullandığı ölçü.
- **Sayılanlar**: uygulamanın kendi süreci (GPUI penceresi, barındırıcı, sahte hub) ve bu uygulamanın WebKit süreçleri: web içerik süreçleri (`com.apple.WebKit.WebContent`, ada başına bir tane), ağ süreci (`com.apple.WebKit.Networking`) ve GPU süreci (`com.apple.WebKit.GPU`).
- **Hangi WebKit süreci bu uygulamanın**: macOS'ta WebKit süreçleri uygulamanın torunu değil (XPC hizmetleri, launchd başlatır). Bir `com.apple.WebKit.*` süreci şu iki koşulla sayılıyor: uygulama başlarken yoktu (başlangıçta var olanlar başkasının) ve sistem "kimin adına çalışıyor" bilgisini veriyorsa (`responsibility_get_pid_responsible_for_pid`; genel başlıkta olmayan bir libSystem işlevi, çalışma anında aranıyor, yoksa yalnız ilk koşul kalır) bu uygulamayla aynı sorumluya bağlı.
- **Ada başına**: öbür iki işletim sistemindeki yöntemin aynısı. Ada yaratılmadan önce ve sonra örnek alınır; arada beliren web içerik süreci o adanındır; belleği doğrudan okunur.
- **Sayılmayanlar**: WindowServer'ın ve çekirdeğin bu pencereler için tuttuğu bellek; hub, `faustian-mcp` ve ajan süreçleri (bu denemede yok). `phys_footprint` sürecin sahip olduğu grafik yüzeylerini içerir; başka sürecin sahip olduklarını içermez.

## 3. Koşucu

`macos-15-intel` (GitHub'ın barındırdığı), koşunun kendi çıktısından:

```
ProductName:		macOS
ProductVersion:		15.8.3
BuildVersion:		24H241
cpu: Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz
cores: 4
memory MB: 14336
model: Macmini6,2
      Chipset Model: Apple Paravirtualized Graphics Device
      VRAM (Total): 64 MB
      Vendor: Apple (0x106b)
      Metal Support: Metal 2
          Resolution: 1920 x 1080 (1080p FHD - Full High Definition)
Safari/WebKit: 20621.3.11.11.3
```

Yani: Intel Core i7-8700B, 4 sanal çekirdek, 14 GB, macOS 15.8.3, sanallaştırılmış grafik (Apple Paravirtualized Graphics, Metal 2), 1920 × 1080 ekran, piksel oranı 1 (retina değil). İkili x86_64. Pencere 1280 × 760, sohbet bölmesi 318 × 359 CSS pikseli. WebKit'in sürümü sistemle gelen (çerçeve sürümü 20621.3.11.11.3).

Pencere gerçekten gösterildi ve öne alındı (CI koşucusunun ekranı; kimsenin masası değil): gizli pencerede WKWebView animasyon karesi almıyor. Her koşuda ekranın bir görüntüsü eserde (`runs/<koşu>/screen.png`).

## 4. Sayılar

### Sayfalar (UI-S3.1)

| Koşucu | CSP | Denetim | Betik hatası | CSP raporu (yalnız stil özniteliği) | Başka CSP raporu | Kabuk durumu (çizilen / gönderilen) | Sayfa görünür mü (`visibilityState`) | Bölme (CSS px), DPR |
|---|---|---|---|---|---|---|---|---|
| macOS x64 (Intel) | plan | 37/37 | 0 | 190 | 0 | 35 / 35 | visible | 318 × 359, 1 |
| macOS x64 (Intel) | plan + `style-src-attr 'unsafe-inline'` | 30/30 | 0 | 0 | 0 | 35 / 35 | visible | 318 × 359, 1 |

### Altı sohbet aynı anda akıyor (UI-S3.2)

| Koşucu | Güncelleme (giden / planlanan), 6 sohbet | Uygulama gecikmesi ms: ortanca / p95 / en çok (en kötü sohbet) | Sayfa işleyicisi ms: ortanca / p95 / en çok (en kötü) | Yetişen sohbet (p95 ≤ 500 ms) | Kare aralığı ms (ortanca; en kötü p95; en çok) | Düşen kare (6 sohbet toplamı) |
|---|---|---|---|---|---|---|
| macOS x64 (Intel) | 471 / 2294 | 51,8 / 160,7 / 215,8 | 13,0 / 61,0 / 121,0 | 0 / 6 | 41; 151; 517 | 1048 |

### Bellek (UI-S3.3, `chats-5`)

**macOS x64 (Intel), 300 öğelik sohbetler** (ölçü: phys_footprint)

| Adım | Toplam MB | Uygulama MB | WebKit toplamı MB | Web içerik süreçleri MB (adet) | GPU süreci MB | Ağ süreci MB |
|---|---|---|---|---|---|---|
| window only | 26,2 | 26,2 | 0,0 | 0,0 (0) | 0,0 | 0,0 |
| 1 chat island(s) | 112,3 | 46,8 | 65,4 | 47,5 (1) | 13,0 | 4,9 |
| 2 chat island(s) | 159,3 | 49,3 | 110,0 | 90,1 (2) | 15,0 | 4,9 |
| 3 chat island(s) | 207,2 | 53,1 | 154,1 | 133,7 (3) | 15,4 | 5,0 |
| 4 chat island(s) | 253,4 | 57,4 | 196,0 | 175,1 (4) | 15,9 | 5,0 |
| 5 chat island(s) | 299,2 | 58,9 | 240,3 | 218,9 (5) | 16,4 | 5,0 |
| chats-5 steady | 330,3 | 58,6 | 271,7 | 248,8 (5) | 18,0 | 4,9 |
| 6 chat island(s) | 378,8 | 60,7 | 318,0 | 291,8 (6) | 21,3 | 4,9 |
| six chats and the shell | 408,2 | 64,0 | 344,2 | 314,7 (7) | 24,6 | 4,9 |
| three chats warm (hidden) | 403,2 | 64,0 | 339,2 | 313,5 (7) | 20,8 | 4,9 |
| three chats frozen (web views destroyed) | 259,9 | 62,6 | 197,3 | 172,0 (4) | 20,4 | 4,9 |

| Sohbet adası | Yaratılırken beliren web içerik süreci | O sürecin belleği MB (yaratıldıktan 3 s sonra) | Toplamdaki artış MB |
|---|---|---|---|
| 1 | 1 | 47,5 | 86,1 |
| 2 | 1 | 42,6 | 47,1 |
| 3 | 1 | 44,1 | 47,8 |
| 4 | 1 | 42,6 | 46,2 |
| 5 | 1 | 45,0 | 45,7 |
| 6 | 1 | 43,0 | 48,4 |

`chats-5` sakin durumda web içerik süreçleri (MB): 51,4, 47,1, 50,2, 49,2, 50,9; uygulama 58,6, WebKit toplamı 271,7, birlikte 330,3 MB.

**macOS x64 (Intel), 4 öğelik sohbetler** (ölçü: phys_footprint)

| Adım | Toplam MB | Uygulama MB | WebKit toplamı MB | Web içerik süreçleri MB (adet) | GPU süreci MB | Ağ süreci MB |
|---|---|---|---|---|---|---|
| window only | 26,5 | 26,5 | 0,0 | 0,0 (0) | 0,0 | 0,0 |
| 1 chat island(s) | 75,3 | 42,8 | 32,6 | 18,5 (1) | 12,0 | 2,1 |
| 2 chat island(s) | 98,2 | 42,9 | 55,3 | 39,3 (2) | 13,8 | 2,2 |
| 3 chat island(s) | 114,9 | 43,1 | 71,7 | 55,4 (3) | 14,2 | 2,2 |
| 4 chat island(s) | 133,4 | 43,3 | 90,1 | 73,2 (4) | 14,7 | 2,2 |
| 5 chat island(s) | 152,1 | 43,6 | 108,5 | 90,7 (5) | 15,6 | 2,2 |
| chats-5 steady | 190,5 | 43,2 | 147,3 | 129,9 (5) | 15,3 | 2,1 |
| 6 chat island(s) | 217,1 | 43,7 | 173,4 | 148,9 (6) | 22,4 | 2,1 |
| six chats and the shell | 244,7 | 46,6 | 198,2 | 172,0 (7) | 24,1 | 2,1 |
| three chats warm (hidden) | 237,5 | 46,6 | 191,0 | 171,1 (7) | 17,8 | 2,1 |
| three chats frozen (web views destroyed) | 167,4 | 46,5 | 120,8 | 101,2 (4) | 17,5 | 2,2 |

| Sohbet adası | Yaratılırken beliren web içerik süreci | O sürecin belleği MB (yaratıldıktan 3 s sonra) | Toplamdaki artış MB |
|---|---|---|---|
| 1 | 1 | 18,5 | 48,8 |
| 2 | 1 | 20,8 | 22,8 |
| 3 | 1 | 16,0 | 16,7 |
| 4 | 1 | 18,7 | 18,6 |
| 5 | 1 | 18,6 | 18,6 |
| 6 | 1 | 19,0 | 26,6 |

`chats-5` sakin durumda web içerik süreçleri (MB): 27,1, 24,9, 26,9, 25,6, 25,4; uygulama 43,2, WebKit toplamı 147,3, birlikte 190,5 MB.

Bütçe (plan/03 §4.8, R-mac): uygulama ≤ 110, hub ≤ 70, `faustian-mcp` ≤ 25, adalar ≤ 195 MB (5 sohbet adası, her biri ≤ 32 MB, artı GPU ve ağ ~23 MB); B14 toplamı ≤ 400 MB. G0 kuralı: gerçek sohbet adası ≤ 35 MB.

### İlk çizim ve donuktan canlıya (UI-S3.4)

| Koşucu | Süreçteki ilk ada: hello / sohbet çizildi / ekranda (ms) | Sonraki 5 ada, ortanca: hello / sohbet çizildi / ekranda (ms) | Sayfanın kendi çizim süresi ms (v2 `rendered.ms`), 6 ada ortancası | Donuktan canlıya, girdi alana kadar ms: ortanca / p95 / en çok (5 tur) | Gizliden görünüre ms: ortanca / p95 / en çok |
|---|---|---|---|---|---|
| macOS x64 (Intel) | 391,3 / 996,3 / 1221 | 181,7 / 608,9 / 799,0 | 313 | 710,1 / 1057 / 1057 | 45,6 / 57,2 / 57,2 |

Donuktan canlıya beş turun süreleri (yaratma isteğinden yazı kutusunun metin almasına): 696, 710, 699, 1.057, 754 ms. Anlık görüntü çizimi yok; web görünümü sıfırdan.

**Sonradan: Apple silikonlu koşucuda (29 Aralık 2026).** `s3-chats` iş akışı `macos-15` koşucusunda da (`aarch64-apple-darwin`; `machine.txt`: Apple M1 (Virtual), VirtualMac2,1, 3 çekirdek) koşuyor. v3'teki son beş koşunun `switch` senaryosu, donuktan canlıya girdi alana kadar (ms, beşer tur):

| Koşu (commit) | Beş tur | Ortanca |
|---|---|---|
| 52244636615 (438dc950) | 828,4; 622,2; 617,9; 483,1; 603,5 | 617,9 |
| 52296812640 (a9b816cb) | 712,5; 821,1; 756,3; 675,8; 634,9 | 712,5 |
| 52364404722 (652f6f98) | 706,5; 571,7; 554,9; 543,5; 484,3 | 554,9 |
| 52428253125 (71135174) | 1649; 405,9; 434,9; 434,9; 397,9 | 434,9 |
| 52456970343 (343befd1) | 778,4; 526,1; 503,5; 497,0; 442,9 | 503,5 |

Beş koşunun ortancalarının ortancası **554,9 ms**; 25 turun ortancası 571,7 ms, en çok 1.649 ms, 25 turun 8'i ≤ 500 ms. B2 (≤ 500 ms) bu koşucuda da tutmuyor; yalnız bir koşunun ortancası (434,9) altında. Koşucu sanal bir M1 (3 çekirdek), R-mac değil; koşular arasında commit değişiyor, ama bu aralıkta `crates/s3-chats`, `crates/s1-bridge`, `v2` ve `s3-chats.yml` değişmedi; fark koşucudan.

### 5.000 öğelik sohbette kaydırma (UI-S3.5)

| Koşucu | Sohbet çizildi ms (sayfanın kendi süresi) | En üste gidince 5.000 öğe çizildi | Belgedeki düğüm | Boşta 2 s: kare, ortanca aralık ms, düşen | Son 200 öğe çiziliyken: kare, ortanca aralık / p95 / en çok ms, düşen | 5.000 öğe çiziliyken: kare, ortanca aralık / p95 / en çok ms, düşen |
|---|---|---|---|---|---|---|
| macOS x64 (Intel) | 1497 (417) | 5000 öğe, 49982 ms | 108401 | 62; 33; 0 | 596; 33 / 36 / 342; 9 | 81; 239 / 319 / 371; 1 |

## 5. Denetimlerin öz sınaması (macOS'ta)

Linux'takiyle aynı beş kasıtlı hata, altı koşu (`ci/mutations.sh`, `RUNNER=ci/run-mac.sh`, `test-hooks` derlemesi):

```
macOS x64 (Intel)
CAUGHT page-error in render: "no script error, failed resource or unhandled rejection" is red (6 check(s)), exit 1
CAUGHT page-error in render-style-attr: "nothing a console would show as an error" is red (6 check(s)), exit 1
CAUGHT no-full-update in render: "every chat page drew its chat" is red (1 check(s)), exit 1
CAUGHT drop-updates in stream: "every streamed update reached the page" is red (6 check(s)), exit 1
CAUGHT short-chat in scroll: "every item was drawn" is red (1 check(s)), exit 1
CAUGHT blind-sampler in memory-shared: "the sampler sees the engine's processes" is red (1 check(s)), exit 1
```

## 6. "R-mac'te ada başına ≤ 35 MB": bu sayı ne diyor, ne demiyor

Planın kuralı (plan/12 R2-1, plan/03 §4.8): gerçek sohbet adası R-mac'te 35 MB'ı aşarsa ya da B14 bozulursa yedek, yerel sohbet günlüğü. R-mac bir M1 MacBook Air (8 GB) olarak tanımlı; alınmadı ve alınmayacak (plan/13). Burada ölçülen makine o değil.

**Ne diyor:**

- WKWebView her adaya ayrı bir web içerik süreci veriyor ve v2'nin sohbet sayfası o süreçte, bu koşucuda, 43–51 MB tutuyor. Neredeyse boş sayfa bile 16–27 MB. Kural 35 MB; ölçülen değer kuralın üstünde ve fark küçük değil (300 öğelik sohbette en düşük değer 42,6 MB).
- Bu, işlemciye ve hıza bağlı bir sayı değil: sürecin bellek ayak izi (JS yığını, DOM, stil, yazı tipleri, WebKit'in süreç başına sabit payı). Makine yavaş diye küçülüp büyümez.
- Koşucunun piksel oranı 1. Gerçek Mac ekranları 2: aynı sayfanın çizim yüzeyleri dört kat piksel tutar. Koşucu sayısı bu yüzden gerçek bir Mac için **alt sınıra yakın** okunmalı; daha düşük çıkması için bir neden görünmüyor.
- Bu Mac'teki gizli yerel deneme (Apple M5, piksel oranı 2, arm64; §7; **kapı sayısı değil**) aynı yönde: yaratılınca 46–48 MB, bir tur sonra 67–76 MB.
- Plan/03 §4.8'deki ilk ölçüm (aynı M5, 300 iletili sentetik sayfa, ~60 KB betik) ada başına 27–28 MB bulmuştu ve "gerçek sohbet sayfası daha ağır olacak" demişti. Oldu: v2'nin gerçek sayfasıyla 1,5–1,8 katı.

**Ne demiyor:**

- Apple silikonlu bir Mac'in sayısını vermiyor: arm64 koşucu gelmedi; koşan ikili x86_64, işletim sistemi macOS 15 (sahibin Mac'i 26). WebKit sürümü ve mimari süreç başına sabit payı birkaç MB oynatabilir; hangi yöne, ölçülmedi.
- Bellek baskısı altındaki davranışı (8 GB'lık bir makinede sıkıştırma, takas) göstermiyor; koşucuda 14 GB var ve baskı yoktu.
- **Süreler ve kareler R-mac'e taşınamaz.** Koşucu 4 çekirdekli bir Intel sanal makinesi, grafik sanallaştırılmış, sayfalar saniyede 30 kare alıyor. Donuktan canlıya 0,7–1,1 s, akışta barındırıcının yetişememesi ve kaydırmadaki kare sayıları bu makinenin sayıları. Aynı akış senaryosu bu Mac'te gizli yerel denemede (kapı sayısı değil) planlanan 2.294 güncellemenin hepsini yolladı ve sayfalar p95 6–10 ms geride kaldı.

**Sonuç (öneri; karar sahibin):** "ada başına ≤ 35 MB" kuralı, eldeki tek macOS CI sayısıyla, **tutmuyor**; yerel deneme de aynı yönde. Plana göre bu, yedeği (yerel sohbet günlüğü) tetikler; ya da kural ve ada bütçesi (195 MB) v2 sayfasının gerçek ağırlığına göre yeniden yazılır (ör. ada başına ~50 MB, görünmeyenler donuk: ana rapor §8'deki seçenekler). Bu deneme ikisinden birini seçmiyor; seçmek için gereken sayı artık var. B2 için Apple silikonlu bir koşucu ya da sahibin Mac'inde elle koşu gerekir; bu barındırıcıyla ikisi de mümkün (`ci/run-mac.sh` CI için, `ci/hidden-macos.sh` gizli pencerede yalnız bellek için anlamlı).

## 7. Bu Mac'te yerel denemeler (CI değil; kapı sayısı değil)

RULES.md UPDATE 2 ile: ikili geçici bir `.app` içine sarıldı (`LSUIElement`), `open -g -j -n` ile gizli başlatıldı, pencere hiç gösterilmedi; koşu boyunca LaunchServices'e soruldu (her örnekte uygulama türü `UIElement`, hiç öne gelmedi; `render` 1.188, `memory` 5.037 örnek). İş bitince kapandı ve `.app` silindi.

- `render`: 37/37 denetim (WKWebView'da betik hatası yok; CSP yalnız stil özniteliklerini durduruyor).
- `memory` (**yerel, gizli pencere, Apple M5, macOS 26.5.1, makine başka işlerle meşgul; kapı sayısı değil**): her adaya bir web içerik süreci (6/6); 300 öğelik sohbetle yaratılınca 45,7–48,0 MB, `chats-5`'te (bir tur sonra) 66,5–75,8 MB; uygulama 84,9, WebKit 396,8, birlikte 481,7 MB. 4 öğelik sohbetlerle 22,2–31,0 MB ve 41,7–54,4 MB. Gizli pencerede sayfa çizilmediği için grafik payı gösterilen pencereden farklı olabilir.
- `stream` (**yerel, gizli; kapı sayısı değil**): barındırıcı planlanan 2.294 güncellemenin hepsini yolladı; uygulama gecikmesi p95 5,8–9,9 ms.
- Gizli pencerede sayfalar animasyon karesi almadı (`visibilityState: hidden`); akış, geçiş ve kaydırma yerel olarak koşulmadı.

## Kabul kutuları: bu adımın değiştirdikleri

| Kutu | Önce | Şimdi | Gerekçe |
|---|---|---|---|
| chats-5 senaryosunda editörün kendi belleği ölçüldü ve B14 (≤ 400 MB) ile karşılaştırıldı | açık | **işaretlenebilir** | Üç işletim sisteminde CI'da uygulama + adalar ölçüldü. macOS koşucusunda 330 MB; hub ve `faustian-mcp` bütçe paylarıyla (95 MB) 425 MB > 400. Hub ve MCP hâlâ yazılmadı; payları bütçe sayısı |
| UI-S3.1: sayfalar konsol hatası olmadan çiziliyor | açık | açık | WKWebView'da da aynı: betik hatası yok, planın CSP'si stil özniteliklerini durduruyor |
| UI-S3.2: 6 sohbet gerçekçi hızda akıyor | açık | açık | macOS koşucusunda barındırıcı v2 hızında yollayamadı (0/6); Windows'ta 6/6; Linux'ta yalnız yazılım GL'siz |
| UI-S3.3: R-mac/R-win/R-linux rakamları; ada başına bellek ölçme yöntemi seçildi | açık | **işaretlenebilir** | Üç işletim sistemi için CI koşucusu rakamları var (referans makine alınmıyor); yöntem üçünde aynı: yaratılırken süreç farkı, macOS'ta ad ve sorumlu süreçle |
| UI-S3.4: R-mac'te donuktan B2 ≤ 500 ms | açık | açık | macOS koşucusunda ölçüldü ve tutmuyor (ortanca 710 ms, en çok 1.057 ms); koşucu Intel sanal makinesi, R-mac değil |
| UI-S3.6: G0 için karar yazıldı; sahip okudu | açık | açık | öneri bu ekle güncellendi (§6); sahibin okuması bekleniyor |
