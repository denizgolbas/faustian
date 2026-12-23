---
id: p7tnh0
parent: zy2eac
order: zzw
title: "Yan yana diff, ajan işaretleri ve satır içi çakışma bloğu"
status: todo
flags: [p2, editor]
blockedBy: [wvqdbr, epykpd, avj5r5, kf6mbg, kyppq9]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: M
---
Her taban için yan yana diff görünümü; kaydırma çubuğunda ajan renginde işaretler ve dosya ağacında rozetler; kaydedilmemiş kullanıcı metniyle ajan yazısı çakışınca satır içi üç yollu blok.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,9 kişi-hafta):
- **ED-M1-51** Yan yana diff görünümü — M, P2; bağlı: ED-M1-27, ED-M1-48
- **ED-M1-52** Kaydırma çubuğu ajan işaretleri ve dosya ağacı rozetleri — S, P2; bağlı: ED-M1-34
- **ED-M1-53** K2 satır içi 3 yollu çakışma bloğu: benimkini tut / ajanınkini al / ikisi — M, P2; bağlı: ED-M1-49, ED-M1-25

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] ED-M1-51: View snapshot for each `DiffBase`. Scrolling is synchronised. Word diff is shown on screen only
- [ ] ED-M1-52: Snapshot: markers at hunk rows in the agent's colour; badges show initials as in v2 `agentmarks.js`
- [ ] ED-M1-53: E2E: unsaved user edit + agent write on the same line → block shown; each choice gives the expected bytes; the save prompt appears while the conflict is open
