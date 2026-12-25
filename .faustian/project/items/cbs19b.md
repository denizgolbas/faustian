---
id: cbs19b
parent: zr32r3
order: "y"
title: Kapalı beta için prototip ekran görüntüleri
status: accepted
flags: [haiku]
blockedBy: [yz9pm4]
createdBy: agent
pr: https://github.com/denizgolbas/faustian/pull/168
created: 2026-12-23T21:54:02Z
updated: 2026-12-25T17:19:18Z
rev: 7
account: claude-altay-ea-claude
effort: medium
mode: auto
model: haiku
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: S
tool: claude
---
Onaylanan tasarımdan kapalı beta davetleri, Store "Faustian Preview" listesi ve tanıtım için ekran görüntüleri (açık/koyu, TR/EN, üç işletim sistemi pencere çerçevesiyle). P2'de gerçek uygulamadan alınan görüntülerle değiştirilir.

Kaynak: plan/00-master-plan.md §10 Tasarım (Türkçesi: plan/00-ana-plan-tr.md §10). Olası girdi: design/ klasöründeki yarım kalmış taslak (≈22 ekran HTML'i, ekran görüntüleri, tokens.css, ui.css, README) — bitmiş iş değil, yalnız başlangıç malzemesi. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: haiku` (Haiku 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Kapı D-G: sahip tasarımı inceler ve onaylar (yz9pm4)
- Bunu bekleyenler: Kapalı beta dağıtımı (9x20pc)
- Dalga: 13 (D) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] Görüntü seti açık/koyu ve TR/EN
- [x] Görüntüler design/screenshots/ altında, her biri ≥ 2560 px genişlikte, adları ekran listesiyle eşleşiyor
