# Sözde dilde kırpılan metinler: sahibe giden tasarım notu

*v57vpn, UI-1.29. Kaynak: `node design/tools/check.mjs --lang pseudo` (`lang=pseudo`: İngilizce metin, aksanlı, harf sayısına göre %40 uzun; pakete konan Noto Sans ile, böylece sayılar işletim sistemine bağlı değil). Sahip tasarımı onayladığı için (plan/13, Kapı D-G) hiçbir ekran, hiçbir ayarda (varsayılan, %125 büyük yazı, sıkı yoğunluk, ray sağda) **değiştirilmedi**; TR ve EN çizimleri tabanla bayt bayt aynı kalır (`design/tools/same-as-base.mjs`). Aşağıdakiler sahibin kararına kalır: uzun bir dilde (ör. Almanca, Fince) bu metinler kesilir ya da kabın dışına taşar.*

Toplam 240 kırpma (ekran·durum başına). Tam satır listesi `design/i18n/pseudo-known.json` (ekran/durum|neden|metin).

| Öğe (sınıf) | Ne oluyor | Kaç ekran·durumda | En çok taşma | Örnek ekranlar |
|---|---|---|---|---|
| `ink-ember` | metin kabından taşıp kesiliyor (… yok) | 104 | 11 px | ajanlar, ayarlar, bekleyenler, bildirimler, eslestirme, fark … |
| `subs` | denetim kabının kenarını geçiyor | 86 | 19 px | ajanlar, ayarlar, bekleyenler, bildirimler, eslestirme, fark … |
| `(sınıfsız)` | metin kabından taşıp kesiliyor (… yok) | 7 | 62 px | hesaplar, ice-aktarma, isler, onizleme-tarayici, onizleme-telefon |
| `htab` | metin kabından taşıp kesiliyor (… yok) | 7 | 24 px | odak |
| `htab` | denetim kabının kenarını geçiyor | 7 | 33 px | odak |
| `htab` | denetim pencerenin dışına taşıyor | 7 | 33 px | odak |
| `btn ghost sm` | denetim kabının kenarını geçiyor | 4 | 64 px | ajanlar, isler, onizleme-telefon, terminal |
| `nowrap` | metin kabından taşıp kesiliyor (… yok) | 4 | 40 px | projeler |
| `ibtn sm` | denetim pencerenin dışına taşıyor | 3 | 18 px | kod |
| `btn sm` | denetim pencerenin dışına taşıyor | 2 | 132 px | ice-aktarma |
| `btn ghost sm` | denetim pencerenin dışına taşıyor | 2 | 54 px | isler, onizleme-telefon |
| `ibtn sm` | denetim kabının kenarını geçiyor | 1 | 9 px | ajanlar |
| `meta` | metin kabından taşıp kesiliyor (… yok) | 1 | 10 px | ajanlar |
| `tx-2` | denetimin yazısı tamamen kesildi | 1 | 0 px | yeni-ajan |
| `kau c4` | metin kabından taşıp kesiliyor (… yok) | 1 | 29 px | kod |
| `ell` | metin kabından taşıp kesiliyor (… yok) | 1 | 6 px | terminal |
| `dr-tab` | denetim kabının kenarını geçiyor | 1 | 16 px | terminal |
| `kau c2` | metin kabından taşıp kesiliyor (… yok) | 1 | 88 px | terminal |

## Önerilen düzeltme, sahip kararı bekliyor

Aşağıdaki kurallar yazıldı, denendi ve **geri alındı**: yalnız metin taştığında devreye girmeleri yetmedi, %125 büyük yazıda TR çizimini de değiştiriyorlar (inceleme, tur 2: hesaplar/cok, projeler/normal ve hata, önizleme-tarayıcı/cok ve normal). Sahip onaylarsa uygulanır ve `same-as-base-allow.json`'a onaylı sayfalar yazılır.

| Kural | Giderdiği kırpma | TR/EN etkisi |
|---|---|---|
| `.subs`: `height:22px` → `min-height:24px`, `white-space:nowrap` kalkar (ray satırı "2 alt ajan · 1 seni bekliyor") | `subs`, `ink-ember` (her ekran) | varsayılanda her ekranda ray satırı 22 → 24 px, altındaki her şey 2 px iner |
| `.pane-head`: `height` → `min-height`, `flex-wrap:wrap`, `nowrap` kalkar | bölme başlığı eylemleri | Ajanlar ekranında düz koyu TR'de başlık iki satıra kırılır |
| `.tbl td .st`: `white-space:normal; height:auto; min-height:20px` | tablodaki durum hapları (işler, hesaplar) | %125'te hesaplar durum hapları 2–4 satır olur |
| `.htabs`: `flex-wrap:wrap` | odak ekranı alt sekmeleri (`htab`) | yalnız taşma olursa |
| `.pj-sub`: `flex-wrap:wrap; gap:2px 6px`, "bağımlı" `span.nowrap`'tan `nowrap` kalkar | projeler alt satırı | %125'te projeler satırları değişir |
| `.frame-foot`: `white-space:nowrap` kalkar | önizleme-tarayıcı alt satırı | %125'te iki ekran değişir |
| Eylem satırlarına `flex-wrap:wrap` (ajanlar kart satırı, işler hata kutusu, önizleme-telefon hata kutusu) | `btn sm` / `btn ghost sm` taşmaları | yalnız taşma olursa |
| ice-aktarma tablosu: `th, td { white-space: normal }`, tablo içi düğmede `height:auto` | `btn sm` (162 px), kapsayıcı kırpmaları | varsayılanda ice-aktarma ekranı değişir |
