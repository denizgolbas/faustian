# T-0.5 raporu: sahte ajanın senaryo dili

Madde: kvwprf (üst: 37fmyg). Kod: `testing/stub-agent/`. CI: `.github/workflows/stub-agent.yml`.

## Sonuç

İki kabul ölçütü de karşılandı. Şartname depoda, ve v2'nin Node sahte ajanı şartnamenin bütün kurallarını macOS, Windows ve Linux'ta geçiyor. Rust sürümü yazılmadı; plan bunu ölçüm düzeneğinin kararına bırakıyor (C14). O karar için gereken açılış maliyeti ölçüldü, aşağıda.

## Ne kuruldu

- `testing/stub-agent/SPEC.md`: dilin yazılı tek tanımı, sürüm 2, İngilizce. 62 numaralı kural var:
  - taşıma ve oturum yöntemleri (T, 8 kural), mesajın okunması (S, 5);
  - 17 komutun hepsi: `REPLY`, `PERMIT`, `SLEEP`, `AWAIT`, `HANG`, `USAGE`, `FAIL`, `UPDATE`, `SPAWN`, `TOOL`, `SCHEDULE`, `CRASH`, `LATER`, `SHELL`, `ERROR`, `BALANCE`, `STDERR_EXIT` (25 kural);
  - iptal (C, 3), senaryo dosyası (F, 9), sohbeti sürdürme (R, 8), MCP sunucuları (M, 2), günlük dosyası (L, 2).
  - §9 "tanımsız" listesi: Node sürümünün bugün yaptığı ama bir senaryonun güvenmemesi gereken 9 durum.
- `testing/stub-agent/stub-agent.js`: v2'nin `extension/test/stub-agent.js` dosyası, **değiştirilmeden** (v2 commit `a4adc54`, sha256 `480cbdc9…700f5`, MIT). Plan "olduğu gibi kalır" diyor; v3 deposunun CI'ı v2 deposunu göremediği için kopyası alındı.
- `testing/stub-agent/conformance.test.js`: şartname testi. 84 denetim, v2 testlerinin `PASS`/`FAIL` satır biçiminde. Başka bir gerçekleme `STUB_AGENT_CMD` ile verilir, yani Rust sürümü yazılırsa aynı dosya onu da sınar ("tek şartname, ikisine karşı test").
  - Her denetim bir kural numarası taşır. `SPEC.md`'deki bir kuralın denetimi yoksa, ya da bir denetim olmayan bir kuralı anıyorsa test kalır.
  - Sabit bekleme yok (plan/10 §7.3). Test bir mesajı, ajanın çıkışını ya da sonradan yollanan bir isteğin cevabını bekler. Ajanın haber vermediği iki şey (alt sürecin yazdığı dosya, alt sürecin ölümü) 20 ms'lik yoklamayla beklenir.
- `testing/stub-agent/bench.js`: açılış maliyetini ölçer; yalnız yazdırır.
- CI: üç işletim sisteminde şartname testi ve açılış ölçümü.

## Ölçümler

### Şartname testi

| Nerede | Sonuç |
|---|---|
| macOS 15 (CI, arm64, Node 24) | 84 geçti, 0 kaldı |
| Ubuntu 24.04 (CI, x64, Node 24) | 84 geçti, 0 kaldı |
| Windows 2025 (CI, x64, Node 24) | 80 geçti, 0 kaldı, 1 atlandı (`SHELL`, 4 denetim; aşağıya bakın) |
| Yerel Mac, depodaki kopya | 84 geçti; art arda 4 koşu, hepsi temiz |
| Yerel Mac, v2 deposundaki dosyaya karşı (`STUB_AGENT_CMD`) | 84 geçti; iki dosya bayt bayt aynı (`cmp`) |

Yerel koşular makine çok yüklüyken yapıldı (yük ortalaması 280–430, 10 çekirdek; boş bir `node` süreci ~3 s'de açılıyordu). Test bu koşullarda 32 s sürdü ve iki zamanlama denetimi kaldı; ikisi de testin kusuruydu ve düzeltildi (şimdi zaman yerine mesaj sırasına bakıyorlar). CI'da iş 26 s sürüyor (kurulum dahil).

### Test gerçekten bir şey yakalıyor mu

Node sahte ajanın 15 bilerek bozulmuş kopyası üretildi ve test her birine karşı koşuldu.

| Bozulma | Yakalayan kural |
|---|---|
| `REPLY` satır sonu eklemiyor | REPLY-1 ve 25 denetim daha |
| Varsayılan kullanım 10 yerine 0 | S-5 ve 15 denetim daha |
| En uzun yerine en kısa eşleşme | F-4 |
| Senaryo satırları mesajınkilerden önce | F-6 |
| Küçük harfli komut kabul ediliyor | S-2 |
| `CRASH` çıkış kodu 3 yerine 1 | CRASH-1 |
| `FAIL` varsayılan metni değişmiş | FAIL-2, F-5 |
| İptalde `cancelled` yerine `end_turn` | C-1, C-2 |
| Olmayan seçenek değeri kabul ediliyor | T-7 |
| Ücretsiz model hiç tanınmıyor | BALANCE-2 |
| `session/load` geçmişi oynatmıyor | R-4, R-5 |
| Sürdürme gecikmesi yok sayılıyor | R-8 |
| Çıkışta alt süreçler öldürülmüyor | SPAWN-2, M-1 |
| `SLEEP` beklemiyor | SLEEP-1 (ilk denemede kaçtı; sıra denetimi eklendi, şimdi yakalanıyor) |
| `HANG` sırasında iptal engellenmiyor | yakalanmadı: dışarıdan görülen davranış aynı (yalnız günlükteki `hang` alanı için gereken koşul; betik zaten durmuş) |

14/15 yakalandı; kalan biri gözlenebilir bir fark üretmiyor.

### Açılış maliyeti (CI, 30 koşu art arda, ms)

Kaynak: CI koşusu 51604746431 (commit `06fabfe`, PR 5'in ilk commit'i).

| | macOS arm64 | Linux x64 | Windows x64 |
|---|---|---|---|
| Başlatma → `initialize` cevabı, ortanca (p95) | 26,6 (29,6) | 28,8 (40,0) | 47,5 (55,0) |
| Başlatma → ilk turun cevabı, ortanca (p95) | 27,1 (30,2) | 30,0 (42,0) | 48,8 (56,4) |
| Boş `node -e ""`, başlatma → çıkış, ortanca (p95) | 24,7 (27,3) | 25,2 (36,3) | 45,7 (58,0) |

Koşudan koşuya fark var. PR'ın son commit'indeki koşu (51605583390, `64ba56e`) aynı kodla şunu verdi:

| | macOS arm64 | Linux x64 | Windows x64 |
|---|---|---|---|
| Başlatma → ilk turun cevabı, ortanca (p95) | 28,2 (31,4) | 21,3 (23,8) | 48,2 (60,0) |
| Boş `node -e ""`, başlatma → çıkış, ortanca (p95) | 25,2 (28,5) | 18,3 (24,9) | 45,6 (56,2) |

Linux'ta iki koşu arasında ortanca 30,0'dan 21,3 ms'ye indi (yaklaşık %30); macOS ve Windows'ta fark %5'in altında. Paylaşılan CI makinelerinde tek koşunun sayısı bu kadar oynuyor, yani bu tablo bir bütçe ölçümü değil, büyüklük sırasıdır.

Okuma: iki koşuda da sahte ajanın açılışının neredeyse tamamı Node'un kendi açılışı (ajanın kendi payı 2–5 ms). Ajan başına 21–49 ms. Rust sürümüne gerek olup olmadığını ölçüm düzeneği maddesi (T-0.6) kendi makinesinde ölçerek kararlaştırır; bu maddenin işi değil. Yerel Mac'te ölçüm yük yüzünden anlamsızdı (ortanca ~3,3 s) ve rapora alınmadı.

## v2 dosyasını okurken bulunanlar

Şartnamenin §9'unda yazılı. Öne çıkanlar:

- `PERMIT`, `UPDATE` ve `SCHEDULE` bozuk JSON alırsa süreç çıkış kodu 1 ile ölüyor; tur cevapsız kalıyor.
- `REPLY` iki nokta olmadan yazılırsa ajan `undefined` diyor.
- Bir tur açıkken ikinci `session/prompt` gelirse ilk tur hiç cevaplanmıyor.
- İptal `SLEEP`'i kısaltmıyor; uyku bitince tur `cancelled` ile bitiyor. İstendiğinde biten tur için `AWAIT` var.
- Bir insanın mesajında satır başındaki `ERROR: …` ya da `FAIL: …` komut sayılıyor.
- `SHELL` `/bin/sh` istiyor; Windows'ta dilin parçası değil.

Bunlar hata olarak düzeltilmedi: v2'nin testleri bu dosyayla geçiyor ve plan dosyanın olduğu gibi kalmasını istiyor.

## Kalanlar ve başka maddelere notlar

- **Sahte saat yok.** plan/10 §7.3 zamana bağlı her şeyde sahte saat istiyor, sahte ajan dahil. `SLEEP`, `LATER`, `AWAIT` yoklaması ve `STUB_AGENT_RESUME_DELAY` gerçek saati kullanıyor. Dile bir saat komutu eklemek bu maddenin kapsamı dışında (dil v2'de kullanılanla donduruldu).
- **Kopya kayabilir.** v2 hâlâ gelişiyor; v2'deki dosya değişirse buradaki kopya eskir. Testi v2 dosyasına karşı koşmak tek komut (`STUB_AGENT_CMD`). Kimin, ne zaman eşitleyeceği v2 sözleşme takımı maddesinin (ap8j9e) işi.
- **Rust sürümü** yazılmadı (plan gereği). Yazılırsa `SPEC.md` §9 ona serbestlik veriyor, §1–§8 bağlayıcı.
- **Kayıtlı ACP oturumlarını oynatma** (plan/10 §2, araç başına kayıt) bu dilin parçası değil; ayrı iş.
- Windows'ta `SHELL` denetimleri atlanıyor. v2'de `SHELL` kullanan tek test var.

## Atama notu

Plan bu maddeye Sonnet 5.5 atamıştı. İşi koordinatörün başlattığı oturum yaptı ve o oturumun modeli Fable 5.2 idi; commit imzaları da öyle. Gözden geçirenin modeli (Opus 5.5) yazandan farklı kalıyor.

## Gözden geçirme sonrası düzeltmeler (şartname sürüm 2)

PR 5'i gözden geçirenin bulguları üzerine, sahte ajana dokunmadan:

- **SPAWN-2 daraltıldı:** alt süreçler ve MCP sunucuları yalnız ajan stdin kapandığı için çıktığında temizlenir. Ajan bir sinyalle öldürülürse çalışır kalırlar (ölçüldü: SIGTERM'den sonra alt süreç yaşıyor). §9'a yazıldı.
- **F-4:** en uzun eşleşme, kenar boşlukları atılmadan önceki uzunlukla seçiliyor; eşit uzunlukta dosyadaki ilk kayıt kazanıyor, tam sayıya benzeyen anahtarlar öne geçiyor. Kural bunu tanımsız sayıyor, §9 bugünkü davranışı yazıyor.
- **T-6:** seçeneklerin `{ "value", "name" }` biçimi açık yazıldı.
- **SHELL-1:** son 4000 karakterin `(exit N)` satırını da içerdiği kurala yazıldı.
- **§9'a eklenenler:** her `session/new` aynı kimliği verir; bilinmeyen `sessionId` kabul edilir; JSON `null` satırı ve `params`'sız `session/new` / `session/set_config_option` süreci öldürür; yolsuz `AWAIT` iptale kadar bekler; sayısız `USAGE` 0'dır; iptal `SHELL`'i kısaltmaz.
- **Test:** günlükteki `started` olayı artık `SHELL` grubunun dışında da denetleniyor, yani Windows'ta da. Denetim sayısı 85.
- Açılış maliyeti tablosunun kaynağı ve koşular arası fark yukarıya yazıldı.
