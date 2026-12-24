---
id: pv5wsn
parent: kthd20
order: s
title: "Test T-4.2: kimlik devralma testleri"
status: todo
flags: [sonnet]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T10:24:03Z
rev: 5
account: claude-retrocket
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: S
tool: claude
---
Telefonlar devralınan hub anahtarıyla eşleşmesini koruyor (v2 eşleşmesi olan sahte telefon ve elle bir gerçek telefon); iş alarmı taşınıyor ve tam bir kez çalışıyor; owner.json, artık kalan bir v2 penceresini durduruyor.

Kaynak: plan/00-master-plan.md §5 P4 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G4: 3.0 herkese (wvzzye)
- Dalga: 38 (P4) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Üç denetim CI'da yeşil: sahte telefon eşleşmesini koruyor, iş alarmı tam bir kez çalışıyor, owner.json kalan v2 penceresini durduruyor
- [ ] Gerçek telefonla elle denetim yapıldı
