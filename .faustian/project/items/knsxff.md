---
id: knsxff
parent: sks0er
order: zzzzzw
title: "Ses · Durum makinesi, barge-in, yankı giderme ve 8 sn cevap penceresi"
status: todo
flags: [p1, ses, opus]
blockedBy: [et1qss]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:39:44Z
rev: 5
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: sonnet
size: L
tool: claude
---
PC ses ucu: cpal, WebRTC APM (AEC), RNNoise, Silero VAD, Smart Turn. Bas-konuş varsayılan; mikrofon yalnız tuşla ya da soru sonrasındaki 8 sn'lik pencerede açılır (K5).

Alt işler:
- **SES-09** Durum makinesi, barge-in, yankı giderme, 8 sn cevap penceresi — L, P1; bağlı: SES-08

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — ses beyni zinciri
- Önce bitmesi gerekenler: Ses · faustian-voice istemcisi: voice rolü, ye… (et1qss)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q); Ses · Ölçüm: faustian voice stats ve gece testi (xvdtst); Kalabalık ve steril kip: ton + iki kelime, son… (yxmpaj)
- Dalga: 19 (P1) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] SES-09: Barge-in ≤ 300 ms (S-4); Faustian'ın kendi "evet"i girdi sayılmaz (testte 0); kesilen öğe "yarım duyuldu" olarak kalır.
- [ ] Ses cevap penceresi (8 sn) ve yeniden sorma sayıları limit kaydından okunuyor (test)
