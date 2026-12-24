# c82jnn · ED-S4-07 · çoklu imleç raporu

Deneme S4'ün çoklu imleç alt işi: 10 ve 100 imleçte bir tuş tek işlem mi, ne kadar sürüyor?
Tasarım: plan/04-editor-core-deep.md §2.3 ve §5.1. Kod: `spikes/s4/crates/kod_select` (`kod_text` üstünde;
`kod_text` ve `kod_rope` dosyalarına dokunulmadı).

## Kabul

| Ölçüt | Sonuç |
|---|---|
| 100 imleçli bir tuş tek işlem ve tek geri alma adımı | **Tek işlem: gösterildi.** 100 imleçli tuş günlüğe tam bir `Operation::Edit` ekliyor, 100 aralıkla (birim testler + model testi her komutta denetliyor). **Tek geri alma adımı: şimdilik "günlükte tek kayıt" olarak gösterildi.** Günlükten o tek kaydı çıkarıp yeniden oynatınca 100 imlecin hepsinin değişikliği birlikte gidiyor, başka hiçbir şey değişmiyor. Gerçek geri alma (`undo`) mnn733'ün işi; ilk PR'ı `v3`'e girince bir testle doğrulanacak (§5) |
| Komut sayımı ölçümü kayıtlı | **Evet.** Linux CI'da valgrind (cachegrind) ile tuş başına komut sayısı: 100 imleçte 12,3–18,8 milyon, imleç başına 106–188 bin (§3.2). Betik: `spikes/s4/scripts/instr-multi-cursor.sh` |
| Hedef: R-mac'te ≤ 3 ms | **R-mac'te ölçülmedi** (o makine yok, alınmayacak; plan/13). Ücretsiz CI'da iki koşu, 100 imleçte p95: Linux 1,02–2,22 ms ve 1,75–3,71 ms; Windows 1,30–3,31 ms ve 1,75–3,46 ms. Yazma her koşuda bütçede (≤ 2,99 ms). 4 MB dosyada geri silme, iki koşudan birinde ya da ikisinde bütçenin üstünde. 1.000 imleçte bütçe (11,99 ms) her yerde aşılıyor (§3) |

İlk kutu bu yüzden **işaretlenmedi**: tek işlem ve komut sayımı var, ama "tek geri alma adımı" gerçek geri almayla
henüz doğrulanmadı ve ≤ 3 ms hedefi adını koyduğu makinede ölçülemiyor.

Üst maddeden (nyy0ch) gelen öteki kutular:
- **Sayılar 09 bütçeleriyle karşılaştırıldı:** evet, §4.
- **gpui_sum_tree mi Ropey mi kararı:** bu PR'ın işi değil, z68jk3'ün. Kutu açık kaldı. Karar için veri: §3.3'teki süre
  dağılımı (sürenin çoğu `kod_rope` ve fragment ağacında).
- **T-0.3 (proptest model testi + bir fuzz hedefi):** `kod_select` için ikisi de bu PR'da var (§2). `kod_rope`/`kod_text`
  düzenlemelerinin fuzz hedefi ED-S4-10'un (mnn733) işi.

## 1. Ne yapıldı

`kod_select` (ED-S4-01'den beri boş kabuktu):

- `SelectionSet`: bir ya da daha çok seçim; sıralı, çakışmasız, **çapa** olarak saklanır. Klonlamak O(1) (`Arc<[…]>`).
  Ajan ya da disk metni değiştirince imleçler kendiliğinden doğru yere kayar.
  - İmleç (boş seçim): tek `Bias::Left` çapa. Başkası tam imlecin yerine yazarsa metin imlecin **arkasına** düşer,
    imleç yerinden oynamaz.
  - Dolu seçim: başı `Bias::Right`, sonu `Bias::Left`. Kenarlara başkasının yazdığı metin seçimin dışında kalır.
  - Çakışan seçimler çözülürken birleşir. Yalnız değen iki seçim, biri imleçse birleşir; iki dolu seçim değiyorsa ayrı kalır.
    Birleşen seçim en yeni kimliği taşır (`newest`).
- Komutlar: `insert_at_selections`, `delete_backward`, `delete_forward`. Her biri N imleçte **tek** `Buffer::edit`
  çağrısı, yani tek `Operation::Edit`, değişiklik yapan her seçim için bir aralık. Sonra her imleç kendi yazdığı metnin
  arkasına konur; aynı yere düşen imleçler birleşir.
- Her komut bir `EditStep` döndürür: işlemin kimliği, aralık sayısı, `Patch`, komuttan önceki ve sonraki seçimler.
  Bu bir geri alma mekanizması **değil**; geri alma adımının imleçleri geri koyması için gereken veri. Geri alma
  (`Transaction`, `undo`) ED-S4-05'te, mnn733'te.
- `SelectionSet::refresh`: başkasının düzenlemesinden sonra seçimleri görünür metne yeniden bağlar. Gerekçesi:
  `kod_text`'te silinen karakterin çapası mezar taşında kalır ve o yere sonradan yazılan metnin **arkasına** geçer
  (`kod_text` belgeleri). İmleç için bu şaşırtıcı; editör her gelen düzenleme grubundan sonra `refresh` çağırır.
  Test: `refresh_ties_cursors_to_visible_text_again`.

Plandan sapmalar:
- Komutlar `Author` değil `AuthorId` alıyor (her tuşta yazar tablosuna bakmamak için; `Buffer::edit` de öyle).
- "Bir karakter" bir Unicode skaler değeri, grafem kümesi değil (grafemler M1).
- §2.3'teki öteki komutlar (yapıştırmayı dağıtma, yukarı/aşağı imleç, sütun seçimi…) ED-M1-11/12'nin işi; burada yok.

## 2. Testler

`cargo test -p kod_select`: 12 birim test + 1 model testi.

- **Birim testler:** 100 imleçte tek işlem ve 100 aralık; 10 imleçte kelime yazmak (her tuş bir işlem);
  seçimin yerine yazmak; geri silmede buluşan imleçlerin birleşmesi; metnin başında geri silme işlem üretmez;
  é/€/😀 üzerinden silme; ajan düzenlemesiyle imleçlerin kayması; seçim kenarları; `refresh`; birleşmede en yeni kimlik.
  Ayrıca: günlüğün son kaydı olmadan yeniden oynatma 100 imleçli tuştan önceki metni veriyor.
- **Model testi (proptest, plan/10 T-0.3):** `src/model.rs`. Model bir `String` ve `(başlangıç, son)` listesi; çapa,
  fragment, rope bilmiyor, kaymaları crate belgesindeki kurallarla kendisi hesaplıyor. Rastgele metin (é, €, 😀,
  satır sonları), 1–12 seçim, 40'a kadar eylem: yazma, geri silme, ileri silme, başka yazarın düzenlemesi, seçim ekleme.
  Her eylemden sonra metin, seçimler, işlem sayısı (+1 ya da 0), aralık sayısı ve yazar karşılaştırılıyor; sonunda
  günlük yeni bir tampona yeniden oynatılıyor ve `check_invariants` koşuyor.
  - Yerelde (macOS arm64, release) 20.000 vaka yeşil. CI'da Linux ve Windows'ta release, 20× vaka (5.120) yeşil.
  - Testin işe yaradığını görmek için iki kasıtlı bozma denendi: imleç çapasını `Right` yapmak ve imleç–seçim
    birleştirme kuralını değiştirmek. İkisini de model testi ilk saniyede yakaladı.
- **Fuzz hedefi:** `crates/kod_select/fuzz` (kendi çalışma alanı, nightly + cargo-fuzz). Baytları metin, seçim ve
  eylem listesine çeviriyor, aynı modelle karşılaştırıyor. Yerelde 120 s: 228.580 koşu; CI'da (Linux) 60 s: 138.713 koşu;
  bulgu yok. Küçültülmüş derlem 5,6 MB olduğu için depoya konmadı.

## 3. Ölçüm

### 3.1 Duvar saati (`benches/multi_cursor.rs`)

Tuş = komutun tamamı: seçimleri çözmek, aralıkları kurmak, tek `Operation::Edit`, yeni imleçleri çapalamak.
Dosyalar: `small` ~100 KB, `large` ~4 MB (~100 bin satır, kod benzeri, %5 çok baytlı karakter). Her biri `fresh`
(açıldığı gibi) ya da `edited` (başka yazarın 10.000 rastgele düzenlemesinden sonra, ~19–20 bin fragment, çok mezar
taşı). İmleçler satır sonlarına eşit aralıkla. 200 tuş yazma, sonra 200 geri silme; her tuş ayrı ölçüldü.
Bütçe (plan/04 §5.1): ≤ 2 ms + imleç başına 10 µs (100 imleç: 2,99 ms; 1.000 imleç: 11,99 ms).

p95, µs. İki CI koşusu, aynı kod (`kod_select` aynı; ikincisi zw4cd2'nin `kod_rope` değişikliğinden sonra `v3`'e
yeniden tabanlandı). Release, tek iş parçacığı, 4 çekirdekli koşucular.
- Koşu 1 (`27af1d7`, run 51659726018): Linux AMD EPYC 9V45, Windows AMD EPYC 9V74.
- Koşu 2 (`3e233b5`, run 51661577304): Linux AMD EPYC 9V74, Windows AMD EPYC 7763.

Koşu 1:

| dosya | geçmiş | tuş | 10 imleç Linux | 10 imleç Windows | 100 imleç Linux | 100 imleç Windows | 1.000 imleç Linux | 1.000 imleç Windows |
|---|---|---|---:|---:|---:|---:|---:|---:|
| small | fresh | yazma | 100 | 130 | 1.024 | 1.298 | **16.325** | **20.241** |
| small | fresh | geri silme | 101 | 140 | 1.338 | 1.900 | **22.197** | **25.750** |
| small | edited | yazma | 128 | 181 | 1.032 | 1.380 | **16.588** | **20.703** |
| small | edited | geri silme | 154 | 284 | 1.426 | 1.921 | **20.598** | **25.208** |
| large | fresh | yazma | 124 | 166 | 2.222 | 1.760 | **18.474** | **25.221** |
| large | fresh | geri silme | 137 | 182 | 1.609 | 2.224 | **25.025** | **30.519** |
| large | edited | yazma | 166 | 232 | 1.458 | 2.543 | **22.107** | **26.506** |
| large | edited | geri silme | 194 | 263 | 1.808 | **3.312** | **27.297** | **31.594** |

Koşu 2, 100 imleç (p95, µs; 10 imleçte en kötü 377 µs, 1.000 imleçte 21.105–39.513 µs, hepsi bütçenin üstünde):

| dosya | geçmiş | tuş | Linux | Windows |
|---|---|---|---:|---:|
| small | fresh | yazma | 1.760 | 1.754 |
| small | fresh | geri silme | 2.258 | 2.355 |
| small | edited | yazma | 1.748 | 1.768 |
| small | edited | geri silme | 2.401 | 2.492 |
| large | fresh | yazma | 2.434 | 2.139 |
| large | fresh | geri silme | **3.130** | 2.804 |
| large | edited | yazma | 2.523 | 2.476 |
| large | edited | geri silme | **3.706** | **3.459** |

Kalın: bütçenin üstünde. 1 imleçte p95 her yerde 9–26 µs.

**İki koşu arasındaki fark koşucu donanımı.** Komut sayıları iki koşuda bayt bayt aynı (§3.2); duvar saati ikinci
koşuda ~1,5 kat yavaş, çünkü GitHub başka işlemcili makine verdi. 100 imleç bütçenin sınırında olduğu için, aynı kodla
bir koşuda "bütçede", ötekinde "üstünde" çıkıyor. Bu yüzden karar komut sayısına ya da sahibin makinesindeki
sakin bir koşuya dayanmalı, CI duvar saatine değil. Tam tablolar (p50, p95, en kötü) CI çıktısında ve
`gh run download 51659726018 -R denizgolbas/faustian` ile alınan dosyalarda.

Yerel (macOS arm64, Apple M serisi): makine yüklüydü (yük ortalaması 12–16, başka ajanlar çalışıyordu), sayılar
gürültülü ve yalnız gösterge: 100 imleçte p95 1,5–6,9 ms, 1.000 imleçte 24–55 ms. Sakin makinede elle koşulmadı.

### 3.2 Komut sayımı (Linux CI, valgrind 3.22 cachegrind, x86_64; iki koşuda aynı, ±1 komut)

Her senaryo iki kez koşuyor: 0 ölçülen tuşla ve K tuşla; kurulum aynı ve belirlenimci, fark / K = tuş başına komut.

| dosya | geçmiş | imleç | tuş | tuş başına komut | imleç başına |
|---|---|---:|---|---:|---:|
| large | fresh | 1 | yazma | 91.176 | 91.176 |
| large | fresh | 10 | yazma | 1.263.595 | 126.359 |
| large | fresh | 100 | yazma | 12.263.437 | 122.634 |
| large | edited | 1 | yazma | 142.899 | 142.899 |
| large | edited | 10 | yazma | 1.784.893 | 178.489 |
| large | edited | 100 | yazma | 14.747.337 | 147.473 |
| large | edited | 100 | geri silme | 18.818.397 | 188.183 |
| large | edited | 1.000 | yazma (20 tuş) | 106.342.175 | 106.342 |

İmleç başına maliyet imleç sayısıyla büyümüyor (106–188 bin): ölçekleme doğrusal. Sorun sabit çarpan: imleç başına
~10–15 µs, bütçenin eğimi ise 10 µs.

### 3.3 Süre nereye gidiyor (`examples/phases.rs`)

~90 KB dosya, 100 tuş, tuş başına µs (Linux CI, koşu 1; koşu 2'de bütün sütunlar ~1,5 kat, oranlar aynı):

| imleç | seçimleri çöz | `Buffer::edit` | yeni imleçleri çapala | yalnız N × `Rope::replace` |
|---:|---:|---:|---:|---:|
| 1 | 0,5 | 6,7 | 0,4 | 2,7 |
| 10 | 3,1 | 61,9 | 5,1 | 37,5 |
| 100 | 23,0 | 670,4 | 54,5 | 424,9 |
| 1.000 | 277,6 | 8.031,1 | 713,1 | 4.191,7 |

- `kod_select`'in kendi payı (çözme + çapalama) ~%10. Sürenin ~%90'ı `kod_text`'in `Buffer::edit`'inde.
- Onun da yarısından fazlası `kod_rope`: `apply_edits` her aralık için ayrı bir `Rope::replace` çağırıyor ve her
  çağrı ağacı önek dilimi + sonek olarak yeniden kuruyor (O(log n), ama ~4 µs sabit). Windows'ta oran aynı.
- Her tuşta her imleç yeni bir fragment açıyor (100 imleç × 100 tuş = 10.101 fragment); ardışık yazma aynı
  fragmenta eklenmiyor.

## 4. plan/09 bütçeleriyle karşılaştırma

- **B4a (yazma, CPU, giriş → GPU'ya gönderim, p95 ≤ 2 ms, tek imleç):** çekirdeğin payı 1 imleçte p95 9–26 µs
  (Linux/Windows CI), bütçenin %1'inden az. Kalan pay görüntü ve çizimin.
- **04 §5.1 çoklu imleç bütçesi (≤ 2 ms + 10 µs/imleç):** 10 imleçte rahat (en kötü p95 0,38 ms / bütçe 2,09 ms).
  100 imleçte sınırda: yazma her koşuda bütçede (en kötü 2,52 ms), 4 MB dosyada geri silme 8 ölçümün 4'ünde
  üstünde (en kötü 3,71 ms / 2,99 ms). 1.000 imleçte her yerde 1,4–3,3 kat üstünde.
- **Hedefte "≤ 3 ms on R-mac":** R-mac yok (plan/13, 24 Aralık sahip kararı). Bu CI koşucuları R-mac'in yerini
  tutmaz: x86 sunucu işlemcisi, paylaşımlı makine.
- **B20 (100 bin satırlık dosyada 1.000 hunk ile tuş, ≤ 0,05 ms):** burada ölçülmedi (hunk defteri bu işte yok).

## 5. Sınırlar ve sonraki işlere notlar

- **Gerçek geri alma:** mnn733'ün ilk PR'ında her `Buffer::edit` kendi tek işlemlik işlemi (transaction) olacak
  (koordinatörün notu). Yani 100 imleçli tuş zaten tek adım; bu PR o birleşmeden önce girerse, birleşince 100 imleçli
  tuşu tek `undo` ile geri alan bir test eklenmeli. O PR önce girerse bu PR yeniden tabanlanıp test eklenecek.
- **1.000 imleç bütçesi ve Windows'taki 100 imleç köşesi için** (z68jk3 ve `kod_text`/`kod_rope` sahiplerine,
  bu PR'da yapılmadı):
  1. `apply_edits`'te görünür ve silinmiş rope'ları N ayrı `replace` yerine tek geçişte kurmak (fragment geçişi zaten
     tek geçiş). Ölçülen sürenin yarısından fazlası burada.
  2. Aynı yazarın ardışık yazmasını önceki fragmenta eklemek; fragment sayısı tuş başına N artmasın.
  3. Sonra yeniden ölçmek: `cargo bench -p kod_select --bench multi_cursor` ve `scripts/instr-multi-cursor.sh`.
- **Komut sayımı kapısı:** betik bir tablo basıyor ama eşik koymuyor; +%5 kapısı (plan/09 T1) ortak ölçüm takımının
  işi (jb9f44).
- **macOS CI:** bu iş akışına konmadı (ücretsiz kuyruk çok yavaş). `s4-kod.yml` crate'i macOS'ta da derleyip test ediyor.

## 6. Yeniden üretme

```sh
cd spikes/s4
cargo test -p kod_select
KOD_TEXT_CASES_X=20 cargo test --release -p kod_select           # 5.120 model vakası
cargo bench -p kod_select --bench multi_cursor                     # duvar saati, Markdown tablo
cargo run --release -p kod_select --example phases                 # süre dağılımı
scripts/instr-multi-cursor.sh                                      # komut sayımı (Linux, valgrind)
cd crates/kod_select/fuzz && cargo +nightly fuzz run multi_cursor -- -max_total_time=60
```

CI: `.github/workflows/s4-kod-select.yml` (Linux ve Windows; komut sayımı ve fuzz yalnız Linux).

Lisans: yeni bağımlılık yalnız `proptest` (dev, MIT/Apache-2.0, `kod_text` ile aynı sürüm) ve fuzz çalışma alanında
`libfuzzer-sys` (MIT/Apache-2.0/NCSA, S4 çalışma alanının dışında). GPL kod yok; `cargo deny check` yeşil.
