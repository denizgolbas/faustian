---
id: rmt1nm
parent: sks0er
order: w
title: "Test T-1.1 + T-1.2: CI şeritleri ve ajanların test kuralları"
status: todo
flags: [sonnet]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: M
---
PR hızlı (≤ 8 dk), PR tam (≤ 25 dk), gece (≤ 3 sa) şeritleri. İlk ürün commit'inden: ajan test kuralları, sabit bekleme (sleep) yasağı lint'i, "testsiz birleştirme yok" denetimi, karantina dosyası ve kararsız test raporu.

Kaynak: plan/00-master-plan.md §5 P1 madde 11 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: medium
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 6 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Üç şerit süre bütçeleri içinde çalışıyor
- [ ] sleep lint'i ve "testsiz birleştirme yok" denetimi bir PR'ı gerçekten durdurdu
- [ ] Karantina dosyası ve kararsız test raporu çalışıyor
