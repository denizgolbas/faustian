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
updated: 2026-12-24T07:58:44Z
rev: 2
size: L
---
PC ses ucu: cpal, WebRTC APM (AEC), RNNoise, Silero VAD, Smart Turn. Bas-konuş varsayılan; mikrofon yalnız tuşla ya da soru sonrasındaki 8 sn'lik pencerede açılır (K5).

Alt işler:
- **SES-09** Durum makinesi, barge-in, yankı giderme, 8 sn cevap penceresi — L, P1; bağlı: SES-08

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Sonnet 5.5 (efor: medium), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — ses beyni zinciri: Ses · faustian-voice istemcisi → **bu iş** → Ses · Kalabalık ve steril kip;
- Önce bitmesi gerekenler: Ses · faustian-voice istemcisi: voice rolü, ye… (et1qss)
- Bunu bekleyenler: Ses · Kalabalık ve steril kip; isteğe bağlı LL… (4a7j7c); Kapı G1: iç kullanım tamam (w8cq5q); Ses · Ölçüm: faustian voice stats ve gece testi (xvdtst)
- Dalga: 13 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] SES-09: Barge-in ≤ 300 ms (S-4); Faustian'ın kendi "evet"i girdi sayılmaz (testte 0); kesilen öğe "yarım duyuldu" olarak kalır.
