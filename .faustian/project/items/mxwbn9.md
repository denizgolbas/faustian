---
id: mxwbn9
parent: bgrx3g
order: zt
title: "Ses · Telefon ses ucu (metin taşır, STT/TTS cihazda) ve uç kirası"
status: todo
flags: [p3, ses, sonnet]
blockedBy: [vax89e, et1qss]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T07:58:44Z
rev: 2
size: L
---
Telefon önce metin taşır (K4). iOS: AVAudioSession + Live Activity düğmeleri; Android: FGS microphone. Mikrofonu aynı anda yalnız bir uç tutar. Takvim sıkışırsa 3.0 sonrasına kayar (14 §8 S7). G3'te B37.

Alt işler:
- **SES-15** Telefon ses ucu (metin taşır, STT/TTS cihazda) — L, P3; bağlı: HUB-20, HUB-21, SES-08

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Sayfalama istemcilerde: telefon, sohbet adası,… (vax89e); Ses · faustian-voice istemcisi: voice rolü, ye… (et1qss)
- Bunu bekleyenler: Bağlantı · Ses modu taşıması: QUIC datagram, O… (btq66z); Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 24 (P3)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] SES-15: Telefona bağlı kulaklıkla S-1 p95 ≤ 3,5 sn; ham ses ağdan gitmez; yeni ağ kapısı yok.
