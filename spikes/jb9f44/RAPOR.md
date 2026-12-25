# jb9f44 · ED-S4-11 · Ölçüm takımı: criterion + komut sayımı, 04 §8 listesi

Deneme S4-c'nin alt işi. Soru: plan/04-editor-core.md (tur 1) §8'deki ölçüm listesinin her kalemine bir sayı
koymak ve komut sayılarının koşudan koşuya ≤ %1 oynadığını göstermek. Kod: `spikes/s4/crates/kod_bench`,
betikler `spikes/s4/scripts/`, CI `.github/workflows/s4-bench.yml`.

## Kabul

| Ölçüt | Sonuç |
|---|---|
| Tur-1 §8'in her kalemi S4 raporunda bir sayıyla | **8 kalemin 8'inde sayı var** (§1). Açık kalan iki parça: açılışta **"ilk çizim"** (çekirdekte pencere yok; ilk soran madde ED-M1-55) ve **macOS** (ücretsiz koşucu kuyruktan çıkmıyor; bu Mac'teki sayılar kanıt sayılmadı). 2 GB arama için `kod_search` yok; sayı, `rg` ve düz bir Rust taramasıyla verildi (§1, kalem 8) |
| Komut sayıları 3 koşuda ≤ %1 oynar | **Evet.** Koşu [51686052102](https://github.com/denizgolbas/faustian/actions/runs/51686052102): üç ayrı koşucu, üç ayrı işlemci (AMD EPYC 9V74, AMD EPYC 7763, Intel Xeon 6975P-C), 15 senaryonun hepsinde en büyük yayılım **%0,13**, 15'in 13'ünde ≤ %0,002 (§2). Ardından taban çizgisi kapısıyla bir koşu daha ([51693899959](https://github.com/denizgolbas/faustian/actions/runs/51693899959), başka üç koşucu): CI'ın kendi karşılaştırma işi yeşil, en büyük yayılım %0,025 (§2.4). İnceleme düzeltmelerinden sonra sıkı kapı ve öz-sınamayla bir koşu daha ([51710848301](https://github.com/denizgolbas/faustian/actions/runs/51710848301)): yeşil, en büyük yayılım %0,069 (§2.5) |

Kutu bu yüzden işaretlendi; "ilk çizim" ve macOS açık olarak §4'te yazılı.

## 1. Tur-1 §8 listesi ve sayılar

Kaynak sütunu: **kit** = bu işin üç CI koşusu: [51680421464](https://github.com/denizgolbas/faustian/actions/runs/51680421464)
(`ab93515`), [51686052102](https://github.com/denizgolbas/faustian/actions/runs/51686052102) (`fcd214e`) ve
[51693899959](https://github.com/denizgolbas/faustian/actions/runs/51693899959) (`05c959e`); ölçülen kod üçünde de aynı (ilk
koşuda yalnız anlık görüntü senaryosunun birim sayısı farklıydı). Ham çıktılar `logs/ci-<koşu>-<commit>/`. Duvar
saati GitHub'ın ücretsiz koşucularında (Linux = `ubuntu-24.04`, Windows = `windows-2025`, 4 vCPU); üç koşuda koşucu
işlemcileri: Linux EPYC 9V74 / 9V74 / 7763, Windows EPYC 9V74 / 9V45 / 7763. **Duvar saati hücreleri üç koşunun en
küçüğü–en büyüğüdür** (aynı senaryo koşudan koşuya 1,9 katına kadar oynuyor; bilgi içindir, kapı komut sayısında).
Criterion değeri toplu (batch) ortancası / birim sayısıdır (ortalama, p95 değil). Komut sayısı = valgrind 3.22
cachegrind, x86_64, koşu 51686052102'nin üç sayımının ortancası (§2).

| # | §8 kalemi | Sayı | Kaynak |
|---|---|---|---|
| 1a | 1 MB aç: süre, bellek | Diskten rope (`fs::read` + `Rope::from_str`): **Linux 4,6–6,5 ms, Windows 4,1–5,4 ms**. Süreç belleği artışı **1,9–2,0 MiB (Linux PSS) / 2,0 MiB (Windows özel bayt)**, dosyanın 1,86–1,96× / 1,97–1,98× katı. Bellekteki metinden rope: 2,37–3,12 / 2,63–3,35 ms; **27,39 milyon komut** | kit `open_mem` (koşu başına 5 alt süreç), `open_1mb` |
| 1b | 100 MB aç: süre, bellek | Diskten, paralel (rayon havuzu 4 + okuyan iş parçacığı): **Linux 216–319 ms, Windows 149–627 ms** (15'er ölçüm; Windows'ta 15'in 13'ü ≤ 215 ms). Tek iş parçacığı: 572–831 / 410–513 ms. Süreç belleği artışı: tek iş parçacığıyla **181,0–181,1 / 192,6–192,7 MiB = 1,81× / 1,93×**, paralelde **185,5–189,4 / 193,1–194,2 MiB = 1,85–1,89× / 1,93–1,94×**. Açılış sırasındaki tepe: paralelde +186,7–189,4 / +193,1–194,8 MiB, tek iş parçacığında +271,4–280,9 / +288,7–292,9 MiB (dosya tamponu + `String`). Bellekteki metinden: tek 335–432 / 291–370 ms, paralel 165–207 / 168–217 ms. 10 MB'ta 273,7 milyon komut (1 MB'ın ≈ 10 katı: doğrusal) | kit `open_mem`, `open_10mb`, `open_100mb*` |
| 1c | 1 GB aç: süre, bellek | Salt okunur görüntüleyici, CI: ilk 60 satır 0,02–0,47 ms; eklenen bellek **Linux 27,9 MB (PSS), Windows 23,6 MB (özel bayt)** (B11 ≤ 100 MB). 1p6q73'ün sahibin Mac'indeki 42,6 MB'ı (`phys_footprint`) yerel ölçümdür, burada kanıt sayılmadı | 1p6q73 (`spikes/1p6q73/results/ci-*`) |
| 1d | ilk çizime kadar süre | **Açık.** Çekirdekte pencere yok, bu yüzden S4'te ölçülemez. Açılıştan ilk çerçeveye süreyi ilk soran madde **ED-M1-55** (B9–B12 bench senaryoları) | açık |
| 2 | 10.000 tek karakterlik ekleme, rastgele yerlere | **Yalnız rope (1 MiB): tanesi Linux 8,36–10,7 µs, Windows 7,86–11,0 µs, yani 10.000'i 84–107 / 79–110 ms; 67.777 komut.** **`kod_text` tamponu (parça ağacı + işlem günlüğü), 1 MiB: 19,0–23,2 / 18,9–25,2 µs, 10.000'i 190–232 / 189–252 ms; 150.507 komut.** 10 MiB: 23,9–28,0 / 26,1–30,5 µs (168.315 komut; 10 kat dosyada +%12) | kit `rope_insert_*`, `buffer_insert_*` |
| 3 | 100 imleçle yazma | 4 MiB, tuş başına ortalama: açıldığı gibi **Linux 1,52–1,88 ms, Windows 1,32–1,82 ms (12,22 milyon komut)**; başka yazarın 10.000 düzenlemesinden sonra **1,99–2,45 / 2,04–2,41 ms (14,78 milyon komut)**. Bütçe 2,99 ms (plan/04 §5.1). p95'ler: c82jnn'de 100 imleçte p95 1,02–4,84 ms; bütçe üstü ölçüm **yazmada 40'ın 1'i**, geri silmede 40'ın 11'i (o gün `kod_text`'te geri alma yoktu) | kit `multi_cursor_100_*`; c82jnn |
| 4 | anlık görüntü (snapshot) kopyalama | **85 komut; Linux 26,2–33,8 ns, Windows 26,3–59,9 ns**; dosya boyundan ve geçmişten bağımsız (1 MiB taze = 4 MiB + 10.000 düzenleme). Görüntü tutulurken düzenleme (yolun kopyalanması): 153.713 komut, tutulmadan 150.507: **düzenleme başına +3.206 komut (+%2,1)** | kit `snapshot_clone_*`, `edit_with_snapshot_held_1mb` |
| 5 | 10.000 çapa çözme | 4 MiB, 12.000 işlemlik geçmiş: belge sırasında **Linux 460–576 µs, Windows 391–545 µs (2,86 milyon komut)**; karışık sırada **671–880 / 571–904 µs (5,14 milyon komut)**. Bütçe 2 ms. vpqs1k'de 102.000 işlemlik geçmişte karışık sıra genel durumda 1,17–2,16 ms; en kötü köşede (bütün çapalar sonradan yazılan metinde) 3,56–6,04 ms. O ölçüm `kod_text`'e geri alma girmeden önceydi | kit `anchors_10k_*`; vpqs1k |
| 6 | tree-sitter tam ve artımlı ayrıştırma, 50 kLoC TS | Yapay 50.000 satır TS: **tam ayrıştırma Linux 271–300 ms, Windows 242–350 ms (2,08 milyar komut)**; 1 karakterlik düzenleme + artımlı ayrıştırma **3,27–4,18 / 6,07–10,2 ms (26,6 milyon komut)**. Gerçek dosya (TypeScript `checker.ts`, 52.760 satır): artımlı medyan 1,22 ms, p95 1,64 ms, tam 218–261 ms (Linux CI) | kit `ts_*`; a2nmkz |
| 7 | imara-diff, 10 kLoC, 200 hunk | `kod_diff::diff_texts` (histogram, satır baytları dahil): **Linux 1,65–2,14 ms, Windows 1,27–2,37 ms; 28,13 milyon komut**. Girdi tam 200 hunk veriyor (test `apply_hunks` ile geri dönüşü de denetliyor) | kit `diff_10kloc_200hunks` |
| 8 | 2 GB monorepoda arama, `rg`'ye karşı | 34.496 dosya, 2.147.496.735 bayt; iki araç da her koşuda 356 dosyada 428 satır buldu. **Linux, sıcak önbellek: düz Rust taraması 150–177 ms, `rg` 14.1.0 157–198 ms** (9'ar ölçüm; EPYC 7763 / Xeon 6975P-C). **Soğuk önbellek (sayfa önbelleği her araçtan önce boşaltıldı): 3,04–5,17 s / 4,46–5,84 s** (disk sınırlı). **Windows, sıcak: 507–703 ms / `rg` 16.0.0 421–683 ms** (Xeon 8573C / EPYC 9V74); soğuk ölçülmedi | kit `search_probe` |

Okuma notları:
- **Kalem 1, bellek:** süreç belleğiyle ölçülen rope 1,81–1,94×; zw4cd2 aynı varsayılan (256, inline) için ayırıcı
  sayımıyla 1,82× bulmuştu. Fark ayırıcının tuttuğu boş alan ve yığınlar. Plan'ın ED-S4-03 için koyduğu ≤ 1,5×
  bugünkü varsayılanla iki sistemde de tutmuyor; seçim z68jk3'ün (zw4cd2 §6).
- **Windows bellek ölçütü:** `PrivateUsage` (özel bayt, ayrılmış sayfalar). plan/09 Windows için özel çalışma kümesini
  (private working set) adlandırır; özel bayt onun üst sınırıdır (bellekte olmayan ayrılmış sayfaları da sayar).
  1p6q73 de aynı ölçütü kullandı.
- **`open_mem` ve ölçüm iş parçacığı:** bellek tepesi için ikinci bir iş parçacığı 5 ms'de bir
  `/proc/self/smaps_rollup`'ı (Windows'ta `K32GetProcessMemoryInfo`) okuyor; açılış süresine payı ayrıca ölçülmedi.
  Diskten tek iş parçacıklı açılışın bellekteki metinden açılıştan uzun sürmesinin büyük kısmı yeni süreçte ilk kez
  dokunulan sayfalar.
- **Kalem 8:** `kod_search` S4'te yok (proje araması editör M1'de). Burada ölçülen, `.gitignore` ve regex olmadan,
  `memchr::memmem` ile bütün çekirdeklerde dosya dosya düz tarama. Bu tarama düz metin aramada `rg` ile aynı
  düzeyde; yani M1'de düz metin araması için hız sorunu beklenmiyor. Regex ve yok sayma kuralları ölçülmedi.
  Windows'ta soğuk önbellek **ölçülmedi** (ölçülemez değil: barındırılan Windows koşucuları yönetici haklarıyla
  çalışır; ağaç bir VHD'ye yazılıp disk ayrılıp yeniden takılarak ölçülebilir).
- **Kalem 6, Windows:** artımlı ayrıştırma Windows'ta üç koşuda da Linux'tan yavaş (6,07–10,2 ms, Linux 3,27–4,18 ms;
  aynı koşuda Linux'un 1,5–2,4 katı), tam ayrıştırmada böyle bir fark yok. Nedenini aramadım. Ayrıştırma zaten ana iş parçacığında değil
  (a2nmkz).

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
**Gürültü mutlaktır, oransal değil.** Bir koşu içinde bir senaryonun ölçülen farkı üç iş arasında çoğunlukla 16 bin
komuta kadar, bir kez 110.513 komut oynadı (`snapshot_clone_edited`, 51686052102). `history.rs` her düzenlemede
rastgele tohumlu haritaya yazdığından gürültü yalnız kurulumda değil, ölçülen birimlerde de var; bir kısmı da
işlemciye göre değişen libc yolları (hash haritası olmayan `rope_insert_random_1mb` de işlemciler arasında 8.106
komut oynuyor). Kitteki en küçük ölçülen toplam 28,6 milyon komut, bu yüzden %1 ve %5 denetimleri bugün güvenle
koşuyor. Gelecekte küçük toplamlı bir senaryo eklenirse diye karşılaştırma betiği artık **ölçülen toplamı 20 milyon
komutun altında kalan senaryoyu reddediyor** (110 bin komutluk bir sıçrama orada %0,55).
**`kod_text`'e not (bu işte değiştirilmedi):** sabit tohumlu bir hasher (ör. FxHash) gürültünün hash kısmını
kaldırır; bütün sayıları kaydıracağından aynı değişiklikte taban çizgisi yenilenmeli.

### 2.3 Taban çizgisi ve +%5 kapısı

`spikes/s4/crates/kod_bench/instr-baseline.tsv` = 2.1'deki üç koşunun senaryo başına ortancası. `s4-bench.yml`'in
`spread` işi her koşuda üç komut sayımı işini karşılaştırır ve CI'ı şu durumlarda düşürür (plan/09 T1: "+%5 komutta
düş"; inceleme PR #150'den sonra sıkılaştırıldı, `89adc7c`):
- bir senaryonun yayılımı %1'in üstünde ya da bir senaryo taban çizgisinin %5'ten fazla üstünde;
- koşulardaki senaryo kümesi taban çizgisindekiyle aynı değil: adı değişen, silinen ya da yeni eklenen senaryo düşer
  (onu yapan değişiklik taban çizgisini de günceller); bir koşuda eksik senaryo düşer;
- taban çizgisi dosyası yok, bir koşu dosyası boş ya da okunamıyor;
- bir senaryonun ölçülen toplamı 20 milyon komutun altında (§2.2).

Kapının kendisi her koşuda önce sınanır: `scripts/instr-compare-selftest.py` taban çizgisinden yapay koşular üretip
14 durumu dener (aynı koşular, +%4,99 geçer; +%5,01, +%6, tek koşuda +%6, yayılım %1,5 düşer; yayılım %0,99 geçer;
bir koşuda eksik, hepsinden silinmiş, adı değişmiş ve +%50, taban çizgisinde olmayan yeni senaryo, boş koşular, eksik
taban çizgisi, alt sınırın altında toplam düşer). Eski (gevşek) betiğe karşı koşturulunca 5 durumda yanlış karar
verdiğini gösteriyor; yeni betikte 14'ü de doğru.

Taban çizgisinin araç zinciri `instr-baseline.env`'de (rustc 1.100.1, valgrind 3.22.0, glibc 2.39); koşucunun araç
zinciri farklıysa CI uyarı yazar. `spikes/s4/Cargo.toml` ve `rust-toolchain.toml` değişiklikleri de iş akışını tetikler.
valgrind sayımı birimlerin kurduğu durumun bırakılmasını (drop) da içerir, criterion içermez; durumu değiştiren
senaryolarda iki ölçüm bölgesi bu kadar farklı. Kapı yalnız komut sayısına baktığı için sonuç değişmez.

### 2.4 Koşu 51693899959: kapı açık, CI'ın kendi karşılaştırması

Dal başı `05c959e` (taban çizgisi eklendi; ölçülen kod 2.1 ile aynı), CI birleştirme commit'i `9d34803`. Üç iş:
Intel Xeon Platinum 8370C, AMD EPYC 9V74, AMD EPYC 9V74. CI'ın `spread` işi **yeşil**: en büyük yayılım
**%0,025** (`anchors_10k_*`), taban çizgisine göre en büyük değişim **+%0,01**. Ham:
`logs/ci-51693899959-05c959e/kit-instr-compare/instr-compare.md`.

Not: 2.1'deki koşunun kendi `spread` işi, taban çizgisi commit'i aynı dalda yeni bir koşu başlatınca eş zamanlılık
kuralıyla iptal oldu. 2.1'in yayılımları o koşunun üç ham dosyasından aynı betikle hesaplandı
(`logs/ci-51686052102-fcd214e/instr-compare-from-artifacts.md`). İki koşunun altı sayımı (dört işlemci modeli)
birlikte alınınca da en büyük yayılım %0,13.

### 2.5 Koşu 51710848301: sıkı kapı ve öz-sınama (inceleme düzeltmeleri)

Dal başı `89adc7c` (§2.3'teki kapı; ölçülen kitin kodu değişmedi). Üç iş: AMD EPYC 7763, AMD EPYC 9V45, Intel Xeon
Platinum 8573C. CI'da **öz-sınama 14 durumun 14'ünde doğru karar verdi**, ardından kapı **yeşil**: en büyük yayılım
**%0,069**, taban çizgisine göre en büyük değişim **+%0,02**, koşular ve taban çizgisi aynı 15 senaryoyu taşıyor, her
ölçülen toplam ≥ 20 milyon komut; araç zinciri üç işte de damgayla aynı. Duvar saati ve arama işleri PR'da bilerek
atlandı. Ham: `logs/ci-51710848301-89adc7c/` (öz-sınama tablosu `kit-instr-compare/instr-compare-selftest.md`).

Böylece komut sayıları dört CI koşusunda, dokuz ayrı koşucuda (altı işlemci modeli) ölçüldü; her koşunun kendi üç
sayımı içinde en büyük yayılım %0,13.

## 3. Ne yapıldı

- **`kod_bench` paketi** (`spikes/s4/crates/kod_bench`, GPUI yok, `check-no-gpui.sh` geçiyor). 17 senaryo, her biri
  belirlenimci kurulum (sabit tohum, tek iş parçacığı) + birim işlem. Aynı kod iki yoldan koşar:
  - `benches/s4.rs`: criterion 0.7 (yalnız `cargo_bench_support`, grafik yok). Bir criterion yinelemesi bir
    toplu iş (örneğin 10.000 ekleme); durumu değiştiren senaryo her toplu işte zamanlanmayan yeni bir kurulum alır.
  - `src/bin/kod_bench_instr.rs`: zamanlama yok; valgrind altında `n = 0` ve `n = birim` ile koşar.
- **Betikler** (`spikes/s4/scripts/`):
  - `instr-kit.sh`: her senaryo için cachegrind, (I(birim) − I(0)) / birim; sekmeyle ayrılmış çıktı.
  - `instr-compare.py`: koşuları yan yana koyar, yayılımı ve taban çizgisine göre değişimi hesaplar; §2.3'teki
    durumlarda düşer. `instr-compare-selftest.py` onun düşmesi gerektiği yerde düştüğünü gösterir.
  - `bench-table.py`: criterion sonuçlarından Markdown tablo.
  - `search-2g.sh` + `examples/search_probe.rs`: 2 GiB'lık belirlenimci ağaç (TS benzeri dosyalar, 2–120 KB),
    düz tarama ve `rg -c -F --no-ignore --hidden`; iki aracın eşleşme sayısı karşılaştırılır.
  - `examples/open_mem.rs`: dosyadan açılış süresi ve plan/09'un süreç belleği ölçütü (macOS `phys_footprint`,
    Linux PSS, Windows özel bayt), her koşu ayrı alt süreçte.
- **CI** (`.github/workflows/s4-bench.yml`, eylemler SHA'ya sabit, `permissions: contents: read`): 3 komut sayımı işi
  (Linux) → öz-sınama, araç zinciri ve kapı işi (her PR'da); criterion + açılış belleği (Linux, Windows) ve 2 GB
  arama (Linux soğuk + sıcak, Windows sıcak) yalnız `v3`'e itişte ve elle, çünkü hiçbir şeyi kapılamıyorlar.
  Eş zamanlılık grubu PR'da PR başına (yeni itiş eskisini iptal eder), `v3`'e itişte koşu başına: bir birleştirme
  bir öncekinin kapı sonucunu iptal etmez. macOS konmadı (plan/13: referans makine yok; ücretsiz macOS kuyruğu
  başlamıyor).
- Var olan ölçümler tekrar edilmedi: 1 GB görüntüleyici (1p6q73), 100 imleçte p95 ve 1.000 imleç (c82jnn), uzun
  geçmişte çapalar (vpqs1k), gerçek `checker.ts` ve ağaç belleği (a2nmkz), parça boyu taraması (zw4cd2) yukarıda
  atıfla verildi. Kit `instr-multi-cursor.sh`'nin yöntemini (0 ve K birimle iki koşu) genelleştirir.

## 4. Açık kalanlar

- **İlk çizim** (kalem 1d): açık; açılıştan ilk çerçeveye süreyi ilk soran madde ED-M1-55.
- **macOS:** ücretsiz koşucu kuyruktan çıkmıyor; bu Mac'teki yerel süreler (paylaşımlı, yüklü makine) kanıt
  sayılmadı. Komut sayıları x86_64 Linux'ta; arm64 sayıları farklı olur.
- **2 GB arama:** Windows'ta soğuk önbellek ölçülmedi (koşucu yönetici haklarıyla çalıştığı için VHD ayır/tak yoluyla
  ölçülebilir; yapılmadı). Regex ve `.gitignore` ile arama ölçülmedi (`kod_search` M1'de).
- **Duvar saati CI'da gürültülü:** aynı işlemci modelinde (EPYC 9V74) iki koşu arasında `open_100mb` 335 ms
  (51680421464) ile 432 ms (51686052102) çıktı; Windows'ta diff 1,27 / 1,83 / 2,37 ms. Kapı bu yüzden komut
  sayısında; duvar saati yalnız bilgi ve §1'de üç koşunun aralığı olarak verildi.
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

Denetimler, kod başı `89adc7c`: `s4-bench` ([51710848301](https://github.com/denizgolbas/faustian/actions/runs/51710848301)),
`s4-kod` (fmt, clippy `-D warnings`, cargo-deny, vendor, Linux ve Windows'ta derleme ve testler;
[51710848274](https://github.com/denizgolbas/faustian/actions/runs/51710848274)) ve `s4-kod-undo`
([51710848313](https://github.com/denizgolbas/faustian/actions/runs/51710848313)) Linux ve Windows'ta yeşil; macOS işleri
kuyruktan çıkmadı.

Lisans: yeni bağımlılık criterion 0.7 (MIT/Apache-2.0) ve onun ağacı (hepsi izin listesinde); `cargo deny check`
S4 çalışma alanında yeşil. GPL kod yok.
