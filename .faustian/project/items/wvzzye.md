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
updated: 2026-12-24T10:58:00Z
rev: 10
account: claude-altay-ea-claude
effort: high
mode: plan
model: fable
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
---
Sahibin imzaladığı karar noktası.

Kaynak: plan/00-master-plan.md §5 P4, Gate G4 (Türkçesi: plan/00-ana-plan-tr.md). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: high` · `mode: plan`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: plan: yalnız okur ve rapor yazar, dosya değiştirmez.
- İş türü: bağımlı
- Önce bitmesi gerekenler: v2 kimliklerini devral (tcyt4n); Kademeli dağıtım ve acil durdurma (kzc5wk); v2'ye geri dönüş yolu (rvha2w); Test T-4.1: her v2 özelliği hâlâ çalışıyor — s… (c3q7ew); Test T-4.2: kimlik devralma testleri (pv5wsn)
- Bunu bekleyenler: P5 · 3.0 sonrası (srypwa)
- Dalga: 41 (P4) · süre: ~0,2 kişi-hafta (insan ölçeği) · **ajan ~2 saat** (aralık 2–2 sa; plan/15 Tur 3b) · **kritik yolda**
- Kapı: ajan kanıt raporunu hazırlar; geç / geçme kararı yalnız sahibindir.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Her dağıtım adımında çökmesiz oturum ≥ %99,5
- [ ] v2'ye dönen kullanıcı < %2
- [ ] Açık P0 hata yok
- [ ] T3 raporu geçişten önce yazıldı; bütçe aşımı yok
- [ ] T-4.4: her adımda en az örnek kuralıyla çökmesiz ≥ %99,5; T3 raporu; açık P0 hata yok
- [ ] T-4.1: sürüm adayında "her v2 özelliği hâlâ çalışıyor" raporu yeşil
- [ ] Gerçek mağaza/TestFlight telefon sürümüyle 15 dakikalık elle denetim yapıldı
- [ ] v2-parity CLI sütunu: her satırın CLI biçimi yeşil ya da sahip onaylı yazılı istisna; editörsüz uçtan uca hat ve Docker ekransız sunucu hattı yeşil
