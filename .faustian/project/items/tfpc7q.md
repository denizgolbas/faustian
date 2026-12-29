---
id: tfpc7q
parent: 37fmyg
order: ui
title: "Deneme S10: simülatör kareleri GPU dokusu olarak"
status: accepted
flags: [sonnet]
createdBy: agent
created: 2026-12-23T20:59:13Z
updated: 2026-12-29T12:43:02Z
rev: 9
pr: https://github.com/denizgolbas/faustian/pull/1148
owner: agent fpbz85
account: claude-altay-ea-claude
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
---
Atılacak deneme kodu (ayrı, geçici bir depoda). 15 fps JPEG akışı GPUI resmi olarak çizilir; CPU bugünkü önizleme ile karşılaştırılır.

Kaynak: plan/00-master-plan.md §5 P0, S10 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/03-ui-stack.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9)
- Dalga: 1 (P0) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] CPU kullanımı v2 ile yan yana yazıldı

28 Aralık, fpbz85 (Patlak Hakkı'nın 24 Aralık işinden devam): 5 × 60 s medyan, Apple M5. v2 önizleme (headless Chrome zinciri, gerçek v2.app değil): ortalama %10,4 CPU, p95 %16,1, tepe RSS 1158 MiB. GPUI doku: %4,6, p95 %7,0, 55 MiB. İki tarafta 15 fps. GPUI, v2'nin CPU'sunun ~%45'i. Rapor plan/p0/s10-simulator-dokusu.md olarak PR ile giriyor.

Rapor v3'te: plan/p0/s10-simulator-dokusu.md (#1148, d6390c84).
