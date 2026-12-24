---
id: qzcep4
parent: bgrx3g
order: u
title: "Test T-3.1: \"her v2 özelliği hâlâ çalışıyor\" kabul paketi, bütün satırlar"
status: todo
flags: [sonnet]
blockedBy: [jgysjx]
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
acceptance/v2-parity.yaml'ın her satırı yeşil ya da sahip tarafından "dropped"; elle doğrulanan satırlar en çok %5. G3'ü bu paket kapılar; v3 ancak bundan sonra v2'nin yerini alabilir.

Kaynak: plan/00-master-plan.md §5 P3 madde 6 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Test T-2.1: "her v2 özelliği hâlâ çalışıyor" k… (jgysjx)
- Bunu bekleyenler: Test T-4.1: her v2 özelliği hâlâ çalışıyor — s… (c3q7ew); Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 33 (P3) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Her satır auto-green, manual-pass ya da sahibin bıraktığı dropped
- [ ] manual-pass satırlar ≤ %5
- [ ] Karantinadaki hiçbir test bir satırın kanıtı değil
