# wbs1te ölçüm notları (2026-12-24)

Ham çıktılar bu klasörde. Özet ve yorum: `../RAPOR.md`.

## Ortam

- **Yerel makine:** macOS (Darwin 25.5), Apple silicon, 10 çekirdek, 32 GB. Ölçüm sırasında makine başka işlerle doluydu: yük ortalaması 165–300, takas alanının 24 GB'ından 23 GB'ı kullanımdaydı. Bu yüzden yereldeki **süreler güvenilmez**; boyutlar, bayt sayıları ve geçti/kaldı sonuçları yükten etkilenmez.
- **CI makinesi:** GitHub Actions, herkese açık `denizgolbas/faustian` deposu, commit `e19b699`. Zed ölçümü: `ubuntu-24.04`, 4 vCPU, 15 GB (`wbs1te-delta-bench` #51621750354). Çökme denetimi: `ubuntu-24.04`, `windows-2025`, `windows-11-arm` (`wbs1te-spike` #51621750331).
- **Bağlantı:** ölçüm günü 2,4–9,7 MB/s tepe hız (kısıtlamasız senaryolarda).

## rel04/ — sürdürülebilir güncelleyici

Hedef: `github.com/zed-industries/zed/releases/download/v1.29.3/zed-remote-server-linux-x86_64.gz` (39 358 506 bayt, 8 MiB'lik 5 parça). Herkese açık bir varlık; GitHub'ın gerçek varlık sunucusuna (`release-assets.githubusercontent.com`) yönlenir.

Komut: `scripts/rel04-bench.sh <bin> <çıktı> <senaryo>`. Her dosya o senaryonun `summary.json` çıktısıdır.

| Dosya | Senaryo | Kötü bağlantı nasıl yapıldı |
|---|---|---|
| `badsig.json` | İmzalandıktan sonra akışın bir baytı değişti | — |
| `throttle.json` | 1 Mbit/s, 40 sn | `wbs-netem --rate-bps 125000` |
| `cut.json` | %50'de bağlantı 20 sn kesildi | `wbs-netem --cut-at 19679253 --cut-secs 20`: bütün bağlantılar kapanır, yenileri reddedilir |
| `kill.json` | %50'de süreç `kill -9` ile öldürüldü, yeniden başlatıldı | — |
| `stall.json` | 8 MB'ta 45 sn boyunca hiçbir bayt geçmedi | `wbs-netem --stall-at 8000000 --stall-secs 45`: soketler açık kalır |

Alanlar: `t_ms` süreç başından beri milisaniye; `received` bu sürecin aldığı gövde baytı (atılanlar dahil); `lost_bytes` = bütün koşuların `received` toplamı − dosya boyutu; `proxy_down_bytes` vekilin istemciye geçirdiği bayt (TLS ve HTTP başlıkları dahil).

**Sapma:** kabul ölçütü `tc`/`pfctl` diyor. İkisi de `root` ister ve bütün makinenin ağını kısar; makinede sahibi ve başka ajanlar çalışıyordu. Bunun yerine yalnızca bu istemcinin geçtiği yerel bir `CONNECT` vekili (`wbs-netem`) kullanıldı.

## rel05/ — dosya başına delta

- `zed-*.ci-ubuntu-x64.txt`: `scripts/rel05-zed-bench.sh` çıktısı (CI). Her adım `/usr/bin/time -v` altında koştu; tepe bellek ve süre oradan.
- İmzalı uygulama testi (yerel, Maccy 2.7.1 → 2.8.0) sayıları `../RAPOR.md` içinde; komutlar orada yazılı.

## rel06/ — çökme yakalama

- `*-scrub.macos-arm64.json`, `*-sym.macos-arm64.json`: `scripts/rel06-check.sh` içindeki `wbs-dumpcheck` özetleri (yerel macOS).
- `*.linux-arm64.json`: aynı betik, yerel Docker içinde Linux arm64 (`rust:1` imajı).
- `ci-*.e19b699.txt`: aynı betiğin CI'daki çıktısı (Linux x64, Windows x64, Windows arm64), commit `e19b699`. Windows arm64'teki `FAIL scrub` satırı sonraki commit'te düzeltilen sızıntıdır.
