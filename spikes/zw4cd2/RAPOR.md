# zw4cd2 · ED-S4-03 · Rope'u dosyadan paralel kurma, açılış süresi, bellek, parça boyu

Deneme S4'ün üçüncü alt işi. Plan: plan/04-editor-core-deep.md §2.1 (`from_reader_parallel`) ve §9
(ED-S4-03). Kod: `spikes/s4/crates/kod_rope` (6gk242'nin `kod_rope`'u üstüne).

## Kabul

| Ölçüt | Sonuç |
|---|---|
| CHUNK_MAX 64/128/256/512'de açılış süresi ve bellek raporu | **Var** (§3, §4). 1024 de ölçüldü. |
| 100 MB ≤ 1 sn'de açılır ("R-mac") | **Evet, geniş payla.** R-mac yok (sahip kararı, plan/13): sahibin Mac'inde (Apple M5, 10 çekirdek), **yük ortalaması ~22–28 altında** paralel açılış ortancası 58–255 ms; varsayılan 256'da **64 ms**. Tek iş parçacığıyla bile 314–485 ms. Ubuntu CI (4 iş parçacığı): 156–278 ms (§5). |
| Seçilen boyda rope belleği ≤ 1,5× dosya | **Bugünkü tasarımla macOS'ta hiçbir boyda değil** (64→2,93×, 128→2,19×, 256/512/1024→1,82×; Linux'ta 1,59–2,76×). **1024 + `no-wide-bits` deneme düzeniyle iki sistemde de evet: macOS 1,455× (sıralı) / 1,463× (paralel), Linux 1,449×**, pay dar. Seçim önerisi §6'da; karar z68jk3'ün (S4 raporu). |

Kabul kutusu bu yüzden **işaretlenmedi**: üç koşuldan ikisi varsayılan kodla tutuyor, bellek koşulu yalnız
varsayılanı değiştiren bir düzenle tutuyor. Hangisinin seçileceği z68jk3'ün kararı.

## 1. Ne yapıldı

- **`Rope::from_reader_parallel(r, threads, cancel)`** (plan/04 §2.1'deki imza). Çağıran iş parçacığı
  dosyayı **blok blok** okur (blok = 4096 tam parça: 256'da 1 MiB, 1024'te 4 MiB). Blok sonundaki yarım
  karakter bir sonraki bloğa taşınır. Her blok bir rayon görevine gider: UTF-8 denetimi → parçalara bölme
  (`split_with_max`, `from_str` ile aynı) → alt ağaç (`SumTree::from_iter`). Sonunda alt ağaçlar sırayla
  `append` ile bağlanır. Okuma ile kurma üst üste biner.
  - Aynı anda bellekte en çok `threads + 2` blok tutulur (jeton kanalı). Bu yüzden tepe bellek
    "rope + birkaç blok"tur, "rope + bütün dosya" değil (§4).
  - `threads = 0` o anki rayon havuzunu kullanır (genel havuz); `threads > 0` o kadar iş parçacıklı yeni
    havuz kurar.
  - Hatalar: okuyucunun kendi hatası; UTF-8 değilse `InvalidData` ("not UTF-8 at byte N", **ilk** bozuk
    baytın yeri; sonraki bloklar bozuk bulsa bile önceki bloklar yine denetlenir); `cancel` kurulursa
    `Interrupted`. İptal her blok başında bakılır; gecikme en çok bir bloğun kurulma süresi (256'da 1 MiB'lık blok, ~3 ms).
  - Satır sonları olduğu gibi kalır (rope yalnız `\n` sayar). Kodlama algılama ve CRLF bu işin dışında.
  - İnceleme düzeltmeleri (PR #134): `threads = 0` bir havuz iş parçacığından çağrılınca okuyucu jeton
    beklerken havuzun görevlerini kendisi çalıştırır (`rayon::yield_now`); önce tek iş parçacıklı havuzda
    sonsuza dek bekliyordu. Paniğe düşen görev jetonunu geri verir ve okumayı durdurur; panik çağırana
    ulaşır. İkisinin de testi bekçi süreyle çalışır (asılırsa 120 sn'de düşer).
  - Ağaç yapısı `from_str`'den biraz farklı: her blok bir kısa parçayla biter, bu parça `CHUNK_MIN`'in
    altında kalabilir. Metin ve özet aynıdır; `CHUNK_MIN`'i değişmez sayacak kod bunu bilmeli.
- **`CHUNK_MAX` derleme anında ayarlanır:** `KOD_ROPE_CHUNK_MAX=512 cargo …` (64'ün katı, 64..=4096;
  varsayılan 256). `CHUNK_MIN = CHUNK_MAX / 2`. Cargo değişken değişince yeniden derler.
- **İki deneme düzeni (özellik bayrağı, varsayılan kapalı):**
  - `boxed-chunks`: ağaç `ChunkData`'yı satır içinde değil `Box` içinde tutar (iç düğümler küçülür).
  - `no-wide-bits`: 4 baytlık karakter bit haritası yerine yalnız sayısı tutulur. UTF-16 dönüşümleri,
    içinde 4 baytlık karakter olan parçada en çok `CHUNK_MAX` baytlık bir tarama yapar. Parça başına
    `CHUNK_MAX / 8` bayt kazanç.
- **Ölçüm:** `benches/open.rs` (düz `harness = false`; ortak ölçüm takımı jb9f44'ün işi) ve
  `scripts/rope-open-sweep.sh` (her boy × her düzen; her sonuç dosyasına koşu öncesi ve sonrası yük
  ortalamasını yazar). CI: `.github/workflows/s4-kod.yml` içinde `rope-open` işi (macOS-15 ve
  Ubuntu 24.04 × 5 boy). Her işte o boyda `kod_rope` testleri de koşar.
- **Testler** (`src/tests.rs`): 2 yeni proptest (her biri 1.000 durum; `PROPTEST_CASES / 10`) ve 2 birim test.
  - Paralel kurulum, 4–40 baytlık minik bloklar ve 1–50 baytlık kısa okumalarla `String` modeline karşı
    sınanır: metin, özet, parça kuralları ve §2.1'deki her dönüşüm. Minik bloklar, blok sınırını 2/3/4
    baytlık karakterlerin ortasına düşürür.
  - İlk bozuk bayt doğru yerde raporlanır.
  - Kenar durumları: boş girdi; dosya sonunda yarım karakter; ~4 MB'lık çok bloklu metin; baştan iptal.
  - Yerelde 64, 1024, `boxed-chunks`, `no-wide-bits` ve ikisi birlikte koşturuldu: yeşil.

## 2. Nasıl ölçüldü

- **Metin:** `conversions.rs`'deki kod benzeri metin (0–100 karakterlik satırlar, ~%5 çok baytlı
  karakter), 1 MiB ve 100 MiB. Geçici dizine yazılır; sayfa önbelleği sıcak. Soğuk önbellek ölçülmedi
  (`purge` sudo ister).
- **Süre:** 7 tur, ortanca (ve en küçük). Her turda `read` (yalnız `fs::read`, alt sınır), `seq`
  (`fs::read` + UTF-8 + `Rope::from_str`, tek iş parçacığı) ve `par` (`from_reader_parallel(File, 0)`) art
  arda koşar, böylece üçü aynı yükü görür.
- **Bellek:** sayan genel ayırıcı (`GlobalAlloc`), bütün iş parçacıkları. **malloc'un gerçekten verdiği
  boyu** sayar: macOS'ta `malloc_size`, Linux'ta `malloc_usable_size`. Böylece boy sınıfına yuvarlama da
  içeride. `rope` = açılıştan sonra rope'un tuttuğu; `peak` = açılış sırasında aynı anda tutulan en çok
  bellek. İkisi de açılış öncesindeki yığının üstü.
- **Makine:** sahibin Mac'i, Apple M5, 10 çekirdek, 32 GB. Rayon 10 iş parçacığı. **Yük ortalaması her
  koşuda 21–28 arası** (1 dk değeri; diğer ajanlar çalışıyor). Her dosyanın ilk ve son satırında yazılı.
  Ölçümler birer birer, başka derleme yokken koşturuldu.
- **Ham sonuçlar:** `sonuclar/yerel-macos/chunk-<boy>-<düzen>.md` (20 dosya) ve
  `sonuclar/yerel-macos/donusum-*.md` (3 dosya). CI ham sonuçları: `sonuclar/ci-*/` (§5).

## 3. Açılış süresi (yerel, 100 MB, ms)

Ortanca (en küçük). `seq` = tek iş parçacığı, `par` = `from_reader_parallel`. `read` (100 MB) 8,6–13,9 ms.

| CHUNK_MAX | inline seq | inline par | boxed par | inline, no-wide par | boxed, no-wide par |
|---:|---:|---:|---:|---:|---:|
| 64 | 381 | 132 (82) | 255 (219) | 129 (93) | 240 (206) |
| 128 | 324 | 78 (54) | 130 (113) | 64 (61) | 163 (132) |
| **256** | 376 | **64 (55)** | 133 (95) | 77 (58) | 142 (121) |
| 512 | 317 | 58 (50) | 109 (88) | 68 (55) | 99 (89) |
| 1024 | 365 | 65 (46) | 75 (60) | **67 (57)** | 80 (64) |

1 MB: bütün düzenlerde 1,5–5,9 ms (≥ 256'da tek blok, yani `par` ≈ `seq`).

Okuma:
- **100 MB her düzende 1 sn'nin çok altında.** Paralel kurulum ~10 iş parçacığıyla yükte 5–6× hızlandırır.
- `boxed` her parça için ayrı `malloc` yaptığından iki kat yavaş.
- 64 baytlık parçada parça sayısı 1,6 milyon; süre en uzun, bellek en kötü.
- Yük 20'nin üstündeyken sapma büyük (tek tek `par` turları 256 inline'da 54,8–186,8 ms, bütün düzenlerde 46–400 ms arasında); ortanca ve en küçük ikisi de
  verildi.

## 4. Bellek (yerel macOS, 100 MB, dosyanın katı)

`par` (sıralı `from_str` ile fark: ≤ %0,6, blok sınırlarında yarım dolu düğümler).

| CHUNK_MAX | inline | boxed | inline, no-wide | boxed, no-wide |
|---:|---:|---:|---:|---:|
| 64 | 2,933 | 2,787 | 2,933 | 2,787 |
| 128 | 2,194 | 2,142 | 2,194 | 2,142 |
| 256 | 1,828 | 1,821 | 1,828 | 1,821 |
| 512 | 1,829 | 1,661 | 1,829 | 1,661 |
| 1024 | 1,828 | 1,580 | **1,463** (seq 1,455) | 1,580 |

**Tepe bellek** (100 MB): `par` = rope + 1–18 MB (uçuştaki bloklar); `seq` = rope + ~100 MB (dosya tamponu
+ `String`). Örnek, 256 inline: rope 182,8 MiB, tepe `par` 185,6 MiB, tepe `seq` 282,5 MiB.

### Neden 1,5×'e inmiyor: ölçüyle tutan model

Bir yaprak düğümü en çok 12 parça tutar (sum-tree `TREE_BASE = 6`). Yaprak, her parça için hem
`ChunkData`'yı hem de 56 baytlık `TextSummary`'yi satır içinde taşır. Bellek dört kalemden oluşur:

1. **Bit haritaları:** 3 harita × bayt başına 1 bit = metnin 0,375 katı (`no-wide-bits` ile 0,25).
2. **Parça başına özet:** 56 B / `CHUNK_MAX` (256'da 0,22).
3. **İç düğümler yaprak kadar büyük.** İçe alınan `gpui_sum_tree`'de `Node` bir `enum`; iç düğüm de yaprak
   boyunda yer kaplar (256'da 5.072 B). Düğümlerin ~1/11'i iç düğüm, bu da her şeyin üstüne **×1,09**
   ekler. Vendored kod değiştirilmediği için bu iş bunu değiştirmedi.
4. **macOS malloc boy sınıfları:** her iki kuvvet arası dört basamak (… 4096, 5120, 6144, 7168, 8192,
   10240 …), yani %25'e kadar yuvarlama. 512 inline'da düğüm 9.312 B → 10.240 B'lik sınıfa düşer; bu
   yüzden 256, 512 ve 1024 inline aynı 1,82×'e çıkar.

Model: `oran ≈ sınıf(düğüm + 16) / (12 × CHUNK_MAX) × 12/11`. 256 inline: 5.120 / 3.072 × 1,091 =
**1,818** (ölçülen 1,819). 1024 inline no-wide: 16.384 / 12.288 × 1,091 = **1,455** (ölçülen 1,455).
`boxed` için `sınıf(ChunkData) + sınıf(864)/11`: 1024'te (1.536 + 864/11) / 1.024 = **1,577** (ölçülen 1,580). Model inline örneklerde üçüncü ondalıkta,
`boxed` örnekte ikinci ondalıkta tutuyor; 64 ve 128 modelle ayrıca karşılaştırılmadı.

Sonuçlar:
- 64 baytlık parçada 2,93×, Zed'in 64 baytlık parçasıyla 138 MB dosyada gördüğü ~2,9×'le aynı
  (plan/04 §5.3).
- plan/04'teki "256'da ≈ 1,3–1,5×" tahmini tutmadı. Tahmin bit haritalarını, parça başına özeti ve iç
  düğümleri saymamıştı.

## 5. CI (GitHub Actions, ücretsiz koşucular)

[Koşu 51638390305](https://github.com/denizgolbas/faustian/actions/runs/51638390305), commit `d5df380`.
Sonraki `37a2f0f` yalnız `spikes/zw4cd2/`'ye dokunur (rapor ve ham sonuçlar); onun koşusu 51643549375 aynı
bellek oranlarını ve aynı banttaki `par` sürelerini verdi. İnceleme düzeltmeleri (§1) ölçülen yolu
değiştirmez: bench `threads = 0` ile havuz dışından çağırır, orada jeton beklemesi eskisi gibi düz `recv`.
Ham sonuçlar iş artefaktlarından indirildi: `sonuclar/ci-ubuntu-24.04/` (20 dosya, her birinde koşu öncesi
ve sonrası yük ortalaması).

**Ubuntu 24.04, x86_64, 4 rayon iş parçacığı, glibc** (yük ortalaması ~2–4; bellek `malloc_usable_size`
ile), 100 MB:

| CHUNK_MAX | inline par (seq) ms | bellek: inline | boxed | inline, no-wide | boxed, no-wide |
|---:|---:|---:|---:|---:|---:|
| 64 | 169 (554) | 2,761 | 2,878 | 2,624 | 2,627 |
| 128 | 171 (449) | 2,131 | 2,062 | 1,994 | 1,937 |
| 256 | 211 (530) | 1,820 | 1,719 | 1,683 | 1,594 |
| 512 | 158 (454) | 1,664 | 1,547 | 1,527 | **1,422** |
| 1024 | 167 (523) | 1,586 | 1,461 | **1,449** | **1,336** |

Bütün düzenlerde paralel açılış 156–278 ms (4 iş parçacığı), yani 100 MB ≤ 1 sn burada da geniş payla tutuyor.
Linux'ta boy sınıfı yuvarlaması az olduğundan bellek §4'teki modelin yuvarlamasız hâline yakın. 1024 inline
no-wide (1,449×) ve 512/1024 boxed no-wide burada 1,5×'in altında. Bugünkü varsayılan (256 inline) Linux'ta
da 1,82×. `kod_rope` testleri her boyda (64…1024), hem varsayılan hem `boxed-chunks,no-wide-bits` ile yeşil
(1.000 durum). `build` (10.000 durum), fmt, clippy, cargo-deny ve vendor denetimi yeşil.

**macOS-15:** bu rapor yazılırken macOS işleri hâlâ kuyruktaydı (6gk242'de de macOS koşucuları
gecikmiş, iptal olmuştu). macOS sayıları için yerel ölçüm (§3, §4) esas.

## 6. Parça boyu önerisi (z68jk3 için)

Ölçülen seçenekler:

| Seçenek | Bellek (macOS) | 100 MB par | 1 baytlık `replace` (1 / 10 MB) | UTF-16 dönüşümleri |
|---|---:|---:|---:|---|
| Bugünkü varsayılan: 256 inline | 1,82× | 64 ms | 9,6 / 12,6 µs | 88–520 ns |
| 1024 inline | 1,82× | 65 ms | 18,3 / 23,3 µs | 56–918 ns |
| **1024 inline, no-wide** | **1,46×** | 67 ms | 17,2 / 23,9 µs | 146–1.448 ns |

Dönüşüm ölçümü 1 ve 10 MB'ta yapıldı (ham: `sonuclar/yerel-macos/donusum-*.md`, yük ~23).

- **1,5× şartı tutsun isteniyorsa:** 1024 + `no-wide-bits` (inline). İki sistemde de ölçülerek tutan tek
  düzen bu: macOS 1,463×, Linux 1,449×.
  - Bedeli: tuş başına `replace` ~2× (yine de ≤ 25 µs; B4a'nın 2 ms'sinin %1'i), UTF-16 ↔ bayt
    dönüşümleri 2–3× (≤ 1,5 µs).
  - Pay dar (%2,5) ve macOS'un 16.384 B'lik boy sınıfına bağlı: düğüm 16.224 B. `TextSummary`'ye tek bir alan
    eklenirse ya da başka bir ayırıcıya geçilirse 20.480'e atlar ve ~1,82×'e döner.
- **Daha sağlam yollar** (bu işte yapılmadı, kapsam dışı):
  - (a) Sum-tree'de iç düğümün yaprak boyunda olmaması (vendored kodda değişiklik ister): her boyda
    ~%9 kazanç.
  - (b) `TextSummary`'yi küçültmek (56 → ~40 B).
  - (c) Boy sınıfı daha ince bir ayırıcı (ör. mimalloc).
- **Bellek şartı gevşetilecekse:** 256 inline kalsın. En hızlı düzenlemeler, 100 MB'ta 64 ms, 1,82×.

**Benim önerim:** varsayılan şimdilik 256 inline kalsın. 1,5× şartı gerçekten isteniyorsa önce (a)
denensin; 1024 + no-wide bugün tutuyor ama malloc boy sınıfına yaslanıyor. 64 ve 128 elensin (bellek
2,2–2,9×, açılış daha yavaş). `boxed-chunks` elensin (bellekte yalnız 512/1024'te kazanç, açılışta iki
kat yavaş).

## 7. Kalanlar ve başka işlere notlar

- Soğuk önbellekle açılış ölçülmedi (sudo ister). Okuma sıcak önbellekte 100 MB için 8,6–13,9 ms.
- macOS CI işleri kuyrukta kaldı (§5).
- Windows CI matrise konmadı (ölçüm küçük tutuldu). Windows'ta ayırıcının gerçek boyu sayılmıyor, yalnız
  istenen boy sayılıyor.
- UTF-8 olmayan dosyalar `InvalidData` ile reddedilir. Kodlama algılama ve CRLF dönüşümü başka bir işin
  (dosya açma / `kod_text`) konusu.
- `boxed-chunks` ve `no-wide-bits` deneme bayraklarıdır. z68jk3 kararından sonra kazanan varsayılan yapılmalı,
  diğeri silinmeli.
- Sum-tree iç düğüm boyu bulgusu (§4, kalem 3) z68jk3'ün "sum-tree mi Ropey mi" kararına girdi olmalı.
