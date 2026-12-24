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
updated: 2026-12-24T10:58:00Z
rev: 6
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: sonnet
size: L
tool: claude
---
Telefonun Türkçe diktesi yetersiz kalırsa Opus sesi iroh üstünden PC'ye gider (K4).

Alt işler:
- **BAG-26** Ses modu taşıması: QUIC datagram, Opus FEC, ayrı ses `seq`'i — L, P3; bağlı: BAG-23, ses araştırması

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Bağlantı · Telefonda iroh yolu, WSS röle yedek… (g95szh); Ses · Telefon ses ucu (metin taşır, STT/TTS ci… (mxwbn9)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 36 (P3) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] BAG-26: Geçişte duyulur boşluk ≤ 300 ms; v2 rölesinde ≤ 1,5 sn.
