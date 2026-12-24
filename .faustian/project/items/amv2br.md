---
id: amv2br
parent: sks0er
order: wt
title: "Test T-1.4: E2E Harness, sahneler ve ilk işlevsel senaryolar"
status: todo
flags: [p1, test, ui, sonnet]
blockedBy: [yf99c9, p6ps4v, 3d71k6, orm6oj]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T10:59:21Z
rev: 6
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
Rust Harness: geçici ev klasörü, gerçek faustiand ve uygulama, v2 sahneleri (pano, kod, işler) ve sahte ajan senaryoları. İlk senaryolar: F-CHAT-1..6, F-PERM-1..3, F-ACC-1, F-LIFE-1..4.

Kaynak: plan/00-master-plan.md §5 P1 madde 11 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 2,0 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **UI-1.26** UiControl üstünde otomasyon sürücüsü (yalnız automation özelliği) — L, P1; bağlı: UI-1.24, UI-S1.10
- **UI-1.27** Ada test yoklayıcısı (test.*) ve island.* sürücü çağrıları — M, P1; bağlı: UI-1.26, UI-1.16

Kaynak (tur 2): plan/12-round2-decisions.md; plan/03-ui-stack-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Test T-0.1: sürücü (driver) denemesi (yf99c9); UiControl, hub'da ui.* işlemleri ve faustian u… (p6ps4v); Ada yöneticisi (canlı/ılık/donuk, bütçe) ve kö… (3d71k6); Test · Uygulama ve simülatör testleri pencere … (orm6oj)
- Bunu bekleyenler: Test T-2.2: işlevsel senaryolar (inceleme, pro… (nn5gz0); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 16 (P1) · süre: ~2,3 kişi-hafta (insan ölçeği) · **ajan ~66 saat** (aralık 22–167 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Senaryolar üç işletim sisteminde yeşil
- [ ] Her senaryo hem ekrandakini hem sistemin yaptığını (hub günlüğü, sahte ajan günlüğü, disk) denetliyor
- [ ] UI-1.26: 10'daki sürücü API'si üç işletim sisteminde; yayın ikilisinde yok (grep)
- [ ] UI-1.27: sohbet ve kabuk adasında query/click/type/eval çalışıyor
