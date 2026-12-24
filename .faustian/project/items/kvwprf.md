---
id: kvwprf
parent: 37fmyg
order: xw
owner: agent Fable (kvwprf)
pr: https://github.com/denizgolbas/faustian-v3/pull/7
title: "Test T-0.5: sahte ajanın senaryo dili"
status: accepted
flags: [sonnet]
createdBy: agent
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T15:49:00Z
rev: 10
account: claude-ravenboard
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: S
tool: claude
---
v2'nin stub-agent.js senaryo dili (REPLY, PERMIT, SLEEP, HANG, CRASH …) bir şartname olarak yazılır; Node sahte ajan bu şartnameyi geçer. Rust sürümü ancak ölçüm düzeneği isterse.

Kaynak: plan/00-master-plan.md §5 P0 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: CLI güvencesi: v2 sözleşme takımı, başsız işle… (ap8j9e); Kapı G0: yapıma geç / geçme (pekyk9)
- Dalga: 1 (P0) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] Şartname depoda (`testing/stub-agent/SPEC.md`, 62 kural)
- [x] Node sahte ajan şartname testlerini geçiyor (CI: macOS 84, Linux 84, Windows 80 + 1 atlandı; 0 kaldı)
