---
id: gymy0f
parent: sks0er
order: zzy
title: Komut paleti ve bildirim/onay/seçici bileşenleri
status: todo
flags: [p1, ui, sonnet]
blockedBy: [yz9pm4, 00fyzh, 3n1by1, v57vpn]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: M
---
⌘K paleti (sağlayıcılar, önekler, "Ajana iş ver", sıklık; açılış ≤ 16 ms) ve bildirim, onay, seçim, istem, ilerleme bileşenleri ile işletim sistemi dosya pencereleri. Onaylanan tasarıma göre (Kapı D-G).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,0 kişi-hafta):
- **UI-1.12** Komut paleti: sağlayıcılar, önekler, "Ajana iş ver", sıklık — L, P1; bağlı: UI-1.9, UI-1.20
- **UI-1.13** Bildirim, onay, seçim, istem, ilerleme; işletim sistemi dosya pencereleri — M, P1; bağlı: UI-1.1

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/03-ui-stack-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: medium
- Hesap önerisi: retrocket (yedek: Altay Gmail). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay Gmail hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — kısayol zinciri: Belirteç hattı, zorunlu a11y/t → Eylem kaydı, VS Code tabanlı k → **bu iş**
- Önce bitmesi gerekenler: Kapı D-G: sahip tasarımı inceler ve onaylar (yz9pm4); Eylem kaydı, VS Code tabanlı kısayol motoru ve… (00fyzh); Ada çökme kurtarma ve dondurma hizmeti (3n1by1); Belirteç hattı, zorunlu a11y/test_id'li bileşe… (v57vpn)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 10 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] UI-1.12: açılış ≤ 16 ms; 50 bin dosyada sonuç ≤ 30 ms
- [ ] UI-1.13: P1 özellikleri kullanıyor; zile ve AccessKit'e yansıyor
