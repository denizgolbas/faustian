# S10: Simülatör kareleri GPU dokusu olarak: rapor (tfpc7q)

Kaynak: plan/03-ui-stack.md §5 madde 4: "15 fps'lik bir JPEG akışını GPUI resmi olarak çiz; CPU'yu bugünkü önizleme sayfasıyla ölç". Kabul ölçütü: "CPU kullanımı v2 ile yan yana yazıldı".

## Kısa yanıt

**GPUI dokusu, v2 önizlemesinin CPU'sunun yaklaşık %45'ini harcıyor.**
- Aynı 15 fps JPEG akışında GPUI ortalama %4,6 (p95 %7,0), v2'nin önizleme zinciri ortalama %10,4 (p95 %16,1). İkisi de tek çekirdeğe göre ve 5 × 60 s koşunun medyanı.
- Bellek: GPUI'nin tepe RSS'i 55 MiB (footprint 94 MiB). v2 zincirinin tepe RSS'i 1158 MiB (footprint 801 MiB).
- İki taraf da her koşuda 15 fps gösterdi.

Sınır: v2 tarafı **headless Chrome, gerçek v2.app değil**. v2'nin sayfa kodu ve mesaj yolu çalıştı; Electron'un ve VS Code çalışma tezgâhının payı ölçülmedi. **Gerçek v2 büyük olasılıkla daha yüksek çıkar.**

## Sonuç (5 × 60 s, medyan)

| | ortalama CPU % | p95 CPU % | tepe RSS (MiB) | footprint (MiB) | gösterilen fps |
|---|---|---|---|---|---|
| v2 önizleme (headless Chrome zinciri) | 10,4 | 16,1 | 1158 | 801 | 15 |
| GPUI doku (`s10-gpui`) | 4,6 | 7,0 | 55 | 94 | 15 |
| 24 Aralık yarım koşu, v2 (1 × 30 s; yukarıdakilere karışmaz) | 12,1 | — | — | — | 14,4 |
| 24 Aralık yarım koşu, GPUI (1 × 30 s; yukarıdakilere karışmaz) | 4,3 | — | — | — | 15,0 |

- CPU yüzdesi tek çekirdeğe göre (%100 = bir çekirdek tam dolu).
- Yalnız çizen tarafa bakılırsa (v2'de yalnız Chrome süreçleri; hub ve extension host hariç), v2'nin medyanı %9,6.
- 24 Aralık yarım koşusu ikinci GPUI koşusunda kesilmişti; p95'i ve belleği yok. Ham sayıları: [`s10/24aralik/`](s10/24aralik/sonuc.jsonl).

## Koşular

| koşu | başlarken yük (1 dk) | GPUI ort. | GPUI p95 | GPUI tepe RSS | v2 ort. | v2 p95 | v2 tepe RSS |
|---|---|---|---|---|---|---|---|
| 1 | GPUI 11,07 ⚠ · v2 7,72 | 3,9 | 5,0 | 58,7 | 9,7 | 16,1 | 1139,6 |
| 2 | GPUI 5,02 · v2 5,93 | 4,6 | 6,0 | 55,0 | 10,5 | 18,0 | 1169,7 |
| 3 | GPUI 4,93 · v2 3,48 | 4,7 | 7,0 | 55,3 | 10,7 | 17,9 | 1157,8 |
| 4 | GPUI 4,37 · v2 3,98 | 4,9 | 7,0 | 54,8 | 10,4 | 14,0 | 1178,1 |
| 5 | GPUI 4,33 · v2 10,38 ⚠ | 4,3 | 7,0 | 55,2 | 10,0 | 16,1 | 1033,7 |
| **medyan** | | **4,6** | **7,0** | **55,2** | **10,4** | **16,1** | **1157,8** |

- ⚠ işaretli koşular yüksek yükte başladı: 1 dakikalık yük ortalaması 10'un üstündeydi, makinede 10 çekirdek var. v2 #5'in bitişinde yük 14,72'ydi.
- İşaretli koşular ötekilerden ayrılmıyor. Onlar çıkarılınca medyanlar 4,65 (GPUI) ve 10,45 (v2) oluyor.
- Gösterilen kare: GPUI her koşuda 900/900 (gecikme 0), v2 898–900.
- GPUI'de kare başına süre: JPEG çözme 1,9–2,2 ms; güncelleme, yerleşim, boyama ve Metal'e gönderme 0,8 ms.

## Ölçülen sınır (iki taraf aynı)

İki tarafta da ekrana son sunum (CAMetalLayer / pencere) ve WindowServer bileşimi ölçüme girmiyor: ekrana hiçbir pencere çıkmıyor. JPEG çözme iki tarafta da ölçülen ağacın içinde; GPUI'de önceden çözülmüş kare kullanılmıyor.

**GPUI doku: tek süreç, `s10-gpui`**
- Çözücü iş parçacığı her karede JPEG'i RGBA'ya çözüyor ve BGRA'ya çeviriyor.
- Ana iş parçacığı GPUI güncellemesini, yerleşimi ve boyamayı yapıyor, kareyi sprite atlasına yüklüyor ve Metal'e gönderiyor.
- Çizici, GPUI'nin gerçek Metal ekran dışı çizicisi (`gpui =0.3.0`, `bench-support`, `current_headless_renderer`).
- Eski karenin dokusu her karede bırakılıyor (`drop_image`).

**v2 önizleme: süreç ağacı, `node exthost.js` ve altındakiler**

| süreç | yaptığı | 60 s'de CPU saniyesi |
|---|---|---|
| `hub (node)` | Kareleri bellekten okuyor, v2'nin hub'ı gibi `devFrame` JSON satırına (base64 JPEG) koyuyor. "Yalnız ack gelince en yeni kare" kuralını uyguluyor (`extension/devices/screens.js`). | 0,3 |
| `exthost (node)` | Satırı JSON'dan çözüyor, data URL'yi kuruyor, sayfaya `{type:'frame', src}` gönderiyor (`extension/preview.js` `onFrame`). | 0,4 |
| `chrome renderer` | v2'nin önizleme kartı (`.simwrap` / `.simimg`): `img.src = data URL` (base64 ve JPEG çözme dahil), `onload`'da ack (`extension/media/previewview.js`). | 2,3–2,7 |
| `chrome gpu` | Chrome 159, headless, GPU bileşimi açık. | 1,5 |
| `chrome browser` | | 1,1–1,3 |
| `chrome utility` | | 0,2 |

Sayfaya giden mesaj, VS Code webview'ının `postMessage`'ı yerine CDP üzerinden taşınıyor (`Runtime.callFunctionOn`).

## Düzenek ve yöntem

- **Kareler:**
  - Bir simülatör ekran görüntüsünden 150 JPEG üretildi. v2'nin idb ayarları kullanıldı (`extension/devices/ios.js`): yarı boyut 603×1311, kalite 60, 15 fps.
  - Her kare bir öncekinden 12 px daha kaydırılmış, yani hiçbiri bir öncekiyle aynı değil; hiçbir taraf kareyi "değişmedi" diye atlayamaz.
  - İki taraf aynı kümeyi oynatıyor. Çizilen alan 400×870 pt, 2x.
- **Ölçer ([`s10/olc.py`](s10/olc.py)):**
  - Komutu başlatıyor ve saniyede bir, `ps` ile ağacın (komut ve başlattığı her süreç) toplam CPU süresini ve RSS'ini okuyor.
  - Pencere: ilk 4 s (3 s ısınma + 1 s) ve son 2 s (kapanış) dışarıda; 57–59 s kalıyor.
  - Ortalama = penceredeki CPU süresi / pencere süresi. p95 = saniyelik yüzdelerin 95. yüzdeliği; `ps`'in 0,01 s çözünürlüğü yüzünden yaklaşık 1 puanlık adımlarla.
  - Tepe RSS = ağacın RSS toplamının en yükseği. Chrome süreçleri arasında paylaşılan sayfalar burada birden çok kez sayılıyor; bu yüzden koşunun ortasında bir kez de `footprint(1)` toplamı alındı (paylaşılan sayfalar bir kez sayılır).
- **Sıra ([`s10/kos.sh`](s10/kos.sh)):**
  - İki taraf sırayla, 5'er kez × 60 s koştu.
  - Her koşunun başında yük kaydedildi ([`s10/yuk.txt`](s10/yuk.txt)).
  - Her saniye öndeki uygulama kaydedildi: ölçülen süreçlerden hiçbiri öne gelmedi. Bu kayıt depoya konmadı, çünkü içinde makinedeki başka uygulamaların adları var.
  - Koşu başına bütün sayılar: [`s10/sonuc.jsonl`](s10/sonuc.jsonl).
- **Makine:** Apple M5, 10 çekirdek, 32 GB, macOS 26.5.1. Node 24.18.0, Chrome 159.0.8154.113. Deneme kodu release profiliyle derlendi.
- **Zaman:** 28 Aralık 2026, 18:45–18:56. Makine boş değildi; başka işler dönüyordu, yük 3,5–11 arasıydı.
- **Geçici kök:** çalışma kopyası ve kareler geçici bir klasördeydi, Chrome profili de geçici bir klasördü. Sahibin Faustian verisine, gerçek hesaba ve çalışan v2'ye dokunulmadı. Başlatılan her süreç koşu sonunda kapandı.
- **Deneme kodu:** [`spikes/s10/`](../../spikes/s10/README.md), yani `crates/sim_kare` (`s10-gpui`, `kareler`), `v2/` (`hub.js`, `exthost.js`, `page.html`) ve karelerin üretildiği ekran görüntüsü (`sim-ekran.png`). Ürün kodu değil, CI'da çalışmıyor. Ölçer, sıra betiği ve ham sayılar burada, `s10/` altında.

## Sınırlar

- **Headless Chrome, gerçek v2.app değil.**
  - v2'nin önizlemesi Electron'un (Chromium) içinde, VS Code webview'ında (iframe) çalışıyor; mesaj ana süreç IPC'siyle ve gerçek hub soketiyle taşınıyor.
  - Burada aynı sayfa kodu ve aynı mesaj yolu ayrı bir headless Chrome'da çalıştı.
  - Electron'un ve çalışma tezgâhının kendi payı (workbench renderer, IPC) ölçülmedi. Gerçek v2'nin CPU'su büyük olasılıkla bundan yüksektir.
- **Ekrana sunum ve WindowServer bileşimi iki tarafta da yok.** Gerçek bir pencerede ikisine de bir pay eklenir.
- **Kare kaynağı yalnız v2 tarafında ayrı bir süreç.**
  - v2 tarafında hub ve base64/JSON taşıma ölçüme dahil; toplamın yaklaşık 1 puanı.
  - GPUI tarafında kareler bellekte, taşıma yok.
  - Yalnız çizen taraf karşılaştırması (v2 Chrome %9,6 ile GPUI %4,6) bu farkı dışarıda bırakıyor.
- **Makine boş değildi.** İki taraf sırayla koştuğu için yük ikisine eşit dağıldı; işaretli iki koşu ötekilerden ayrılmıyor.
- **Tek makine, Apple silikonu.** Referans makinelerde (S12) ölçülmedi.
