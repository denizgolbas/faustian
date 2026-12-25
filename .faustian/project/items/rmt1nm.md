---
id: rmt1nm
parent: sks0er
order: w
title: "Test T-1.1 + T-1.2: CI şeritleri ve ajanların test kuralları"
status: accepted
pr: https://github.com/denizgolbas/faustian/pull/154
flags: [sonnet]
createdBy: agent
created: 2026-12-23T21:36:19Z
updated: 2026-12-25T16:25:37Z
rev: 9
account: claude-ravenbord
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
PR hızlı (≤ 8 dk), PR tam (≤ 25 dk), gece (≤ 3 sa) şeritleri. İlk ürün commit'inden: ajan test kuralları, sabit bekleme (sleep) yasağı lint'i, "testsiz birleştirme yok" denetimi, karantina dosyası ve kararsız test raporu.

Kaynak: plan/00-master-plan.md §5 P1 madde 11 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 11 (P1) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] Üç şerit süre bütçeleri içinde çalışıyor
- [x] sleep lint'i ve "testsiz birleştirme yok" denetimi bir PR'ı gerçekten durdurdu
- [x] Karantina dosyası ve kararsız test raporu çalışıyor
