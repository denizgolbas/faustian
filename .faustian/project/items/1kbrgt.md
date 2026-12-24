---
id: 1kbrgt
parent: sks0er
order: zzzzzzzy
title: "Bağlantı · faustian-net üretim: uç nokta, yerel keşif, röle seçimi, hub soketi"
status: todo
flags: [p1, baglanti, hub, opus]
blockedBy: [q2xhk8, srgfc4, m9wvsn, 63d8g9]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:36:52Z
rev: 6
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: L
tool: claude
---
iroh 1.0 tabanlı `faustian-net`. Hub hiç dinlemez, dışarı bağlanır; UDP soketi yalnız eşli anahtarlardan gelen doğrulanmış QUIC'i kabul eder (13 §5'e not).

Alt işler:
- **BAG-22** `faustian-net` üretim: uç nokta, yerel keşif, röle seçimi, hub soketi — L, P1; bağlı: BAG-20

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — faustian-net zinciri
- Önce bitmesi gerekenler: Bağlantı · Deneme S17: iroh ile faustian-net v… (q2xhk8); Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4); ui rolü; pencere protokolünün kaldırılması (m9wvsn); v2 ile birlikte yaşama: Preview soket adları, … (63d8g9)
- Bunu bekleyenler: Bağlantı · Bilgisayarlar arası (peers) iroh (53q4cd); Bağlantı · Ücretsiz röle düzeni ve sınır davra… (b0ct5z); Bağlantı · Telefonda iroh yolu, WSS röle yedek… (g95szh); Kapı G1: iç kullanım tamam (w8cq5q); Bağlantı · Yol seçimi: Otomatik / Wi-Fi / iroh… (k1szsc)
- Dalga: 16 (P1) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] BAG-22: Hub yeniden başlarken iroh uç noktası yaşar; 13/5 notu yazılı.
- [ ] Aynı Wi-Fi Windows'un ayırdığı portlarda bir sonrakine geçiyor (v2 lan-port testi)
