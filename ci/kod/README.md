# Editör çekirdeği: `crates/kod_*`

Editör çekirdeği (rope, çapalar, çoklu imleç, fark, inceleme). Plan: `plan/04-editor-core-deep.md` §1.
Deneme S4 olarak `spikes/s4` altında ayrı bir çalışma alanında başladı; bbvswr ile kökteki çalışma alanına
taşındı (`crates/kod_*`, geçmiş `git mv` ile korundu). Bu dizin onun betiklerini tutar.

Kökteki çalışma alanının üyesidir: `Cargo.lock`, `rust-toolchain.toml` ve `deny.toml` köktekilerdir. Kod
paketlerinin lint'leri (s4'ün çalışma alanı lint'leri) her paketin kendi `Cargo.toml`'unda: kökte bir
`[workspace.lints]` öteki bütün paketlerden de onu almalarını isterdi. Komutları deponun kökünde çalıştırın.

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
| `kod_bench` | ölçüm takımı: plan/04 tur-1 §8 listesi, criterion duvar saati + valgrind komut sayımı, açılış belleği ve 2 GB arama sondaları (`ci/kod/instr-kit.sh`, `instr-compare.py` + `instr-compare-selftest.py`, `bench-table.py`, `search-2g.sh`) | ED-S4-11; bütçe sondaları (`examples/budgets.rs`: B4a, B5, B12, B20–B23'ün çekirdek payı) ve Ropey karşılaştırması (`examples/ropey_compare.rs`, Ropey yalnız dev-dependency) z68jk3 |

Yeni paket `crates/kod_<ad>/` altına açılır; kökün `members = ["crates/*"]`'ı onu kendiliğinden alır. Sum-tree'ye yalnız `kod_sum_tree` üzerinden erişilir.

## Kurallar ve denetimler

```sh
KOD="-p kod_bench -p kod_bigfile -p kod_diff -p kod_review -p kod_rope -p kod_select -p kod_sum_tree -p kod_syntax -p kod_text"
cargo build $KOD --all-targets
cargo fmt --all --check
cargo clippy $KOD --all-targets --all-features -- -D warnings
cargo test $KOD
cargo deny check                 # lisans, yasaklar, kaynaklar, güvenlik uyarıları (kökün deny.toml'u)
ci/kod/check-no-gpui.sh          # her çekirdek pakette `cargo tree -i gpui` boş
ci/kod/verify-vendor.sh          # içe alınan paket crates.io'dakiyle bayt bayt aynı
```

- **Lisans izin listesi** (`deny.toml`): MIT, Apache-2.0, BSD-2/3-Clause, ISC, Unicode-3.0,
  Unicode-DFS-2016, Zlib, CC0-1.0, Unlicense, MPL-2.0. §1'deki liste; MPL-2.0'ı sahip kararı 36 genel olarak
  serbest bıraktı. `cargo deny check` güvenlik uyarılarında ve yanked sürümlerde de CI'ı durdurur. Listede olmayan her lisans (GPL, AGPL, LGPL…) reddedilir. Zed'in GPL'li editör
  paketlerinden kod kopyalanmaz.
- **Çekirdekte GPUI yok:** `kod_display` ve `kod_editor` dışındaki her `kod_*` paketi için
  bağımlılık ağacında adı `gpui` ile başlayan hiçbir paket olmamalı (`gpui`, `gpui_platform`, `gpui-macros`…;
  tek istisna GPUI'siz `gpui_sum_tree`). `ci/kod/check-no-gpui.sh`: tüm özellikler, tüm hedefler, normal/build/dev kenarları.
- **Sabit araç zinciri:** `rust-toolchain.toml` → 1.100.1.
- Vendored paketin kendi `Cargo.toml`'undaki `resolver = "2"` için cargo bir uyarı basar
  ("resolver for the non root package will be ignored"). Dosyayı değiştirmediğimiz için zararsız ve beklenen.

`crates/kod_text/fuzz/` ve `crates/kod_select/fuzz/` ayrı çalışma alanlarıdır (ED-S4-10; nightly ve `cargo-fuzz`
ister, kökün üyesi değildir). Kendi `rust-toolchain.toml`'ları CI'ın kullandığı tarihli nightly'ye sabittir ve
kendi `deny.toml`'ları vardır: `cd crates/kod_text/fuzz && cargo fuzz run rope_edits -- -max_total_time=60`.
Corpus `crates/kod_text/fuzz/corpus/rope_edits/` altında depodadır ve
`cargo test -p kod_text --test fuzz_corpus` ile kararlı Rust'ta da koşar.

CI: `.github/workflows/s4-kod.yml` (Windows, Linux); geri alma testleri ve fuzz: `s4-kod-undo.yml`;
ölçüm takımı: `s4-bench.yml` (komut sayımı üç koşu, Linux; yayılım ≤ %1, taban çizgisiyle aynı senaryo kümesi ve +%5 kapısı, önce kapının öz-sınaması; duvar saati ve 2 GB arama yalnız `v3`e itişte ve elle, Linux ve Windows).
