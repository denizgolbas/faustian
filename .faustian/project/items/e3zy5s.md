---
id: e3zy5s
parent: sks0er
order: zzzzzzt
title: Ses · Bekleyen sorular kuyruğu ve çok ajan özeti
status: todo
flags: [p1, ses, sonnet]
blockedBy: [ptvskp, srhsf7, c5jpnq]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T07:58:44Z
rev: 2
size: M
---
Soru hiç kaybolmaz; ses istemcisi yeniden açılınca kuyruk hub'dan kurulur. "Ne oldu" yalnız son duyulandan sonrasını söyler.

Alt işler:
- **SES-04** Bekleyen sorular kuyruğu: kayıpsız, erteleme, "müsaitim", "neler bekliyor" — M, P1; bağlı: HUB-24, HUB-19
- **SES-14** Çok ajan özeti ve sahip başına "ne oldu" imleci — S, P1; bağlı: SES-01, SES-04

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturum durum makinesi, izin kartları v3, kalıc… (ptvskp); Transkript deposu ve sayfalama: chat.subscribe… (srhsf7); Ses · Bitti cümlesi: "ne bitti, senden ne isti… (c5jpnq)
- Bunu bekleyenler: Ses · Kalabalık ve steril kip; isteğe bağlı LL… (4a7j7c); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 13 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] SES-04: Ses istemcisi öldürülüp açılınca kuyruk hub'dan aynen kurulur; 200 olaylık senaryoda kaybolan soru 0; kendiliğinden yeniden sorma öğe başına 15 dk'da ≤ 1.
- [ ] SES-14: 8 ajanlı senaryoda özet ≤ 3 ad + sayı; "ne oldu" yalnız son duyulandan sonrasını söyler.
