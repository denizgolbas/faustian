# vpqs1k · ED-S4-04 · `kod_text` raporu

Deneme S4'ün dördüncü alt işi: fragment ağacı, `Anchor`, yazar etiketli işlemler, Lamport saati.
Tasarım: plan/04-editor-core-deep.md §2.2. Kod: `spikes/s4/crates/kod_text` (`kod_rope` ve `kod_sum_tree` üstünde).

## Kabul

| Ölçüt | Sonuç |
|---|---|
| proptest: 1.000 rastgele düzenlemeden sonra her çapa aynı karakterin yanında (model izler) | **Yeşil.** CI'da Ubuntu ve Windows'ta, sürüm (release) derlemesinde 960 geçmiş × en az 1.000 işlem; ayrıca 30.000 kısa geçmiş, her işlemden sonra denetim. Aynı sayılarla yerelde macOS arm64'te de yeşil. macOS CI işi kuyrukta kaldı (§4) |
| 10.000 çapayı çözmek R-mac'te ≤ 2 ms | **R-mac'te ölçülmedi** (o makine yok; M1 sınıfı `macos-15` koşucusu da kuyruktan çıkmadı). Ubuntu ve Windows koşucularında (aynı kod, iki koşu, dört işlemci): çapalar belge sırasındayken her senaryoda bütçede (iki koşuda en kötü ortanca 0,89–1,74 ms, 102.000 işlemlik geçmiş); karışık sırada 12.000 işleme kadar bütçede (en kötü 1,62 ms), 102.000 işlemde sınırda ya da üstünde (1,17–6,04 ms) (§4) |

Kutu bu yüzden işaretlenmedi: ilk yarı karşılandı; ikinci yarı için sayı var ama ölçütün adını koyduğu makinede
değil, ve bir köşede bütçenin üstünde.

## 1. Ne yapıldı

Tampon bir **fragment** dizisidir. Fragment, tek bir işlemin eklediği metnin bir parçasıdır: hangi işlemden geldiğini
(`insertion: OpId`), o işlemin metni içindeki yerini (`start`, `len`), yazarını ve görünür olup olmadığını bilir.
Silinen metin ağaçtan çıkmaz, gizlenir (mezar taşı, "tombstone"). Görünen metin ayrı bir `Rope`'ta durur, okuma hiç
mezar taşı gezmez; mezar taşlarının baytları ikinci bir `Rope`'tadır.

| Parça | Dosya | Ne |
|---|---|---|
| `OpId`, `ReplicaId`, `LamportClock`, `Version` | `clock.rs` | Her işleme saatten bir kimlik. `tick` yerel işlem için, `observe` başka yerden gelen işlem için. Taban metin her kopyada aynı kimliktir (`OpId::BASE`) |
| `Author`, `AuthorId` | `author.rs` | §2.2'deki yazar türleri (kullanıcı, ajan, LSP, disk, CLI, replay); tampon başına `u16` kimliğe çevrilir |
| `Fragment`, özet, boyutlar, ekleme dizini | `fragment.rs` | `SumTree<Fragment>`: görünür bayt, silinmiş bayt, son sıra anahtarı, taban metinde varılan yer, fragment sayısı. `SumTree<InsertionPiece>`: (işlem, bitiş) → fragmentin sıra anahtarı |
| `OrderKey` | `order_key.rs` | Fragmentin belgedeki sırasını sabitleyen yoğun anahtar (§2.1) |
| `Buffer`, `BufferSnapshot` | `buffer.rs` | Düzenleme, işlem günlüğü, yeniden oynatma, çapalar, yazar aralıkları |
| `Anchor`, `ToOffset`, `ToPoint` | `anchor.rs` | (işlem, o işlemin metnindeki bayt, taraf) |
| `Operation`, `FullOffset`, `Patch` | `operation.rs` | Günlük kaydı ve bir işlemin görünür etkisi |

API (hepsi `kod_text` kökünden):

- `Buffer::new(id, base: Rope, base_author)`, `with_replica`, `snapshot()` (O(1)), `intern_author`, `operations()`.
- `Buffer::edit(author, [(aralık, metin), …]) -> Option<Applied>`: **bir** işlem, istenen kadar aralık. 100 imleçle
  yazılan tuş tek `Operation::Edit`'tir (ED-S4-07 bunu ister). Aralıklar `usize`, `Point`, `PointUtf16` ya da `Anchor` olabilir.
- `Buffer::apply(&Operation)`: başka bir tamponun günlüğünden gelen işlemi uygular. Aynı taban metne günlük sırayla
  uygulanınca aynı metin, aynı mezar taşları, aynı çapalar çıkar (test bunu her geçmişin sonunda yapar).
- `BufferSnapshot`: `text`, `len`, `rope`, `deleted_rope`, `version`, `anchor_at/before/after`, `resolve`,
  `try_resolve`, `resolve_many`, `full_offset`, `cmp_anchors`, `spans_in_range`, `author_at`, `author`, `stats`.

Yeni bağımlılık yok (`proptest` yalnız test için, zaten kilit dosyasındaydı). `kod_rope`'un açık API'sine dokunulmadı.

### 1.1 Çapa ne demek

Çapa bir sayıya değil bir **karaktere** bağlıdır:

- `Left`: çapa, `offset`'te biten karakterin hemen **arkasındadır**. Tam o noktaya yazılan metin çapadan sonra kalır.
- `Right`: çapa, `offset`'te başlayan karakterin hemen **önündedir**. Tam o noktaya yazılan metin çapadan önce kalır.
- Karakter silinirse çapa, karakterin durduğu yerde kalır (mezar taşı yeri tutar).
- `Anchor::MIN` ve `Anchor::MAX` metnin başı ve sonudur.

Çapa düz veridir (16 bayt, `Copy`; boyutlar `sizes_are_what_the_report_says` testinde sabit): sonraki her anlık görüntüde ve aynı günlüğü oynatan her tamponda geçerlidir.
`cmp_anchors` / `full_offset` çapaları belge sırasına koyar; bu sıra sonradan hiç değişmez, silinmiş metnin içindeki
çapalar da birbirinden ayrılır (seçim ve tanı listelerini sıralı tutmak için).

### 1.2 Yeni metin mezar taşlarının neresine girer

Kural: yeni metin, değiştirilen aralığın **sonundan önceki karakterin** hemen arkasına girer; o noktadaki mezar
taşlarından önce. Yani:

- değiştirme ("foo" → "bar"): "bar", "foo"nun mezar taşının hemen arkasına;
- düz ekleme: imlecin solundaki görünür karakterin hemen arkasına.

Sebep, ajan değişikliğini reddetme: ajan "foo"yu "bar" yapmış, kullanıcı "bar"ın önüne ya da arkasına yazmışsa,
ret sonrası kullanıcının metni yine "foo"nun aynı yanında kalır (`a_replacement_sits_right_after_what_it_replaced`).
Tek kural iki tarafı birden doğru vermez; bu kural ikisini de verir.

## 2. Tasarım kararları

### 2.1 Sıra anahtarı (`OrderKey`)

Çapayı çözmek için "X işleminin n. baytı şimdi hangi fragmentte" sorusuna, sonra "o fragmentten önce kaç görünür bayt
var" sorusuna yanıt gerekir. İkincisi için fragmentin ağaçta aranabilir, hiç değişmeyen bir adı olmalı. Bu ad sıra
anahtarıdır: `u64` basamaklardan oluşan, sözlük sırasıyla karşılaştırılan bir dizi; belge sırası = anahtar sırası.
İki anahtarın arasına her zaman yenisi sığar, komşular yeniden numaralanmaz.

- Yeni anahtar bir komşusundan sabit bir adım uzağa konur; aralık dar ise ortaya. Hangi komşu: ileri doğru yazarken
  soldaki, hep aynı noktanın önüne eklerken sağdaki. Böylece iki yöndeki yazı da basamak eklemez.
- Anahtar yalnız "en yeni iki eklemenin arasına" sürekli eklenince uzar (24 eklemede bir basamak). Anahtarlar tamponun
  dışına çıkmadığı için (çapa ve işlem anahtar taşımaz) tampon hepsini istediği an yeniden numaralayabilir; bir anahtar
  8 basamağı geçince yapar. Ölçüm (`order_keys_stay_short`, 5.000 ekleme):

| Örüntü | En uzun anahtar | Ortalama | Yeniden numaralama |
|---|---:|---:|---:|
| sona yazma | 1 basamak | 1,00 | 0 |
| başa yazma | 2 | 1,99 | 0 |
| ilk bayttan sonra yazma | 2 | 1,99 | 0 |
| taban metnin ortasında yazma | 1 | 1,00 | 0 |
| hep en yeni iki karakterin arasına | 8 | 1,11 | 24 |

Ölçüm senaryosundaki 100.000 işlemlik karışık geçmişte ortalama 1,79, en uzun 4 basamak, yeniden numaralama yok.

### 2.2 Çapa çözme

Tek çapa (`resolve`):

1. **Taban metne bağlı çapa: tek arama.** Bir işlemin parçaları belgede kendi aralarında sıralı kalır. Özet, taban
   metin için "bu alt ağaç taban metnin kaçıncı baytına kadar varıyor" bilgisini taşır; taban çapası fragment ağacında
   doğrudan aranır, dizine bakılmaz. Taban parçaları dizinde de yoktur. Açılmış bir dosyadaki çapaların çoğu taban
   metne bağlıdır (ölçüm senaryosunda %85–99).
2. **Öteki çapalar: iki arama.** Dizin (işlem, bitiş) → sıra anahtarı; sonra fragment ağacında anahtarla arama.

Çok çapa (`resolve_many`), çapa sayısına ve sırasına göre:

3. **Belge sırasında ve yoğun** (16 fragmente en az bir çapa; sıra, 8 örnekle yoklanır): fragmentler bir kez baştan
   sona gezilir, her fragment sıradaki çapayla karşılaştırılır. O(fragment + çapa), arama ve dizin yok.
4. **Başka sırada ve yoğun** (4 fragmente en az bir çapa): çapalar sıralanır; taban dışındakilerin anahtarı dizinin
   tek yürüyüşünde bulunur, anahtara göre sıralanır; sonra tek fragment yürüyüşü.
5. **Seyrek ya da bulunamayan çapa:** 1. ve 2. yoldaki aramalar (taban çapaları sıralı tek imleç geçişinde).

Eşikler `benches/anchors.rs` ölçümünden kondu. Üç yol da her sırada modele karşı ayrı ayrı sınanır.

### 2.3 İşlem günlüğü ve saat

`Operation::Edit { id, author, version, ranges, new_text }`. `ranges` **tam ofsettir** (`FullOffset`: görünür metin
ve mezar taşları birlikte), çünkü görünür ofset mezar taşlarının arasındaki yeri söylemez; tam ofset söyler ve işlem
başka kopyada aynı fragmentleri üretir. `version`, işlemin üstüne yapıldığı durumdur. `apply` yalnız sıradaki işlemi
kabul eder (sürüm tutmuyorsa `VersionMismatch`), saati `observe` ile ilerletir; kopyanın kendi sonraki işlemi
gördüklerinin hepsinden büyük kimlik alır.

### 2.4 Plandan sapmalar

| Plan (§2.2) | Burada | Neden |
|---|---|---|
| `start_transaction` / `end_transaction`, `undo*`, `apply_at`, `compact`, IME, `subscribe` | Yok | ED-S4-05/06 ve ED-M1-02'nin işi. `edit` yazarı doğrudan alır |
| `Operation::Undo` | Yok (`#[non_exhaustive]`) | ED-S4-05 |
| `SmallVec` alanlar | `Vec`, kendi küçük `Deletions` türü | Yeni bağımlılık eklememek için (kilit dosyası ortak) |
| `Version`: vektör saat | Son uygulanan `OpId` | Geçmiş tek çizgi; tür opak, sonra büyür |
| `resolve_many`: "tek geçiş, sıralı" | Girdi sırasında sonuç döner; sıralıysa tek yürüyüş | Çağıran sonucu çapalarıyla eşleştirebilsin |
| — | `full_offset`, `cmp_anchors`, `spans_in_range`, `author_at`, `try_resolve`, `stats`, `deleted_rope` | Sıralı çapa listesi, yazar gösterimi, ölçüm ve ED-S4-05 için |
| `Patch`: `compose`, `invert` | Yalnız `edits()` | ED-M1-02 |

## 3. Testler

Model (`tests.rs`, `Model`): yazılmış her karakter için bir girdisi olan düz bir `Vec` (silinenler dahil). Tamponla
ortak kodu yoktur, her soruyu `Vec`'i bir kez gezerek yanıtlar. Model çapayı, bağlandığı karakterin tekil kimliğini
hatırlayarak **izler**; "hâlâ aynı karakterin yanında" sözcüğü sözcüğüne denetlenir (karakter görünürse çapanın
dokunduğu karakter o karakter mi diye ayrıca bakılır).

Her denetimde karşılaştırılanlar: görünür metin; mezar taşlı metin; her fragmentin işlemi, işlem içi ofseti, yazarı,
görünürlüğü ve sileni; yazar aralıkları; her çapanın `resolve`, `resolve_many` (dört ayrı sırada), `full_offset` ve
`cmp_anchors` sonucu; tek yürüyüş yolunun belge sırasında her çapayı bulduğu; tamponun kendi değişmezleri.

| Test | Varsayılan | CI ve yerel (sürüm, ×20) | Ne |
|---|---:|---:|---|
| `anchors_follow_their_character_through_1000_edits` | 48 geçmiş | 960 | 1.000 adım (her adım en az bir işlem; yazı ve silme koşuları adım başına birkaç işlemdir), yol boyunca çapa; 50 işlemde bir ve sonda tam denetim; yolda alınan bir anlık görüntünün sonradan değişmediği; günlüğün başka kopyada yeniden oynatılması |
| `short_histories_are_checked_after_every_edit` | 1.500 | 30.000 | 0–12 karakterlik metin, 1–39 adım, her işlemden sonra tam denetim ve metnin her sınırında iki taraflı çapa gidiş-dönüşü |
| `between_is_strictly_between` | 256 | 256 | Sıra anahtarı: yeni anahtar iki komşunun kesin arasında, 0 ile bitmez |
| 29 birim test | — | — | Taraf kuralı, silinen metinde çapa ve çapa sırası, değiştirmenin yeri, `MIN`/`MAX`, çok aralıklı tek işlem, yazar aralıkları, `Point`/`Anchor` ile düzenleme, anlık görüntü yalıtımı, büyük silme, `apply` hataları, uç çapalar, tek yürüyüş yolu, anahtar uzunluğu ve yeniden numaralama, tür boyutları, saat, yazar tablosu |

Düzenleme üreteci: bir işlemde 1–4 aralık (değiştirme, silme, ekleme; bitişik aralıklar dahil), ileri yazı koşusu,
geri silme koşusu; dört yazar; ASCII, `\n`, 2/3/4 baytlık karakterler.

**Testler hata yakalıyor mu (elle mutasyon, 10 deneme; her biri kodu bozup testleri az sayıda durumla koşmak):**

| Bozma | Sonuç |
|---|---|
| Yeni metin mezar taşlarından sonra girsin | yakalandı (5 test) |
| `anchor_at` fragmentin başlangıcını unutsun | yakalandı (4) |
| Bölünen fragmentin ilk parçası dizine yazılmasın | yakalandı (2) |
| Silinen metin silinmiş rope'un sonuna eklensin | yakalandı (2) |
| `Left` çapayı bir sonraki fragment de kabul etsin | yakalandı (1) |
| Yeniden oynatma görünür ofsetle arasın | yakalandı (en az 1; küçültme uzadığı için koşu kesildi) |
| Dizin yürüyüşü tarafı (bias) yok saysın | yakalandı (2) |
| Sıralı yürüyüş anahtarları yalnız ilk basamağa göre sıralasın | yakalandı (2) |
| Dizin uzunluğu değiştirilen girdileri iki kez saysın | yakalandı (2) |
| Tek yürüyüş yalnız bir fragment geriye baksın | ilk denemede **yakalanmadı**; doğruluğu değil hızı etkiliyor (sonuç yine doğru, yalnız yavaş yola düşüyor). Davranışı sabitleyen test eklendi (`one_walk_tolerates_neighbours_listed_the_wrong_way_round`) |

**Yolda bulunanlar:**

- Sıra anahtarının ilk hâli (her yerde "soldan bir adım") hep aynı noktanın önüne eklemede ve "en yeni iki karakterin
  arası" örüntüsünde 5.000 eklemede 200 basamağa çıktı. Yakın komşu ipucu ve yeniden numaralama bunun üstüne eklendi.
- İlk ölçümde çapa başına iki arama vardı; 100.000 işlemlik geçmişte 10.000 çapa en hızlı turda bile ~1,7–2,1 ms
  (M5 sınıfı makinede). Taban metin için tek arama ve yürüyüş yolları bunun üstüne eklendi.
- Üç mutasyon denemesinin ilk koşusu geçersizdi: betikte kullandığım `timeout` komutu macOS'ta yok, komut hiç
  çalışmadan "yakalandı" yazdı. Fark edilince zaman sınırı başka yolla kondu ve denemeler yeniden koşuldu.

## 4. Ölçüm: 10.000 çapayı çözmek (`benches/anchors.rs`)

~4 MB kod benzeri dosya (76.166 satır). Rastgele ama editöre benzer geçmiş: %70 yazı koşusu (5–40 karakter, arada geri
silme), %15 1–200 baytlık silme, %10 ajan değiştirmesi (300 bayta kadar, 1 ya da 3 yerde), %5 1–5 KB yapıştırma.
İki çapa kümesi, 10.000'er çapa:

- **geçmiş boyunca**: düzenlerken atılır, yarısı rastgele yere, yarısı son düzenlemenin yakınına (çoğu taban metne bağlı);
- **yalnız düzenlenen metin**: hepsi dosya açıldıktan sonra eklenen metne bağlı (en kötü durum: hiçbiri tek aramayla bulunmaz).

Her küme iki sırada çözülür: **belge sırası** (`cmp_anchors` ile sıralı; seçim, tanı ve hunk listeleri böyle tutulur)
ve **atılma sırası** (karışık). 201 tur; hücreler *en hızlı / ortanca / p95*, milisaniye.

Esas koşu: [51650845811](https://github.com/denizgolbas/faustian/actions/runs/51650845811), commit `ab02435`
(sürüm derlemesi, GitHub'ın barındırdığı koşucular; ham çıktı `logs/ci-51650845811-ab02435/`).

**Ubuntu 24.04, x86_64** (AMD EPYC 9V74 80-Core Processor; `linux x86_64, 4 threads available`), `logs/ci-51650845811-ab02435/bench-ubuntu-24.04.md`:

| işlem | fragment (mezar taşı) | tuş: ortanca / p95 µs | çapalar | tabanda | `resolve_many`, belge sırası | `resolve_many`, karışık sıra | 10.000 × `resolve` |
|---:|---:|---:|---|---:|---:|---:|---:|
| 2000 | 2002 (0) | 19.1 / 24.5 | geçmiş boyunca | 99% | 0.05 / 0.05 / 0.06 | 0.29 / 0.31 / 0.37 | 0.23 / 0.24 / 0.27 |
| | | | yalnız düzenlenen metin | 0% | 0.07 / 0.07 / 0.08 | 0.82 / 0.86 / 0.88 | 1.96 / 1.98 / 2.03 |
| 3000 | 3005 (100) | 21.7 / 30.0 | geçmiş boyunca | 98% | 0.07 / 0.07 / 0.09 | 0.30 / 0.32 / 0.38 | 0.63 / 0.65 / 0.66 |
| | | | yalnız düzenlenen metin | 0% | 0.08 / 0.08 / 0.11 | 1.35 / 1.39 / 1.43 | 2.23 / 2.25 / 2.30 |
| 12000 | 12018 (1075) | 24.9 / 30.4 | geçmiş boyunca | 97% | 0.13 / 0.13 / 0.17 | 0.46 / 0.49 / 0.54 | 0.90 / 0.92 / 1.03 |
| | | | yalnız düzenlenen metin | 0% | 0.17 / 0.19 / 0.23 | 1.60 / 1.62 / 2.16 | 3.10 / 3.12 / 3.19 |
| 102000 | 102176 (12586) | 29.6 / 34.7 | geçmiş boyunca | 85% | 1.51 / 1.73 / 1.94 | 2.10 / 2.16 / 2.22 | 2.44 / 2.49 / 2.60 |
| | | | yalnız düzenlenen metin | 0% | 1.57 / 1.74 / 1.93 | 5.42 / 6.04 / 6.67 | 5.98 / 6.60 / 7.38 |

**Windows 2025, x86_64** (AMD EPYC 7763 64-Core Processor; `windows x86_64, 4 threads available`), `logs/ci-51650845811-ab02435/bench-windows-2025.md`:

| işlem | fragment (mezar taşı) | tuş: ortanca / p95 µs | çapalar | tabanda | `resolve_many`, belge sırası | `resolve_many`, karışık sıra | 10.000 × `resolve` |
|---:|---:|---:|---|---:|---:|---:|---:|
| 2000 | 2002 (0) | 19.5 / 23.8 | geçmiş boyunca | 99% | 0.05 / 0.05 / 0.06 | 0.45 / 0.49 / 0.53 | 0.23 / 0.23 / 0.27 |
| | | | yalnız düzenlenen metin | 0% | 0.08 / 0.08 / 0.09 | 0.60 / 0.61 / 0.72 | 1.89 / 1.93 / 2.00 |
| 3000 | 3005 (100) | 22.0 / 27.9 | geçmiş boyunca | 98% | 0.09 / 0.10 / 0.12 | 0.42 / 0.44 / 0.49 | 0.58 / 0.59 / 0.62 |
| | | | yalnız düzenlenen metin | 0% | 0.10 / 0.10 / 0.13 | 1.26 / 1.32 / 1.42 | 2.23 / 2.26 / 2.35 |
| 12000 | 12018 (1075) | 26.9 / 39.4 | geçmiş boyunca | 97% | 0.18 / 0.18 / 0.21 | 0.55 / 0.61 / 0.65 | 0.89 / 0.92 / 0.98 |
| | | | yalnız düzenlenen metin | 0% | 0.22 / 0.23 / 0.27 | 1.24 / 1.29 / 1.51 | 2.93 / 3.01 / 3.19 |
| 102000 | 102176 (12586) | 30.7 / 37.4 | geçmiş boyunca | 85% | 1.33 / 1.57 / 1.99 | 1.82 / 1.96 / 2.28 | 2.27 / 2.36 / 2.48 |
| | | | yalnız düzenlenen metin | 0% | 1.41 / 1.69 / 2.15 | 4.54 / 5.33 / 6.12 | 5.15 / 6.16 / 7.01 |

**macOS 15, arm64 (M1 sınıfı koşucu): sonuç yok.** `macos-15` işleri hiçbir koşuda başlamadı (depoda 113 koşu
kuyruktaydı). Koşu 1'in macOS işi, rapor commit'i yeni bir koşu başlatınca iş akışının eş zamanlılık kuralıyla iptal
oldu (yol filtresi pull request'in bütün farkına bakıyor, yalnız son commit'e değil; bunu yanlış varsaymıştım).
Koşu 2'nin macOS işi bu satır yazılırken kuyruktaydı; biterse sayılar o koşunun iş özetinde ve `kod-text-macos-15`
ekinde olur. Bu raporu düzelten commit `[skip ci]` ile atıldı ki kuyruktaki iş yeniden iptal olmasın.

### Okuma

Aynı kod iki kez ölçüldü: koşu 1 = [51650845811](https://github.com/denizgolbas/faustian/actions/runs/51650845811)
(commit `ab02435`, yukarıdaki tablolar), koşu 2 = [51653552437](https://github.com/denizgolbas/faustian/actions/runs/51653552437)
(commit `a742134`: yalnız rapor eklendi, kod aynı; `logs/ci-51653552437-a742134/`). Dört koşucu, dört ayrı işlemci:

| Durum (ortanca, ms) | Ubuntu, EPYC 9V74 (koşu 1) | Windows, EPYC 7763 (koşu 1) | Ubuntu, Xeon 6975P-C (koşu 2) | Windows, EPYC 9V45 (koşu 2) | Bütçe (2 ms) |
|---|---:|---:|---:|---:|---|
| Belge sırası, 12.000 işleme kadar (iki çapa kümesi) | ≤ 0,19 | ≤ 0,23 | ≤ 0,19 | ≤ 0,11 | içinde, 8 kattan fazla pay |
| Belge sırası, 102.000 işlem | 1,74 | 1,69 | 1,27 | 0,89 | içinde |
| Karışık sıra, geçmiş boyunca atılan çapalar, 12.000 işleme kadar | ≤ 0,49 | ≤ 0,61 | ≤ 0,40 | ≤ 0,29 | içinde |
| Karışık sıra, geçmiş boyunca, 102.000 işlem | 2,16 | 1,96 | 1,87 | 1,17 | sınırda (bir koşucuda üstünde) |
| Karışık sıra, yalnız düzenlenen metin, 12.000 işleme kadar | ≤ 1,62 | ≤ 1,32 | ≤ 1,26 | ≤ 0,85 | içinde |
| Karışık sıra, yalnız düzenlenen metin, 102.000 işlem | 6,04 | 5,33 | 4,16 | 3,56 | **üstünde (1,8–3 kat)** |

- **Belge sırasındaki çapalar her senaryoda bütçenin içinde.** Planın kendi tarifi de bu ("anchors resolved in one
  sorted pass", §5.1). 12.000 işleme kadar maliyet neredeyse yok (≤ 0,23 ms); 102.000 işlemde (0,9–1,7 ms)
  süreyi fragment sayısı belirliyor (102.176 fragmentin hepsi bir kez geziliyor).
- **Karışık sırada bütçe yalnız en uzun geçmişte aşılıyor.** En kötü köşe (her çapa sonradan yazılmış metinde, 102.000
  işlem) 3,6–6,0 ms. Orada her çapa iki ağaç araması yapıyor; yürüyüş yolları sıralama maliyeti yüzünden kazandırmıyor.
- **Tek tek `resolve`** (son sütun, Ubuntu): çoğu taban metne bağlı kümede çapa başına ~25–250 ns, hepsi sonradan
  yazılmış metne bağlı kümede ~200–660 ns (fragment sayısıyla artıyor).
- **Tuş başına düzenleme** (tek karakter ekleme; iki rope, fragment ağacı, dizin ve günlük birlikte): ortanca 13–31 µs,
  p95 16–39 µs (iki koşu). §5.1 bu aşamaya ("Buffer edit + selection refresh") 100 µs ayırıyor.
- **Koşucular arası oynama büyük; sayılar ±%30 okunmalı.** Aynı kod, iki koşu: belge sırası 102.000 işlemde
  0,89–1,74 ms; tuş ortancası 13–31 µs. Aynı işlemci modelinde bile oynuyor: bir önceki commit'in koşusunda
  ([51646551039](https://github.com/denizgolbas/faustian/actions/runs/51646551039), `logs/ci-51646551039-20f8539/`)
  Ubuntu koşucusu yine EPYC 9V74 idi, ama değişmeyen kod yollarında sayılar %25–30 daha düşüktü (belge sırası
  102.000 işlemde 1,19 ms; koşu 1'de 1,74).
- **Karışık sıra için yürüyüş yolunun kazancı küçük.** Önceki koşuda o yol yoktu: "yalnız düzenlenen metin" 2.000 /
  3.000 / 12.000 işlemde 1,44 / 1,62 / 2,10 ms idi, şimdi 0,86 / 1,39 / 1,62 ms (Ubuntu). Ham oran 1,2–1,7 kat;
  koşucu bu kez ~1,3 kat yavaş olduğundan gerçek kazanç biraz daha fazla. 102.000 işlemde eşik gereği kullanılmıyor.
- **R-mac için tahmin, ölçüm değil:** bu x86 koşucuların tek çekirdek hızı M1'e yakın sınıftadır. Buna göre R-mac'te
  belge sırası bütçede kalır, 100.000 işlemlik geçmişte payı dardır; karışık sıra o geçmişte aşar. Bunu R-mac'te ölçmek gerekir.

### Yerel ölçüm

`logs/local-bench.md` (commit `ab02435`): geliştirme makinesi (M5 sınıfı, macOS arm64), ölçüm sırasında yük ortalaması
31–37 (başka ajanlar çalışıyordu). Ortanca ve p95 bu yüzden kullanılmaz; yalnız "en hızlı tur" bir alt sınır verir:
belge sırası 0,02–0,09 ms (12.000 işleme kadar) ve ~1,1 ms (102.000 işlem); karışık sıra 0,16–0,56 ms ve 1,0–4,5 ms.
`logs/local-proptest-release.txt`: aynı makinede 20× sayılarla 32 test yeşil, 179 sn.

## 5. Sınırlar ve sonraki işlere notlar

- **R-mac ölçümü yok, macOS CI sonucu da yok.** `macos-15` koşucusu M1 sınıfıdır ama sanal ve paylaşımlıdır;
  sonuç verseydi de R-mac'in (MacBook Air M1, 8 GB) yerine geçmezdi. Ölçüt R-mac gelince aynı komutla ölçülmeli.
  `macos-15` derleme ve test işleri de kuyrukta kaldı: macOS'ta derlenip testlerin geçtiği yalnız yerelde görüldü.
- **Fragment sayısı işlem sayısıyla büyür** (tuş başına bir fragment; mezar taşları hiç atılmaz). Maliyeti belirleyen
  budur. `compact` (ED-M1) mezar taşlarını atar ama ayrı tuşlardan gelen görünür fragmentleri birleştirmez. Uzun
  oturumlarda karışık sıralı çözme bütçeyi aşar; çare çapaları sıralı tutmak (`cmp_anchors` bunun için var) ya da
  kayıtta tamponu yeni taban metne indirmek (çapaların yeniden atılmasını ister, tasarım işi).
- **Bellek (hesap, ölçüm değil):** fragment 72 bayt, özeti 48 bayt; yaprakta ikisi birlikte durur, yani fragment
  başına ~120 bayt ve ağacın iç düğümleri. Taban metin dışındaki her fragment için dizinde ~52 bayt daha. 100.000
  işlemlik geçmişte (102.176 fragment) bu ~15–18 MB eder; 4 MB'lık dosyanın kendisinden büyük.
- **Tek çizgi geçmiş.** `apply` eşzamanlı işlemleri birleştirmez. Uygulamada tek yazar var (§1 "single-writer").
- **ED-S4-05 (geri alma) için:** `Fragment.deletions` birden çok sileni tutar, `visible` ayrı alandır; görünürlük
  değişince metnin iki rope arasında taşınması gerekir (`Pass::bury` silme yönünü yapar, tersi yazılacak). Bir işlemin
  eklediği fragmentler dizinden bulunur ((işlem, 0)'dan başlayan girdiler); bir işlemin **sildiği** fragmentler için
  dizin yok, eklenmesi gerekir. Silme yalnız o anda görünür metne işlenir (zaten silinmiş metnin üstünden geçen bir
  silme o mezar taşına yazılmaz); "silmeyi geri al" anlamı buna göre kurulmalı.
- **ED-S4-07 (çoklu imleç) için:** çok aralıklı `edit` tek işlem ve tek fragment geçişidir, ama görünür rope'a aralık
  başına bir `Rope::replace` yapar. 100 imleçte bu ~100 × rope düzenlemesi demek; `kod_rope`'a toplu düzenleme
  gerekebilir (ölçülmedi, ED-S4-07 ölçer).
- **`anchor_at` çözmeden pahalı** (10.000 çapa atmak tablodaki son sütun): önce rope'ta karakter sınırına kırpıyor,
  sonra fragment arıyor. Kabul ölçütünde yok; gerekirse kırpma atlanabilir.
- `spikes/s4/README.md`'deki "kod_rope, kod_text… şimdilik boş kabuk" cümlesi eskidi. Ortak dosya olduğu için
  dokunmadım (zw4cd2 aynı dosyada çalışıyor olabilir).
- `v3` dalında `.github/workflows/s8-claim-test.yml` her push'ta "failure" veriyor (iş akışı dosyası hatası gibi
  görünüyor); bu işle ilgisi yok, başka maddenin dosyası.

## 6. Kaynaklar ve lisans

Kopyalanan kod yok. Zed'in GPL'li `text` ve `rope` paketleri **açılmadı**, onlardan kod alınmadı.

| Fikir | Kaynak | Lisans / durum |
|---|---|---|
| Fragment, mezar taşı, (ekleme kimliği, ofset) çapa, Lamport saati, sürüm | Planın §2.2'si; onun dayandığı Zed blog yazıları ("Rope & SumTree", "How CRDTs make multiplayer text editing part of Zed's DNA") ve genel CRDT yazını (RGA: Roh ve ark. 2011) | Yayımlanmış fikirler; kod yok |
| Görünür ve silinmiş metni iki rope'ta tutmak | Planın "görünür rope fragmentlerle birlikte tutulur" cümlesinden çıkarıldı. Zed'in de benzer bir düzen kullandığını biliyorum (genel bilgi); koduna bakılmadı | Fikir; kod yok |
| Yoğun sıra anahtarı | Logoot (Weiss, Urso, Molli 2009), LSEQ (Nédelec ve ark. 2013), "fractional indexing". Adım/yakın komşu kuralı ve yeniden numaralama bu iş için yazıldı | Yayımlanmış fikirler; kod yok |
| "Yeni metin soldaki karakterin arkasına" kuralı | RGA'nın "sol kökene ekle" kuralı | Yayımlanmış fikir |
| `SumTree`, imleç, `find`, `KeyedItem::edit` | İçe alınmış `gpui_sum_tree` 0.3.0, değiştirilmeden, `kod_sum_tree` üzerinden | Apache-2.0 (`crates/kod_sum_tree/NOTICE`) |
| `Rope` | `kod_rope` (6gk242, bu depo) | MIT |

## 7. Yeniden üretme

```sh
cd spikes/s4
cargo test -p kod_text                                   # 32 test, varsayılan sayılar (~1 dk, debug)
KOD_TEXT_CASES_X=20 cargo test --release -p kod_text     # CI'daki sayılar
cargo test -p kod_text order_keys_stay_short -- --nocapture
cargo bench -p kod_text --bench anchors                  # §4'teki tablo
KOD_TEXT_BENCH_EDITS=0,1000 cargo bench -p kod_text --bench anchors
```

CI: `.github/workflows/s4-kod-text.yml` (sürüm proptest'leri ve ölçüm, üç işletim sistemi; çıktılar iş özeti ve
`kod-text-<os>` eki olarak). Derleme, debug testler, fmt, clippy `-D warnings`, cargo-deny ve "çekirdekte GPUI yok"
denetimi ortak `s4-kod.yml`'de koşar. Bu raporun dayandığı günlükler: `logs/`.
