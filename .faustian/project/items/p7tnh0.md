---
id: p7tnh0
parent: zy2eac
order: zzw
title: "Yan yana diff, ajan işaretleri ve satır içi çakışma bloğu"
status: todo
flags: [p2, editor, sonnet]
blockedBy: [wvqdbr, epykpd, avj5r5, kf6mbg, kyppq9]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: M
---
Her taban için yan yana diff görünümü; kaydırma çubuğunda ajan renginde işaretler ve dosya ağacında rozetler; kaydedilmemiş kullanıcı metniyle ajan yazısı çakışınca satır içi üç yollu blok.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,9 kişi-hafta):
- **ED-M1-51** Yan yana diff görünümü — M, P2; bağlı: ED-M1-27, ED-M1-48
- **ED-M1-52** Kaydırma çubuğu ajan işaretleri ve dosya ağacı rozetleri — S, P2; bağlı: ED-M1-34
- **ED-M1-53** K2 satır içi 3 yollu çakışma bloğu: benimkini tut / ajanınkini al / ikisi — M, P2; bağlı: ED-M1-49, ED-M1-25

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — inceleme zinciri: Yeniden oynatma, ReviewStore,  → Ajan incelemesi → **bu iş**
- Önce bitmesi gerekenler: kod_diff: belirlenimli diff, artımlı diff ve g… (wvqdbr); Görüntü haritası ve editör görünümü (GPUI) (epykpd); Yeniden oynatma, ReviewStore, atıf ve red bild… (avj5r5); Ajan incelemesi: parça parça kabul · ret · sor (kf6mbg); Dosya izleyici ve DiskSync: diskten yeniden yü… (kyppq9)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 22 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] ED-M1-51: View snapshot for each `DiffBase`. Scrolling is synchronised. Word diff is shown on screen only
- [ ] ED-M1-52: Snapshot: markers at hunk rows in the agent's colour; badges show initials as in v2 `agentmarks.js`
- [ ] ED-M1-53: E2E: unsaved user edit + agent write on the same line → block shown; each choice gives the expected bytes; the save prompt appears while the conflict is open
