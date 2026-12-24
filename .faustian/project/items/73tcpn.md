---
id: 73tcpn
parent: 37fmyg
order: xy
title: "Test T-0.9: \"her v2 özelliği hâlâ çalışıyor\" listesinin iskeleti"
status: accepted
flags: [haiku]
createdBy: agent
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T17:17:55Z
rev: 12
account: claude-ravenbord
effort: medium
mode: auto
model: haiku
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: S
tool: claude
owner: agent Kel Mahmut
pr: https://github.com/denizgolbas/faustian/pull/128
---
acceptance/v2-parity.yaml için: v2 testlerinin bütün PASS adlarını listeleyen betik; docs/features.md ve 01 §6'dan ilk satırlar.

Kaynak: plan/00-master-plan.md §5 P0 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: haiku` (Haiku 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Test T-2.1: "her v2 özelliği hâlâ çalışıyor" k… (jgysjx); Kapı G0: yapıma geç / geçme (pekyk9); v2 koruma sürümü V2G (ilk açık v3 derlemesinde… (xbk5ff)
- Dalga: 1 (P0) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] Betik v2 PASS adlarını listeliyor
- [x] acceptance/v2-parity.yaml, 01 envanterindeki her özellik başlığı için en az bir satır içeriyor; şema denetimi yeşil
- [x] acceptance/v2-parity.yaml'daki her satırda `cli` alanı var: CLI biçimi ya da gerekçeli istisna; eksik alan CI'ı kırıyor
