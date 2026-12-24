# ED-S4-01 raporu: `kod_*` çalışma alanı, `gpui_sum_tree`, `cargo-deny`

Madde: gqmexy (üst: nyy0ch, Deneme S4). Kod: `spikes/s4/`. CI: `.github/workflows/s4-kod.yml`.

## Ne kuruldu

- `spikes/s4/`: kökten ayrı, geçici Cargo çalışma alanı ("deneme deposu"). Kendi `Cargo.lock`, `deny.toml` ve
  `rust-toolchain.toml` (1.100.1) dosyası var. Kökteki çalışma alanıyla (S1, gnqk3g) çakışmasın diye ayrı tutuldu.
- `kod_sum_tree`: crates.io'daki `gpui_sum_tree` 0.3.0 (Apache-2.0) `vendor/gpui_sum_tree/` altına
  **değiştirilmeden** alındı. Paket bunu yeniden dışa aktarıyor. `NOTICE` dosyası telif, lisans, kaynak commit'i ve
  sha256 değerini yazıyor.
- `kod_rope`, `kod_text`, `kod_select`, `kod_bigfile`: sonraki S4 maddeleri için boş kabuklar.
- `deny.toml`: plan/04 §1 lisans izin listesi (+ sahip kararı 36: MPL serbest). Yalnız crates.io kaynağına izin
  var. Yanked sürümler ve güvenlik uyarıları CI'ı durduruyor.
- `scripts/check-no-gpui.sh`: her çekirdek paketin ağacında adı `gpui` ile başlayan paket var mı (`gpui_sum_tree`
  hariç). Tüm özellikler, tüm hedefler; normal, build ve dev kenarları.
- `scripts/verify-vendor.sh`: vendored dizini crates.io'daki paketle bayt bayt karşılaştırıyor.

## Ölçümler (R-mac, Apple Silicon, rustc 1.100.1)

| Denetim | Sonuç |
|---|---|
| `cargo build --workspace --lib --target aarch64-apple-darwin` | geçti, 11 s |
| `… --target x86_64-apple-darwin` | geçti, 13 s |
| `… --target x86_64-pc-windows-msvc` | geçti, 17 s |
| `… --target x86_64-unknown-linux-gnu` | geçti, 10 s |
| `… --target aarch64-unknown-linux-gnu` | geçti, 7 s |
| `cargo fmt --all --check` | temiz |
| `cargo clippy --workspace --all-targets --all-features -D warnings` | temiz (vendored paket dahil) |
| `cargo test --workspace` | 13 test geçti (vendored sum_tree 11, `kod_sum_tree` 2) |
| `cargo deny check` (licenses, bans, sources, advisories) | hepsi ok. Bağımlılık ağacında 1 lisans bile izin dışı değil |
| `scripts/check-no-gpui.sh` | 5/5 çekirdek paket boş |
| `scripts/verify-vendor.sh` | crates.io ile aynı (sha256 `5cdf681a…d986`) |

Çapraz derlemeler yalnız kütüphane derlemesi (bağlayıcı gerekmiyor). Tam derleme ve testler CI'da her üç işletim
sisteminde koştu (çalıştırma 51595932923, hepsi başarılı):

| CI işi | Sonuç | Süre |
|---|---|---|
| build macos-15 (`build --all-targets`, `test`, gpui denetimi) | başarılı, 13 test | 29 s |
| build windows-2025 | başarılı, 13 test, 5/5 çekirdek paket gpui'siz | 69 s |
| build ubuntu-24.04 | başarılı, 13 test, 5/5 | 50 s |
| fmt, clippy, cargo-deny (licenses/bans/sources), advisories, vendor denetimi (ubuntu) | hepsi ok | 35 s |

İnceleme düzeltmelerinden sonraki CI sonucu PR'da.

Süreler önbelleksiz ilk koşu, araç zinciri kurulumu dahil.

## Denetimler gerçekten yakalıyor mu (negatif deneyler, geçici kopyada)

- Çekirdek bir pakete (`kod_bigfile`) `gpui = "=0.3.0"` eklendi. `check-no-gpui.sh` çıkış kodu 1 verdi:
  `gpui v0.3.0 └── kod_bigfile`.
- `gpui` yalnız bir `kod_editor` paketine eklendi. Lockfile'da gpui var ama çekirdek paketlerin 5'i de temiz,
  çıkış kodu 0 (UI katmanı engellenmiyor).
- (İnceleme sonrası) `kod_bigfile`'a `gpui` yalnız isteğe bağlı özellik arkasında eklendi
  (`optional = true`, `ui = ["dep:gpui"]`). Yeni betik çıkış kodu 1 verdi. İlk sürüm bunu kaçırıyordu.
- (İnceleme sonrası) `kod_rope`'a yalnız `gpui-macros` eklendi. `kod_rope`, `kod_text` ve `kod_select` FAIL verdi.
- `license = "GPL-3.0-only"` olan bir paket eklendi. `cargo deny check licenses` reddetti:
  `rejected: license is not explicitly allowed`.
- Dev bağımlılıkları (`proptest`, `env_logger`, `jiff`) da denetimin kapsamında: bu paketleri `bans.deny`'a
  koyunca üçü de yakalandı. Not: `cargo deny list` `deny.toml`'u okumuyor ve eksik liste gösteriyor;
  `cargo deny check` okuyor.

## Notlar

- v3'ün kendi lisansı sahibin henüz vermediği bir karar. Paketlerde şimdilik `license = "MIT"` yazıyor;
  karar gelince değişebilir.

- Vendored `Cargo.toml` dosyasında `resolver = "2"` var. Cargo bu yüzden zararsız bir uyarı basıyor. Dosyayı
  değiştirmemek için olduğu gibi bırakıldı.
- Çalışma alanının yerini koordinatör farklı isterse (örneğin kökte `crates/`) taşımak kolay. Ancak kök
  `Cargo.toml` şu an S1 maddesinin (gnqk3g) dalında.
