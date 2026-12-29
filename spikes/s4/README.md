# Deneme S4: editör çekirdeği çalışma alanı

Deneme S4 (editör çekirdeği: rope, çapalar, çoklu imleç) için **ayrı, geçici** Cargo çalışma alanı.
Ürün kodu değildir; S4 bitince sonuç rapora geçer, kod atılabilir. Plan: `plan/04-editor-core-deep.md` §1.

Kökteki çalışma alanından ayrıdır (kendi `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `deny.toml`).
Komutları bu dizinde çalıştırın.

## Paketler

| Paket | Ne | Kim doldurur |
|---|---|---|
| `kod_sum_tree` | `gpui_sum_tree` 0.3.0'ın (Apache-2.0) değiştirilmeden içe alınmış hâli + ince yeniden dışa aktarım; `NOTICE` burada | ED-S4-01 (bu iş) |
| `kod_rope` | parçalı rope, `TextSummary`, dönüşümler | ED-S4-02 |
| `kod_text` | fragment ağacı, `Anchor`, yazarlı işlemler; transaction ve seçmeli geri alma; `apply_at` | ED-S4-04, ED-S4-05, ED-S4-06 |
| `kod_diff` | iki metnin belirlenimli satır farkı (`diff_texts`, imara-diff histogram) | ED-S4-06, ED-S4-12 |
| `kod_review` | inceleme defterini yeniden oynatma ve başsız hunk reddi (`replay` ikilisi) | ED-S4-12 |
| `kod_select` | çoklu imleç | ED-S4-07 |
| `kod_bigfile` | büyük dosya görüntüleyici çekirdeği (`pread`) | ED-S4-09 |
| `kod_bench` | ölçüm takımı: plan/04 tur-1 §8 listesi, criterion duvar saati + valgrind komut sayımı, açılış belleği ve 2 GB arama sondaları (`scripts/instr-kit.sh`, `instr-compare.py` + `instr-compare-selftest.py`, `bench-table.py`, `search-2g.sh`) | ED-S4-11; bütçe sondaları (`examples/budgets.rs`: B4a, B5, B12, B20–B23'ün çekirdek payı) ve Ropey karşılaştırması (`examples/ropey_compare.rs`, Ropey yalnız dev-dependency) z68jk3 |

`kod_rope`, `kod_text`, `kod_select`, `kod_bigfile` şimdilik boş kabuk. Yeni paket `crates/kod_<ad>/` altına
açılır; `members = ["crates/*"]` onu kendiliğinden alır. Sum-tree'ye yalnız `kod_sum_tree` üzerinden erişilir.

## Kurallar ve denetimler

```sh
cargo build --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo deny check                 # lisans, yasaklar, kaynaklar, güvenlik uyarıları
scripts/check-no-gpui.sh         # her çekirdek pakette `cargo tree -i gpui` boş
scripts/verify-vendor.sh         # içe alınan paket crates.io'dakiyle bayt bayt aynı
```

- **Lisans izin listesi** (`deny.toml`): MIT, Apache-2.0, BSD-2/3-Clause, ISC, Unicode-3.0,
  Unicode-DFS-2016, Zlib, CC0-1.0, Unlicense, MPL-2.0. §1'deki liste; MPL-2.0'ı sahip kararı 36 genel olarak
  serbest bıraktı. `cargo deny check` güvenlik uyarılarında ve yanked sürümlerde de CI'ı durdurur. Listede olmayan her lisans (GPL, AGPL, LGPL…) reddedilir. Zed'in GPL'li editör
  paketlerinden kod kopyalanmaz.
- **Çekirdekte GPUI yok:** `kod_display` ve `kod_editor` dışındaki her `kod_*` paketi için
  bağımlılık ağacında adı `gpui` ile başlayan hiçbir paket olmamalı (`gpui`, `gpui_platform`, `gpui-macros`…;
  tek istisna GPUI'siz `gpui_sum_tree`). `scripts/check-no-gpui.sh`: tüm özellikler, tüm hedefler, normal/build/dev kenarları.
- **Sabit araç zinciri:** `rust-toolchain.toml` → 1.100.1.
- Vendored paketin kendi `Cargo.toml`'undaki `resolver = "2"` için cargo bir uyarı basar
  ("resolver for the non root package will be ignored"). Dosyayı değiştirmediğimiz için zararsız ve beklenen.

`fuzz/` ayrı bir çalışma alanıdır (ED-S4-10; nightly ve `cargo-fuzz` ister, `crates/*` üyesi değildir). Kendi
`rust-toolchain.toml`'u CI'ın kullandığı tarihli nightly'ye sabittir ve kendi `deny.toml`'u vardır:
`cd fuzz && cargo fuzz run rope_edits -- -max_total_time=60` (bu dizinden `cargo +nightly fuzz run …` de olur). Corpus `fuzz/corpus/rope_edits/` altında depodadır ve
`cargo test -p kod_text --test fuzz_corpus` ile kararlı Rust'ta da koşar.

CI: `.github/workflows/s4-kod.yml` (macOS, Windows, Linux); geri alma testleri ve fuzz: `s4-kod-undo.yml`;
ölçüm takımı: `s4-bench.yml` (komut sayımı üç koşu, Linux; yayılım ≤ %1, taban çizgisiyle aynı senaryo kümesi ve +%5 kapısı, önce kapının öz-sınaması; duvar saati ve 2 GB arama yalnız `v3`e itişte ve elle, Linux ve Windows).
