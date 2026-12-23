---
id: kzejng
parent: sks0er
order: zz
title: İnceleme defteri v1 (hub yazar) ve changes.* işlemleri şemada
status: todo
flags: [p1, editor, hub, cli]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: M
---
Ajan değişiklik kümeleri hub'daki ek-yalnız, sürümlü defterde durur; tek yazıcı hub'dır (plan/12 §4). Defter biçimi v1 şeması, Node yazıcı, Rust okuyucu, yırtık satır kurtarma. Editör ve inceleme işlemleri ops şemasında `changes.*` adıyla ve `changes` / `changesDecide` yetkileriyle (ajanlar varsayılan olarak karar veremez). Hub, CLI, MCP ve uygulama bunlara dayandığı için P1'de.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,3 kişi-hafta):
- **ED-M1-29** Defter biçimi v1: şema, hub'da yazıcı (Node), Rust okuyucu, yırtık satır kurtarma — L, P1; bağlı: ED-S4-12
- **ED-M1-39** Editör ve inceleme için Link ops şeması ve yetkiler (`edit`, `changes`, `changesDecide`) — S, P1

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] ED-M1-29: `schema/review-ledger.json` is checked in and generated to JS and Rust. Golden records cross-test (JS writes, Rust reads). The torn-line corpus passes. A higher `v` opens read-only
- [ ] ED-M1-39: The rows from §4.4 (as `changes.*`, plan/12 §6) are in the ops schema and generated to the hub, the CLI and MCP. A test proves agents lack `changesDecide` by default
