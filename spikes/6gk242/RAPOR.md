# 6gk242 · ED-S4-02 · `kod_rope` raporu

Deneme S4'ün ikinci alt işi: parçalı rope, `TextSummary`, bayt/karakter/UTF-16/satır dönüşümleri.
Tasarım: plan/04-editor-core-deep.md §2.1. Kod: `spikes/s4/crates/kod_rope`.

## Kabul

| Ölçüt | Sonuç |
|---|---|
| §2.1'deki her dönüşüm için `String` modeline karşı proptest, 10.000 durum, yeşil | **Yeşil** (Ubuntu ve Windows CI; macOS işi dışarıdan iptal edildi, aşağıda) |
| Bir ölçüm, dönüşümlerin 1 MB ile 100 MB arasında O(log n) büyüdüğünü gösteriyor | **Evet, iki okumayla** (aşağıda §3) |

## 1. Ne yapıldı

- **`Rope`**: `kod_sum_tree` (içe alınmış `gpui_sum_tree` 0.3.0) üstünde `SumTree<Chunk>`. `clone` O(1),
  düzenleme yalnız dokunulan yolu kopyalar. Kod sıfırdan yazıldı, Zed'in GPL'li `rope`/`text` paketlerinden
  kopya yok. Yeni bağımlılık yok: `proptest` zaten kilit dosyasındaydı (yalnız dev-dependency olarak bağlandı),
  ölçüm düz `harness = false` (criterion ED-S4-05'in işi).
- **`Chunk`**: en çok `CHUNK_MAX = 256` bayt, satır içinde tutulur (`[u8; 256]`), bir karakteri asla bölmez.
  Üç bit haritası taşır: karakter başları, `\n`'ler, 4 baytlık karakterler (UTF-16'da iki birim).
  Parça içi dönüşümler popcount/select ile O(1); yalnız 4 baytlık karakter içeren parçada UTF-16 → bayt
  hedefi en çok 256 baytlık bir tarama yapar.
- **`TextSummary`**: §2.1'deki alanların hepsi (`len`, `chars`, `len_utf16`, `lines`, ilk/son satır karakter
  sayıları, son satırın UTF-16 boyu, en uzun satır ve karakter sayısı). `+=` birleşmeli; en uzun satırda eşitlikte
  ilk satır seçilir, böylece sonuç ağacın biçiminden bağımsızdır (proptest bunu da sınar).
- **Boyutlar** (sum-tree `Dimension`): `usize` (bayt), `Point`, `PointUtf16`, `OffsetUtf16`, karakter sayısı.
- **API** (§2.1 + birkaç ek): `new`, `from_str`, `len`, `summary`, `max_point`, `replace`, `push`, `append`,
  `slice`, `chunks_in_range`, `reversed_chunks_in_range`, `bytes_in_range`, `chars_at`, `reversed_chars_at`,
  `line_len`, `line_len_utf16`, `offset_to_point`, `point_to_offset`, `offset_to_point_utf16`,
  `point_utf16_to_offset`, `offset_to_offset_utf16`, `offset_utf16_to_offset`, `offset_to_chars`,
  `chars_to_offset`, `point_to_point_utf16`, `point_utf16_to_point`, `clip_offset`, `clip_point`,
  `clip_point_utf16`, `is_char_boundary`; ayrıca `CancelFlag` ve `Bias`.
- **Sınır kuralları** (crate belgesinde yazılı): dönüşümler hiç panik atmaz. Sondan öte ofset → son; son satırdan
  öte satır → metnin sonu; satır sonundan öte sütun → o satırın sonu (`\n`'den önce). Bayt koordinatları
  karakter ortasında kalabilir; karaktere/UTF-16'ya çevrilirken karakter ortası karakterin başına iner, vekil
  çift (surrogate pair) ortası da o karakterin başına (`clip_point_utf16` `Right` ile sonuna). `replace`, `slice`
  ve `str` görünümleri `str` gibi davranır: sınır dışı ya da karakter ortası aralıkta panik.
- **`replace`**: başlangıcı içeren parça (sınırdaysa soldaki) ve bitişten sonraki parça yeni metinle birlikte
  yeniden parçalanır. Böylece tek tek yazılan harfler komşu parçaya katılır; 10.000 tuşta parça sayısı en az
  sayının iki katını geçmez (test).
- **`from_reader_parallel` yapılmadı**: paralel kurulum ED-S4-03'ün (zw4cd2) işi. `CancelFlag` tipi şimdiden burada.

## 2. Testler (`src/tests.rs`)

Model, `String` üstünde `char_indices` ile tek geçişte kurulan bayt başına tablolardır; rope ile ortak kod
paylaşmaz. Rope ya normal parçalarla ya da 4–32 baytlık minik parçalarla kurulur; minik parçalar kısa metinden
derin ağaç ve çok sayıda parça sınırı çıkarır. Metin üreteci ASCII, `\n`, 2/3/4 baytlık karakterleri karıştırır.

| Test | Durum | Ne sınar |
|---|---:|---|
| `conversions_match_string_model` | 10.000 | Yukarıdaki her dönüşüm ve kırpma (iki yönlü `Bias`), `line_len*`, `is_char_boundary`, `summary`, `max_point*`, `chunks_in_range`, `reversed_chunks_in_range`, `slice`, `chars_at`, `reversed_chars_at`, `bytes_in_range` (karakter ortası sınırla); 24 rastgele örnek + kısa metinde her ofset; sınır dışı girdiler dahil |
| `edits_match_string_model` | 10.000 | 1–7 rastgele `replace` (ekle/sil/değiştir); her adımdan sonra metin, parça değişmezleri ve aynı dönüşümler |
| `summary_of_pieces_sums_to_whole` | 10.000 | `TextSummary` `+=` birleşmeli: rastgele bölünmüş parçaların toplamı = bütünün özeti |
| 4 birim test | — | boş rope, vekil çift kırpması, yazarken parça birleşmesi, ~600 KB metinde 300 nokta |

`PROPTEST_CASES` ortam değişkeni sayıyı yerelde düşürmek için vardır; CI varsayılanı (10.000) çalıştırır.

**Bulunan hata:** ilk CI koşusunda Ubuntu koşucusu proptest sırasında bellek bitip kapandı. Sebep:
`split_with_max` çok küçük parça sınırında (4 bayt) bir 4 baytlık karakterde kesimi 0'a geri çekip sonsuza dek
boş parça üretiyordu. Yalnız test yolunu (minik parçalar) etkiliyordu; 256 baytlık normal yolda kesim en az
128'dir. Düzeltildi, birim testi eklendi.

**CI sonucu** ([koşu 51627627557](https://github.com/denizgolbas/faustian/actions/runs/51627627557), commit `1f5522a`):
`kod_rope` 8/8 test geçti, üç proptest 10.000'er durumla. Debug derlemede toplam ~70 sn. Ubuntu 24.04 ve
Windows 2025'te yeşil; fmt, clippy `-D warnings`, cargo-deny ve vendor denetimi de yeşil. macOS-15 işleri iki koşuda üst
üste benden bağımsız olarak iptal edildi ("cancelled"), bu yüzden macOS'ta test ve ölçüm sonucu **yok**. Yerelde
koşturulamadı: makine aşırı yüklüydü, 200 durumluk koşu 30 dakikalık sınıra takıldı (o sırada yukarıdaki hata da
vardı).

## 3. Ölçüm: 1 MB → 100 MB (`benches/conversions.rs`)

Kod benzeri metin (0–100 karakterlik satırlar, ~%5 çok baytlı karakter). Her işlem 100.000 rastgele girdiyle,
7 turun ortancası, ns/işlem. GitHub Actions, sürüm (release) derlemesi. Ham çıktı CI iş özetinde.

**Ubuntu 24.04, x86_64** ([koşu 51627627557](https://github.com/denizgolbas/faustian/actions/runs/51627627557)):

linux x86_64, 4 threads available

- 1 MB: 1048656 bytes, 19124 rows, 4099 chunks (avg 256 B), build 4 ms
- 10 MB: 10485811 bytes, 189875 rows, 40983 chunks (avg 256 B), build 34 ms
- 100 MB: 104857672 bytes, 1900036 rows, 409823 chunks (avg 256 B), build 346 ms

| op | 1 MB | 10 MB | 100 MB | 100 MB / 1 MB |
|---|---:|---:|---:|---:|
| offset_to_point | 123 | 202 | 498 | 4.04× |
| point_to_offset | 128 | 212 | 500 | 3.92× |
| offset_to_point_utf16 | 150 | 229 | 533 | 3.56× |
| point_utf16_to_offset | 194 | 283 | 605 | 3.11× |
| offset_to_offset_utf16 | 111 | 181 | 459 | 4.14× |
| offset_utf16_to_offset | 290 | 376 | 715 | 2.46× |
| offset_to_chars | 107 | 178 | 460 | 4.30× |
| chars_to_offset | 128 | 202 | 465 | 3.64× |
| clip_offset | 157 | 235 | 536 | 3.42× |
| clip_point | 382 | 603 | 884 | 2.31× |
| line_len | 238 | 344 | 656 | 2.75× |
| offset_to_point (64 KB window) | 81 | 94 | 101 | 1.25× |
| point_to_offset (64 KB window) | 80 | 95 | 104 | 1.29× |
| replace (insert or delete 1 byte) | 10499 | 14194 | 21438 | 2.04× |
| naive String scan: offset_to_point | 218880 | 2109379 | 22849644 | 104.39× |

**Windows 2025, x86_64** (aynı koşu):

windows x86_64, 4 threads available

- 1 MB: 1048656 bytes, 19124 rows, 4099 chunks (avg 256 B), build 3 ms
- 10 MB: 10485811 bytes, 189875 rows, 40983 chunks (avg 256 B), build 24 ms
- 100 MB: 104857672 bytes, 1900036 rows, 409823 chunks (avg 256 B), build 248 ms

| op | 1 MB | 10 MB | 100 MB | 100 MB / 1 MB |
|---|---:|---:|---:|---:|
| offset_to_point | 81 | 178 | 557 | 6.85× |
| point_to_offset | 81 | 181 | 543 | 6.68× |
| offset_to_point_utf16 | 98 | 219 | 595 | 6.07× |
| point_utf16_to_offset | 136 | 326 | 723 | 5.31× |
| offset_to_offset_utf16 | 73 | 175 | 544 | 7.41× |
| offset_utf16_to_offset | 212 | 363 | 810 | 3.82× |
| offset_to_chars | 71 | 184 | 545 | 7.69× |
| chars_to_offset | 83 | 173 | 564 | 6.81× |
| clip_offset | 87 | 197 | 616 | 7.10× |
| clip_point | 259 | 462 | 861 | 3.32× |
| line_len | 157 | 305 | 723 | 4.61× |
| offset_to_point (64 KB window) | 60 | 67 | 74 | 1.23× |
| point_to_offset (64 KB window) | 55 | 63 | 69 | 1.25× |
| replace (insert or delete 1 byte) | 7362 | 12356 | 20501 | 2.78× |
| naive String scan: offset_to_point | 126620 | 1222890 | 13453593 | 106.25× |

Önceki koşu (51624891688, aynı rope kodu, yalnız ölçüm düzeltmesi öncesi) aynı tabloyu verdi: rastgele erişim
2,5–5,3×, 64 KB pencere 1,23–1,31×, düz tarama 104–105×. Rope'u 100 MB'den tek iş parçacığıyla kurmak 248–406 ms.

### Okuma

- **Rastgele erişim** 1 MB'den 100 MB'ye **2,3–7,7×** büyüyor (iki koşu, iki işletim sistemi). Doğrusal (O(n)) olsaydı 100× olurdu; yan yana
  ölçülen düz `String` taraması tam da **~104×** büyüyor. Saf O(log n) adım sayısı 1,55× öngörür (yaprak sayısının
  log₂'si). Aradaki fark adım sayısından değil bellekten geliyor: 100 MB'lik rope tahminen ~160 MB tutar
  (ölçülmedi, §4); rastgele sorgu her seviyede önbellek ve TLB kaçırır. Çoğu satırda 10 MB → 100 MB adımı,
  1 MB → 10 MB adımından büyük: önbellek boyunu aşmanın imzası. Adım sayısı her on katta aynı miktar artsaydı
  böyle olmazdı.
- **Önbellek sıcakken** (sorgular 64 KB'lik bir pencerede ama her biri yine kökten yaprağa tam derinlikte arar)
  büyüme **1,23–1,31×**: log n öngörüsünün (1,55×) altında, çünkü sabit iş (parça içi popcount, çağrı) payın
  çoğu. Algoritmanın O(log n) olduğunu bu satır gösteriyor.
- Mutlak değerler bütçenin çok altında: 100 MB'de en pahalı dönüşüm < 1 µs (`clip_point`, üç arama: 861–884 ns).
- **Hüküm:** kabul ölçütü karşılandı; adım sayısı O(log n), duvar saati rastgele erişimde bellek hiyerarşisine bağlı
  ve yine de doğrusaldan 13–43× daha yavaş büyüyor.

## 4. Açık kalanlar ve sonraki maddelere notlar

- **`replace` pahalı: 7–30 µs/düzenleme** (1–100 MB, iki koşu). Tuş başına 2 ms CPU bütçesinin (B4) içinde, ama dönüşümlerin
  ~50 katı. Büyük olasılıkla dilimleme ve birleştirmede 360 baytlık parçaların (12'li yapraklar) kopyalanması.
  Ölçülmedi, tahmin. ED-S4-03 parça boyunu ayarlarken buna da bakmalı.
- **Bellek ölçülmedi** (ED-S4-03'ün işi). Tasarım gereği parça başına 256 bayt metin + 96 bayt bit haritası + 2 bayt
  boy ≈ 354 bayt, ağaçta ayrıca parça başına ~56 baytlık `TextSummary`. Dolu parçalarla kabaca 1,6× + iç düğümler:
  ED-S4-03'ün ≤ 1,5× hedefinin üstünde olabilir. Seçenekler: 4 baytlık karakter haritasını kaldırıp hesaplamak,
  `CHUNK_MAX` = 512.
- `from_reader_parallel` yok (ED-S4-03). `append` iki kenar parçayı birleştirmiyor (küçük parça kalabilir).
- Yerel makine çok yüklüydü (yük ortalaması ~180); tüm testler ve ölçümler CI'da koştu.
