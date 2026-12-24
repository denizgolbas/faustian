---
id: s8svxg
parent: b5s5ej
order: t
title: "chat follow akışı: seq ile sürdürme, yeniden bağlanma"
status: todo
flags: [p1, cli, sonnet]
blockedBy: [pekyk9, hnka7x]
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
CLI v2 eşliği I: okuma, follow, gönderme/bekleme ve sohbet seçenekleri maddesinin alt işi.

Alt işler:
- **CLI-1.5** `chat follow` akışı: seq ile sürdürme, yeniden bağlanma — M, P1; bağlı: CLI-1.4, P1-4

Kaynak: üst madde (b5s5ej); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — CLI v2 eşliği I alt işleri
- Önce bitmesi gerekenler: Kapı G0: yapıma geç / geçme (pekyk9); Okuma komutları: status, chat list/show, perm … (hnka7x)
- Bunu bekleyenler: Ajan · Başlatırken model, efor, kip; hesap baş… (tyoqxi); Kapı G1: iç kullanım tamam (w8cq5q); Yönlendirme: chat send/start/stop/wait, --wait… (erfmnc); Ayarlar: settings komutları ve hub'da settings… (415m81); Güncelleme: update status/check/apply/channel (xgnyww); İç gözlem: whoami, doctor, events, call, schem… (ktn3hv)
- Dalga: 14 (CLI) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] CLI-1.5: Port of v2's `Printer`: no item missed or printed twice while the app and a fake phone watch. Killing and restarting the hub mid-stream resumes with `[reconnected]`. A 5,000-item chat streams with bounded memory (≤ 20 MB RSS).
