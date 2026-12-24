---
id: e3zy5s
parent: sks0er
order: zzzzzzt
title: Ses · Bekleyen sorular kuyruğu ve çok ajan özeti
status: todo
flags: [p1, ses, sonnet]
blockedBy: [ptvskp, xrt7x3, c5jpnq]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: M
tool: claude
---
Soru hiç kaybolmaz; ses istemcisi yeniden açılınca kuyruk hub'dan kurulur. "Ne oldu" yalnız son duyulandan sonrasını söyler.

Alt işler:
- **SES-04** Bekleyen sorular kuyruğu: kayıpsız, erteleme, "müsaitim", "neler bekliyor" — M, P1; bağlı: HUB-24, HUB-19
- **SES-14** Çok ajan özeti ve sahip başına "ne oldu" imleci — S, P1; bağlı: SES-01, SES-04

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturum durum makinesi, izin kartları v3, kalıc… (ptvskp); Yeniden bağlanmada devam (halka, resume jetonu) (xrt7x3); Ses · Bitti cümlesi: "ne bitti, senden ne isti… (c5jpnq)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q); Kalabalık ve steril kip: ton + iki kelime, son… (yxmpaj)
- Dalga: 19 (P1) · süre: ~1,2 kişi-hafta (insan ölçeği) · **ajan ~26 saat** (aralık 10–64 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] SES-04: Ses istemcisi öldürülüp açılınca kuyruk hub'dan aynen kurulur; 200 olaylık senaryoda kaybolan soru 0; kendiliğinden yeniden sorma öğe başına 15 dk'da ≤ 1.
- [ ] SES-14: 8 ajanlı senaryoda özet ≤ 3 ad + sayı; "ne oldu" yalnız son duyulandan sonrasını söyler.
