---
id: zrwa3g
parent: gw19d6
order: "n"
title: "Hesaplar ve kullanım: account add/remove/login/logout, usage"
status: todo
flags: [p1, cli, sonnet]
blockedBy: [hnka7x, pekyk9]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:52:21Z
rev: 3
account: claude-ravenboard
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
CLI yönetim komutları: hesaplar ve kullanım, ayarlar, güncelleme, doctor/whoami/schema maddesinin alt işi.

Alt işler:
- **CLI-1.12** Hesaplar ve kullanım: account add/remove/login/logout, usage — M, P1; bağlı: CLI-1.4

Kaynak: üst madde (gw19d6); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Okuma komutları: status, chat list/show, perm … (hnka7x); Kapı G0: yapıma geç / geçme (pekyk9)
- Bunu bekleyenler: Ajan · Başlatırken model, efor, kip; hesap baş… (tyoqxi); Kapı G1: iç kullanım tamam (w8cq5q); CLI · Ekransız sunucu: hesap ekleme (cihaz kod… (90xbrh); CLI v2 eşliği III-a: sohbet ve hesap komutları… (r88avc)
- Dalga: 14 (CLI) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] CLI-1.12: `account login` runs the tool's login in the user's TTY with the account env. `--env-pass` stores only the variable name (checked on disk). `usage --by day --json` matches the token log fixtures.
