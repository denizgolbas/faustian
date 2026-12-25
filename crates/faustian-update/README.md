# faustian-update

Faustian v3'ün güncelleyicisi (madde `6z0rqg`: REL-1.4, REL-1.5, REL-1.6). Plan: `plan/08-platforms-release-deep.md` §3.5, §3.8, §3.9, §4.4.

| Modül | Ne yapar |
|---|---|
| `canon` | Katı JSON okuma (yinelenen anahtar reddedilir) ve imzanın kapsadığı RFC 8785 biçimi |
| `sign`, `keys` | Ed25519; kök → sürüm anahtarı zinciri (`keys.json`); her anahtar kanallarına bağlı (karar 44: stable anahtarı yalnız stable); süresi dolmuş, iptal edilmiş, bilinmeyen, başka kanalın anahtarı, iki kimlikle listelenen tek açık anahtar ve eski `serial` reddedilir; `keys.json` en çok 400 gün geçerli (`expires`), uygulamada derlemede gömülü en düşük `serial` (`MIN_KEYS_SERIAL`, `FAUSTIAN_MIN_KEYS_SERIAL`) |
| `feed` | `feed/v1/<kanal>.json` türleri ve doğrulama; `seq` ve `generated` tekrar oynatma tabanı, 30 günlük `expires` (karar 39, kayıtlı taban olmasa da), saat kayması kuralı (`time::CLOCK_SKEW`, bir gün); tam dosya, delta ve dosya bildirimi özetle bağlı |
| `policy` | Kanal geçişleri, yayılım kovası, geri çekilen sürümler, ana sürüm kapısı, `minFrom`, sabitlenmiş sürüm ve geri dönüş |
| `install` | Kurulum türleri; Store, snap, apt, Homebrew, winget `managed` (çıkış 5) |
| `download` | 8 MiB `Range` parçaları, günlük, takılma, aynalar, duraklat/sürdür/iptal, ölçülü ağ, disk denetimi (`net` özelliği) |
| `progress` | `faustian update apply --json` satırları ve uygulama bildirim metni (`net`) |
| `staging` | Hazırlık ağacına sembolik bağdan geçmeden yazma (wbs1te inceleme şartı) |
| `state` | Kurulum kimliği, tekrar oynatma tabanları, kötü sürümler; bozuk `state.json` kapalı başarısız olur (`bad-state`); bir kanalın `seq` tabanı onu koyan anahtara bağlıdır, `keys.json` o anahtarı iptal edince, çıkarınca ya da süresi bitince bırakılır (`generated` tabanı ve sürüm tabanları kalır) |
| `client` | `check`: managed → anahtarlar → akış → karar; her taban doğrulanır doğrulanmaz kaydedilir; gövde boyu sınırı, okuma ve toplam süre sınırı; indirme işi (`net`) |

Onay (yeni ana sürüm, geri dönüş) çağıranındır: `Offer::check_consent` neyin gerektiğini söyler; kullanıcıya soran CLI ve uygulama `xgnyww` maddesidir.

**CLI ve uygulama henüz yok.** Onların yerine `faustian-update-test` adlı küçük bir test ikilisi var: `check` + indirme yapar ve CLI'ın basacağı JSONL'yi basar (`tests/cli.rs`). Değiştirme (swap), sağlık denetimi, delta uygulama ve codesign denetimi sonraki maddelerdedir (REL-1.7, REL-1.8).

Şemalar: `schema/update-feed.v1.json`, `schema/update-keys.v1.json`, `schema/update-progress.v1.json`. Akışı düzenleyen ve yeniden imzalayan araç: `cargo xtask feed …` (`xtask/src/feed.rs`). Anahtar töreni: `ANAHTAR-TORENI.md` (yazıldı, yapılmadı).

Bu depodaki bütün anahtarlar testlerin çalışırken ürettiği **test anahtarlarıdır**; depoda anahtar dosyası yoktur.

```sh
cargo test -p faustian-update            # birim, zincir, politika, indirme, test ikilisi
cargo test -p xtask feed                 # xtask feed
cargo run -p faustian-update --example schema-samples -- /tmp/s && \
  python3 crates/faustian-update/tests/schema_check.py schema /tmp/s   # jsonschema paketi gerekir
```
