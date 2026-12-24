---
id: z5s6ps
parent: sks0er
order: zzzzzzzw
title: "Bağlantı · Protokol 4'te resume ve seq, taşımadan bağımsız"
status: todo
flags: [p1, baglanti, hub, opus]
blockedBy: [srhsf7, vbcdsh, c436nc]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T07:58:44Z
rev: 2
size: M
---
Oturum katmanı (`sid` + `seq` + `ack` + `cid`) bağlantıdan uzun yaşar; kullanıcı 4 sn'den kısa kopuşu görmez. G2'de B38 kesin kapı.

Alt işler:
- **BAG-21** Protokol 4'te `resume`/`seq`, taşımadan bağımsız — M, P1; bağlı: HUB-19, BAG-04

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Transkript deposu ve sayfalama: chat.subscribe… (srhsf7); Protokol crate'leri ve faustiand yaşam döngüsü… (vbcdsh); Bağlantı · v2 "kopma görünmesin" paketini v3 h… (c436nc)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 10 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] BAG-21: Aynı test LAN, WSS röle ve iroh'ta geçer.
- [ ] B38: 30 sn kopuklukta üretilen 500 olayda kayıp 0
