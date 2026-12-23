---
id: 7sveb0
parent: 37fmyg
order: x
title: "Deneme S12: ölçüm düzeneği, v2 temel ölçümü ve referans makineler"
status: todo
flags: []
createdBy: agent
draft: true
created: 2026-12-23T21:27:44Z
updated: 2026-12-23T21:36:19Z
rev: 2
size: M
---
Ürün kodundan önce: uygulamaya gömülü `faustian --bench <senaryo>` (sahte ajanlar, işletim sistemi zaman damgaları, dışarıdan bellek ölçümü), aynı senaryoların v2'ye karşı CDP betiği, R-mac / R-win / R-linux referans makinelerinin ayrılmış CI makinesi olarak kurulması.

Kaynak: plan/00-master-plan.md §4, §5 P0 S12 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/09-performance-budgets.md §3–§4. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] start-cold, type-200, scroll-100k, open-1gb, chats-5, idle-cpu senaryoları çalışıyor
- [ ] v2 temel sayıları referans makinelerde aynı senaryolarla ölçüldü
- [ ] Üç referans makine yalnız main ve etiketler için CI makinesi olarak bağlı
- [ ] T-0.6: dört ölçülmemiş bütçe (B6, B8, B10, B16) dahil bütün B bütçelerinin v2 temel ölçümü alındı
