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
| `testing/oracle/golden/remote-vectors.json` | v2'nin kripto vektörleri. Rust tarafı `tests/remote_vectors.rs`, Node tarafı v2'nin `remote-crypto.test.js` dosyası. |
| `testing/oracle/units.json` | Hub'ı başlatmayan 29 v2 birim testinin listesi. Her biri için hedef (Rust testi ya da altın dosya) ve durum yazılı. |
| `.github/workflows/oracle.yml` | Node hub için macOS, Windows ve Linux'ta, her push'ta ve PR'da. Rust hub için her gece. Sonda `oracle report`. |

## Kullanım

```sh
source ~/.cargo/env && cargo build -p faustian-oracle
# v2: denizgolbas/faustian, manifest.json'daki v2_commit'te (ör. git archive <sha> | tar -x -C /tmp/v2)
BIN=$(testing/oracle/build-sea.sh /tmp/v2 | tail -1)
target/debug/oracle verify --v2=/tmp/v2                        # değişmezlik denetimi; bozuksa çıkış kodu 3
target/debug/oracle run --hub=node --hub-bin="$BIN" --v2=/tmp/v2 --jobs=2 --out=node.json
target/debug/oracle run --hub=rust [--hub-bin=<rust hub>] --v2=/tmp/v2 --out=rust.json
target/debug/oracle report --json node.json rust.json          # hub başına yüzde, iletim tablosu, kayıtlı kümeler, eşitlik CLI sütunu
target/debug/oracle discover --v2=/tmp/v2 --v2-commit=<sha> --jobs=6   # kümeyi yeniden çıkarır ve manifest'i yazar
```

Çıkış kodları:

| Kod | Anlamı |
|---|---|
| 0 | Tamam. Rust hub'da iletimde dosya olsa da 0'dır. |
| 1 | node ya da v2 hub'ında kırmızı dosya var, ya da kümeden eksik dosya koşuldu. |
| 2 | Kullanım ya da kurulum hatası. |
| 3 | Değişmezlik bozuk. |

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

Kümeden bir dosyayı koşmamak da kırmızıdır: yüzde, manifest'teki 29 dosyaya göre hesaplanır.

## Rust hub

Rust hub'ın ikilisi gelince (2mwct1) gece işine `--hub-bin` eklenir. O zamana kadar her dosya "iletimde" görünür ve notu "no Rust hub binary yet" olur. Hub'ın tel biçimi v2 ile birebir aynı olduğu sürece testlerde değişecek bir şey yok. Hub `<bin> <yol>/hub.js` biçiminde başlatılır ve ikinci argüman yok sayılabilir.
