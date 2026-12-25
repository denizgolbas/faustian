# jb9f44 · ED-S4-11 · Ölçüm takımı: criterion + komut sayımı, 04 §8 listesi

Deneme S4-c'nin alt işi. Soru: plan/04-editor-core.md (tur 1) §8'deki ölçüm listesinin her kalemine bir sayı
koymak ve komut sayılarının koşudan koşuya ≤ %1 oynadığını göstermek. Kod: `spikes/s4/crates/kod_bench`,
betikler `spikes/s4/scripts/`, CI `.github/workflows/s4-bench.yml`.

## Kabul

| Ölçüt | Sonuç |
|---|---|
| Tur-1 §8'in her kalemi S4 raporunda bir sayıyla | **8 kalemin 8'inde sayı var** (§1). Açık kalan iki parça: açılışta **"ilk çizim"** (çekirdekte pencere yok; ED-S4-13'ün, yani j42x8a'nın işi, başlamadı) ve **macOS** (ücretsiz koşucu kuyruktan çıkmıyor; bu Mac'teki süreler kanıt sayılmadı). 2 GB arama için `kod_search` yok; sayı, `rg` ve düz bir Rust taramasıyla verildi (§1, kalem 8) |
| Komut sayıları 3 koşuda ≤ %1 oynar | **Evet.** Koşu [51686052102](https://github.com/denizgolbas/faustian/actions/runs/51686052102): üç ayrı koşucu, üç ayrı işlemci (AMD EPYC 9V74, AMD EPYC 7763, Intel Xeon 6975P-C), 15 senaryonun hepsinde en büyük yayılım **%0,13**, 15'in 13'ünde ≤ %0,002 (§2). Ardından taban çizgisi kapısıyla bir koşu daha ([51693899959](https://github.com/denizgolbas/faustian/actions/runs/51693899959), başka üç koşucu): CI'ın kendi karşılaştırma işi yeşil, en büyük yayılım %0,025 (§2.4) |

Kutu bu yüzden işaretlendi; "ilk çizim" ve macOS açık olarak §4'te yazılı.

## 1. Tur-1 §8 listesi ve sayılar

Kaynak sütunu: **kit** = bu işin CI koşusu [51686052102](https://github.com/denizgolbas/faustian/actions/runs/51686052102)
(dal başı `fcd214e`, CI'ın birleştirme commit'i `c7e4b12`; ham çıktılar `logs/ci-51686052102-fcd214e/`). Duvar saati
GitHub'ın ücretsiz koşucularında: Linux = `ubuntu-24.04`, AMD EPYC 9V74, 4 vCPU; Windows = `windows-2025`, AMD EPYC
9V45, 4 vCPU. Komut sayısı = valgrind 3.22 cachegrind, x86_64, 3 koşunun ortancası. Duvar saati criterion'ın
toplu (batch) ortancasıdır; birim başına süre = toplu süre / birim sayısı (ortalama, p95 değil).

| # | §8 kalemi | Sayı | Kaynak |
|---|---|---|---|
| 1a | 1 MB aç: süre, bellek | Diskten rope (`fs::read` + `Rope::from_str`): **Linux 6,3 ms, Windows 4,2 ms**. Süreç belleği artışı **1,9 MiB (Linux PSS) / 2,0 MiB (Windows özel bayt)**, dosyanın 1,89× / 1,98× katı. Bellekteki metinden rope: 3,12 / 2,63 ms; **27,39 milyon komut** | kit `open_mem`, `open_1mb` |
| 1b | 100 MB aç: süre, bellek | Diskten, paralel (4 iş parçacığı): **Linux 311–319 ms, Windows 149–163 ms** (5 koşu). Tek iş parçacığı: 804–831 / 410–439 ms. Süreç belleği artışı **187,5 MiB / 193,9 MiB = 1,88× / 1,94×**; açılış sırasında tepe paralelde +189,0 / +194,8 MiB, tek iş parçacığında +279,7 / +292,9 MiB (dosya tamponu + `String`). 10 MB'ta 273,7 milyon komut (1 MB'ın ≈ 10 katı: doğrusal) | kit `open_mem`, `open_10mb`, `open_100mb*` |
| 1c | 1 GB aç: süre, bellek | Salt okunur görüntüleyici: ilk 60 satır 0,02–0,47 ms; eklenen bellek 23,6–42,6 MB (B11 ≤ 100 MB) | 1p6q73 (`spikes/1p6q73/results/`) |
| 1d | ilk çizime kadar süre | **Ölçülemedi:** çekirdekte GPUI yok. Pencere açma + çizim ED-S4-13'ün (j42x8a) işi, o iş S1'e bağlı ve başlamadı | açık |
| 2 | 10.000 tek karakterlik ekleme, rastgele yerlere | **Yalnız rope (1 MiB): 10.000'i Linux 107 ms, Windows 78,6 ms** (tanesi 10,7 / 7,86 µs; **67.777 komut**). **`kod_text` tamponu (parça ağacı + işlem günlüğü), 1 MiB: 232 / 189 ms** (23,2 / 18,9 µs; **150.507 komut**). 10 MiB: 280 / 261 ms (168.315 komut; 10 kat dosyada +%12) | kit `rope_insert_*`, `buffer_insert_*` |
| 3 | 100 imleçle yazma | 4 MiB, tuş başına ortalama: açıldığı gibi **Linux 1,88 ms, Windows 1,32 ms (12,22 milyon komut)**; başka yazarın 10.000 düzenlemesinden sonra **2,45 / 2,04 ms (14,78 milyon komut)**. Bütçe 2,99 ms (plan/04 §5.1). p95'ler ve 1.000 imleç: c82jnn (p95 1,02–4,84 ms, 80 ölçümün 12'si bütçe üstü) | kit `multi_cursor_100_*`; c82jnn |
| 4 | anlık görüntü (snapshot) kopyalama | **85 komut, Linux 33,8 ns, Windows 60 ns**; dosya boyundan ve geçmişten bağımsız (1 MiB taze = 4 MiB + 10.000 düzenleme). Görüntü tutulurken düzenleme (yolun kopyalanması): 153.713 komut, tutulmadan 150.507: **düzenleme başına +3.206 komut (+%2,1)** | kit `snapshot_clone_*`, `edit_with_snapshot_held_1mb` |
| 5 | 10.000 çapa çözme | 4 MiB, 12.000 işlemlik geçmiş: belge sırasında **Linux 573 µs, Windows 391 µs (2,86 milyon komut)**; karışık sırada **880 / 571 µs (5,14 milyon komut)**. Bütçe 2 ms. 102.000 işlemde karışık sıra bütçenin üstünde (3,56–6,04 ms): vpqs1k | kit `anchors_10k_*`; vpqs1k |
| 6 | tree-sitter tam ve artımlı ayrıştırma, 50 kLoC TS | Yapay 50.000 satır TS: **tam ayrıştırma Linux 300 ms, Windows 242 ms (2,08 milyar komut)**; 1 karakterlik düzenleme + artımlı ayrıştırma **4,18 / 10,2 ms (26,6 milyon komut)**. Gerçek dosya (TypeScript `checker.ts`, 52.760 satır): artımlı medyan 1,22 ms, p95 1,64 ms, tam 218–261 ms (Linux CI) | kit `ts_*`; a2nmkz |
| 7 | imara-diff, 10 kLoC, 200 hunk | `kod_diff::diff_texts` (histogram, satır baytları dahil): **Linux 2,12 ms, Windows 1,27 ms; 28,13 milyon komut**. Girdi tam 200 hunk veriyor (test `apply_hunks` ile geri dönüşü de denetliyor) | kit `diff_10kloc_200hunks` |
| 8 | 2 GB monorepoda arama, `rg`'ye karşı | 34.496 dosya, 2.147.496.735 bayt; iki araç da 356 dosyada 428 satır buldu. **Linux (EPYC 7763), sıcak önbellek: düz Rust taraması 175–177 ms, `rg` 14.1.0 177–198 ms. Soğuk önbellek: 5,17 s / 5,84 s** (disk sınırlı, ~400 MB/s). **Windows (Xeon 8573C), sıcak: 507–703 ms / `rg` 16.0.0 440–650 ms**; soğuk ölçülmedi | kit `search_probe` |

Okuma notları:
- **Kalem 1, bellek:** süreç belleğiyle ölçülen rope 1,88–1,94×; zw4cd2 aynı varsayılan (256, inline) için ayırıcı
  sayımıyla 1,82× bulmuştu. Fark ayırıcının tuttuğu boş alan ve yığınlar. Plan'ın ED-S4-03 için koyduğu ≤ 1,5×
  bugünkü varsayılanla iki sistemde de tutmuyor; seçim z68jk3'ün (zw4cd2 §6).
- **Kalem 8:** `kod_search` S4'te yok (proje araması editör M1'de). Burada ölçülen, `.gitignore` ve regex olmadan,
  `memchr::memmem` ile bütün çekirdeklerde dosya dosya düz tarama. Bu tarama düz metin aramada `rg` ile aynı
  düzeyde; yani M1'de düz metin araması için hız sorunu beklenmiyor. Regex ve yok sayma kuralları ölçülmedi.
- **Kalem 6, Windows:** artımlı ayrıştırma Windows'ta Linux'un 2,4 katı (10,2 / 4,18 ms), tam ayrıştırma ise
  Windows'ta daha hızlı. Nedenini aramadım (tree-sitter'ın C kodu Windows'ta MSVC ile derleniyor; doğrulanmadı).
  Ayrıştırma zaten ana iş parçacığında değil (a2nmkz).

## 2. Komut sayıları: üç koşu

### 2.1 Koşu 51686052102 (kabulün dayandığı koşu)

Üç iş, üç ayrı koşucu: koşu 1 AMD EPYC 9V74, koşu 2 AMD EPYC 7763, koşu 3 Intel Xeon 6975P-C (glibc 2.39,
valgrind 3.22, rustc 1.100.1). Birim başına komut, iki ondalık. Ham: `logs/ci-51686052102-fcd214e/kit-instr-*/`.

| senaryo | birim | koşu 1 | koşu 2 | koşu 3 | yayılım |
|---|---:|---:|---:|---:|---:|
| open_1mb | 1 | 27.391.840,00 | 27.391.840,00 | 27.391.840,00 | %0,0000 |
| open_10mb | 1 | 273.744.600,00 | 273.744.600,00 | 273.744.600,00 | %0,0000 |
| rope_insert_random_1mb | 10.000 | 67.776,67 | 67.776,67 | 67.777,48 | %0,0012 |
| buffer_insert_random_1mb | 10.000 | 150.506,99 | 150.507,52 | 150.507,15 | %0,0004 |
| buffer_insert_random_10mb | 10.000 | 168.314,73 | 168.314,96 | 168.314,89 | %0,0001 |
| multi_cursor_100_fresh | 200 | 12.217.545,20 | 12.217.544,76 | 12.217.535,14 | %0,0001 |
| multi_cursor_100_edited | 200 | 14.783.588,19 | 14.783.539,83 | 14.783.577,98 | %0,0003 |
| snapshot_clone_1mb | 1.000.000 | 85,00 | 85,00 | 85,00 | %0,0000 |
| snapshot_clone_edited | 1.000.000 | 85,00 | 85,00 | 84,89 | **%0,1296** |
| edit_with_snapshot_held_1mb | 10.000 | 153.713,68 | 153.713,28 | 153.713,06 | %0,0004 |
| anchors_10k_sorted | 10 | 2.862.340,30 | 2.862.372,20 | 2.862.317,00 | %0,0019 |
| anchors_10k_mixed | 10 | 5.135.824,40 | 5.136.507,70 | 5.135.957,10 | %0,0133 |
| ts_full_parse_50kloc | 1 | 2.080.377.604,00 | 2.080.377.604,00 | 2.080.377.604,00 | %0,0000 |
| ts_reparse_50kloc | 20 | 26.638.108,70 | 26.638.108,70 | 26.638.110,70 | %0,0000 |
| diff_10kloc_200hunks | 1 | 28.132.632,00 | 28.132.632,00 | 28.132.886,00 | %0,0009 |

c82jnn'in 100 imleç sayısı (12.263.437, başka bir `kod_text` sürümünde) ile buradaki 12.217.545 arasında %0,4 fark
var; o günden bu yana `kod_text`'e geri alma (mnn733) girdi.

### 2.2 İlk koşuda bulunan iki ölçüm hatası (koşu 51680421464, düzeltildi)

İlk koşuda (`ab93515`; ham: `logs/ci-51680421464-ab93515/`) `snapshot_clone_edited` 85 / 84 / 85 çıktı: yayılım
%1,19, ölçütün üstünde. İki neden vardı, ikisi de ölçümün kendi hatası:
1. Betik birim başına komutu tam sayıya kesiyordu; gerçek değerler 84,94 / 85,67 / 85,56'ydı.
2. Kurulumun kendisi süreçten sürece birkaç bin komut oynuyor, çünkü `kod_text`'in geçmişi (`history.rs`,
   `author.rs`) rastgele tohumlu `std::collections::HashMap` kullanıyor. Kurulum hem 0 hem N birimlik koşuda
   bağımsız olarak oynadığından bu gürültü farka biner. 10.000 kopya yalnız 850 bin komut ettiğinden birkaç bin
   komutluk gürültü %0,8'e çıkıyordu.

Düzeltme (`7a0b41c`): birim başına komut iki ondalıkla; anlık görüntü senaryoları 1.000.000 birim; kitin kendi
önbellekleri `BTreeMap`. Kalan en büyük yayılım `snapshot_clone_edited`'de %0,13 (aynı gürültü kaynağı).
**`kod_text`'e not (bu işte değiştirilmedi):** komut sayısı kapısı her PR'da koşacaksa, `kod_text` sabit tohumlu
bir hasher (ör. FxHash ya da `BuildHasherDefault`) kullanmalı; yoksa küçük senaryolar kapıda gürültülü kalır.

### 2.3 Taban çizgisi ve +%5 kapısı

`spikes/s4/crates/kod_bench/instr-baseline.tsv` = 2.1'deki üç koşunun senaryo başına ortancası. `s4-bench.yml`'in
`spread` işi her koşuda üç komut sayımı işini karşılaştırır ve **yayılım %1'i ya da bir senaryo taban çizgisini
%5'ten fazla aşarsa CI'ı düşürür** (plan/09 T1: "+%5 komutta düş"). Kapı elle sınandı: bir senaryoyu %6 artırınca
ve bir koşuyu %2 oynatınca betik düşüyor.

### 2.4 Koşu 51693899959: kapı açık, CI'ın kendi karşılaştırması

Dal başı `05c959e` (taban çizgisi eklendi; ölçülen kod 2.1 ile aynı), CI birleştirme commit'i `9d34803`. Üç iş:
Intel Xeon Platinum 8370C, AMD EPYC 9V74, AMD EPYC 9V74. CI'ın `spread` işi **yeşil**: en büyük yayılım
**%0,025** (`anchors_10k_*`), taban çizgisine göre en büyük değişim **+%0,01**. Ham:
`logs/ci-51693899959-05c959e/kit-instr-compare/instr-compare.md`.

Not: 2.1'deki koşunun kendi `spread` işi, taban çizgisi commit'i aynı dalda yeni bir koşu başlatınca eş zamanlılık
kuralıyla iptal oldu. 2.1'in yayılımları o koşunun üç ham dosyasından aynı betikle hesaplandı
(`logs/ci-51686052102-fcd214e/instr-compare-from-artifacts.md`). İki koşunun altı sayımı (dört işlemci modeli)
birlikte alınınca da en büyük yayılım %0,13.

Duvar saati bu koşuda da aynı bantta (ör. 100 imleç açıldığı gibi Linux 1,85 ms, Windows 1,82 ms; 10 kLoC diff
2,14 / 2,37 ms; 2 GB sıcak arama Linux'ta 150 ms düz tarama, 157 ms `rg`); tablolar `logs/ci-51693899959-05c959e/`.

## 3. Ne yapıldı

- **`kod_bench` paketi** (`spikes/s4/crates/kod_bench`, GPUI yok, `check-no-gpui.sh` geçiyor). 17 senaryo, her biri
  belirlenimci kurulum (sabit tohum, tek iş parçacığı) + birim işlem. Aynı kod iki yoldan koşar:
  - `benches/s4.rs`: criterion 0.7 (yalnız `cargo_bench_support`, grafik yok). Bir criterion yinelemesi bir
    toplu iş (örneğin 10.000 ekleme); durumu değiştiren senaryo her toplu işte zamanlanmayan yeni bir kurulum alır.
  - `src/bin/kod_bench_instr.rs`: zamanlama yok; valgrind altında `n = 0` ve `n = birim` ile koşar.
- **Betikler** (`spikes/s4/scripts/`):
  - `instr-kit.sh`: her senaryo için cachegrind, (I(birim) − I(0)) / birim; sekmeyle ayrılmış çıktı.
  - `instr-compare.py`: koşuları yan yana koyar, yayılımı ve taban çizgisine göre değişimi hesaplar; %1 / %5'te düşer.
  - `bench-table.py`: criterion sonuçlarından Markdown tablo.
  - `search-2g.sh` + `examples/search_probe.rs`: 2 GiB'lık belirlenimci ağaç (TS benzeri dosyalar, 2–120 KB),
    düz tarama ve `rg -c -F --no-ignore --hidden`; iki aracın eşleşme sayısı karşılaştırılır.
  - `examples/open_mem.rs`: dosyadan açılış süresi ve plan/09'un süreç belleği ölçütü (macOS `phys_footprint`,
    Linux PSS, Windows özel bayt), her koşu ayrı alt süreçte.
- **CI** (`.github/workflows/s4-bench.yml`, eylemler SHA'ya sabit, `permissions: contents: read`): 3 komut sayımı işi
  (Linux) → yayılım ve kapı işi; criterion + açılış belleği (Linux, Windows); 2 GB arama (Linux soğuk + sıcak,
  Windows sıcak). macOS konmadı (plan/13: referans makine yok; ücretsiz macOS kuyruğu başlamıyor).
- Var olan ölçümler tekrar edilmedi: 1 GB görüntüleyici (1p6q73), 100 imleçte p95 ve 1.000 imleç (c82jnn), uzun
  geçmişte çapalar (vpqs1k), gerçek `checker.ts` ve ağaç belleği (a2nmkz), parça boyu taraması (zw4cd2) yukarıda
  atıfla verildi. Kit `instr-multi-cursor.sh`'nin yöntemini (0 ve K birimle iki koşu) genelleştirir.

## 4. Açık kalanlar

- **İlk çizim** (kalem 1d) ve tuş → ekran gecikmesi: ED-S4-13 (j42x8a), S1'e bağlı, başlamadı.
- **macOS:** ücretsiz koşucu kuyruktan çıkmıyor; bu Mac'teki yerel süreler (paylaşımlı, yüklü makine) kanıt
  sayılmadı. Komut sayıları x86_64 Linux'ta; arm64 sayıları farklı olur.
- **2 GB arama:** Windows'ta soğuk önbellek ölçülmedi (yönetici gerektirmeyen ücretsiz bir yol yok). Regex ve
  `.gitignore` ile arama ölçülmedi (`kod_search` M1'de).
- **Duvar saati CI'da gürültülü:** aynı işlemci modelinde (EPYC 9V74) iki koşu arasında `open_100mb` 335 ms
  (51680421464) ile 432 ms (51686052102) çıktı. Kapı bu yüzden komut sayısında; duvar saati yalnız bilgi.
- **ED-S4-10 için:** mnn733'te "10 T-0.3'ün 04 §8 sayıları yarısı jb9f44'te" diye açık bırakılan kutunun sayı yarısı
  bu raporla karşılandı; kutuyu işaretlemek koordinatörün kararı (o madde dosyasına dokunmadım).
- Bütçelere göre karar (B4a, B5, B9–B12, B20–B23) z68jk3'ün işi.

## 5. Yeniden üretme

```sh
cd spikes/s4
cargo test -p kod_bench
cargo bench -p kod_bench --bench s4                 # duvar saati (criterion), hepsi
cargo bench -p kod_bench --bench s4 -- 'anchors|diff'
cargo build --release -p kod_bench --bin kod_bench_instr && python3 scripts/bench-table.py
scripts/instr-kit.sh /tmp/r1.tsv                    # Linux, valgrind; üç kez koşup:
scripts/instr-compare.py /tmp/r1.tsv /tmp/r2.tsv /tmp/r3.tsv --baseline crates/kod_bench/instr-baseline.tsv
cargo run --release -p kod_bench --example open_mem -- /tmp/open 1,100
scripts/search-2g.sh /tmp/mono                      # 2 GiB yazar, sonra siler; `cold` yalnız Linux
```

Denetimler, kod başı `05c959e`: `s4-kod` (fmt, clippy `-D warnings`, cargo-deny, vendor, Linux ve Windows'ta derleme
ve testler; [51693899984](https://github.com/denizgolbas/faustian/actions/runs/51693899984)) ve `s4-kod-undo` Linux ve Windows'ta yeşil;
macOS işleri kuyruktan çıkmadı.

Lisans: yeni bağımlılık criterion 0.7 (MIT/Apache-2.0) ve onun ağacı (hepsi izin listesinde); `cargo deny check`
S4 çalışma alanında yeşil. GPL kod yok.
