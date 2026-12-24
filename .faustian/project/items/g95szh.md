---
id: g95szh
parent: zy2eac
order: zzzy
title: "Bağlantı · Telefonda iroh yolu, WSS röle yedek, yol göstergesi"
status: todo
flags: [p2, baglanti, sonnet]
blockedBy: [1kbrgt]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:36:52Z
rev: 5
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: L
tool: claude
---
Expo modülü `modules/faustian-net` (iroh-ffi). G3'te B39.

Alt işler:
- **BAG-23** Telefonda iroh yolu, WSS röle yedek, yol göstergesi — L, P2; bağlı: BAG-22

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Bağlantı · faustian-net üretim: uç nokta, yere… (1kbrgt)
- Bunu bekleyenler: Bağlantı · Ses modu taşıması: QUIC datagram, O… (btq66z); Bağlantı · QR'da EndpointId, anahtar döndürme,… (bykmte); Kapı G2: kapalı beta tamam (dfcm3g); Bağlantı · Yol seçimi: Otomatik / Wi-Fi / iroh… (k1szsc)
- Dalga: 23 (P2) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] BAG-23: Wi-Fi → hücreselde akan metin kesilmez (≤ 300 ms boşluk).
