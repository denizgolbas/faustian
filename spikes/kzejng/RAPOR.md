# kzejng · İnceleme defteri v1 ve `changes.*` işlemleri

Alt işler: **ED-M1-29** (defter biçimi v1: şema, Node yazıcı, Rust okuyucu, yırtık satır kurtarma) ve **ED-M1-39**
(editör ve inceleme için ops satırları ve yetkiler). Tasarım: plan/04-editor-core-deep.md §4, plan/12 §4 R2-4 ve §6.
S4-b denemesinin (mnn733, #146/#147) yeniden oynatma kodu üstüne kuruldu; `spikes/s4` değiştirilmedi.

PR: https://github.com/denizgolbas/faustian/pull/159

## Kabul

| Ölçüt | Sonuç |
|---|---|
| **ED-M1-29**: `schema/review-ledger.json` depoda ve JS ile Rust'a üretiliyor. Altın kayıtlar çapraz test ediliyor (JS yazar, Rust okur). Yırtık satır derlemi geçiyor. Daha yüksek `v` salt okunur açılır | **Karşılandı.** CI'da Ubuntu 24.04 ve Windows 2025'te yeşil (kod başı `f7eda64`, koşular 51702959845, 51702959810, 51702959815; §6). Üretim sapması `schema` işinde denetlenir. Altın defter (25 kayıt, 4 segment) Rust'ta okunur; canlı çapraz test ayrıca koşar. Derlem 75 durum, iki tarafta. Daha yüksek `v` iki tarafta salt okunur. macOS CI'da koşmadı; macOS kanıtı yerel koşudur |
| **ED-M1-39**: §4.4 satırları (`changes.*` adıyla, plan/12 §6) ops şemasında ve hub'a, CLI'a, MCP'ye üretiliyor. Bir test ajanların varsayılan olarak `changesDecide` taşımadığını kanıtlıyor | **Karşılandı, bir kayıtla.** 13 satır ve dört yetki şemada; hub'ın tablosuna (`proto.js`), CLI ile `faustian-mcp`'nin kurulacağı Rust tablosuna (`faustian_proto::OPS`: `cli` yolu ve MCP `tool` adıyla), TS'e ve `ops.json`'a üretiliyor. "Ajanlar varsayılan olarak `changesDecide` taşımaz" testi Rust, JS ve TS'te var; CI'da Ubuntu ve Windows'ta yeşil. **Kayıt:** depoda henüz CLI ya da `faustian-mcp` ikilisi yok; "CLI'a ve MCP'ye üretildi" bugün o tablo demek (§8) |

Kod başı `f7eda64`; üstünde yalnız bu raporun commit'i var (`[skip ci]`).

## 1. Ne yapıldı

### 1.1 Tek kaynak: `schema/review-ledger.json`

Defter kayıtları, protokolün öteki tipleri gibi `$defs` olarak yazıldı (`LedgerRecord` birleşimi ve sekiz kayıt
tipi: `cs.open`, `file.observed`, `hunk.decided`, `cs.closed`, `path.moved`, `ask.sent`, `chain.folded`,
`stale.marked`; ayrıca `LedgerFormat` ve `LedgerProject`). Böylece `cargo xtask schema` var olan üreteçlerle şunları
çıkarır:

| Ne | Nerede |
|---|---|
| Rust tipleri (`LedgerRecord`, …) ve doğrulayıcı tablosu | `crates/faustian-proto/src/generated/` |
| JS doğrulayıcı (`validate('LedgerRecord', r)`) | `schema/gen/proto.js` |
| TS tipleri ve doğrulayıcı | `schema/gen/protocol.ts` |
| belge | `schema/gen/protocol.md` |

Ortak doğrulayıcılar tip, uzunluk ve enum bilir; desen bilmez. Kimlik, hash ve yol biçimleri şemada `x-formats`
altında adlandırıldı (`ulid`, `hunk`, `sha256`, `sha256-or-absent`, `sha256-absent-unknown`, `hash16`, `color`,
`path`), alanlar `x-format` ile birini gösterir. Yeni `xtask/src/ledger.rs` bunları, sabitleri (`x-ledger`) ve alan
sırasını iki dosyaya üretir: `schema/gen/review-ledger.js` (yazıcı) ve
`crates/faustian-review-ledger/src/generated.rs` (okuyucu). JS tarafı şemadaki deseni kullanır; Rust tarafı aynı
kuralı elle denetler (`src/ids.rs`, `src/format.rs`). İkisini `schema/tests/review-ledger/formats.json` aynı yanıta
bağlar. Sapma denetimi (`cargo xtask schema --check`) yeni dosyaları da kapsar.

### 1.2 Node yazıcı: `hub/review-ledger`

v3'te üretim hub'ı henüz yok; bu, hub'ın yükleyeceği modül. Şimdilik testleriyle çalışıyor.

- **Tek yazıcı.** Kilit `ledger/.lock`, `link()` ile kurulur (ya yoktur ya tamdır). Sahibi ölmüşse ya da aynı pid
  başka bir zamanda başlamışsa (pid yeniden kullanılmış) bayattır ve devralınır. Başlama zamanı okunamayan canlı
  süreç kilidini korur. Devralan, bayat kilidi önce kenara taşır ve yargıladığı kilit olduğunu denetler.
- **`seq`** proje içinde, segmentler ve yeniden açılışlar boyunca birer birer artar; `v` ve `seq`'i yazıcı verir.
- **Çökme güvenliği.** Küme başına tek `write`. İçinde `hunk.decided` olan küme `append()` dönmeden diske
  eşitlenir; ötekiler 100 ms içinde.
- **Yırtık son.** `\n`'siz son satır, ya da arkasından kayıt gelmeyen JSON-olmayan satırlar açılışta kesilir
  (`ledger.repaired`), kesme eşitlenmeden hiçbir şey eklenmez.
- **Hasar onarılmaz.** Arkasından kayıt gelen bozuk satır, şemaya uymayan bilinen tipte kayıt, artmayan `seq`:
  `openLedger()` `damaged` atar, tek bayt değiştirmez.
- **Daha yüksek `v`** (`format.json`'da ya da bir kayıtta): salt okunur açılır; hiçbir şey kurulmaz, kilitlenmez,
  kesilmez, eklenmez.
- **Segment** bir sonraki küme 16 MB'ı aşıracaksa kapanır; var olan dosyanın üstüne yenisi açılmaz.
- **Yalnız şemanın bildiği yazılır.** Bilinmeyen tip ya da alan, yanlış biçimli kimlik/hash/yol, NFC olmayan yol,
  iyi biçimli UTF-16 olmayan metin (Rust okuyucu o JSON'u okuyamazdı) reddedilir ve kümenin hiçbiri yazılmaz.
- Yarım kalan yazma (ör. `ENOSPC`) geri alınır; alınamazsa tutamaç durur, sonraki açılış onarır.

### 1.3 Rust okuyucu: `crates/faustian-review-ledger`

- Segmentleri sırayla okur; dosyaları asla değiştirmez. Çalışan hub'ın yanında okuyan, defterin tam bir ön ekini görür.
- **Yırtık son** yok sayılır ve bildirilir (`Ledger::torn`: segment, ofset, bayt).
- **Hasar** (`LedgerError::Damaged { segment, line, offset, why }`): hiçbir şey okunmaz. İnceleme durumu tahmin edilmez.
- **Bilinmeyen tip ve alan** atlanır (`Body::UnknownType`); `seq` boşlukları hoş görülür ve listelenir (`Ledger::gaps`).
- **Daha yüksek `v`**: `Ledger::access()` → `ReadOnly { v }`, `check_writable()` → `LedgerError::Newer { v }`
  (CLI'da çıkış 5, `ledger-newer`). Anladığı v1 kayıtlarını yine gösterir; yeni sürümün kayıtlarını yorumlamaz
  (`Body::Newer`).
- Tipli kimlikler: `ChangeSetId`, `HunkId`, `Sha256`, `BlobRef`, `ContentHash`, `RelPath`. `RelPath::under(root)`
  yolu dosya adına çeviren tek yoldur; Windows'ta sürücü/akım (`C:x`, `a:b`), aygıt adı (`nul`, `com1.txt`) ve
  nokta/boşlukla biten parçaları reddeder.
- `project_key` / `canonical_root`: proje klasörünün anahtarı (hub'la aynı hesap).
- #147 incelemesinin notu ("bozuk `file`/`seq` alanı hata vermek yerine varsayılana düşüyor") burada kapalı:
  her kayıt önce şema doğrulayıcısından, sonra biçim denetiminden, sonra tipli çözümden geçer; uymayan hasardır.

### 1.4 Ortak test verisi: `schema/tests/review-ledger`

| Yol | Ne |
|---|---|
| `records.json`, `formats.json` | elle yazılmış girdi |
| `golden/` | yazıcının `records.json`'dan ürettiği defter (bayt bayt) ve yazdığı kayıtların listesi |
| `torn/` | yırtık satır derlemi: kesik, dolgulu, bozuk sonlar ve hasar durumları |
| `newer/` | daha yeni ana sürümün yazdığı defterler |

`torn/cases.json`'daki beklenen yanıtlar, her durumun araçta nasıl kurulduğundan (hangi parçalar tam kayıt) çıkar;
denenen okuyucu ya da yazıcı koşturularak değil. `tools/fixtures.js --check` yazıcının bugün başka bir şey
üretmediğini CI'da denetler. `.gitattributes` bu dizini her checkout'ta bayt bayt tutar.

### 1.5 ED-M1-39: satırlar ve yetkiler

Ops şemasının yeri zaten vardı (`schema/hub/ops/<alan>.json`, vs799w), satırlar oraya kondu:

| Alan | İşlemler |
|---|---|
| `changes` (10) | `changes.list`, `.get`, `.diff`, `.watch` (yetki `changes`); `.decide`, `.lease`, `.release`, `.observe`, `.record.begin`, `.record.end` (yetki `changesDecide`) |
| `editor` (3) | `editor.apply` (`edit`); `editor.claim`, `editor.release` (`ui`, ajanlara kapalı) |

Her satırın `cli` bloğu var (`changes list|show|diff|watch` yol olarak; ötekiler gerekçeli `none`), ajanlara
sunulanların MCP `tool` adı var (`changes_list`, `changes_get`, `changes_diff`, `changes_decide`, `editor_apply`).
`changes.updated` olayı defter kayıtlarını taşır.

**Yetkiler için şemada yer yoktu** (yetki, satırda serbest bir sözcüktü; ajanların varsayılan yetkileri v2'de hub
kodundaydı). Yeni `schema/hub/grants.json` her yetkiyi ve ajanların onu tutup tutmadığını söyler: `default`,
`byUser` (yalnız kullanıcının verdiği sohbet) ya da `never`. `changesDecide` = `byUser`. Yeni
`xtask/src/grants.rs` bundan `GRANTS`, `AGENT_GRANTS` ve v2'nin `refusal()` kuralını Rust, JS ve TS'e üretir;
üreteç, bir satırın tabloda olmayan yetki adlandırmasını ve hiçbir satırın istemediği yetkiyi reddeder.

## 2. Plandan sapmalar ve benim verdiğim kararlar

Plan §4.2 şemayı taslak olarak verir; v1'i sabitlerken şunları ben seçtim. Koordinatör kararı isteyenler **K** ile işaretli.

| # | Konu | Yapılan | Neden |
|---|---|---|---|
| 1 | `attribution: unknown` | Değer yok; alan yoksa "bilinmiyor" | Üretecin Rust enum'ları bilinmeyen değer için `Unknown` varyantı ekler; `unknown` değeri onunla çakışır. Üreteç #152'nin dosyası olduğu için şemayı uyarladım |
| 2 | `by` (kim karar verdi) | `chat` ve `policy` alanları eklendi | Plan §2.9 `Actor::Agent(ChatId)` ve `Policy(ad)` der; taslak şemada yerleri yoktu |
| 3 | `path.moved`, `stale.marked`, `ask.sent`, `chain.folded`, `cs.closed` alanları | `{from,to}`; `{hunks, reason: deleted\|git-checkout\|base-gone}`; `{hunk, chat, verb: ask\|fix\|test\|explain}`; `{path,newBase}`; `{cs}` | Plan yalnız adlarını ve bir cümle verir |
| 4 | Yeni enum değeri | `v` 2 ister; okuyucu bilmediği değeri hasar sayar | Plan yalnız "yeni alan ve yeni tip `v`'yi değiştirmez" der. Okuyucunun dallandığı değer (ör. `kind`) anlam değişikliğidir. **K** |
| 5 | "Yırtık" ve "hasar" sınırı | Yırtık: son segmentin sonunda, arkasından kayıt gelmeyen, JSON nesnesi olmayan her şey (çok satır olabilir). JSON nesnesi olup kayda uymayan satır her yerde hasardır | Plan "son satır" der; güç kesintisi birden çok bozuk satır bırakabilir (sıfır dolgu) |
| 6 | Küme atomik değil | Belgelendi | Tek `write` yarıda kesilebilir; `cs.open`, `file.observed`'ı olmadan okunabilir. İnceleme deposu (ED-M1-34) buna dayanmalı |
| 7 | Tam sayı sınırı | `seq`, `t`: en çok 2^53 − 1 | JS daha büyüğünü komşusundan ayıramaz; iki taraf aynı sayıyı okumazdı (§4, §5) |
| 8 | NFC | Yalnız yazıcı denetler | Rust'ta Unicode tablosu bağımlılığı eklememek için. Okuyucu yapıyı denetler (göreli, `..` yok) |
| 9 | `\` içeren yol | Reddedilir | Unix'te geçerli ama çok seyrek; Windows'ta ayırıcı. Böyle dosya izlenemez. **K** |
| 10 | Proje anahtarı | `sha256(kanonik kök)`'ün ilk 16 hex'i; kanonik = bağlar çözülmüş yol, Windows'ta `\\?\` öneksiz | Plan "canonical" der, tanımlamaz; Node ile Rust'ın aynı dizgiyi üretmesi gerekir |
| 11 | Kilit yarışı | Bilinen sınır: üç süreç aynı anda aynı bayat kilide yarışırsa iki sahip çıkabilir | Dosyayla karşılaştır-ve-değiştir yok. Birinci koruma hub'ın tek örnek kuralı |
| 12 | Yazıcı ne kadar geri okur | Yalnız son `seq`'i bulana kadar (çoğunlukla son segment) | Açılışta GB okumamak için. Önceki segmentlerdeki hasarı Rust okuyucu bulur |
| 13 | Tek olay `changes.updated` | 04'ün `review.observed` / `review.decided` çifti yerine | plan/12 §6 ve plan/11 `changes.updated` der; kayıt tipinden türetilir |
| 14 | `changes.decide` "sor"u da taşır | `decision: ask` + `verb`, `text` | plan/12 §6'nın işlem listesinde ayrı `changes.ask` yok |
| 15 | `changes.observe` yetkisi | `changesDecide`, `agents: false` | Plan "ui rolü, CLI" der; satırda tek yetki sözcüğü var. Ajanlar hiçbir yetkiyle gözlem uyduramaz |
| 16 | `edit` ajanlarda varsayılan | `default` | 04 §4.4 "ajanlar MCP B yoluyla"; plan/00 soru 43 "destekleyen ajanlarda evet". **K** |
| 17 | `ui` yetkisi | Eklendi (yalnız `editor.claim/release` için); `ui.open` eklenmedi | plan/12 §6: `editor.open` = `ui.open`, ui alanıyla gelir |
| 18 | `editor.apply` aralığı | UTF-8 bayt ofseti `{start,end}` | Plan `{range, text}` der, biçim vermez. İşlemi sunan madde değiştirebilir. **K** |
| 19 | Yetki tablosunun kapsamı | Yalnız ajanların varsayılanı | Terminal ve dış istemcinin tuttukları HUB-32'nin işi |
| 20 | Segment nasıl açılır | Ekleme kipinde değil; yazıcı konumu kendi tutar | Windows ekleme kipindeki dosyayı kısaltamaz (§6) |
| 21 | Rapor yeri | `spikes/kzejng/` | Madde deneme değil; öteki maddelerin düzenine uydum |

## 3. #152 (s0dggk) ile örtüşme

Ops şemasının üretilen kodu `crates/faustian-proto/src/generated/` içinde; satır eklemek o dosyaları yeniden
üretir. #152'nin elle yazılmış dosyalarından yalnız üçüne, birer ek blokla dokunuldu: `xtask/src/ir.rs` (iki liste
girdisi), `schema/tools/golden.js` (örnekler), `schema/README.md` (tablo satırları). `gen_rust.rs`, `gen_ts.rs`,
`gen_docs.rs`, `validate.rs`, `lib.rs` ve codec dosyalarına dokunulmadı: yetki bölümü, üretilen dört dosyanın sonuna
`xtask/src/main.rs`'ten eklenir.

Sıra koordinatör kararıyla önce #152, sonra #159 oldu. Dal #152'nin üstüne (`1c8f794`) yeniden tabanlandı; çakışma
yalnız üretilen dosyalarda ve `schema/README.md` tablosundaydı. Üretilen dosyalar `cargo xtask schema`,
`fixtures.js` ve `golden.js` ile yeniden üretildi. #152'nin fark turundaki değişiklikler (`UNAUTHENTICATED` bye kodu,
`float_roundtrip`) bu maddede değişiklik gerektirmedi; #152'nin kendi testleri birleşik ağaçta geçiyor (§6, `crates`).

## 4. Testler

Sayılar CI'dan, kod başı `f7eda64` (koşu 51702959845; `review-ledger.yml`). Kayıtlar: `logs/ci-51702959845-f7eda64/`.

| Test | Ubuntu 24.04 | Windows 2025 | Ne |
|---|---:|---:|---|
| `tools/fixtures.js --check` | 102 dosya, 0 fark | 102 dosya, 0 fark | Depodaki fixture'lar yazıcının bugün ürettiğiyle bayt bayt aynı |
| `hub/review-ledger/ledger.test.js` | 17/17 | 17/17 | Yazıcı tek başına: reddedilenler, sıra, segment, yırtık derlem (75 durum), golden segmentin her ön eki, daha yüksek `v`, kilit (sahte ve gerçek süreçlerle), eşitleme zamanı, yarım yazma |
| `cargo test -p faustian-review-ledger` | 5 + 8 | 5 + 8 | Okuyucu: altın defter (25 kayıt, 4 segment), dört golden segmentin her ön eki, yırtık derlem, daha yüksek `v`, biçim durumları (52 geçerli, 109 geçersiz dizgi), tipli kimlikler |
| `hub/review-ledger/cross.test.js` | 7/7 | 7/7 | Canlı: yazıcı yazar, Rust ikilisi okur (aşağıda) |
| `schema/tools/changes-ops.test.mjs` | 10/10 | 10/10 | Satırlar, yetkiler, "ajanlar `changesDecide` taşımaz": JS ve TS |
| `cargo test -p faustian-proto --test changes` | 6/6 | 6/6 | Aynısı Rust tablosunda; örneklerin tiplerden gidiş-dönüşü |

Yırtık derlemin dökümü (75 durum): 26'sında yırtık son, 35'inde hasar, 14'ünde ikisi de yok. Okuyucu her birinde
beklenen girdileri (seq, segment, bayt ofseti, tür), yırtık sonun yerini ve boşlukları verir, ya da hasarın satırını
ve ofsetini; yazıcı beklenen yerden keser ya da reddeder ve tek bayt değiştirmez.

Canlı çapraz testin içindekiler (`f7eda64`):

| Ne | Ubuntu | Windows |
|---|---|---|
| Her tipten 400 rastgele kayıt (sabit tohum), kümeler ve segmentler hâlinde; okunan = yazılan | geçti | geçti |
| Yırtık derlem uçtan uca: yazıcı onarır ve ekler, okuyucu bütünü okur | geçti | geçti |
| Daha yüksek `v`: iki taraf da salt okunur der | geçti | geçti |
| Proje anahtarı iki tarafta aynı (boşluklu, Türkçe, CJK ve emoji adlı klasörler; bağ üzerinden) | geçti | geçti |
| Hub ayrı süreçte 450 kayıt yazarken okuyucu hep deliksiz bir ön ek görür | 75 okuma, 74'ü yazma sürerken | 76 okuma, 74'ü yazma sürerken |
| Rastgele bozulmuş 400 segment (sabit tohum): yazıcı ile okuyucu "yırtık / hasar / tam" konusunda aynı yanıtı verir | 28 tam, 138 yırtık, 234 hasar | aynı |

`schema` işi (Ubuntu, koşu 51702959815): 12 üretilen dosya şemayla aynı; bilerek yapılan şema değişikliği yakalanıyor;
v2 eşliği 6/6 (yenisi: yetki tablosu v2'nin `AGENT_GRANTS`'ı ve üretilen `refusal()` v2'nin kendi `refusal()`'ıyla
128 işlem × 8 çağıran için aynı yanıt); altın durumlar 9.808 (7.916 argüman, 1.537 tip, 355 veri), v2 `check()` ile
0 uyuşmazlık; üretilen TS `tsc --strict`'ten geçiyor.

`crates` işi (koşu 51702959810): clippy `-D warnings` ve kök çalışma alanının bütün testleri Ubuntu'da (59 test
ikilisi, 258 test) ve Windows'ta (59, 251) yeşil; fmt ve `cargo deny` yeşil.

**Tam sayı kuralı (#152 incelemesinin notu):** 2^53'ün üstündeki tam sayılar Rust'ta tam kalır, JS'de yuvarlanır;
defterde iki taraf da `seq` ve `t` için 2^53 − 1'in üstünü hasar sayar, yazıcı da o sınırı geçmez (derlemde dört durum).

Yalnız yerelde koşulanlar (macOS arm64): yukarıdaki bütün testler; `LEDGER_CROSS_MUTANTS=3000` ile beş tohumda 15.000
bozulmuş segmentte iki taraf aynı yanıtı verdi (bu koşu tam sayı sınırı düzeltmesinden önceki koddaydı).

## 5. Elle mutasyon

`spikes/kzejng/mutations.py`: her biri koddaki ya da şemadaki bir kuralı bozan tek bir metin değişikliği; yanında
adı yazan test başarısız olmalı. Kayıt: `logs/local-mutations.txt`.

Son koşu `b5df1df`'de: **52 mutasyonun 52'si yakalandı** (17 okuyucu, 23 yazıcı, 12 şema ve yetki). `f7eda64`
yalnız çapraz testin yazan yardımcısını ve bir eşiği değiştirir; çapraz teste bağlı iki mutasyon orada yeniden
koşuldu, ikisi de yakalandı.

Yoldaki iki kaçak, ikisi de kayıtta:

- İlk 36'lık koşuda biri kaçtı (2^53'ün üstündeki `seq`). Gerçek bir uyuşmazlıktı: JS 2^53 + 1'i 2^53 diye okuyup
  kabul ediyor, Rust reddediyordu. İki tarafta düzeltildi, derleme durumlar eklendi.
- 50'lik koşuda biri kaçtı çünkü yanına yanlış test komutunu yazmıştım (çapraz test hasarlı durumları yazıcıya
  açtırmadan atlar). Yazıcının kendi testleriyle yakalanıyor; betik düzeltildi.

Windows dışında yakalanamayan bir bozma listede yok: segmenti yeniden ekleme kipinde açmak. Linux ve macOS öyle
açılmış dosyayı da kısaltır; onu yakalayan `review-ledger.yml`'ın Windows işidir (§6).

## 6. CI koşuları

Hepsi GitHub'ın ücretsiz koşucuları. PR koşuları başın `v3` ile birleşimini dener.

| Koşu | Baş | İş akışı | İşler | Sonuç |
|---|---|---|---|---|
| 51688947193 | `4079c78` | review-ledger | Windows 2025 | **Kırmızı** (1 dk 5 sn): "yarım kalan yazma" testi. Gerçek hata, aşağıda |
| 51699294640 | `b5df1df` | review-ledger | Ubuntu, Windows | Yeşil (49 sn, 1 dk 58 sn). Linux'ta "hub yazarken okuyan" testi yalnız 3 okuma yakaladı; aşağıda |
| 51702959845 | `f7eda64` | review-ledger | Ubuntu, Windows | **Yeşil** (44 sn, 1 dk 53 sn) |
| 51702959810 | `f7eda64` | crates | clippy + test Ubuntu, Windows; fmt + cargo-deny | **Yeşil** (6 dk 40 sn, 13 dk 52 sn, 25 sn) |
| 51702959815 | `f7eda64` | schema | Ubuntu | **Yeşil** (52 sn) |

**CI'ın bulduğu hata (51688947193).** Yarıda kesilen küme `ftruncate` ile geri alınır. Windows'ta ekleme kipinde
(`'a'`) açılan dosyanın kısaltılma hakkı yoktur; yarım küme dosyada kalıyordu. Segmentler artık düz yazma için açılır
ve tek yazıcı kendi bildiği konuma yazar; test ayrıca yarım kümenin dosyaya gerçekten ulaşmış olduğunu denetler.
Kayıt: `logs/ci-51688947193-4079c78/`. O koşuda sonraki adımlar atlanmıştı; okuyucu, çapraz ve yetki testleri
Windows'ta ilk kez `b5df1df`'de koştu.

**Oynaklığa karşı (51699294640).** Hızlı Linux koşucusunda hub, okuyucu üç kez okuyana kadar yazmayı bitirmişti;
sıfıra çok yakın. Yazan yardımcı artık kümeler arasında 3 ms bekler; `f7eda64`'te 75 okuma.

**Bu maddeyle ilgisiz bir kırmızı: `oracle` iş akışı, Windows.** PR `crates/**` ve `Cargo.lock`'a dokunduğu için
`oracle.yml` de koşar. `--hub=node windows-2025` işi `b5df1df` ve `f7eda64`'te düştü, `934779b`'de ve `v3`'te
(`1c8f794`) yeşildi. Düşen, v2'nin kendi `cli-audit.test.js` testi: 13. denetimden sonra çıkış 1 ile bitiyor, hiçbir
denetim başarısız değil, test hub'a hiç gelmiyor ("the test started no hub of the chosen kind"). Aynı belirti
`tmp/rmt1nm-flaky` dalında da var (koşu 51691951739). Bu dal `testing/` ve `spikes/nbhdjh` altında hiçbir şeyi
değiştirmiyor. Nedeni aranmadı; bu maddenin işi değil.
`f7eda64`'teki koşuda (51702959821) Windows işi yeniden koşturuldu ve geçti (4 dk 56 sn); demek ki
iki düşüş tesadüfiydi. **O koşudaki öteki kırmızılar benim işlemimden:** Windows işini yeniden koşturabilmek için koşuyu
zorla iptal ettim; iptal, henüz başlamamış `--hub=node ubuntu-24.04`, `Rust hub present?`, `--hub=rust` ve macOS
işlerini de düşürdü. Ubuntu işini yeniden koşturdum, geçti (2 dk 47 sn). `Rust hub present?` ve `--hub=rust` iptal
edilmiş duruyor (öteki koşularda biri 26 sn'de geçer, öteki atlanır); `oracle report` işi parça parça yeniden
koşturma yüzünden "node: no result" deyip düştü. Bunlar test sonucu değil; koşu baştan koşturulursa düzelir, ama
macOS işi kuyrukta kaldığı için `oracle report` öteki dallarda da hiç koşmuyor.

macOS işleri CI'da hiç koşmadı (kuyrukta kaldı).

## 7. Bağımlılıklar

Yeni paket yok. `crates/faustian-review-ledger`: `faustian-proto` (yol), `serde_json`, `sha2` 0.10 (MIT OR
Apache-2.0; kilit dosyasında `xtask` yüzünden zaten vardı). `hub/review-ledger`: yalnız Node'un kendi modülleri.
Kök çalışma alanının `cargo deny` denetimi yeni paketi kapsar (`fmt + cargo-deny` işi, koşu 51702959810: "advisories ok, bans ok, licenses ok, sources ok").

## 8. Bu maddede olmayanlar ve başka maddelere notlar

- Blob deposu, sıkıştırma, çöp toplama (ED-M1-30); ACP gözlemleri (ED-M1-31); yeniden oynatma ve inceleme deposu
  (ED-M1-33/34); talep ve kira (ED-M1-35); `changes.*`'ın arkasındaki hub servisi; CLI komutları (ED-M1-40…44);
  `state.json`.
- **"CLI'a ve MCP'ye üretildi" bugün ne demek:** depoda CLI ya da `faustian-mcp` ikilisi yok. Satırlar onların
  kurulacağı tabloda (`faustian_proto::OPS`: `cli` yolu ve `tool` adıyla) ve hub'ın tablosunda (`proto.js`). MCP
  araç listesi ve CLI komut üreteci o maddelerle gelecek.
- **ED-M1-33'e:** denemenin `kod_review` fixture'ı proje anahtarı düzeyini kullanmıyor (`format.json` ile `ledger/`
  aynı klasörde) ve `attribution: "exact"` yazıyor (bu geçerli); taşınırken yeni düzene uyarlanmalı.
  Kayıtların kendisi uyumlu: denemenin `ledger/000001.jsonl` dosyası (6 kayıt) yeni okuyucuyla yerelde okundu.
- **Sıra:** `cargo xtask schema` → `hub/review-ledger/tools/fixtures.js` → `schema/tools/golden.js` (defter
  örneklerini golden fixture'dan okur).
- `schema.yml`'a adım eklenmedi; yeni testler `review-ledger.yml`'da Linux ve Windows'ta koşar. v2 eşliği testi
  (`ops-parity.test.js`, yetki bölümüyle) `schema.yml`'da zaten koşuyor.
- macOS CI'da koşmadı; macOS kanıtı yerel koşulardır.
