---
id: rfmv8x
parent: b5s5ej
order: z
title: "Rust faustian CLI: v2 komutlarıyla eşlik, JSON v1, çıkış kodları"
status: todo
flags: [p1, cli, sonnet]
blockedBy: [pekyk9, c98tv5]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-ravenboard
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: L
tool: claude
---
CLI v2 eşliği I: okuma, follow, gönderme/bekleme ve sohbet seçenekleri maddesinin alt işi.

Alt işler:
- **HUB-35** Rust faustian CLI: v2 komutlarıyla eşlik, JSON v1, çıkış kodları — L, P1; bağlı: HUB-11

Kaynak: üst madde (b5s5ej); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Kapı G0: yapıma geç / geçme (pekyk9); faustian-hub-client: bağlan, ensure_running, c… (c98tv5)
- Bunu bekleyenler: CLI daemon ve hub komutları: başsız kip, servi… (460n92); Ajan · Başlatırken model, efor, kip; hesap baş… (tyoqxi); Kapı G1: iç kullanım tamam (w8cq5q); Ayarlar: settings komutları ve hub'da settings… (415m81); Güncelleme: update status/check/apply/channel (xgnyww); İç gözlem: whoami, doctor, events, call, schem… (ktn3hv)
- Dalga: 13 (CLI) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] HUB-35: `cli.test.js` passes against the Rust binary; `cli/schema.json` v1 shapes unchanged
