---
id: c3q7ew
parent: kthd20
order: r
title: "Test T-4.1: her v2 özelliği hâlâ çalışıyor — sürüm adayında kabul paketi"
status: todo
flags: [sonnet]
blockedBy: [qzcep4]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-retrocket
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
Her dağıtım derlemesinde tam sürüm şeridi; eşdeğerlik raporu sürüm adayında yeniden çalışır; elle doğrulanan satırlar üç işletim sisteminde yeniden yapılır. Geçiş kapısından (G4) önceki son kabul.

Kaynak: plan/00-master-plan.md §5 P4 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Test T-3.1: "her v2 özelliği hâlâ çalışıyor" k… (qzcep4)
- Bunu bekleyenler: Kapı G4: 3.0 herkese (wvzzye)
- Dalga: 37 (P4) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Eşdeğerlik raporu sürüm adayında yeşil
- [ ] Elle satırlar üç işletim sisteminde yeniden yapıldı
- [ ] Tam sürüm şeridi her dağıtım derlemesinde yeşil
