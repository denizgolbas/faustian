# 1p6q73 · ED-S4-09: büyük dosya görüntüleyici prototipi (pread blok önbelleği + paralel satır dizini)

Deneme S4-c'nin alt işi. Soru: plan/04-editor-core-deep.md §2.10 ve §5.2'deki tasarım (mmap yok;
`pread` + 64 KB blok LRU, paralel seyrek satır dizini) 1 GB'lık dosyada B9–B11 bütçelerinin içinde
kalıyor mu, ve görüntülenirken dosya kesilince (truncate) çöküyor mu?

**Kısa cevap: evet, üç işletim sisteminde de bütçelerin çok altında; kesme hiçbir yerde çökertmedi.**

## Ne yapıldı

- `spikes/s4/crates/kod_bigfile` (önceden boş kabuk) dolduruldu. GPUI yok, tek bağımlılık `memchr`.
  - `ByteSource` trait'i ve `PreadSource`: Unix'te `pread` (`FileExt::read_at`), Windows'ta
    `ReadFile` + offset (`seek_read`). Uzunluk her seferinde dosya sisteminden okunur.
  - 64 KB bloklu LRU önbellek, üst sınır 16 MB.
  - Seyrek satır dizini: en çok 1024 satırda bir `(satır, bayt)` kontrol noktası. 4 MB parçalar,
    N iş parçacığı; **her iş parçacığı kendi dosya tutamacını açar** (Windows aynı eşzamanlı
    tutamaçtaki okumaları sıraya koyar).
  - İlk ekran (tek 64 KB okuma) ve son ekran (geriye tarama) dizin beklemez.
  - Paralel düz metin arama (`memmem`), parçalar arasında `iğne_boyu − 1` bayt örtüşme.
  - `refresh()`: dosya kısaldıysa ya da yerine başka dosya geldiyse (inode / Windows'ta oluşturma
    zamanı) önbelleği ve dizini atar, gerekirse yeniden açar.
- Testler (`tests/viewer.rs`, 7 test): saf `split('\n')` ile karşılaştırma (boş dosya, CRLF, sonda
  satır sonu yok, parça sınırına denk gelen satır sonları, 64 KB'den uzun satır), parça sınırını
  aşan arama eşleşmeleri, iptal, **görüntülerken kesme**, **dizin kurulurken kesme** (20 tur,
  farklı noktalar), dönen log (rename + yeni dosya).
- Sonda: `examples/bigfile_probe.rs` (`gen` / `run` / `truncate`) ve `spikes/s4/scripts/bigfile-1g.sh`.
  1 GB'lık fixture her seferinde geçici dizinde üretilir ve sonra silinir; depoya girmez.
- CI: `.github/workflows/s4-bigfile.yml`, `macos-15`, `windows-2025`, `ubuntu-24.04` (ücretsiz
  GitHub koşucuları). Ham sonuçlar artifact olarak yüklenir ve iş özetine yazılır.

## Ölçüm düzeni

- Fixture: 1 GiB (1.073.741.824 bayt), 8.788.841 satır, log biçiminde 60–160 baytlık satırlar,
  500'de 1'i `ERROR`. Belirlenimci (aynı tohum → aynı dosya).
- Her ölçüm 3 kez (git: 30 rastgele ekran). Zaman: süreç içinde `Instant`. **Pencere çizimi dahil
  değil** (çekirdekte GPUI yok); B9'un "ilk ekran" süresine pencere açma ve çizim eklenecek.
- Bellek: plan/09'un ölçütü, süreç içinden: macOS `phys_footprint`, Linux PSS
  (`/proc/self/smaps_rollup`), Windows özel bayt (`PrivateUsage`). 10 ms'de bir örnekleyen iş
  parçacığı tepeyi tutar; "eklenen" = tepe − `open` öncesi değer. Bu tepe üç dizin kurma, iki tür
  aramanın üçer turu ve 30 rastgele ekranın hepsini kapsar.
- "warm-after-gen": dosya yeni yazıldığı için sayfa önbelleğinde. "cold": sayfa önbelleği
  boşaltıldıktan sonra (Linux `drop_caches`; macOS `purge` CI'da, yerelde parola istediği için
  yapılmadı; Windows'ta karşılığı yok, atlandı). "warm": hemen ardından.
- Makine yükü her koşunun `results/*/machine.txt` dosyasında. Referans makine yok (sahip kararı,
  plan/13); sayılar sahibin makinesi ve GitHub'ın ücretsiz koşucularından.

| Koşu | Makine | Yük |
|---|---|---|
| `results/local-macos` | Apple M5, 10 çekirdek, 32 GB, macOS 25.5 (sahibin makinesi) | load average **~12–13** (yanında başka ajanlar derliyordu): gürültülü üst sınır |
| `results/ci-ubuntu-24.04` | AMD EPYC 7763, 4 vCPU, 16 GB | load ~0,7–1,0 |
| `results/ci-windows-2025` | Intel (Family 6 Model 173), 4 vCPU | ölçülemedi (`uptime` yok) |

## Sonuçlar (1 GB, 4 iş parçacığı; ms, üç koşunun hepsi)

| Ölçüt (bütçe) | macOS yerel M5 (warm) | Linux CI (cold) | Linux CI (warm) | Windows CI (warm) |
|---|---|---|---|---|
| **B9** açılış → ilk 60 satır (≤ 500 ms) | 0,07 / 0,03 / 0,02 | **0,47** / 0,03 / 0,02 | 0,13 / 0,03 / 0,02 | 0,31 / 0,14 / 0,14 |
| **B10a** sona git, son 60 satır (≤ 300 ms) | 0,01 / 0,01 / 0,01 | **0,23** / 0,06 / 0,05 | 0,02 / 0,05 / 0,05 | 0,15 / 0,12 / 0,10 |
| **B10b** tam arama, eşleşme yok (≤ 2 s warm) | 91 / 76 / 74 | 58 / 56 / 54 * | 57 / 55 / 57 | 152 / 193 / 136 |
| tam arama, `ERROR` (17.497 eşleşme) | 51 / 53 / 60 | 43 / 43 / 42 * | 47 / 55 / 44 | 134 / 134 / 136 |
| satır dizini (arka planda; bütçesi yok) | 74 / 75 / 79 | **2.428** / 61 / 58 | 246 / 60 / 60 | 163 / 156 / 152 |
| dizinden sonra rastgele ekran (medyan / en kötü) | 0,59 / 3,9 | 1,16 / 1,96 | 1,18 / 2,01 | 1,19 / 20,7 |
| **B11** eklenen bellek (≤ 100 MB) | **42,6 MB** | **27,9 MB** | **27,9 MB** | **23,6 MB** |
| dizin boyutu | 136 KB | 136 KB | 136 KB | 136 KB |

\* Linux "cold" satırındaki aramalar, dizin dosyayı önbelleğe çektikten sonra koştu; yani yarı
sıcak. Gerçekten soğuk bir tam taramanın süresi soğuk dizin süresine yakındır: bu koşucunun
diskinde ~2,4 s (~440 MB/s). B10b'nin bütçesi zaten "warm" diyor; soğuk diskte 1 GB'ı 2 s'de
taramak diskin hızına bağlı, yazılımın değil.

Kesme (`truncate` alt komutu): dizin ve arama koşarken, başka bir tutamaçla dosya 1 GB'tan 512 MB'a
indirildi.

| | macOS yerel | Linux CI | Windows CI |
|---|---|---|---|
| `set_len` çağrısı başarılı mı | evet (18 ms) | evet (96 ms) | **evet (41 ms)** |
| çökme / hata | yok | yok | yok |
| arama kesmeyi gördü (`truncated_during_scan`) | evet, 512 MB taradı | evet | evet |
| eski sondaki satırlar / `last_lines` | 60 / 60 satır döndü | 60 / 60 | 60 / 60 |
| `refresh()` | `Shrunk { 1 GB → 512 MB }` | aynı | aynı |
| yeniden dizin | 512 MB, doğru | aynı | aynı |

Windows satırı §5.2'nin 3. gerekçesini doğruluyor: görüntüleyici dosyayı açık tutarken yazan süreç
dosyayı kısaltabiliyor (eşleme olsaydı `SetEndOfFile` `ERROR_USER_MAPPED_FILE` ile düşerdi).

## Kabul ölçütü

> ED-S4-09: 1 GB fixture on R-mac, R-win and R-linux: first screen ≤ 500 ms, end ≤ 300 ms, full
> search ≤ 2 s, memory added ≤ 100 MB (09's metric per OS). Truncating the file while viewing
> causes no crash

- R-mac, R-win, R-linux alınmadı (sahip kararı, plan/13 §"Referans makine alınmayacak"). Yerine
  sahibin makinesi (macOS) ve GitHub'ın ücretsiz `macos-15`, `windows-2025`, `ubuntu-24.04`
  koşucuları kullanıldı.
- İlk ekran, son, tam arama ve bellek ölçülen üç ortamın üçünde de bütçenin içinde; en yakın değer
  bellek (en çok %43). Kesme hiçbir ortamda çökertmedi.
- macOS sahibin makinesinde ölçüldü; plan/13'e göre kapı zaten "sahibin makinesindeki tek koşu".
  CI'daki `macos-15` işi de aynı betiği koşuyor, ama rapor yazılırken GitHub'ın macOS kuyruğunda
  40 dakikadan uzun süre bekliyordu. Sonucu PR'ın `s4-bigfile` koşusunun artifact'ında
  (`bigfile-1g-macos-15`) ve iş özetinde çıkacak; bu rapora eklenmedi.

## Bellek neden 24–43 MB, 16 MB değil

Tasarımın kalıcı payı küçük: dizin 136 KB, önbellek bu koşuda 5,6 MB (üst sınır 16 MB). Tepe,
tarama sırasında her iş parçacığının 4 MB'lık tamponundan geliyor (4 × 4 MB = 16 MB), artı
ayırıcının geri vermediği bellek ve iş parçacığı yığınları. macOS'te tepenin daha yüksek olması
büyük olasılıkla ayırıcının bıraktığı tamponları hemen geri vermemesinden. Gerekirse tamponlar
iş parçacıkları arasında yeniden kullanılarak ya da 1 MB'lık parçalarla düşürülebilir; bütçe
için gerekmiyor.

## İnceleme sonrası düzeltme (PR #137 incelemesi)

- **Eski önbellek:** önbellek eskiden yalnız `refresh()` ile temizleniyordu. Dosya büyüdüğünde
  sondaki kısa blok, kesilip yeniden yazıldığında da eski bloklar dönüyordu. Çökme yoktu, ama
  yanlış metin gösteriliyordu. Şimdi:
  - Her `read_cached` önce dosyanın boyunu ve değişme zamanını (`fstat`, üç işletim sisteminde de
    ucuz) önbelleğin doldurulduğu andakiyle karşılaştırıyor; fark varsa bütün bloklar atılıyor.
  - Kısa blok (dosyanın son bloğu) hiç önbelleğe girmiyor.
  - Testler: kuyruğu okuduktan sonra büyüme (blok sınırında da), ortayı okuduktan sonra kesip
    yeniden yazma, ortanın altına kesme. Hiçbirinde `refresh()` çağrılmıyor. İkisi eski kodda
    başarısızdı, şimdi geçiyor.
- **Bilinen sınır:** boyu değişmeyen ve değişme zamanı dosya sisteminin çözünürlüğü içinde kalan
  yerinde yeniden yazma fark edilmez. APFS, ext4 ve NTFS'te çözünürlük ns ile 100 ns arası; FAT ve
  bazı ağ dosya sistemlerinde 1–2 s. Satır dizini de dosya değişince bayatlar: baytlar artık hep
  güncel, ama satır numaraları `refresh()` + yeniden dizine kadar eski dizine göre. İzleyici
  (ED-M1-21) değişikliği görünce zaten `refresh()` çağıracak.
- **Önbellek sınırı:** 356 farklı blok okunan bir testte önbellek hiçbir an 16 MB'ı aşmıyor.
- **Girdiye bağlı ayırma boyları:** `read_cached(len)` en çok `MAX_READ` = 16 MB ayırır ve dosyada
  kalan kadarıyla sınırlanır. `last_lines` geriye en çok 16 MB − 64 KB tarar. Arama metni en çok
  `MAX_NEEDLE` = 64 KB olabilir (daha uzunu `InvalidInput` ile reddedilir); bu yüzden iş parçacığı
  başına tampon en çok 4 MB + 64 KB.
- **Yeniden ölçülmedi:** her okumaya bir `fstat` eklendi. 1 GB sondası bu makinede yeniden
  koşulmadı (koordinatör kararı). Yukarıdaki tablolar düzeltmeden önceki koddan.

## Bilerek yapılmayanlar (ED-M1-21'e kalanlar)

- Büyüyen dosyayı izleme ("follow"): `refresh()` büyümeyi bildiriyor (`Grew`) ama dizini son
  ofsetten uzatmıyor.
- UTF-16 ve eski kodlamalar; regex arama (`regex` önfiltresi); `posix_fadvise(SEQUENTIAL)` /
  `F_RDAHEAD` ipuçları. Bunlar olmadan da süreler bütçenin çok altında kaldı.
- Windows'ta dosya kimliği: kararlı std'de dosya kimliği (file index) yok, oluşturma zamanı
  kullanıldı. Ürün kodunda `GetFileInformationByHandle` kullanılmalı.
- Windows'ta soğuk önbellek ölçümü (önbelleği boşaltmanın ücretsiz, yönetici gerektirmeyen bir
  yolu yok).
- GPUI'de çizim: ilk ekranın pencereye çizilmesi bu işin kapsamı dışında.

## Yeniden üretme

```sh
cd spikes/s4
cargo test -p kod_bigfile
scripts/bigfile-1g.sh /tmp/bigfile-out              # 1 GB, warm + truncate
scripts/bigfile-1g.sh /tmp/bigfile-out 1073741824 cold   # parolasız sudo varsa cold da
```
