---
id: kyppq9
parent: zy2eac
order: zy
title: "Dosya izleyici ve DiskSync: diskten yeniden yükleme, çakışma"
status: todo
flags: [p2, editor]
blockedBy: [bs7gmf, 3j7e6v]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: M
---
notify ile izleyici (debounce, yeniden adlandırma, atomik kayıt, taşma); diskteki değişiklik kirli tampona `apply_at` ile birleşir, çakışma sessizce çözülmez.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,6 kişi-hafta):
- **ED-M1-24** `kod_fs` izleyici: notify, debounce, yeniden adlandırma, atomik kayıt, taşma — M, P2; bağlı: ED-M1-07
- **ED-M1-25** `DiskSync`: diskten yeniden yükleme `apply_at` ile, çakışma, aynı hash'i atlama — M, P2; bağlı: ED-M1-24, ED-M1-04

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] ED-M1-24: `FakeFs` and real-FS tests: atomic-rename save = one `Changed`; case-only rename on macOS/Windows; `Rescan` on overflow
- [ ] ED-M1-25: F-REV-6 (external change while hunks are pending) passes. Same-hash writes cause no transaction. K2 shows held edits
