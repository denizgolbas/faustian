# S3 raporu: bugünkü kabuk ve altı sohbet, bölme başına ayrı web görünümünde (psd1cs; UI-S3.1 … UI-S3.6)

Ayrıntı, yöntem ve bütün tablolar: [`spikes/psd1cs/RAPOR.md`](../../spikes/psd1cs/RAPOR.md). Kod: `crates/s3-chats`. PR: #169. Bütün sayılar tek CI koşusundan: `s3-chats` koşusu 51790580213, commit c6f1388 (GitHub koşucuları: Linux ve Windows, x64 ve arm64; GPU'suz, 4 sanal çekirdek, tek koşu). **macOS'ta hiçbir şey ölçülmedi** (bu denemenin macOS barındırıcısı yok; macOS CI koşucusu yok).

## macOS (ikinci adım, PR #173)

Ayrıntı: [`spikes/psd1cs/RAPOR-macos.md`](../../spikes/psd1cs/RAPOR-macos.md). `s3-chats` koşusu 51808118251, commit 36525dc, `macos-15-intel` koşucusu (Intel Core i7-8700B, 4 sanal çekirdek, 14 GB, macOS 15.8.3, sanallaştırılmış grafik, piksel oranı 1). Apple silikonlu koşucu (`macos-15`) bir saatte gelmedi; ondan sayı yok.

| Ölçü (macOS koşucusu, WKWebView) | Değer | Bütçe / kural |
|---|---|---|
| Sohbet adası başına web içerik süreci, 300 öğelik sohbet, yaratılınca | 42,6–47,5 MB | G0 kuralı ≤ 35 MB |
| Aynı, bir tur akıttıktan sonra (`chats-5`) | 47,1–51,4 MB | ≤ 35 MB |
| Neredeyse boş sohbetle (4 öğe), yaratılınca / bir tur sonra | 16,0–20,8 / 24,9–27,1 MB | – |
| `chats-5`: uygulama / WebKit (web içerik + GPU + ağ) / birlikte | 58,6 / 271,7 (248,8 + 18,0 + 4,9) / 330,3 MB | uygulama ≤ 110, adalar ≤ 195; B14 ≤ 400 (hub 70 ve MCP 25 dahil; onlarla 425) |
| Yaratılırken tam bir yeni web içerik süreci beliren ada | 6 / 6 | – |
| Donuktan canlıya, girdi alana kadar: ortanca / en çok (5 tur) | 710 / 1.057 ms | B2 ≤ 500 ms |
| Altı akış: barındırıcının yolladığı / planlanan güncelleme; sayfa gecikmesi p95 (en kötü); yetişen | 471 / 2.294; 161 ms; 0 / 6 | – |
| Sayfalar: betik hatası; planın CSP'siyle stil özniteliği raporu; `style-src-attr` ile | 0; 190; 0 | – |
| Öz sınama (5 kasıtlı hata, 6 koşu) | 6 / 6 yakalandı | – |

Okuma: bellek sayıları makinenin hızına bağlı değil ve koşucunun piksel oranı 1 olduğu için gerçek bir Mac için alt sınıra yakın; **"ada başına ≤ 35 MB" bu sayıyla tutmuyor**. Süre ve kare sayıları 4 çekirdekli, sanal grafikli Intel koşucusuna ait; R-mac'e taşınamaz. Bu Mac'te gizli pencereli yerel deneme (Apple M5; kapı sayısı değil) bellekte aynı yönde (yaratılınca 46–48 MB), akışta barındırıcı 2.294 güncellemenin hepsini yolladı.

## Sonuç (Linux ve Windows, PR #169)

- **Windows kökeni:** köprü v0'ın `https://faustian-island.<tür>/` yazımında tür TLD oluyor (`chat`, `shell`, `web` devredilmiş TLD'ler). CI'da paket yakalamayla ölçüldü: ada sayfası kendi sıkı CSP'siyle yalnız yüklenirken bile WebView2 `faustian-island.chat` adını DNS'e soruyor. `.invalid`, `.test`, `.example` de soruluyor; **yalnız `.localhost` hiç sorulmuyor**. Öneri: `https://faustian-island.<tür>.localhost`. **Karar verildi (plan/13, 25 Aralık 2026) ve `fix/origin-localhost` PR'ıyla uygulandı**: köprü (`s1-bridge/src/origin.rs`, üç işlev), barındırıcı testleri ve `s3-chats`; DNS yakalama bir CI denetimi oldu (bir ada adı sorulursa kırmızı).
- **v2 sayfaları değişmeden ada olarak çalışıyor.** Betik hatası yok. Planın CSP'si yalnız `style="…"` özniteliklerini durduruyor (sohbette 2, kabukta 6 yer); `style-src-attr 'unsafe-inline'` ile konsol temiz.
- **Altı canlı akış:** WebView2'de 6/6 yetişiyor. WebKitGTK'da (CI koşucuları) yazılım bileşikleştirme açıkken hiçbir kipte yetişmiyor; kapalıyken ada başına web süreciyle iki koşucuda 6/6, tek web süreciyle (altı sayfa tek iş parçacığında) birinde 6/6, öbüründe 0/6.
- **Bellek: ada bütçesi (195 MB) ölçülen hiçbir kipte tutmuyor.** WebView2: ada başına 56–66 MB (neredeyse boş sayfayla 22–29 MB), `chats-5`'te adalar 386–397 MB. WebKitGTK: koşucuda GPU olmadığı için yazılım GL sayıları şişiriyor; o kapalıyken ortak süreçte ada başına 14–23 MB, `chats-5`'te adalar 289–293 MB.
- **Donuktan canlıya:** Windows koşucularında 229–255 ms, Linux koşucularında 0,4–1,4 s. B2 (≤ 500 ms) R-mac için; ölçülmedi.
- **Kaydırma:** son 200 öğe çiziliyken (belge değişmeden) Windows'ta düşen kare yok; 5.000 öğenin hepsi çizilince (108 bin düğüm) var. Yukarı kaydırırken "200 öğe daha çiz" adımının kare maliyeti ölçülmedi: ilk geçiş günlüğün üstüne varmadı (düzeltme, raporda §7). Çizilen öğe sınırı gerekli. B8 yazılı açık.
- **G0 önerisi:** bu deneme yedeğe (yerel sohbet günlüğü) geçişi ne tetikliyor ne eliyor: (1) kapının ölçütü (R-mac'te ada başına ≤ 35 MB) hiç ölçülmedi, G0 öncesi sahibin Mac'inde elle ölçülmeli (macOS barındırıcısı gerekir); o ölçüm tutarsa bölme başına adayla devam; (2) Windows'ta ada başına 56–66 MB ölçütün üstünde: ada bütçesi ya da canlı ada sayısı ayarlanmalı (gizli + düşük bellek düzeyi ölçüldü, donuk kadar geri veriyor); (3) Linux'ta "tek web süreci" altı canlı akışla birlikte güvenle tutmuyor. Karar sahibin.

## Sayılar

### Windows kökeni: hangi ad DNS'e gidiyor (paket yakalama ve DNS İstemcisi günlüğü)

**Windows x64** (sorunlar: [])

| Kip | Ana makine | DNS'te arandı | Paketlerde | DNS İstemcisi günlüğünde | Sayfa çalışıyor | hello ms | Kendi ana makinesine WebSocket | CSP raporu |
|---|---|---|---|---|---|---|---|---|
| ada CSP'si | `faustian-island.chat` | evet | evet | hayır | evet | 8274 | error event, 1 ms | 2 |
| ada CSP'si | `faustian-island.chat.localhost` | hayır | hayır | hayır | evet | 270,7 | error event, 0 ms | 2 |
| ada CSP'si | `faustian-island.chat.invalid` | evet | evet | evet | evet | 260,6 | error event, 1 ms | 2 |
| ada CSP'si | `faustian-island.chat.test` | evet | evet | evet | evet | 253,3 | error event, 1 ms | 2 |
| ada CSP'si | `faustian-island.chat.example` | evet | evet | evet | evet | 281,3 | error event, 1 ms | 2 |
|  | denetim adları | sistem: evet, motor: hayır | evet |  |  |  | pcapng 41404 bayt |  |
| `connect-src` açık | `faustian-island.chat` | evet | evet | evet | evet | 2220 | error event, 49 ms | 0 |
| `connect-src` açık | `faustian-island.chat.localhost` | hayır | hayır | hayır | evet | 7783 | error event, 566 ms | 0 |
| `connect-src` açık | `faustian-island.chat.invalid` | evet | evet | evet | evet | 393,9 | error event, 59 ms | 0 |
| `connect-src` açık | `faustian-island.chat.test` | evet | evet | evet | evet | 283,7 | error event, 46 ms | 0 |
| `connect-src` açık | `faustian-island.chat.example` | evet | evet | evet | evet | 300,2 | error event, 16 ms | 0 |
|  | denetim adları | sistem: evet, motor: evet | evet |  |  |  | pcapng 68668 bayt |  |

**Windows arm64** (sorunlar: [])

| Kip | Ana makine | DNS'te arandı | Paketlerde | DNS İstemcisi günlüğünde | Sayfa çalışıyor | hello ms | Kendi ana makinesine WebSocket | CSP raporu |
|---|---|---|---|---|---|---|---|---|
| ada CSP'si | `faustian-island.chat` | evet | evet | evet | evet | 996,1 | error event, 0 ms | 2 |
| ada CSP'si | `faustian-island.chat.localhost` | hayır | hayır | hayır | evet | 219,0 | error event, 1 ms | 2 |
| ada CSP'si | `faustian-island.chat.invalid` | evet | evet | evet | evet | 220,3 | error event, 1 ms | 2 |
| ada CSP'si | `faustian-island.chat.test` | evet | evet | evet | evet | 232,7 | error event, 0 ms | 2 |
| ada CSP'si | `faustian-island.chat.example` | evet | evet | hayır | evet | 225,6 | error event, 0 ms | 2 |
|  | denetim adları | sistem: evet, motor: hayır | evet |  |  |  | pcapng 51180 bayt |  |
| `connect-src` açık | `faustian-island.chat` | evet | evet | evet | evet | 320,9 | error event, 270 ms | 0 |
| `connect-src` açık | `faustian-island.chat.localhost` | hayır | hayır | hayır | evet | 228,0 | error event, 2 ms | 0 |
| `connect-src` açık | `faustian-island.chat.invalid` | evet | evet | evet | evet | 231,3 | error event, 82 ms | 0 |
| `connect-src` açık | `faustian-island.chat.test` | evet | evet | evet | evet | 226,6 | error event, 20 ms | 0 |
| `connect-src` açık | `faustian-island.chat.example` | evet | evet | evet | evet | 212,2 | error event, 49 ms | 0 |
|  | denetim adları | sistem: evet, motor: evet | evet |  |  |  | pcapng 99564 bayt |  |

Linux x64: `faustian-island://chat`, çalışıyor: evet, hello 278,7 ms

Linux arm64: `faustian-island://chat`, çalışıyor: evet, hello 502,3 ms

### UI-S3.1: sayfalar

| Koşucu | CSP | Denetim | Betik hatası | CSP raporu (yalnız stil özniteliği) | Başka CSP raporu | Kabuk durumu (çizilen / gönderilen) |
|---|---|---|---|---|---|---|
| Linux x64 | plan | 37/37 | 0 | 190 | 0 | 35 / 35 |
| Linux x64 | plan + `style-src-attr 'unsafe-inline'` | 30/30 | 0 | 0 | 0 | 35 / 35 |
| Linux arm64 | plan | 37/37 | 0 | 190 | 0 | 35 / 35 |
| Linux arm64 | plan + `style-src-attr 'unsafe-inline'` | 30/30 | 0 | 0 | 0 | 35 / 35 |
| Windows x64 | plan | 37/37 | 0 | 190 | 0 | 35 / 35 |
| Windows x64 | plan + `style-src-attr 'unsafe-inline'` | 30/30 | 0 | 0 | 0 | 35 / 35 |
| Windows arm64 | plan | 37/37 | 0 | 190 | 0 | 35 / 35 |
| Windows arm64 | plan + `style-src-attr 'unsafe-inline'` | 30/30 | 0 | 0 | 0 | 35 / 35 |

CSP raporlarının kaynağı (plan CSP'si):

| Koşucu | Sayfa | Kaynak satır | Rapor sayısı |
|---|---|---|---|
| Linux x64 | chat | `chat.js:455` | 6 |
| Linux x64 | shell | `shell/shell.js:30` | 184 |
| Linux arm64 | chat | `chat.js:455` | 6 |
| Linux arm64 | shell | `shell/shell.js:30` | 184 |
| Windows x64 | chat | `chat.js:455` | 6 |
| Windows x64 | shell | `shell/shell.js:30` | 184 |
| Windows arm64 | chat | `chat.js:455` | 6 |
| Windows arm64 | shell | `shell/shell.js:30` | 184 |

### UI-S3.2: altı sohbet aynı anda akıyor

| Koşucu | Güncelleme (giden / planlanan), 6 sohbet | Karakter/sn (sohbet başına) | Uygulama gecikmesi ms: ortanca / p95 / en çok (en kötü sohbet) | Sayfa işleyicisi ms: ortanca / p95 / en çok (en kötü) | Yetişen sohbet (p95 ≤ 500 ms) | Kare aralığı ms (ortanca; en kötü p95; en çok) | Düşen kare (6 sohbet toplamı) |
|---|---|---|---|---|---|---|---|
| Linux x64 · tek web süreci | 2294 / 2294 | 167–214 | 4269 / 6877 / 6918 | 10,0 / 16,0 / 26,0 | 0 / 6 | 49; 2354; 5951 | 2914 |
| Linux x64 · tek web süreci · bileşikleştirme kapalı | 2294 / 2294 | 167–214 | 61,2 / 197,0 / 213,4 | 4,0 / 6,0 / 11,0 | 6 / 6 | 18; 96; 212 | 3397 |
| Linux x64 · ada başına web süreci | 2294 / 2294 | 167–214 | 595,3 / 1879 / 2080 | 33,0 / 75,0 / 110,0 | 0 / 6 | 32; 886; 1794 | 3898 |
| Linux x64 · ada başına web süreci · bileşikleştirme kapalı | 2294 / 2294 | 167–214 | 6,1 / 9,3 / 25,8 | 5,0 / 7,0 / 21,0 | 6 / 6 | 16; 20; 44 | 37 |
| Linux arm64 · tek web süreci | 2294 / 2294 | 167–214 | 2961 / 3921 / 3982 | 8,0 / 13,0 / 25,0 | 0 / 6 | 57; 3005; 4021 | 2371 |
| Linux arm64 · tek web süreci · bileşikleştirme kapalı | 2294 / 2294 | 167–214 | 419,6 / 1053 / 1154 | 7,0 / 9,0 / 16,0 | 0 / 6 | 29; 408; 1146 | 3302 |
| Linux arm64 · ada başına web süreci | 2294 / 2294 | 167–214 | 779,7 / 1855 / 1929 | 34,0 / 64,0 / 89,0 | 0 / 6 | 35; 628; 1897 | 3393 |
| Linux arm64 · ada başına web süreci · bileşikleştirme kapalı | 2294 / 2294 | 167–214 | 8,7 / 12,9 / 17,6 | 7,0 / 10,0 / 16,0 | 6 / 6 | 16; 22; 34 | 220 |
| Windows x64 | 2294 / 2294 | 167–214 | 3,2 / 7,4 / 23,1 | 2,1 / 3,3 / 7,7 | 6 / 6 | 15,6; 15,7; 15,8 | 0 |
| Windows arm64 | 2294 / 2294 | 167–214 | 3,7 / 4,5 / 7,6 | 2,2 / 2,5 / 6,9 | 6 / 6 | 15,6; 15,7; 15,8 | 0 |

### UI-S3.3 ve `chats-5`: bellek (Linux: PSS; Windows: özel çalışma kümesi)

| Koşucu | Paylaşım | Öğe | İlk ada MB (motor) | 2.–6. ada eklenince **toplamın** artışı MB (uygulama dahil; en az–en çok) | Yeni web süreci olan ada | chats-5 sakin: uygulama / adalar / toplam MB | 6 sohbet + kabuk MB | 3'ü ılık MB (düşük bellek düzeyi) | 3'ü donuk MB |
|---|---|---|---|---|---|---|---|---|---|
| Linux x64 | ortak | 300 | 274,8 | 35,6–113,5 | 1 / 6 | 193,9 / 907,9 / 1102 | 1262 | 1265 (0) | 1175 |
| Linux x64 | ayrı | 300 | 272,8 | 166,2–181,2 | 6 / 6 | 168,5 / 1301 / 1470 | 1829 | 1826 (0) | 1190 |
| Linux x64 | ortak | 4 | 242,3 | 74,1–93,0 | 1 / 6 | 188,8 / 790,6 / 979,4 | 1147 | 1150 (0) | 1074 |
| Linux x64 · bileşikleştirme kapalı | ortak | 300 | 147,4 | 14,4–22,7 | 1 / 6 | 193,5 / 289,1 / 482,6 | 507,0 | 507,8 (0) | 498,5 |
| Linux x64 · bileşikleştirme kapalı | ayrı | 300 | 147,5 | 55,8–64,9 | 6 / 6 | 172,5 / 458,8 / 631,3 | 736,8 | 734,5 (0) | 546,4 |
| Linux x64 · bileşikleştirme kapalı | ortak | 4 | 123,3 | 2,7–4,9 | 1 / 6 | 188,8 / 185,3 / 374,1 | 387,4 | 388,3 (0) | 387,2 |
| Linux arm64 | ortak | 300 | 282,4 | 46,2–115,8 | 1 / 6 | 196,5 / 901,8 / 1098 | 1273 | 1276 (0) | 1196 |
| Linux arm64 | ayrı | 300 | 284,2 | 180,6–203,2 | 6 / 6 | 171,4 / 1362 / 1533 | 1917 | 1917 (0) | 1252 |
| Linux arm64 | ortak | 4 | 249,8 | 73,5–85,8 | 1 / 6 | 191,7 / 798,8 / 990,5 | 1185 | 1188 (0) | 1111 |
| Linux arm64 · bileşikleştirme kapalı | ortak | 300 | 151,7 | 14,3–22,4 | 1 / 6 | 196,5 / 292,9 / 489,4 | 515,0 | 515,1 (0) | 509,7 |
| Linux arm64 · bileşikleştirme kapalı | ayrı | 300 | 151,5 | 62,4–84,1 | 6 / 6 | 177,4 / 516,0 / 693,4 | 808,3 | 808,5 (0) | 597,2 |
| Linux arm64 · bileşikleştirme kapalı | ortak | 4 | 124,6 | 3,3–6,1 | 1 / 6 | 190,7 / 211,9 / 402,6 | 416,8 | 417,0 (0) | 415,8 |
| Windows x64 | ortak | 300 | 99,8 | 57,6–65,1 | 6 / 6 | 22,9 / 385,8 / 408,7 | 497,8 | 301,4 (3) | 297,0 |
| Windows x64 | ayrı | 300 | 99,9 | 97,2–104,1 | 6 / 6 | 23,0 / 547,6 / 570,5 | 731,4 | 542,8 (3) | 407,9 |
| Windows x64 | ortak | 4 | 67,6 | 21,8–27,1 | 6 / 6 | 18,7 / 247,1 / 265,8 | 312,8 | 206,6 (3) | 204,2 |
| Windows arm64 | ortak | 300 | 103,5 | 56,3–65,7 | 6 / 6 | 21,6 / 396,6 / 418,2 | 505,5 | 304,5 (3) | 300,2 |
| Windows arm64 | ayrı | 300 | 104,4 | 97,7–109,0 | 6 / 6 | 21,6 / 578,1 / 599,7 | 763,6 | 555,9 (3) | 418,5 |
| Windows arm64 | ortak | 4 | 69,1 | 24,5–28,9 | 6 / 6 | 17,4 / 258,1 / 275,5 | 325,6 | 213,1 (3) | 211,9 |

Bütçe (plan/03 §4.8, R-mac): uygulama ≤ 110, hub ≤ 70, `faustian-mcp` ≤ 25, adalar ≤ 195 MB; B14 toplamı ≤ 400 MB (öbür platformlar ≤ 500). Hub ve `faustian-mcp` bu denemede yok; ölçülen uygulama + adalar.

Ada başına bellek ölçme yöntemi: ada yaratılırken süreç listesinin farkı (WebView2'de her kipte, WebKitGTK'da ada başına süreç kipinde 6/6 adada tam bir yeni web süreci). WebKitGTK ortak süreçte ada başına süreç yok; orada yalnız toplam artış ölçülebilir.

### UI-S3.4: ilk çizim ve donuktan canlıya

| Koşucu | Süreçteki ilk ada: hello / sohbet çizildi / ekranda (ms) | Sonraki 5 ada, ortanca: hello / sohbet çizildi / ekranda (ms) | Sayfanın kendi çizim süresi ms (v2 `rendered.ms`), 6 ada ortancası | Donuktan canlıya, girdi alana kadar ms: ortanca / p95 / en çok (5 tur) | Gizliden görünüre ms: ortanca / p95 / en çok |
|---|---|---|---|---|---|
| Linux x64 · tek web süreci | 219,8 / 495,1 / 626,5 | 370,8 / 521,7 / 611,4 | 155 | 876,8 / 908,6 / 908,6 | 17,7 / 17,9 / 17,9 |
| Linux x64 · tek web süreci · bileşikleştirme kapalı | 121,5 / 377,0 / 449,0 | 311,0 / 439,8 / 497,3 | 124 | 702,5 / 719,7 / 719,7 | 17,4 / 17,8 / 17,8 |
| Linux x64 · ada başına web süreci | 177,4 / 438,8 / 553,9 | 112,9 / 408,7 / 512,1 | 236 | 658,5 / 860,8 / 860,8 | 17,7 / 19,9 / 19,9 |
| Linux x64 · ada başına web süreci · bileşikleştirme kapalı | 111,8 / 357,4 / 420,1 | 75,9 / 337,2 / 408,1 | 206 | 417,6 / 431,3 / 431,3 | 17,2 / 17,2 / 17,2 |
| Linux arm64 · tek web süreci | 189,4 / 589,7 / 776,5 | 577,3 / 822,4 / 963,6 | 242 | 1329 / 1369 / 1369 | 18,1 / 24,8 / 24,8 |
| Linux arm64 · tek web süreci · bileşikleştirme kapalı | 133,1 / 527,6 / 657,4 | 540,8 / 773,0 / 881,1 | 238 | 1221 / 1235 / 1235 | 17,6 / 18,0 / 18,0 |
| Linux arm64 · ada başına web süreci | 183,5 / 589,7 / 784,9 | 125,6 / 567,0 / 756,2 | 367 | 817,7 / 905,1 / 905,1 | 18,2 / 18,2 / 18,2 |
| Linux arm64 · ada başına web süreci · bileşikleştirme kapalı | 130,2 / 521,8 / 648,5 | 91,2 / 514,6 / 648,2 | 349 | 634,9 / 640,5 / 640,5 | 17,8 / 17,8 / 17,8 |
| Windows x64 | 584,1 / 778,4 / 818,4 | 71,5 / 209,7 / 258,5 | 103 | 241,9 / 255,4 / 255,4 | 29,3 / 31,3 / 31,3 |
| Windows arm64 | 278,7 / 424,0 / 468,2 | 72,0 / 189,1 / 231,7 | 87 | 236,0 / 237,1 / 237,1 | 29,4 / 30,3 / 30,3 |

v2 ile yan yana (v2 sayıları başka makinede, kaynaklarından): görünür sohbet canlı ~1,3–1,9 s (plan/09 B2); 3.000 öğelik sohbetin sayfada çizimi 24 ms, yeniden gösterimde 13–15 ms (v2 `docs/plans/memory.md`). Ayrıntı raporda §6.

### UI-S3.5: 5.000 öğelik sohbette kaydırma (saniyede 3.000 px, 20 s'lik geçişler)

| Koşucu | Tam güncelleme (bayt) | Sohbet çizildi ms (sayfanın kendi süresi) | En üste gidince 5.000 öğe çizildi (ms) | Belgedeki düğüm | Son 200 öğe çiziliyken: kare, ortanca aralık / p95 / en çok ms, düşen | 5.000 öğe çiziliyken: kare, ortanca aralık / p95 / en çok ms, düşen |
|---|---|---|---|---|---|---|
| Linux x64 | 4638305 | 866,7 (105) | 5000 öğe, 10918 ms | 108401 | 1188; 17 / 19 / 84; 19 | 92; 218 / 244 / 271; 0 |
| Linux x64 · bileşikleştirme kapalı | 4638305 | 1711 (100) | 5000 öğe, 6174 ms | 108401 | 1307; 16 / 17 / 17; 0 | 962; 20 / 28 / 47; 12 |
| Linux arm64 | 4638305 | 2106 (195) | 5000 öğe, 15385 ms | 108401 | 1143; 17 / 23 / 151; 55 | 68; 301 / 318 / 335; 0 |
| Linux arm64 · bileşikleştirme kapalı | 4638305 | 2248 (198) | 5000 öğe, 9078 ms | 108401 | 1306; 16 / 17 / 17; 0 | 956; 21 / 24 / 35; 1 |
| Windows x64 | 4638305 | 502,1 (104) | 5000 öğe, 3749 ms | 108401 | 1281; 15,6 / 15,7 / 15,8; 0 | 1265; 15,6 / 15,7 / 203,2; 16 |
| Windows arm64 | 4638305 | 472,4 (81) | 5000 öğe, 3358 ms | 108401 | 1281; 15,6 / 15,7 / 15,8; 0 | 1264; 15,6 / 15,7 / 249,9; 17 |

## Sorunlar

1. **Windows kökeninde tür TLD oluyor ve ad DNS'e gidiyor.** Çözüm `.localhost` (karar verildi, `fix/origin-localhost` ile uygulandı); plan/03 §4.2'nin asıl tasarımı (`CoreWebView2CustomSchemeRegistration`) hâlâ açık, wry kullanmıyor.
2. **v2 sayfalarında 8 stil özniteliği yeri** planın CSP'sine takılıyor (`chat.js:463`, `:524`; `shell.js:66`, `:73`; `panels/accounts.js:64`, `:76`; `areas/projeler.js:1264`, `:1265`).
3. **Kabuğun Ajanlar alanı sohbeti satır içi `srcdoc` çerçevesinde açıyor**: planın CSP'siyle çalışamaz, tur 2 kararına da aykırı; v3'te kalkmalı.
4. **WebView2'de her ada kendi işleyici sürecinde**; ortak ortam işleyiciyi paylaştırmıyor. Taban ada başına 22–29 MB.
5. **WebKitGTK'da tek web süreci altı sayfayı tek ana iş parçacığına bağlıyor**; bellek kazancı ile altı canlı akış birlikte tutmuyor.
6. **GPU'suz koşucuda WebKitGTK ve GPUI yazılım GL ile çiziyor**; Linux bellek ve kare sayıları bununla şişiyor. Gerçek GPU'lu makinede ölçüm yok.
7. **WebKitGTK ortak süreçte web görünümünü yok etmek belleği geri vermiyor**; WebView2'de gizli + düşük bellek düzeyi, yok etmek kadar geri veriyor (özel çalışma kümesinde).
8. **v2 sayfası çizilen öğe sayısını sınırlamıyor**: 5.000 öğe 108 bin düğüm; WebView2'de bile kare düşüyor.
9. **Barındırıcı → sayfa yönünde ileti sınırı yok**: 4,6 MB'lık tam güncelleme tek betik olarak gitti; plandaki 4 MiB yolu bunu karşılamaz, sayfalama gerekir.
10. **macOS ölçülmedi**; R-mac'e bağlı kutular açık.

## Denetimlerin öz sınaması

CI'da (Linux) beş kasıtlı hata, altı koşu; altısı da yakalandı (ayrıntı raporda §9). Köken deneyinin dedektörü kendi denetim adlarıyla sınanıyor. Sahte hub'ın hız denetimi kendi sabitlerine karşı ölçüyordu (inceleme buldu; raporda §11): `fix/origin-localhost` PR'ında bir birim testi 40 ms ve saniyede 240 karakteri yazıyla sabitliyor.
