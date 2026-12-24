---
id: rkqchg
parent: epykpd
order: t
title: "Inlay ve blok haritası: silinen satırlar, inceleme düğmeleri"
status: todo
flags: [p2, editor, ui, opus]
blockedBy: [cbw89k, e1yyhy, 5pe3xf, egez71, xn4zeb]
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
size: M
tool: claude
---
Görüntü haritası ve editör görünümü (GPUI) maddesinin alt işi.

Alt işler:
- **ED-M1-47** Inlay ve blok haritası: silinen satırlar, inceleme düğmeleri — M, P2; bağlı: ED-M1-46

Kaynak: üst madde (epykpd); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Görüntü haritası ve editör görünümü (GPU alt işleri
- Önce bitmesi gerekenler: kod_rope'u üretime hazırla: belgeler, sınır du… (cbw89k); kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy); Kullanıcı geri al/yinele: 300 ms gruplama, yaz… (5pe3xf); Seçmeli geri alma: undo_transaction, undo_ops,… (egez71); Görüntü haritası: sekmeler → katlamalar → artı… (xn4zeb)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Satır içi inceleme arayüzü: ajan rengi, Kabul … (0393tx)
- Dalga: 27 (P2) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-47: Screen-grid snapshot with deleted-line blocks and hunk buttons. Anchor-stable when edits happen above
