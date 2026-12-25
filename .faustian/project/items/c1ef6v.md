---
id: c1ef6v
parent: sks0er
order: cj
title: "Rust çalışma alanı, lisans kuralları ve performans CI"
status: toReview
pr: https://github.com/denizgolbas/faustian/pull/156
flags: [sonnet]
createdBy: agent
created: 2026-12-23T20:59:13Z
updated: 2026-12-25T01:21:37Z
rev: 8
account: claude-altay-ea-claude
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
---
Çok sayıda küçük crate; sabitlenmiş Rust ve GPUI sürümü; cargo-deny lisans izin listesi; ilk commit'ten itibaren ajan talimatlarında "GPL/AGPL koddan kopya yok" kuralı. Performans CI: T1 (her PR'da komut sayısıyla mikro ölçüm, +%5'te düşer; kaba süre denetimi +%50'de düşer) ve T2 (her gece referans makinelerde, bütçe aşımında ya da +%10'da düşer). Kural: arayüz iş parçacığı diski, anahtar zincirini, ağı ya da alt süreci asla beklemez; debug derlemede 50 ms bekçisi.

Kaynak: plan/00-master-plan.md §4, §5 P1 madde 1 ve 10 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/07-prior-art.md §7, 09-performance-budgets.md §4. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Test · Uygulama ve simülatör testleri pencere … (orm6oj); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 11 (P1) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] cargo-deny CI içinde çalışıyor
- [x] Kural AGENTS.md / CLAUDE.md içinde
- [ ] T1 her PR'da, T2 her gece çalışıyor
- [ ] Arayüz bekçisi (B17) debug derlemelerde açık
- [ ] T-1.8: T1 ve T2 çalışıyor; B1–B3 ve B13 her gece ölçülüyor
