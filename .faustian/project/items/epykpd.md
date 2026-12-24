---
id: epykpd
parent: zy2eac
order: zzy
title: Görüntü haritası ve editör görünümü (GPUI)
status: todo
flags: [p2, editor, ui, opus]
blockedBy: [3j7e6v, xk8jwj, 43wc51]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: L
---
Sekmeler → katlamalar → artımlı satır kaydırma; silinen satırlar ve inceleme düğmeleri için inlay/blok haritası; GPUI editör görünümü (imleçler, seçimler, kaydırma, satır numaraları) B4a ve B7 bütçeleriyle.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,8 kişi-hafta):
- **ED-M1-46** Görüntü haritası: sekmeler → katlamalar → artımlı sarma — L, P2; bağlı: ED-M1-02, ED-M1-17
- **ED-M1-47** Inlay ve blok haritası: silinen satırlar, inceleme düğmeleri — M, P2; bağlı: ED-M1-46
- **ED-M1-48** Editör görünümü (GPUI): imleçler, seçimler, kaydırma, satır numaraları — L, P2; bağlı: ED-M1-46, ED-M1-10

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Editör çekirdeği M1: tampon API'si, kullanıcı … (3j7e6v); Sözdizimi: dil kaydı, SyntaxMap, vurgulama ve … (xk8jwj); Seçimler ve çoklu imleç komutları (43wc51)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Ajan incelemesi: parça parça kabul · ret · sor (kf6mbg); Yan yana diff, ajan işaretleri ve satır içi ça… (p7tnh0); Editör ölçüm senaryoları ve PR komut sayımı (B… (p82967)
- Dalga: 20 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] ED-M1-46: proptest: display ↔ buffer point mapping round-trips. Re-wrap touches only edited rows (counter in test). Width change re-wraps in the background
- [ ] ED-M1-47: Screen-grid snapshot with deleted-line blocks and hunk buttons. Anchor-stable when edits happen above
- [ ] ED-M1-48: View tests. B7 `scroll_100k`: 0 dropped frames on R-mac nightly. B4a ≤ 2 ms CPU (instruction-count gate)
