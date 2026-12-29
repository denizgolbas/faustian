# Deneme S10: simülatör kareleri GPU dokusu olarak

[`plan/p0/s10-simulator-dokusu.md`](../../plan/p0/s10-simulator-dokusu.md) raporunun sayılarını üreten deneme kodu.
Ürün kodu değil ve CI'da çalışmıyor. Kökteki çalışma alanından ayrı: kendi `Cargo.toml`, `Cargo.lock`,
`rust-toolchain.toml` ve `deny.toml` dosyası var. Yalnız macOS'ta çalışır, çünkü GPUI'nin Metal ekran dışı çizicisini kullanıyor.

| ne | yaptığı |
|---|---|
| `crates/sim_kare`, `s10-gpui` | 15 fps JPEG akışını GPUI resmi olarak çiziyor (`gpui =0.3.0`, `bench-support`); ekrana pencere çıkmıyor |
| `crates/sim_kare`, `kareler` | `sim-ekran.png`'den iki tarafın oynattığı 150 kareyi üretiyor (603×1311, kalite 60; her kare 12 px kaymış) |
| `v2/hub.js`, `v2/exthost.js`, `v2/page.html` | v2'nin önizleme zinciri: hub'ın `devFrame` satırı, extension host'un data URL'si, headless Chrome'da önizleme kartı |
| `sim-ekran.png` | karelerin üretildiği simülatör ekran görüntüsü (boş ana ekran) |

Ölçer (`olc.py`), sıra betiği (`kos.sh`) ve ham sayılar raporun yanında, `plan/p0/s10/` altında.

## Tekrarlamak

```sh
cd spikes/s10
cargo build --release --bins
target/release/kareler sim-ekran.png /tmp/s10-kareler
S10="$PWD" KARELER=/tmp/s10-kareler ../../plan/p0/s10/kos.sh /tmp/s10-olcum 5 60
```

- v2 tarafı Chrome'u `FAUSTIAN_CHROME` ile ya da `/Applications/Google Chrome.app` yolundan bulur. Chrome profili geçici bir klasörde açılır.
- `kos.sh`'in yazdığı `on-uygulama.log` makinedeki öteki uygulamaların adlarını içerir. Depoya konmaz.

## Denetimler

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo deny --locked check licenses bans sources advisories
```
