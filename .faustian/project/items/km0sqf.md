---
id: km0sqf
parent: bs7gmf
order: "y"
title: Kaydedilmemiş tampon kurtarma günlüğü
status: todo
flags: [p2, editor, opus]
blockedBy: [cbw89k, e1yyhy, 5pe3xf, egez71, bq3236]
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
Tampon dayanıklılığı: geçmiş sıkıştırma, kodlama, atomik kayıt, kurtarma, IME maddesinin alt işi.

Alt işler:
- **ED-M1-08** Kaydedilmemiş tampon kurtarma günlüğü — M, P2; bağlı: ED-M1-07

Kaynak: üst madde (bs7gmf); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Tampon dayanıklılığı alt işleri
- Önce bitmesi gerekenler: kod_rope'u üretime hazırla: belgeler, sınır du… (cbw89k); kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy); Kullanıcı geri al/yinele: 300 ms gruplama, yaz… (5pe3xf); Seçmeli geri alma: undo_transaction, undo_ops,… (egez71); Yükle/kaydet: arka planda yükleme, atomik kayd… (bq3236)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 27 (P2) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-08: E2E: kill the app with 3 dirty buffers; on restart it offers to restore them, and the restored text is byte-equal
