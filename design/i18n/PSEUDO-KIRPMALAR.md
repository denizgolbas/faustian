# Sözde dilde kırpılan metinler: sahibe giden tasarım notu

*v57vpn, UI-1.29. Kaynak: `node design/tools/check.mjs --lang pseudo` (`lang=pseudo`: İngilizce metin, aksanlı, harf sayısına göre %40 uzun). Sahip tasarımı onayladığı için (plan/13, Kapı D-G) bu ekranlar burada **değiştirilmedi**; TR ve EN çizimleri tabanla bayt bayt aynı kalmalıdır (`design/tools/same-as-base.mjs`). Aşağıdakiler sahibin kararına kalır: uzun bir dilde (ör. Almanca, Fince) bu metinler kesilir ya da kabın dışına taşar.*

Taşma miktarı en uzun örnekten; ölçüler bu makinenin yazı tipleriyle (yazı tipi değişince sayılar değişir). Tam satır listesi `design/i18n/pseudo-known.json` (ekran/durum|neden|metin).

| Öğe (sınıf) | Ne oluyor | Kaç ekran·durumda | En çok taşma | Örnek ekranlar |
|---|---|---|---|---|
| `ink-ember` | metin kabından taşıp kesiliyor (… yok) | 104 | 20 px | ajanlar, ayarlar, bekleyenler, bildirimler, eslestirme, fark … |
| `subs` | denetim kabının kenarını geçiyor | 86 | 28 px | ajanlar, ayarlar, bekleyenler, bildirimler, eslestirme, fark … |
| `ibtn sm` | denetim pencerenin dışına taşıyor | 6 | 28 px | kod |
| `ibtn sm` | denetim kabının kenarını geçiyor | 3 | 10 px | kod |
| `btn sm` | denetim pencerenin dışına taşıyor | 2 | 162 px | ice-aktarma |
| `(sınıfsız)` | metin kabından taşıp kesiliyor (… yok) | 1 | 44 px | ice-aktarma |
| `meta` | metin kabından taşıp kesiliyor (… yok) | 1 | 33 px | ajanlar |
| `tx-2` | denetimin yazısı tamamen kesildi | 1 | 0 px | yeni-ajan |
| `kau c4` | metin kabından taşıp kesiliyor (… yok) | 1 | 49 px | kod |
| `ell` | metin kabından taşıp kesiliyor (… yok) | 1 | 47 px | terminal |
| `dr-tab` | denetim kabının kenarını geçiyor | 1 | 57 px | terminal |
| `kau c2` | metin kabından taşıp kesiliyor (… yok) | 1 | 105 px | terminal |

**Ana bulgu:** ray satırı `.subs` ("2 alt ajan · 1 seni bekliyor") her ekranda var ve en kalabalık dilde kabın kenarını geçer; çözüm (satırı sarmak) 22 → 24 px yükseklik getirir ve ray altındaki her şeyi aşağı iter, bu yüzden sahibin onayı olmadan yapılmadı. Öteki bulgular ekran başına birkaç öğe (ibtn/btn sm eylem sıraları, imleç etiketleri, terminal sekmesi).
