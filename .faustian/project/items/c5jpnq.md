---
id: c5jpnq
parent: sks0er
order: zzzzzz
title: "Ses · Bitti cümlesi: \"ne bitti, senden ne istiyor\" ve tur sonu özeti"
status: todo
flags: [p1, ses, hub, sonnet]
blockedBy: [srhsf7, ptvskp, gw19d6]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T07:58:44Z
rev: 2
size: M
---
Sahibin 1. önceliği. Cümleler şablondan gelir, LLM gerekmez (K7). Hub'a `turn.end.summary` eklenir.

Alt işler:
- **SES-01** Bitti cümlesi: şablonlar ve tur sonu özeti alanı — M, P1; bağlı: HUB-16, HUB-23, CLI-1.18

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: medium
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Transkript deposu ve sayfalama: chat.subscribe… (srhsf7); Oturum durum makinesi, izin kartları v3, kalıc… (ptvskp); CLI yönetim komutları: hesaplar ve kullanım, a… (gw19d6)
- Bunu bekleyenler: Ses · Kod, fark ve hatayı sesle anlatma (392tnq); Ses · Bekleyen sorular kuyruğu ve çok ajan özeti (e3zy5s); Ses · İzin sorusu ve sesli cevap; tekrar, anla… (gg70kv); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 12 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] SES-01: Sahte ajan bitince cümle p50 ≤ 1,5 sn'de başlar; 30 örnek cümlenin hepsi ≤ 12 kelime; "istek" alanı varsa öğe kuyruğa girer; tur özeti LLM'siz hesaplanır ve CLI'da `--json` ile görünür.
