---
id: et1qss
parent: sks0er
order: zzzzzt
title: "Ses · faustian-voice istemcisi: voice rolü, yetkiler, olay aboneliği, seq ile devam"
status: todo
flags: [p1, ses, hub, opus]
blockedBy: [vbcdsh, gw19d6]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T07:58:44Z
rev: 2
size: L
---
PC'deki tek beyin `faustian-voice`: hub'ın `voice` rollü istemcisi, `faustiand` ile yaşar, ses kipi kapalıyken çalışmaz. `hello` ile bağlanır, `events.subscribe` ile olaylara abone olur, kopunca `seq` ile devam eder. Bağlanan süreç bir ajanın süreç ağacındaysa rol reddedilir (karar 3).

Alt işler:
- **SES-08** `faustian-voice` istemcisi: `voice` rolü, yetkiler, olay aboneliği, `seq` ile devam — L, P1; bağlı: HUB-10, HUB-11, CLI-1.18

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — ses beyni zinciri: **bu iş** → Ses · Durum makinesi, barge-in → Ses · Kalabalık ve steril kip;
- Önce bitmesi gerekenler: Protokol crate'leri ve faustiand yaşam döngüsü… (vbcdsh); CLI yönetim komutları: hesaplar ve kullanım, a… (gw19d6)
- Bunu bekleyenler: Ses · Sabit gramer: Türkçe komutlar, karışık t… (4s209w); Ses · Hub: dikkat durumu, bildirim yönlendiric… (ftzhrg); Ses · Durum makinesi, barge-in, yankı giderme … (knsxff); Ses · Telefon ses ucu (metin taşır, STT/TTS ci… (mxwbn9); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 12 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] SES-08: Rol yalnız tanımlı yetkileri alır, Docker yıkıcı katı ve `device erase` reddedilir (çıkış 5); kopma sonrası olay kaybı 0.
- [ ] Ajan süreç ağacından gelen bağlantı `voice` rolünü alamaz (test)
