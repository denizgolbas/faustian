# c82jnn · ED-S4-07 · çoklu imleç raporu

Deneme S4'ün çoklu imleç alt işi: 10 ve 100 imleçte bir tuş tek işlem mi, ne kadar sürüyor?
Tasarım: plan/04-editor-core-deep.md §2.3 ve §5.1. Kod: `spikes/s4/crates/kod_select` (`kod_text` üstünde;
`kod_text` ve `kod_rope` dosyalarına dokunulmadı).

## Kabul

| Ölçüt | Sonuç |
|---|---|
| 100 imleçli bir tuş tek işlem ve tek geri alma adımı | **Tek işlem: gösterildi.** 100 imleçli tuş günlüğe tam bir `Operation::Edit` ekliyor, 100 aralıkla (birim testler + model testi her komutta denetliyor). **Tek geri alma adımı: şimdilik "günlükte tek kayıt" olarak gösterildi.** Günlükten o tek kaydı çıkarıp yeniden oynatınca 100 imlecin hepsinin değişikliği birlikte gidiyor, başka hiçbir şey değişmiyor. Gerçek geri alma (`undo`) mnn733'ün işi; ilk PR'ı `v3`'e girince bir testle doğrulanacak (§5) |
| Komut sayımı ölçümü kayıtlı | **Evet.** Linux CI'da valgrind (cachegrind) ile tuş başına komut sayısı: 100 imleçte 12,3–18,8 milyon, imleç başına 106–188 bin (§3.2). Betik: `spikes/s4/scripts/instr-multi-cursor.sh` |
| Hedef: R-mac'te ≤ 3 ms | **R-mac'te ölçülmedi** (o makine yok, alınmayacak; plan/13). **Ücretsiz CI koşucularında bütçe güvenilir biçimde tutmuyor.** Beş CI koşusunda 100 imleçte p95, koşucunun işlemcisine göre 1,02 ile 4,84 ms arasında. 80 ölçümün 12'si 2,99 ms'nin üstünde: yazmada 40'ın 1'i (en kötü 4,84 ms), geri silmede 40'ın 11'i (en kötü 4,52 ms), 4 MB dosyada geri silmede 20'nin 10'u. Komut sayıları beş koşuda %0,01'den az oynuyor. 1.000 imleçte bütçe (11,99 ms) 80 ölçümün hepsinde aşılıyor (§3) |

İlk kutu bu yüzden **işaretlenmedi**: tek işlem ve komut sayımı var, ama "tek geri alma adımı" gerçek geri almayla
henüz doğrulanmadı, ≤ 3 ms hedefi adını koyduğu makinede ölçülemiyor ve ücretsiz CI'da da her koşuda tutmuyor.

Üst maddeden (nyy0ch) gelen öteki kutular:
- **Sayılar 09 bütçeleriyle karşılaştırıldı:** evet, §4.
- **gpui_sum_tree mi Ropey mi kararı:** bu PR'ın işi değil, z68jk3'ün. Kutu açık kaldı. Karar için veri: §3.3'teki süre
  dağılımı (sürenin çoğu `kod_rope` ve fragment ağacında).
- **T-0.3 (proptest model testi + bir fuzz hedefi): işaretlenmedi.** Yalnız `kod_select` kısmı: proptest model testi
  ve fuzz hedefi var (§2); derlem (corpus) depoda yok. T-0.3'ün asıl sahibi ED-S4-10 (mnn733): `kod_rope`/`kod_text`
  düzenlemelerinin fuzz hedefi, 10 dakikalık koşu, depodaki derlem ve 04 §8 listesinin sayıları orada.

## 0. Ek: tek geri alma adımı gerçek `undo` ile (PR #148)

mnn733'ün ilk PR'ı (#146: transaction'lar ve `Buffer::undo`/`redo`) `v3`'e girdikten sonra eklendi.

- `EditStep` artık işleminin `TransactionId`'sini taşıyor (`Buffer::transaction_of`); açık transaction dışında tek
  `edit` kendi transaction'ı, kimliği `TransactionId(op)`.
- Test `one_keystroke_at_n_cursors_is_one_undo_step`, 10 ve 100 imleçte (satırlarda é/€/😀):
  - bir karakter yazma: **tek** `Buffer::undo()` ilk metni geri veriyor ve adımın transaction kimliğini döndürüyor;
    ikinci `undo()` geri alacak bir şey bulmuyor; tek `redo()` yazılmış metni geri getiriyor;
  - bir geri silme için aynısı;
  - `undo`'dan sonra `EditStep.before` imleçlerin eski yerlerine, `redo`'dan sonra `EditStep.after` yeni yerlerine
    çözülüyor.
- CI: run 51673957701 (`s4-kod-select`) ve 51673957695 (`s4-kod`), PR #148'in başı `68ed5e1`. Test Linux ve Windows'ta
  release ve debug derlemede yeşil (18 test). macOS kuyrukta; beklenmedi.

**Değerlendirme:** ED-S4-07'nin "100 imleçli tuş tek işlem ve tek geri alma adımı" yarısını karşılanmış sayıyorum:
tek işlem #145'te, tek geri alma adımı burada gerçek `undo`/`redo` ile gösterildi. "R-mac'te ≤ 3 ms" yarısı ölçüldüğü
gibi açık (§3–4: R-mac yok; ücretsiz CI'da 100 imleçte p95 1,02–4,84 ms, bütçe güvenilir biçimde tutmuyor). Bu yüzden
kutu işaretsiz kalıyor.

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

Plandan (§2.3) sapmalar:
- Komutlar `Author` değil `AuthorId` alıyor (her tuşta yazar tablosuna bakmamak için; `Buffer::edit` de öyle).
- Komutlar `Patch` değil `Option<EditStep>` döndürüyor: `Patch` onun içinde; `None` hiçbir şey değişmediğinde
  (örneğin yalnız metnin başında geri silme).
- `delete_backward` bir `DeleteUnit` almıyor; yalnız karakter karakter siliyor (kelime ve satır birimi M1).
- `SelectionGoal` §2.3'teki dört değerin yalnız ikisini taşıyor (`None`, `Column`); spike'ın komutları kullanmıyor.
- "Bir karakter" bir Unicode skaler değeri, grafem kümesi değil (grafemler M1).
- §2.3'teki öteki komutlar (yapıştırmayı dağıtma, yukarı/aşağı imleç, sütun seçimi…) ED-M1-11/12'nin işi; burada yok.

## 2. Testler

`cargo test -p kod_select`: 16 birim test + 1 model testi.

- **Birim testler:** 100 imleçte tek işlem ve 100 aralık; 10 imleçte kelime yazmak (her tuş bir işlem);
  seçimin yerine yazmak; geri silmede buluşan imleçlerin birleşmesi; metnin başında geri silme işlem üretmez;
  é/€/😀 üzerinden silme; ajan düzenlemesiyle imleçlerin kayması; seçim kenarları; `refresh`; birleşmede en yeni kimlik.
  Ayrıca: günlüğün son kaydı olmadan yeniden oynatma 100 imleçli tuştan önceki metni veriyor.
  İnceleme (PR #145) sonrası dört test daha: `EditStep::before` komuttan önceki kümenin aynısı (çapalar, kimlikler,
  yön) ve eski ile yeni metinde doğru yere çözülüyor; kimlikler düzenlemeden sonra korunuyor, birleşmede yenisi
  kalıyor; daralıp imlece dönen seçim artık ters (`reversed`) değil; boş listeyle `select` en yeni seçimi başındaki
  (head) imlece indiriyor. İncelemenin hayatta kalan dört bozması (`before` düzenlemeden sonra alınır, imleç
  `reversed` kalır, kimlik düzenlemede kaybolur, `select`'te baş yanlış seçilir) bu testlerle denendi; dördü de düşüyor.
- **Model testi (proptest, plan/10 T-0.3):** `src/model.rs`. Model bir `String` ve `(başlangıç, son)` listesi; çapa,
  fragment, rope bilmiyor, kaymaları crate belgesindeki kurallarla kendisi hesaplıyor. Rastgele metin (é, €, 😀,
  satır sonları), 1–12 seçim, 40'a kadar eylem: yazma, geri silme, ileri silme, başka yazarın düzenlemesi, seçim ekleme.
  Her eylemden sonra metin, seçimler, işlem sayısı (+1 ya da 0), aralık sayısı ve yazar karşılaştırılıyor; sonunda
  günlük yeni bir tampona yeniden oynatılıyor ve `check_invariants` koşuyor.
  - Yerelde (macOS arm64, release) 20.000 vaka yeşil. CI'da Linux ve Windows'ta release, 20× vaka (5.120) yeşil
    (beş koşuda da).
  - Testin işe yaradığını görmek için iki kasıtlı bozma denendi: imleç çapasını `Right` yapmak ve imleç–seçim
    birleştirme kuralını değiştirmek. İkisini de model testi ilk saniyede yakaladı.
- **Fuzz hedefi:** `crates/kod_select/fuzz` (kendi çalışma alanı; `rust-toolchain.toml` ile tarihli nightly
  `nightly-2026-12-24`, cargo-fuzz 0.13.2). Baytları metin, seçim ve eylem listesine çeviriyor, aynı modelle
  karşılaştırıyor. Yerelde 120 s: 228.580 koşu. CI'da (Linux) 60 s, beş koşuda 108.788–138.713 koşu. Bulgu yok.
  Küçültülmüş derlem 5,6 MB olduğu için depoya konmadı.
  - Lisans: `libfuzzer-sys` `(MIT OR Apache-2.0) AND NCSA`. plan/13'teki 24 Aralık kararıyla NCSA yalnız bu paket ve
    yalnız fuzz çalışma alanında serbest; fuzz çalışma alanının kendi `deny.toml`'u var (S4 listesi + yalnız
    `libfuzzer-sys` için istisna) ve CI orada da `cargo deny check` koşuyor (koşu 4 ve 5'te yeşil).
  - `fuzz/Cargo.lock` güncel; CI `cargo metadata --locked` ile denetliyor ve fuzz koşusundan sonra dosyanın
    değişmediğine bakıyor (cargo-fuzz 0.13.2'de `--locked` yok).

## 3. Ölçüm

### 3.1 Duvar saati (`benches/multi_cursor.rs`)

Tuş = komutun tamamı: seçimleri çözmek, aralıkları kurmak, tek `Operation::Edit`, yeni imleçleri çapalamak.
Dosyalar: `small` ~100 KB, `large` ~4 MB (~100 bin satır, kod benzeri, %5 çok baytlı karakter). Her biri `fresh`
(açıldığı gibi) ya da `edited` (başka yazarın 10.000 rastgele düzenlemesinden sonra, ~19–20 bin fragment, çok mezar
taşı). İmleçler satır sonlarına eşit aralıkla. 200 tuş yazma, sonra 200 geri silme; her tuş ayrı ölçüldü.
Bütçe (plan/04 §5.1): ≤ 2 ms + imleç başına 10 µs (100 imleç: 2,99 ms; 1.000 imleç: 11,99 ms).

Beş CI koşusu; tabloların hepsi `spikes/c82jnn/logs/` altındaki dosyalardan. Sayılan koşular yalnız aşağıdaki
beş koşu (1–5). Raporu değiştiren her commit CI'da yeni bir ölçüm koşusu başlattığı için rapor kendi başının koşusunu
içeremez: koşu 5'i ekleyen `a17a066`'nın koşusu (51668866579, "koşu 6") bu tablolarda ve sayımlarda **yok**. O koşu
raporun bütün aralıklarının içinde kaldı (100 imleç 1,44–4,46 ms; komut sayıları koşu 2–4 ile aynı); 100 imleçte bir
yazma ve iki geri silme ölçümü bütçenin üstündeydi. Release, tek iş parçacığı,
4 çekirdekli koşucular. Commit sütunu PR dalındaki commit; CI'ın `GITHUB_SHA`'sı (makine dosyalarındaki `commit:`)
GitHub'ın PR için kurduğu birleştirme (merge) commit'i, dalda yok.

| koşu | run | dal commit'i | birleştirme commit'i | Linux işlemcisi | Windows işlemcisi |
|---|---|---|---|---|---|
| 1 | 51659726018 | `fbef681` (sonra yeniden tabanlandı; `kod_select` ve betik `2c39efc` ile aynı) | `27af1d7` | AMD EPYC 9V45 | AMD EPYC 9V74 |
| 2 | 51661577304 | `aa642da` | `3e233b5` | AMD EPYC 9V74 | AMD EPYC 7763 |
| 3 | 51662349260 | `637c0d0` | `eba157a` | Intel Xeon Platinum 8573C | AMD EPYC 9V74 |
| 4 | 51667128499 | `69860af` (inceleme düzeltmeleri: testler, fuzz çalışma alanı) | `6408dcf` | AMD EPYC 9V45 | AMD EPYC 7763 |
| 5 | 51667968372 | `056c2c0` (koşu 4'ün kodu + rapor; `spikes/s4` aynı) | `569bef0` | AMD EPYC 9V74 | AMD EPYC 7763 |

Koşu başına p95 aralığı (µs) ve bütçeyi aşan ölçüm sayısı (her hücrede 8 senaryo):

| koşu | 10 imleç Linux | 10 imleç Windows | 100 imleç Linux | 100 imleç Windows | 1.000 imleç Linux | 1.000 imleç Windows |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 100–194 | 130–284 | 1.024–2.222 | 1.298–**3.312** (1/8) | 16.325–27.297 (8/8) | 20.241–31.594 (8/8) |
| 2 | 159–315 | 172–377 | 1.748–**3.706** (2/8) | 1.754–**3.459** (1/8) | 24.388–39.513 (8/8) | 21.105–37.916 (8/8) |
| 3 | 136–320 | 165–532 | 1.701–**3.196** (1/8) | 1.712–**4.842** (3/8) | 18.678–33.874 (8/8) | 24.418–45.011 (8/8) |
| 4 | 99–297 | 210–360 | 1.095–1.955 | 1.640–**3.494** (2/8) | 14.335–27.510 (8/8) | 20.376–58.723 (8/8) |
| 5 | 131–260 | 193–633 | 1.486–2.930 | 1.972–**3.561** (2/8) | 22.555–34.813 (8/8) | 21.537–45.188 (8/8) |

100 imleç, senaryo başına p95 (µs; L = Linux, W = Windows; kalın: 2,99 ms bütçesinin üstünde):

| dosya | geçmiş | tuş | 1 L | 1 W | 2 L | 2 W | 3 L | 3 W | 4 L | 4 W | 5 L | 5 W |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| small | fresh | yazma | 1.024 | 1.298 | 1.760 | 1.754 | 1.701 | 1.712 | 1.098 | 1.640 | 1.497 | 1.972 |
| small | fresh | geri silme | 1.338 | 1.900 | 2.258 | 2.355 | 2.140 | 2.279 | 1.399 | 2.979 | 1.898 | 2.297 |
| small | edited | yazma | 1.032 | 1.380 | 1.748 | 1.768 | 1.725 | 1.953 | 1.095 | 1.772 | 1.486 | 2.204 |
| small | edited | geri silme | 1.426 | 1.921 | 2.401 | 2.492 | 2.601 | 2.478 | 1.482 | 2.396 | 2.026 | **3.551** |
| large | fresh | yazma | 2.222 | 1.760 | 2.434 | 2.139 | 2.201 | 2.349 | 1.400 | 2.140 | 2.010 | 2.133 |
| large | fresh | geri silme | 1.609 | 2.224 | **3.130** | 2.804 | 2.757 | **3.201** | 1.955 | **3.051** | 2.811 | 2.873 |
| large | edited | yazma | 1.458 | 2.543 | 2.522 | 2.476 | 2.588 | **4.842** | 1.538 | 2.602 | 2.400 | 2.524 |
| large | edited | geri silme | 1.808 | **3.312** | **3.706** | **3.459** | **3.196** | **4.518** | 1.930 | **3.494** | 2.930 | **3.561** |

1 imleçte p95 her yerde 9–51 µs. Tam tablolar (p50, p95, en kötü): `spikes/c82jnn/logs/run*/bench-*.md`.

**Okuma.** 100 imleç bütçenin sınırında ve ücretsiz CI'da bütçe **güvenilir biçimde tutmuyor**: aynı kod, koşucunun
işlemcisine göre 100 imleçte p95 1,02 ile 4,84 ms arasında. 80 ölçümün 12'si bütçenin üstünde; yazmada da (1/40),
geri silmede daha sık (11/40), en çok 4 MB dosyada geri silmede (10/20). Komut sayıları beş koşuda %0,01'den az
oynuyor (§3.2), yani koşular arasındaki fark kodda değil, koşucu donanımında. Aynı senaryoda en yavaş koşu en
hızlısının Linux'ta 1,69–2,05 katı, Windows'ta 1,33–1,96 katı (100 imleç). Bu yüzden karar komut sayısına ya da sahibin makinesindeki sakin bir
koşuya dayanmalı, CI duvar saatine değil.

Yerel (macOS arm64, Apple M serisi): makine yüklüydü (yük ortalaması 12–16, başka ajanlar çalışıyordu), sayılar
gürültülü ve yalnız gösterge: 100 imleçte p95 1,5–6,9 ms, 1.000 imleçte 24–55 ms. Sakin makinede elle koşulmadı.

### 3.2 Komut sayımı (Linux CI, valgrind 3.22 cachegrind, x86_64)

Tablo koşu 2–4'ün sayıları; bu üç koşuda bayt bayt aynı. Koşu 1 bir satırda bir komut farklı (`large edited 10
yazma`: 1.784.893). Koşu 5 (aynı kod, aynı koşucu imajı ve valgrind sürümü) satır başına 0–1.419 komut farklı, en çok
%0,008 (`large edited 100 geri silme`: 18.819.816). Komut sayımı işinin koşucusu işlemcisini kaydetmiyor; büyük
olasılıkla glibc işlemciye göre başka `memcpy` sürümü seçti, ama bu doğrulanmadı. Çıktılar:
`spikes/c82jnn/logs/run*/instructions.md`.

Her senaryo iki kez koşuyor: 0 ölçülen tuşla ve K tuşla; kurulum aynı ve belirlenimci, fark / K = tuş başına komut.

| dosya | geçmiş | imleç | tuş | tuş başına komut | imleç başına |
|---|---|---:|---|---:|---:|
| large | fresh | 1 | yazma | 91.176 | 91.176 |
| large | fresh | 10 | yazma | 1.263.595 | 126.359 |
| large | fresh | 100 | yazma | 12.263.437 | 122.634 |
| large | edited | 1 | yazma | 142.899 | 142.899 |
| large | edited | 10 | yazma | 1.784.894 | 178.489 |
| large | edited | 100 | yazma | 14.747.337 | 147.473 |
| large | edited | 100 | geri silme | 18.818.397 | 188.183 |
| large | edited | 1.000 | yazma (20 tuş) | 106.342.175 | 106.342 |

İmleç başına maliyet imleç sayısıyla büyümüyor (106–188 bin): ölçekleme doğrusal. Sorun sabit çarpan: imleç başına
~10–48 µs (koşucuya göre), bütçenin eğimi ise 10 µs.

### 3.3 Süre nereye gidiyor (`examples/phases.rs`)

~90 KB dosya, 100 tuş, tuş başına µs (Linux CI, koşu 1). Örnek `insert_at_selections`'ı çağırmıyor, onun adımlarını
ayrı ayrı yeniden yapıp her birini ölçüyor; son sütun düz bir rope üzerinde ayrı bir döngü. Aşağıdaki yüzdeler bu
yüzden tahmin; ama on ölçümde (beş koşu × iki işletim sistemi) birbirine yakın çıkıyor.

| imleç | seçimleri çöz | `Buffer::edit` | yeni imleçleri çapala | yalnız N × `Rope::replace` |
|---:|---:|---:|---:|---:|
| 1 | 0,5 | 6,7 | 0,4 | 2,7 |
| 10 | 3,1 | 61,9 | 5,1 | 37,5 |
| 100 | 23,0 | 670,4 | 54,5 | 424,9 |
| 1.000 | 277,6 | 8.031,1 | 713,1 | 4.191,7 |

- 100 imleçte `kod_select`'in kendi payı (çözme + çapalama) on ölçümde %9–11. Sürenin %89–91'i `kod_text`'in
  `Buffer::edit`'inde.
- Aynı sayıda düz `Rope::replace`, `Buffer::edit`'in süresinin %58–69'u kadar tutuyor: `apply_edits` her aralık için
  ayrı bir `Rope::replace` çağırıyor ve her çağrı ağacı önek dilimi + sonek olarak yeniden kuruyor (O(log n), ama
  ~4 µs sabit).
- Her tuşta her imleç yeni bir fragment açıyor (100 imleç × 100 tuş = 10.101 fragment); ardışık yazma aynı
  fragmenta eklenmiyor.

## 4. plan/09 bütçeleriyle karşılaştırma

Beş CI koşusunun hepsi (§3.1):

- **B4a (yazma, CPU, giriş → GPU'ya gönderim, p95 ≤ 2 ms, tek imleç):** çekirdeğin payı 1 imleçte p95 9–51 µs
  (Linux/Windows CI), bütçenin en çok %2,6'sı. Kalan pay görüntü ve çizimin.
- **04 §5.1 çoklu imleç bütçesi (≤ 2 ms + 10 µs/imleç):**
  - 10 imleç: her koşuda rahat (en kötü p95 0,63 ms / bütçe 2,09 ms).
  - 100 imleç: **tutmuyor.** p95 1,02–4,84 ms; 80 ölçümün 12'si 2,99 ms'nin üstünde (yazma 1/40, en kötü 4,84 ms;
    geri silme 11/40, en kötü 4,52 ms).
  - 1.000 imleç: 80 ölçümün hepsinde üstünde, 1,2–4,9 kat (14,3–58,7 ms / 11,99 ms).
- **Hedefte "≤ 3 ms on R-mac":** R-mac yok (plan/13, 24 Aralık sahip kararı). Bu CI koşucuları R-mac'in yerini
  tutmaz: x86 sunucu işlemcisi, paylaşımlı makine.
- **B20 (100 bin satırlık dosyada 1.000 hunk ile tuş, ≤ 0,05 ms):** burada ölçülmedi (hunk defteri bu işte yok).

## 5. Sınırlar ve sonraki işlere notlar

- **Gerçek geri alma:** mnn733'ün ilk PR'ında her `Buffer::edit` kendi tek işlemlik işlemi (transaction) olacak
  (koordinatörün notu). Yani 100 imleçli tuş zaten tek adım; bu PR o birleşmeden önce girerse, birleşince 100 imleçli
  tuşu tek `undo` ile geri alan bir test eklenmeli. O PR önce girerse bu PR yeniden tabanlanıp test eklenecek.
- **1.000 imleç bütçesi ve 100 imleçteki aşımlar için** (z68jk3 ve `kod_text`/`kod_rope` sahiplerine,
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
cd crates/kod_select/fuzz && cargo fuzz run multi_cursor -- -max_total_time=60   # tarihli nightly, kendi toolchain dosyası
cd crates/kod_select/fuzz && cargo deny check                                      # fuzz çalışma alanının kendi deny.toml'u
```

CI: `.github/workflows/s4-kod-select.yml` (Linux ve Windows; komut sayımı, fuzz ve fuzz çalışma alanının
`cargo deny`'ı yalnız Linux). Koşu çıktıları: `spikes/c82jnn/logs/run<N>-<run id>/`; sayıları bu dosyalardan
çıkarmak için bir betik kullanıldı, depoya konmadı.

Lisans: yeni bağımlılık yalnız `proptest` (dev, MIT/Apache-2.0, `kod_text` ile aynı sürüm) ve fuzz çalışma alanında
`libfuzzer-sys` (`(MIT OR Apache-2.0) AND NCSA`; plan/13 kararıyla yalnız fuzz çalışma alanında serbest). GPL kod yok;
`cargo deny check` S4 çalışma alanında da fuzz çalışma alanında da yeşil.
