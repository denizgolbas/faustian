---
id: hnka7x
parent: b5s5ej
order: "n"
title: "Okuma komutları: status, chat list/show, perm list, account list, project list"
status: todo
flags: [p1, cli, sonnet]
blockedBy: [pekyk9, egt6g1]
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
size: S
tool: claude
---
CLI v2 eşliği I: okuma, follow, gönderme/bekleme ve sohbet seçenekleri maddesinin alt işi.

Alt işler:
- **CLI-1.4** Okuma komutları: status, chat list/show, perm list, account list, project list — S, P1; bağlı: CLI-1.3

Kaynak: üst madde (b5s5ej); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — CLI v2 eşliği I alt işleri
- Önce bitmesi gerekenler: Kapı G0: yapıma geç / geçme (pekyk9); CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1)
- Bunu bekleyenler: Ayarlar: settings komutları ve hub'da settings… (415m81); Sohbet seçenekleri: mode/model/effort/auto-app… (79sv81); İç gözlem: whoami, doctor, events, call, schem… (ktn3hv); chat follow akışı: seq ile sürdürme, yeniden b… (s8svxg) ve 6 madde daha
- Dalga: 13 (CLI) · süre: ~0,4 kişi-hafta (insan ölçeği) · **ajan ~10 saat** (aralık 4–21 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] CLI-1.4: The v2 compat corpus passes for these commands. Read commands never start the hub (exit 3).
