# Denetim özeti (üretildi)

*`node design/tools/check.mjs` üretir; CI (`.github/workflows/design.yml`) her `design/**` değişikliğinde koşar.*

| Ölçü | Değer |
|---|---|
| Denetlenen sayfa (ekran × durum × tema × dil) | 443 |
| Etkileşimli öğe | 19340 |
| Adsız etkileşimli öğe | 0 |
| axe ihlali (WCAG 2.2 A/AA) | 0 |
| Kontrastı axe'in ölçemediği düğüm (incomplete) | 2628 |
| Bunlardan kendi ölçümümüzle ölçülen / AA altı | 2628 / 0 |
| Kırpılan metin | 0 |
| Belirteç çifti / başarısız | 861 / 0 |

## Ekran başına

| Ekran | Durum sayısı | Sayfa | Öğe | Adsız | axe | Kırpma |
|---|---|---|---|---|---|---|
| 01 İlk açılış | 5 | 21 | 223 | 0 | 0 | 0 |
| 02 İçe aktarma | 5 | 21 | 207 | 0 | 0 | 0 |
| 03 Pano | 6 | 25 | 1022 | 0 | 0 | 0 |
| 04 Ajanlar · yan yana | 8 | 33 | 1838 | 0 | 0 | 0 |
| 05 Odak · tek ajan | 7 | 29 | 1495 | 0 | 0 | 0 |
| 06 Yeni ajan | 5 | 21 | 324 | 0 | 0 | 0 |
| 07 Kod · canlı ajan değişiklikleri | 5 | 21 | 1210 | 0 | 0 | 0 |
| 08 İnceleme | 6 | 25 | 1369 | 0 | 0 | 0 |
| 09 Fark | 6 | 25 | 1022 | 0 | 0 | 0 |
| 10 Bekleyenler | 5 | 21 | 1056 | 0 | 0 | 0 |
| 11 Projeler | 5 | 21 | 1353 | 0 | 0 | 0 |
| 12 İşler | 5 | 21 | 1096 | 0 | 0 | 0 |
| 13 Hesaplar | 5 | 21 | 816 | 0 | 0 | 0 |
| 14 Önizleme · tarayıcı | 5 | 21 | 1077 | 0 | 0 | 0 |
| 15 Önizleme · telefon | 5 | 21 | 1052 | 0 | 0 | 0 |
| 16 Terminal | 6 | 25 | 1585 | 0 | 0 | 0 |
| 17 Komut paleti | 6 | 25 | 309 | 0 | 0 | 0 |
| 18 Eşleştirme | 5 | 21 | 963 | 0 | 0 | 0 |
| 19 Ayarlar | 6 | 25 | 1323 | 0 | 0 | 0 |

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

*Her ekranın normal durumu, koyu tema, TR; 38 sayfa. Bu iki kip kırmızı yapmaz; bulunanlar aşağıda.*

- ice-aktarma/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "⌃⌘I tuşuna taşı"
- ice-aktarma/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "⌥⌘N tuşuna taşı"
- ice-aktarma/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "⌃1 tuşuna taşı"
- kod/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "SorS"
- projeler/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "#212"
- projeler/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "#209"
- projeler/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "#198"
- projeler/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "#211"
- projeler/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "#204"
- eslestirme/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "Cep telefonu menüsü"
- eslestirme/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "Tablet menüsü"
- eslestirme/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "ofis-linux menüsü"
- eslestirme/scale=125: kırpma: denetim kabının sağ kenarını geçiyor: "ev-masaustu menüsü"
