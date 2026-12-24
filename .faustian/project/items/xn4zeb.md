---
id: xn4zeb
parent: epykpd
order: "n"
title: "Görüntü haritası: sekmeler → katlamalar → artımlı sarma"
status: todo
flags: [p2, editor, ui, opus]
blockedBy: [e1yyhy, xk8jwj]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: L
tool: claude
---
Görüntü haritası ve editör görünümü (GPUI) maddesinin alt işi.

Alt işler:
- **ED-M1-46** Görüntü haritası: sekmeler → katlamalar → artımlı sarma — L, P2; bağlı: ED-M1-02, ED-M1-17

Kaynak: üst madde (epykpd); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Görüntü haritası ve editör görünümü (GPU alt işleri
- Önce bitmesi gerekenler: kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy); Sözdizimi: dil kaydı, SyntaxMap, vurgulama ve … (xk8jwj)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Inlay ve blok haritası: silinen satırlar, ince… (rkqchg); Editör görünümü (GPUI): imleçler, seçimler, ka… (sfr5ta)
- Dalga: 26 (P2) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-46: proptest: display ↔ buffer point mapping round-trips. Re-wrap touches only edited rows (counter in test). Width change re-wraps in the background
