---
id: 1kbrgt
parent: sks0er
order: zzzzzzzy
title: "Bağlantı · faustian-net üretim: uç nokta, yerel keşif, röle seçimi, hub soketi"
status: todo
flags: [p1, baglanti, hub, opus]
blockedBy: [q2xhk8, b353bx]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T07:58:44Z
rev: 2
size: L
---
iroh 1.0 tabanlı `faustian-net`. Hub hiç dinlemez, dışarı bağlanır; UDP soketi yalnız eşli anahtarlardan gelen doğrulanmış QUIC'i kabul eder (13 §5'e not).

Alt işler:
- **BAG-22** `faustian-net` üretim: uç nokta, yerel keşif, röle seçimi, hub soketi — L, P1; bağlı: BAG-20

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — faustian-net zinciri: Bağlantı · Deneme S17 → **bu iş** → Bağlantı · Bilgisayarlar arası
- Önce bitmesi gerekenler: Bağlantı · Deneme S17: iroh ile faustian-net v… (q2xhk8); faustiand: oturumlar hub'a taşınır, UI protoko… (b353bx)
- Bunu bekleyenler: Bağlantı · Bilgisayarlar arası (peers) iroh (53q4cd); Bağlantı · Ücretsiz röle düzeni ve sınır davra… (b0ct5z); Bağlantı · Telefonda iroh yolu, WSS röle yedek… (g95szh); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 9 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] BAG-22: Hub yeniden başlarken iroh uç noktası yaşar; 13/5 notu yazılı.
