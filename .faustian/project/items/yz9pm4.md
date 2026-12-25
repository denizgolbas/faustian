---
id: yz9pm4
parent: zr32r3
order: w
title: "Kapı D-G: sahip tasarımı inceler ve onaylar"
status: accepted
flags: [opus]
blockedBy: [k4asqg, 0mf43w]
createdBy: agent
created: 2026-12-23T21:54:02Z
updated: 2026-12-25T11:48:21Z
rev: 6
account: claude-altay-ea-claude
effort: medium
mode: plan
model: opus
size: S
tool: claude
---
Arayüz yapımı başlamadan önce sahibin imzası. "Hayır" ise tasarım ajanı sahibin notlarıyla yeni bir tur yapar. Onaydan sonra tasarım değişikliği yine sahibin onayıyla olur.

Kaynak: plan/00-master-plan.md §10 Tasarım (Türkçesi: plan/00-ana-plan-tr.md §10). Olası girdi: design/ klasöründeki yarım kalmış taslak (≈22 ekran HTML'i, ekran görüntüleri, tokens.css, ui.css, README) — bitmiş iş değil, yalnız başlangıç malzemesi. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: medium` · `mode: plan`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: sahip (karar maddesi; ajan yalnız karar özetini hazırlar).
- Kip notu: plan: yalnız okur ve rapor yazar, dosya değiştirmez.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Tasarım: bütün ana ekran ve durumlar, sıfırdan (k4asqg); Tasarım sistemi: belirteçler (tokens) ve bileş… (0mf43w)
- Bunu bekleyenler: Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölm… (9k7wqw); Kapalı beta için prototip ekran görüntüleri (cbs19b); Komut paleti ve bildirim/onay/seçici bileşenleri (gymy0f); Belirteç hattı, zorunlu a11y/test_id'li bileşe… (v57vpn); Uygulama, pencere, Workspace varlıkları; state… (ydm9g7); Kabuk adası: sayfaların taşınması ve yeni tasa… (6ywhky)
- Dalga: 12 (D) · süre: ~0,2 kişi-hafta (insan ölçeği) · **ajan ~2 saat** (aralık 2–2 sa; plan/15 Tur 3b)
- Kapı: ajan kanıt raporunu hazırlar; geç / geçme kararı yalnız sahibindir.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] Sahip bütün ekranları ve tasarım sistemini gözden geçirdi
- [x] Sahibin inceleme notlarının hepsi kapalı (design/notes.md'de açık madde 0) — sahip not vermedi, dosya açılmadı
- [x] Sahibin yazılı onayı var — plan/13 "tasarım kapısı D-G geçti"
