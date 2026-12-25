# Denetim özeti (üretildi)

*`node design/tools/check.mjs` üretir; CI (`.github/workflows/design.yml`) her `design/**` değişikliğinde koşar. Denetimin kendisi `selftest.mjs` ile sınanır (bilinen bozukluklar kırmızı vermeli).*

| Ölçü | Değer |
|---|---|
| Denetlenen sayfa (ekran × durum × tema × dil) | 501 |
| Etkileşimli öğe / adsız | 21442 / 0 |
| axe ihlali (WCAG 2.2 A/AA) | 0 |
| Çizilmiş kontrastı ölçülen yazı / AA altı | 61366 / 0 |
| En düşük oran (normal yazı eşiğine göre) | 4.55 |
| Ölçülmeyen yazı (neden) | ekran okuyucuya özel 10557, etkin olmayan (inert, devre dışı) 13528, resmin parçası 843, salt emoji 0, görünmez 11660, açık menünün altında kalan 122 |
| Odak halkası denetlenen / başarısız | 1601 / 0 |
| Klavye yapısı bulgusu | 0 |
| Kırpma ve taşma | 0 |
| Belirteç çifti / başarısız | 861 / 0 |

## Ekran başına

| Ekran | Durum | Sayfa | Öğe | Adsız | axe | Yazı | AA altı | En düşük | Kırpma | Klavye |
|---|---|---|---|---|---|---|---|---|---|---|
| 01 İlk açılış | 5 | 21 | 223 | 0 | 0 | 1205 | 0 | 5.85 | 0 | 0 |
| 02 İçe aktarma | 5 | 21 | 207 | 0 | 0 | 1650 | 0 | 5.76 | 0 | 0 |
| 03 Pano | 6 | 25 | 1022 | 0 | 0 | 3222 | 0 | 4.79 | 0 | 0 |
| 04 Ajanlar · yan yana | 8 | 34 | 1896 | 0 | 0 | 5368 | 0 | 4.58 | 0 | 0 |
| 05 Odak · tek ajan | 7 | 29 | 1495 | 0 | 0 | 3625 | 0 | 4.79 | 0 | 0 |
| 06 Yeni ajan | 5 | 21 | 324 | 0 | 0 | 953 | 0 | 4.73 | 0 | 0 |
| 07 Kod · canlı ajan değişiklikleri | 5 | 21 | 1210 | 0 | 0 | 4367 | 0 | 4.79 | 0 | 0 |
| 08 İnceleme | 6 | 25 | 1369 | 0 | 0 | 4887 | 0 | 4.79 | 0 | 0 |
| 09 Fark | 6 | 25 | 1022 | 0 | 0 | 4558 | 0 | 4.55 | 0 | 0 |
| 10 Bekleyenler | 5 | 21 | 1056 | 0 | 0 | 2703 | 0 | 4.66 | 0 | 0 |
| 11 Projeler | 5 | 21 | 1353 | 0 | 0 | 3057 | 0 | 4.79 | 0 | 0 |
| 12 İşler | 5 | 21 | 1096 | 0 | 0 | 2415 | 0 | 4.79 | 0 | 0 |
| 13 Hesaplar | 5 | 21 | 648 | 0 | 0 | 2086 | 0 | 4.79 | 0 | 0 |
| 14 Önizleme · tarayıcı | 5 | 21 | 1077 | 0 | 0 | 1981 | 0 | 4.79 | 0 | 0 |
| 15 Önizleme · telefon | 5 | 21 | 1052 | 0 | 0 | 1972 | 0 | 4.79 | 0 | 0 |
| 16 Terminal | 6 | 25 | 1585 | 0 | 0 | 5390 | 0 | 4.74 | 0 | 0 |
| 17 Komut paleti | 6 | 25 | 317 | 0 | 0 | 1378 | 0 | 5.03 | 0 | 0 |
| 18 Eşleştirme | 5 | 21 | 963 | 0 | 0 | 2379 | 0 | 4.79 | 0 | 0 |
| 19 Ayarlar | 13 | 53 | 2935 | 0 | 0 | 6484 | 0 | 4.79 | 0 | 0 |
| 20 Bildirimler | 7 | 29 | 592 | 0 | 0 | 1686 | 0 | 4.79 | 0 | 0 |

## En düşük belirteç kontrastları

| Tema | Tür | Ön | Zemin | Oran | En az |
|---|---|---|---|---|---|
| light | tint | a6 | a6@0.16/bg-1 | 4.51 | 4.5 |
| light | tint | a8 | a8@0.16/bg-1 | 4.52 | 4.5 |
| light | tint | a4 | a4@0.16/bg-1 | 4.52 | 4.5 |
| light | code-on-diff | syn-com | diff-del-strong/bg-1 | 4.53 | 4.5 |
| dark | code-on-diff | syn-com | diff-add-strong/bg-2 | 4.53 | 4.5 |
| dark-warm | code-on-diff | syn-com | diff-add-strong/bg-2 | 4.53 | 4.5 |
| light | tint | a1 | a1@0.16/bg-1 | 4.54 | 4.5 |
| dark-warm | text | tx-3 | bg-sel | 4.55 | 4.5 |
| light | code-on-diff | syn-num | diff-del-strong/bg-1 | 4.55 | 4.5 |
| dark | code-on-diff | syn-punc | diff-add-strong/bg-2 | 4.55 | 4.5 |
| dark-warm | code-on-diff | syn-punc | diff-add-strong/bg-2 | 4.55 | 4.5 |
| dark | text | tx-3 | bg-sel | 4.55 | 4.5 |

## Bilgi: büyük yazı (%125) ve sıkı yoğunluk

*Her ekranın normal durumu, koyu tema, TR; 40 sayfa. Bu iki kip kırmızı yapmaz; bulunanlar aşağıda.*

- ice-aktarma/scale=125: kırpma: denetim pencerenin dışına taşıyor: "⌃⌘I tuşuna taşı" (btn sm)
- ice-aktarma/scale=125: kırpma: denetim pencerenin dışına taşıyor: "⌥⌘N tuşuna taşı" (btn sm)
- ice-aktarma/scale=125: kırpma: denetim pencerenin dışına taşıyor: "⌃1 tuşuna taşı" (btn sm)
- kod/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "Test onarımı" (kau c2)
- kod/scale=125: kırpma: denetim kabının kenarını geçiyor: "SorS" (btn ghost sm)
- projeler/scale=125: kırpma: denetimin yazısı tamamen kesildi: "Sepet toplamı tek yuvarlama" (ell )
- projeler/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "#212" (t-meta ink-info row)
- projeler/scale=125: kırpma: denetimin yazısı tamamen kesildi: "Ödeme testi ara sıra düşüyor" (ell )
- projeler/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "#209" (t-meta ink-info row)
- projeler/scale=125: kırpma: denetimin yazısı tamamen kesildi: "İndirim kodu olayları" (ell )
- projeler/scale=125: kırpma: denetimin yazısı tamamen kesildi: "Fatura PDF'inde kuruş sapması" (ell )
- projeler/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "#198" (t-meta ink-info row)
- projeler/scale=125: kırpma: denetimin yazısı tamamen kesildi: "Ödeme formu etiketleri" (ell )
- projeler/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "#211" (t-meta ink-info row)
- projeler/scale=125: kırpma: denetimin yazısı tamamen kesildi: "Odak sırası denetimi CI'da" (ell )
- projeler/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "#204" (t-meta ink-info row)
- projeler/scale=125: kırpma: denetimin yazısı tamamen kesildi: "Yüksek kontrast teması" (ell strike)
- projeler/scale=125: kırpma: denetimin yazısı tamamen kesildi: "Bağımlılıkları yükselt" (ell )
- projeler/scale=125: kırpma: denetimin yazısı tamamen kesildi: "Sürüm notları" (ell )
- projeler/scale=125: kırpma: denetim kabının kenarını geçiyor: "#212" (t-meta ink-info row)
- projeler/scale=125: kırpma: denetim kabının kenarını geçiyor: "#209" (t-meta ink-info row)
- projeler/scale=125: kırpma: denetim kabının kenarını geçiyor: "#198" (t-meta ink-info row)
- projeler/scale=125: kırpma: denetim kabının kenarını geçiyor: "#211" (t-meta ink-info row)
- projeler/scale=125: kırpma: denetim kabının kenarını geçiyor: "#204" (t-meta ink-info row)
- onizleme-tarayici/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "JPEG kareler · 15 fps · yalnız izlersin, tıklamaların ajana " ()
- onizleme-telefon/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "%62" (t-meta)
- onizleme-telefon/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "%18" (t-meta)
- onizleme-telefon/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "%40" (t-meta)
- eslestirme/scale=125: kırpma: metin kabından taşıp kesiliyor (… yok): "3 sa önce" (t-meta tx-2 nowrap)
- eslestirme/scale=125: kırpma: denetim pencerenin dışına taşıyor: "Cep telefonu menüsü" (ibtn sm)
- eslestirme/scale=125: kırpma: denetim pencerenin dışına taşıyor: "Tablet menüsü" (ibtn sm)
- eslestirme/scale=125: kırpma: denetim pencerenin dışına taşıyor: "ofis-linux menüsü" (ibtn sm)
- eslestirme/scale=125: kırpma: denetim pencerenin dışına taşıyor: "ev-masaustu menüsü" (ibtn sm)
