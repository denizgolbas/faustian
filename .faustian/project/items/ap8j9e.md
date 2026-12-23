---
id: ap8j9e
parent: gwwwkc
order: zw
title: "CLI güvencesi: v2 sözleşme takımı, başsız işlevsel hat, yerel soket sertleştirme"
status: todo
flags: [p1, cli, test]
blockedBy: [b5s5ej, zzn1p8, 460n92, pekyk9]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: M
---
v2'nin CLI testleri Rust ikiliye karşı üç işletim sisteminde koşar; CLI, piksel gerektirmeyen her şeyin işlevsel test sürücüsüdür (sahte ajanla ≥ 12 başsız senaryo, her PR'da); yerel soket ve Windows borusu çerez, DACL ve sahip denetimiyle korunur.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,4 kişi-hafta):
- **CLI-1.20** v2 sözleşme takımı Rust CLI'ye karşı (cli/machines-cli testleri) — M, P1; bağlı: CLI-1.6, CLI-1.10
- **CLI-1.21** Başsız işlevsel hat: CLI ile senaryolar, stub ajan, 3 işletim sistemi — M, P1; bağlı: CLI-1.11, T-1.x stub agent
- **CLI-1.23** Yerel soket sertleştirme: çerez, Windows DACL, sahip kontrolü — M, P1; bağlı: CLI-0.5

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] CLI-1.20: `cli.test.js` and `machines-cli.test.js` pass with `FAUSTIAN_CLI` = the Rust bin on 3 OSes. Their PASS names are rows in `acceptance/v2-parity.yaml`.
- [ ] CLI-1.21: ≥ 12 scenarios (chats, cards, jobs, accounts, computers) run headless on PR full on macOS, Windows and Linux in ≤ 10 min. Each asserts the CLI output and the stub-agent log.
- [ ] CLI-1.23: Wrong-UID or wrong-owner connections are refused on all OSes (scripted test with a second OS user in CI VMs). The cookie rotates on each hub start. The audit log records refusals.
