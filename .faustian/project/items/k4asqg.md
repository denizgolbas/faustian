---
id: k4asqg
parent: zr32r3
order: "n"
title: "Tasarım: bütün ana ekran ve durumlar, sıfırdan"
status: todo
flags: [opus]
createdBy: agent
draft: true
created: 2026-12-23T21:54:02Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: L
---
Bir tasarım ajanı, bugünkü ekranlara bağlı kalmadan v3 editörünü baştan tasarlar: ilk açılış ve içe aktarma, Pano, Ajanlar (yan yana sohbetler, odak), yeni ajan, Kod (canlı ajan değişiklikleri, inceleme, fark), bekleyen izinler, Projeler, İşler, hesaplar, önizleme (tarayıcı, telefon), terminal, komut paleti, eşleştirme, ayarlar. Her ekranın boş, yükleniyor, hata ve çok veri durumları. Açık ve koyu; klavye öncelikli (her eylemin kısayolu, odak sırası); Türkçe ve İngilizce (uzun Türkçe metinler sığıyor); erişilebilirlik (kontrast, odak halkası, ekran okuyucu adları, büyük yazı).

Kaynak: plan/00-master-plan.md §10 Tasarım (Türkçesi: plan/00-ana-plan-tr.md §10). Olası girdi: design/ klasöründeki yarım kalmış taslak (≈22 ekran HTML'i, ekran görüntüleri, tokens.css, ui.css, README) — bitmiş iş değil, yalnız başlangıç malzemesi. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: retrocket (yedek: Altay Gmail). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Sonnet 5.5 (efor: medium), Altay Gmail hesabında; yazandan farklı model ve hesap.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı D-G: sahip tasarımı inceler ve onaylar (yz9pm4)
- Dalga: 6 (D)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Her ana ekran ve durumu açık ve koyu temada var
- [ ] Klavye haritası ve odak sırası yazılı
- [ ] Her ekran TR ve EN ile denendi
- [ ] Kontrast WCAG AA; her denetimin erişilebilir adı tanımlı
- [ ] design/ taslağından neyin alındığı, neyin atıldığı yazılı
