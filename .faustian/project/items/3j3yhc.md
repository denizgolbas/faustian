---
id: 3j3yhc
parent: zy2eac
order: zw
title: Büyük dosya görüntüleyici (pread) ve boyut kademeleri
status: todo
flags: [p2, editor, sonnet]
blockedBy: [xk8jwj, 8s4v35]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: M
---
`kod_bigfile`: `pread` blok önbelleği ve paralel satır dizini (B9–B11); tüm dosyada arama, sona atlama, büyüyen dosyayı izleme, çok uzun satırlar; dosya boyutuna göre kademe politikası ve uyarı bantları.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,9 kişi-hafta):
- **ED-M1-21** `kod_bigfile`: `ByteSource` (pread), blok önbelleği, paralel satır dizini — M, P2; bağlı: ED-S4-09
- **ED-M1-22** Büyük dosya: arama, sona atlama, büyüyen dosyayı izleme, uzun satırlar — M, P2; bağlı: ED-M1-21
- **ED-M1-23** Boyut kademeleri politikası ve büyük dosya uyarıları — S, P2; bağlı: ED-M1-21, ED-M1-16

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Sözdizimi: dil kaydı, SyntaxMap, vurgulama ve … (xk8jwj); Deneme S4-c: tree-sitter, 1 GB görüntüleyici (… (8s4v35)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Editör ölçüm senaryoları ve PR komut sayımı (B… (p82967)
- Dalga: 19 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] ED-M1-21: `open_1g` and `end_1g` bench scenarios are inside B9/B10 on all three reference machines. Memory is inside B11
- [ ] ED-M1-22: `search_1g` ≤ 2 s. Follow test: append 10 MB and the index extends. Truncation and identity change trigger a reopen. A 10 MB single line shows in slices
- [ ] ED-M1-23: Table test: the §5.2 tier per file size. View snapshot of each banner
