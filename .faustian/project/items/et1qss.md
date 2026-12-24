---
id: et1qss
parent: sks0er
order: zzzzzt
title: "Ses · faustian-voice istemcisi: voice rolü, yetkiler, olay aboneliği, seq ile devam"
status: todo
flags: [p1, ses, hub, opus]
blockedBy: [s0dggk, c98tv5, ktn3hv]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: L
tool: claude
---
PC'deki tek beyin `faustian-voice`: hub'ın `voice` rollü istemcisi, `faustiand` ile yaşar, ses kipi kapalıyken çalışmaz. `hello` ile bağlanır, `events.subscribe` ile olaylara abone olur, kopunca `seq` ile devam eder. Bağlanan süreç bir ajanın süreç ağacındaysa rol reddedilir (karar 3).

Alt işler:
- **SES-08** `faustian-voice` istemcisi: `voice` rolü, yetkiler, olay aboneliği, `seq` ile devam — L, P1; bağlı: HUB-10, HUB-11, CLI-1.18

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — ses beyni zinciri
- Önce bitmesi gerekenler: faustian-proto crate'i: zarf, hata kodları, ND… (s0dggk); faustian-hub-client: bağlan, ensure_running, c… (c98tv5); İç gözlem: whoami, doctor, events, call, schem… (ktn3hv)
- Bunu bekleyenler: Ses · Sabit gramer: Türkçe komutlar, karışık t… (4s209w); Ses · Hub: dikkat durumu, bildirim yönlendiric… (ftzhrg); Ses · Durum makinesi, barge-in, yankı giderme … (knsxff); Ses · Telefon ses ucu (metin taşır, STT/TTS ci… (mxwbn9); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 18 (P1) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] SES-08: Rol yalnız tanımlı yetkileri alır, Docker yıkıcı katı ve `device erase` reddedilir (çıkış 5); kopma sonrası olay kaybı 0.
- [ ] Ajan süreç ağacından gelen bağlantı `voice` rolünü alamaz (test)
