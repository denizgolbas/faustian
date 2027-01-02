# Kâhin düzeneği (w0mzyq)

Kâhin, iki hub'ı aynı testlerle ölçer ve hangi dilde yazıldıklarına bakmaz (plan/13 'Karar: hub dili'). v2'nin hub'ı soketten başlatıp onunla konuşan bütün kara kutu testleri **değiştirilmeden** iki hub'a karşı koşar:

- `--hub=node`: Node SEA `faustiand` (alfa hub'ı). Yeşil olmak zorunda.
- `--hub=rust`: Rust hub (2mwct1). Geçmeyen dosya hata sayılmaz; **iletim tablosuna** yazılır. Kapı H için bu tablonun boş olması gerekir.
- `--hub=v2`: v2'nin kendi `remote/hub.js` dosyası, Node altında, hiçbir şey yönlendirilmeden. Bu temel ölçümdür.

## Parçalar

| Dosya | İş |
|---|---|
| `crates/faustian-oracle` | `oracle` ikilisi (Rust): `discover`, `verify`, `run`, `report` |
| `testing/oracle/preload.js` | `NODE_OPTIONS=--require` ile her v2 test sürecine yüklenir. `<node> …/remote/hub.js` başlatmasını seçilen hub'a çevirir ve her başlatmayı günlüğe yazar. |
| `testing/oracle/manifest.json` | Kâhin kümesi: sabitlenmiş v2 commit'i, 29 hub testi, 5 yardımcı dosya ve 1 altın dosya, her biri SHA-256'sıyla. `oracle discover` üretir. |
| `testing/oracle/build-sea.sh` | v2'den Node SEA'yı derler (S5 / nbhdjh derlemesi), `package.json` dosyasını ikilinin yanına koyar ve ikiliye `remote/hub.js` dosyasının mtime'ını verir. |
| `testing/oracle/golden/remote-vectors.json` | v2'nin kripto vektörleri. Node tarafında v2'nin `remote-crypto.test.js` testi hub'ın gerçek kodunu (`remote/crypto.js`) sınar. Rust tarafındaki `tests/remote_vectors.rs` ise **hub kodu sınamaz**, çünkü Rust hub'ın henüz kripto modülü yok. Gösterdiği şu: RustCrypto ilkelleri, test dosyasında yazılı parametrelerle aynı baytları üretiyor. 2mwct1 kripto modülünü ekleyince test o modülü çağırmalı. |
| `testing/oracle/golden/usage-windows.json`, `testing/oracle/usage-windows.js` | Kullanım pencereleri: v2'nin `usage.js` `claudeWindows`'unun listesi ile hub'ın `limit::usage_windows` listesi. Her vaka bir kullanım durumunu iki biçimde yazar: `said` Claude Code'un söylediği (hub'ın tek kaynağı), `service` Anthropic'in kullanım yanıtı (v2'nin kaynağı; giriş jetonuyla okunur). `v2` sütununu `node testing/oracle/usage-windows.js [--check] [<v2 eklenti klasörü>]` doldurur: v2'nin dosyasından yalnız o fonksiyonun metnini alıp tek başına koşar, v2 modülünü yüklemez. `crates/faustiand/tests/usage_windows.rs` hub'ın listesinin aynı olduğunu sınar; `diverges` yazan vakalar (yalnız jetonlu okumada olanlar) listelenmiş ayrılıklardır. Yanıtlar v2 kodunun alanlarından yazıldı, servisten kaydedilmedi. |
| `testing/oracle/sea-handoff-test.js` | SEA'nın kilit devri: eski hub kapanırken gelen başlatıcı kilidi bekler ve hub olur. Düzeltmeden önceki SEA'da kırmızı, ölçüldü (3/3). CI'da her işletim sisteminde koşar. |
| `testing/oracle/units.json` | Hub'ı başlatmayan 29 v2 birim testinin listesi. Her biri için hedef (Rust testi ya da altın dosya) ve durum yazılı. |
| `testing/oracle/golden/units/*.json`, `testing/oracle/units-golden.js` | Bu birim testlerin veri hâli (2mwct1): her vaka bir v2 fonksiyonunun girdisi ve `v2` sütununda v2'nin verdiği. Sütunu `node testing/oracle/units-golden.js [--check] [<v2 eklenti klasörü>]` doldurur. Betik v2 dosyalarından yalnız adı geçen fonksiyonları (ya da kendi içinde kapalı bir modülü) alıp tek başına koşar. Okuduğu her v2 dosyasını altın dosyadaki SHA-256'sıyla karşılaştırır (`v2_files`; yeni sabitleme `--pin` ile). Rust testleri (`crates/faustiand/tests/v2_units.rs`, `crates/faustian-proto/tests/v2_units.rs`, `crates/fa-chat-pane/tests/v2_units.rs`) yalnız dosyaları okur, v2'yi koşmaz. Hub aynısını vermeli; iki istisna var: `diverges` yazan vakalar (gerekçesi ve `hub`, hub'ın verdiği) ve `waits` yazan vakalar (hub'da modülü yok, getirecek madde yazılı). `oracle.yml`'in `units` işi ikisini de koşar. |
| `.github/workflows/oracle.yml` | `v3`'e her push'ta ve PR'da: Node hub için macOS, Windows ve Linux; Rust hub için bir şerit. Sonda `oracle report`. Gece koşusu yok, çünkü `schedule` ve `workflow_dispatch` yalnız varsayılan daldaki (`main`) iş akışlarında tetiklenir, bu dosya ise yalnız `v3`'te. `faustiand` adlı bir bin hedefi olan paket olmadıkça Rust şeridi atlanır (gri) ve "no Rust hub binary yet: skipped" der. Paketi `oracle rust-hub` `cargo metadata` ile bulur (metin eşleştirme değil): örtük `src/main.rs`'li `faustiand` paketi de, adı `[[bin]]` bölümünün aşağılarında olan da sayılır (`tests/rust_hub_detect.rs`). `oracle report` "skipped" sözünü yalnız bu iş öyle dediyse (`--rust-skipped`) yazar; yoksa "no rust result" der. |

## Kullanım

```sh
source ~/.cargo/env && cargo build -p faustian-oracle
# v2: denizgolbas/faustian, manifest.json'daki v2_commit'te (ör. git archive <sha> | tar -x -C /tmp/v2)
BIN=$(testing/oracle/build-sea.sh /tmp/v2 | tail -1)
target/debug/oracle verify --v2=/tmp/v2                        # değişmezlik denetimi; bozuksa çıkış kodu 3
target/debug/oracle run --hub=node --hub-bin="$BIN" --v2=/tmp/v2 --jobs=2 --out=node.json
target/debug/oracle run --hub=rust [--hub-bin=<rust hub>] --v2=/tmp/v2 --out=rust.json
target/debug/oracle report --json node.json rust.json          # hub başına yüzde, iletim tablosu, kayıtlı kümeler, eşitlik CLI sütunu
target/debug/oracle report --baseline=testing/oracle/transit-baseline.json node.json rust.json cli.json   # iletim tablosu büyüdüyse 1
target/debug/oracle baseline --source="<koşu>" node.json rust.json cli.json > testing/oracle/transit-baseline.json   # tabanı yeniden al
target/debug/oracle discover --v2=/tmp/v2 --v2-commit=<sha> --jobs=6   # kümeyi yeniden çıkarır ve manifest'i yazar
```

Çıkış kodları:

| Kod | Anlamı |
|---|---|
| 0 | Tamam. Rust hub'da iletimde dosya olsa da 0'dır. |
| 1 | node ya da v2 hub'ında kırmızı dosya var, ya da kümeden eksik dosya koşuldu, ya da `--baseline` ile iletim tablosu büyüdü. |
| 2 | Kullanım ya da kurulum hatası. |
| 3 | Değişmezlik bozuk. |

## Geçici HOME (sert kural)

`run` ve `discover` her test dosyasını kendi geçici evinde koşar (`crates/faustian-oracle/src/sandbox.rs`). Geçici ev Unix'te `/tmp/fo-<pid>/<sıra>-<dosya>` altındadır (sıra numarası, adının ilk 16 harfi aynı olan iki dosya aynı klasörü paylaşmasın diye); macOS'ta soket yolları 104 baytı aşmasın diye kısa tutulur. Ayarlananlar:
- `HOME`, `USERPROFILE`, `TMPDIR`, `TEMP` ve `TMP`;
- `XDG_*` klasörleri, `APPDATA` ve `LOCALAPPDATA`;
- `FAUSTIAN_LAUNCH=''`; `FAUSTIAN_EDITOR` ve `XDG_RUNTIME_DIR` kaldırılır;
- `FAUSTIAN_LAUNCH_COMMAND` kâhinin başlatma taklidine (`testing/oracle/launch-stub.js`) ayarlanır;
- çağıranın oturumu teste geçmez: kâhinin kendi ortamındaki bütün `FAUSTIAN_*` değişkenleri (sohbet, sohbet belirteci, MCP belirteci, makine, iş, koşu, hub ayarları) ve `ANDROID_AVD_HOME` silinir; yalnız kâhinin kendi `FAUSTIAN_ORACLE_*` değişkenleri kalır. Yöntem silmedir, izin listesi değil: geri kalan her şey (PATH, araç zinciri) geçer.

Geçici ev gerçek evin kendisi, ya da gerçek evi içeren bir klasör olursa kâhin o dosyayı koşmayı reddeder. `tests/scratch_home.rs`, düzeltme yokken kırmızı veren testtir.

**Geçici ev veriyi korur, ekranı değil.** macOS'ta v2 uygulamayı `open -b dev.faustian.editor` ya da `/usr/bin/open` ile açar; ikisi de `HOME`'a bakmaz. Ekranı koruyan şunlardır:
- `run` için başlatma taklidi: v2'nin CLI'ı `--launch` istendiğinde `FAUSTIAN_LAUNCH_COMMAND`'ı çalıştırır. Kâhin bunu, hiçbir şey başlatmayan, çağrıyı günlüğe yazan ve 97 ile çıkan taklide ayarlar. Dosya "tried to launch the app" notuyla kırmızı olur (her şeritte, v2 dahil). Kendi başlatma komutunu veren test (`cli.test.js:249`) bunu kendi çocuğu için ezer. `tests/launch_stub.rs` sahte bir çocukla sınar; gerçek komut hiç çalışmaz.
- `discover` için aşağıdaki dışlama listesi.

Bilinen istisna (yalnız okuma): v2'nin `devices/env.js` `realHome()` işlevi Android SDK ve `~/.expo` için hesap veritabanındaki evi (`os.userInfo().homedir`) okur; `shellEnv()` giriş kabuğunu çalıştırır. Gerçek `~/.faustian`'a giden bir yol bulunmadı.

`discover`, `testing/oracle/discover-exclude.json` başlatma korumasını yüklemeden çalışmaz:
- Bu liste `discover`'ın uygulamayı ya da pencereyi açmaya karşı korumasıdır; geçici HOME bunu durdurmaz. Üç dosya hiç koşulmaz: `cli.test.js`, `device-shims.test.js`, `mac-update.test.js`. Gerekçe: uygulama başlatan bir yola dokunuyorlar; gerçek uygulamayı başlattıkları doğrulanmadı, başlatmadıkları da tam doğrulanmadı.
- Hub'ı başlattığı okunarak bilinen `cli.test.js` kümeye koşulmadan girer.
- Liste boşsa, bir girdinin gerekçesi yoksa ya da girdi v2 ağacında olmayan bir dosyayı anıyorsa `discover` reddeder.
- Bir dosya hub'ını başlatamadan düşerse `manifest.json` değişmez; sonuç `manifest.json.new` dosyasına yazılır.

**Yerelde hiç koşulmayanlar.** Bu üç dosyayı `run` de yalnız GitHub Actions'ta koşar (`GITHUB_ACTIONS=true`; başka araçlar geliştiricinin makinesinde de koyduğu için `CI=true` tek başına sayılmaz): ortak kurallar onları yerelde koşmayı yasaklıyor. Geliştiricinin makinesinde, komut satırında adları verilse bile koşulmazlar. Dosya adıyla tanınır, harf büyüklüğüne bakılmadan ve nasıl yazılırsa yazılsın (`./test/…`, `extension/test/…`, `CLI.test.js`); başka adlı bir bağlantı da gösterdiği dosyanın adıyla tutulur. Her biri iletimde görünür ve notu `not run outside CI: <neden>` olur; yerel bir koşu onlar için asla yeşil değildir. Liste koddadır (`crates/faustian-oracle/src/local.rs`), çünkü bir dosya düzenlenerek kural kaldırılamamalı. Başlatma korumasıyla aynı olduğunu bir test sabitler. `tests/ci_only.rs` adı verilmiş bir `cli.test.js` taklidinin CI dışında hiç başlamadığını, CI'da başladığını sınar.

## Kümenin nasıl çıkarıldığı (`oracle discover`)

v2'nin varsayılan olarak koşturduğu her `*.test.js` dosyası (`-live` dosyaları hariç) v2'nin kendi `test/run.js` dosyasıyla koşar. Hiçbir şey yönlendirilmez. Preload, `remote/hub.js` dosyasını başlatan test dosyalarını yazar. Hub'ı başlatmadan düşen dosya da ayrıca bildirilir, çünkü o durumda küme eksik çıkabilir. 824d0c7 commit'inde sonuç **29 dosya**:

agent-browser, cli-audit, cli, devices-hub, jobs-hub, jobs-schedule, link-hub, link-terminal, machines-agents, machines-cli, machines-hub, machines-ui, mcp-agents, mcp-same-work, mcp-server, pair-method, phone-ask, phone-jobs, phone-language, phone-open, phone-projects, phone-resume, remote-flows, remote-paging, remove-phone, start-options, workitems-agents, workitems-close, workitems-hub.

Kümenin dışında kalanlar:

- `devices-live`: canlı test. Gerçek simülatör gerektiriyor ve v2'nin koşucusu da onu atlıyor.
- `chat-outcome`, `chat-tree`, `vendors`, `zero-balance`: `remote/hub.js` dosyasını yalnız metin olarak okuyorlar, hub'ı başlatmıyorlar.

## Değişmezlik

`oracle run` önce `verify` çalıştırır. Şu durumlardan herhangi biri kâhini kırmızı yapar (çıkış kodu 3):

- manifest'teki bir dosya değişmiş ya da silinmiş (CRLF, LF sayılır);
- `quarantine` listesinde herhangi bir girdi var;
- manifest'te hiç hub testi yok.

- manifest'in dosya listesi, kâhinin kendi kodunda sabitlenmiş listeden (`crates/faustian-oracle/src/pinned.rs`: rol, yol ve hub testi sayısı) farklı.

Yani manifest'ten bir girdiyi silmek, ya da manifest'e girdi eklemek de kırmızıdır. Liste ancak gözden geçirilen bir commit'le, `pinned.rs` de değiştirilerek değişir; küme gerçekten değişince `oracle discover` yapıştırılacak satırları yazar. Kümeden bir dosyayı koşmamak da kırmızıdır: yüzde, sabitlenmiş 29 dosyaya göre hesaplanır.

## Hangi hub cevap verdi (kandırılamazlık)

Bir dosyanın node ya da rust için yeşil sayılması için testlerinin geçmesi yetmez. Şunların hepsi tutmalı (`crates/faustian-oracle/src/run.rs`, `Evidence::verdict`):

1. **Her başlatma yönlendirilmiş olmalı.** Preload şu çağrıları sarar: `spawn`, `execFile`, `fork`, `spawnSync`, `execFileSync`, `exec`, `execSync`. Hub'ı komut satırıyla başlatan bir çağrı yeniden yazılmaz; `unredirected` olarak yazılır ve dosyayı kırmızı yapar. Bu çağrılar: `exec` ya da `execSync`, `shell: true`, ve hub'ı argv[0] dışında anan çağrılar. Preload, testin sıfırdan kurduğu env'e de geri konur. Böylece v2'nin hub'ı Node altında yine de başlarsa kendini `unredirected … v2-hub-process` diye ele verir.
2. **Cevap veren hub seçilen hub olmalı.** Her yönlendirilmiş başlatmadan sonra o başlatmanın HOME'undaki `~/.faustian/run/hub.json` okunur. v3'ün hub'ı verisini `FAUSTIAN_HOME` yoksa `~/.faustian-preview`'da tutar; preload Node olmayan bir hub'a `FAUSTIAN_HOME=<testin HOME'u>/.faustian` verir (test kendisi vermediyse), v2'nin testleri hub'ı aradıkları yerde bulsun. Bu ev bir karalama klasörü olmalı: kâhinin sandbox kökünün (`FAUSTIAN_ORACLE_ROOT`) ya da geçici klasörün içinde, gerçek ev ya da onun üstündeki bir klasör değil, gerçek evin `.faustian`'ı ya da `.faustian-preview`'ı da değil. Değilse preload başlatmayı reddeder (`refused`), çağrı hata atar ve dosya kırmızı olur. Okunan `state: ready` kaydında iki şart aranır:
   - `build` beklenen değer olmalı. node için `node-sea`, rust için `dev` (faustiand bunu yazar); `--expect-build` ile değiştirilebilir.
   - `pid` kâhinin bu dosyada başlattığı hub'lardan birinin olmalı.

   v2'nin hub'ı `hub.json` yazmaz, yani onun cevabı hiçbir zaman kanıt sayılmaz.
3. **Her başlatmanın bir cevap satırı olmalı.** 30 sn içinde cevap gelmeyen ya da koşu sonunda hiç satırı olmayan başlatma da kırmızıdır. Başlatan süreç erken çıkabilir; örneğin `jobs/tick.js` hub'ı ayrık başlatıp hemen çıkar. Bu durumda bekleme işini preload'suz, ayrık küçük bir izleyici devralır.

4. **Testin hub'dan istediği hub'a ulaşmalı.** Preload yalnız kendi `--require`'ını çıkarır; testin `NODE_OPTIONS`'ındaki gerisi Node hub'ına geçer. Örnek: `mcp-agents.test.js` hub'ı `--require fixtures/clock-behind.js` ile başlatır, yani hub'ın saati 50 ms geri kalır. SEA bunu yükler, bu ölçüldü. Node olmayan bir hub (Rust) `--require` yerine getiremez. O zaman başlatma `notequivalent` diye yazılır, dosya yeşil sayılmaz ve rust'ta notuyla iletim tablosuna girer. `tests/hub_options.rs` her iki durumu da sınar.

Kanıt, `oracle report --json` çıktısının `proof` alanında dosya başına yazılır: başlatma sayısı, ikili, `pid build` çiftleri, cevapsız başlatmalar ve yönlendirilmeyen başlatmalar. Sarılamayan yollar `unwrapped_paths` alanında adlarıyla listelenir.

Bu kuralların düşebildiğini `tests/cannot_be_fooled.rs` gösterir. Sahte bir v2 ağacına ve sahte bir hub'a karşı gerçek `oracle run` koşulur:
- doğru build söyleyen hub: yeşil;
- başka bir build söyleyen hub: kırmızı;
- hub'ı bir de `exec` ile başlatan test: kırmızı.

**Yalnız Unix'te koşan testler:** `tests/cannot_be_fooled.rs` (kural 1 ve 2), `tests/hub_options.rs` (kural 4), `tests/scratch_home.rs` (geçici HOME), `tests/launch_stub.rs` (başlatma taklidi) ve `tests/mcp_redirect.rs` (MCP sunucusu). Sahte hub `#!/usr/bin/env node` betiği, başlatma komutu `/bin/sh` biçimi. Windows'ta bu dosyalar boş derlenmez; her biri `skipped_on_windows` adlı, "skipped on Windows" yazan bir test koşar. Windows'taki oracle işi kural 2'yi gerçek 29 dosyada yine kanıtlar (her dosya, kâhinin başlattığı bir pid'den `node-sea` cevabı ister); kural 4 ve geçici HOME için Windows'ta yalnız kodun koştuğu görülür, `USERPROFILE`'ın ve `clock-behind.js`'in hub'a ulaştığı orada ölçülmez.

Ölçüm (macOS, 824d0c7, SEA): 29/29 yeşil. 41 hub başlatmasının 41'i de `node-sea` olarak, kâhinin başlattığı bir pid'den cevaplandı. Cevapsız 0, yönlendirilmeyen 0.

## Rust hub

Rust hub'ın ikilisi gelince (2mwct1) CI'daki `--hub=rust` işi (v3'e push ve PR) kendiliğinden koşar; ikili yokken o iş atlanır. Elle `--hub=rust` ikilisiz koşulursa her dosya "iletimde" görünür ve notu "no Rust hub binary yet" olur. Bütün dosyaları iletimde olan bir rust koşusu tasarım gereği 0 ile çıkar, yani iş yeşil görünür; tek işaret rapordaki yüzde ve iletim tablosudur. Hub'ın tel biçimi v2 ile birebir aynı olduğu sürece testlerde değişecek bir şey yok. Rust hub'ın kâhin için üç sözleşmesi var:
- `<bin> <yol>/hub.js` biçiminde başlatılır; ikinci argümanı yok sayabilir.
- Hazır olunca `~/.faustian/run/hub.json` dosyasına `{"pid": <kendi pid'i>, "build": "dev", "state": "ready"}` yazar (HUB-05 biçimi; faustiand `dev` yazar). Preload ona `FAUSTIAN_HOME=<testin HOME'u>/.faustian` verir.
- Testlerin hub'a ortamdan verdiği değişkenleri v2'nin hub'ı gibi uygular. 824d0c7'de 29 dosyanın hub koduna geçirdikleri:
  - `FAUSTIAN_JOBS_SYSTEM_STUB` (`jobs/alarm.js`): launchd, systemd ve Görev Zamanlayıcı'ya dokunma, yalnız yaz. Uygulanmazsa test gerçek sistem zamanlayıcısına iş kurar; `jobs-schedule` bunun için.
  - `FAUSTIAN_TEST_AGENT` (`jobs/runner.js`, `core/agents.js`): gerçek ajan yerine test ajanı.
  - `FAUSTIAN_HUB_IDLE_MS` (`remote/hub.js`): boşta kapanma süresi.
  - `FAUSTIAN_RING_BYTES` (`remote/hub.js`): çıktı halkasının boyu.
  - `FAUSTIAN_JOBS_KILL_MS`, `FAUSTIAN_JOBS_QUOTA_MS` (`jobs/runner.js`): iş öldürme ve kota süreleri.
  - `FAUSTIAN_MACHINES_LOOPBACK`, `FAUSTIAN_MACHINES_PAIR_MS`, `FAUSTIAN_MACHINES_PING_MS` (`remote/hub.js`, `remote/peers.js`): makineleri yerel döngüde eşle, süreler.
  - `FAUSTIAN_CHAT`, `FAUSTIAN_CHAT_TOKEN`, `FAUSTIAN_JOB`, `FAUSTIAN_RUN`, `FAUSTIAN_MCP_TOKEN` test ayarı değil, hub'ın çocuklarına verdiği oturum bağlamıdır; protokolün parçası olarak aynen uygulanır.

**İletim tablosu yalnız küçülür (2mwct1).** `testing/oracle/transit-baseline.json` her hub testi için rust'ta (Linux) kaç kontrolün düştüğünü (`failed`) ve kaçına hiç varılmadığını (`not_run`) tutar. `not_run`, aynı rapordaki node sonucuna göre sayılır: node'un o dosyada geçtiği kontroller, eksi rust'ın geçtikleri ve düşürdükleri. Erken çöken ya da zaman aşımına uğrayan bir dosyanın düşeni azdır ama varılmayanı çoktur; yalnız düşene bakmak açığın çoğunu saklar. Bu yüzden `not_run` yeşil dosyalarda da tutulur: rust'ta yeşil bir dosya node'dan az kontrol koşmuş olabilir. CI'daki `oracle report --baseline=…` şu durumlarda kırmızıdır (çıkış 1):
- bir dosyanın açığı büyürse: node'un orada geçip rust'ın geçmediği kontroller, yani düşen ile varılmayanın toplamı. Bir kontrolün düşenden varılmayana ya da tersine geçmesi (zaman aşımının bir kontrol önce ya da sonra gelmesi) açığı değiştirmez, kırmızı yapmaz;
- yeşil bir dosya yeşillikten çıkarsa;
- tabanda olmayan bir dosya yeşil değilse;
- tabanda olup kümede olmayan bir dosya varsa;
- rust ya da node sonucu yoksa;
- v2 iğnesi değişmişse.

CLI şeridinin (rfmv8x) kendi tablosu vardır: tabandaki `cli`. Aynı kurallarla, aynı node sonucuna göre sayılır. Rust hub'ın tablosundan ayrı tutulur, çünkü aynı dosya (`cli.test.js`) orada başka bir ikilinin sayısıdır. Satırları `cli lane <dosya>` diye başlar. Tabanda `cli` varsa CLI şeridinin sonucu da gerekir; yoksa rapor kırmızıdır. `oracle baseline`'a CLI şeridinin sonucu da verilirse `cli` tablosunu da yazar.

**Sahte yeşil (2mwct1).** Rust'ta bir dosya ancak şu iki koşulla yeşil sayılır: geçtiği kontrol sayısı, node'un aynı platformda aynı dosyada geçtiğinden az değil, yani varılmayan kontrolü yok. Süreç çıkış 0 verse de bu tutmuyorsa dosya yeşil değildir. Böyle bir dosya, reddedilen bir şeyi sonsuza dek bekleyip yapacak işi kalmayınca sessizce kapanmıştır. Rapor onu ayrı bir satırda yazar (`false green (sahte yeşil)`, örneğin `workitems-hub.test.js: exit 0 but 1/28`) ve yeşil saymaz. Tabandaki `green` da bu kuralla hesaplanır (`report::is_green`), elle yazılmaz. Aynı platformda node sonucu yoksa dosyanın kendi durumu geçerlidir.

Sayılar düştüğünde rapor bunu `better:` satırlarında yazar. Aynı PR'da taban `oracle baseline` ile yeniden alınır, böylece tablo yalnız küçülür.

**Eşdeğer olamayan dosyalar.** v3'ün hub'ının bilerek yapmadığı bir şeye dayanan bir dosya, manifest'in `not_equivalent` listesine yazılır: `{path, hub: "rust", why}`. Böyle bir dosya yine koşulur ama o hub için hiçbir zaman yeşil sayılmaz; notu `not equivalent: <why>` olur. Kırmızıysa kırmızı kalır. Liste yalnız `rust`'ı adlandırabilir, yalnız manifest'in hub testlerini ve her girdinin bir sebebi olmalı; yoksa `verify` kırmızıdır. Bugünkü girdiler: `devices-hub`, `jobs-hub`, `link-hub`, `machines-agents`, `machines-ui`, `mcp-agents`, `mcp-same-work`, `mcp-server`, `pair-method`, `phone-ask`, `phone-jobs`, `phone-language`, `phone-open`, `phone-projects`, `phone-resume`, `remote-flows`, `remote-paging`, `remove-phone`, `start-options`, `workitems-agents`, `workitems-close`, `workitems-hub`. Hepsi v2'nin penceresiyle (sahte bir pencere ya da v2'nin kendi pencere kodu) kuruluyor; v3'ün hub'ı ise pencere sunmuyor (`bye V3_OWNS`). Her birinin kontrolleri, v2'deki sırayla ve v2'deki adlarıyla, faustiand'ın testlerinde bir listede durur (`crates/faustiand/tests/<dosya>.rs`, ör. `mcp_agents.rs`). Listede her kontrol üçünden biridir: aynı şeyi sınayan bir v3 testi (dosyası ve adı; listenin testi ikisinin de var olduğunu sınar), "bilerek farklı" (v3 bunu bilerek başka yapıyor, nasıl yaptığıyla) ya da "bekliyor" (v3'te henüz yok; beklediği madde ve eksik olan). 2mwct1'in denemesi, pencerenin yerine hub'ı süren bir ara katmanın bu dosyaları ilerletmediğini gösterdi: v2'nin testleri pencerenin kendi durumunu okuyup yazıyor ve v3'ün ilk bilerek farklı davranışında duruyor.

**Yerel çerez.** v3'ün hub'ı her yerel istemciden çerez sınaması ister: welcome bir nonce taşır, istemci `auth {mac: hex(HMAC-SHA256(çerez, nonce ‖ client.name))}` ile cevap verir (plan/11 §6.1). v2'nin istemcileri bunu bilmez. Node olmayan bir hub'da preload onların yerine cevap verir, yalnız Unix soketinde. Çerez soketin yanındaki `local.cookie`'dir (`<FAUSTIAN_HOME>/remote/`). Yalnız o klasör `notScratch` denetiminden geçerse okunur; gerçek evdeki bir çerez hiçbir zaman okunmaz, deneme `refused` yazılır ve dosya kırmızı olur. İstemcinin hello'dan sonra yazdıkları welcome gelene kadar bekletilir, auth ilk gider. Çerez ve mac hiçbir günlüğe, çıktıya ya da hata iletisine yazılmaz. Windows'ta (adlandırılmış boru) cevap verilmez; Rust şeridi Linux'ta koşar.

**v3'ün MCP sunucusu (2mwct1).** v3'te ajanların MCP sunucusu hub'ın kendisidir: `faustiand mcp` (`crates/faustiand/src/mcp.rs`). Rust hub koşusunda bir testin v2'nin `mcp-server/server.js`'ini başlatması preload'da `<hub> mcp` olur. Böylece kâhin v2'nin sunucusunun v3 hub'ıyla konuşmasını değil, v3'ün araçlarını ölçer. Ortam şöyle çevrilir: v2'nin sohbet jetonu (`FAUSTIAN_CHAT_TOKEN`) team jetonu olarak verilir (`FAUSTIAN_TEAM_TOKEN`), yanında testin veri kökündeki team soketi (`<FAUSTIAN_HOME>/remote/team.sock`; Windows'ta boru adı bilinmediği için verilmez). Dış istemci jetonu (`FAUSTIAN_MCP_TOKEN`) iki tarafta aynı addadır. Veri kökü, hub'ınki gibi, testin evindeki `.faustian`'dır. Her başlatma günlükte `mcp <test> <pid> <program>` satırı bırakır. Node koşusu v2'nin sunucusunu tutar, çünkü taban odur. v2'nin sunucusu başka bir yoldan (bir kabuk satırı, `mcp-server.test.js`'in yazdığı `~/.faustian/bin/faustian-mcp` gibi) Rust koşusunda çalışırsa `unredirected <test> v2-mcp-server-process` yazılır ve dosya kırmızı olur. `tests/mcp_redirect.rs` üçünü de sınar.

## CLI şeridi (rfmv8x, HUB-35)

v2'nin CLI testleri (`*cli.test.js`) v3'ün Rust `faustian` ikilisine karşı, **değiştirilmeden** koşar. Hub v2'nin kendi hub'ıdır, yani çıkan her fark CLI'ındır.

```sh
cargo build -p faustian-oracle -p faustian-cli
target/debug/oracle run --hub=v2 --cli-bin=target/debug/faustian --v2=/tmp/v2 --out=cli.json
```

- Kâhin teste `FAUSTIAN_ORACLE_CLI=<ikili>` verir. Preload, `<node> …/cli/faustian.js <argümanlar>` başlatmasını `<ikili> <argümanlar>` yapar. `FAUSTIAN_HOME`'u test vermediyse `<testin HOME'u>/.faustian` yapar. HOME ile `FAUSTIAN_HOME` karalama klasörü değilse başlatmayı reddeder (`refused`). Her başlatmayı `cli <test> <pid> <ikili>` diye günlüğe yazar.
- Kabukla (`exec`, `shell: true`) ya da komut satırına gömülü başlatılan bir CLI yönlendirilemez: `unredirected <test> cli-…` yazılır. Preload'u atlayıp koşan bir v2 CLI süreci de kendini aynı biçimde yazar.
- `--cli-bin` verilince bir dosya ancak en az bir CLI başlatması yönlendirildiyse ve yönlendirilemeyen olmadıysa yeşil sayılır. Geçmeyen dosya **iletimdedir**, şerit kırmızı olmaz. Dosya adı verilmezse manifest'in `cli.test.js` ile biten hub testleri koşar.
- Çıktının sonunda `CLI lane:` özeti vardır: dosya başına durum, geçen/düşen sayısı ve FAIL satırları. Tam çıktı `--logs` klasöründedir.
- `oracle.yml`'in `cli` işi bunu Linux'ta koşar. Özet işin özetine yazılır, sonuç ve günlükler `cli-lane-Linux` yapıtındadır. `oracle report`'ta hub satırı olmaz, çünkü yüzdeler 29 dosyalık kümeye göredir. Rapor sonucu yalnız iletim tabanının `cli` tablosu için okur (2mwct1).
- Sınama `tests/cli_lane.rs`'tedir (yalnız Unix).

SEA derlemesi `ORACLE_TRACE=1` ile adım adım izlenir.
