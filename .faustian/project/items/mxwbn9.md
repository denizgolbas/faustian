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
updated: 2026-12-24T10:58:00Z
rev: 7
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: L
tool: claude
---
Telefon önce metin taşır (K4). iOS: AVAudioSession + Live Activity düğmeleri; Android: FGS microphone. Mikrofonu aynı anda yalnız bir uç tutar. Takvim sıkışırsa 3.0 sonrasına kayar (14 §8 S7). G3'te B37.

Alt işler:
- **SES-15** Telefon ses ucu (metin taşır, STT/TTS cihazda) — L, P3; bağlı: HUB-20, HUB-21, SES-08

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Sayfalama istemcilerde: telefon, sohbet adası,… (vax89e); Ses · faustian-voice istemcisi: voice rolü, ye… (et1qss)
- Bunu bekleyenler: Bağlantı · Ses modu taşıması: QUIC datagram, O… (btq66z); Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 35 (P3) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] SES-15: Telefona bağlı kulaklıkla S-1 p95 ≤ 3,5 sn; ham ses ağdan gitmez; yeni ağ kapısı yok.
- [ ] Telefonda STT motoru ve TTS sesi seçiliyor; kullanılan motor telefonda ve masaüstünde görünüyor (cihaz testi)
