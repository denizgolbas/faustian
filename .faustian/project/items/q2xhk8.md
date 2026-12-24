---
id: q2xhk8
parent: 37fmyg
order: zzw
title: "Bağlantı · Deneme S17: iroh ile faustian-net ve Expo modülü"
status: toReview
owner: agent Telaşlı Muhittin
flags: [p0, baglanti, opus]
createdBy: agent Planlayıcı
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T16:51:53Z
rev: 15
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: L
tool: claude
pr: https://github.com/denizgolbas/faustian/pull/130
---
20 gerçek ağ çiftinde iroh denemesi. Sonuç G0'a ek: iroh için geç / geçme yanıtı. Girdi: v2'deki `feature/never-drop` (BAG-01…13) ölçümleri.

Alt işler:
- **BAG-20** iroh denemesi: Rust `faustian-net` + iOS/Android Expo modülü — L, P0

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — faustian-net zinciri
- Bunu bekleyenler: Bağlantı · faustian-net üretim: uç nokta, yere… (1kbrgt); Kapı G0: yapıma geç / geçme (pekyk9)
- Dalga: 1 (P0) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] BAG-20: 20 gerçek ağ çiftinde doğrudan bağlantı oranı ve geçiş boşluğu ölçülür; Electron'suz çalışır.
- [x] Yalnız n0'ın ücretsiz açık röleleri kullanıldı
