# S4 raporu: editör çekirdeği, bütçe bütçe go/no-go (z68jk3, ED-S4-14)

Kaynak: plan/04-editor-core-deep.md §1 ve §5, plan/09 bütçeleri, ED-S4-01…13'ün raporları (aşağıda §8).
Kabul ölçütü: "The report is in plan/ with go/no-go per budget (B4a, B5, B9–B12, B20–B23). The owner signs
it as a G0 item". İmza sahibin yetkisiyle koordinatörün (plan/13, 29 Aralık).

## Kısa yanıt

- **Çekirdek, ölçülebilen her zaman bütçesinin içinde kalıyor** (§2). Çekirdek payı, ortancada bütçenin şu kadarı:
  - B4a %0,8–0,9, B5 %1,0–1,3, B20 %1,2–1,4
  - B23 %8–10
  - B21 %60–62 (en kötü koşuda %79)
  - 1 GB görüntüleyici: B9 ve B10 %5'in altında, B11 (bellek) %24–28
- **Tutmayanlar:**
  - ED-S4-03'ün bellek kutusu (≤ 1,5×) bugünkü öntanımla (256) tutmuyor: 1,82×. Yalnız 1024 + `no-wide-bits`
    düzeninde tutuyor (1,449×).
  - ED-S4-04'te 10.000 çapa, karışık sırada ve 102.000 işlemlik geçmişte tutmuyor (4,3–4,7 ms / 2 ms). Belge
    sırasında tutuyor.
  - ED-S4-07'de 100 imleç Windows'ta, düzenlenmiş 4 MiB dosyada tutmuyor (p95 3,25–3,77 ms / 2,99 ms). Linux'ta
    tutuyor.
  - 1.000 imleç her yerde tutmuyor (p95 17,9–38,5 ms / 11,99 ms).
- **Ölçülmeyenler:** pencere isteyen üç parça. B4a'nın uçtan uca hâli, B22'nin ilk karesi ve kaydırması, B23'ün
  "ekranda" kısmı (§4). G0'da bilinen sınır.
- **Karar (§5):** **`gpui_sum_tree` kalır, Ropey'e geçilmez.** Eşikler: parça boyu **CHUNK_MAX 1024 +
  `no-wide-bits`**; tam ayrıştırma sınırı **4 MB** (üstünde yalnız pencere ayrıştırması). İmza koordinatörde (G0).
- **arm64 (R-mac'in yerine):** macos-15'te 5 koşudan yalnız 3'ü toplandı (run 1, 3, 5; run 2 ve 4'ü GitHub
  koşucu bulamadığı için iptal etti, §1.2). arm64 sütunu **"5 koşu kuralını karşılamıyor"**; go/no-go x86 CI
  koşucularına dayanıyor. **ED-S4-14 kutusu bu yüzden açık kalır.** 3 arm64 koşusu x86'dan kötü: çapa çözme belge
  sırasında da 2 ms'yi aşıyor, 100 imleç 8 senaryonun 7'sinde aşıyor (§1.2). Bu bir uyarıdır, karar değil.

### Kabul ölçütü: ne ölçüldü, ne ölçülemedi

| ölçüt | durum |
|---|---|
| Rapor plan/'da, bütçe başına go/no-go (B4a, B5, B9–B12, B20–B23) | **ölçüldü**: her bütçenin çekirdek payı, Linux ve Windows'ta 5'er koşu (§2) |
| B9, B10, B11, B21 (pencere istemeyen bütçeler) | **tam ölçüldü**, hepsi tutuyor |
| B4a/B5 uçtan uca, B12 ilk kare, B20 kenar çubuğu, B22 kare/kaydırma/120 Hz, B23 "ekranda" | **ölçülemedi**: pencere yok; P2 maddeleri p82967, sfr5ta, a58qk6 (§4) |
| R-mac (plan/13 karar 1: macos-15 arm64) üzerinde 5 koşu | **karşılanmadı**: 3 koşu (§1.2) |
| ED-S4-03 bellek ≤ 1,5×, ED-S4-04 ≤ 2 ms, ED-S4-07 100 / 1.000 imleç | ölçüldü; tutmayanlar yukarıda ve §3 |

## 1. Nasıl ölçüldü

### 1.1 Koşular

İş akışı `.github/workflows/s4-measure.yml`. Her koşu ayrı bir makinede, aynı commit'te sırayla şunları yapıyor:
- rope açılışı (`rope-open-sweep.sh`, CHUNK_MAX başına ayrı derleme) ve `open_mem`
- çapa bench'i, çoklu imleç bench'i
- kitin criterion duvar saati
- 1 GB görüntüleyici sondası
- `kod_bench` bütçe sondaları (`examples/budgets.rs`) ve Ropey karşılaştırması (`examples/ropey_compare.rs`)

Commit: v3 `53a5aec3820a8b7d47ebf66ce45c853f25d67b31` (#1210 ve #1211 birleşmiş hâli).

| koşucu | koşu (run) | iş | işlemciler (run 1…5) |
|---|---|---|---|
| ubuntu-24.04 (x86_64, 4 vCPU) | [52550433791](https://github.com/denizgolbas/faustian/actions/runs/52550433791) | 5 / 5 yeşil | Xeon Platinum 8573C, EPYC 9V74, Xeon 6975P-C, Xeon 6975P-C, EPYC 7763 |
| windows-2025 (x86_64, 4 vCPU) | [52550442416](https://github.com/denizgolbas/faustian/actions/runs/52550442416) | 5 / 5 yeşil | Xeon Platinum 8573C, EPYC 9V74, EPYC 9V74, EPYC 7763, EPYC 9V74 |
| macos-15 (arm64, M1 sanal, 3 çekirdek) | [52550294656](https://github.com/denizgolbas/faustian/actions/runs/52550294656) | **3 / 5** (run 1, 3, 5); run 2, 4 GitHub'ca iptal (§1.2) | Apple M1 (Virtual) |

**Her sayı: beş koşunun ortancası, köşeli parantezde beş koşunun en kötüsü (en büyüğü).** macOS'ta beş yerine
üç koşu. Bir koşunun kendi
içinde birden çok ölçümü varsa (ör. 200 tuşun p95'i, 7 turun ortancası) önce o koşunun sayısı alınıyor, sonra
koşular arası ortanca.

Toplayan: `ci/kod/s4-median.py`. İş akışının özet işi koşu başına bunu yapıyor. Bu rapordaki sayılar
aynı betiğin bu PR'daki hâliyle, koşuların artifact'larından yeniden hesaplandı. Fark yalnız 1 GB sondasının
dizi alanlarında: `first_screen_ms`, `end_ms`, `search_*_ms` artık sayılıyor.

Yeniden üretmek için: `gh run download <run>`, sonra `python3 -I ci/kod/s4-median.py <dizin>`.
Dizinde yalnız `*-run1`…`*-run5` bulunmalı.

Bellek ölçütleri: Linux PSS, Windows özel bayt (`PrivateUsage`, özel çalışma kümesinin üst sınırı), macOS
`phys_footprint` (`kod_bench::mem`).

### 1.2 macOS arm64

Koşu [52550294656](https://github.com/denizgolbas/faustian/actions/runs/52550294656), iki deneme:
- Deneme 1 (15:16Z): run 1–4 hiç başlamadı, yalnız run 5 yeşil (16:00–16:06Z).
- Deneme 2 (`gh run rerun --failed`, 16:13Z): run 1 (16:25–16:31Z) ve run 3 (16:32–16:39Z) yeşil. run 2 ve run 4
  yine başlamadı, 0 adım.
- İptali yazar yapmadı. İşlerin günlüğündeki GitHub notu: "The job was not acquired by Runner of type hosted even
  after multiple attempts" ve "Due to capacity constraints, jobs targeting macOS arm64 runners may experience
  longer queue times."
- Intel'e (macos-15-intel) geçilmedi (koordinatör kararı, 29 Aralık). Üçüncü bir deneme yapılmadı.

Sonuç: **3 koşu, "5 koşu kuralını karşılamıyor".** Aşağıdaki sayılar ve §2–§3'teki arm64 sütunu bilgi içindir;
hiçbir go/no-go bunlara dayanmıyor. Makine sanal bir M1, 3 çekirdek; koşularda yük ortalaması 12–87 arası
(`machine.txt`, rope açılışında 38–66), yani x86 koşucularından gürültülü.

x86'dan farklı çıkanlar (3 koşunun ortancası [en kötüsü]):
- **ED-S4-04, çapa çözme:** 102.000 işlemde belge sırası **2,40 [2,42] ms**, karışık sıra **9,81 [9,85] ms**.
  x86'da belge sırası 1,31–1,36 ms ile tutuyordu; arm64'te belge sırası da 2 ms'yi aşıyor. 12.000 işleme kadar her
  iki sıra 1,4 ms'nin altında.
- **ED-S4-07, 100 imleç:** 8 senaryonun 7'sinde p95 ortancası bütçenin (2,99 ms) üstünde. Tek tutan küçük,
  düzenlenmiş dosyada yazma: 1,96 ms, en kötü koşusu 3,20 ms. En kötüsü 7,33 [7,33] ms (4 MiB, düzenlenmiş,
  yazma). 10 imleç her yerde tutuyor (p95 ≤ 0,75 ms). 1.000 imleç p95 27,2–52,0 ms.
- **Ropey karşılaştırması** x86'yla aynı yönde: 100 MB açılış kod_rope 342 [504] ms, Ropey 74,7 [90,4] ms;
  bellek 1,833× / 1,141×; ekleme 100 MB'ta 24,2 [38,0] / 1,56 [2,66] µs; bayt → (satır, sütun) 0,74 / 0,95 µs,
  UTF-16 0,70 / 0,75 µs.

Yeniden üretmek: üç run artifact'ı (`s4-measure-macos-15-run1`, `-run3`, `-run5`) ve bu PR'daki toplayıcı. İş
akışının kendi özet işi (deneme 2) bu üç koşuyu topladı; 1 GB sondasının dizi alanları onda yok.

### 1.3 Eski tek koşular (yalnız tarih; hiçbir karar bunlara dayanmıyor)

- 24 Aralık, [51653552437](https://github.com/denizgolbas/faustian/actions/runs/51653552437) (a742134f): arm64'te
  çapa bench'i, tek koşu. vpqs1k raporu "macOS sonuç yok" diyor, ama iş sonradan yeşil bitmişti. Ölçülen kod
  #146/#147'den önceki kod_text.
- 25 Aralık, [51710848274](https://github.com/denizgolbas/faustian/actions/runs/51710848274) (89adc7c4): arm64'te
  rope açılışı, 64 / 128 / 1024 boyları, tek koşu. 256 ve 512 iptal olmuştu.
- ED-S4-01…13'ün kendi raporlarındaki sayılar (§8). Çoğu 2–5 koşu ya da sahibin Mac'i.

## 2. Bütçe bütçe go/no-go

"Çekirdek payı": çekirdekte pencere yok, yani sayı bütçenin yalnız editör çekirdeğine düşen kısmı. Bütçenin geri
kalanı (görüntü, çizim, GPU) §4'teki maddelerde ölçülecek. Karar sütunu x86 CI'ın beş koşusuna dayanıyor
(§1.2'nin nedeniyle).

| bütçe (plan/09) | ölçülen | Linux | Windows | macOS arm64 (3 koşu, kuralı karşılamıyor) | karar |
|---|---|---|---|---|---|
| **B4a** yazma, giriş → GPU'ya gönderim, p95 ≤ 2 ms | çekirdek payı: tek imleç, 1.000 satır, 200 tuşun p95'i | 0,016 [0,018] ms | 0,018 [0,022] ms | 0,011 [0,022] ms | **çekirdek payı tutuyor** (%0,8–0,9). Uçtan uca **ölçülmedi** (§4) |
| **B5** aynısı, 100.000 satır | aynı, 100.000 satır | 0,020 [0,040] ms | 0,027 [0,035] ms | 0,021 [0,047] ms | **çekirdek payı tutuyor** (%1,0–1,3). Uçtan uca **ölçülmedi** (§4) |
| **B9** 1 GB: açılış → ilk ekran ≤ 500 ms | ilk 60 satır (`pread` görüntüleyici, sıcak) | 0,021 [0,161] ms | 0,124 [0,314] ms | 0,062 [1,483] ms | **tutuyor** (pencere ve çizim hariç) |
| **B10** 1 GB: son satıra atlama ≤ 300 ms / tam arama ≤ 2 s (sıcak) | sona git; eşleşmesiz tam arama | 0,044 [0,076] ms / 74,5 [92,5] ms | 0,102 [0,126] ms / 93,3 [159,9] ms | 0,034 [0,927] ms / 113,5 [128,3] ms | **tutuyor** |
| **B11** 1 GB: eklenen bellek ≤ 100 MB | süreç belleği artışı | 27,9 [27,9] MB | 23,6 [23,7] MB | 17,8 [18,2] MB | **tutuyor** |
| **B12** 50 MB: açılış → renkli ilk kare ≤ 300 ms; bellek ≤ 2× dosya | rope (bütün çekirdekler) + ilk ekranın tree-sitter pencere ayrıştırması; süreç belleği | 94,8 [122,4] ms; 1,957× [1,997×] | 73,9 [106,3] ms; 1,952× [1,955×] | 81,6 [89,1] ms; 1,913× [1,936×] | **çekirdek payı tutuyor**. Bellek payı dar: ortancada %2, en kötü koşuda %0,15 (1,997×); ölçüm öntanım parça boyunda (256). Tam ayrıştırma bu bütçeye sığmıyor (§5.3). İlk kare çizimi **ölçülmedi** |
| **B20** 1.000 hunk ile tuş: defter ≤ 0,05 ms | imleçteki hunk'ı 1.000 çapalı hunk arasında bulup kirli işaretleme, 200 tuşun p95'i | 0,0006 [0,0008] ms | 0,0007 [0,0008] ms | 0,0008 [0,0012] ms | **tutuyor** (%1,2–1,4). Kenar çubuğunun "≤ 50 ms sonra" kısmı **ölçülmedi** |
| **B21** 100.000 satır, 1.000 hunk, tam diff ≤ 100 ms | `kod_diff::diff_texts`, 10 turun ortancası | 59,9 [74,6] ms | 62,0 [78,7] ms | 58,8 [67,9] ms | **tutuyor** (ortancada %60–62, en kötüde %79) |
| **B22** hepsini incele, 500 dosya / 10.000 hunk: ilk kare ≤ 200 ms; 120 Hz'de 0 kayıp; ≤ 150 MB | çekirdek payı: ilk ekranın 6 dosyasının hunk'ları; 500 dosyanın hepsi (4 iş parçacığı); tutulan hunk'ların belleği | 0,93 [1,49] ms; 34,3 [46,1] ms; 0,97 [1,08] MB | 1,16 [1,19] ms; 41,2 [43,0] ms; 2,3 [2,5] MB | 0,97 [0,97] ms; 35,5 [48,6] ms; 0,90 [1,20] MB | **çekirdek payı tutuyor**. İlk kare, kaydırma ve 120 Hz **ölçülmedi** (§4) |
| **B23** ACP düzenleme olayı → parça ekranda ≤ 100 ms | çekirdek payı: açık 100.000 satırlık tampona ajanın 20 satırlık düzenlemesi + tamponun HEAD'e karşı tam diff'i (kırpma ve artımlı diff yok: üst sınır) | 7,6 [9,7] ms | 10,4 [12,4] ms | 7,8 [7,9] ms | **çekirdek payı tutuyor** (%8–10). "Ekranda" **ölçülmedi** (§4) |

Notlar:
- **B20:** defter modeli bu sondanın kendisi: hunk'lar çapa çifti, tuştan sonra ikili arama. plan/04-deep §5.3'ün
  artımlı yeniden diff'i (arka plan) bu sayıda yok.
- **B21:** 10.000 satır / 200 hunk'ta aynı fonksiyon 1,7–2,4 ms (jb9f44). 100.000 satırda ~30 kat, satır sayısının
  10 katı. Kırpma (plan/04-deep §5.3, "Trim first") yok. Bu girdide hunk'lar dosyaya yayıldığı için kırpma da
  kısaltmazdı.
- **B12:** ölçülen bellek öntanım parça boyunda (256, rope 1,82×). §5.1'deki 1024 + `no-wide-bits` ile rope payı
  1,45×'e iniyor. Bu boyda B12 ayrıca ölçülmedi.

## 3. S4 maddelerinin ölçüm kutuları

| kutu | ölçüt | Linux | Windows | macOS arm64 (3 koşu, kuralı karşılamıyor) | sonuç |
|---|---|---|---|---|---|
| ED-S4-03 (zw4cd2): 100 MB açılış | ≤ 1 s | paralel 148–190 ms [201–260] (boya göre) | paralel 207–258 ms [251–311] | paralel 186–276 ms [187–317] | **tutuyor** |
| ED-S4-03: seçilen boyda rope belleği | ≤ 1,5× dosya | 256: 1,820× · 1024: 1,586× · **1024 + `no-wide-bits`: 1,449×** | 256: 1,817× · 1024: 1,585× · **1024 + `no-wide-bits`: 1,448×** | 256: 1,828× · 1024: 1,600× · 1024 + `no-wide-bits`: 1,463× | öntanımda (256) **tutmuyor**. 1024 + `no-wide-bits` ile **tutuyor** (pay %3) |
| ED-S4-04 (vpqs1k): 10.000 çapa çözme | ≤ 2 ms | belge sırası en kötü ortanca 1,31 [2,09] ms; karışık sıra 12.000 işleme kadar 1,17 [1,46], 102.000 işlemde **4,32 [7,31] ms** | belge sırası 1,36 [1,57]; karışık 1,30 [1,42] / **4,70 [5,74] ms** | belge sırası **2,40 [2,42] ms**; karışık **9,81 [9,85] ms** (102.000 işlem) | belge sırasında **tutuyor**; karışık sırada 102.000 işlemde **tutmuyor** (§6) |
| ED-S4-07 (c82jnn): 100 imleçte tuş | ≤ 3 ms (plan/04 §5.1: 2,99 ms) | en kötü ortanca p95 2,76 [3,72] ms (4 MiB, düzenlenmiş, geri silme) | **3,25 [3,95] ms** yazma, **3,77 [5,32] ms** geri silme (4 MiB, düzenlenmiş) | 8 senaryonun 7'sinde aşıyor, en kötü **7,33 [7,33] ms** (§1.2) | Linux **tutuyor**; Windows'ta düzenlenmiş büyük dosyada **tutmuyor** |
| ED-S4-07: 1.000 imleç | 11,99 ms | p95 17,9–35,1 ms | p95 21,4–38,5 ms | p95 27,2–52,0 ms | **tutmuyor** (her senaryoda) |

Rope açılışının ayrıntısı (100 MB, 7 turun ortancası, sonra 5 koşunun ortancası [en kötüsü]; ms ve dosyanın katı):

| CHUNK_MAX | Linux paralel | Linux sıralı | Linux ×dosya | Windows paralel | Windows sıralı | Windows ×dosya |
|---|---:|---:|---:|---:|---:|---:|
| 64 | 186,7 [260,4] | 568,6 [756,8] | 2,761 | 257,6 [311,3] | 609,7 [770,8] | 2,750 |
| 128 | 181,0 [233,2] | 437,3 [598,9] | 2,131 | 236,0 [259,8] | 541,2 [679,0] | 2,126 |
| 256 (öntanım) | 166,4 [213,6] | 420,3 [575,2] | 1,820 | 212,0 [262,1] | 509,1 [648,1] | 1,817 |
| 512 | 156,5 [206,2] | 446,2 [597,3] | 1,664 | 207,4 [250,8] | 491,4 [646,3] | 1,663 |
| 1024 | 147,9 [201,4] | 444,5 [584,2] | 1,586 | 215,1 [263,3] | 485,9 [633,1] | 1,585 |
| 1024 + `no-wide-bits` | 190,0 [256,8] | 546,9 [738,1] | 1,449 | 236,4 [299,1] | 581,3 [773,0] | 1,448 |

(×dosya rope'un kendi ayırıcı baytları, zw4cd2'nin ölçütü. Süreç belleğiyle (`open_mem`, 256): Linux 100 MB
paralel 1,87×, sıralı 1,81×.)

## 4. Ölçülmeyenler ve onları ölçecek maddeler

Bu üç parça pencere ister; çekirdekte pencere yok. Görünüm işleri P2'de olduğu için onları ölçecek maddeler de
P2'de. **G0'da bilinen sınır** (koordinatör kararı, 29 Aralık).

| parça | neden ölçülmedi | ölçecek madde |
|---|---|---|
| B4a ve B5'in uçtan uca hâli (giriş → GPU'ya gönderim) | görüntü haritası, çizim ve GPU yok | **p82967** (P2, ED-M1-55: editör ölçüm senaryoları, B4a–B4c, B20–B24); görünüm: **sfr5ta** (P2, editör görünümü) |
| B22'nin ilk karesi, kaydırması, 120 Hz'de kayıp | "hepsini incele" görünümü yok | **p82967**; görünüm: **a58qk6** (P2, tümünü incele çoklu tampon görünümü) |
| B23'ün "parça ekranda" kısmı | ACP olayından kenar çubuğuna ve ekrana yol yok | **p82967** |
| B12'nin ilk kare çizimi, B20'nin kenar çubuğu (≤ 50 ms) | çizim yok | **p82967** |

ED-S4-13 (j42x8a) tuş → sunumu ayrıca ölçtü: plan/p0/ed-s4-13-yazma-gecikmesi.md. Orada 120 ve 60 Hz ekran yok,
arm64'te sunum zamanı alınamıyor.

## 5. Kararlar (koordinatör G0'da imzalar)

### 5.1 `gpui_sum_tree` mi Ropey mi: sum-tree kalsın

Aynı metin, tek iş parçacığı, 5 koşu (`ropey_compare`; µs/işlem ya da ms):

| ölçü | kod_rope Linux | Ropey Linux | kod_rope Windows | Ropey Windows |
|---|---:|---:|---:|---:|
| 100 MB aç (bellekteki metinden) | 321,8 [390,5] ms | 116,1 [125,7] ms | 335,9 [423,2] ms | 103,4 [133,5] ms |
| 100 MB bellek, ×metin | 1,810 | 1,153 | 1,926 | 1,197 |
| 1 MB bellek, ×metin | 1,877 | 1,158 | 1,969 | 1,348 |
| tek karakter ekleme, 1 MB | 8,87 [11,86] | 0,39 [0,48] | 10,85 [12,77] | 0,45 [0,50] |
| tek karakter ekleme, 100 MB | 19,47 [30,64] | 1,74 [2,33] | 30,01 [37,08] | 1,87 [2,41] |
| bayt → (satır, sütun), 100 MB | 0,79 [1,08] | 1,08 [1,70] | 0,62 [0,81] | 1,02 [1,43] |
| bayt → UTF-16, 100 MB | 0,75 [1,06] | 0,84 [1,11] | 0,60 [0,80] | 0,76 [0,95] |

Okuma:
- **Ropey açılışta ~3 kat hızlı ve belleği 1,15–1,35×.** Öntanım düzende kod_rope 1,81–1,97×. Eklemede Ropey
  11–24 kat hızlı. Dönüşümlerde kod_rope hızlı: 1 MB'ta 2–4 kat, 100 MB'ta %11–%40.
- **Bütçeye etkisi:**
  - kod_rope'un ekleme süresi (≤ 30 µs) B4a'nın 2 ms'sinin en çok %1,5'i.
  - 100 MB açılış paralel kuruluşla 148–258 ms, ≤ 1 s kutusunun içinde.
  - Ropey'in üstünlüğü hiçbir bütçeyi tutar hâle getirmiyor. Tek fark: bellek kutusunu (≤ 1,5×) öntanım ayarda
    tutturması.
- **Ropey neyi vermiyor:**
  - Ropey'in özet tipi sabit (bayt, karakter, satır, UTF-16). kod_text'in fragment ağacı, çapalar, seçmeli geri
    alma ve görüntü haritası katmanları kendi özetleriyle sum-tree üstünde.
  - Ropey'e geçmek ya metin için ikinci bir ağaç demek (Ropey) ve fragment için sum-tree, yani iki ağaç ve iki
    kez bellek yolu; ya da bu katmanların özetsiz yeniden yazılması.
  - S4'te bu katmanların hepsi sum-tree'de yazıldı ve testli (mnn733, vpqs1k, c82jnn).

**Karar:** `gpui_sum_tree` kalır, Ropey'e geçilmez. Bellek kutusu §5.2'deki parça boyuyla tutturulur. arm64'ün 3
koşusu aynı yönde (§1.2).

### 5.2 Parça boyu: CHUNK_MAX 1024 + `no-wide-bits`

ED-S4-03'ün bellek kutusunu (≤ 1,5×) tutan tek düzen bu: Linux 1,449×, Windows 1,448× (arm64'ün 3 koşusunda
1,463×).

Bedeli:
- 100 MB paralel açılış 1024'e göre %10–%28 yavaş: 190 / 236 ms. Kutu ≤ 1 s.
- zw4cd2'ye göre tek bayt düzenleme ~2 kat, UTF-16 dönüşümü 2–3 kat yavaşlıyor. İkisi de µs altında ya da
  birkaç µs.

Pay %3. Sum-tree iç düğüm boyunun küçültülmesi (zw4cd2 §4) payı büyütebilir. Bu, ürün maddesi (cbw89k) başlarken
denenir.

Bu düzen bu raporda yalnız rope açılışında ölçüldü. B4a/B5/B12 sondaları öntanım (256) ile koştu. Geçişte o
sondalar bu düzenle bir kez daha koşulmalı.

**z10zfo: öntanım değişmedi, 256 ve bit haritası kaldı.** Sayılar ve gerekçe plan/04-editor-core-deep.md
§5.2'de (B12).
- B4a, B5 ve B12 1024 + `no-wide-bits` ile de tutuyor. B12 belleği Linux'ta 1,964×'ten 1,726×'e iniyor.
- Ama 100 imleçte tuş başına süre 1,2–1,6 kat arttı. p95 2,99 ms'yi Linux'ta 8 durumun 6'sında aşıyor, 256'da
  yalnız 1'inde.
- Komut sayısı kitinde 100 imleç 4,3 kat, rope ekleme 7,4 kat arttı.
- Bellek payını bu bedel olmadan büyütmenin yolları plan/04-deep §5.2'de; hiçbiri henüz ölçülmedi.

### 5.3 Tam ayrıştırma sınırı: 4 MB

- a2nmkz: tree-sitter ağacı kaynağın ~16,5 katı (gerçek kod, tek bir 3 MB dosya), yoğun girdide 41 katı.
- 4 MB dosyada tam ağaç gerçek kodda ~66 MB, yoğun kodda ~165 MB. Sınır a2nmkz'nin varsayımıyla seçiliyor:
  "tek dosyanın ağacı tipik kodda ~64 MB'ı geçmemeli". Bu sayı plan/09'da yok.
- **Yoğun kodda 165 MB, B13'ün (boşta ≤ 150 MB) üstünde.** 4 MB tipik koda göre bir seçim, en kötü duruma göre
  değil. Bellek tabanlı sınır (ağaç ≈ bayt × 17, ~64 MB'ta dur) dil başına katsayı ister. Yalnız TS ölçüldü; bu
  yüzden sözdizimi ürün maddesine (xk8jwj) kalıyor.
- B12'nin 50 MB'ı tam ayrıştırmayla 0,8–2,1 GB tutar, 2× bellek kuralının çok üstünde. Bu yüzden 4 MB'tan büyük
  dosyada yalnız pencere ayrıştırması (`ParseScope::Window`) yapılır.
- B12'nin çekirdek sayısı da bu yoldan: pencere ayrıştırması 0,46–1,12 ms.

## 6. ED-S4-04: karışık sırada 102.000 işlem tutmuyor; ne yapılabilir (kodlanmadı)

Beş koşuda da tutmuyor: Linux 4,32 [7,31] ms, Windows 4,70 [5,74] ms. Bütçe 2 ms. Belge sırasında aynı çapalar
1,31–1,36 ms.

Karışık sırada `resolve_many` her çapa için fragment ağacında ayrı bir yol yürüyor. Sıralı girdide ise imleç ileri
gidiyor ve yollar paylaşılıyor.

Üç yol, en ucuzdan:

1. **Çağıranlar belge sırasında tutar.** Seçimler (`SelectionSet`), hunk'lar ve tanılar zaten sıralı. Karışık sıra
   yalnız oluşturma sırasıyla tutulan listelerde çıkıyor: işaretler, ajan atıfları. Bunlar eklenirken sıralı yere
   konursa sorun çağıranda kalkar; çekirdekte değişiklik yok.
2. **`resolve_many` önce sıralar.** Çapaların (ekleme kimliği, ekleme içindeki konum) anahtarına göre sıralama çapayı
   çözmeden yapılabilir. Böylece tek bir ileri yürüyüş yeter; maliyet O(n log n) karşılaştırma + belge sırası
   yürüyüşü. Bu ölçülmedi. Önce 1 denenmeli.
3. **Mezar taşlarını sıkıştırmak.** 102.000 işlemde 12.586 mezar taşı var. Geçmiş kesildiğinde (`compact`, mnn733)
   fragment sayısı düşer ve her iki sıra da hızlanır.

## 7. Neyin koşmadığı

- **macOS arm64:** 5 koşunun 3'ü; run 2 ve 4 GitHub'ca iptal (§1.2).
- **Windows soğuk önbellek** (1 GB): ölçülmedi. B10'un bütçesi zaten "sıcak".
- **Uçtan uca bütçeler:** §4.
- **B4a, B5 ve B12'nin 1024 + `no-wide-bits` ile koşusu:** z10zfo'da koşuldu; öntanım değişmedi (§5.2).

## 8. Kaynak raporlar (S4 alt işleri)

| madde | rapor |
|---|---|
| ED-S4-01 gqmexy | spikes/gqmexy/RAPOR.md |
| ED-S4-02 6gk242 | spikes/6gk242/RAPOR.md |
| ED-S4-03 zw4cd2 | spikes/zw4cd2/RAPOR.md |
| ED-S4-04 vpqs1k | spikes/vpqs1k/RAPOR.md |
| ED-S4-05/06/10/12 mnn733 | spikes/mnn733/RAPOR.md |
| ED-S4-07 c82jnn | spikes/c82jnn/RAPOR.md |
| ED-S4-08 a2nmkz | spikes/a2nmkz/RAPOR.md |
| ED-S4-09 1p6q73 | spikes/1p6q73/RAPOR.md |
| ED-S4-11 jb9f44 | spikes/jb9f44/RAPOR.md |
| ED-S4-13 j42x8a | plan/p0/ed-s4-13-yazma-gecikmesi.md |
