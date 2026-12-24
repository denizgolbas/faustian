---
id: 7sveb0
parent: 37fmyg
order: x
title: "Deneme S12: ölçüm düzeneği, v2 temel ölçümü ve referans makineler"
status: accepted
flags: [sonnet]
createdBy: agent
created: 2026-12-23T21:27:44Z
updated: 2026-12-24T18:25:48Z
rev: 14
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: M
tool: claude
owner: agent Ölçümcü
pr: https://github.com/denizgolbas/faustian/pull/114
---
Ürün kodundan önce: uygulamaya gömülü `faustian --bench <senaryo>` (sahte ajanlar, işletim sistemi zaman damgaları, dışarıdan bellek ölçümü), aynı senaryoların v2'ye karşı CDP betiği, R-mac / R-win / R-linux referans makinelerinin ayrılmış CI makinesi olarak kurulması.

Kaynak: plan/00-master-plan.md §4, §5 P0 S12 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/09-performance-budgets.md §3–§4. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); CLI telefon eşleme (QR), sürücü, ajan rehberi … (t76b31); Ses · Ölçüm: faustian voice stats ve gece testi (xvdtst); Yazma gecikmesi sondası: GPUI'de girişte çizim… (j42x8a)
- Dalga: 1 (P0) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] start-cold, type-200, scroll-100k, open-1gb, chats-5, idle-cpu senaryoları çalışıyor
- [ ] ~~v2 temel sayıları referans makinelerde aynı senaryolarla ölçüldü~~ (sahip kararı 2026-12-24: referans makine alınmayacak)
- [ ] ~~Üç referans makine yalnız main ve etiketler için CI makinesi olarak bağlı~~ (sahip kararı 2026-12-24: referans makine alınmayacak)
- [ ] T-0.6: dört ölçülmemiş bütçe (B6, B8, B10, B16) dahil bütün B bütçelerinin v2 temel ölçümü alındı
