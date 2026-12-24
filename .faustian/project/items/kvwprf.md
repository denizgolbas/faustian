---
id: kvwprf
parent: 37fmyg
order: xw
title: "Test T-0.5: sahte ajanın senaryo dili"
status: todo
flags: [sonnet]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: S
---
v2'nin stub-agent.js senaryo dili (REPLY, PERMIT, SLEEP, HANG, CRASH …) bir şartname olarak yazılır; Node sahte ajan bu şartnameyi geçer. Rust sürümü ancak ölçüm düzeneği isterse.

Kaynak: plan/00-master-plan.md §5 P0 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: medium
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9)
- Dalga: 1 (P0)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Şartname depoda
- [ ] Node sahte ajan şartname testlerini geçiyor
