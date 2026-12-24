---
id: eaaknp
parent: sks0er
order: ww
title: "Test T-1.7: görünüm anlık görüntüleri ve ada sayfaları"
status: todo
flags: [haiku]
blockedBy: [orm6oj]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T10:59:21Z
rev: 5
account: claude-altay-ea-claude
effort: medium
mode: auto
model: haiku
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: S
tool: claude
---
Var olan her yerel görünüm için çizilen karenin metin anlık görüntüsü (insta); ada sayfaları Playwright ile WebKit ve Chromium'da, postMessage köprüsünün taklidine karşı.

Kaynak: plan/00-master-plan.md §5 P1 madde 11 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: haiku` (Haiku 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Test · Uygulama ve simülatör testleri pencere … (orm6oj)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 13 (P1) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Her yerel görünümün metin anlık görüntüsü var
- [ ] Ada sayfaları iki motorda geçiyor
