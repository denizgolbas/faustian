---
id: vymb19
parent: vbcdsh
order: w
title: "faustiand yaşam döngüsü: kilit, hub.json, boşta kapanma, log döndürme"
status: accepted
flags: [p1, hub, cli, opus]
blockedBy: [nbhdjh]
createdBy: agent Planlayıcı
owner: agent Uşak 67
created: 2026-12-24T10:00:56Z
updated: 2026-12-29T12:43:02Z
rev: 11
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
pr: https://github.com/denizgolbas/faustian/pull/155
---
Protokol crate'leri ve faustiand yaşam döngüsü: faustian-proto, faustian-link, tek kopya maddesinin alt işi.

Alt işler:
- **HUB-12** faustiand yaşam döngüsü: kilit, hub.json, boşta kapanma, log döndürme — M, P1; bağlı: HUB-05

Kaynak: üst madde (vbcdsh); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Protokol crate'leri ve faustiand yaşam d alt işleri
- Önce bitmesi gerekenler: Deneme S5: uygulama paketinde Node hub ve Rust… (nbhdjh)
- Bunu bekleyenler: faustian-hub-client: bağlan, ensure_running, c… (c98tv5); Hesap devri, çökme kurtarma ve yerinde güncell… (nn6yff); Kapı G1: iç kullanım tamam (w8cq5q); Bağlantı · Protokol 4'te resume ve seq, taşıma… (z5s6ps); faustiand tel katmanı ve gözlem: çerçeveler, ş… (zzweap); İşler (zamanlanmış görevler) faustiand'da: zam… (ffpya0)
- Dalga: 11 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] HUB-12: Idle policy table tested with fake clock; log rotates at 10 MB × 3; `faustian hub status --json` shows state
