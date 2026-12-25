# Windows ve Linux çerçevelerinin yazı tipleri (cbs19b)

Windows ve Linux çerçeveli beta görüntüleri macOS'ta çizilir; macOS'un yazı tipi (SF) bu çerçevelerde görünmesin diye ikisi de serbest lisanslı birer yedekle çizilir.

| Dosya | Yazı tipi | Lisans |
|---|---|---|
| `NotoSans-VF.woff` | Noto Sans (değişken, ağırlık ekseni) | SIL Open Font License 1.1 |
| `NotoSansMono-VF.woff` | Noto Sans Mono (değişken, ağırlık ekseni) | SIL Open Font License 1.1 |
| `OFL.txt` | lisans metni (Noto Project Authors) | |

- Kaynak: `github.com/google/fonts` › `ofl/notosans/NotoSans[wdth,wght].ttf` ve `ofl/notosansmono/NotoSansMono[wdth,wght].ttf`.
- Değişiklik: genişlik ekseni 100'e sabitlendi; yalnız Latin ve Latin-ek (Türkçe dahil), noktalama, ₺ ve € ile gösterimde geçen oklar ve tuş simgeleri bırakıldı; WOFF (zlib). OFL, değiştirilmiş sürümün aynı lisansla dağıtılmasına izin verir; yazı tipi tek başına satılmaz.
- Üretim (fontTools): `instancer.instantiateVariableFont(font, {'wdth': 100})`, kaydet, yeniden aç, `subset` (`flavor=woff`, `layout_features=kern liga calt ccmp locl mark mkmk tnum lnum case`).
