# mnn733 · Deneme S4-b · seçmeli geri alma, `apply_at`, defter yeniden oynatma, fuzz

Tasarım: plan/04-editor-core-deep.md §2.2, §3.3–3.6, §4. Kod: `spikes/s4/crates/kod_text` (vpqs1k'nin `kod_text`'i
üstüne), yeni `kod_diff` ve `kod_review` paketleri, `spikes/s4/fuzz`. İki PR hâlinde teslim edilir; bu dosya ikisini
de kapsar.

| PR | Alt işler | Durum |
|---|---|---|
| 1/2 (#146) | ED-S4-05 (transaction, seçmeli geri alma, `RejectMode`), ED-S4-10 (model testi, fuzz hedefi), vpqs1k incelemesinden taşınan bulgular | §1–§6 |
| 2/2 (#147) | ED-S4-06 (`apply_at`), ED-S4-12 (defter yeniden oynatma) | §7–§10 |

## Kabul

| Ölçüt | Sonuç |
|---|---|
| ED-S4-05: proptest: A yazarının işlemlerini geri almak B'nin eklediği metni hiç değiştirmez; geri al + yinele aynı metni verir. K3, K4, K5 birim testleri Refuse/Cascade/KeepLater ile beklenen baytları verir | **Karşılandı.** Özellik başına 10.000 durum, sürüm derlemesi: CI'da Ubuntu ve Windows'ta, yerelde macOS arm64'te yeşil. macOS CI'da hiç koşmadı (§6) |
| ED-S4-10: 10 T-0.3 karşılandı (model testi + bir fuzz hedefi var). 10 dakikalık fuzz koşusunda çökme yok. Corpus depoda, PR hattı 60 sn koşar | **Bu maddeye düşen kısmı karşılandı; kutu işaretlenmedi.** T-0.3'ün "04 §8 listesinin sayıları" yarısı ED-S4-11'in (jb9f44) işi ve yok. Model testi ve hedef var. 10 dakika iki yerde koşuldu, ikisinde de çökme yok: CI Ubuntu (son baş `6b90d72`'de 51.973 koşu) ve yerel macOS arm64 (445.559 koşu). Corpus depoda (88 girdi). PR hattı her push/PR'da 60 sn koşuyor (§6) |
| ED-S4-06: K1 (birleşti) ve K2 (tutuldu, `HeldEdit` olarak bildirildi) birim testleri. proptest: temiz tamponda `apply_at(S, diff(S, D))` tam D'yi verir | **Karşılandı.** K1, K2 ve temiz tampon özelliği (10.000 durum, sürüm): CI'da Ubuntu ve Windows'ta, yerelde macOS arm64'te yeşil (§10) |
| ED-S4-12: Yeniden oynatma disk metnine eşit. 3. değişiklik setinin 2. hunk'ını reddetmek beklenen baytları verir. Hunk kimlikleri macOS, Windows ve Linux'ta altın dosyayla aynı | **Karşılandı.** Üç ölçüt de CI'da Ubuntu ve Windows'ta, yerelde macOS arm64'te yeşil; hunk kimlikleri üç sistemde altın dosyayla bayt bayt aynı. macOS CI'da koşmadı, yereldeki koşu altın dosyanın üretildiği makinedir (§10) |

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

## 7. `apply_at` (ED-S4-06, PR 2)

`kod_text/src/merge.rs`. Ajan dosyayı yazar ya da dosya diskte değişir; tamponda kaydedilmemiş düzenleme vardır. Yeni
dosya içeriği tamponla değil, diske eşit olan son anlık görüntüyle (`S`) farklanır; düzenlemeler `S`'nin
koordinatlarında gelir.

```rust
buffer.apply_at(&S, edits, author, cause, OverlapPolicy::HoldOverlapping) -> Result<MergeOutcome, MergeError>
```

- Her aralık `S`'de çapalara bağlanır, şimdiki tamponda çözülür ve orada uygulanır.
- Uygulananlar **tek transaction**, **düzenleme başına bir işlem**: inceleme tek hunk'ı ötekilere dokunmadan
  reddedebilsin diye (`MergeOutcome::ops`, düzenleme sırasıyla).
- Çakışan düzenleme `HoldOverlapping` ile uygulanmaz; `HeldEdit { index, range, new_text, overlaps }` olarak döner
  (`overlaps`: aralığa dokunan işlemler). `Apply` ile her şey uygulanır (K2'deki "ajanınkini al").
- `S`'den beri hiçbir şey değişmediyse hiçbir şey çakışamaz; sonuç `S` + düzenlemelerdir.
- Yabancı ya da daha yeni anlık görüntü, bozuk aralık, açık transaction: `MergeError`, tampon değişmez.

### 7.1 "Çakışma" tam olarak ne

Plan §3.3: aralığa, `S`'den beri **başka yazarın** yaptığı görünür bir işlem dokunuyorsa. "Dokunmak"ı şöyle kesinleştirdim:

1. aralığın metnini sildi (ya da bir geri alma gizledi);
2. aralığın iki karakteri arasına metin koydu;
3. aralığın tam kenarına, **aralığın satırlarından birine** metin koydu: ilk karakterin önüne ve satır sonuyla
   bitmeden, ya da son karakterin arkasına ve o son karakter satır sonu değilken;
4. düz ekleme (boş aralık) için: tam o noktaya satır sonuyla bitmeyen metin koydu, ya da noktanın **iki yanındaki
   karakterler de gitti** (nokta yeniden yazılmış bir bölgenin içinde kaldı).

Sonuçları, testlerdeki hâliyle:

| Durum | Sonuç |
|---|---|
| K1: ajan 40–52. satırları yazar, kullanıcı 200. satırda | Birleşir. Tampon = yeni disk metni + kullanıcının düzenlemesi; kullanıcı geri alırsa tampon diske eşit |
| K2: ajan 40–52'yi yazar, kullanıcı 45. satırda | Tutulur; `overlaps` kullanıcının işlemini sayar; tampon ve günlük değişmez |
| Kullanıcı aralığın hemen önüne/arkasına **bütün bir satır** eklemiş | Birleşir (başka satır) |
| Kullanıcı aralığın ilk satırının başına satır sonu olmadan yazmış | Tutulur |
| İkisi de aynı noktaya satır eklemiş | Birleşir; önce kullanıcınınki, sonra gelen |
| Kullanıcı ekleme noktasının iki yanındaki satırları da yeniden yazmış | Tutulur |
| `S`'den beri yazılıp silinmiş ya da yazılıp geri alınmış metin | Dokunmaz |
| Gelen yazarın `S`'den beri kendi düzenlemesi | Dokunmaz (ajanın ikinci yazması ilkinin üstüne oturur) |
| `S`'den beri yapılan bir ret/geri alma (ör. kullanıcı tamponda hunk'ı reddetmiş, disk hâlâ eski) | Dokunur; kaydedilmemiş her değişiklik gibi |

**Karar bekleyen yorum:** 3. ve 4. maddedeki satır kuralı planın "aynı satırda kenara ekleme" sözünün benim
okumamdır. 4. maddenin ikinci yarısı planda yok, ben ekledim: onsuz, kullanıcının sildiği iki satırın arasına gelen
ajan satırı sessizce kullanıcının yeni metninin yanına düşüyordu.

### 7.2 Testler

`merge_tests.rs`, fark için yeni `kod_diff::diff_texts` (imara-diff 0.2 histogram, satır belirteçleri, girinti
sezgili kaydırma; zamana ve iş parçacığına bağlı hiçbir şey yok).

| Test | Varsayılan | Sürüm ×25 | Ne |
|---|---:|---:|---|
| `on_a_clean_buffer_the_diff_gives_the_new_text_exactly` | 400 | 10.000 | Tampon taze değil: önce üç yazardan düzenleme ve geri alma geçmişi alır (çok parça, çok mezar taşı), sonra `S` alınır ve hiçbir şey değişmez. D bir kez `S`'nin araç usulü yeniden yazımı, bir kez ilgisiz bir metin. Sonuç bayt bayt D; tutulan yok; yazmanın tamamını reddetmek eski metni geri verir |
| `edits_are_held_exactly_when_they_overlap_the_users_unsaved_text` | 1.000 | 25.000 | Kullanıcının kaydedilmemiş düzenlemeleri (3 aralığa kadar) + ajanın yazması (4 aralığa kadar). Hangi düzenlemenin tutulacağı ve sonuç metni, taban metnin **konumları** üstünde ayrıca hesaplanır (`overlaps`, `merged`: fragment yok, çapa yok) ve tamponla karşılaştırılır. Ajanın yazmasını reddetmek tam kullanıcının metnini bırakır |
| 8 birim test | — | — | K1, K2, tek yazmada hunk hunk karar, kenar kuralı (10 durum), düz ekleme (8 durum), "hâlâ orada olan" kuralı, `S`'den beri geri alma, bozuk çağrılar |

`kod_diff`: 3 test (2.000 durumluk proptest: hunk'lar yeni metni kurar, satır sınırındadır, sıralı ve ayrıktır).

Elle mutasyon (11 bozma `merge.rs`'te, 1 `kod_diff`'te): **12'si de yakalandı** (kenar metni hiç/her zaman çakışsın,
satır sonundan sonra da çakışsın, aralığın içi sayılmasın, silinen karakter sayılmasın, yeniden yazılmış bölge
sayılmasın, gelen yazar muaf olmasın, geri alma değişiklik sayılmasın, dış çapalara uygulansın, düz ekleme yazılanın
önüne girsin, yabancı taban kabul edilsin, fark son hunk'ı düşürsün).

Fuzz gövdesine `apply_at` eklendi (saklanan anlık görüntüye karşı, iki politikayla, ara sıra bozuk aralıkla); 5
dakikalık yerel koşu çökmesiz (140.317 koşu). Corpus yeniden hesaplandı: 101 girdi, 27.378 bayt.

## 8. Defter yeniden oynatma (ED-S4-12, PR 2)

Yeni paket `kod_review` (deneme alt kümesi) ve başsız ikili `replay`. Defter biçimi plan §4'teki v1'dir: satır başına
bir JSON kaydı (`cs.open`, `file.observed`, `hunk.decided`), içerik adresli blob'lar (`blobs/ab/cdef…`).

Bir dosyanın zinciri tampona şöyle oynatılır:

1. tampon ilk gözlemin `before` metniyle başlar (`Author::Replay`);
2. her `file.observed`, o değişiklik setinin ajanı adına tek transaction: `apply_at(diff_texts(before, after))`, hunk
   başına bir işlem;
3. her `hunk.decided` defterde durduğu yerde uygulanır: ret = `undo_ops`;
4. sonuç diskteki metinle karşılaştırılır; fark varsa `Disk` yazarıyla uygulanır ve dokunduğu bekleyen hunk'lar
   `disk-diverged` olur (K11), onlar için karar reddedilir.

Hunk kimliği `(değişiklik seti, dosya sırası, diff_texts içindeki sıra)`, metin hâli `cs:dosya:sıra`.

**Plandan sapma:** §3.5 önce bütün bağlantıları, sonra bütün kararları uygulatır. Ben kayıtları **defter sırasıyla**
uyguluyorum. Bir ret dosyayı yeniden yazdıktan sonra gelen gözlemin `before`'u reddedilmiş hâldir; "önce hepsi" sırası
o reddi sonraki değişiklik setine yazardı. Araya karar girmeyen zincirde iki sıra aynı sonucu verir.

### 8.1 Senaryo ve sonuçlar

`crates/kod_review/tests/fixtures/review/`: tek dosya (`src/config.rs`), üç değişiklik seti, 7 hunk. Beklenen dosyalar
yanındaki `make_fixture.py` ile **düz metin değiştirmeyle** kuruldu, denenen kodla değil.

| Ölçüt | Sonuç |
|---|---|
| Yeniden oynatma disk metnine eşit | `replay … text` = `disk/src/config.rs`, bayt bayt; disk verilince fark boş, 7 hunk bekliyor |
| 3. setin 2. hunk'ını reddet | = `golden/reject-cs3-hunk2.rs`. Bu hunk 1. setin eklediği satırı yeniden yazmıştı; ret 1. setin satırını geri getirir (K5 yığını: "üsttekini reddet, alttaki geri gelir"). Dönen `hunk.decided` kaydı deftere eklenip dosya yazılınca taze bir yeniden oynatma aynı baytlara varır, fark boş |
| Hunk kimlikleri altın dosyayla aynı | `golden/hunks.txt` (kimlik, durum, önce/sonra satır aralıkları, içerik hash'i). Bir kez `replay … list` ile basıldı, gözle okundu, donduruldu |
| K5, defter üzerinden | 1. setin 2. hunk'ı: `Refuse` → çıkış 11, bağımlı `…03:0:1`; `Cascade` → `golden/reject-cs1-hunk2-cascade.rs`, iki kayıt, ikisi de yeniden oynar; `KeepLater` → metin değişmez |
| Bir setin her hunk'ını reddet | 3. set → `golden/after2.rs`; hepsi → `golden/base.rs` |
| K11: uygulama kapalıyken biri aynı satırı değiştirmiş | hunk `disk-diverged`, ret reddedilir (çıkış 9), hiçbir şey yazılmaz; uzaktaki hunk'lar hâlâ kararlanır |
| Bozuk defter | Yırtık son satır yok sayılır; ortadaki bozuk satır, daha yeni `v`, hash'i tutmayan karar (K17), hash olmayan blob adı (dizin dışına çıkamaz), kopuk zincir: hata |

`replay` ikilisi (uygulama yok, hub yok): `replay <defter dizini> <yol> list | text | reject <hunk> [--mode …]
[--disk dosya] [--out dosya]`. Çıkış kodları: 0, 2 (kullanım), 9 (karar verilemez), 11 (çakışma), 1 (öteki).
Hiçbir şey yazmaz (`--out` dışında); deftere eklenecek kaydı stderr'e basar, çünkü defterin tek yazarı hub'dır.

Testler: `tests/replay.rs`, 9 test; biri ikiliyi alt süreç olarak koşar; biri 500 durumluk proptest (rastgele üç
yazmalık zincir: yeniden oynatma son metne varır; son setin her hunk'ını reddetmek bir önceki metni, hepsini
zincirleme reddetmek tabanı verir; kararlar deftere eklenince aynı sona yeniden oynar). Elle mutasyon (4 bozma):
**4'ü de yakalandı** (kararlar yok sayılsın, diske bakılmasın, hunk sırası 1'den başlasın, hash yeni metni saymasın).

### 8.2 Prototipin sınırları

- Yalnız `\n` satır sonlu metin dosyaları; `deleted`, `binary`, `too-large` gözlemleri, `path.moved`, katlanmış zincir
  ve `before: unknown` reddedilir.
- Blob'lar ham okunur: adları içerikle doğrulanmaz, sıkıştırılmış blob okunmaz (gerçek okuyucu ED-M1-29).
- İçerik hash'i FNV-1a (plan xxh3 der); yalnız kararlı olması gerekiyordu, bağımlılık eklememek için.
- `Superseded` durumu yok: bağımlılık tampondan sorulur, hunk durumuna yazılmaz (ED-M1-34).
- Tek dosya zinciri; `ReviewStore`, kira (lease) ve hub'a yazma yok.

### 8.3 Yeni bağımlılıklar

| Paket | Sürüm | Lisans | Nerede |
|---|---|---|---|
| `imara-diff` | 0.2.0 | Apache-2.0 | `kod_diff` (plan §2.8'in adını koyduğu fark) |
| `hashbrown` | 0.15.5 | MIT OR Apache-2.0 | imara-diff üzerinden |
| `foldhash` | 0.1.5 | Zlib | hashbrown üzerinden |
| `serde_json` | 1.0.157 | MIT OR Apache-2.0 | `kod_review` (defter kayıtları) |
| `itoa`, `zmij` | 1.0.19, 1.0.23 | MIT OR Apache-2.0, MIT | serde_json üzerinden |

`cargo deny check licenses bans sources advisories` yeşil; `check-no-gpui.sh` 8 çekirdek pakette yeşil.

### 8.4 #146 incelemesinden #147'ye taşınanlar

- İş akışının yol süzgecine `spikes/s4/crates/kod_sum_tree/**`, `spikes/s4/Cargo.toml` ve `spikes/s4/Cargo.lock`
  eklendi: fuzz kilit dosyasının çözüldüğü her şey değişince kilit denetimi koşsun. (#146'da kilit dosyası `kod_rope`
  değişikliği yüzünden eskimişti ve bunu ancak ilgisiz bir push gösterdi.)
- `fuzz/rust-toolchain.toml`: CI'ın kullandığı tarihli nightly; yerel `cargo fuzz run` da aynı derleyiciyle koşar.

## 9. PR 2'de var olan açık tiplere dokunuşlar

Yok. `kod_text`'e yalnız eklendi: `Buffer::apply_at`, `OverlapPolicy`, `MergeOutcome`, `HeldEdit`, `MergeError`.
`kod_rope`'a dokunulmadı.

## 10. PR 2 koşuları

Baş `e70f147` (#146 birleştikten sonra `v3`'e yeniden tabanlanmış; `v3`'te artık dolu `kod_select` de var). Hepsi
GitHub'ın ücretsiz koşucuları. PR koşuları başın `v3` ile birleşimini, elle başlatılan koşu başın kendisini dener.

| Koşu | Ne | Ubuntu 24.04 (x86_64) | Windows 2025 (x86_64) | macOS 15 (arm64) |
|---|---|---|---|---|
| [51674284017](https://github.com/denizgolbas/faustian/actions/runs/51674284017) (`s4-kod-undo`, PR) | `apply_at` testleri, sürüm ×25 (10 test; temiz tampon 10.000, tutma kuralı 25.000 durum) | yeşil, 1,6 sn | yeşil, 2,1 sn | **koşmadı** (iş kuyrukta) |
| aynı | Geri alma testleri, sürüm ×25 (27 test) | yeşil, 24,0 sn | yeşil, 28,2 sn | koşmadı |
| aynı | `kod_diff` (3 test) ve `kod_review` (9 test; biri `replay` ikilisini alt süreç olarak koşar) | yeşil | yeşil | koşmadı |
| aynı | Başsız `replay`: `list` = `golden/hunks.txt`, `text` = diskteki dosya, `reject …03:0:1` = `golden/reject-cs3-hunk2.rs` (`cmp`, bayt bayt) | aynı | aynı | koşmadı |
| aynı | Corpus (101 girdi) + 75.000 uydurma girdi, kararlı Rust | yeşil | yeşil | koşmadı |
| aynı | Fuzz alanının `cargo deny`'si, kilit denetimi, fuzz 60 sn (`apply_at` dahil) | **çökme yok**, 5.155 koşu, 1.031 yeni girdi | — | — |
| [51674278715](https://github.com/denizgolbas/faustian/actions/runs/51674278715) (`s4-kod-undo`, elle, `seconds=600`) | Fuzz 10 dakika (`apply_at` dahil) | **çökme yok**, 40.010 koşu, 1.887 yeni girdi | — | — |
| [51674284078](https://github.com/denizgolbas/faustian/actions/runs/51674284078) (`s4-kod`) | Çalışma alanının tamamı (`kod_select` dahil): derleme, testler, fmt, clippy, cargo-deny, gpui denetimi | yeşil | yeşil | koşmadı (kuyrukta) |
| [51674284016](https://github.com/denizgolbas/faustian/actions/runs/51674284016) (`s4-kod-text`) | Bütün `kod_text` testleri sürümde ×20 | yeşil | yeşil | koşmadı (kuyrukta) |
| 51674284022 (`kod_select`'in iş akışı, #145'ten) | `kod_select` testleri, kendi fuzz'ı ve komut sayımı | yeşil | yeşil | — |

İki koşucunun bastığı hunk listesi aynıdır ve altın dosyayla aynıdır (7 satır; `logs/ci-51674284017-e70f147/`).
Ham özetler: `logs/ci-51674284017-e70f147/`, `logs/ci-51674278715-e70f147/`.

Yerel (Apple M5, macOS arm64, sürüm derlemesi; `logs/local-apply-at-replay-release.txt`): `apply_at` testleri ×25,
`kod_diff` ve `kod_review` testleri yeşil; `replay … list` altın dosyayı bu makinede üretti. Yeniden tabandan sonra
yerelde çalışma alanının tamamında fmt, clippy, iki `cargo deny`, gpui denetimi ve `cargo test --workspace` (hata
ayıklama) yeşil. Fuzz (`apply_at` dahil) yerelde 5 dakika koşuldu, çökme yok (140.317 koşu); 10 dakikalık yerel koşu
bu gövdeyle yapılmadı, 10 dakika CI'dakidir.

- **macOS CI'da koşmadı**; macOS işleri bu satır yazılırken kuyruktaydı. Hunk kimliklerinin "üç işletim sisteminde"
  tutması şuna dayanır: Linux ve Windows CI koşucuları, macOS için bu makinedeki yerel koşu. Referans makine yok
  (sahip kararı); macOS'ta bağımsız ikinci bir makinede doğrulanmadı.
- "10.000 durum" iş akışındaki `KOD_TEXT_CASES_X=25` × 400'den (tutma kuralı için × 1.000'den) gelir; günlükler durum
  sayısını basmaz.
- Önceki başların koşuları (`1dd350e`, `ba96fe8`, `b430add`, `9b22b8c`) yeniden tabanlama ve push'larla iptal oldu
  ya da yerini bu başa bıraktı; `b430add`'de Linux ve Windows işleri de yeşildi (fuzz 60 sn: 5.236 koşu). Sayılar
  yukarıda yalnız son baştan alındı.
- Mutasyon günlüğü (16/16) depoda: `logs/local-mutations-apply-at-replay.txt`.
