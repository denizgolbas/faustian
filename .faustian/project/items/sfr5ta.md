---
id: sfr5ta
parent: epykpd
order: w
title: "Editör görünümü (GPUI): imleçler, seçimler, kaydırma, satır numaraları"
status: todo
flags: [p2, editor, ui, opus]
blockedBy: [cbw89k, e1yyhy, 5pe3xf, egez71, xn4zeb, 43wc51]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:24:03Z
rev: 3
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
- **ED-M1-48** Editör görünümü (GPUI): imleçler, seçimler, kaydırma, satır numaraları — L, P2; bağlı: ED-M1-46, ED-M1-10

Kaynak: üst madde (epykpd); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Görüntü haritası ve editör görünümü (GPU alt işleri
- Önce bitmesi gerekenler: kod_rope'u üretime hazırla: belgeler, sınır du… (cbw89k); kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy); Kullanıcı geri al/yinele: 300 ms gruplama, yaz… (5pe3xf); Seçmeli geri alma: undo_transaction, undo_ops,… (egez71); Görüntü haritası: sekmeler → katlamalar → artı… (xn4zeb); Seçimler ve çoklu imleç komutları (43wc51)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Yan yana diff, ajan işaretleri ve satır içi ça… (p7tnh0); Editör ölçüm senaryoları ve PR komut sayımı (B… (p82967); Kod alanı eşliği: Kod başlığı, dal görünümü, d… (m9v7bv)
- Dalga: 27 (P2) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-48: View tests. B7 `scroll_100k`: 0 dropped frames on R-mac nightly. B4a ≤ 2 ms CPU (instruction-count gate)
