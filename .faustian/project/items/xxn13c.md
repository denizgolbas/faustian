---
id: xxn13c
parent: b02v7z
order: t
title: Oturum açma kartı ve docker exec arka ucu
status: todo
flags: [p1, hub, ui, opus, dgw]
blockedBy: [fpbz85]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:58:00Z
rev: 4
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: sonnet
size: M
tool: claude
---
faustian-term: terminaller hub'da, giriş kartı ve terminal paneli maddesinin alt işi.

Alt işler:
- **HUB-34** Oturum açma kartı ve docker exec arka ucu — M, P1; bağlı: HUB-33

Kaynak: üst madde (b02v7z); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — faustian-term alt işleri
- Önce bitmesi gerekenler: faustian-term üretim: term.* işlemleri, ikili … (fpbz85)
- Bunu bekleyenler: Ajan araçları ve girişler: bağdaştırıcılar, he… (btdpg3); Kapı G1: iç kullanım tamam (w8cq5q); Docker · Ajan konteynerde çalışır: 'Bu bilgisa… (6mzdqh)
- Dalga: 14 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] HUB-34: `accounts.signin` runs the login with the account's environment; exit 0 → usage re-read; `docker exec` terminal works
