# a2nmkz · ED-S4-08: tree-sitter, anlık görüntü üzerinde arka planda artımlı ayrıştırma, iptal, pencereli ayrıştırma

Deneme S4-c'nin alt işi. Plan: plan/04-editor-core-deep.md §2.5 (`kod_syntax`) ve §5.2 (boyut
kademeleri). Kapsam koordinatörle daraltıldı: **yalnız `v3`'teki `kod_rope` üstüne kurulabilen
kısım**. `kod_text`'e bağlı kısım (`BufferSnapshot`, `Patch`, çapalar) **vpqs1k bekleniyor**.

## Kısa cevap

| Kabul ölçütündeki soru | Sonuç (sahibin makinesi, yük ~18) | Hedef |
|---|---|---|
| 50 kLoC TS dosyada 1 karakterlik düzenlemeden sonra yeniden ayrıştırma | gerçek dosya (TypeScript `checker.ts`, 52.760 satır): **medyan 0,87 ms, p95 2,2 ms, en kötü 3,1 ms** (Linux CI: 1,2 / 1,6 / 2,9 ms); yapay 50 kLoC: medyan 4,3, p95 6,6, en kötü 8,4 ms | rapor |
| İptalin etkisi | **0,03–0,10 ms** (10 deneme, en kötü 0,10 ms) | ≤ 5 ms ✅ |
| MB başına ağaç belleği, 8 MB ve 50 MB | gerçek TS **16,5×** kaynak (17,3 MB/MB); yoğun yapay TS **~41×** (8 MB → 345 MB, 50 MB → 2,14 GB) | `full_parse_max_bytes`'ı belirler |
| 50 MB dosyanın ilk ekranının pencereli ayrıştırması | **0,14–0,22 ms** (medyan), en kötü 1,1 ms | ≤ 100 ms ✅ |

**Karar önerisi (z68jk3 son sözü söyler): `full_parse_max_bytes` varsayılanı 8 MB değil 4 MB
olsun.** Gerekçe aşağıda.

## Ne yapıldı

`spikes/s4/crates/kod_syntax` (yeni paket; GPUI yok, `check-no-gpui.sh` geçiyor):

- `parse(parser, rope, eski_ağaç, kapsam, iptal, son_an)`: tree-sitter metni rope'tan parça parça
  okur (`chunks_in_range`; düz kopya yok). İptal bayrağı ve son an, tree-sitter'ın ilerleme geri
  çağrısıyla (`ParseOptions::progress_callback`, 0.25+) denetlenir.
- `ParseScope::Window { rows }`: görünen satırlar, başlangıcı geriye doğru bir üst düzey satıra
  (0. sütunda harf ya da `@`), sonu ileriye doğru bir sonraki üst düzey satıra kaydırılarak
  (en çok 2000 satır) `set_included_ranges` ile ayrıştırılır. Pencere tam bildirimleri kapsadığı
  için ölçümde hata düğümü çıkmadı.
- `input_edit` / `apply_edit`: rope düzenlemesi → tree-sitter `InputEdit` (sütunlar bayt; `kod_rope`
  ile aynı).
- `BackgroundParser`: arabellek başına bir iş parçacığı, "en yenisi kazanır" (§2.5): yeni bir
  `submit` çalışan ayrıştırmayı iptal eder; aradaki bütün düzenlemeler eski ağaca sırayla
  uygulanır, yalnız en yeni metin ayrıştırılır; böylece bir sonraki ayrıştırma artımlı kalır.
- Testler (`tests/syntax.rs`, 7 test): üreticinin geçerli TS üretmesi; 120 düzenlemeden sonra
  artımlı ağacın sıfırdan ayrıştırmayla **aynı** olması. Bu karşılaştırma `to_sexp`'in yanında
  her düğümün türünü, bayt ve satır/sütun aralığını da denetler. `input_edit`'in ürettiği
  bayt ve satır/sütun değerleri, çok satırlı ve çok baytlı (é, 日本, 😀, CRLF) 500 rastgele
  düzenlemede düz bir dizge taramasıyla karşılaştırılır. Ayrı bir test olmasının nedeni şu:
  yanlış bir satır/sütun, yeniden ayrıştırmada düzeliyor (düzenlenen bölge yeniden okunuyor),
  ama düzenleme ile yeniden ayrıştırma arasındaki ara ağaçta yanlış kalıyor. Bu, kasıtlı bozma ile
  sınandı: sütunu bir kaydırınca ağaç karşılaştırması geçti, yeni test düştü. Ayrıca art arda 3000
  iptal testi var (yukarıda); iptal ve son anın durdurması
  ve aynı ayrıştırıcının ardından tam ayrıştırabilmesi; pencerenin üst düzey satıra kayması ve
  ağacın pencere içinde kalması; arka plandaki ayrıştırıcının 40 düzenlemelik bir patlamada
  sürümleri atlayıp en sonuncuyu doğru ağaçla vermesi.
- Sonda: `examples/syntax_probe.rs`. Bellek, tree-sitter'ın ayırıcısı sayan bir sarmalayıcıya
  yönlendirilerek (`tree_sitter::set_allocator`) **bayt bayt** sayılır; rope'un belleği dahil değil.
- CI: `.github/workflows/s4-syntax.yml`, yalnız `ubuntu-24.04` (ikinci bir ölçüm noktası; macOS
  kuyruğu uzun). Birim testleri ve lint zaten `s4-kod.yml`'de üç işletim sisteminde koşuyor.

## Ölçümde bulunan ve düzeltilen bir şey: iptal ilk sürümde 11–24 ms'ydi

İlk sürüm iptal edilen ayrıştırıcıyı `parser.reset()` ile temizliyordu. 50 MB'lık dosyada
20–200 ms ayrıştırdıktan sonra iptal edilince gecikme **medyan 11,4 ms, en kötü 24,3 ms**
çıktı (hedef ≤ 5 ms). Süre durmanın kendisinde değil, `reset`'in yarım kalmış yığını
serbest bırakmasındaydı. Şimdi durmuş ayrıştırıcının yerine yenisi konuyor, eskisi serbest
bırakılmak üzere başka bir iş parçacığına veriliyor: gecikme **0,03–0,10 ms**. Serbest bırakma işi
(~10–20 ms CPU) başka bir çekirdekte sürüyor.

İnceleme (PR #139) üstüne: ilk düzeltme her iptalde yeni bir iş parçacığı açıyordu. Bunun bir üst
sınırı yoktu ve `thread::spawn` başarısız olursa işçi panikliyordu. Artık süreç başına **tek, uzun
ömürlü bir "reaper" iş parçacığı** var; durmuş ayrıştırıcılar ona bir kanaldan gidiyor. Reaper
başlatılamazsa ya da kanal kapanmışsa ayrıştırıcı çağıranın iş parçacığında bırakılıyor: iptal
yavaşlar ama panik olmaz. Test: art arda 3000 iptal (her biri 0,3 ms ayrıştırdıktan sonra son
anla). Eski kodda 3000 iş parçacığı açıldı ve test başarısız oldu; yeni kodda en çok 1 iş
parçacığı açılıyor ve son andan dönüşe kadar geçen sürenin p95'i ≤ 5 ms.

Bir de ölçüm hatası: aynı dosyanın ağaç belleği bir koşuda 11,8×, ötekinde 16,5× çıktı. Nedeni,
iptal bölümünün arka planda serbest bıraktığı ayrıştırıcıların bellek ölçümüyle çakışmasıydı.
Bellek bölümü iptalden önce koşacak biçimde sıralandı; artık üç koşuda da tam olarak
50.521.936 bayt (16,52×).

## Ham sonuçlar ve ölçüm düzeni

- `results/local-macos/`: Apple M5, 10 çekirdek, 32 GB, sahibin makinesi. **Yük ortalaması ~18**
  (yanında başka ajanlar derliyordu); süreler gürültülü üst sınır. Bellek sayıları (bayt sayımı)
  yükten etkilenmez.
- `results/ci-ubuntu-24.04/`: GitHub'ın ücretsiz Linux koşucusu (AMD EPYC 9V74, 4 vCPU, 16 GB),
  yük ortalaması ~1,25.
- Girdiler:
  - Yapay TS (`src/fixture.rs`): belirlenimci, birim başına ~60 satır (import, interface, enum,
    generic sınıf, async yöntemler, şablon dizgeler, döngü, switch, ok işlevi). Hata düğümü yok.
    Çok yoğun: düğüm başına ~2,2 bayt kaynak. **Kötü durum** olarak okunmalı.
  - Gerçek TS: microsoft/TypeScript v5.6.3 `src/compiler/checker.ts` (Apache-2.0), 3,06 MB,
    52.760 satır, sha256 `467bc651…e6ca14`. Geçici bir dizine indirilip yalnız ayrıştırıldı;
    **depoya eklenmedi**. CI aynı etiketten indirip sha256'yı denetliyor.
- Yeniden ayrıştırma: 200 düzenleme; çift adımlarda rastgele bir sözcüğün sonuna `x` eklenir,
  tek adımlarda geri silinir. Her adımda rope düzenlemesi + `tree.edit` + artımlı ayrıştırma.
  En sonda ağacın sıfırdan ayrıştırmayla aynı olduğu denetlenir (`final_tree_equals_fresh: true`).
- İptal: 10 deneme; ayrıştırma başladıktan 20, 40 … 200 ms sonra (gerçek dosyada 10 … 100 ms)
  bayrak kurulur; bayrağın kurulduğu an ile `parse`'ın döndüğü an arası.
- Pencere: 50 MB'lık yapay dosyada ilk, orta ve son 60 satır; her biri 10 kez, ayrıştırıcıyı
  oluşturma dahil.

### Sayılar (yerel macOS, yük ~18)

| Girdi | Tam ayrıştırma | Ağaç | Ağaç / kaynak | Düğüm |
|---|---|---|---|---|
| checker.ts (3,06 MB, gerçek) | 129–147 ms | 50,5 MB | **16,5×** | 509.496 |
| yapay 1 MB | 168 ms | 43,4 MB | 41,4× | 483.547 |
| yapay 8 MB | 1,06 s | **345 MB** | 41,1× | 3.838.528 |
| yapay 50 MB | 10,2 s | **2,14 GB** | 40,8× | 23.828.953 |

Ayrıştırma sırasındaki tepe, son ağaçtan yalnızca ~%0,1 büyük. Ağaç bırakılınca sayaç sıfıra
dönüyor (sızıntı yok).

| Yeniden ayrıştırma (200 düzenleme) | medyan | p95 | en kötü |
|---|---|---|---|
| checker.ts | 0,87 ms | 2,21 ms | 3,07 ms |
| yapay 50 kLoC (1,25 MB) | 4,32 ms | 6,64 ms | 8,41 ms |
| rope + `tree.edit` (ana iş parçacığının payı) | 0,02–0,03 ms | 0,06 ms | 0,36 ms |

Daha önceki bir koşuda (yük ~15) checker.ts'de en kötü değer 65 ms çıktı (medyan 2,4, p95 5,5):
yük altında tek tük sıçramalar oluyor. Ayrıştırma zaten ana iş parçacığında değil.

| İptal gecikmesi | medyan | en kötü |
|---|---|---|
| 50 MB yapay | 0,036 ms | 0,063 ms |
| checker.ts | 0,032 ms | 0,056 ms |

| Pencereli ayrıştırma (50 MB) | pencere | medyan | en kötü |
|---|---|---|---|
| ilk ekran (0..60) | 1.444 bayt | 0,22 ms | 1,10 ms |
| orta | 1.494 bayt | 0,22 ms | 0,25 ms |
| son | 1.720 bayt | 0,14 ms | 0,16 ms |

### Sayılar (Linux CI, AMD EPYC 9V74, 4 vCPU, yük ~1,25)

Ağaç baytları ve düğüm sayıları macOS'teki ile **bayt bayt aynı** (belirlenimci).

| Ölçüt | checker.ts | yapay |
|---|---|---|
| tam ayrıştırma | 218–261 ms | 1 MB 177 ms · 8 MB 1,39 s · 50 MB 8,7 s |
| yeniden ayrıştırma medyan / p95 / en kötü | **1,22 / 1,64 / 2,92 ms** | 2,84 / 3,43 / 5,25 ms (50 kLoC) |
| iptal gecikmesi medyan / en kötü | 0,071 / 0,082 ms | 0,073 / 0,080 ms (50 MB) |
| pencere, 50 MB, ilk / orta / son (medyan) | | 0,25 / 0,23 / 0,27 ms (en kötü 0,45 ms) |

## `full_parse_max_bytes` için öneri

Bu bir **öneri ve bir yargıdır, ölçümden türetilmiş bir sonuç değil**; kararı z68jk3 verir.
Gerçek kod oranı **tek bir dosyadan** geliyor (`checker.ts`, 3 MB). Başka TS dosyalarında ve
başka dillerde oran farklı olabilir. Öneri şu varsayıma dayanıyor: açık tek bir dosyanın ağacı
tipik kodda **~64 MB'ı** geçmemeli. Bu sayı plan/09'da yok; B13'ün (boşta ≤ 150 MB) ve B12'nin
(dosyanın 2 katı) ruhuna uygun bir tahmin olarak seçildi.

- Gerçek TS kodunda ağaç kaynağın ~16,5 katı; yoğun kodda ~41 katı. 8 MB'lık varsayılan, gerçek
  kodda **~130 MB**, yoğun kodda **~345 MB** ağaç demek; tam ayrıştırma da 0,5–2 s sürüyor.
- Öneri: **varsayılan 4 MB.** Gerçek kodda ~66 MB, en kötü durumda ~165 MB ağaç; tam ayrıştırma
  ~0,25–1 s, arka planda. 4 MB'ın üstü pencereli ayrıştırmaya geçer; o da 0,2 ms'de bittiği için
  ilk çerçeveyi geciktirmez.
- Bunun yerine bellek tabanlı bir sınır da düşünülebilir: ağacı `bayt × 17` diye tahmin edip
  ~64 MB'ta durmak. Dil başına katsayı farklı olacağı için (yalnız TS ölçüldü) önce
  sabit bir sınırla başlamak daha basit.
- B12 (50 MB dosyada bellek ≤ 2× dosya): 50 MB'ta tam ağaç 0,8–2,1 GB tutar; planın 50 MB'ı
  pencereli kademeye koyması (§5.2) doğru, bu ölçüm onu destekliyor.

## Lisanslar (tek tek)

| Paket | Sürüm | Lisans | Not |
|---|---|---|---|
| tree-sitter | 0.27.3 | MIT | crate'te LICENSE var |
| tree-sitter içindeki ICU başlıkları (`src/unicode/`, ICU 58+, `ICU_SHA` 552b01f…) | | Unicode lisansı ("COPYRIGHT AND PERMISSION NOTICE", © Unicode, Inc.), serbest | **cargo-deny bunu görmez** (C kaynağı, crate MIT diye bildiriliyor). Ürüne girerken bu metin de NOTICE'a konmalı |
| tree-sitter-language | 0.1.9 | MIT | crate'te LICENSE var |
| tree-sitter-typescript | 0.23.2 | MIT | manifest MIT; **crate paketinde LICENSE dosyası yok**, üst depo (tree-sitter/tree-sitter-typescript) MIT. Ürüne girerken lisans metni NOTICE'a elle konmalı |
| streaming-iterator | 0.1.9 | MIT OR Apache-2.0 | |
| cc, shlex, find-msvc-tools (derleme) | | MIT OR Apache-2.0 | |
| regex, regex-automata, regex-syntax | | MIT OR Apache-2.0 | |

**NOTICE'a elle eklenecekler:** tree-sitter-typescript'in MIT metni (crate'te dosya yok) ve
tree-sitter'ın ICU başlıklarının Unicode lisans metni. `src/wasm-stdlib/` (musl, MIT) yalnız `wasm`
özelliğiyle derlenir; burada kullanılmıyor.

`cargo deny check licenses bans sources advisories` geçiyor. Vurgulama sorguları (`queries/*.scm`)
kullanılmadı; plan onları nvim-treesitter/grammar depolarından kaynağıyla birlikte alacak.

## Yapılmayanlar

- **vpqs1k bekleniyor:** `BufferSnapshot` ve `Patch` ile `interpolate`; çapalara bağlı vurgulama
  aralıkları. Burada anlık görüntü bir `Rope` klonu, düzenleme düz bayt aralığı.
- Vurgulama sorgusu süresi, enjeksiyon katmanları, `SyntaxMap` (sum-tree'de katmanlar).
- 50 ms'lik CPU dilimleri ve "30 ms sessizlikten sonra yeniden başlat": son an (deadline)
  destekleniyor, ama yarıda kalan ayrıştırmayı sürdürme (resume) yok; durdurulan her zaman baştan
  başlar.
- Pencereli ayrıştırmanın kaydırmayı izlemesi ve pencere ağaçlarının birleştirilmesi.
- Ölçümler yalnız macOS (yerel) ve Linux (CI); Windows ölçülmedi (testler `s4-kod.yml`'de
  Windows'ta da koşuyor).
- Yalnız TypeScript ölçüldü; diğer dillerin ağaç katsayısı farklı olabilir.

## Yeniden üretme

```sh
cd spikes/s4
cargo test -p kod_syntax
cargo run --release -p kod_syntax --example syntax_probe -- all
curl -sSfLo /tmp/checker.ts https://raw.githubusercontent.com/microsoft/TypeScript/v5.6.3/src/compiler/checker.ts
cargo run --release -p kod_syntax --example syntax_probe -- file /tmp/checker.ts checker.ts-v5.6.3
```
