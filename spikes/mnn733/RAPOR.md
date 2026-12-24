# mnn733 · Deneme S4-b · seçmeli geri alma, `apply_at`, defter yeniden oynatma, fuzz

Tasarım: plan/04-editor-core-deep.md §2.2, §3.3–3.6. Kod: `spikes/s4/crates/kod_text` (vpqs1k'nin `kod_text`'i üstüne)
ve `spikes/s4/fuzz`. İki PR hâlinde teslim edilir; bu dosya ikisini de kapsar.

| PR | Alt işler | Durum |
|---|---|---|
| 1/2 | ED-S4-05 (transaction, seçmeli geri alma, `RejectMode`), ED-S4-10 (model testi, fuzz hedefi), vpqs1k incelemesinden taşınan bulgular | bu rapor |
| 2/2 | ED-S4-06 (`apply_at`), ED-S4-12 (defter yeniden oynatma) | henüz yok; bölümleri ikinci PR'da eklenecek |

## Kabul

| Ölçüt | Sonuç |
|---|---|
| ED-S4-05: proptest: A yazarının işlemlerini geri almak B'nin eklediği metni hiç değiştirmez; geri al + yinele aynı metni verir. K3, K4, K5 birim testleri Refuse/Cascade/KeepLater ile beklenen baytları verir | **Karşılandı.** Özellik başına 10.000 durum, sürüm derlemesi: CI'da Ubuntu ve Windows'ta, yerelde macOS arm64'te yeşil. macOS CI'da hiç koşmadı (§6) |
| ED-S4-10: 10 T-0.3 karşılandı (model testi + bir fuzz hedefi var). 10 dakikalık fuzz koşusunda çökme yok. Corpus depoda, PR hattı 60 sn koşar | **Bu maddeye düşen kısmı karşılandı; kutu işaretlenmedi.** T-0.3'ün "04 §8 listesinin sayıları" yarısı ED-S4-11'in (jb9f44) işi ve yok. Model testi ve hedef var. 10 dakika iki yerde koşuldu, ikisinde de çökme yok: CI Ubuntu (son baş `6b90d72`'de 51.973 koşu) ve yerel macOS arm64 (445.559 koşu). Corpus depoda (88 girdi). PR hattı her push/PR'da 60 sn koşuyor (§6) |
| ED-S4-06, ED-S4-12 | İkinci PR |

T-0.3'ün ikinci yarısı ("04 §8 listesinin sayıları") bu maddenin işi değil: ED-S4-11 (jb9f44).

## 1. Ne yapıldı (PR 1)

### 1.1 Görünürlük sayacı

Her düzenlemenin bir **geri alma sayacı** var; tek sayı "geri alınmış" demek. Bir metin parçası şu iki koşul
birlikte tutarsa görünür:

- onu ekleyen düzenleme yürürlükte (sayacı çift), ve
- onu silen her düzenleme geri alınmış (sayacı tek).

Geri alma hiçbir şeyi tampondan çıkarmaz; yalnız sayaçları değiştirir ve etkilenen parçaları görünür metinle mezar
taşı metni arasında taşır. Bu yüzden herhangi bir düzenleme, başkaları araya ne yazmış olursa olsun, istenen sırada
geri alınıp yinelenebilir. Ajanın hunk'ını reddetmek ajanın yazdığını gizler ve sildiğini geri getirir; kullanıcının
o hunk'ın içine yazdığı ayrı bir düzenlemedir, yerinde kalır.

Geri alma günlükte ayrı bir kayıttır: `Operation::Undo { id, author, version, counts }`. `counts`, her hedef
düzenlemenin **yeni** sayacıdır. Günlüğü baştan oynatan ikinci tampon aynı metne, aynı mezar taşlarına ve aynı geri
alma durumuna varır (her özellik testinin sonunda denetlenir).

Maliyet: yalnız geri alınan düzenlemelerin parçaları gezilir. Eklediği parçalar ekleme dizininden, sildiği parçalar
düzenleme anında kaydedilen "(ekleme, bayt aralığı)" listesinden bulunur; ağacın geri kalanı alt ağaç olarak taşınır.
k parça için O(k · log n). **Süre ölçülmedi** (kabul ölçütünde yok; ölçüm takımı ED-S4-11).

### 1.2 Transaction ve kullanıcının geri alması

| API | Ne |
|---|---|
| `start_transaction(author, cause) -> TransactionId`, `end_transaction() -> Option<TransactionId>` | Arada yapılan `edit`'ler tek adımdır. İç içe çağrılabilir; iç çağrı dıştakine katılır. Düzenlemesi olmayan transaction düşer |
| transaction dışındaki `edit` | Kendi tek işlemlik transaction'ıdır. Yani 100 imleçli tek `edit` = tek işlem = tek geri alma adımı (`a_keystroke_with_100_cursors_is_one_undo_step`) |
| `undo()`, `redo()` | Cmd-Z: yalnız `Author::User` transaction'ları. Ajan, disk, LSP işlemlerine dokunmaz (K14). Ajan sonradan kullanıcının metninin içine yazmış olsa da ilerler (K15). Yeni kullanıcı düzenlemesi yineleme listesini boşaltır |
| `undo_transaction(by, tx, mode)`, `undo_ops(by, ops, mode)` | İnceleme: değişiklik setini ya da tek hunk'ı reddet |
| `redo_ops(by, ops)` | Reddi geri al |
| `transaction(id)`, `transaction_of(op)`, `author_of(op)`, `open_transaction()`, `is_undone(op)`, `undo_count(op)` | Sorgular |

`TransactionId`, transaction'ın **ilk işleminin kimliğidir**. `start_transaction` onu işlem yapılmadan önce verir
(saatin bir sonraki değeri); saat transaction için ayrıca ilerlemez, böylece işlem kimlikleri boşluksuz kalır (§1.4'teki
`apply` denetimi buna dayanır). Açık transaction varken `apply`, `undo*`, `redo*` hata döner.

300 ms gruplama burada yok (ED-M1-03).

### 1.3 Bağımlılık kuralı ve `RejectMode`

Sonraki bir düzenleme L, A'ya **bağımlıdır** eğer A'nın eklediği metni sildiyse ya da A'nın eklediği metnin iki baytı
arasına metin koyduysa. İkincisi L'nin metninin şimdi durduğu yere bakılarak söylenir: A'nın tek parça eklediği metnin
iki parçası arasında duran her şey oraya A'dan sonra, A'nın üstüne gelmiştir.

- Bağımlı `Author::User` ise hiçbir kipte engel olmaz: kullanıcının yazdığı kalır, sildiği zaten giden metindir (K3, K4).
- Bağımlı başka biriyse (başka ajan, disk, LSP…) ve yürürlükteyse `RejectMode` karar verir:

| Kip | Davranış |
|---|---|
| `Refuse` (varsayılan) | Hiçbir şey değişmez; `UndoError::Conflict { dependants }` bağımlıları yazarlarıyla sayar |
| `Cascade` | Bağımlılar da, onların bağımlıları da geri alınır; `UndoReport::cascaded` listeler. Hepsi tek günlük kaydı |
| `KeepLater` | Bağımlıya dokunulmaz. Bağımlısı olan düzenleme, **kendi metninden görünen bir şey kaldıysa** geri alınır (kalan metni gider, sildiği geri gelir). Metninin tamamı gitmişse (sonraki düzenleme hepsini değiştirmişse) olduğu gibi bırakılır ve `UndoReport::kept` içinde bildirilir |

K5'te (B ajanı, A'nın az önce yazdığı satırları yeniden yazar) beklenen baytlar, testlerdeki hâliyle:

| İstek | Sonuç |
|---|---|
| A'yı reddet, `Refuse` | Hata, bağımlı: B. Metin değişmez |
| B'yi reddet, sonra A'yı reddet | Önce A'nın satırları geri gelir, sonra özgün metin |
| A'yı reddet, `Cascade` | Özgün metin; `undone = [A]`, `cascaded = [B]` |
| A'yı reddet, `KeepLater`, B hepsini yeniden yazmış | Metin değişmez (B'nin satırı kalır), `kept = [A]`, günlüğe kayıt düşmez |
| A'yı reddet, `KeepLater`, B yalnız ikinci satırı yeniden yazmış | A'nın kalan satırı gider, A'nın değiştirdiği özgün satır geri gelir, B'nin satırı kalır |

**İki yorum, karara bağlandı** (plan §3.4 bunları tek cümleyle söylüyor; koordinatör kararı plan/13, "seçmeli geri
almada iki anlam seçimi", `6af3bbf`; deneme için geçerli, üretim maddesi başlarken yeniden bakılır):

1. `KeepLater`'da tamamen yeniden yazılmış düzenleme geri **alınmaz**, `kept` ile bildirilir. Sayaç modelinde bir
   düzenleme ya tümüyle geri alınır ya hiç; A geri alınsaydı A'nın sildiği özgün satırlar B'nin satırlarının yanına
   geri gelirdi. Planın `RejectMode` yorumu da "yalnız metni hâlâ görünen işlemleri geri al" diyor. Bedeli: A
   "reddedildi" sayılsa da tamponda yürürlükte kalır; B sonradan reddedilirse A'nın metni geri gelir ve inceleme
   deposunun (ED-M1-34) o anda A'yı da geri alması gerekir.
2. "İçine eklenmiş" metin, eklendiği andaki komşusuna göre değil şimdiki yerine göre sayılır. Kullanıcı A'nın
   hunk'ının içine yazmış, C ajanı da kullanıcının o metninin içine yazmışsa C, A'nın bağımlısıdır. Bu, planın
   sözünden ("A'nın eklediği bir fragmentin içine") geniştir.

**Bilinen sınırlar** (aynı karar ve #146 incelemesi):

- **Kısmi yeniden yazımda özgün satır geri gelir.** `KeepLater` ile A geri alınınca A'nın sildiği metnin *tamamı*
  döner; B yalnız bir satırı yeniden yazmışsa özgün satır B'nin satırının yanında yeniden belirir
  (`k5_keep_later_takes_what_is_left_of_a_partly_rewritten_hunk` bunu sabitler). Tam yeniden yazımda kaçınılan "iki
  hâl yan yana" durumunun küçüğüdür; inceleme arayüzü böyle hunk'ları göstermelidir.
- **`Cascade` C ajanının düzenlemesini de geri alabilir.** 2. yorum yüzünden, A reddedilince yalnız kullanıcının
  metninin içine yazmış (A'nın fragmentlerine hiç dokunmamış) C'nin düzenlemesi de zincire girer. `Refuse`'da etkisi
  yalnız fazladan bir sorudur. Bu yüzden `Cascade` hiçbir yerde varsayılan olmamalı; geri alınanlar her zaman
  `UndoReport::cascaded` içindedir.
- **Modellenmeyen:** plandaki "başka bir ajan ya da hâlâ Bekleyen başka bir değişiklik seti" ayrımı `kod_text`'te
  yok. Kullanıcı olmayan her yazar engeller (`Disk`, `Lsp` ve hunk'ı çoktan kabul edilmiş ajan dahil); kendi metni
  sonradan silinmiş ama yürürlükteki düzenleme de bağımlı sayılır. Hunk durumuna göre süzmek inceleme katmanının işi.

### 1.4 vpqs1k incelemesinden taşınan bulgular

| Bulgu | Yapılan |
|---|---|
| Karakter ortasına düşen tam-ofset aralığı `kod_rope` içinde panik yapar | `apply` her aralık ucunu denetler: `ApplyError::NotCharBoundary`. Silinmiş metnin içindeki uçlar dahil |
| `lamport = u32::MAX` taşıyan işlem kabul edilir, sonraki her yerel `edit` panik yapar | `apply` kimliğin **sıradaki** olmasını ister (lamport = sürüm + 1): `ApplyError::IdGap`. Günlük tek çizgi olduğu için dürüst bir günlükte kimlikler boşluksuzdur; tek bir sahte kimlik saati tüketemez |
| Yalnız silinmiş metni kapsayan boş metinli aralık kabul edilip sürümü artırır | `ApplyError::Empty`: yeni metin yoksa ve aralıklarda görünür bayt yoksa reddedilir |
| `Anchor` tampon kimliği taşımıyor | **Belgeler düzeltildi, etiket eklenmedi.** Etiket, yeniden oynatılan kopyada çapaların çözülmesini bozardı (testler ve ED-S4-12 buna dayanıyor: kopyanın `BufferId`'si başka). `Anchor`, `resolve`, `try_resolve`, `resolve_many` belgeleri artık şunu açıkça söylüyor: çapa hangi tampona ait olduğunu bilmez; yabancı tamponda yalnız o tamponda karşılık gelen metin yoksa yakalanır; dışarıdan gelen çapa için `try_resolve` kullanılır |
| `resolve_many` yedek yolu sondan taşan taban çapasında panik yapar | Davranış değişmedi; belgelendi ("`resolve` hangi çapada panik yaparsa orada") ve test sabitledi (`try_resolve_is_the_safe_way_for_anchors_from_outside`: `try_resolve` `None`, `resolve_many` panik) |
| Hız notu (10.000 çapa, karışık sıra, 102.000 işlem) | Dokunulmadı; `compact` gelene kadar bilinen sınır |

`apply` ayrıca şunları reddeder: 4 GiB'ı aşan metin (`TooLarge`), bu tamponun düzenlemesi olmayan bir hedefi geri alan,
hedefi iki kez ya da sırasız sayan, sayacı "şimdiki + 1" olmayan `Undo` (`BadUndo`), açık transaction (`TransactionOpen`).
Reddedilen işlem tamponu değiştirmez.

### 1.5 Var olan açık tiplere dokunuşlar

- `Operation`: yeni `Undo` varyantı (enum zaten `#[non_exhaustive]` idi).
- `ApplyError`: yeni varyantlar ve `#[non_exhaustive]`.
- `Buffer::apply`: yukarıdaki ek denetimler.
- Değişmeyenler: `Buffer::edit`, `Applied`, `Patch`, `Edit`, `Anchor`, `Version`, `BufferSnapshot`'ın var olan
  yöntemlerinin imzaları, `kod_rope`'un tamamı.

Plandan sapmalar: `undo_ops`/`undo_transaction`/`redo_ops` ilk parametre olarak isteyen yazarı alır (`by`; günlükteki
`Undo` kaydına yazılır, `edit(author, …)` ile aynı biçim). Hata türü `UndoConflict` yerine `UndoError` (çakışma,
bilinmeyen işlem, bilinmeyen transaction, açık transaction). `redo_ops` ayrı bir `RedoReport` döner. `undo()`/`redo()`
transaction kimliğiyle birlikte `Patch` döner.

Yeni bağımlılık yok (`kod_text` için). Fuzz paketi ayrı çalışma alanıdır (§3).

## 2. Testler (ED-S4-05)

`undo_tests.rs`. Model (`Model`): yazılmış her karakter için bir girdisi olan düz bir `Vec` (kim ekledi, kimler sildi)
ve bir sayaç tablosu. "Ne görünür", "bu düzenlemenin üstünde ne duruyor", "bu geri alma ne yapmalı" sorularını `Vec`'i
gezerek yanıtlar; tamponla ortak kodu yok.

| Test | Varsayılan | Sürüm ×25 | Ne |
|---|---:|---:|---|
| `undoing_one_authors_ops_never_changes_text_inserted_by_another` | 400 | 10.000 | Dört yazarlı rastgele geçmiş; bir yazarın bütün düzenlemeleri birden geri alınır. Öteki yazarların görünür metni karakter karakter okunur: orada olan her şey aynı sırada hâlâ oradadır; geri gelen yalnız geri alınan düzenlemelerin sildiğidir. Parça parça da denetlenir (`assert_selective`) |
| `undo_then_redo_returns_the_same_text` | 400 | 10.000 | Rastgele düzenleme kümesi, üç kipten biri: geri al, sonra geri alınanların hepsini yinele. Metin, mezar taşlı metin ve her parça öncekiyle aynı. Ardından kullanıcının `undo()`'su sonuna kadar, sonra `redo()` aynı sayıda: yine aynı |
| `histories_with_undo_match_the_model` | 400 | 10.000 | Düzenleme, transaction, üç kipte seçmeli geri alma (tek tek, yazarın hepsi, bütün transaction), yineleme, kullanıcının geri al/yinele karışımı. Her adımdan sonra tampon modelle karşılaştırılır: metin, mezar taşları, her parçanın ekleyeni/silenleri/görünürlüğü, sayaçlar. Geri almanın ne yapacağını (kim geri alınır, kim zincirle gider, kim kalır, hangi çakışma) model ayrıca hesaplar ve raporla karşılaştırır. Sonda günlük ikinci tampona oynatılır |
| `the_random_histories_reach_every_outcome` | 200 sabit geçmiş | — | Üretecin zor durumlara vardığını sayar. Bir koşuda: 151 ret, 781 geri alma, 181 zincirleme, 62 "bırakıldı", 391 yineleme, 313 kullanıcı geri alması, 53 kullanıcı yinelemesi; her biri en az 20 olmalı |
| 23 birim test | — | — | K3, K4 (üç kipte), K5 (beş durum, §1.3 tablosu), K14, K15; içine ekleme bağımlılığı; zincirin geçişliliği; transaction; 100 imleç; inceleme ile kullanıcı geri almasının birlikte çalışması; argüman denetimi; anlık görüntünün kendi sayaçları; reddedilen metindeki çapa; büyük metnin taşınması; `apply`'ın dört ret testi; yabancı çapa |

**Testler hata yakalıyor mu (elle mutasyon, 16 deneme; her biri kodu bozup `undo_tests`'i 150 durumla koşmak):**
16'sı da yakalandı. **Günlüğün tamamı saklanmadı:** betiğin kayıtlı çıktısı (`logs/local-mutations-undo.txt`) 13
bozmayı gösterir; ilk hâli derlenmeyen üç bozmanın (aşağıda 1., 8. ve 16. satır) yeniden koşusunun çıktısı dosyaya
yazılmadı, o üç satır terminalden okunan sonuçtur. Bağımsız kanıt: #146 inceleyicisi kendi 7 mutasyonunu denedi,
7'si de yakalandı.

| Bozma | Yakalayan test sayısı |
|---|---:|
| Görünürlük kuralı geri alınmış silmeyi saymasın | 14 |
| Geri alma, düzenlemenin sildiğini geri getirmesin | 16 |
| İçine eklenen metin bağımlı sayılmasın | 3 |
| Silme bağımlı sayılmasın | 7 |
| `KeepLater` hiç bırakmasın | 3 |
| Zincir geçişli olmasın | 3 |
| Kullanıcının düzenlemeleri de engel olsun | 4 |
| Geri gelen metin eski ofsete yazılsın | 18 |
| `apply` karakter sınırına bakmasın | 2 (biri uydurma girdiler) |
| `apply` her sayacı kabul etsin | 1 |
| `apply` atlayan kimliği kabul etsin | 2 (biri uydurma girdiler) |
| `apply` mezar taşını değişiklik saysın | 1 |
| Cmd-Z herkesin son transaction'ını geri alsın | 2 |
| Yeni düzenleme yineleme listesini boşaltmasın | 3 |
| Geri alma sürümü ilerletmesin | 12 |
| Farklı eklemelerin silinen aralıkları birleştirilsin | 6 |

İlk üç denemede betik derleme hatası verdi (bozmanın kendisi derlenmiyordu); bozma yeniden yazılıp koşuldu.

## 3. Fuzz hedefi (ED-S4-10)

`spikes/s4/fuzz` ayrı bir çalışma alanıdır (`cargo-fuzz`, nightly ister); sabit araç zinciri onu hiç derlemez. Tek
hedef: `rope_edits`. Gövdesi `kod_text::fuzzing::run`'dır ve kütüphanenin içinde durur; böylece aynı işlev depodaki
corpus üstünde **kararlı Rust ile her işletim sisteminde** de koşar (`tests/fuzz_corpus.rs`), ayrıca makineden
bağımsız 3.000 uydurma girdiyle.

Girdi bir komut listesi olarak okunur ve iki şeyi sürer:

- çıplak bir `Rope` ve aynı düzenlemeleri alan bir `String` (`replace`, `slice`, `append`, dönüşümler);
- bir `Buffer`: dört yazardan çok aralıklı düzenleme, transaction, üç kipte seçmeli geri alma, yineleme, kullanıcının
  geri al/yinele'si ve **girdiden uydurulan** `Edit`/`Undo` işlemlerinin diskten gelmiş gibi `apply`'a verilmesi
  (rastgele ofset, kimlik, yazar, sayaç).

Hiçbir şey panik yapmamalı. Her komuttan sonra tamponun metni düzenlemeler için `String`'in dediği, geri alma için
dönen yamanın dediği olmalı; tamponun değişmezleri tutmalı. Sonda günlük ikinci tampona oynatılır.

| Koşu | Nerede | Sonuç |
|---|---|---|
| 10 dakika (`-max_total_time=600 -max_len=512`) | Yerel, macOS arm64 (Apple M5), nightly 1.103.0 (2026-12-23), cargo-fuzz 0.13.2 | **Çökme yok.** 445.559 koşu, `fuzz/artifacts` boş. Ham çıktı: `logs/local-fuzz-10min.txt`. Koşu sırasında makinede başka derlemeler de vardı (ortalama 741 koşu/sn; boş makinedeki 90 saniyelik ön koşuda 3.595/sn) |
| 60 saniye, depodaki 88 girdilik corpus'tan (PR hattının yaptığı) | Yerel, aynı makine | **Çökme yok.** 16.465 koşu, 1.353 yeni girdi. `logs/local-fuzz-60s.txt` |
| 60 saniye ve 10 dakika, Ubuntu koşucusu | CI | §6 |

Corpus: 10 dakikalık koşunun 5.004 girdisi `cmin` ile 3.511'e indi; depoya o kadar dosya koymak yerine kenar
kapsamasına göre küme örtüsü alındı (`-set_cover_merge=1 -use_counters=0`): **88 girdi, 18.731 bayt**, aynı 6.769
kapsama özelliğini taşır. `fuzz/corpus/rope_edits/`; `.gitattributes` satır sonu çevirisini kapatır.

**Yanlış alarm, kayda geçsin:** 60 saniyelik yerel denemenin ilki 303 saniye sürdü ve libFuzzer "slow-unit" dosyası
yazdı (bir girdi 255 sn). Sebep kod değil: o sırada makine uyumuş (güç günlüğünde 20:34:02Z'de 258 saniyelik uyku
kaydı; libFuzzer duvar saatiyle ölçer). Aynı girdi kararlı sürüm derlemesinde 5 ms,
fuzz ikilisinde 0,5 sn sürüyor. Deneme `caffeinate -i` ile yinelendi; yukarıdaki satır o koşudur. 10 dakikalık koşu
(20:21:49–20:31:51Z) uykudan önce bitmişti; güç günlüğünde o aralıkta uyku kaydı yok.

Fuzz yolda bir hata **bulmadı**. (Bu, hedefin zayıf olduğu anlamına da gelebilirdi; §2'deki mutasyon tablosunda iki
bozmayı uydurma girdiler de yakalıyor, hedefin gövdesi yani gerçekten denetliyor.)

`libfuzzer-sys` lisansı "(MIT OR Apache-2.0) AND NCSA" (içinde LLVM'in libFuzzer'ı var). plan/13'teki karar: NCSA
yalnız `libfuzzer-sys` için ve yalnız fuzz çalışma alanında serbest. Buna göre:

- `fuzz/deny.toml`: S4'ün izin listesi + **paket bazında** tek istisna (`[[licenses.exceptions]] crate =
  "libfuzzer-sys"`). NCSA izin listesinde değil; başka bir paket NCSA getirirse denetim kırılır. İstisna satırı
  silinince `cargo deny` `libfuzzer-sys`'te "NCSA … not explicitly allowed" ile kırmızı (yerelde denendi).
- CI'daki fuzz işi önce `cargo deny --manifest-path fuzz/Cargo.toml --locked check licenses bans sources advisories`
  koşar.
- Kilit dosyası: `cargo-fuzz`'ın `--locked` seçeneği **yok**. Aynı güvence iki adımla sağlandı: koşudan önce
  `cargo fetch --locked` (kilit dosyası değişmek zorundaysa hata verir), koşudan sonra
  `git diff --exit-code fuzz/Cargo.lock` (derleme dosyaya dokunduysa hata verir).
- Nightly tarihli sürüme sabit: `nightly-2026-12-24`.

**Kilit denetimi ilk koşusunda bir şey yakaladı.** `39c2ab0` başındaki koşuda fuzz işi bu yeni adımda kırmızı oldu
("cannot update the lock file … because --locked was passed"). Dal kesildikten sonra `v3`'e giren #134, `kod_rope`'a
doğrudan `rayon` bağımlılığı eklemişti; PR'ın `v3` ile birleşiminde `fuzz/Cargo.lock` eskiydi. Ondan önceki bütün
fuzz koşuları (yerel ve CI) kilitsiz olduğu için bunu sessizce çözüyordu. `v3` dala birleştirildi ve kilit dosyası
yeniden üretildi (tek satır, `6b90d72`).

## 4. CI

`.github/workflows/s4-kod-undo.yml`: `v3`'e push ve pull request'te tetiklenir, eylemler SHA'ya sabit,
`permissions: contents: read`.

- `undo` (macOS, Ubuntu, Windows): geri alma testleri sürüm derlemesinde ×25; corpus ve 75.000 uydurma girdi kararlı Rust'ta.
- `fuzz` (Ubuntu): nightly yalnız bu işte (`nightly-2026-12-24`'e sabit). Önce fuzz çalışma alanının `cargo deny`'si
  ve kilit dosyası denetimi, sonra hedef: push/PR'da 60 sn; elle başlatılınca (`workflow_dispatch`, `seconds` girdisi,
  varsayılan 600) 10 dakika.

Derleme, hata ayıklama testleri, fmt, clippy ve cargo-deny ortak `s4-kod.yml`'de kalır; yeni testler orada da üç
işletim sisteminde koşar.

## 5. Bilinen sınırlar

- Transaction'lar günlükte yok: günlüğü oynatan tampon her düzenlemeyi kendi transaction'ı olarak görür; kullanıcının
  geri alma yığını oynatılan tamponda boştur.
- `Deletions::Many` her yeni silende yeniden ayrılır; "sil, geri al, başkası yine silsin" zincirleri uzarsa pahalılaşır.
- Geri alma sayaç tablosu anlık görüntüyle `Arc` üzerinden paylaşılır; canlı bir anlık görüntü varken yapılan ilk geri
  alma tabloyu kopyalar (geri alınmış düzenleme sayısı kadar).
- `compact` hâlâ yok: mezar taşları ve düzenleme kayıtları birikir.
- Geri almanın süresi ölçülmedi.

## 6. CI ve yerel koşular

Hepsi GitHub'ın ücretsiz barındırdığı koşucular; referans makine yok. PR koşuları başın `v3` ile birleşimini, elle
başlatılan koşular başın kendisini dener. Hangi sayı hangi koşudan, açıkça:

**Son baş `6b90d72`** (`v3` birleştirilmiş, fuzz lisans ve kilit denetimleriyle; inceleme bu başta kabul etti):

| Koşu | Ne | Ubuntu 24.04 (x86_64) | Windows 2025 (x86_64) | macOS 15 (arm64) |
|---|---|---|---|---|
| [51671134343](https://github.com/denizgolbas/faustian/actions/runs/51671134343) (`s4-kod-undo`, PR) | Geri alma testleri, sürüm, özellik başına 10.000 durum (27 test) | yeşil, 32,3 sn | yeşil, 30,4 sn | **koşmadı** (iş kuyrukta) |
| aynı | Corpus (88 girdi) + 75.000 uydurma girdi, kararlı Rust | yeşil | yeşil | koşmadı |
| aynı | Fuzz alanının `cargo deny`'si, kilit denetimi, fuzz 60 sn (PR hattı) | **çökme yok**, 5.696 koşu, 1.012 yeni girdi | — (hedef yalnız Linux'ta koşar) | — |
| [51671925477](https://github.com/denizgolbas/faustian/actions/runs/51671925477) (`s4-kod-undo`, elle, `seconds=600`) | Fuzz 10 dakika, nightly | **çökme yok**, 51.973 koşu, 1.779 yeni girdi | — | — |
| [51671134366](https://github.com/denizgolbas/faustian/actions/runs/51671134366) (`s4-kod`) | Çalışma alanının tamamı: derleme, hata ayıklama testleri (corpus dahil), fmt, clippy, cargo-deny | yeşil | yeşil | koşmadı (kuyrukta) |
| [51671134351](https://github.com/denizgolbas/faustian/actions/runs/51671134351) (`s4-kod-text`) | Bütün `kod_text` testleri sürümde ×20 | yeşil | yeşil | koşmadı (kuyrukta) |

**Önceki başlar** (kod aynı; fark rapor, günlükler, fuzz kapısı ve `v3`'ten gelenler):

| Baş | Koşu | Sonuç |
|---|---|---|
| `39c2ab0` | 51670531265 (`s4-kod-undo`, PR) | Fuzz işi **kilit denetiminde kırmızı** (§3); fuzz koşmadı. Koşu sonraki push ile iptal oldu |
| `050111e` | [51666555565](https://github.com/denizgolbas/faustian/actions/runs/51666555565) (`s4-kod-undo`, PR) | Geri alma testleri Ubuntu 28,8 sn, Windows 36,6 sn, yeşil. Fuzz 60 sn: çökme yok, 8.049 koşu, 1.087 yeni girdi (kilit denetimi yokken) |
| `050111e` | [51667734822](https://github.com/denizgolbas/faustian/actions/runs/51667734822) (elle, `seconds=600`) | Fuzz 10 dakika: çökme yok, 51.332 koşu, 1.814 yeni girdi. Bu koşu `v3`'ün `kod_rope` değişikliğinden (#134) **önceki** kodu denedi; o yüzden `6b90d72`'de yinelendi (yukarıda) |
| `050111e` | 51666555607 (`s4-kod`), 51666555513 (`s4-kod-text`) | Ubuntu ve Windows yeşil |
| ilk push | 51666410168 (`s4-kod-undo`, PR) | Fuzz işi 25 saniyede **kırmızı**: hazır `cargo-fuzz` ikilisi musl için derlenmiş, varsayılan hedefi de musl alıyor, sanitizer orada bağlanmıyor. İş artık `--target x86_64-unknown-linux-gnu` veriyor |

Ham özetler: `logs/ci-51671134343-6b90d72/`, `logs/ci-51671925477-6b90d72/`, `logs/ci-51666555565-050111e/`,
`logs/ci-51667734822-050111e/`.

- **macOS CI'da hiç koşmadı.** Önceki başların PR koşularındaki macOS işleri **iptal oldu** (`s4-kod-undo` ve
  `s4-kod-text` koşuları yeni push gelince iptal edildi; koşucu hiç atanmamıştı; `s4-kod`'un eski koşusundaki macOS
  işi ise hâlâ kuyrukta). `6b90d72`'deki macOS işleri bu satır yazılırken kuyruktaydı. Hiçbiri yeşil diye yazılmadı.
- macOS için tek kanıt yerel koşulardır (Apple M5, macOS arm64): geri alma testleri 10.000 durumla yeşil
  (`logs/local-undo-release.txt`), fuzz 10 dakika çökmesiz (`logs/local-fuzz-10min.txt`). Yerel koşular `v3`
  birleştirilmeden önceki koddandır; birleşimden sonra yerelde geri alma, corpus ve `kod_rope` testleri ile 20
  saniyelik fuzz yinelendi (yeşil), 10 dakikalık yerel koşu yinelenmedi.
- "Özellik başına 10.000 durum" iş akışındaki `KOD_TEXT_CASES_X=25` × 400'den gelir; günlükler durum sayısını basmaz.
- CI'daki fuzz hızı yerelden düşük (86 koşu/sn'ye karşı 741): koşucu 4 çekirdekli ve hedef her girdide tamponun bütün
  değişmezlerini denetliyor. Çökme aramak için yeterli; hız ölçütü değil.

