---
id: xq2je7
parent: sks0er
order: zzzzt
title: "Çökme raporlama (onaylı, temizlenmiş) ve sembol yükleme"
status: todo
flags: [p1, release, cli]
blockedBy: [gehhva]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: S
---
Uygulama, hub (Node raporu), faustian-term ve faustian-mcp çökmeleri temizlenmiş raporlar üretir; gönderim yalnız onayla; `faustian crash list/show/send/delete --json`; her sürümde sembol yükleme ve isteğe bağlı çökmesiz oran sayacı.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,1 kişi-hafta):
- **REL-1.9** Çökme raporlama: uygulama, hub (Node raporu), term/mcp; onay ve temizleme — M, P1; bağlı: REL-0.6
- **REL-1.10** Sembol yükleme ve sürüm sağlığı sayaçları — S, P1; bağlı: REL-1.9, REL-1.1

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/08-platforms-release-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] REL-1.9: Panic, native crash, hub crash loop and hang each produce a scrubbed report in `R/crashes`. Upload only with consent. `faustian crash list/show/send/delete --json` works. A redaction test finds no home path, token or chat text.
- [ ] REL-1.10: dSYM/PDB/DWARF and hub source maps upload per release. A test crash in a release build is symbolicated. Opt-in session start/end events give a crash-free rate per channel.
