---
id: orm6oj
parent: sks0er
order: zzzzzzzze
title: "Test · Uygulama ve simülatör testleri pencere açmadan (offscreen GPUI)"
status: todo
flags: [p1, test, opus]
createdBy: agent Kayıkçı Nuri
draft: true
created: 2026-12-24T09:42:41Z
updated: 2026-12-24T09:42:41Z
rev: 1
size: M
---
Ajanların testleri sahibin önüne pencere çıkarmaz: GPUI için offscreen/headless kip, web adaları için görünmez tarayıcı, simülatör headless. Kısayol ve pano testleri gerçek klavye/fare olmadan.

Kaynak: plan/16-sahip-istekleri-beta22-tr.md (v2 beta.22'de yapılan sahip istekleri). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Retrocket WORK grubundan kotası boş olan hesap.
- Gözden geçiren: Sonnet 5.5 (efor: medium); yazandan farklı model ve hesap.
- İş türü: bağımsız
- Dalga: P1 içinde, bağımlılığı yok

## Acceptance

- [ ] Test takımı hiç pencere ya da odak almadan koşar
- [ ] Kısayol (Cmd+Shift+P dahil) ve pano testleri headless
