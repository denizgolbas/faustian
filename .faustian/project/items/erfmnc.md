---
id: erfmnc
parent: b5s5ej
order: w
title: "Yönlendirme: chat send/start/stop/wait, --wait, --on-permission"
status: todo
flags: [p1, cli, sonnet]
blockedBy: [pekyk9, s8svxg]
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
CLI v2 eşliği I: okuma, follow, gönderme/bekleme ve sohbet seçenekleri maddesinin alt işi.

Alt işler:
- **CLI-1.6** Yönlendirme: chat send/start/stop/wait, `--wait`, `--on-permission` — M, P1; bağlı: CLI-1.5

Kaynak: üst madde (b5s5ej); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — CLI v2 eşliği I alt işleri
- Önce bitmesi gerekenler: Kapı G0: yapıma geç / geçme (pekyk9); chat follow akışı: seq ile sürdürme, yeniden b… (s8svxg)
- Bunu bekleyenler: Ayarlar: settings komutları ve hub'da settings… (415m81); CLI güvencesi: v2 sözleşme takımı, başsız işle… (ap8j9e); İç gözlem: whoami, doctor, events, call, schem… (ktn3hv); Ajan · Başlatırken model, efor, kip; hesap baş… (tyoqxi) ve 5 madde daha
- Dalga: 15 (CLI) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] CLI-1.6: v2 `cli.test.js` send/start cases pass. `--on-permission reject` rejects every card. Ctrl+C → 130 with messageId, and `chat wait --message` resumes. No window is needed.
