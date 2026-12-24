---
id: bykmte
parent: bgrx3g
order: zz
title: "Bağlantı · QR'da EndpointId, anahtar döndürme, eşleşmelerin v2→v3 korunması"
status: todo
flags: [p3, baglanti, opus]
blockedBy: [g95szh]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T07:58:44Z
rev: 2
size: S
---
P4'te iroh varsayılan olur, WSS röle yedekte kalır; eşleşmeler (`remote/key.json`) korunur. Bu madde P4'teki "v2 kimliklerini devral" işine girdi verir.

Alt işler:
- **BAG-27** QR'da `EndpointId`, anahtar döndürme, eşleşmelerin v2→v3 korunması — S, P3; bağlı: BAG-23

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: medium
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Bağlantı · Telefonda iroh yolu, WSS röle yedek… (g95szh)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb); v2 kimliklerini devral (tcyt4n)
- Dalga: 24 (P3)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] BAG-27: v2'de eşlenen telefon v3'e yeniden taranmadan geçer.
