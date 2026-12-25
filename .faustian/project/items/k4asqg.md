---
id: k4asqg
parent: zr32r3
order: "n"
title: "Tasarım: bütün ana ekran ve durumlar, sıfırdan"
status: toReview
flags: [opus]
createdBy: agent
created: 2026-12-23T21:54:02Z
updated: 2026-12-25T03:55:00Z
rev: 10
account: claude-ravenbord
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: L
tool: claude
owner: agent Uşak 66
pr: https://github.com/denizgolbas/faustian/pull/153
---
Bir tasarım ajanı, bugünkü ekranlara bağlı kalmadan v3 editörünü baştan tasarlar: ilk açılış ve içe aktarma, Pano, Ajanlar (yan yana sohbetler, odak), yeni ajan, Kod (canlı ajan değişiklikleri, inceleme, fark), bekleyen izinler, Projeler, İşler, hesaplar, önizleme (tarayıcı, telefon), terminal, komut paleti, eşleştirme, ayarlar. Her ekranın boş, yükleniyor, hata ve çok veri durumları. Açık ve koyu; klavye öncelikli (her eylemin kısayolu, odak sırası); Türkçe ve İngilizce (uzun Türkçe metinler sığıyor); erişilebilirlik (kontrast, odak halkası, ekran okuyucu adları, büyük yazı).

Kaynak: plan/00-master-plan.md §10 Tasarım (Türkçesi: plan/00-ana-plan-tr.md §10). Olası girdi: design/ klasöründeki yarım kalmış taslak (≈22 ekran HTML'i, ekran görüntüleri, tokens.css, ui.css, README) — bitmiş iş değil, yalnız başlangıç malzemesi. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenbord` (ravenbord). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımsız
- Bunu bekleyenler: Kapı D-G: sahip tasarımı inceler ve onaylar (yz9pm4)
- Dalga: 11 (D) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] Her ana ekran ve durumu açık ve koyu temada var
- [x] Klavye haritası ve odak sırası yazılı
- [x] Her ekran TR ve EN ile denendi
- [x] Kontrast WCAG AA; her denetimin erişilebilir adı tanımlı
- [x] design/ taslağından neyin alındığı, neyin atıldığı yazılı
