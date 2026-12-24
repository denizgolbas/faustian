---
id: xssa3k
parent: b02v7z
order: w
title: Terminal çekmecesi kabı (içerik 05'ten)
status: todo
flags: [p1, hub, ui, sonnet]
blockedBy: [9k7wqw]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
---
faustian-term: terminaller hub'da, giriş kartı ve terminal paneli maddesinin alt işi.

Alt işler:
- **UI-1.32** Terminal çekmecesi kabı (içerik 05'ten) — S, P1; bağlı: UI-1.8

Kaynak: üst madde (b02v7z); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölm… (9k7wqw)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 16 (P1) · süre: ~0,4 kişi-hafta (insan ölçeği) · **ajan ~10 saat** (aralık 4–21 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] UI-1.32: ⌃` açıp kapatıyor; odak sırası doğru
- [ ] Yedi ajanın girişi üç sistemde çalışıyor
- [ ] docker exec kabuğu açılıyor
- [ ] T-1.9: terminal/PTY testleri; sahte giriş programıyla giriş kartı testi
