# S12: v2'nin temel ölçümü, GitHub macOS koşucusunda: rapor (7sveb0, T-0.6)

Kaynak: plan/00-ana-plan-tr.md S12 ("v2 temel ölçümü") ve plan/09 §1'deki bütçeler: B6, B8, B10, B16. Ölçülen: herkese açık `v2.0.0-beta.22` zip'i (sha256 iş akışında sabit), `bench/v2/bench.mjs` ile, `.github/workflows/v2-baseline.yml` iş akışından, elle başlatılarak.

## Kısa yanıt

**Aşağıdaki tablonun bütün sayıları bir GitHub koşucusundan: Intel i7-8700B (x64), 4 çekirdek, 14 GB, macOS 15.8.3. M5 değil, R-mac değil.** Apple silikonlu koşucunun (macos-15, arm64) seti ayrı bölümde: "arm64 seti". İki set birbirine karıştırılmaz; v3 bu sayılarla ancak aynı mimarideki koşucuda ölçülürse karşılaştırılır.

| bütçe | ölçü | v2, koşucu (Intel x64, M5 değil), 5 koşunun ortancası | kapı (plan/09) | bu sayının sınırı |
|---|---|---|---|---|
| B6 | bestecide yazma, keydown → kare, p95 | **33,5 ms** (p50 6,1 ms) | p95 ≤ 16 ms | Yalnız sayfanın içi: keydown olayının zamanı → sonraki `requestAnimationFrame`'den sonrası (kare üretildi, gösterilmedi). Koşucuda sohbet sayfası ~30 Hz çiziyor: bir tuş sonraki kareyi 33 ms'ye kadar bekliyor. p95 bu yüzden kare aralığını izliyor; kapıyla doğrudan karşılaştırılamaz. |
| B8 | 5000 öğelik sohbeti kaydırmak, düşen kare | **0** (bir koşuda 9) | 120 Hz'de 0 | Kare aralığı **33,3 ms** (~30 Hz), 120 Hz değil, M5'teki ~75 Hz de değil. Düşen kare bu hızda sayıldığı için kapıyla karşılaştırılamaz. Karenin ana iş parçacığı işi p95 5,4 ms. |
| B10 | 1 GB günlük: son satıra atlama | **100 ms** | ≤ 300 ms | Sıcak sayfa önbelleği, VS Code'un büyük dosya editörü. |
| B10 | 1 GB günlük: bütün dosyada arama | **522 ms** (bir koşuda 2198 ms) | ≤ 2 s sıcak | 2198 ms'lik koşu yüksek yükte başladı (aşağıda). |
| B16 | boşta CPU, 5 boş sohbet, pencere arkada | **%2,96** tek çekirdeğin | ≤ %0,5 | `--disable-backgrounding-occluded-windows`, `--disable-renderer-backgrounding` ve `--disable-background-timer-throttling` olmadan başlatıldı (arka pencere normalde böyle koşar). Pencere hiç gösterilmeyen bir LSUIElement kopyası. |
| B16 | boşta uyanma | **40,5 /s** | ≤ 10 /s | Aynı koşu. macOS'un paket boşta ve kesme uyanmaları. |

**B16: v2 kapıyı aşıyor (CPU yaklaşık 6 kat, uyanma 4 kat). Bu bir bulgu, düzeltilecek bir şey değil: v3 için temel bu.**

Gözcü açıktı ve yalnız raporladı: 40 senaryo koşusunun (2 set × 5 koşu × 4 senaryo) hiçbirinde kopya öne gelmedi.

## Koşular (ana set: 52460798839, v3 cb654108)

Koşucu: `Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz, 4 cpus, 14 GB, macOS 15.8.3`, x64 zip. Her koşu dört senaryoyu sırayla koşar; her senaryo kendi kopyasını temiz HOME ile başlatır.

| koşu | type-200 başında yük (1 dk) | B6 p50 | B6 p95 | B8 düşen | B8 kare aralığı | B8 iş p95 | B10 atlama | B10 arama | B16 CPU % | B16 uyanma/s |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 18,36 ⚠ | 7,7 | 35,3 | 0 | 33,3 | 5,5 | 94 | 649 | 2,96 | 30,9 |
| 2 | 7,25 | 6,0 | 33,9 | 9 | 33,0 | 5,4 | 92 | 467 | 4,50 | 103,8 |
| 3 | 3,15 | 6,1 | 33,2 | 0 | 33,4 | 4,1 | 101 | 2198 ⚠ | 3,78 | 90,3 |
| 4 | 4,95 | 5,8 | 33,5 | 0 | 33,3 | 5,6 | 100 | 507 | 1,38 | 29,0 |
| 5 | 10,29 ⚠ | 6,4 | 32,3 | 0 | 33,5 | 4,4 | 110 | 522 | 0,92 | 40,5 |
| **ortanca** | | **6,1** | **33,5** | **0** | **33,3** | **5,4** | **100** | **522** | **2,96** | **40,5** |

- Bütün süreler ms.
- B6 her koşuda 200 tuştan 200'ünü bestecide saydı; besteci hiç odak kaybetmedi (sonuç notunda `{"input":200}, blurs 0`).
- ⚠: o senaryo 1 dakikalık yük ortalaması 8'in (çekirdek sayısının iki katı) üstündeyken başladı. Her senaryonun başındaki yük `intel-52460798839/load.txt`'de. Koşucunun yükü neredeyse her senaryoda 4 çekirdeğin üstündeydi; ayrıca işaretlenmedi.
- B10 aramanın 2198 ms'lik koşusu yük 10,80'de başladı (open-1gb, koşu 3).
- B16'nın 2. ve 3. koşulardaki 90–104 uyanma/s'si ötekilerin 2–3 katı. Yük o sırada 5,72 ve 7,16'ydı; neden bilinmiyor. Ortanca onları dışarıda bırakıyor.
- Sohbet açılışı (scroll-chat-5000): 3,4–8,5 s. Bu bir S12 bütçesi değil.

## Aynı senaryoların ölçtüğü öteki sayılar (S12 bütçesi değil)

Aynı koşulardan, yalnız bilgi için; ayrıntı ham verilerde.

| bütçe | ölçü | v2, koşucu (Intel x64, M5 değil), ortanca | kapı | v2, M5 (plan/09'daki "v2 now") |
|---|---|---|---|---|
| B4b | küçük dosyada yazma, keydown → kare, p95 | 42,8 ms | p95 ≤ 10 ms | p50 8,1 / p95 12 ms |
| B5b | 100k satırlık dosyada yazma, p95 | 102,4 ms | p95 ≤ 10 ms | p50 10,5 / p95 15 ms |
| B9 | 1 GB günlük, ilk ekran | 26,6 s | ≤ 500 ms | — |
| B11 | 1 GB günlük açıkken eklenen bellek | 965 MB | ≤ 100 MB | — |

M5 sütunu yalnız koşucunun ne kadar yavaş olduğunu göstermek için. İki sütun farklı makinelerden, birbiriyle karşılaştırılmaz.

## İlk set (52444629543, v3 bf6328f9): B6 hariç

Bu set B6 düzeltmesinden (#1175) önce koşuldu. **B6'sı ölçüm değil:** her koşuda yaklaşık 199 keydown sayıldı, ama bestecide 200 karakterden yalnız 5–31'i vardı. Açılış turu yazarken bitiyordu ve besteci odağını sayfanın gövdesine kaptırıyordu. Öteki bütçeler aynı yoldan ölçüldüğü için ayrı satırda duruyor; ana setle karıştırılmadı.

| | B8 düşen | B8 kare aralığı | B8 iş p95 | B10 atlama | B10 arama | B16 CPU % | B16 uyanma/s |
|---|---|---|---|---|---|---|---|
| ilk set, ortanca | 2 | 33,3 | 18,0 | 98 | 470 | 1,70 | 38,0 |

## arm64 seti (52471138216, v3 b6d6d175): ayrı koşucu, Intel'le karıştırılmaz

Koşucu: `Apple M1 (Virtual), 3 cpus, 7 GB, macOS 15.8.3`, arm64 zip. Koşucu, M5 değil, R-mac değil. Sürücü #1179'unki: B6 yazmaya v2'nin işaretiyle (`#log .tail:not(.working):not(.empty)`) başlar ve besteci odak kaybederse odağı geri verir. Intel'in ana seti #1175'in sessizlik beklemesiyle ölçüldü; iki setin B6'sı aynı yoldan değil.

| koşu | type-200 başında yük (1 dk) | B6 p50 | B6 p95 | B8 düşen | B8 kare aralığı | B8 iş p95 | B10 atlama | B10 arama | B16 CPU % | B16 uyanma/s |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 47,82 ⚠ | 5,5 | 340,2 | 17 ⚠ | 33,3 | 37,4 ⚠ | 110 ⚠ | 1644 ⚠ | 3,74 ⚠ | 138,1 ⚠ |
| 2 | 13,70 ⚠ | 5,3 | 18,6 | 85 | 17,1 | 20,7 | 87 ⚠ | 1975 ⚠ | 3,87 ⚠ | 150,2 ⚠ |
| 3 | 6,14 ⚠ | 5,1 | 18,2 | 2 | 33,2 | 28,6 | 91 | 1405 | 1,65 | 41,7 |
| 4 | 3,34 | 4,3 | 18,7 | 2 | 32,1 | 24,7 | 71 | 740 | 1,24 | 29,4 |
| 5 | 3,17 | 4,4 | 17,9 | 0 | 33,2 | 27,4 | 76 ⚠ | 854 ⚠ | 0,56 ⚠ | 36,4 ⚠ |
| **ortanca** | | **5,1** | **18,6** | **2** | **33,2** | **27,4** | **87** | **1405** | **1,65** | **41,7** |

- Bütün süreler ms. ⚠: o senaryo 1 dakikalık yük ortalaması 6'nın (çekirdek sayısının iki katı) üstündeyken başladı; yükler `arm64-52471138216/load.txt`'de. Koşu 1 yük 47,82'de başladı: koşucu işi aldıktan hemen sonra.
- B6 her koşuda 200 tuştan 200'ünü bestecide saydı, 200 tuş gönderildi. Her koşuda besteci bir kez odak kaybetti (yazmanın 1907, 924, 2357, 2671 ve 2333. ms'sinde); sürücü odağı geri verdi, tuş kaybolmadı. Intel'deki denemede (52464761479) olduğu gibi odak sayfanın dışından alınıyor, nedeni bulunamadı.
- B6 p95 koşu 1 dışında 18–19 ms; Intel'de 32–33 ms. Bu, B8'in gördüğü 33 ms'lik kare aralığının altında: yazarken sayfa daha sık çiziyor olabilir. Bu ölçülmedi. Kapıyla yine doğrudan karşılaştırılamaz: kare üretildi, gösterilmedi.
- B8'in 2. koşusunda sayfa ~60 Hz (17,1 ms) çizdi, ötekilerde ~30 Hz; düşen 85 kare bu hızda sayıldı. Ortanca 33,2 ms'lik koşulardan.
- B10 arama bu koşucuda daha uzun (ortanca 1405 ms) ve yükle birlikte değişmiyor: en düşük yükte (3,72) başlayan koşu 3 1405 ms, 9,76'da başlayan koşu 5 854 ms.
- **Neden (tek koşuluk döküm, `b10-arama/`):** aramanın süresi bellekte, işlemcide değil. 7 GB'lık koşucuda macOS 1 GB'lık dosyanın sayfalarını sıkıştırmıştı; arama bütün dosyayı tararken onları geri açıyor. arm64'te (52519555715) arama 1758 ms sürdü: VS Code'un aramasının (`RegExp: NEEDLE-S12-END`) kendi süresi 1288 ms; aramanın ölçüldüğü 2,5 s içinde 67 306 sayfa (16 KiB'lik, ~1,03 GiB) sıkıştırıcıdan açıldı, 30 698'i sıkıştırıldı. Intel'de (52512781695, 14 GB) arama 606 ms, aynı işlevin süresi 272 ms ve sıkıştırıcı hiç çalışmadı (0 / 0). Takas iki koşucuda da boş.
- Gözcü açıktı ve yalnız raporladı: 20 senaryo koşusunun hiçbirinde kopya öne gelmedi.

Aynı koşulardan, S12 bütçesi olmayan sayılar (ortanca): B4b p95 24,0 ms, B5b p95 24,9 ms, B9 8,3 s, B11 1107 MB. Koşu 1 ve 2'nin B4b'si (89,2 ve 286,9 ms) yüksek yükte.

### Intel ve arm64 yan yana (yalnız göstermek için)

İki koşucu farklı makineler, farklı mimariler; B6'ları farklı sürücülerle ölçüldü. Sayılar birbiriyle karşılaştırılmaz, birinin ötekini düzelttiği ya da doğruladığı söylenemez.

| bütçe | ölçü | Intel x64, ortanca (52460798839) | arm64 M1 sanal, ortanca (52471138216) |
|---|---|---|---|
| B6 | keydown → kare, p95 (p50) | 33,5 (6,1) | 18,6 (5,1) |
| B8 | düşen kare / kare aralığı / iş p95 | 0 / 33,3 / 5,4 | 2 / 33,2 / 27,4 |
| B10 | son satıra atlama / arama | 100 / 522 | 87 / 1405 |
| B16 | CPU % / uyanma/s | 2,96 / 40,5 | 1,65 / 41,7 |

B16 iki koşucuda da kapıyı aşıyor.

## Yöntem

- **Kopya:** `bench/v2/prepare.sh` zip'teki uygulamayı `dev.faustian.s12bench` kimlikli, LSUIElement (Dock'ta ve öne gelmeyen) bir kopyaya çevirir. `bench.mjs` onu `open -g -j -n` ile, temiz bir ortamla, kendi HOME'u, `--user-data-dir`'i ve `--extensions-dir`'i ile başlatır. CDP üstünden sürer (port 9341). Sohbetler v2'nin sahte ajanıyla koşar; hesap, anahtar ya da sır yok.
- **Gözcü** (`bench/v2/guard.mjs`): koşucuda yalnız raporlar. Kopya öne gelirse koşu düşmez, hangi senaryoda geldiği `guard-front.log`'a ve sonucun notuna yazılır.
- **B6** (type-200): sohbet `--prompt 'REPLY: hazır'` ile açılır. Besteciye odak verilir ve 40 ms arayla 200 tuş gönderilir. Sayılan: hedefi `#input` olan her keydown'ın olay zamanından sonraki `requestAnimationFrame`'in ardındaki göreve kadar geçen süre. Bestecide 200 karakterin hepsi yoksa koşu kırmızı olur ve kaç tanesinin ulaştığını yazar (#1175).
- **B8** (scroll-chat-5000): `stub-long-5000` sohbeti (oturum yüklemesi 5000 öğe oynatır) açılır, sohbet sayfasının içinde kaydırılır. Ölçülen: sayfanın `requestAnimationFrame` aralıkları. Düşen kare görülen hıza göre sayılır: görülen aralığın k katı süren bir aralık k−1 düşen karedir (bench/README.md).
- **B10** (open-1gb): v3 düzeneğinin ürettiği aynı 1 GiB'lık günlük (`faustian --bench open-1gb`) VS Code'un editöründe açılır. Ölçülen: son satıra atlama ve bulma kutusunda bütün dosyayı arama. Sayfa önbelleği sıcak.
- **B16** (idle-cpu): 5 boş sahte sohbet açılır, pencere arkadayken CPU ve uyanmalar ölçülür. Kopya bu senaryoda kısma kapatan üç bayrak olmadan başlatılır. Ölçülen süreçler: editörün kendi süreçleri; bütün ağaç da sonuçta (`tree_*`), bu sette ikisi aynı çıktı.
- **Koşu:** her koşuda dört senaryo sırayla birer kez; 5 koşu. Bütçenin sayısı her koşuda bir tane (B6'da o koşunun p95'i, ötekilerde tek ölçüm); rapordaki sayı 5 koşunun ortancası. Her senaryonun başındaki yük `load.txt`'de. Özet `plan/p0/s12/ozet.py` ile: `python3 -I plan/p0/s12/ozet.py plan/p0/s12/intel-52460798839`.

## B6'nın beklemesi

Ana set, #1175'teki sessizlik beklemesiyle ölçüldü: yazma, sohbet günlüğünün metni 2 s değişmeyince başlar. 5 koşunun 5'inde de 200/200 tuş geldi, hiç odak kaybı olmadı.

Bu PR beklemeyi v2'nin kendi işaretine bağlıyor. v2'nin sohbet sayfası (`media/chat.js`) sohbet meşgulken (başlıyor, çalışıyor ya da izin bekliyor) günlüğün sonuna `.tail.working` koyar. Tur bitince `working` gider; boş sohbette `.tail.empty` olur. Sürücü artık `#log .tail:not(.working):not(.empty)` görünce yazmaya başlıyor.

İşaret tek başına yetmedi. İşarete bağlı ilk 3 denemede (Intel, type-200) 2'sinde besteci, tur bittikten yaklaşık 0,8–0,9 s sonra odağını bir kez sayfanın gövdesine kaybetti: 11/200 ve 18/200. O anda günlüğün metni değişmedi, sayfanın odağı yerindeydi ve `chat.js`'te besteciyi bulanıklaştıran bir çağrı yok; nedeni bulunamadı. Sessizlik beklemesi bu anı 2 s ile geçtiği için ana sette görülmedi.

Bu yüzden sürücü şimdi bir kullanıcının yapacağını yapıyor. Besteci odak kaybederse sayfa odağı ona geri veriyor. Tuşlar onluk gruplar halinde, bestecide 200 karakterin hepsi olana kadar gidiyor; en çok 400 tuş. Başka yere giden tuş B6 örneği sayılmaz. 200'ün hepsi gelmezse koşu yine kırmızı olur. Not, kaç tuş gönderildiğini ve kaç kez odak kaybedildiğini yazar.

Bu yol ana sette kullanılmadı. Deneme: 52464761479 (Intel, type-200, 3 koşu, bu PR'ın dalı):

| koşu | bestecide | gönderilen tuş | odak kaybı (yazmanın kaçıncı ms'sinde) | B6 p50 | B6 p95 |
|---|---|---|---|---|---|
| 1 | 200/200 | 200 | 1 (626) | 7,0 | 32,1 |
| 2 | 200/200 | 200 | 1 (1687) | 5,7 | 32,0 |
| 3 | 200/200 | 200 | 1 (316) | 5,9 | 33,2 |

- Üç koşunun üçünde de besteci bir kez odak kaybetti; odak bir sonraki tuştan önce geri geldi, hiç tuş kaybolmadı.
- Odak kaybının çağrı yığınında yalnız gözcünün kendi işleyicisi var. Yani sayfadaki bir betik bulanıklaştırmadı; odak sayfanın dışından alındı (büyük olasılıkla çalışma tezgâhının webview'u). Sayfa o anda görünürdü ve odağı yerindeydi.
- B6 p95 ana setle aynı yerde (32–33 ms).

## Sınırlar

- **Koşucu, M5 değil.** Bütün sayılar sanal bir Intel koşucusundan. Yük ortalaması çoğu zaman çekirdek sayısının üstünde. R-mac'te ve Apple silikonunda sayılar farklı çıkar. M5'te v2'nin B4b'si p95 12 ms, burada 42,8 ms.
- **arm64 seti tek bir sette.** macos-15 dördüncü denemede işi aldı (52471138216). Öncekiler: 52426309023 26 dk kuyrukta kalınca iptal edildi; 52442454774 ve 52456715511'i GitHub almadı ("The job was not acquired by Runner of type hosted even after multiple attempts", "Due to capacity constraints"). Koşucu sanal bir M1, 3 çekirdek; M5'in sayıları için de bir temel değil.
- **Ekran yok, pencere hiç gösterilmiyor.** Kare hızı koşucuda ~30 Hz; B6 ve B8 bu hıza bağlı. B4b'nin ve B5b'nin "sunuldu" anı ölçülmedi; hepsi kare üretimine kadar.
- **Gerçek bir hesap ya da ajan yok.** Sohbetler v2'nin sahte ajanıyla. B16'da gerçek bir ajanın arka plan işi yok.
- **v2'nin tek sürümü:** 2.0.0-beta.22.

## Dosyalar

- `plan/p0/s12/intel-52460798839/`: ana set. `run1/`…`run5/` altında her senaryonun `v2-<senaryo>.json`'ı, `machine.txt`, `load.txt`.
- `plan/p0/s12/intel-52444629543/`: ilk set, aynı düzen. B6'sı ölçüm değil (yukarıda).
- `plan/p0/s12/arm64-52471138216/`: arm64 seti, aynı düzen.
- `plan/p0/s12/b10-arama/`: B10 aramasının dökümü, iki koşucuda birer koşu. Aramanın CPU profili (en çok süre alan 20 işlev), aramadan önceki ve sonraki `vm_stat` farkı, takas ve bulma kutusunun sayacının zamanı. Sonda yalnız `probe/fpbz85-b10` dalındaki `bench.mjs`'teydi; bu PR'a girmedi.
- `plan/p0/s12/ozet.py`: bir setin koşu başına sayılarını ve ortancalarını çıkarır.
- Ekran görüntüleri (`v2-open-1gb.png`) iş akışının yapıtlarında; buraya alınmadı.
