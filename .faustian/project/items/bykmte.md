---
id: bykmte
parent: bgrx3g
order: zz
title: "Bağlantı · QR'da EndpointId, anahtar döndürme, eşleşmelerin v2→v3 korunması"
status: todo
flags: [p3, baglanti, opus]
blockedBy: [g95szh, k1szsc]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:39:44Z
rev: 7
account: claude-altay-ea-claude
effort: medium
mode: acceptEdits
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: S
tool: claude
---
P4'te iroh varsayılan olur, WSS röle yedekte kalır; eşleşmeler (`remote/key.json`) korunur. Bu madde P4'teki "v2 kimliklerini devral" işine girdi verir.

Alt işler:
- **BAG-27** QR'da `EndpointId`, anahtar döndürme, eşleşmelerin v2→v3 korunması — S, P3; bağlı: BAG-23

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: medium` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Bağlantı · Telefonda iroh yolu, WSS röle yedek… (g95szh); Bağlantı · Yol seçimi: Otomatik / Wi-Fi / iroh… (k1szsc)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb); v2 kimliklerini devral (tcyt4n)
- Dalga: 34 (P3) · süre: ~0,4 kişi-hafta (insan ölçeği) · **ajan ~10 saat** (aralık 4–21 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] BAG-27: v2'de eşlenen telefon v3'e yeniden taranmadan geçer.
- [ ] Eşleşme düşme süresi (90 gün bağlanmayan) ve eşleme penceresi (5 dk) limit kaydında; gevşetme sahip kartı istiyor (test)
