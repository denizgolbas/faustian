---
id: 7sveb0
parent: 37fmyg
order: x
title: "Deneme S12: ölçüm düzeneği, v2 temel ölçümü ve referans makineler"
status: todo
flags: [sonnet]
createdBy: agent
draft: true
created: 2026-12-23T21:27:44Z
updated: 2026-12-24T07:58:44Z
rev: 4
size: M
---
Ürün kodundan önce: uygulamaya gömülü `faustian --bench <senaryo>` (sahte ajanlar, işletim sistemi zaman damgaları, dışarıdan bellek ölçümü), aynı senaryoların v2'ye karşı CDP betiği, R-mac / R-win / R-linux referans makinelerinin ayrılmış CI makinesi olarak kurulması.

Kaynak: plan/00-master-plan.md §4, §5 P0 S12 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/09-performance-budgets.md §3–§4. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımsız
- Bunu bekleyenler: Deneme S4-c: tree-sitter, 1 GB görüntüleyici (… (8s4v35); Kapı G0: yapıma geç / geçme (pekyk9); CLI telefon eşleme (QR), sürücü, ajan rehberi … (t76b31); Ses · Ölçüm: faustian voice stats ve gece testi (xvdtst)
- Dalga: 1 (P0)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] start-cold, type-200, scroll-100k, open-1gb, chats-5, idle-cpu senaryoları çalışıyor
- [ ] v2 temel sayıları referans makinelerde aynı senaryolarla ölçüldü
- [ ] Üç referans makine yalnız main ve etiketler için CI makinesi olarak bağlı
- [ ] T-0.6: dört ölçülmemiş bütçe (B6, B8, B10, B16) dahil bütün B bütçelerinin v2 temel ölçümü alındı
