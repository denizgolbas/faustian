---
id: wvzzye
parent: kthd20
order: uu
title: "Kapı G4: 3.0 herkese"
status: todo
flags: [fable]
blockedBy: [tcyt4n, kzc5wk, rvha2w, c3q7ew, pv5wsn]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:54:00Z
rev: 5
size: S
---
Sahibin imzaladığı karar noktası.

Kaynak: plan/00-master-plan.md §5 P4, Gate G4 (Türkçesi: plan/00-ana-plan-tr.md). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Fable 5.2 (Claude Code) · efor: high
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: v2 kimliklerini devral (tcyt4n); Kademeli dağıtım ve acil durdurma (kzc5wk); v2'ye geri dönüş yolu (rvha2w); Test T-4.1: her v2 özelliği hâlâ çalışıyor — s… (c3q7ew); Test T-4.2: kimlik devralma testleri (pv5wsn)
- Bunu bekleyenler: P5 · 3.0 sonrası (srypwa)
- Dalga: 30 (P4)
- Kapı: ajan kanıt raporunu hazırlar; geç / geçme kararı yalnız sahibindir.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Her dağıtım adımında çökmesiz oturum ≥ %99,5
- [ ] v2'ye dönen kullanıcı < %2
- [ ] Açık P0 hata yok
- [ ] T3 raporu geçişten önce yazıldı; bütçe aşımı yok
- [ ] T-4.4: her adımda en az örnek kuralıyla çökmesiz ≥ %99,5; T3 raporu; açık P0 hata yok
- [ ] T-4.1: sürüm adayında "her v2 özelliği hâlâ çalışıyor" raporu yeşil
- [ ] Gerçek mağaza/TestFlight telefon sürümüyle 15 dakikalık elle denetim yapıldı
