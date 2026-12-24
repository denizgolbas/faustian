---
id: ktn3hv
parent: gw19d6
order: "y"
title: "İç gözlem: whoami, doctor, events, call, schema, version"
status: todo
flags: [p1, cli, sonnet]
blockedBy: [hnka7x, s8svxg, erfmnc, 79sv81, rfmv8x, pekyk9, zzn1p8]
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
size: M
tool: claude
---
CLI yönetim komutları: hesaplar ve kullanım, ayarlar, güncelleme, doctor/whoami/schema maddesinin alt işi.

Alt işler:
- **CLI-1.18** İç gözlem: whoami, doctor, events, call, schema, version — M, P1; bağlı: CLI-1.7

Kaynak: üst madde (gw19d6); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Okuma komutları: status, chat list/show, perm … (hnka7x); chat follow akışı: seq ile sürdürme, yeniden b… (s8svxg); Yönlendirme: chat send/start/stop/wait, --wait… (erfmnc); Sohbet seçenekleri: mode/model/effort/auto-app… (79sv81) ve 3 madde daha
- Bunu bekleyenler: Ses · Bitti cümlesi: "ne bitti, senden ne isti… (c5jpnq); Ses · faustian-voice istemcisi: voice rolü, ye… (et1qss); CLI telefon eşleme (QR), sürücü, ajan rehberi … (t76b31); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 17 (CLI) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] CLI-1.18: `doctor` reports every check in §3.3 and `--fix` repairs the PATH link. `call` reaches any op. `events --kind` streams JSONL with seq. `schema` prints all four schemas.
