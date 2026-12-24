---
id: btq66z
parent: bgrx3g
order: zy
title: "Bağlantı · Ses modu taşıması: QUIC datagram, Opus FEC, ayrı ses seq'i"
status: todo
flags: [p3, baglanti, ses, opus]
blockedBy: [g95szh, mxwbn9]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T07:58:44Z
rev: 2
size: L
---
Telefonun Türkçe diktesi yetersiz kalırsa Opus sesi iroh üstünden PC'ye gider (K4).

Alt işler:
- **BAG-26** Ses modu taşıması: QUIC datagram, Opus FEC, ayrı ses `seq`'i — L, P3; bağlı: BAG-23, ses araştırması

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Sonnet 5.5 (efor: medium), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Bağlantı · Telefonda iroh yolu, WSS röle yedek… (g95szh); Ses · Telefon ses ucu (metin taşır, STT/TTS ci… (mxwbn9)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 25 (P3)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] BAG-26: Geçişte duyulur boşluk ≤ 300 ms; v2 rölesinde ≤ 1,5 sn.
