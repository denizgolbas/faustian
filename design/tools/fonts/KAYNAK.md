# Windows ve Linux çerçevelerinin yazı tipleri (cbs19b)

Windows ve Linux çerçeveli beta görüntüleri macOS'ta çizilir; macOS'un yazı tipi (SF) bu çerçevelerde görünmesin diye ikisi de serbest lisanslı birer yedekle çizilir.

| Dosya | Yazı tipi | Lisans |
|---|---|---|
| `NotoSans-VF.woff` | Noto Sans (değişken, ağırlık ekseni) | SIL Open Font License 1.1 |
| `NotoSansMono-VF.woff` | Noto Sans Mono (değişken, ağırlık ekseni) | SIL Open Font License 1.1 |
| `NotoSansMath-arrows.woff` | Noto Sans Math, yalnız altı ok glifi | SIL Open Font License 1.1 |
| `OFL-NotoSans.txt`, `OFL-NotoSansMath.txt` | lisans metinleri (Noto Project Authors) | |

- Kaynak: `github.com/google/fonts` › `ofl/notosans/NotoSans[wdth,wght].ttf` ve `ofl/notosansmono/NotoSansMono[wdth,wght].ttf`.
- Değişiklik: genişlik ekseni 100'e sabitlendi; yalnız Latin ve Latin-ek (Türkçe dahil), noktalama, ₺ ve € bırakıldı (oklar ve ↵ Noto Sans'ta yok: aşağıda ayrı dosya); WOFF (zlib). OFL, değiştirilmiş sürümün aynı lisansla dağıtılmasına izin verir; yazı tipi tek başına satılmaz.
- Üretim (fontTools): `instancer.instantiateVariableFont(font, {'wdth': 100})`, kaydet, yeniden aç, `subset` (`flavor=woff`, `layout_features=kern liga calt ccmp locl mark mkmk tnum lnum case`).

## Oklar, ↳ ve ↵ (Noto Sans Math, alt küme)

Noto Sans'ın alt kümesinde ↑ ↓ → ← ↳ ve ↵ (U+2190–2193, U+21B3, U+21B5) yoktu; Chromium bunları macOS'un Lucida Grande'sine düşürüyordu. Bu altı karakter `NotoSansMath-arrows.woff` dosyasından gelir. ↳ (sohbet başlığının "↳ X başlattı" çipi) s928ih'te eklendi; öteki beş glif önceki dosyadakiyle birebir aynı (çizgi noktaları ve genişlikleri karşılaştırıldı).

- Kaynak: `github.com/google/fonts` › `ofl/notosansmath/NotoSansMath-Regular.ttf` (Noto Sans Math, SIL OFL 1.1, lisans metni `OFL-NotoSansMath.txt`; telif: Noto Project Authors, notofonts/math). Altı glife kırpıldı (4 KB); tek ağırlıktır, `@font-face` ağırlık aralığı 100–900 verildiği için kalın metinde yapay kalınlaştırma olmaz.
- Üretim (fontTools): `subset.Subsetter(Options(flavor='woff', layout_features=[])).populate(unicodes=[0x2190,0x2191,0x2192,0x2193,0x21B3,0x21B5])`.
- Yığın: `--font-ui: "Noto Sans", "Noto Sans Math", sans-serif`; `--font-mono: "Noto Sans Mono", "Noto Sans Math", monospace`.
- Denetim: `frame.mjs` Windows/Linux sayfasında yazı çizen her öğe için CDP `CSS.getPlatformFontsForNode` sorar; `Noto Sans`, `Noto Sans Mono`, `Noto Sans Math` dışında bir aile glif çizdiyse görüntü üretilmez (hata). `selftest` bunun için ekili bir hata kullanır.
