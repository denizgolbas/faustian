---
id: epykpd
parent: zy2eac
order: zzy
title: Görüntü haritası ve editör görünümü (GPUI)
status: todo
flags: [p2, editor, ui]
blockedBy: [3j7e6v, xk8jwj, 43wc51]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: L
---
Sekmeler → katlamalar → artımlı satır kaydırma; silinen satırlar ve inceleme düğmeleri için inlay/blok haritası; GPUI editör görünümü (imleçler, seçimler, kaydırma, satır numaraları) B4a ve B7 bütçeleriyle.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,8 kişi-hafta):
- **ED-M1-46** Görüntü haritası: sekmeler → katlamalar → artımlı sarma — L, P2; bağlı: ED-M1-02, ED-M1-17
- **ED-M1-47** Inlay ve blok haritası: silinen satırlar, inceleme düğmeleri — M, P2; bağlı: ED-M1-46
- **ED-M1-48** Editör görünümü (GPUI): imleçler, seçimler, kaydırma, satır numaraları — L, P2; bağlı: ED-M1-46, ED-M1-10

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] ED-M1-46: proptest: display ↔ buffer point mapping round-trips. Re-wrap touches only edited rows (counter in test). Width change re-wraps in the background
- [ ] ED-M1-47: Screen-grid snapshot with deleted-line blocks and hunk buttons. Anchor-stable when edits happen above
- [ ] ED-M1-48: View tests. B7 `scroll_100k`: 0 dropped frames on R-mac nightly. B4a ≤ 2 ms CPU (instruction-count gate)
