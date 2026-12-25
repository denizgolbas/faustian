# Sahibin seçeceği iki konu

*k4asqg. Taste kararı sahibindir (Kapı D-G). Her konuda en çok iki çalışılmış seçenek yan yana; önerim tek satırda. Seçilmeyen seçenek silinir; ikisi de denetimden geçiyor.*

## 1. Pano: dikkat akışı (A) mı, genel bakış ızgarası (B) mı?

![Pano A ve B, koyu](shots/varyant/pano-a-b.webp)

Açık tema, İngilizce: [shots/varyant/pano-a-b-acik.webp](shots/varyant/pano-a-b-acik.webp). Canlı: `view.html?screen=pano` (A) ve `view.html?screen=pano&state=varyant-b` (B).

| | A · Dikkat akışı (solda) | B · Genel bakış ızgarası (sağda) |
|---|---|---|
| Düzen | Tek sütun, önem sırasıyla: seni bekleyen → sen yokken değişenler → çalışıyor → hesaplar ve son 24 saat uzaktan | Üstte 4 sayı kutusu; altında 6 eşit kart (bekleyen, çalışıyor, değişenler, hesaplar, projeler, son 24 saat) |
| Karar | Y / N satırın üstünde; en acil olanın yeri belli | Aynı satırlar, ama kartlar eşit ağırlıkta |
| Çok veri | Uzar, kaydırılır | Kartlar kendi içinde kesilir, "hepsi" bağlantısı |

**Öneri: A**, çünkü Pano'nun işi "şimdi neye karar vermeliyim" sorusu; A bunu ilk satıra koyuyor, B aynı şeyi altı eşit karta dağıtıyor.

## 2. Koyu tema yüzey rengi: nötr grafit (A) mı, sıcak grafit (B) mı?

![Renk A ve B: Ajanlar](shots/varyant/renk-ajanlar.webp)

Kod ve Pano: [renk-kod.webp](shots/varyant/renk-kod.webp) · [renk-pano.webp](shots/varyant/renk-pano.webp). Canlı: herhangi bir ekranda `&theme=dark-warm`.

| | A · Nötr grafit (solda, şimdiki) | B · Sıcak grafit (sağda) |
|---|---|---|
| Yüzeyler | `#0b0b0d` … `#27272d`, renk sapması yok | `#0e0c0b` … `#2b2723`, hafif kahve |
| Etkisi | Ajan renkleri ve kor en net ayrışır; kod renkleri editörlerdeki gibi | Kor (marka) ile aynı sıcaklıkta; daha "yumuşak", uzun oturumda göz yorgunluğu daha az hissedilebilir; sözdizimi renkleri biraz sıcak görünür |
| Değişen belirteçler | — | yalnız `bg-*`, `line-*`, `tx-*` (`tokens.json` → `color.dark-warm`, `$extends: dark`) |
| Kontrast | Bütün çiftler AA | Bütün çiftler AA (aynı denetim) |

**Öneri: A**, çünkü sekiz ajan rengi ve kor tek anlamlı renkler; nötr zemin onları en net ayırıyor ve açık tema zaten sıcak nötr.
