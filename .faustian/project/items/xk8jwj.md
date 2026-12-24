---
id: xk8jwj
parent: zy2eac
order: zn
title: "Sözdizimi: dil kaydı, SyntaxMap, vurgulama ve yapı servisleri"
status: todo
flags: [p2, editor, opus]
blockedBy: [3j7e6v, 8s4v35]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: L
---
Dil algılama, enjeksiyon katmanlı artımlı ayrıştırma (yazma hiç ayrıştırmayı beklemez), vurgulama ve tema kapsamları, girinti, parantez eşleşmesi, katlama ve ana hat.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,9 kişi-hafta):
- **ED-M1-15** `LanguageRegistry` ve dil algılama: uzantı, shebang, ilk satır — S, P2; bağlı: ED-S4-14
- **ED-M1-16** `SyntaxMap`: enjeksiyon katmanları, artımlı ayrıştırma zamanlayıcı, iptal — L, P2; bağlı: ED-M1-15, ED-M1-02
- **ED-M1-17** Vurgulama çalıştırıcı, tema kapsam eşlemesi, düzenlemede `interpolate` — M, P2; bağlı: ED-M1-16
- **ED-M1-19** Yapı servisleri: girinti, parantez eşleşmesi, katlama, ana hat, kapsayan düğüm — M, P2; bağlı: ED-M1-16

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Sonnet 5.5 (efor: medium), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Editör çekirdeği M1: tampon API'si, kullanıcı … (3j7e6v); Deneme S4-c: tree-sitter, 1 GB görüntüleyici (… (8s4v35)
- Bunu bekleyenler: Büyük dosya görüntüleyici (pread) ve boyut kad… (3j3yhc); Seçimler ve çoklu imleç komutları (43wc51); LSP özellikleri II: yeniden adlandırma, ipuçla… (8h49b6); Paketli 20 dilin gramerleri ve lisans manifesti (dcsbn3); Kapı G2: kapalı beta tamam (dfcm3g); Görüntü haritası ve editör görünümü (GPUI) (epykpd)
- Dalga: 18 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] ED-M1-15: A table test of 60 paths and first lines maps to the expected language
- [ ] ED-M1-16: Tests: HTML with JS and CSS injections, Markdown with fenced code. A stale parse is never installed. Cancellation within 5 ms (bench)
- [ ] ED-M1-17: Screen-grid snapshot (10 §2.3) per language fixture. Typing never waits for a parse (watchdog in `type_100k_wrap`)
- [ ] ED-M1-19: Per-language unit fixtures for `indent_for_row`, `bracket_pair_at`, `outline` and `enclosing_node`
