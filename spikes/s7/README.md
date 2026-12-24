# Deneme S7: CDP ile ajan tarayıcısı

Deneme S7 için **ayrı, geçici** Cargo çalışma alanı. Ürün kodu değildir; sonuç `../sf8c2j/RAPOR.md`'ye
geçer, kod atılabilir. Plan: `plan/05-agents-terminal-hub.md` §5.

`ajan_tarayici` paketi:

| Modül | Ne |
|---|---|
| `cdp` | `--remote-debugging-pipe` taşıması: fd 3/4, NUL ile ayrılmış JSON, düz oturumlar (`flatten`) |
| `browser` | Chrome/Edge/Chromium bulma, başsız başlatma, sohbet başına bellek içi bağlam, araçlar, ekran akışı |
| `outline` | `read_page` taslağı (erişilebilirlik ağacından), `click_element` için ref'ler |
| `bin/s7` | ölçümlü koşu: aç → oku → tıkla → oku, kareler ve `onizleme.html` |

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace          # tests/live.rs gerçek başsız Chrome ister; yoksa geçer ve not düşer
cargo deny check
cargo run --release --bin s7 -- https://example.com/ "learn more" /tmp/s7-example
```

Tarayıcı her zaman `--headless` ve geçici bir `--user-data-dir` ile başlar; ekranda pencere açılmaz, port
açılmaz. `FAUSTIAN_CHROME` başka bir Chromium'u seçer. Yalnız Unix (Windows notu raporda).
