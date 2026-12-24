# Sohbet sayfalama prototipi ve tek protokol şeması hattı (madde vs799w)

*24 Aralık 2026 · Kaçamakçı Cafer (Claude Opus 5.5). Kod: `schema/`, `xtask/`, `crates/faustian-proto/`, `spikes/vs799w/paging/`, `.github/workflows/schema.yml`. Kayıtlar: `spikes/vs799w/logs/`.*

## Beş satırda

1. **Tek şema kaynağı çalışıyor (HUB-06, CLI-0.2).** `schema/` altındaki JSON Schema dosyalarından `cargo xtask schema` Rust tiplerini, op tablosunu, çıkış kodu tablosunu, Rust/JS/TS doğrulayıcılarını, `schema/ops.json`'ı ve `protocol.md`'yi üretiyor. `--check` elle yapılan her sapmada düşüyor; CI'da bir sapma bilerek yapılıp düştüğü de sınanıyor.
2. **v2'nin tablosu birebir taşındı.** v2 `link/ops.js`'teki 124 op (yetki, argüman, `cli` bloğu dahil) `schema/hub/ops/*.json`'a aktarıldı. Bir test JS tablosuyla JSON'un aynı op, yetki ve argümanlara sahip olduğunu kanıtlıyor. 8.019 altın vakada üretilen doğrulayıcılar v2'nin kendi `check()`'iyle aynı mesajı veriyor (0 ayrılık, iki bilinçli fark listelendi). Rust, JS ve TS aynı vakalara aynı cevabı veriyor.
3. **Sayfalama bütçeleri gerçek bir sohbette tutuyor.** 2.074 öğe ve 36 MB'lık gerçek bir sohbet (65 alt ajan, 9.736 iç araç) açılırken `chat.subscribe` son 50 hafif öğe: **27,5 KB sıkıştırılmış** (sınır 64 KB), telefonun kanalında 49 KB. Hub CPU'su: v2 hub kopyasındaki 15 sıcak açılışta en kötü **4,2 ms**; süreç içinde p95 2,1–2,4 ms (sınır 20 ms). Süreç içi ölçümde 500 koşuda bir, JS'in çöp toplayıcısından 17–31 ms'lik tek bir sıçrama oluyor (§2).
4. **Telefonun ilk karesi, öykünmüş bağlantıda:** v3 yerelde 7–13 ms, LAN'da 26–35 ms, tünelde 295–299 ms. Aynı sohbet, aynı düzenekte v2'nin bugünkü sayfalı açılışıyla (`page`) LAN'da 109–175 ms, tünelde ~1,35 s. Bütün sohbet (v2'nin eski yolu) yerelde bile 2,9–5,6 s. hub.log'daki 11–16 s'lik eski açılışlar o yolun gerçek penceredeki hâli. **Bunlar gerçek telefonda ölçülmedi** (§4), HUB-04'ün üçüncü parçası bu yüzden açık.
5. **Üç bulgu:** (a) v2 `main` sayfalamanın ilk adımını zaten attı (7f3b2f1, `page`, 80 öğe, 512K karakter bütçe). v3'ün kazancı artık "sayfalama var mı" değil; hafif öğe, `order` dizisinin gitmemesi ve metin deltaları. (b) Akan cevapta v3'ün metin deltası 100 karakterlik turlarla metnin 2,6 katı ediyor, H-B4'ün 2 katını aşıyor; deltalar ~200 ms birleştirilmeli. (c) Alt ajanın bütün iç araçları hafif öğeye konursa son 50 öğe 102 KB sıkıştırılmış oluyor, sınırı aşıyor. Alt ajan hafif biçimde son 3 iç aracı ve bir sayı taşımalı (`toolsTotal`); şema ve depo böyle yapıyor.

## 1. Şema hattı (HUB-06, CLI-0.2)

### Ne yapıldı

| Yer | Ne |
|---|---|
| `schema/hub/envelope.json` | `Msg` birleşimi (`t` ile: hello, welcome, call, result, event, cancel, ack, bye, chunk), `ErrorCode` (22 kod; her birinin CLI kelimesi ve çıkış kodu `x-codes` içinde, plan/11 §4.4) |
| `schema/hub/events.json` | `chat.delta`, `chat.list`, `chat.update`, `chat.gone` |
| `schema/hub/ops/<alan>.json` | 9 alan, 124 v2 op + v3'ün `chat.subscribe`, `chat.unsubscribe`, `chat.page`, `chat.body` (`since: v3`, `feature: page`) |
| `schema/chat-items.json` | items-ui 2: öğe birleşimi (`kind` ile), hafif ve tam biçim, `ChatPage`, `DeltaOp` (upsert, text, nested, reset), hafif biçim sınırları `x-light` |
| `xtask/` | Şema alt kümesini okuyan yükleyici (IR), üreticiler: Rust, JS, TS, ops.json, protocol.md |
| `crates/faustian-proto/` | Üretilen Rust tipleri, `OPS` tablosu, `ErrorCode::exit()`/`word()`, tablo güdümlü doğrulayıcı |
| `schema/gen/proto.js`, `protocol.ts` | Hub'ın (Node) ve telefonun doğrulayıcıları; `proto.js` ayrıca v2 `link/ops.js` biçiminde bir tablo veriyor |
| `schema/ops.json` | Bütün op'lar tek tabloda; sha256'sı `welcome.schema` olacak |
| `schema/tools/` | v2 dışa aktarıcı, eşlik testi, altın vaka üreticisi |

**Veri şemaları (10 çekirdek op):** `hub.status`, `chats.list`, `chat.read`, `chat.send`, `chat.stop`, `permission.answer`, `chat.subscribe`, `chat.unsubscribe`, `chat.page`, `chat.body`. Geri kalan 118 op'un argümanları şemada, dönen verisi henüz yok (§5).

**Şema alt kümesi bilinçli dar.** Yükleyici JSON Schema 2020-12'nin sabit bir parçasını anlıyor, gerisini reddediyor. Böylece bir üretecin uyup ötekinin görmezden geldiği bir kural olamıyor. Rust doğrulayıcısı JS anlamını taklit ediyor: dize uzunluğu UTF-16 birimi, sayılar f64, `x-maxJson` için `JSON.stringify` uzunluğu, hata mesajındaki sayılar JS `toString` biçiminde, nesne anahtar sırası JS'nin `Object.keys` sırası. Bunlar olmadan Rust ve JS aynı girdiye farklı mesaj veriyordu.

**Okurlar bilinmeyeni yutar, gönderen katıdır.** Rust tiplerinde bilinmeyen etiket ya da enum değeri `Unknown` olarak okunuyor (`#[serde(other)]`). Doğrulayıcılar gönderen taraf için ve sıkı.

### Ölçülen / sınanan

Bütün komutlar `schema/README.md`'de. Yerelde ve CI'da (`schema.yml`, Linux):

| Sınama | Sonuç |
|---|---|
| `cargo xtask schema --check` | 9 üretilmiş dosya şemayla aynı. `chats.json`'da bir alan değişince 6 dosya sapıyor ve komut 1 ile düşüyor. `proto.js`'e elle satır eklenince de düşüyor. CI bu sapmayı her koşuda bilerek yapıp düştüğünü doğruluyor. |
| `ops-parity.test.js` (CLI-0.2) | 5/5: v2 `link/ops.js` ile `ops.json` aynı op adları, yetkiler, `tool`/`agents`/`readOnly`/`destructive`/`confirm` alanları, argüman adları ve türleri; her op'un `cli` bloğu var ya da bilerek yok. Test bir eksik buldu (`reply.wait`'in CLI yolu yoktu), düzeltildi. |
| `golden.js --check` | 8.019 vaka (argüman 6.895, tip 955, veri 169). 6.610 argüman vakası v2'nin kendi `check()`'ine soruldu: **0 ayrılık**. 418 vaka iki bilinçli farkta (aşağıda). |
| `cargo test -p faustian-proto` | Rust doğrulayıcısı 8.019 vakanın hepsinde aynı mesaj; örnek değerler serde ile gidip geliyor; bilinmeyen etiket `Unknown`; çıkış tablosu plan/11 §4.4 ile aynı. |
| `golden-ts.test.mjs` | `protocol.ts` (Node tip soyma ile) ve `proto.js` aynı 8.019 vakada aynı cevap. |
| `tsc --strict` (5.9.3) | `protocol.ts` temiz. |
| clippy `-D warnings`, `cargo fmt --check`, `cargo deny` | temiz. |

**Bilinçli iki fark** (`golden.json`'da v2'nin cevabı yanında duruyor):
- `inherited`: v2 argümanı `!op.args[name]` ile arıyor; `toString`, `__proto__` gibi adlar bilinen argüman sayılıyor. v3 bunları reddediyor.
- `notObject`: v2'ye argüman olarak dize ya da dizi verilince indeksleriyle okuyor ("unknown argument 0"). v3 "args must be an object" diyor.

### Kararlar ve notlar

- **Kod üretimi elle değil, `xtask` ile.** `build.rs` yerine dosyalar depoya yazılıyor. Hem okunabiliyorlar hem `--check` sapmayı gösterebiliyor.
- `ErrorCode` çıkış kodları ve CLI kelimeleri şemada. `NOT_FOUND`'un kelimesi `no-{what}` (plan/11 §4.4).
- `Result` adı Rust'ın `Result`'unu gölgelediği için ileti `CallResult` oldu (telde `t: "result"` aynı).
- Zaman alanları (`time`, `started`, `lastActivity`, `resetsAt`) tamsayı. Sayı olunca Rust `1766600000000.0` yazıyordu ve gidiş-dönüş bozuluyordu.
- **nf7db4 için not (PR #133, Rust CLI istemcisi):** `faustian-proto` crate'i op tablosunu (`OPS`, her op'un `cli` bloğuyla) ve `ErrorCode::exit()`/`word()` tablosunu veriyor. CLI bu crate'i kullanırsa çıkış kodları ve argüman denetimi şemadan gelir. Onların dosyalarına dokunmadım. Ortak bir crate'te birleşmek koordinatörün kararı.

## 2. Sayfalama prototipi (HUB-04)

### Ne yapıldı

`spikes/vs799w/paging/`:

- `store.js`: hub'ın sohbet deposu (`Transcript`). `subscribe` (son N öğe, hafif biçim), `page` (bir öğeden önce ya da sonra), `body` (bir öğenin tam çıktısı, girdisi ya da metni), `appendText` (akan cevap için metin deltası). Hafif biçim `chat-items.json`'daki `x-light` sınırlarıyla: araç çıktısı → ilk 8 satır / 2.048 karakter + `outputBytes`; diff → `diffStat`; 16 KB'tan uzun metin kesilir + `textBytes`; alt ajan → son 3 iç araç + `toolsTotal`. Her sayfa üretilmiş `proto.js` ile doğrulanıyor.
- `bench.js`: v2 eklentisinin bir kopyasını geçici dizine alıp `remote/hub.js`'e `subscribe` isteğini ekliyor. Telefonun kanalını (eşleşme, hello, ChaCha20, `auth`) v2'nin kendi `crypto.js`'iyle öykünüyor. Sahte bir pencere sohbeti veriyor. Dört açılışı karşılaştırıyor: `v3` (subscribe, 50 öğe), `v2-page` (v2 main'in bugünkü sayfalı açılışı), `v2-tail` (önceki kuyruk + sonra bütün sohbet), `v2-whole` (eski yol). Bağlantı profilleri: `none`, `lan` (tek yön 3 ms, 50 Mbit/s), `tunnel` (tek yön 60 ms, 300 KB/s; v2 `test/phone-open.test.js`'teki "tünel saniyede birkaç yüz KB taşır" varsayımı).
- `micro.js`: depo maliyeti süreç içinde (ağ yok), H-B4 akış karşılaştırması.
- `from-claude.js` + `shape.js` + `synth.js`: gerçek bir Claude Code oturumunu v2 öğelerine çevirmek, yalnız boyutlarını kaydetmek (`chat-shape.json`: içerik yok, sadece sayılar) ve aynı biçimde yapay bir sohbet üretmek. Gerçek sohbetin içeriği yalnız `/tmp`'de kaldı, depoya girmedi.

### Ölçülen sohbet

Gerçek bir oturum (bu projenin v2 geliştirmesinden, ana makinede): **2.074 öğe**, JSON 36,2 MB (deflate 10,5 MB); 1.307 araç, 391 cevap, 232 kullanıcı iletisi, 65 alt ajan (içlerinde 9.736 araç), 79 düşünce. H-B1'in "1.800 öğelik sohbet"inden büyük. Yapay ikizi (`synth.js`): 47,6 MB, son 50 öğe 83,1 KB / 23,2 KB.

### Sonuçlar (gerçek sohbet)

**H-B1 / H-B2, süreç içinde** (`logs/micro-real.json`, `logs/micro-real-n500-*.json`):

| İşlem (gerçek sohbet, süreç içinde) | Boyut: ham / deflate | CPU p50 / p95 / en kötü | Duvar p50 / p95 |
|---|---|---|---|
| `subscribe` son 50, sıcak depo (200 + 2×500 koşu) | 84,7 KB / **27,5 KB**, 50 öğe, `ChatPage` şemasına uygun | 1,2–1,3 / 2,1–2,4 / 17,7–30,6 ms | 1,2–1,4 / 2,2–3,1 ms |
| `subscribe` son 50, her seferinde yeni depo | aynı | 1,5 / 2,7 / 7,4 ms | 1,6 / 3,2 ms |
| `page` 100 öğe geriye | 137,7 KB / 42,4 KB | 2,0–2,1 / 2,8–3,4 / 13,4–15,2 ms | 2,1 / 3,1 ms |
| `body` en büyük araç çıktısı | 54,1 KB / 3,9 KB | 0,3 / 0,5 / 0,7 ms | 0,3 / 0,5 ms |
| Depoyu 2.074 öğeden kurmak | | | 1,1 ms |

Hafif öğe ilk istendiğinde üretilip saklanıyor; depo kurmak bu yüzden ucuz. Süreç ilk kez `subscribe` çağırdığında (JIT soğuk) 10,7 ms duvar, 5,2 ms CPU.

**En kötü değerler hakkında:** 500 koşuda bir, tek bir `subscribe` 17–31 ms CPU görüyor. CPU sayacı bütün süreci ölçüyor, çöp toplayıcının yardımcı iş parçacıkları da dahil (en kötü CPU en kötü duvardan büyük). Yük ortalaması ~9'du. Hub kopyasındaki 15 sıcak açılışın hiçbiri 4,2 ms CPU'yu geçmedi. Yani H-B2 ortancada ve p95'te rahat tutuyor, ama JS'te seyrek bir GC sıçraması 20 ms'yi aşabiliyor. Rust hub'ında bu GC yok; ölçüm orada tekrarlanmalı.

**Telefonun açılışı, v2 hub kopyası üstünde** (`logs/bench-real.txt`, `.json`; her satır 5 koşunun ortancası ve en kötüsü; "ilk" = istekten ilk çizilebilir karenin çözülmesine, "tel" = ilk karenin şifreli WebSocket metni):

| Profil | Yol | İlk kare (ortanca / en kötü) | Tamamı | İlk kare telde | Öğe | Telefonda çözme |
|---|---|---|---|---|---|---|
| yerel | **v3** | **10 / 13 ms** | aynı | 49 KB | 50 | 4 ms |
| yerel | v2-page | 66 / 99 ms | aynı | 344 KB | 33 | 33 ms |
| yerel | v2-tail | 1,18 / 1,35 s | 3,3 / 3,7 s | 1.119 KB | 60 | 104 ms |
| yerel | v2-whole | 3,6 / 5,6 s | aynı | 18,8 MB | 2.074 | 1,5 s |
| LAN | **v3** | **29 / 35 ms** | aynı | 49 KB | 50 | 6 ms |
| LAN | v2-page | 119 / 175 ms | aynı | 344 KB | 33 | 29 ms |
| LAN | v2-tail | 1,07 / 1,35 s | 5,3 / 6,4 s | 1.119 KB | 60 | 76 ms |
| LAN | v2-whole | 5,4 / 5,6 s | aynı | 18,8 MB | 2.074 | 1,0 s |
| tünel | **v3** | **296 / 299 ms** | aynı | 49 KB | 50 | 4 ms |
| tünel | v2-page | 1,35 / 1,36 s | aynı | 344 KB | 33 | 31 ms |
| tünel | v2-tail | 4,7 / 5,7 s | 66 / 67 s | 1.119 KB | 60 | 112 ms |
| tünel | v2-whole (2 koşu) | 66,8 / 67,0 s | aynı | 18,8 MB | 2.074 | 1,1 s |

v3'te hub'ın işi (isteği almaktan cevabı şifreleyip yollamaya): ortanca 3,0–5,1 ms, en kötü 7,1 ms; CPU en kötü 4,2 ms. v3'ün ilk karesi tünelde de H-B3'ün sınırlarının (LAN ≤ 1,0 s, tünel ≤ 2,0 s) çok altında. Aynı düzenekte v2-page de bu sınırların içinde. Fark tünelde belirgin: 344 KB'a karşı 49 KB, 1,35 s'ye karşı 0,3 s. v2-page 33 öğe veriyor, çünkü 512K karakterlik bütçesi tam öğelerle doluyor.

- **v3 soğuk açılış** (hub'ın deposu boş, sohbeti pencereden bir kez alıyor): telefon ilk karesi 434 ms; bunun 413 ms'i 36 MB'ın pencereden hub'a gelişi. v3'te sohbet zaten hub'da (günlükten ya da öğeler geldikçe), bu yol v3'te yok. Deponun kendisini kurmak 1,1 ms.
- **v2-tail** ilk kareyi 60 öğeyle 1,1 MB olarak veriyor, sonra bütün sohbeti (18,8 MB) yolluyor. İlk kare LAN'da ~1,1 s, tünelde 4,7–5,7 s; sohbetin tamamı tünelde 66–67 s.
- **v2-whole** her bağlantıda 18,8 MB; telefonda çözme tek başına ~1 s.

**Bugünkü tabana göre:** hub.log'daki (yalnız sayılar okundu) gerçek açılışlar, v2 main'in sayfalamasından önce: 1.911 öğelik sohbet 12,6 MB, pencerede 11–15,6 s; 1.972 öğelik 14,0 MB, 14–16 s. Sayfalamadan sonra 380–443 öğelik açılışlar 118–126 KB, ilk kare 16–47 ms. Düzenekteki `v2-whole` 2,9–5,6 s çıkıyor çünkü sahte pencere sohbeti hazır veriyor; gerçek pencere 36 MB'ı her seferinde baştan kuruyordu. Plan/05 §1.1'deki 15–20 s bu yolun ölçüsü.

**H-B4, akan cevap** (`micro.js`, 20.000 karakterlik cevap, 100 ms'de 100 karakter): v3 bir metin deltası yolluyor: 200 turda 50 KB, **metnin 2,6 katı**. H-B4'ün sınırı 2 kat, yani **bu ölçümde tutmadı.** Neden: her delta olayının kendi çerçevesi 151 bayt (`t`, `event`, `sub`, `seq`, `chat`, `epoch`, `total`, op alanları), 100 karakterlik bir tur için çok. Tur başına ≥ 151 karakter olunca (bu hızda 200 ms'de bir birleştirince) 2 kata iniyor. Hub metin deltalarını ~200–250 ms birleştirmeli ya da çerçeve kısalmalı; bu Rust hub'ının işi. v2'nin her tur yolladığı güncelleme ise bütün öğe artı 2.074 öğelik `order` dizisi (79 KB). 200 turda 17,8 MB ham, telde 11,3 MB, **metnin 581 katı**. Gerçek kimlikler rastgele olduğu için `order` sıkışmıyor. Yapay sohbette kimlikler sıralı, orada v2 telde 1,45 MB (74 kat). Kayıt: `logs/micro-real.json`, `logs/micro-synth.json`.

## 3. Kabul kutuları

- **HUB-04:** ilk iki parça tuttu (27,5 KB ≤ 64 KB; hub kopyasında en kötü 4,2 ms CPU ≤ 20 ms, süreç içinde p95 ≤ 2,4 ms, seyrek GC sıçraması §2'de). Üçüncü parça, "telefonun ilk karesi LAN'da ve tünelde", **öykünmüş** telefonla ve öykünmüş bağlantıyla ölçüldü: v2'nin kendi hub kodu, kendi şifreli kanalı, ama telefon aynı Mac'te bir Node süreci, LAN ve tünel bir gecikme+bant genişliği kuyruğu. Gerçek telefon ve gerçek Cloudflare tüneli kullanılmadı (telefon yok, sahibin Faustian'ı açılmaz). **Kutu açık bırakıldı.** Kapatmak için: aynı `subscribe`'ı gerçek bir telefonda, LAN'da ve tünelde ölçmek (HUB-40, 09'un düzeneği).
- **HUB-06:** tuttu (10 çekirdek op'un şeması, `chat-items.json`, üç dilde doğrulayıcı, CI'da `--check`).
- **CLI-0.2:** tuttu (`ops.json` `cli` bloğuyla; `faustian-proto` derleniyor; eşlik testi).

## 4. Sınırlar

- **Telefon öykünmüş.** Telefonun CPU'su Mac'ten yavaş; çözme süreleri (v3 2–7 ms, v2-page 23–73 ms, v2-whole ~1 s) telefonda katlanır. Bu, v3 ile v2 arasındaki farkı büyütür, küçültmez.
- **Tünel varsayım.** 60 ms tek yön ve 300 KB/s v2 testindeki varsayım; gerçek tünel ölçülmedi.
- **Makine yüklüydü.** Koşularda yük ortalaması 9–17 (başka ajanlar). Süreler en kötü durumu da içeriyor; ortancalar tekrarlanabilir çıktı (yapay sohbet ve iki gerçek koşu birbirine yakın).
- **Dönüştürücü yaklaşık.** Claude Code oturumunu v2 öğelerine çeviren `from-claude.js` v2'nin kendi dönüştürücüsü değil. Öğe sayısı ve büyüklük dağılımı doğru, alan adları v2'ye yakın.
- **Ölçülmeyenler:** hub'ın sohbeti günlükten yüklemesi (HUB-15), birden çok abone, `chat.page`'in telefonda kaydırırken hissi, H-B5'in (olay döngüsü engeli) bütün op'larda ölçümü. Depo işlemleri ortancada 1–2 ms, ama JS'te seyrek GC sıçramaları 20 ms'yi aşıyor (§2); bu H-B5'in kanıtı değil.

## 5. Kalanlar

- 118 op'un dönen veri şeması (`data`) yok; şema dosyaları hazır, eklendikçe üç dilde doğrulayıcı gelir.
- `welcome.schema` = `ops.json`'ın sha256'sı (üretiliyor, `faustian_proto::SCHEMA_HASH`); hub tarafında henüz kullanılmıyor.
- Rust hub'ında `Transcript`'in gerçek hâli (bu JS prototip), `chat.delta` olayının telefonda uygulanması.
- Gerçek telefonla HUB-04'ün üçüncü parçası (§3).
- CI: `schema.yml` yalnız Linux. `crates/**` değiştiği için mevcut `crates.yml` de üç işletim sisteminde koşuyor; `faustian-proto` platformdan bağımsız. PR #140'ta `clippy + test windows-2025` bu PR'dan olmayan bir hatayla düşüyor: `crates/faustian-v2home/tests/inventory.rs:435`'te yalnız Unix'te kullanılan `dir` değişkeni (#136 ile geldi). O dosya başka bir maddenin, dokunmadım.

## Yeniden üretmek

```sh
cargo xtask schema --check
FAUSTIAN_V2=<v2>/extension node --test schema/tools/ops-parity.test.js
node schema/tools/golden.js --check <v2>/extension
cargo test -p faustian-proto
cd spikes/vs799w/paging
node from-claude.js <oturum.jsonl> /tmp/vs799w-data/real.json   # ya da: node synth.js > /tmp/vs799w-data/synth.json
node micro.js --chat /tmp/vs799w-data/real.json --out ../logs/micro-real.json
node bench.js --chat /tmp/vs799w-data/real.json --runs 5 --profiles none,lan,tunnel --out ../logs/bench-real.json
```

v2: `denizgolbas/faustian` main, 824d0c72e2be5b9f705423630369596fed6bf4ba. Node v24.18.0, Apple M5.
