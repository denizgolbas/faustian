---
id: nn5gz0
parent: zy2eac
order: w
title: "Test T-2.2: işlevsel senaryolar (inceleme, projeler, işler, telefon, iki hub, önizleme)"
status: todo
flags: [sonnet]
blockedBy: [amv2br]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-retrocket
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: L
tool: claude
---
F-REV-1..6 (parça kabul/ret, seçmeli geri alma), F-PROJ-1..4, F-JOB-1..4, F-PHONE-1..4 (sahte telefon, el sıkışma v1), F-LINK-1..4 (iki v3 hub, loopback), F-PREV-1..3, F-ACC-2.

Kaynak: plan/00-master-plan.md §5 P2 madde 8 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Test T-1.4: E2E Harness, sahneler ve ilk işlev… (amv2br)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 23 (P2) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün senaryolar üç işletim sisteminde yeşil
- [ ] Karantinada senaryo yok
