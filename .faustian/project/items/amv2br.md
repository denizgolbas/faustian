---
id: amv2br
parent: sks0er
order: wt
title: "Test T-1.4: E2E Harness, sahneler ve ilk işlevsel senaryolar"
status: todo
flags: [p1, test, ui, sonnet]
blockedBy: [yf99c9, p6ps4v, 3d71k6]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T07:54:00Z
rev: 3
size: M
---
Rust Harness: geçici ev klasörü, gerçek faustiand ve uygulama, v2 sahneleri (pano, kod, işler) ve sahte ajan senaryoları. İlk senaryolar: F-CHAT-1..6, F-PERM-1..3, F-ACC-1, F-LIFE-1..4.

Kaynak: plan/00-master-plan.md §5 P1 madde 11 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 2,0 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **UI-1.26** UiControl üstünde otomasyon sürücüsü (yalnız automation özelliği) — L, P1; bağlı: UI-1.24, UI-S1.10
- **UI-1.27** Ada test yoklayıcısı (test.*) ve island.* sürücü çağrıları — M, P1; bağlı: UI-1.26, UI-1.16

Kaynak (tur 2): plan/12-round2-decisions.md; plan/03-ui-stack-deep.md.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: retrocket (yedek: Altay Gmail). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay Gmail hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Test T-0.1: sürücü (driver) denemesi (yf99c9); UiControl, hub'da ui.* işlemleri ve faustian u… (p6ps4v); Ada yöneticisi (canlı/ılık/donuk, bütçe) ve kö… (3d71k6)
- Bunu bekleyenler: Test T-2.2: işlevsel senaryolar (inceleme, pro… (nn5gz0); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 11 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Senaryolar üç işletim sisteminde yeşil
- [ ] Her senaryo hem ekrandakini hem sistemin yaptığını (hub günlüğü, sahte ajan günlüğü, disk) denetliyor
- [ ] UI-1.26: 10'daki sürücü API'si üç işletim sisteminde; yayın ikilisinde yok (grep)
- [ ] UI-1.27: sohbet ve kabuk adasında query/click/type/eval çalışıyor
