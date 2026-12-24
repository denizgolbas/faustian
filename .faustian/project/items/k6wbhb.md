---
id: k6wbhb
parent: bgrx3g
order: we
title: "Kapı G3: açık beta tamam, geçişe hazır"
status: todo
flags: [fable]
blockedBy: [kr8nm0, vwzzjz, 11vxf7, 8638q4, 4htd99, qzcep4, rfpw2y, 5h9ca0, k848at, 8h49b6, mxwbn9, 53q4cd, btq66z, bykmte]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:58:44Z
rev: 8
size: S
---
Sahibin imzaladığı karar noktası.

Kaynak: plan/00-master-plan.md §5 P3, Gate G3 (Türkçesi: plan/00-ana-plan-tr.md). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Fable 5.2 (Claude Code) · efor: high
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: LSP istemcisi ve dil sunucusu kaydı (kr8nm0); WASM ile yüklenen gramerler (vwzzjz); İçe aktarma sihirbazı ve kapsam raporu (11vxf7); Telefon API 3 ve uyumluluk matrisi (8638q4) ve 10 madde daha
- Bunu bekleyenler: P4 · Faustian 3.0'a geçiş (~1,5 ay) (kthd20)
- Dalga: 27 (P3)
- Kapı: ajan kanıt raporunu hazırlar; geç / geçme kararı yalnız sahibindir.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] 4 hafta boyunca veri ya da giriş kaybı bildirimi yok
- [ ] Telefon uygulaması v3 hub ile değişmeden çalışıyor
- [ ] MCP, CLI ve URL şeması Preview adlarıyla çalışıyor
- [ ] Gerçek v2 verisiyle geçiş provası (güncelleme + geri dönüş) geçti
- [ ] T2 bütçeleri açık beta boyunca bozulmadı; T3 raporu yazıldı
- [ ] T-3.1: "her v2 özelliği hâlâ çalışıyor" listesinin bütün satırları yeşil ya da sahip tarafından bırakılmış, elle olanlar ≤ %5
- [ ] Gerçek mağaza/TestFlight telefon sürümüyle 15 dakikalık elle denetim yapıldı
