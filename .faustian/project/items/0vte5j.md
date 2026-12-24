---
id: 0vte5j
parent: bs7gmf
order: t
title: "Kodlama ve satır sonu: algılama, BOM, CRLF/karışık koruma, gidiş-dönüş derlemi"
status: todo
flags: [p2, editor, opus]
blockedBy: [cbw89k]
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
- **ED-M1-06** Kodlama ve satır sonu: algılama, BOM, CRLF/karışık koruma, gidiş-dönüş derlemi — M, P2; bağlı: ED-M1-01

Kaynak: üst madde (bs7gmf); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Tampon dayanıklılığı alt işleri
- Önce bitmesi gerekenler: kod_rope'u üretime hazırla: belgeler, sınır du… (cbw89k)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Test T-2.3: tampon için özellik testleri ve fu… (tk0f9a); Yükle/kaydet: arka planda yükleme, atomik kayd… (bq3236)
- Dalga: 24 (P2) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-06: A corpus of 40 files (UTF-8 ± BOM, UTF-16 LE/BE, Windows-1254, Shift-JIS, CRLF, mixed) round-trips byte-identical. Save refuses lossy writes
