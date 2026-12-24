---
id: xk8jwj
parent: zy2eac
order: zn
title: "Sözdizimi: dil kaydı, SyntaxMap, vurgulama ve yapı servisleri"
status: todo
flags: [p2, editor, opus]
blockedBy: [e1yyhy, z68jk3]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: sonnet
size: L
tool: claude
---
Dil algılama, enjeksiyon katmanlı artımlı ayrıştırma (yazma hiç ayrıştırmayı beklemez), vurgulama ve tema kapsamları, girinti, parantez eşleşmesi, katlama ve ana hat.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,9 kişi-hafta):
- **ED-M1-15** `LanguageRegistry` ve dil algılama: uzantı, shebang, ilk satır — S, P2; bağlı: ED-S4-14
- **ED-M1-16** `SyntaxMap`: enjeksiyon katmanları, artımlı ayrıştırma zamanlayıcı, iptal — L, P2; bağlı: ED-M1-15, ED-M1-02
- **ED-M1-17** Vurgulama çalıştırıcı, tema kapsam eşlemesi, düzenlemede `interpolate` — M, P2; bağlı: ED-M1-16
- **ED-M1-19** Yapı servisleri: girinti, parantez eşleşmesi, katlama, ana hat, kapsayan düğüm — M, P2; bağlı: ED-M1-16

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy); S4 raporu ve karar: sum-tree mi Ropey mi; eşik… (z68jk3)
- Bunu bekleyenler: Büyük dosya görüntüleyici (pread) ve boyut kad… (3j3yhc); Seçimler ve çoklu imleç komutları (43wc51); Paketli 20 dilin gramerleri ve lisans manifesti (dcsbn3); Kapı G2: kapalı beta tamam (dfcm3g); Görüntü haritası: sekmeler → katlamalar → artı… (xn4zeb); Inlay ipuçları ve semantik token katmanı (me8rks)
- Dalga: 25 (P2) · süre: ~3,5 kişi-hafta (insan ölçeği) · **ajan ~90 saat** (aralık 31–226 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-15: A table test of 60 paths and first lines maps to the expected language
- [ ] ED-M1-16: Tests: HTML with JS and CSS injections, Markdown with fenced code. A stale parse is never installed. Cancellation within 5 ms (bench)
- [ ] ED-M1-17: Screen-grid snapshot (10 §2.3) per language fixture. Typing never waits for a parse (watchdog in `type_100k_wrap`)
- [ ] ED-M1-19: Per-language unit fixtures for `indent_for_row`, `bracket_pair_at`, `outline` and `enclosing_node`
