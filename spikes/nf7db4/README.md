# CLI denemeleri (nf7db4)

Atılacak deneme kodu. Sonuçlar ve ölçümler: [`RAPOR.md`](RAPOR.md). Plan: `plan/11-cli-deep.md` (§6.1, "New project tasks").

| Klasör | Ne | Ölçüt |
|---|---|---|
| `cli/` | Rust `faustian`: hub soketine (Unix) ya da adlı boruya (Windows) bağlanır, `status` ve `chats` v2 ile aynı çıktıyı verir. Windows'a özgü parçalar `src/win.rs`: boru sahibi denetimi, Ctrl+C → 130, ConPTY koşucusu, MSIX takma adı ve çocuk süreç yoklaması. | CLI-0.1, 0.4, 0.5 |
| `harness/` | `serve.js`: gerçek v2 hub'ı (Node ya da Node SEA) kapalı bir HOME'da sahte bir pencereyle ayağa kaldırır. `parity.js`: Rust ve v2 CLI'sini aynı hub'a karşı koşar, çıktıyı bayt bayt karşılaştırır, `--json` çıktılarını `cli/schema.json` kurallarıyla denetler. `bench.js`: süre ölçer. | CLI-0.1 |
| `corpus/` | v2 CLI'nin altın derlemi: `cases/*.case.json` (377 vaka: her komut × metin/JSON × her hata). `fake-hub.js` deterministik sahte hub, `record.js` kaydeder, `verify.js` yeniden oynatır ve JSON belgelerini `cli-output.v1.schema.json` ile doğrular. `convert-schema.js` v2 `cli/schema.json`'u JSON Schema 2020-12'ye çevirir. | CLI-0.3 |
| `auth/` | `link-auth.js` (çerez + nonce + HMAC, hub'a alınacak parça), `proto-hub.js` (çereze bakan Node hub örneği), `test.js` (uçtan uca sınama). | CLI-0.5 |
| `windows/` | `checks.ps1` (boru, ConPTY'de Ctrl+C ve Türkçe metin), `pack.ps1` + `AppxManifest.xml` + `alias-check.ps1` (MSIX takma adı), `squat-check.ps1` + `squat.js` (başka kullanıcının boruyu kapması). | CLI-0.4, 0.5 |
| `unix-checks.sh` | macOS ve Linux'ta hepsinin toplu koşusu (Node hub ve Node SEA hub). | |
| `logs/` | Kabul ölçütlerinin dayandığı günlükler (macOS yerel; Linux ve Windows CI yapıtlarından). | |

İş akışı: `.github/workflows/nf7db4-cli.yml` (macOS, Linux, Windows x64 ve arm64).

## Yerelde koşmak (macOS / Linux)

```sh
source ~/.cargo/env
(cd spikes/nf7db4/cli && cargo build --release --features test-hooks && cp target/release/faustian /tmp/faustian-hooks && cargo build --release)
# test-hooks: a build with the FAUSTIAN_TEST_* variables (cookie test); the plain release build has no code for them
V2=<v2 deposunun extension klasörü>          # v2: bu deponun main dalı, 824d0c7
(cd spikes/nbhdjh/sea && V2=$V2 ./build.sh /tmp/sea)   # Node SEA hub (isteğe bağlı)
spikes/nf7db4/unix-checks.sh $PWD/spikes/nf7db4/cli/target/release/faustian $V2 /tmp/sea /tmp/out /tmp/faustian-hooks
```

Hiçbir koşu gerçek Faustian'ı, `~/.faustian`'ı ya da bir pencereyi açmaz: her şey `/tmp` altında kapalı bir HOME'da,
v2'nin pencere açan testleri (`--launch`, `open`) hiç koşulmadan çalışır. v2 CLI'si ortamda `FAUSTIAN_*` değişkenleri
silinmiş olarak koşar (`FAUSTIAN_CHAT_TOKEN` dahil: bir sohbetin içinden koşulduğunda hub onu "ajan" sayardı).
